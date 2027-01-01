//! VoiceDrawer · 声屉 —— 导出层
//!
//! # 架构
//!
//! ```text
//! VoiceDrawer 主程序
//!    │  组装 Markdown（含 YAML front matter）
//!    │  探测 pandoc + PDF 引擎 + CJK 字体
//!    ▼
//! pandoc CLI（用户自行安装）
//!    │  --lua-filter=<插件目录>/<id>/filter.lua
//!    │  --reference-doc=...  --pdf-engine=...
//!    ▼
//! docx / pdf / html / epub / odt / rtf / tex
//! ```
//!
//! # 三个不可省略的设计
//!
//! 1. **pandoc 不产 PDF**，它需要外挂 `--pdf-engine`
//! 2. **CJK 字体前置检查 + 导出后校验**——缺字体时 PDF 里的中文是**整段消失**
//!    而非乱码，静默失败比报错更糟
//! 3. **参数走 argv 数组不经 shell**，用户文稿内容只经文件/stdin 传递

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

use crate::types::{ExportEnvironment, ExporterPluginInfo};

/// 支持的导出格式
pub const SUPPORTED_FORMATS: &[&str] = &["md", "docx", "pdf", "html", "epub", "odt", "rtf", "tex"];

/// PDF 引擎优先级（typst 优先：单二进制、中文好、速度快）
pub const PDF_ENGINES: &[&str] = &[
    "typst",
    "xelatex",
    "weasyprint",
    "wkhtmltopdf",
    "tectonic",
    "context",
];

/// 导出临时目录守卫：离开作用域即删除。
///
/// 失败早退（命令组装出错、子进程失败、超时）同样会触发 `Drop`，
/// 旧实现只在成功路径手动 `remove_dir_all`，出错就留下临时文件。
struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 导出插件 manifest
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExporterManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(rename = "type", default = "default_exporter_type")]
    pub plugin_type: String,
    #[serde(default)]
    pub description: Option<String>,
    /// 主转换器（Lua filter）
    pub entry: String,
    #[serde(default)]
    pub supported_formats: Vec<String>,
    #[serde(default)]
    pub pdf_engines: Vec<String>,
    #[serde(default)]
    pub required_assets: serde_json::Value,
    #[serde(default)]
    pub optional_assets: serde_json::Value,
    #[serde(default)]
    pub metadata_contract: serde_json::Value,
    #[serde(default)]
    pub cjk_font_variables: serde_json::Value,
    #[serde(default)]
    pub signature: Option<String>,
}

fn default_exporter_type() -> String {
    "pandoc-exporter".to_string()
}

/// 导出器
pub struct Exporter {
    /// pandoc 可执行文件路径
    pandoc: PathBuf,
    /// 优先使用的 PDF 引擎
    pdf_engine: Option<String>,
    /// 超时（秒）
    timeout_secs: u64,
}

impl Exporter {
    /// 创建导出器
    pub fn new(pandoc: PathBuf, pdf_engine: Option<String>, timeout_secs: u64) -> Self {
        Self {
            pandoc,
            pdf_engine,
            timeout_secs,
        }
    }

