//! VoiceDrawer · 声屉 —— 文档库
//!
//! 让「文稿库」也能像录音库一样挂载一个文件夹，把里面的**文本类文档**
//! 扫描入库。入库后它就是一条普通 `transcript` 行（`source = 'document'`），
//! 检索、标签、导出、知识库索引、LLM 整理全部直接复用 —— 这是选共用表
//! 而不是新开 `document` 表的唯一理由。
//!
//! # 身份与变更检测
//!
//! 身份 = `(library_id, doc_path)`，与录音的 `(library_id, raw_file_path)` 同构。
//! `doc_hash`（BLAKE3）只承担「内容变了没有」，不参与去重。
//!
//! **扫描先 stat**：size + mtime 都没变就直接跳过，不读文件也不重算哈希。
//! 反过来做（每次全量读 + 哈希）在几十万字的文档目录上会把磁盘打满。
//!
//! # 支持的格式
//!
//! - **纯文本**：`.txt` / `.md` / `.markdown` —— 直接读字节，容忍 UTF-8 BOM，
//!   其它编码**不猜**（猜错整篇变乱码，比报错更难排查）
//! - **Word 文档**：`.docx` —— 它本质是 ZIP，正文在 `word/document.xml`；
//!   用 `zip` crate 解压，再用手写的小扫描器抽 `<w:t>` 文本（只需要辨认
//!   4 个标签，为此引一个 XML 库不划算）
//! - **PDF**：`.pdf` —— 只用外部 `pdftotext`（Poppler / Xpdf）抽取**文字层**，
//!   从 PATH 探测、argv 直接调用、不捆绑二进制，也不走 Pandoc（PDF 只是它的
//!   输出格式）。纯图片扫描件没有文字层，会明确报错且不入库；本版不做 OCR。
//!
//! `.doc` / `.rtf` / `.odt` 等仍不支持，扫描时会**明确报出来**并计入
//! 摘要的 `errors`，不会静默跳过 —— 静默跳过会让人以为文件丢了。

use std::fmt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

/// 本轮支持的文档扩展名（小写，不含点）
pub const SUPPORTED_EXTENSIONS: &[&str] = &["txt", "md", "markdown", "docx", "pdf"];

const PDF_TOOL: &str = "pdftotext";
/// 单个 PDF 的抽取上限；卡死的工具不能把一次文件夹扫描挂成永久等待。
const PDF_TEXT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);
const PDF_TOOL_MISSING: &str = "未找到 pdftotext（PDF 文本抽取工具）：请安装 Poppler 或 Xpdf 工具集，并确保 pdftotext 在 PATH 中";
const PDF_NO_TEXT: &str = "PDF 中没有可提取的文本（可能是扫描件或纯图片 PDF；本版不做 OCR）";

/// 单个文档读入内存前的硬上限。超限记入 `errors`，不改动已有记录。
pub const MAX_DOC_INPUT_BYTES: u64 = 128 * 1024 * 1024;
/// `.docx` 的 `word/document.xml` **解压后**的大小上限（防 ZIP 炸弹）。
/// 原始文件读入已有 `MAX_DOC_INPUT_BYTES` 上限，但 deflate 能把小压缩包膨胀到几 GB。
const MAX_DOCX_XML_BYTES: u64 = MAX_DOC_INPUT_BYTES;

/// PDF 抽取失败的分类。`read_pdf` 仍返回人类可读的字符串；导出校验用这份
/// 分类判断是「未校验」警告还是「中文消失」错误，避免复制一套 pdftotext 调用。
#[derive(Debug)]
pub(crate) enum PdfReadError {
    ToolMissing,
    Spawn(String),
    Timeout(std::time::Duration),
    Exit { code: Option<i32>, detail: String },
    TooLarge,
    NotUtf8,
    Empty,
}

impl fmt::Display for PdfReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ToolMissing => f.write_str(PDF_TOOL_MISSING),
            Self::Spawn(error) => write!(f, "无法启动 pdftotext：{error}"),
            Self::Timeout(timeout) => {
                write!(
                    f,
                    "PDF 文本抽取超时（pdftotext 超过 {} 秒）",
                    timeout.as_secs()
                )
            }
            Self::Exit { code, detail } => {
                if detail.is_empty() {
                    write!(
                        f,
                        "PDF 文本抽取失败（pdftotext 退出码 {}）",
                        code.map(|c| c.to_string())
                            .unwrap_or_else(|| "未知".to_string())
                    )
                } else {
                    write!(f, "PDF 文本抽取失败：{detail}")
                }
            }
            Self::TooLarge => f.write_str("PDF 抽取文本达到 8 MiB 上限，未入库；请拆分 PDF 后重试"),
            Self::NotUtf8 => f.write_str("PDF 文本抽取失败：pdftotext 输出不是有效的 UTF-8"),
            Self::Empty => f.write_str(PDF_NO_TEXT),
        }
    }
}

impl std::error::Error for PdfReadError {}

/// 扫描摘要
#[derive(Debug, Clone, serde::Serialize)]
pub struct DocScanSummary {
    pub library_id: i64,
    /// 遍历到的候选文件数
    pub scanned: u64,
    /// 新入库
    pub added: u64,
    /// 内容变更后更新
    pub changed: u64,
    /// stat 未变，跳过
    pub skipped: u64,
    /// 库里记着但磁盘上没有
    pub missing: u64,
    /// 符号链接（不跟随）
    pub skipped_links: u64,
    /// 读到但解析失败的（逐条原因）
    pub errors: Vec<String>,
}

/// 文档库条目（给前端挂载列表用）
#[derive(Debug, Clone, serde::Serialize)]
pub struct DocLibraryItem {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub media_kind: String,
    pub last_scan_at: Option<i64>,
    pub last_error: Option<String>,
    /// 该库已入库的文档数
    pub doc_count: i64,
    /// 是否仍挂载（移除 = enabled 置 0，与录音库一致）
    pub enabled: bool,
}