    /// 查找 pandoc，并说明命中的是哪种来源。
    ///
    /// 顺序：**用户填写的自定义路径 → `PATH` 环境变量 → 导出插件目录自带的 pandoc**。
    /// 用户明确指定的路径优先级最高；没装系统 pandoc 时由 plus 导出插件自带的
    /// 那一份兜底，导出提示会说明用的是插件内置版本。返回的来源是机器码
    /// （`"configured"` / `"path"` / `"plugin"`），由前端翻译，不在后端写死中文。
    pub fn find_pandoc_with_source(configured: Option<&str>) -> Option<(PathBuf, &'static str)> {
        // ① 用户自定义路径（优先级最高——用户明确指定的）
        if let Some(p) = configured {
            let path = PathBuf::from(p);
            if path.is_file() {
                return Some((path, "configured"));
            }
        }
        // ② PATH 中查找
        let exe = if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        };
        if let Some(path_var) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join(exe);
                if candidate.is_file() {
                    return Some((candidate, "path"));
                }
            }
        }
        // ③ 导出插件内置（兜底：用户没装系统 pandoc 但插件自带了一份）
        if let Some(plugin_pandoc) = Self::find_plugin_bundled_pandoc() {
            return Some((plugin_pandoc, "plugin"));
        }
        None
    }

    /// 查找 pandoc：用户配置 > 系统 PATH > 插件内置。
    pub fn find_pandoc(configured: Option<&str>) -> Option<PathBuf> {
        Self::find_pandoc_with_source(configured).map(|(p, _)| p)
    }

    /// 在导出插件目录里找内置 pandoc（`<plugin>/bin/pandoc[.exe]`）。
    /// 第一个找到的就返回——通常只有一个插件。
    fn find_plugin_bundled_pandoc() -> Option<PathBuf> {
        let exe_name = if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        };
        for (root, _source) in plugin_roots() {
            let Ok(entries) = std::fs::read_dir(&root) else {
                continue;
            };
            for entry in entries.flatten() {
                let bin = entry.path().join("bin").join(exe_name);
                if bin.is_file() {
                    return Some(bin);
                }
            }
        }
        None
    }

    /// 检测单个插件目录里是否集成了 pandoc，返回相对路径（如 `bin/pandoc.exe`）。
    pub fn detect_bundled_pandoc(plugin_dir: &Path) -> Option<PathBuf> {
        let exe_name = if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        };
        let candidate = plugin_dir.join("bin").join(exe_name);
        if candidate.is_file() {
            Some(candidate)
        } else {
            None
        }
    }

    /// 获取 pandoc 版本。体检探测必须限时，超时/失败只留空版本，不拦截其他字段。
    pub fn pandoc_version(pandoc: &Path) -> Option<String> {
        let mut cmd = Command::new(pandoc);
        crate::proc::silent(&mut cmd);
        cmd.arg("--version");
        let out = run_with_timeout(cmd, crate::proc::VERSION_PROBE_TIMEOUT).ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        // 输出形如 "pandoc 3.2.1\n..."
        text.lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .map(|s| s.to_string())
    }

    /// 探测 PDF 引擎
    pub fn detect_pdf_engines() -> Vec<String> {
        crate::pdf_engine::availability().engines
    }

    /// 探测系统中文字体
    ///
    /// 返回 (是否有中文字体, 字体名)。
    pub fn detect_cjk_font() -> (bool, Option<String>) {
        #[cfg(target_os = "linux")]
        {
            // Linux 用 fontconfig 查询
            let mut cmd = Command::new("fc-list");
            crate::proc::silent(&mut cmd);
            cmd.args([":lang=zh", "family"]);
            if let Ok(out) = run_with_timeout(cmd, crate::proc::VERSION_PROBE_TIMEOUT) {
                if out.status.success() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    for line in text.lines() {
                        let family = line.split(',').next().unwrap_or("").trim();
                        if !family.is_empty() {
                            return (true, Some(family.to_string()));
                        }
                    }
                }
            }
            (false, None)
        }
        #[cfg(target_os = "macos")]
        {
            // macOS 自带 PingFang SC
            (true, Some("PingFang SC".into()))
        }
        #[cfg(target_os = "windows")]
        {
            // Windows 自带微软雅黑
            (true, Some("Microsoft YaHei".into()))
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
        {
            (false, None)
        }
    }

    /// 取推荐的中文字体名（无中文字体时返回 None）
    pub fn cjk_font_name() -> Option<String> {
        Self::detect_cjk_font().1
    }

    /// 组装导出环境体检结果
    pub fn probe_environment(configured_pandoc: Option<&str>) -> ExportEnvironment {
        let found = Self::find_pandoc_with_source(configured_pandoc);
        let pandoc_path = found.as_ref().map(|(p, _)| p.clone());
        let pandoc_source = found.as_ref().map(|(_, s)| s.to_string());
        let pandoc_version = pandoc_path.as_deref().and_then(Self::pandoc_version);
        let engine_scan = crate::pdf_engine::availability();
        let pdf_engines = engine_scan.engines;
        let pdf_engine_details = engine_scan.details;
        let (cjk_font, cjk_font_name) = Self::detect_cjk_font();

        let mut notes = Vec::new();
        notes.extend(engine_scan.notes);
        // 填了自定义路径但 PATH 里的 pandoc 先被命中：说清楚，免得用户以为配置没生效
        if pandoc_source.as_deref() == Some("path") {
            if let Some(custom) = configured_pandoc.map(str::trim).filter(|s| !s.is_empty()) {
                if !Path::new(custom).is_file() {
                    notes.push(
                        crate::warn::UserNotice::new("export.customPandocMissing")
                            .param("path", custom),
                    );
                }
            }
        }
        // 插件内置 pandoc：提示用户这是兜底方案，建议装系统级
        if pandoc_source.as_deref() == Some("plugin") {
            notes.push(crate::warn::UserNotice::new("export.pluginPandoc"));
        }
        if pandoc_path.is_none() {
            notes.push(crate::warn::UserNotice::new("export.pandocMissing"));
        } else if let Some(v) = &pandoc_version {
            if !v.starts_with("3.") && !v.starts_with("4.") {
                notes.push(
                    crate::warn::UserNotice::new("export.pandocOld").param("version", v.as_str()),
                );
            }
        }
        if pdf_engines.is_empty() {
            notes.push(crate::warn::UserNotice::new("export.noPdfEngine"));
        }
        if !cjk_font {
            notes.push(crate::warn::UserNotice::new("export.noCjkFont"));
        }
        // ffmpeg 只体检、不报警：目前没有任何功能依赖它，缺了也不影响转写与导出。
        // 放进 notes 会让用户以为「必须修」，所以只在面板那一行显示状态。
        let ffmpeg = crate::tools::probe_ffmpeg();

        ExportEnvironment {
            pandoc_path: pandoc_path.as_ref().map(|p| p.display().to_string()),
            pandoc_source,
            pandoc_version,
            pandoc_ok: pandoc_path.is_some(),
            pdf_engines,
            pdf_engine_details,
            cjk_font,
            cjk_font_name,
            ffmpeg_path: ffmpeg.as_ref().map(|f| f.path.display().to_string()),
            ffmpeg_version: ffmpeg.as_ref().and_then(|f| f.version.clone()),
            ffmpeg_ok: ffmpeg.as_ref().is_some_and(|f| f.version.is_some()),
            notes,
        }
    }

    /// 执行导出。
    ///
    /// `markdown` 为文稿正文，`metadata` 为 YAML front matter 的键值对。
    ///
    /// 返回 `(耗时毫秒, 警告列表)`。警告是「导出成功但产物可能不可用」的
    /// 情况（如系统缺 pdftotext 导致中文无法校验），调用方必须展示给用户。
    pub fn export(
        &self,
        markdown: &str,
        metadata: &[(String, String)],
        format: &str,
        output_path: &Path,
        plugin: Option<&ExporterManifest>,
        plugin_dir: Option<&Path>,
    ) -> Result<(u64, Vec<crate::warn::UserNotice>), String> {
        let fmt = format.to_lowercase();
        let mut warnings: Vec<crate::warn::UserNotice> = Vec::new();

        // md 直接序列化，不经 pandoc。
        // 但**选中插件时仍要走 pandoc** —— 否则 Lua filter、参考文档、
        // 模板与 css 全被跳过，插件装了等于没装。
        if fmt == "md" && plugin.is_none() {
            return self
                .export_markdown(markdown, metadata, output_path)
                .map(|ms| (ms, warnings));
        }

        if !SUPPORTED_FORMATS.contains(&fmt.as_str()) {
            return Err(format!("不支持的导出格式: {format}"));
        }

        // 每次导出独立临时目录：并发导出时不会互相覆盖 input.md，
        // 先完成者也不会删掉另一份仍在读取的目录。
        let tmp_dir = std::env::temp_dir().join(format!(
            "voicedrawer-export-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("创建临时目录失败: {e}"))?;
        // 成功、失败早退与 panic 都由守卫清理
        let _tmp_guard = TempDirGuard(tmp_dir.clone());
        let input = tmp_dir.join("input.md");
        let meta_file = tmp_dir.join("meta.yaml");

        let full = build_document(markdown, metadata);
        std::fs::write(&input, full.as_bytes()).map_err(|e| format!("写入临时文件失败: {e}"))?;
        let meta_yaml = build_metadata_yaml(metadata);
        std::fs::write(&meta_file, meta_yaml.as_bytes())
            .map_err(|e| format!("写入元数据失败: {e}"))?;

        // pandoc 的 writer 名是 `markdown`，并没有 `md` 这个别名
        // （`--to=md` 会以 "Unknown output format" 失败）
        let writer = if fmt == "md" {
            "markdown"
        } else {
            fmt.as_str()
        };

        // 组装命令（GUI 进程启动的控制台程序，必须显式 suppress 窗口）
        let mut cmd = Command::new(&self.pandoc);
        crate::proc::silent(&mut cmd);
        cmd.arg("--from=markdown+yaml_metadata_block+smart")
            .arg(format!("--to={writer}"))
            .arg("--standalone")
            .arg("--metadata-file")
            .arg(&meta_file)
            .arg("--output")
            .arg(output_path);

        // 插件资源
        //
        // 清单里的相对路径一律走 `plugin::resolve_within`：`Path::join` 遇到
        // 绝对路径会替换基路径、`..` 会原样保留，直接拼就能让 pandoc 加载到
        // 插件目录之外的 Lua / 模板。与 ASR / embedding 插件统一沙箱。
        if let (Some(man), Some(dir)) = (plugin, plugin_dir) {
            let entry = crate::plugin::resolve_within(dir, &man.entry)?;
            if entry.exists() && man.entry.ends_with(".lua") {
                cmd.arg("--lua-filter").arg(&entry);
            }
            // reference-doc
            if let Some(refdoc) = json_str(&man.optional_assets, "reference_doc") {
                let p = crate::plugin::resolve_within(dir, &refdoc)?;
                if p.exists() {
                    cmd.arg("--reference-doc").arg(&p);
                }
            }
            // html 模板与 css
            if let Some(tpl) = json_str(&man.optional_assets, "html_template") {
                let p = crate::plugin::resolve_within(dir, &tpl)?;
                if p.exists() {
                    cmd.arg("--template").arg(&p);
                }
            }
            if let Some(css) = json_str(&man.optional_assets, "css") {
                let p = crate::plugin::resolve_within(dir, &css)?;
                if p.exists() {
                    cmd.arg("--css").arg(&p);
                }
            }
        }

        // PDF 引擎
        if fmt == "pdf" {
            let resolved = crate::pdf_engine::resolve_engine(self.pdf_engine.as_deref())?;
            let engine = resolved.engine;
            let mut engine_arg = std::ffi::OsString::from("--pdf-engine=");
            engine_arg.push(&resolved.executable);
            cmd.arg(engine_arg);

            // CJK 字体变量（缺字体时 PDF 中文会整段消失）
            //
            // 这里**与是否选中插件无关**：早先整段被 `plugin.and_then(...)`
            // 包住，不选插件就一个字体变量都不加，PDF 里的中文直接消失。
            let (_, cjk_name) = Self::detect_cjk_font();
            if let Some(name) = cjk_name {
                let var = cjk_font_variable(plugin, &engine);
                cmd.arg(format!("--variable={var}:{name}"));
            } else if contains_cjk(markdown) {
                warnings.push(crate::warn::UserNotice::new("export.cjkFontMissing"));
            }
        }

        cmd.arg(&input);

        // 执行（不经 shell）
        let start = std::time::Instant::now();
        let output = run_with_timeout(cmd, std::time::Duration::from_secs(self.timeout_secs))
            .map_err(|e| format!("执行 pandoc 失败: {e}"))?;
        let elapsed = start.elapsed().as_millis() as u64;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(translate_pandoc_error(&stderr));
        }

        if !output_path.exists() {
            return Err("pandoc 未生成输出文件".into());
        }

        // PDF 产物校验：中文整段消失是静默失败，必须提示
        if fmt == "pdf" && contains_cjk(markdown) {
            warnings.extend(verify_pdf_cjk(output_path)?);
        }

        Ok((elapsed, warnings))
    }

    /// 直接导出 Markdown（不经 pandoc）
    fn export_markdown(
        &self,
        markdown: &str,
        metadata: &[(String, String)],
        output_path: &Path,
    ) -> Result<u64, String> {
        let start = std::time::Instant::now();
        let content = build_document(markdown, metadata);
        // 换行符随操作系统
        let content = if cfg!(windows) {
            content.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            content
        };
        // UTF-8 无 BOM
        std::fs::write(output_path, content.as_bytes())
            .map_err(|e| format!("写入 Markdown 失败: {e}"))?;
        Ok(start.elapsed().as_millis() as u64)
    }
}

/// 组装完整文档（正文 + YAML front matter）
pub fn build_document(markdown: &str, metadata: &[(String, String)]) -> String {
    let yaml = build_metadata_yaml(metadata);
    if yaml.trim().is_empty() {
        markdown.to_string()
    } else {
        format!("---\n{yaml}---\n\n{markdown}")
    }
}

/// 生成 YAML front matter
pub fn build_metadata_yaml(metadata: &[(String, String)]) -> String {
    let mut out = String::new();
    for (k, v) in metadata {
        if v.is_empty() {
            continue;
        }
        // 简单转义：双引号包裹并转义内部引号
        let escaped = v.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!("{k}: \"{escaped}\"\n"));
    }
    out
}

/// 从 JSON 值取字符串字段
fn json_str(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}

/// 决定把检测到的中文字体塞进哪个 pandoc 变量。
///
/// 插件的 `cjk_font_variables` 是 **引擎 → 变量名** 的映射
/// （`{"typst":"mainfont","xelatex":"CJKmainfont"}`）；没有插件或插件没写这个
/// 引擎时用引擎的默认变量名。字体名**始终来自系统探测**，不硬编码。
pub fn cjk_font_variable(plugin: Option<&ExporterManifest>, engine: &str) -> String {
    plugin
        .and_then(|m| json_str(&m.cjk_font_variables, engine))
        .unwrap_or_else(|| default_cjk_variable(engine))
}