/// 取小写扩展名（不含点）；没有扩展名返回空串
pub fn extension_of(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// 是否是本轮支持的文档
pub fn is_supported_doc(path: &Path) -> bool {
    let ext = extension_of(path);
    SUPPORTED_EXTENSIONS.iter().any(|e| *e == ext)
}

/// 是否是「将来会支持、现在还不支持」的格式
pub fn is_known_unsupported(path: &Path) -> bool {
    matches!(
        extension_of(path).as_str(),
        "doc" | "rtf" | "odt" | "xlsx" | "pptx"
    )
}

/// 读文档正文。`.docx` / `.pdf` 与纯文本分开处理，其余格式返回明确错误。
pub fn read_text(path: &Path) -> Result<String, String> {
    match extension_of(path).as_str() {
        "docx" => read_docx(path),
        "pdf" => read_pdf(path),
        _ => read_plain(path),
    }
}

/// 读纯文本。
///
/// 容忍 UTF-8 BOM（Windows 记事本默认会写），其余编码**不做猜测**：
/// 猜错会把整篇变成乱码，比明确报错更难排查。
fn read_plain(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取失败: {e}"))?;
    decode_utf8(bytes)
}

fn decode_utf8(bytes: Vec<u8>) -> Result<String, String> {
    let text = String::from_utf8(bytes)
        .map_err(|_| "不是有效的 UTF-8 文本（非 UTF-8 文档暂不支持）".to_string())?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
}

/// 读 `.pdf` 的**文字层**：外部 `pdftotext` 的输出从 stdout 读入，不落中间文件。
///
/// 只用已装工具，不在宿主里引入 PDF / OCR 依赖。找不到工具、工具失败、超时、
/// 输出无效/为空时返回可读错误，让扫描摘要可逐文件报出原因（不入库）。
pub fn read_pdf(path: &Path) -> Result<String, String> {
    let tool = crate::export::which(PDF_TOOL);
    read_pdf_with_tool_detailed(path, tool.as_deref()).map_err(|e| e.to_string())
}

/// `tool = None` 表示 PATH 里没有 `pdftotext`；分开传入便于无依赖时做单测。
#[cfg(test)]
fn read_pdf_with_tool(path: &Path, tool: Option<&Path>) -> Result<String, String> {
    read_pdf_with_tool_detailed(path, tool).map_err(|e| e.to_string())
}

/// 同一抽取流程的分类结果版，供导出校验复用（超时、退出码、空文本等要区别处理）。
pub(crate) fn read_pdf_detailed(path: &Path) -> Result<String, PdfReadError> {
    let tool = crate::export::which(PDF_TOOL);
    read_pdf_with_tool_detailed(path, tool.as_deref())
}

fn read_pdf_with_tool_detailed(path: &Path, tool: Option<&Path>) -> Result<String, PdfReadError> {
    let tool = tool.ok_or(PdfReadError::ToolMissing)?;
    let mut cmd = std::process::Command::new(tool);
    crate::proc::silent(&mut cmd);
    cmd.arg("-enc")
        .arg("UTF-8")
        .arg("-nopgbrk")
        .arg(path)
        .arg("-");
    let out = crate::export::run_with_timeout(cmd, PDF_TEXT_TIMEOUT).map_err(|e| {
        if e.kind() == std::io::ErrorKind::TimedOut {
            PdfReadError::Timeout(PDF_TEXT_TIMEOUT)
        } else {
            PdfReadError::Spawn(e.to_string())
        }
    })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let detail = stderr.trim();
        let detail: String = if detail.chars().count() > 500 {
            detail
                .chars()
                .rev()
                .take(500)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        } else {
            detail.to_string()
        };
        return Err(PdfReadError::Exit {
            code: out.status.code(),
            detail,
        });
    }
    decode_pdf_output_detailed(out.stdout)
}

/// 校验 `pdftotext` 的 stdout：必须是非空格 UTF-8，且未触及宿主 8 MiB 上限。
///
/// 达到上限时 `export::run_with_timeout` 只保留前 8 MiB 并继续排空管道；这里
/// 不再把截断的正文交给文稿库，避免索引了半本书却看起来成功。
fn decode_pdf_output_detailed(stdout: Vec<u8>) -> Result<String, PdfReadError> {
    if stdout.len() >= crate::plugin::STDOUT_LIMIT_BYTES {
        return Err(PdfReadError::TooLarge);
    }
    let text = String::from_utf8(stdout).map_err(|_| PdfReadError::NotUtf8)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if text.trim().is_empty() {
        return Err(PdfReadError::Empty);
    }
    Ok(text.to_string())
}

#[cfg(test)]
fn decode_pdf_output(stdout: Vec<u8>) -> Result<String, String> {
    decode_pdf_output_detailed(stdout).map_err(|e| e.to_string())
}

/// 读 `.docx`：它本质是个 ZIP，正文在 `word/document.xml`。
///
/// 只取这一个条目 —— `docProps`、样式、媒体一概不读，扫描文档不需要它们。
fn read_docx(path: &Path) -> Result<String, String> {
    read_docx_with_limit(path, MAX_DOCX_XML_BYTES)
}

fn read_docx_with_limit(path: &Path, limit: u64) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开文档失败: {e}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("不是有效的 docx（无法解压）: {e}"))?;
    let mut entry = archive
        .by_name("word/document.xml")
        .map_err(|_| "docx 里找不到 word/document.xml（文件可能损坏）".to_string())?;
    // 先看 ZIP 元数据里声明的解压大小（便宜的预检）。
    if entry.size() > limit {
        return Err(format!(
            "docx 正文解压后为 {} 字节，超过 {} 字节上限，未读取",
            entry.size(),
            limit
        ));
    }
    // 声明大小可能来自损坏/伪造的 ZIP，真正解压时再用 take 硬性截断；
    // 多读 1 字节用来区分「刚好等于上限」和「超过上限」。
    use std::io::Read;
    let mut buf = Vec::new();
    (&mut entry)
        .take(limit.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取 docx 正文失败: {e}"))?;
    if buf.len() as u64 > limit {
        return Err(format!("docx 正文解压后超过 {} 字节上限，未读取", limit));
    }
    let xml = String::from_utf8(buf).map_err(|e| format!("读取 docx 正文失败: {e}"))?;
    let text = extract_docx_text(&xml);
    if text.trim().is_empty() {
        return Err("docx 正文为空".to_string());
    }
    Ok(text)
}