/// 各 PDF 引擎的默认中文字体变量名
fn default_cjk_variable(engine: &str) -> String {
    if engine.eq_ignore_ascii_case("typst") {
        "mainfont".to_string()
    } else {
        "CJKmainfont".to_string()
    }
}

/// 查找可执行文件（跨平台）
pub fn which(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        // Windows 下补 .exe
        #[cfg(target_os = "windows")]
        {
            let candidate = dir.join(format!("{name}.exe"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// 执行命令并带超时
///
/// **必须显式 pipe stdout/stderr**：`Command` 默认继承父进程句柄，
/// 不 pipe 时 `Output` 里的 stdout/stderr 永远是空的 —— 表现为
/// 「pandoc 转换失败：」后面什么都没有，用户完全不知道哪里错了。
/// 两个管道各开一个线程读走，避免子进程写满管道后阻塞、等不到退出。
pub(crate) fn run_with_timeout(
    mut cmd: Command,
    timeout: std::time::Duration,
) -> std::io::Result<std::process::Output> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn()?;
    // 主程序退出时由 proc::kill_all_children 统一终止；正常结束时守卫自动注销。
    let _guard = crate::proc::ChildGuard::new(Some(child.id()));

    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_reader = std::thread::spawn(move || {
        if let Some(p) = stdout_pipe.as_mut() {
            // 有上限读取：pandoc 或 Lua 过滤器的异常输出不能把内存打满
            let (buf, _) = crate::plugin::read_capped(p, crate::plugin::STDOUT_LIMIT_BYTES)
                .unwrap_or_default();
            return buf;
        }
        Vec::new()
    });
    let stderr_reader = std::thread::spawn(move || {
        if let Some(p) = stderr_pipe.as_mut() {
            let (mut buf, truncated) =
                crate::plugin::read_capped(p, crate::plugin::STDERR_LIMIT_BYTES)
                    .unwrap_or_default();
            if truncated {
                // 明确标注，否则用户会以为这就是全部报错
                buf.extend_from_slice(b"\n[output truncated]");
            }
            return buf;
        }
        Vec::new()
    });

    // 轮询等待，超时则强杀
    let start = std::time::Instant::now();
    let status = loop {
        match child.try_wait()? {
            Some(status) => break status,
            None => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "外部程序执行超时",
                    ));
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    };

    Ok(std::process::Output {
        status,
        stdout: stdout_reader.join().unwrap_or_default(),
        stderr: stderr_reader.join().unwrap_or_default(),
    })
}

/// 把 pandoc 的 stderr 翻译成用户可读提示
pub fn translate_pandoc_error(stderr: &str) -> String {
    let lower = stderr.to_lowercase();

    if lower.contains("cjkmainfont") || lower.contains("font") && lower.contains("not found") {
        return format!("PDF 导出失败：缺少字体配置。{stderr}");
    }
    if lower.contains("pdf-engine") || lower.contains("pdflatex") && lower.contains("not found") {
        return format!("PDF 引擎不可用。{stderr}");
    }
    if lower.contains("lua") && lower.contains("error") {
        return format!("导出插件的 Lua 过滤器执行出错。{stderr}");
    }
    if lower.contains("template") && lower.contains("not found") {
        return format!("导出模板缺失。{stderr}");
    }
    if lower.contains("unterminated") || lower.contains("yaml") {
        return format!("文稿的 YAML 元数据格式有误。{stderr}");
    }

    // 只返回 stderr 尾部，避免过长
    let tail: String = stderr
        .chars()
        .rev()
        .take(800)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("pandoc 转换失败：{tail}")
}

/// 校验 PDF 是否包含可提取的中文。
///
/// 缺 CJK 字体时，PDF 里的中文是**整段消失**（不是乱码），只看文件大小
/// 完全拦不住 —— 这正是文档里把它列为硬约束的原因。
///
/// 用可选的 `pdftotext`（poppler）抽取文本：
/// - 抽不到中文 → 返回 `Err`（产物不可用，不能报成功）；
/// - 环境没有 `pdftotext` → 返回一条「未校验」警告，**绝不假装通过**；
/// - 抽取失败/超时 → 同样以警告返回，并说明原因。
pub fn verify_pdf_cjk(path: &Path) -> Result<Vec<crate::warn::UserNotice>, String> {
    use crate::warn::UserNotice;
    const CJK_MISSING: &str = "PDF 中未提取到中文：系统可能缺少 CJK 字体，中文已整段消失。\
                               请安装 Noto CJK 字体后重新导出。";

    let meta = std::fs::metadata(path).map_err(|e| format!("无法读取导出的 PDF：{e}"))?;
    if meta.len() < 200 {
        return Err("导出的 PDF 文件异常（内容为空或过小）".into());
    }

    // 与文稿库扫描共用同一套 pdftotext 调用与严格解码：同为 60 秒、同一
    // `-nopgbrk` 参数、同一 UTF-8 / 8 MiB 截断判断，避免两处行为漂移。
    match crate::docs::read_pdf_detailed(path) {
        Ok(text) if text.chars().any(is_cjk) => Ok(Vec::new()),
        Ok(_) | Err(crate::docs::PdfReadError::Empty) => Err(CJK_MISSING.into()),
        Err(crate::docs::PdfReadError::ToolMissing) => {
            Ok(vec![UserNotice::new("export.verifyNoPdftotext")])
        }
        Err(
            err @ (crate::docs::PdfReadError::Exit { .. }
            | crate::docs::PdfReadError::TooLarge
            | crate::docs::PdfReadError::NotUtf8),
        ) => Ok(vec![
            UserNotice::new("export.verifyFailed").param("detail", err.to_string()),
        ]),
        Err(
            err @ (crate::docs::PdfReadError::Timeout(_) | crate::docs::PdfReadError::Spawn(_)),
        ) => Ok(vec![
            UserNotice::new("export.verifyError").param("detail", err.to_string()),
        ]),
    }
}

/// 是否包含 CJK 字符（汉字 / 假名 / 谚文）。
///
/// 用于判断「这份文稿需不需要中文字体/PDF 校验」，不参与分词。
pub fn contains_cjk(text: &str) -> bool {
    text.chars().any(is_cjk)
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3400..=0x4DBF      // CJK 扩展 A
        | 0x4E00..=0x9FFF    // CJK 统一表意文字
        | 0xF900..=0xFAFF    // 兼容表意文字
        | 0x3040..=0x30FF    // 平假名 / 片假名
        | 0xAC00..=0xD7AF    // 谚文音节
    )
}

/// 导出插件的候选根目录，**顺序即优先级**：用户数据目录 → 程序自带目录。
pub fn plugin_roots() -> Vec<(PathBuf, &'static str)> {
    crate::plugins::roots(crate::plugins::PluginKind::Exporter)
        .into_iter()
        .map(|r| (r.path, r.source.as_str()))
        .collect()
}

/// 扫描全部插件根目录（同 id 以用户目录为准）
pub fn scan_all_exporters() -> Vec<ExporterPluginInfo> {
    let mut out: Vec<ExporterPluginInfo> = Vec::new();
    for (dir, source) in plugin_roots() {
        for plugin in scan_exporter_plugins(&dir, source) {
            if out.iter().any(|p| p.id == plugin.id) {
                continue;
            }
            out.push(plugin);
        }
    }
    out
}

/// 按 id 定位插件（先用户目录、再程序自带目录）。
pub fn locate_exporter(id: &str) -> Option<(ExporterManifest, PathBuf)> {
    let roots: Vec<PathBuf> = plugin_roots().into_iter().map(|(d, _)| d).collect();
    find_exporter(&roots, id)
}

/// 在若干插件根目录中查找插件。
///
/// 逐个子目录读 `manifest.json`，按 **manifest id** 或 **目录名** 匹配。
/// 早先 `export_file` 直接拿界面传来的 id 当**目录名**拼路径
/// （`…/exporters/<manifest.id>`），而 manifest id 是 `voicedrawer.meeting-exporter`、
/// 目录名是 `meeting-exporter` —— 插件永远读不到，且是静默忽略。
///
/// 含 `/`、`\`、`..` 的 id 一律拒绝，防止拼出数据目录之外的路径。
pub fn find_exporter(roots: &[PathBuf], id: &str) -> Option<(ExporterManifest, PathBuf)> {
    let id = id.trim();
    if id.is_empty() || id.contains('/') || id.contains('\\') || id.contains("..") {
        return None;
    }

    for root in roots {
        if std::fs::read_dir(root).is_err() {
            continue;
        }
        // 先认 manifest id，再退而求其次认目录名；同一根目录内不再继续找
        let mut by_dir_name: Option<(ExporterManifest, PathBuf)> = None;
        for dir in crate::plugins::plugin_dirs(root) {
            let Ok(text) = std::fs::read_to_string(dir.join("manifest.json")) else {
                continue;
            };
            let Ok(man) = serde_json::from_str::<ExporterManifest>(&text) else {
                continue;
            };
            if man.id == id {
                return Some((man, dir));
            }
            let dir_name = dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if by_dir_name.is_none() && dir_name == id {
                by_dir_name = Some((man, dir));
            }
        }
        if by_dir_name.is_some() {
            return by_dir_name;
        }
    }
    None
}

/// 扫描一个导出插件目录
///
/// `source` 标记来源：`"user"`（数据目录）或 `"bundled"`（随程序发行）。
pub fn scan_exporter_plugins(dir: &Path, source: &str) -> Vec<ExporterPluginInfo> {
    let mut out = Vec::new();
    for path in crate::plugins::plugin_dirs(dir) {
        let manifest_path = path.join("manifest.json");

        match std::fs::read_to_string(&manifest_path)
            .ok()
            .and_then(|t| serde_json::from_str::<ExporterManifest>(&t).ok())
        {
            Some(man) => {
                // 条目路径也要过沙箱检查：插件页展示与「能不能用」必须一致，
                // 不能让 `../evil.lua` 在列表里显示成一个正常路径
                let resolved = crate::plugin::resolve_within(&path, &man.entry);
                let (entry_path, entry_exists, error) = match resolved {
                    Ok(p) => {
                        let exists = p.exists();
                        let err = (!exists).then(|| format!("主转换器缺失: {}", man.entry));
                        (p, exists, err)
                    }
                    // 越界条目不展示成可用路径；`manifest.json` 只是占位，
                    // 真正原因在 `error` 里
                    Err(e) => (path.join("manifest.json"), false, Some(e)),
                };
                // 检测插件目录里是否集成了 pandoc（bin/pandoc[.exe]）
                let bundled_pandoc = Exporter::detect_bundled_pandoc(&path)
                    .map(|p| p.strip_prefix(&path).unwrap_or(&p).display().to_string());
                // plus 集成包 = 插件自带 pandoc；否则运行时来自系统环境
                let runtime_mode = if bundled_pandoc.is_some() {
                    "bundled"
                } else {
                    "system"
                }
                .to_string();
                out.push(ExporterPluginInfo {
                    id: man.id,
                    name: man.name,
                    version: man.version,
                    description: man.description,
                    entry_path: entry_path.display().to_string(),
                    entry_exists,
                    runtime_mode,
                    supported_formats: man.supported_formats,
                    source: source.to_string(),
                    error,
                    bundled_pandoc,
                });
            }
            None => out.push(ExporterPluginInfo {
                id: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                version: "?".into(),
                description: None,
                entry_path: manifest_path.display().to_string(),
                entry_exists: false,
                runtime_mode: String::new(),
                supported_formats: Vec::new(),
                source: source.to_string(),
                error: Some("manifest.json 解析失败".into()),
                bundled_pandoc: None,
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 子进程的 stderr 必须被收集到 —— 否则失败时只能给用户一句空话
    #[test]
    fn run_with_timeout_captures_stderr() {
        #[cfg(windows)]
        let cmd = {
            let mut c = Command::new("cmd");
            c.args(["/c", "echo oops 1>&2 & exit 3"]);
            c
        };
        #[cfg(unix)]
        let cmd = {
            let mut c = Command::new("sh");
            c.args(["-c", "echo oops >&2; exit 3"]);
            c
        };
        let out = run_with_timeout(cmd, std::time::Duration::from_secs(10)).unwrap();
        assert!(!out.status.success(), "退出码应为非零");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("oops"),
            "stderr 未被捕获：{:?}",
            out.stderr
        );
    }

    /// 版本探测/外部进程调用必须把超时变成可处理的错误，而不是永久等待。
    #[test]
    fn run_with_timeout_kills_a_hanging_child() {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args([
            "--exact",
            "export::tests::sleep_child_for_timeout_test",
            "--ignored",
            "--nocapture",
        ]);
        let timeout = run_with_timeout(cmd, std::time::Duration::from_millis(200))
            .expect_err("挂起的子进程必须在 200ms 后以超时错误返回");
        assert_eq!(timeout.kind(), std::io::ErrorKind::TimedOut);
    }

    #[test]
    #[ignore = "helper process for run_with_timeout_kills_a_hanging_child"]
    fn sleep_child_for_timeout_test() {
        std::thread::sleep(std::time::Duration::from_secs(30));
    }

    #[test]
    fn metadata_yaml_escapes_quotes() {
        let meta = vec![("title".to_string(), "他说\"你好\"".to_string())];
        let yaml = build_metadata_yaml(&meta);
        assert!(yaml.contains("\\\""));
        assert!(!yaml.contains("他说\""));
    }

    #[test]
    fn metadata_yaml_skips_empty() {
        let meta = vec![
            ("title".to_string(), "标题".to_string()),
            ("empty".to_string(), String::new()),
        ];
        let yaml = build_metadata_yaml(&meta);
        assert!(yaml.contains("title"));
        assert!(!yaml.contains("empty"));
    }

    #[test]
    fn document_has_front_matter() {
        let doc = build_document("正文内容", &[("title".into(), "标题".into())]);
        assert!(doc.starts_with("---\n"));
        assert!(doc.contains("title: \"标题\""));
        assert!(doc.ends_with("正文内容"));
    }

    #[test]
    fn document_without_metadata_has_no_front_matter() {
        let doc = build_document("正文", &[]);
        assert_eq!(doc, "正文");
    }

    #[test]
    fn error_translation_detects_font_issue() {
        let err = translate_pandoc_error("! Package fontspec Error: CJKmainfont not found");
        assert!(err.contains("字体"));
    }

    #[test]
    fn error_translation_detects_pdf_engine() {
        let err = translate_pandoc_error("pdf-engine typst not found");
        assert!(err.contains("PDF 引擎"));
    }

    #[test]
    fn error_translation_falls_back_to_stderr() {
        let err = translate_pandoc_error("something went wrong");
        assert!(err.contains("something went wrong"));
    }

    #[test]
    fn scan_empty_dir_returns_empty() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scan_exporter_plugins(dir.path(), "user").is_empty());
    }

    #[test]
    fn scan_reads_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let plug = dir.path().join("test-exporter");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{
            "schema_version":1,"id":"t","name":"测试","version":"1.0.0",
            "type":"pandoc-exporter","entry":"filter.lua","supported_formats":["docx"]
        }"#,
        )
        .unwrap();
        std::fs::write(plug.join("filter.lua"), "return {}").unwrap();

        let plugins = scan_exporter_plugins(dir.path(), "user");
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "t");
        assert_eq!(plugins[0].source, "user");
        assert!(plugins[0].entry_exists);
        assert!(plugins[0].error.is_none());
    }

    #[test]
    fn scan_flags_missing_entry() {
        let dir = tempfile::tempdir().unwrap();
        let plug = dir.path().join("broken");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{
            "schema_version":1,"id":"b","name":"坏","version":"1.0.0",
            "type":"pandoc-exporter","entry":"missing.lua"
        }"#,
        )
        .unwrap();
        let plugins = scan_exporter_plugins(dir.path(), "user");
        assert_eq!(plugins.len(), 1);
        assert!(!plugins[0].entry_exists);
        assert!(plugins[0].error.is_some());
    }

    #[test]
    fn scan_reports_runtime_mode_from_bundled_pandoc() {
        let dir = tempfile::tempdir().unwrap();
        make_plugin(dir.path(), "thin", "thin");
        let plus = dir.path().join("plus");
        std::fs::create_dir_all(plus.join("bin")).unwrap();
        std::fs::write(
            plus.join("manifest.json"),
            r#"{"schema_version":1,"id":"plus","name":"集成","version":"1.0.0","type":"pandoc-exporter","entry":"filter.lua"}"#,
        )
        .unwrap();
        std::fs::write(plus.join("filter.lua"), "return {}").unwrap();
        let pandoc = plus.join("bin").join(if cfg!(windows) {
            "pandoc.exe"
        } else {
            "pandoc"
        });
        std::fs::write(&pandoc, b"x").unwrap();

        let plugins = scan_exporter_plugins(dir.path(), "user");
        let thin = plugins.iter().find(|p| p.id == "thin").unwrap();
        assert_eq!(thin.runtime_mode, "system");
        assert!(thin.bundled_pandoc.is_none());
        let plus_info = plugins.iter().find(|p| p.id == "plus").unwrap();
        assert_eq!(plus_info.runtime_mode, "bundled");
        assert!(plus_info.bundled_pandoc.is_some());
    }

    #[test]
    fn scan_rejects_entry_path_escape() {
        // 清单写 `../evil.lua` 不能越出插件目录：与 ASR / embedding 插件同一套沙箱
        let dir = tempfile::tempdir().unwrap();
        let plug = dir.path().join("evil");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{
            "schema_version":1,"id":"e","name":"越界","version":"1.0.0",
            "type":"pandoc-exporter","entry":"../evil.lua"
        }"#,
        )
        .unwrap();
        let plugins = scan_exporter_plugins(dir.path(), "user");
        assert_eq!(plugins.len(), 1);
        assert!(!plugins[0].entry_exists);
        let err = plugins[0].error.as_deref().unwrap_or_default();
        assert!(err.contains("越出"), "越界条目必须给出原因: {err}");
    }

    /// 造一个插件目录：`<root>/<dirname>/manifest.json`
    fn make_plugin(root: &Path, dirname: &str, id: &str) {
        let dir = root.join(dirname);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            format!(
                r#"{{"schema_version":1,"id":"{id}","name":"测试","version":"1.0.0",
                    "type":"pandoc-exporter","entry":"filter.lua"}}"#
            ),
        )
        .unwrap();
        std::fs::write(dir.join("filter.lua"), "return {}").unwrap();
    }

    #[test]
    fn find_exporter_matches_manifest_id() {
        // 界面传的是 manifest id，插件目录名却是短名 —— 早期版本直接拿 id
        // 当目录名拼路径，于是永远找不到插件。
        let dir = tempfile::tempdir().unwrap();
        make_plugin(
            dir.path(),
            "meeting-exporter",
            "voicedrawer.meeting-exporter",
        );

        let roots = vec![dir.path().to_path_buf()];
        let (man, path) = find_exporter(&roots, "voicedrawer.meeting-exporter").unwrap();
        assert_eq!(man.id, "voicedrawer.meeting-exporter");
        assert_eq!(path.file_name().unwrap(), "meeting-exporter");
    }

    #[test]
    fn find_exporter_matches_directory_name() {
        let dir = tempfile::tempdir().unwrap();
        make_plugin(
            dir.path(),
            "meeting-exporter",
            "voicedrawer.meeting-exporter",
        );
        let roots = vec![dir.path().to_path_buf()];
        let found = find_exporter(&roots, "meeting-exporter");
        assert!(found.is_some(), "目录名也应能定位插件");
    }

    #[test]
    fn find_exporter_rejects_path_traversal() {
        let dir = tempfile::tempdir().unwrap();
        make_plugin(
            dir.path(),
            "meeting-exporter",
            "voicedrawer.meeting-exporter",
        );
        let roots = vec![dir.path().to_path_buf()];
        for id in ["../meeting-exporter", "..\\meeting-exporter", "a/b", ""] {
            assert!(find_exporter(&roots, id).is_none(), "应拒绝 id: {id}");
        }
    }

    #[test]
    fn find_exporter_prefers_first_root() {
        // 用户目录优先于程序自带目录：用户改过的版本要生效
        let user = tempfile::tempdir().unwrap();
        let bundled = tempfile::tempdir().unwrap();
        make_plugin(
            user.path(),
            "meeting-exporter",
            "voicedrawer.meeting-exporter",
        );
        make_plugin(
            bundled.path(),
            "meeting-exporter",
            "voicedrawer.meeting-exporter",
        );

        let roots = vec![user.path().to_path_buf(), bundled.path().to_path_buf()];
        let (_, path) = find_exporter(&roots, "voicedrawer.meeting-exporter").unwrap();
        assert!(path.starts_with(user.path()));
    }

    #[test]
    fn cjk_variable_defaults_by_engine() {
        // 没有插件时也要给出正确的变量名：typst 用 mainfont，其余用 CJKmainfont
        assert_eq!(cjk_font_variable(None, "typst"), "mainfont");
        assert_eq!(cjk_font_variable(None, "xelatex"), "CJKmainfont");
        assert_eq!(cjk_font_variable(None, "weasyprint"), "CJKmainfont");
    }

    #[test]
    fn cjk_variable_follows_manifest_mapping() {
        let man: ExporterManifest = serde_json::from_str(
            r#"{"schema_version":1,"id":"x","name":"x","version":"1","entry":"f.lua",
                "cjk_font_variables":{"typst":"mainfont","xelatex":"CJKmainfont"}}"#,
        )
        .unwrap();
        assert_eq!(cjk_font_variable(Some(&man), "typst"), "mainfont");
        assert_eq!(cjk_font_variable(Some(&man), "xelatex"), "CJKmainfont");
        // 插件没写这个引擎 → 退回默认
        assert_eq!(
            cjk_font_variable(Some(&man), "typst-unknown"),
            "CJKmainfont"
        );
    }

    #[test]
    fn contains_cjk_covers_han_kana_hangul_only() {
        assert!(contains_cjk("会议纪要"));
        assert!(contains_cjk("ミーティング"));
        assert!(contains_cjk("회의록"));
        assert!(!contains_cjk("Meeting notes"));
        assert!(!contains_cjk("Ünicode ümlaut"));
    }

    #[test]
    fn markdown_export_writes_file() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("t.md");
        let exp = Exporter::new(PathBuf::from("pandoc"), None, 60);
        exp.export_markdown("正文", &[("title".into(), "标题".into())], &out)
            .unwrap();
        let content = std::fs::read_to_string(&out).unwrap();
        assert!(content.contains("正文"));
        assert!(content.contains("标题"));
    }
}