/// 从 `word/document.xml` 里抽正文。
///
/// 不引入 XML 库：这里只需要辨认 4 个标签，手写一遍比多一个依赖划算。
/// - `<w:t>…</w:t>` 之间是文本（含 `xml:space="preserve"` 的空格）
/// - `</w:p>` 段落结束 → 换行
/// - `<w:tab/>` → 制表符；`<w:br/>` / `<w:cr/>` → 换行
fn extract_docx_text(xml: &str) -> String {
    let mut out = String::new();
    let mut in_text = false;
    let mut rest = xml;

    while let Some(lt) = rest.find('<') {
        if in_text && lt > 0 {
            out.push_str(&unescape_xml(&rest[..lt]));
        }
        let Some(gt) = rest[lt..].find('>') else {
            break;
        };
        let tag = &rest[lt + 1..lt + gt];
        let closing = tag.starts_with('/');
        let name = tag
            .trim_start_matches('/')
            .split([' ', '\t', '\n', '/'])
            .next()
            .unwrap_or("");
        match name {
            "w:t" => in_text = !closing,
            "w:p" if closing => out.push('\n'),
            "w:tab" => out.push('\t'),
            "w:br" | "w:cr" => out.push('\n'),
            _ => {}
        }
        rest = &rest[lt + gt + 1..];
    }

    // 收尾时把连续 3 个以上换行压成 2 个：Word 的空段落会在正文里留一堆空行
    let mut compact = String::with_capacity(out.len());
    let mut blank = 0;
    for line in out.lines() {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        compact.push_str(line);
        compact.push('\n');
    }
    compact
}

/// 还原 XML 实体（docx 正文里 `&`、`<` 等都会被转义）
fn unescape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let Some(semi) = tail.find(';') else {
            out.push_str(tail);
            return out;
        };
        let entity = &tail[1..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                // 数字实体 &#39; / &#x27;
                let code = if let Some(hex) = entity
                    .strip_prefix("#x")
                    .or_else(|| entity.strip_prefix("#X"))
                {
                    u32::from_str_radix(hex, 16).ok()
                } else if let Some(dec) = entity.strip_prefix('#') {
                    dec.parse::<u32>().ok()
                } else {
                    None
                };
                match code.and_then(char::from_u32) {
                    Some(ch) => out.push(ch),
                    None => {
                        // 认不出来就原样保留，别把内容吃掉
                        out.push_str(&tail[..=semi]);
                    }
                }
            }
        }
        rest = &tail[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// 标题 = 文件名去扩展名
fn title_of(path: &Path) -> String {
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("未命名文档")
                .to_string()
        })
}

/// 算内容哈希（BLAKE3）
fn hash_bytes(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// 流式算文件哈希：docx/pdf 等非文本格式不能为了哈希先把整个文件读进内存。
fn hash_file_incremental(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|e| format!("打开文档失败: {e}"))?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取文档失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 把一个目录挂成文档库。
///
/// 与录音库共用 `library` 表，靠 `media_kind` 区分；路径唯一约束天然防重复挂载。
pub fn add_folder(conn: &Connection, path: &str, name: Option<&str>) -> Result<i64, String> {
    let root = PathBuf::from(path);
    if !root.exists() {
        return Err(format!("目录不存在: {}", root.display()));
    }
    if !root.is_dir() {
        return Err(format!("不是目录: {}", root.display()));
    }

    let display_name = name
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            root.file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| path.to_string());

    // 只在「文档库」范围内复用：同一个目录可以同时挂成音频库，
    // 两边扫的文件类型不同，互不干扰（路径唯一性实际是 (path, media_kind)）。
    // 旧实现会强行把 media_kind 改成 document，等于把音频库抢走了。
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM library WHERE path = ?1 AND media_kind = 'document'",
            params![path],
            |r| r.get(0),
        )
        .ok();
    if let Some(id) = existing {
        let _ = conn.execute(
            "UPDATE library SET enabled = 1, name = ?1 WHERE id = ?2",
            params![display_name, id],
        );
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
         VALUES (?1, ?2, 'external', 'document', 1, ?3)",
        params![display_name, path, now_secs()],
    )
    .map_err(|e| format!("挂载文档库失败: {e}"))?;
    Ok(conn.last_insert_rowid())
}

/// 列出所有文档库（`media_kind = 'document'`）
pub fn list_libraries(conn: &Connection) -> Result<Vec<DocLibraryItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT l.id, l.name, l.path, l.media_kind, l.last_scan_at, l.last_error,
                    (SELECT COUNT(*) FROM transcript t
                      WHERE t.library_id = l.id AND t.source = 'document'
                        AND t.ignored = 0) AS doc_count,
                    l.enabled
             FROM library l
             WHERE l.media_kind = 'document'
             ORDER BY l.id",
        )
        .map_err(|e| format!("准备文档库列表查询失败: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DocLibraryItem {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                media_kind: r.get(3)?,
                last_scan_at: r.get(4)?,
                last_error: r.get(5)?,
                doc_count: r.get(6)?,
                enabled: r.get::<_, i64>(7)? != 0,
            })
        })
        .map_err(|e| format!("查询文档库列表失败: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取文档库列表行失败: {e}"))
}

/// 移除一个文档库：只置 `enabled = 0`（与录音库 `library_remove` 同构）。
///
/// 不动 `transcript.library_id`：文档身份是 `(library_id, doc_path)`，清掉就
/// 再也匹配不上，重新挂载同一目录会整批重复入库。文稿本身也保留在列表里，
/// 与录音库「移除文件夹但记录还在」的行为一致。
pub fn remove_library(conn: &Connection, id: i64) -> Result<(), String> {
    let changed = conn
        .execute(
            "UPDATE library SET enabled = 0 WHERE id = ?1 AND media_kind = 'document'",
            params![id],
        )
        .map_err(|e| format!("移除文档库失败: {e}"))?;
    if changed == 0 {
        return Err("文档库不存在".to_string());
    }
    Ok(())
}

/// 已有文档行（`uuid, doc_hash, doc_size, doc_mtime, ignored`）
type ExistingDoc = (String, Option<String>, Option<i64>, Option<i64>, i64);

/// 扫描一个文档库。
///
/// 不跟随符号链接（可能成环 / 指向库外）；不删除任何行 —— 磁盘上没了的文件
/// 只计入 `missing`，用户仍能在文稿库里看到并自行处理。
pub fn scan_library(
    conn: &Connection,
    library_id: i64,
    root: &Path,
    recursive: bool,
) -> Result<DocScanSummary, String> {
    if !root.exists() {
        return Err(format!("目录不存在: {}", root.display()));
    }
    if !root.is_dir() {
        return Err(format!("不是目录: {}", root.display()));
    }

    let mut summary = DocScanSummary {
        library_id,
        scanned: 0,
        added: 0,
        changed: 0,
        skipped: 0,
        missing: 0,
        skipped_links: 0,
        errors: Vec::new(),
    };

    // 归档目录必须排除：把数据目录挂成文档库时，归档副本会被当成新文档再扫一遍
    let mut excludes: Vec<PathBuf> = Vec::new();
    if let Ok(d) = crate::paths::archive_audio_dir() {
        excludes.push(d);
    }

    let now = now_secs();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

    let walker = walkdir::WalkDir::new(root).max_depth(if recursive { usize::MAX } else { 1 });
    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                summary.errors.push(format!("遍历目录出错: {e}"));
                continue;
            }
        };

        if entry.file_type().is_symlink() {
            summary.skipped_links += 1;
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.path();
        if excludes.iter().any(|ex| path.starts_with(ex)) {
            continue;
        }
        if is_known_unsupported(path) {
            summary
                .errors
                .push(format!("暂不支持该格式：{}", path.display()));
            continue;
        }
        if !is_supported_doc(path) {
            continue;
        }

        summary.scanned += 1;
        let path_str = path.to_string_lossy().to_string();
        seen.insert(path_str.clone());

        // ① 先 stat
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) => {
                summary.errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        let size = meta.len() as i64;
        // 注意：本列是**毫秒**而不是其它 *_at/mtime 字段的秒。同一秒内、同字节数的
        // 内容替换必须靠毫秒 mtime 识别（见 scan_detects_same_size_subsecond_mtime_change）；
        // 截断成秒会让 stat 快速跳过误判为未变化。它只用于变更检测，不参与展示。
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        // ② 查已有记录（只忽略 QueryReturnedNoRows；其它 DB 错误必须报出来，
        //    不能当成「没有记录」继续插入，否则会重复入库或掩盖库损坏）
        let existing: Option<ExistingDoc> = match conn
            .query_row(
                "SELECT uuid, doc_hash, doc_size, doc_mtime, ignored
                 FROM transcript
                 WHERE library_id = ?1 AND doc_path = ?2 AND source = 'document'",
                params![library_id, path_str],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()
        {
            Ok(row) => row,
            Err(e) => {
                summary
                    .errors
                    .push(format!("{}: 查询已有记录失败: {e}", path.display()));
                continue;
            }
        };

        // 被「移除」的文档：行还在、只是隐藏着。必须整条跳过 ——
        // 否则扫描会把它当成变更重新读入，用户移除了又冒出来。
        if let Some((_, _, _, _, ignored)) = &existing {
            if *ignored != 0 {
                summary.skipped += 1;
                continue;
            }
        }

        if let Some((_, _, Some(old_size), Some(old_mtime), _)) = &existing {
            if *old_size == size && *old_mtime == mtime {
                summary.skipped += 1;
                continue;
            }
        }

        // ③ stat 变了才读内容 + 算哈希
        if size as u64 > MAX_DOC_INPUT_BYTES {
            summary.errors.push(format!(
                "{}: 文档超过 {} MiB 上限，未读取",
                path.display(),
                MAX_DOC_INPUT_BYTES / (1024 * 1024)
            ));
            continue;
        }
        let ext = extension_of(path);
        let non_text = matches!(ext.as_str(), "docx" | "pdf");
        // 非文本格式（docx/pdf）走增量哈希 + 按路径解析：不要先整读最大 128 MiB
        // 再交给解析器重复 I/O；纯文本需要完整字节做 UTF-8 解码，只读一次。
        let (hash, raw_text_bytes) = if non_text {
            match hash_file_incremental(path) {
                Ok(h) => (h, None),
                Err(e) => {
                    summary.errors.push(format!("{}: {e}", path.display()));
                    continue;
                }
            }
        } else {
            let bytes = match std::fs::read(path) {
                Ok(b) => b,
                Err(e) => {
                    summary.errors.push(format!("{}: {e}", path.display()));
                    continue;
                }
            };
            let hash = hash_bytes(&bytes);
            (hash, Some(bytes))
        };
        let content_changed = match &existing {
            Some((_, old_hash, _, _, _)) => old_hash.as_deref() != Some(hash.as_str()),
            None => true,
        };
        // 内容没变（仅 stat 变化）时不需要重新解析正文；新文档/内容变了才解析。
        // 哈希用原始字节（内容变没变看字节），正文按格式分别解析：
        // docx 走 ZIP + XML，PDF 走外部 pdftotext，纯文本直接解码。
        let text = if content_changed {
            let parsed = if non_text {
                match ext.as_str() {
                    "docx" => read_docx(path),
                    _ => read_pdf(path),
                }
            } else {
                match raw_text_bytes {
                    Some(bytes) => decode_utf8(bytes),
                    None => Err("读取文本内容失败".to_string()),
                }
            };
            match parsed {
                Ok(t) => t,
                Err(e) => {
                    summary.errors.push(format!("{}: {e}", path.display()));
                    continue;
                }
            }
        } else {
            String::new()
        };
        let title = title_of(path);

        match existing {
            // 已存在：内容变了就更新正文，没变就只刷新 stat（让下次能跳过）
            Some((uuid, old_hash, _, _, _)) => {
                debug_assert_eq!(
                    old_hash.as_deref() != Some(hash.as_str()),
                    content_changed,
                    "content_changed 与实际旧哈希不一致"
                );
                // 正文更新与全文索引必须在同一事务里：索引失败要回滚正文和
                // stat，否则下次扫描看到 size/mtime 已更新会跳过，陈旧索引永远留着。
                let result = if content_changed {
                    crate::db::with_savepoint(conn, "doc_scan_update", || {
                        conn.execute(
                            "UPDATE transcript
                             SET title = ?1, raw_asr_text = ?2, doc_hash = ?3,
                                 doc_size = ?4, doc_mtime = ?5, updated_at = ?6,
                                 polished_text = NULL, llm_model = NULL, edit_content = ''
                             WHERE uuid = ?7",
                            params![title, text, hash, size, mtime, now, uuid],
                        )
                        .map_err(|e| e.to_string())?;
                        // 原文变了：旧的整理稿、手改稿都是基于旧正文的派生内容，
                        // 必须失效；否则界面/导出/知识库优先读它们，新原文永远不可见。
                        // 同时刷新全文索引，否则搜索还会命中旧正文。
                        reindex_document(conn, &uuid, &title, &text)?;
                        Ok(())
                    })
                } else {
                    conn.execute(
                        "UPDATE transcript SET doc_size = ?1, doc_mtime = ?2, updated_at = ?3
                         WHERE uuid = ?4",
                        params![size, mtime, now, uuid],
                    )
                    .map(|_| ())
                    .map_err(|e| e.to_string())
                };
                match result {
                    Ok(()) => {
                        if content_changed {
                            summary.changed += 1;
                        } else {
                            summary.skipped += 1;
                        }
                    }
                    Err(e) => {
                        if content_changed {
                            summary
                                .errors
                                .push(format!("{}: 正文或全文索引更新失败: {e}", path.display()));
                        } else {
                            summary.errors.push(format!("{}: {e}", path.display()));
                        }
                    }
                }
            }
            None => {
                let uuid = uuid::Uuid::new_v4().to_string();
                let result = crate::db::with_savepoint(conn, "doc_scan_insert", || {
                    conn.execute(
                        "INSERT INTO transcript
                            (uuid, title, raw_asr_text, edit_content, source,
                             library_id, doc_path, doc_hash, doc_size, doc_mtime,
                             created_at, updated_at)
                         VALUES (?1, ?2, ?3, '', 'document', ?4, ?5, ?6, ?7, ?8, ?9, ?9)",
                        params![
                            uuid, title, text, library_id, path_str, hash, size, mtime, now
                        ],
                    )
                    .map_err(|e| e.to_string())?;
                    reindex_document(conn, &uuid, &title, &text)?;
                    Ok(())
                });
                match result {
                    Ok(()) => summary.added += 1,
                    Err(e) => summary
                        .errors
                        .push(format!("{}: 写入正文或全文索引失败: {e}", path.display())),
                }
            }
        }
    }

    // ④ 库里记着但这次没扫到的 → missing（不删行）
    if let Ok(mut stmt) = conn.prepare(
        "SELECT doc_path FROM transcript
         WHERE library_id = ?1 AND source = 'document' AND doc_path IS NOT NULL",
    ) {
        if let Ok(rows) = stmt.query_map(params![library_id], |r| r.get::<_, String>(0)) {
            for p in rows.flatten() {
                if !seen.contains(&p) {
                    summary.missing += 1;
                }
            }
        }
    }

    let _ = conn.execute(
        "UPDATE library SET last_scan_at = ?1, last_error = NULL WHERE id = ?2",
        params![now, library_id],
    );

    Ok(summary)
}

/// 把扫描后的文档正文重新写入全文索引（按 uuid 定位 rowid）。
fn reindex_document(conn: &Connection, uuid: &str, title: &str, text: &str) -> Result<(), String> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM transcript WHERE uuid = ?1",
            params![uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("查询文稿索引 id 失败: {e}"))?;
    if let Some(id) = id {
        let body = crate::search::compose_index_body("", "", text);
        crate::search::Searcher::new(conn).index_transcript(id, title, &body)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn
    }

    #[test]
    fn supported_extensions_cover_text_docx_and_pdf() {
        assert!(is_supported_doc(Path::new("a/b/c.txt")));
        assert!(is_supported_doc(Path::new("a/b/c.MD")));
        assert!(is_supported_doc(Path::new("a/b/c.docx")));
        assert!(is_supported_doc(Path::new("a/b/c.pdf")));
        assert!(is_supported_doc(Path::new("a/b/C.PDF")));
        assert!(!is_supported_doc(Path::new("a/b/c.mp3")));
    }

    #[test]
    fn unsupported_formats_are_reported_not_skipped() {
        // 「不是文档」静默跳过；「暂不支持的文档格式」要报出来
        assert!(is_known_unsupported(Path::new("x.doc")));
        assert!(!is_known_unsupported(Path::new("x.pdf")), "pdf 已支持");
        assert!(!is_known_unsupported(Path::new("x.docx")), "docx 已支持");
        assert!(!is_known_unsupported(Path::new("x.txt")));
    }

    #[test]
    fn extract_docx_text_keeps_paragraphs_and_escapes() {
        let xml = r#"<?xml version="1.0"?>
            <w:document><w:body>
              <w:p><w:r><w:t>第一段 &amp; 转义</w:t></w:r></w:p>
              <w:p><w:r><w:t xml:space="preserve">第二段</w:t></w:r></w:p>
              <w:p><w:r><w:t>带</w:t></w:r><w:r><w:t>分段</w:t></w:r></w:p>
            </w:body></w:document>"#;
        let text = extract_docx_text(xml);
        assert!(text.contains("第一段 & 转义"), "实体应被还原：{text}");
        assert!(text.contains("第二段"));
        // 同一段内被拆成多个 run 的文本要拼回去，不能中间插换行
        assert!(text.contains("带分段"), "同段 run 应拼接：{text}");
        assert_eq!(text.matches('\n').count(), 3, "三个段落三行：{text}");
    }

    #[test]
    fn unescape_xml_handles_named_and_numeric() {
        assert_eq!(unescape_xml("a &amp; b &lt;c&gt;"), "a & b <c>");
        assert_eq!(unescape_xml("&#39;x&#x27;"), "'x'");
        // 认不出来的实体原样保留，不能把内容吃掉
        assert_eq!(unescape_xml("a &weird; b"), "a &weird; b");
        // 残缺的 & 不 panic
        assert_eq!(unescape_xml("a & b"), "a & b");
    }

    #[test]
    fn docx_without_document_xml_is_reported() {
        // 一个普通文本文件改名 .docx：应明确报错而不是当成 zip 崩掉
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("fake.docx");
        std::fs::write(&p, "not a zip").unwrap();
        assert!(read_text(&p).is_err());
    }

    #[test]
    fn read_text_strips_bom() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.txt");
        std::fs::write(&p, "\u{feff}你好".as_bytes()).unwrap();
        assert_eq!(read_text(&p).unwrap(), "你好");
    }

    #[test]
    fn read_text_rejects_non_utf8() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("gbk.txt");
        // GBK 的「中文」两个字节序列，不是合法 UTF-8
        std::fs::write(&p, [0xD6, 0xD0, 0xCE, 0xC4]).unwrap();
        assert!(read_text(&p).is_err(), "非 UTF-8 应明确报错而不是猜编码");
    }

    fn has_pdftotext() -> bool {
        crate::export::which("pdftotext").is_some()
    }

    /// 生成一页最小可读 PDF（Helvetica + ASCII），不依赖外部生成器。
    fn test_pdf(text: &str) -> Vec<u8> {
        let escaped = text
            .replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)");
        let stream = format!("BT /F1 18 Tf 72 720 Td ({escaped}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), stream),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ];
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::new();
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", i + 1, obj).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }

    #[test]
    fn pdf_without_tool_reports_actionable_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a.pdf");
        std::fs::write(&p, test_pdf("test")).unwrap();
        let err = read_pdf_with_tool(&p, None).unwrap_err();
        assert!(err.contains("pdftotext"), "{err}");
        assert!(err.contains("PATH"), "{err}");
        assert!(err.contains("未找到"), "{err}");
    }

    #[test]
    fn pdf_output_decoder_rejects_blank_and_invalid_text() {
        for bytes in [Vec::new(), b" \n\t\r".to_vec(), vec![0x0c]] {
            let err = decode_pdf_output(bytes).unwrap_err();
            assert!(err.contains("没有可提取的文本"), "{err}");
            assert!(err.contains("OCR"), "{err}");
        }
        let err = decode_pdf_output(vec![0xff, 0xfe]).unwrap_err();
        assert!(err.contains("UTF-8"), "{err}");
    }

    #[test]
    fn pdf_output_decoder_strips_bom_and_rejects_oversize() {
        assert_eq!(
            decode_pdf_output(b"\xEF\xBB\xBFhello".to_vec()).unwrap(),
            "hello"
        );
        let huge = vec![b'a'; crate::plugin::STDOUT_LIMIT_BYTES];
        let err = decode_pdf_output(huge).unwrap_err();
        assert!(err.contains("8 MiB"), "{err}");
    }

    #[test]
    fn read_text_extracts_pdf_with_pdftotext() {
        if !has_pdftotext() {
            eprintln!("skipped: pdftotext is not on PATH");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("scan.pdf");
        std::fs::write(&p, test_pdf("VoiceDrawer PDF scan test")).unwrap();
        let text = read_text(&p).unwrap();
        assert!(text.contains("VoiceDrawer PDF scan test"), "{text:?}");
    }

    #[test]
    fn scan_extracts_pdf_and_hashes_original_bytes() {
        if !has_pdftotext() {
            eprintln!("skipped: pdftotext is not on PATH");
            return;
        }
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let bytes = test_pdf("VoiceDrawer PDF scan test");
        let p = dir.path().join("说明书.PDF");
        std::fs::write(&p, &bytes).unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();

        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(
            (s.scanned, s.added, s.errors.len()),
            (1, 1, 0),
            "{:?}",
            s.errors
        );
        let (raw, hash, source, title): (String, String, String, String) = conn
            .query_row(
                "SELECT raw_asr_text, doc_hash, source, title FROM transcript",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert!(raw.contains("VoiceDrawer PDF scan test"), "{raw:?}");
        assert_eq!(
            hash,
            blake3::hash(&bytes).to_hex().to_string(),
            "应为原始 PDF 字节哈希"
        );
        assert_eq!(source, "document");
        assert_eq!(title, "说明书");

        let s2 = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!((s2.added, s2.skipped), (0, 1), "stat 未变应直接跳过");
    }

    #[test]
    fn scan_reports_pdf_without_text_layer_and_does_not_insert() {
        if !has_pdftotext() {
            eprintln!("skipped: pdftotext is not on PATH");
            return;
        }
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("scanned.pdf");
        // 页面只有空格，等价于没有文字层：pdftotext 成功但抽取正文为空白。
        std::fs::write(&p, test_pdf("   ")).unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();

        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.scanned, 1);
        assert_eq!(s.added, 0);
        assert_eq!(s.errors.len(), 1, "{:?}", s.errors);
        assert!(s.errors[0].contains("scanned.pdf"), "{:?}", s.errors);
        assert!(s.errors[0].contains("没有可提取的文本"), "{:?}", s.errors);
        assert!(s.errors[0].contains("OCR"), "{:?}", s.errors);
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0, "无文本层的 PDF 不得入库");
    }

    #[test]
    fn scan_reports_corrupt_pdf_but_continues_other_documents() {
        if !has_pdftotext() {
            eprintln!("skipped: pdftotext is not on PATH");
            return;
        }
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("damaged.pdf"), b"this is not a PDF").unwrap();
        std::fs::write(dir.path().join("ok.md"), "可读文档").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();

        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.scanned, 2);
        assert_eq!(s.added, 1, "同目录的 md 仍应入库");
        assert_eq!(s.errors.len(), 1, "{:?}", s.errors);
        assert!(s.errors[0].contains("damaged.pdf"), "{:?}", s.errors);
        assert!(s.errors[0].contains("PDF"), "{:?}", s.errors);
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE title = 'damaged'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn scan_keeps_previous_pdf_text_when_later_extraction_fails() {
        if !has_pdftotext() {
            eprintln!("skipped: pdftotext is not on PATH");
            return;
        }
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("book.pdf");
        let original = test_pdf("original readable text");
        std::fs::write(&p, &original).unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);

        std::fs::write(&p, b"damaged replacement with a different size").unwrap();
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.changed, 0);
        assert_eq!(s.errors.len(), 1, "{:?}", s.errors);
        let (body, size): (String, i64) = conn
            .query_row("SELECT raw_asr_text, doc_size FROM transcript", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert!(body.contains("original readable text"), "{body:?}");
        assert_eq!(size as usize, original.len(), "失败时不改写旧记录的 stat");
    }

    #[test]
    fn add_folder_is_idempotent_for_same_path() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().to_string_lossy().to_string();
        let a = add_folder(&conn, &p, Some("文档")).unwrap();
        let b = add_folder(&conn, &p, None).unwrap();
        assert_eq!(a, b, "同一路径重复挂载应复用同一行");
        assert_eq!(list_libraries(&conn).unwrap().len(), 1);
    }

    #[test]
    fn add_folder_rejects_missing_dir() {
        let conn = mem();
        assert!(add_folder(&conn, "/definitely/not/here/xyz", None).is_err());
    }

    #[test]
    fn scan_inserts_then_skips_unchanged() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("会议记录.md"), "# 标题\n正文").unwrap();
        std::fs::write(dir.path().join("忽略我.mp3"), b"audio").unwrap();

        let lib = add_folder(&conn, &dir.path().to_string_lossy(), Some("文档")).unwrap();

        let s1 = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s1.scanned, 1, "只应认出一个 .md");
        assert_eq!(s1.added, 1);

        let s2 = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s2.skipped, 1, "stat 未变应跳过");
        assert_eq!(s2.added, 0);
    }

    #[test]
    fn scan_marks_changed_when_content_differs() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.md");
        std::fs::write(&f, "第一版").unwrap();

        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);

        // mtime 精度可能只有秒；显式改内容并确保 size 变化，避免被 stat 跳过
        std::fs::write(&f, "第二版，内容更长了").unwrap();
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.changed, 1, "内容变化应计为 changed");

        let body: String = conn
            .query_row(
                "SELECT raw_asr_text FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(body, "第二版，内容更长了");
    }

    #[test]
    fn scan_update_rolls_back_when_reindex_fails_and_retries_next_time() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("policy.md");
        std::fs::write(&f, "ALPHA-OLD-第一版").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);

        let old_hash: String = conn
            .query_row("SELECT doc_hash FROM transcript", [], |r| r.get(0))
            .unwrap();

        // 让全文索引写入在事务中途失败：正文更新和 stat 更新都必须回滚。
        conn.execute_batch(
            "CREATE TRIGGER fail_meta_insert BEFORE INSERT ON transcript_fts_meta
             BEGIN SELECT RAISE(ABORT, 'boom'); END;
             CREATE TRIGGER fail_meta_update BEFORE UPDATE ON transcript_fts_meta
             BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();

        std::fs::write(&f, "OMEGA-NEW-第二版正文更长").unwrap();
        let failed = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(failed.changed, 0);
        assert_eq!(failed.errors.len(), 1, "{:?}", failed.errors);

        let (body, hash): (String, String) = conn
            .query_row("SELECT raw_asr_text, doc_hash FROM transcript", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(body, "ALPHA-OLD-第一版", "索引失败时正文必须回滚");
        assert_eq!(hash, old_hash, "索引失败时 doc_hash 必须回滚");
        assert!(
            !crate::search::Searcher::new(&conn)
                .search("ALPHA", 10)
                .unwrap()
                .is_empty(),
            "旧索引应保持不变"
        );
        assert!(
            crate::search::Searcher::new(&conn)
                .search("OMEGA", 10)
                .unwrap()
                .is_empty()
        );

        // 故障排除后重新扫描，因为 stat 没被更新，必须能自愈。
        conn.execute_batch("DROP TRIGGER fail_meta_insert; DROP TRIGGER fail_meta_update;")
            .unwrap();
        let retried = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(retried.changed, 1);
        assert_eq!(retried.errors.len(), 0, "{:?}", retried.errors);
        let body: String = conn
            .query_row("SELECT raw_asr_text FROM transcript", [], |r| r.get(0))
            .unwrap();
        assert_eq!(body, "OMEGA-NEW-第二版正文更长");
        assert!(
            !crate::search::Searcher::new(&conn)
                .search("OMEGA", 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn doc_rescan_invalidates_derived_text_and_refreshes_fts() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("policy.md");
        std::fs::write(&f, "ALPHA-OLD-派工规则").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);
        let uuid: String = conn
            .query_row(
                "SELECT uuid FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        // 模拟这篇文档此前整理过、也手动改过；原文变化后这两份派生文本都失效。
        conn.execute(
            "UPDATE transcript SET polished_text = 'OLD-POLISHED', edit_content = 'OLD-EDIT',
                                     llm_model = 'm-old' WHERE uuid = ?1",
            params![uuid],
        )
        .unwrap();
        assert!(
            !crate::search::Searcher::new(&conn)
                .search("ALPHA", 10)
                .unwrap()
                .is_empty()
        );

        std::fs::write(&f, "OMEGA-NEW-派工规则，第二版正文更长").unwrap();
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.changed, 1);
        let (polished, edit, model): (Option<String>, String, Option<String>) = conn
            .query_row(
                "SELECT polished_text, edit_content, llm_model FROM transcript WHERE uuid = ?1",
                params![uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert!(polished.is_none(), "旧整理稿应失效");
        assert_eq!(edit, "", "旧手改稿应失效");
        assert!(model.is_none());
        // 搜索只应命中新正文，旧正文不应再被索引命中
        assert!(
            crate::search::Searcher::new(&conn)
                .search("ALPHA", 10)
                .unwrap()
                .is_empty()
        );
        assert!(
            !crate::search::Searcher::new(&conn)
                .search("OMEGA", 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn hash_file_incremental_matches_hash_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("blob.bin");
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&f, &bytes).unwrap();
        assert_eq!(hash_file_incremental(&f).unwrap(), hash_bytes(&bytes));
    }

    #[test]
    fn scan_reports_existing_lookup_error_instead_of_treating_as_new() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "hello").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        // 模拟挂载库损坏：查已有记录失败不能当成「没有记录」继续插入
        conn.execute_batch("DROP TABLE transcript").unwrap();

        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.added, 0, "查询失败时不得继续入库");
        assert!(
            s.errors.iter().any(|e| e.contains("查询已有记录失败")),
            "应把查询错误报出来: {:?}",
            s.errors
        );
    }

    #[test]
    fn scan_detects_same_size_subsecond_mtime_change() {
        use std::time::{Duration, UNIX_EPOCH};

        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.md");
        std::fs::write(&f, "AAAA").unwrap();
        let base = UNIX_EPOCH + Duration::from_millis(1_760_000_000_250);
        {
            let file = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
            file.set_modified(base).unwrap();
        }
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);

        // 同样的字节数、同一秒内的 0.5 秒后修改：旧实现把 mtime 截成秒会误跳过。
        std::fs::write(&f, "BBBB").unwrap();
        {
            let file = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
            file.set_modified(base + Duration::from_millis(500))
                .unwrap();
        }
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.changed, 1, "毫秒级 mtime 变化应触发重读");
        assert_eq!(s.added, 0);
        let body: String = conn
            .query_row(
                "SELECT raw_asr_text FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(body, "BBBB");
    }

    #[test]
    fn scan_rejects_oversized_document_before_reading() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("huge.txt");
        let file = std::fs::File::create(&f).unwrap();
        file.set_len(MAX_DOC_INPUT_BYTES + 1).unwrap();
        drop(file);
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();

        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.scanned, 1);
        assert_eq!(s.added, 0);
        assert_eq!(s.errors.len(), 1, "{:?}", s.errors);
        assert!(s.errors[0].contains("128 MiB"), "{:?}", s.errors);
        assert!(s.errors[0].contains("未读取"), "{:?}", s.errors);
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0, "超限文档不得入库");
    }

    #[test]
    fn scan_counts_missing_without_deleting_rows() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("gone.txt");
        std::fs::write(&f, "内容").unwrap();

        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        scan_library(&conn, lib, dir.path(), true).unwrap();

        std::fs::remove_file(&f).unwrap();
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.missing, 1);

        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "磁盘文件没了也不该删行");
    }

    #[test]
    fn scan_skips_ignored_documents() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("secret.md");
        std::fs::write(&f, "第一版").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(scan_library(&conn, lib, dir.path(), true).unwrap().added, 1);

        // 用户把这篇移除（ignored = 1）：磁盘内容变了也不能被扫描改回来
        conn.execute(
            "UPDATE transcript SET ignored = 1 WHERE source = 'document'",
            [],
        )
        .unwrap();
        std::fs::write(&f, "第二版，内容更长了").unwrap();
        let s = scan_library(&conn, lib, dir.path(), true).unwrap();
        assert_eq!(s.changed, 0, "被移除的文档不该被扫描改写");
        let body: String = conn
            .query_row(
                "SELECT raw_asr_text FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(body, "第一版");
    }

    #[test]
    fn remove_library_disables_without_touching_documents() {
        let conn = mem();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.md"), "正文").unwrap();
        let lib = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        scan_library(&conn, lib, dir.path(), true).unwrap();

        remove_library(&conn, lib).unwrap();

        let libs = list_libraries(&conn).unwrap();
        assert_eq!(libs.len(), 1);
        assert!(!libs[0].enabled);
        let doc_lib: Option<i64> = conn
            .query_row(
                "SELECT library_id FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            doc_lib,
            Some(lib),
            "移除库不清文稿的 library_id（否则重挂载会重复入库）"
        );

        // 重新挂载复用同一行并重新启用
        let again = add_folder(&conn, &dir.path().to_string_lossy(), None).unwrap();
        assert_eq!(again, lib);
        assert!(list_libraries(&conn).unwrap()[0].enabled);
    }

    #[test]
    fn separate_libraries_do_not_collide_on_same_relative_path() {
        // 身份是 (library_id, doc_path)：两个库里同名文件是两条独立记录
        let conn = mem();
        let d1 = tempfile::tempdir().unwrap();
        let d2 = tempfile::tempdir().unwrap();
        std::fs::write(d1.path().join("same.md"), "A").unwrap();
        std::fs::write(d2.path().join("same.md"), "B").unwrap();

        let l1 = add_folder(&conn, &d1.path().to_string_lossy(), Some("L1")).unwrap();
        let l2 = add_folder(&conn, &d2.path().to_string_lossy(), Some("L2")).unwrap();
        scan_library(&conn, l1, d1.path(), true).unwrap();
        scan_library(&conn, l2, d2.path(), true).unwrap();

        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE source = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn list_libraries_reports_query_errors() {
        let conn = Connection::open_in_memory().unwrap();
        let err = list_libraries(&conn).unwrap_err();
        assert!(err.contains("文档库列表查询失败"), "{err}");
    }

    /// 测试用最小 docx：一个 ZIP，只有 `word/document.xml`。
    fn write_docx(dir: &Path, name: &str, xml: &str) -> PathBuf {
        use std::io::Write;
        let p = dir.join(name);
        let file = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(file);
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(xml.as_bytes()).unwrap();
        z.finish().unwrap();
        p
    }

    #[test]
    fn read_docx_rejects_decompressed_xml_above_limit() {
        let dir = tempfile::tempdir().unwrap();
        let body = "长".repeat(5000); // UTF-8 下 15 KB，压缩后很小
        let xml = format!(
            "<w:document><w:body><w:p><w:r><w:t>{body}</w:t></w:r></w:p></w:body></w:document>"
        );
        let p = write_docx(dir.path(), "big.docx", &xml);

        // 小上限模拟 ZIP 炸弹：压缩包本身远小于 128 MiB，但解压出来的 XML 超过上限。
        let err = read_docx_with_limit(&p, 1024).unwrap_err();
        assert!(err.contains("上限"), "超限应明确报错: {err}");
        // 同样内容的正常文档在默认上限下必须仍可读，不能误伤普通文档。
        let text = read_docx_with_limit(&p, MAX_DOCX_XML_BYTES).unwrap();
        assert!(text.contains("长长长"));
        assert!(read_docx(&p).is_ok());
    }
}
