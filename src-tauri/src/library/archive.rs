//! VoiceDrawer · 声屉 —— 归档命名
//!
//! # 规则（PRD §3.1.5）
//!
//! ```text
//! {YYYYMMDD_HHMMSS}_{location}_{topic}_{speakers}.{ext}
//! ```
//!
//! `ext` 取**源文件扩展名**（小写），只有内置录音才默认 `wav`。
//! 归档只改名、不转码：把 mp3 改成 `.wav` 会让播放器按 WAV 解码而失败。
//!
//! - 只允许 `[a-zA-Z0-9_]`，其余剔除（中文由上游转拼音，这里再兜底）
//! - 长度预算：location ≤16，topic ≤40，speakers ≤40，**总长 ≤120**（含扩展名）
//! - 空字段回落：location/topic → `auto`，speakers → `unknown`
//! - 冲突时追加 `_2` / `_3` 后缀
//!
//! # 关于 location
//!
//! V1.0 写「location：自动提取」，但从音频内容自动定位地点不可靠且涉及隐私。
//! 此处固定为：**用户填写，否则 `auto`**，不做自动定位。

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::config::ArchiveStrategy;

/// 字段长度预算
pub const LOCATION_MAX: usize = 16;
pub const TOPIC_MAX: usize = 40;
pub const SPEAKERS_MAX: usize = 40;
/// 文件名总长上限（含扩展名）
pub const FILENAME_MAX: usize = 120;

/// 把中文转成无声调拼音，其他非 ASCII 字符剔除。
///
/// PRD §9.1 要求「中文转拼音后按 `[a-zA-Z0-9_]` 过滤」。拼音按字拆分，
/// 例如「项目会议」→ `xiang_mu_hui_yi`；不做分词，避免引入词典与歧义。
pub fn romanize(input: &str) -> String {
    use pinyin::ToPinyin;

    let mut out = String::new();
    for ch in input.chars() {
        if ch.is_ascii() {
            // 空格与连字符在 sanitize 阶段会被剔除，先转成下划线，
            // 否则 "周会 sync" 会粘成 "zhou_huisync"
            if ch.is_ascii_whitespace() || ch == '-' {
                out.push('_');
            } else {
                out.push(ch);
            }
        } else if let Some(p) = ch.to_pinyin() {
            // 汉字之间用下划线分隔，避免多个音节粘成一个不可读的词
            if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
            out.push_str(p.plain());
        } else if ch.is_whitespace() || ch == '-' {
            out.push('_');
        }
    }
    out
}

/// 过滤为合法文件名字符：只保留 `[a-zA-Z0-9_]`
pub fn sanitize_field(input: &str) -> String {
    input
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

/// 处理单个字段：转拼音 → 过滤 → 截断 → 空值回落
fn field(input: &str, max: usize, fallback: &str) -> String {
    let cleaned = sanitize_field(&romanize(input));
    let trimmed: String = cleaned.chars().take(max).collect();
    let trimmed = trimmed.trim_matches('_').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// 生成归档文件名（不含目录）。
///
/// `ts` 为 Unix 秒（本地时区）。`ext` 为源文件扩展名（不含点），
/// 非法或为空时回落 `wav`；大小写统一为小写。
pub fn build_archive_name(
    ts: i64,
    location: &str,
    topic: &str,
    speakers: &str,
    ext: &str,
) -> String {
    let dt = chrono::DateTime::from_timestamp(ts, 0)
        .map(|d| d.with_timezone(&chrono::Local))
        .unwrap_or_else(chrono::Local::now);
    let stamp = dt.format("%Y%m%d_%H%M%S").to_string();

    let location = field(location, LOCATION_MAX, "auto");
    let topic = field(topic, TOPIC_MAX, "auto");
    let speakers = field(speakers, SPEAKERS_MAX, "unknown");
    let suffix = format!(".{}", normalize_ext(ext));

    let mut name = format!("{stamp}_{location}_{topic}_{speakers}{suffix}");

    // 总长兜底：从 speakers 起向前截断
    if name.len() > FILENAME_MAX {
        // 保留时间戳与 location，重建
        let head = format!("{stamp}_{location}");
        let mut budget = FILENAME_MAX.saturating_sub(head.len() + 1 + suffix.len());
        // topic 优先，其次 speakers
        let mut t = topic.clone();
        let mut s = speakers.clone();
        if t.len() > budget {
            t = t.chars().take(budget).collect();
            s = String::new();
        } else {
            budget = budget.saturating_sub(t.len() + 1);
            s = s.chars().take(budget).collect();
        }
        let mut rebuilt = format!("{head}_{t}");
        if !s.is_empty() {
            rebuilt.push('_');
            rebuilt.push_str(&s);
        }
        rebuilt.push_str(&suffix);
        name = rebuilt;
    }

    name
}

/// 从源文件路径取归档扩展名：只保留 ASCII 字母数字，小写，空/非法回落 `wav`。
pub fn extension_of(src: &Path) -> String {
    let raw = src.extension().and_then(|e| e.to_str()).unwrap_or("");
    normalize_ext(raw)
}

fn normalize_ext(ext: &str) -> String {
    let cleaned: String = ext
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    if cleaned.is_empty() {
        "wav".to_string()
    } else {
        cleaned
    }
}

/// 取一个尚未被占用的目标路径，并**原子地占位**（创建 0 字节文件）。
///
/// 旧实现只做 `exists()` 检查再复制，两个归档 / 导出同时选中同一个名字时
/// 后写的那份会把前一份覆盖掉。`create_new` 由文件系统保证互斥，抢不到就
/// 试下一个后缀。
///
/// 调用方必须往返回的占位文件里写内容（复制 / pandoc 输出都会截断覆盖）；
/// 写失败要删掉占位文件，别留下空壳。
pub fn unique_path(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let (stem, ext) = match name.rfind('.') {
        Some(i) => (&name[..i], &name[i..]),
        None => (name, ""),
    };

    let mut n = 1u32;
    loop {
        let file_name = if n == 1 {
            name.to_string()
        } else if n > 9999 {
            // 兜底：用时间戳避免死循环
            format!("{stem}_{}{ext}", chrono::Utc::now().timestamp())
        } else {
            format!("{stem}_{n}{ext}")
        };
        let candidate = dir.join(&file_name);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if n >= 9999 {
                    return Err(format!(
                        "归档目录中同名文件过多，无法生成新名字: {}",
                        dir.display()
                    ));
                }
                n += 1;
            }
            Err(e) => {
                return Err(format!("创建文件失败（{}）: {e}", candidate.display()));
            }
        }
    }
}

/// 把源文件归档到 `dir`。
///
/// - `move_original = false`：复制，原文件保留。
/// - `move_original = true`：优先 `rename`（同盘瞬时完成）；跨盘时退回
///   「复制 + 删除原文件」，删不掉就把副本清掉并报错，避免留下半套状态。
pub fn archive_file(
    src: &Path,
    dir: &Path,
    desired_name: &str,
    move_original: bool,
) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err(format!("原始录音不存在: {}", src.display()));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("创建归档目录失败: {e}"))?;
    // 原子占位：同一秒两段同主题录音同时归档时不会抢到同一个名字
    let dest = unique_path(dir, desired_name)?;

    if !move_original {
        copy_to(src, &dest)?;
        return Ok(dest);
    }

    move_into_placeholder(src, &dest)?;
    Ok(dest)
}

/// 把 `src` 移进已经由 [`unique_path`] 原子占好的 `dest`。
///
/// 不能先删占位再 rename：删占位到 rename 之间有空窗，别的并发归档
/// 的 `create_new` 会抢到同一名字，随后被这里的 rename / 跨盘复制覆盖。
/// 直接 `rename` 覆盖占位本身是原子的（Unix rename；Windows MoveFileEx
/// REPLACE_EXISTING），占位从开始到完成始终归本次调用所有。
/// 跨盘等 rename 失败时占位仍在，复制进占位再删源即可。
fn move_into_placeholder(src: &Path, dest: &Path) -> Result<(), String> {
    if std::fs::rename(src, dest).is_ok() {
        return Ok(());
    }
    // 跨盘 / 权限差异时 rename 会失败：改用复制 + 删除；占位仍是我们的，安全。
    copy_to(src, dest)?;
    if let Err(e) = std::fs::remove_file(src) {
        let _ = std::fs::remove_file(dest);
        return Err(format!("移动归档失败（无法删除原文件）: {e}"));
    }
    Ok(())
}

fn copy_to(src: &Path, dest: &Path) -> Result<(), String> {
    // 先写到同目录临时文件再 rename 覆盖占位：复制中途崩溃/断电时，
    // 归档目录里最多留一个临时文件，不会出现顶着正式文件名 .wav 的半截文件。
    let parent = dest
        .parent()
        .ok_or_else(|| format!("归档目标没有父目录: {}", dest.display()))?;
    let base = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archive".to_string());
    let tmp = parent.join(format!(".{base}.tmp-{}", uuid::Uuid::new_v4().simple()));

    let fail = |e: String| {
        let _ = std::fs::remove_file(&tmp);
        let _ = std::fs::remove_file(dest);
        Err(e)
    };
    match std::fs::copy(src, &tmp) {
        Ok(_) => {
            if let Ok(f) = std::fs::OpenOptions::new().write(true).open(&tmp) {
                let _ = f.sync_all();
            }
            match std::fs::rename(&tmp, dest) {
                Ok(()) => Ok(()),
                Err(e) => fail(format!("复制录音到归档目录失败: {e}")),
            }
        }
        Err(e) => fail(format!("复制录音到归档目录失败: {e}")),
    }
}

/// 一次归档的「已决策、待执行」状态。
///
/// 拆成「读库 → 搬文件 → 写库」三步，是为了**搬文件时不占数据库锁**：
/// 一段几百 MB 的录音复制可能要好几秒，占着全局锁会让整个界面卡住。
#[derive(Debug, Clone)]
pub struct ArchiveJob {
    pub uuid: String,
    pub src: PathBuf,
    pub dir: PathBuf,
    pub name: String,
    /// 是否真的移动原文件（外部导入恒为 `false`）
    pub move_original: bool,
    /// 读库时的内容版本；提交时用来确认录音没有被重新扫描/删除
    pub content_hash: String,
}

/// 第一步：读库并决定怎么归档。**必须快速返回**，只做查询与目录计算。
///
/// 返回 `Ok(None)` 表示按策略跳过（未开启 / 已归档且文件仍在）。
pub fn prepare_archive(
    conn: &Connection,
    archive_dir: &Path,
    strategy: ArchiveStrategy,
    uuid: &str,
) -> Result<Option<ArchiveJob>, String> {
    if strategy == ArchiveStrategy::None {
        return Ok(None);
    }

    type Row = (
        String,         // source_type
        String,         // raw_file_path
        Option<String>, // archive_file_path
        i64,            // created_at
        Option<String>, // location
        Option<String>, // topic
        Option<String>, // speakers
        Option<String>, // transcript title
        String,         // content_hash
    );

    let row: Row = conn
        .query_row(
            "SELECT source_type, raw_file_path, archive_file_path, created_at,
                    location, topic, speakers,
                    (SELECT title FROM transcript
                      WHERE recording_uuid = recording.uuid LIMIT 1),
                    content_hash
               FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                ))
            },
        )
        .optional()
        .map_err(|e| format!("查询录音归档信息失败: {e}"))?
        .ok_or_else(|| format!("录音不存在: {uuid}"))?;

    let (
        source_type,
        raw_path,
        existing_archive,
        created_at,
        location,
        topic,
        speakers,
        title,
        content_hash,
    ) = row;

    // 幂等：已经归档且文件还在 → 什么都不做。文件被用户删掉则重新归档，
    // 并先清掉悬空路径，避免这次归档失败后库里仍指向不存在的文件。
    if let Some(path) = existing_archive.as_deref().filter(|p| !p.is_empty()) {
        if Path::new(path).is_file() {
            return Ok(None);
        }
        let _ = conn.execute(
            "UPDATE recording SET archive_file_path = NULL WHERE uuid = ?1",
            rusqlite::params![uuid],
        );
    }

    let src = Path::new(&raw_path);
    if !src.is_file() {
        let msg = format!("原始录音不存在: {raw_path}");
        record_archive_error(conn, uuid, &msg);
        return Err(msg);
    }

    // topic 优先取用户 / 整理产出的字段；为空时退回文稿标题，仍为空则 auto。
    let topic = topic
        .filter(|t| !t.trim().is_empty())
        .or_else(|| title.filter(|t| !t.trim().is_empty()))
        .unwrap_or_default();
    let name = build_archive_name(
        created_at,
        location.as_deref().unwrap_or(""),
        &topic,
        speakers.as_deref().unwrap_or(""),
        &extension_of(src),
    );

    // Move 只对内置录音生效：外部导入的文件属于用户自己的目录，
    // 搬走会让扫描把同一段音频当新文件重新入库。
    let move_original = strategy == ArchiveStrategy::Move && source_type == "internal";

    Ok(Some(ArchiveJob {
        uuid: uuid.to_string(),
        src: src.to_path_buf(),
        dir: archive_dir.to_path_buf(),
        name,
        move_original,
        content_hash,
    }))
}

/// 第二步：搬文件。**不接触数据库**，耗时都在这里。
pub fn run_archive(job: &ArchiveJob) -> Result<PathBuf, String> {
    archive_file(&job.src, &job.dir, &job.name, job.move_original)
}

/// 第三步：把归档结果写进数据库。失败时把文件系统回滚到操作前。
pub fn commit_archive(conn: &Connection, job: &ArchiveJob, dest: &Path) -> Result<(), String> {
    let dest_str = dest.to_string_lossy().to_string();
    let now = chrono::Utc::now().timestamp();
    let result = if job.move_original {
        conn.execute(
            "UPDATE recording
                SET raw_file_path = ?1, archive_file_path = ?1,
                    archive_error = NULL, updated_at = ?2
              WHERE uuid = ?3 AND content_hash = ?4",
            rusqlite::params![dest_str, now, job.uuid, job.content_hash],
        )
    } else {
        conn.execute(
            "UPDATE recording
                SET archive_file_path = ?1, archive_error = NULL, updated_at = ?2
              WHERE uuid = ?3 AND content_hash = ?4",
            rusqlite::params![dest_str, now, job.uuid, job.content_hash],
        )
    };

    let stale = match &result {
        Ok(0) => true,
        Ok(_) => return Ok(()),
        Err(_) => false,
    };

    // 0 行时先确认录音是否还在：记录已删除时，move 策略不能把文件放回扫描目录，
    // 否则下一次扫描会把用户已经删除的录音当成新文件重新入库。
    let row_exists = if stale {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM recording WHERE uuid = ?1)",
            rusqlite::params![job.uuid],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(true)
    } else {
        true
    };

    if stale && !row_exists {
        if job.move_original {
            return Err(format!(
                "归档期间录音已删除，已取消本次归档并保留归档副本: {}",
                dest.display()
            ));
        }
        let _ = std::fs::remove_file(dest);
        return Err(format!("归档期间录音已删除，已取消本次归档: {}", job.uuid));
    }

    // 0 行（录音已被删除，或 content_hash 已被重新扫描改掉）和写库失败一样，
    // 都要把文件系统回到操作前，避免留下孤儿副本或覆盖新版本的路径。
    let rollback_err = rollback_archive_files(job, dest).err();

    if stale {
        // 过期任务不要给已经变了的新版本写 archive_error。
        let mut msg = format!("归档期间录音已变更或删除，已取消本次归档: {}", job.uuid);
        if let Some(rb) = rollback_err {
            msg.push_str(&format!("（回滚失败: {rb}）"));
        }
        return Err(msg);
    }
    let mut msg = format!(
        "归档成功但数据库更新失败: {}",
        result.expect_err("非 0 行且未返回成功，只能是 Err")
    );
    if let Some(rb) = rollback_err {
        msg.push_str(&format!("（回滚失败: {rb}）"));
    }
    record_archive_error(conn, &job.uuid, &msg);
    Err(msg)
}

/// 把归档产生的文件变更恢复到操作前。返回错误时由调用方决定如何上报；
/// 回滚失败时尽量不覆盖已存在的新源文件，保留归档副本避免丢音频。
pub fn rollback_archive_files(job: &ArchiveJob, dest: &Path) -> Result<(), String> {
    if job.move_original {
        if job.src.exists() {
            return Err(format!(
                "原路径已存在其他文件，归档副本保留在 {}",
                dest.display()
            ));
        }
        if std::fs::rename(dest, &job.src).is_ok() {
            return Ok(());
        }
        // 跨盘移动时 rename 回不去，退回「复制 + 删除副本」
        if let Err(e) = std::fs::copy(dest, &job.src) {
            let _ = std::fs::remove_file(&job.src);
            return Err(format!(
                "恢复原文件失败: {e}；归档副本保留在 {}",
                dest.display()
            ));
        }
        if let Err(e) = std::fs::remove_file(dest) {
            return Err(format!(
                "原文件已恢复，但清理归档副本失败: {e}（{}）",
                dest.display()
            ));
        }
        Ok(())
    } else {
        match std::fs::remove_file(dest) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("清理归档副本失败: {e}（{}）", dest.display())),
        }
    }
}

/// 归档一条录音（数据库 + 文件系统），把三步串起来。
///
/// **调用时机**：整理成功、录音状态已置为 `success` 之后。归档失败只写
/// `archive_error`，绝不改动 `status` / `error_msg` —— 音频归档失败不该
/// 让已经完成的转写和纪要看起来失败。
///
/// 返回 `Ok(None)` 表示按策略跳过（未开启 / 已归档且文件仍在）。
pub fn archive_recording(
    conn: &Connection,
    archive_dir: &Path,
    strategy: ArchiveStrategy,
    uuid: &str,
) -> Result<Option<PathBuf>, String> {
    let job = match prepare_archive(conn, archive_dir, strategy, uuid)? {
        Some(j) => j,
        None => return Ok(None),
    };
    let dest = match run_archive(&job) {
        Ok(p) => p,
        Err(e) => {
            record_archive_error(conn, uuid, &e);
            return Err(e);
        }
    };
    commit_archive(conn, &job, &dest)?;
    Ok(Some(dest))
}

pub fn record_archive_error(conn: &Connection, uuid: &str, message: &str) {
    let _ = conn.execute(
        "UPDATE recording SET archive_error = ?1, updated_at = ?2 WHERE uuid = ?3",
        rusqlite::params![message, chrono::Utc::now().timestamp(), uuid],
    );
}

/// 导出文件名的清洗（用于导出文件名，规则见 §9.2）
///
/// - 中文界面：保留中文、英文、数字、常见标点（去除 `\ / : * ? " < > \|`）
/// - 英文界面：保留英文字母、数字、下划线；中文转拼音
pub fn sanitize_export_name(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').trim();
    if cleaned.is_empty() {
        "transcript".to_string()
    } else {
        cleaned.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_name_format() {
        let name = build_archive_name(
            1_764_000_000,
            "office",
            "project_meeting",
            "zhang_san",
            "wav",
        );
        assert!(name.ends_with(".wav"));
        assert!(name.contains("_office_"));
        assert!(name.contains("_project_meeting_"));
        assert!(name.contains("_zhang_san.wav"));
        // 前 15 位是时间戳
        assert_eq!(&name[..15], &name[..15]);
        assert!(name[..8].chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn archive_name_keeps_source_extension() {
        // 归档只改名不转码：mp3 源必须仍是 .mp3，否则播放器按 WAV 解码会失败
        let mp3 = build_archive_name(0, "office", "weekly", "sp", "mp3");
        assert!(mp3.ends_with(".mp3"), "实际 {mp3}");
        let flac = build_archive_name(0, "", "", "", "FLAC");
        assert!(flac.ends_with(".flac"), "实际 {flac}");
        // 无扩展名 / 非法扩展名回落 wav
        assert!(build_archive_name(0, "", "", "", "").ends_with(".wav"));
        assert!(build_archive_name(0, "", "", "", "../x").ends_with(".x"));
        // 长名截断后仍保留真实扩展名
        let long = "x".repeat(200);
        let name = build_archive_name(0, &long, &long, &long, "m4a");
        assert!(name.ends_with(".m4a"), "实际 {name}");
        assert!(name.len() <= FILENAME_MAX, "实际长度 {}", name.len());
    }

    #[test]
    fn extension_of_reads_lowercased_suffix() {
        assert_eq!(extension_of(Path::new("/tmp/a.MP3")), "mp3");
        assert_eq!(extension_of(Path::new("/tmp/a.m4a")), "m4a");
        assert_eq!(extension_of(Path::new("/tmp/a")), "wav");
        assert_eq!(extension_of(Path::new("/tmp/a.")), "wav");
    }

    #[test]
    fn archive_name_filters_illegal_chars() {
        let name = build_archive_name(0, "off ice!", "meeting, notes", "zhang san", "wav");
        assert!(!name.contains(' '));
        assert!(!name.contains(','));
        assert!(!name.contains('!'));
        // 只保留字母数字下划线（时间戳除外也是数字下划线）
        let body = name.trim_end_matches(".wav");
        assert!(body.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    }

    #[test]
    fn archive_name_fallbacks() {
        let name = build_archive_name(0, "", "", "", "wav");
        assert!(name.contains("_auto_"));
        assert!(name.contains("_unknown.wav"));
    }

    #[test]
    fn archive_name_respects_length_budget() {
        let long = "x".repeat(200);
        let name = build_archive_name(0, &long, &long, &long, "wav");
        assert!(name.len() <= FILENAME_MAX, "实际长度 {}", name.len());
    }

    #[test]
    fn archive_name_location_budget() {
        let name = build_archive_name(0, &"a".repeat(50), "topic", "sp", "wav");
        // location 被截到 16
        let parts: Vec<&str> = name.trim_end_matches(".wav").split('_').collect();
        // 时间戳含下划线：20200101_010101 + location + topic + speakers
        assert_eq!(parts.len(), 5);
        assert_eq!(parts[2].len(), LOCATION_MAX);
    }

    #[test]
    fn unique_path_adds_suffix() {
        let dir = tempfile::tempdir().unwrap();
        let p = unique_path(dir.path(), "a.wav").unwrap();
        assert_eq!(p.file_name().unwrap(), "a.wav");
        // 占位文件真实存在，下一次自然落到 _2
        assert!(p.exists());
        let p2 = unique_path(dir.path(), "a.wav").unwrap();
        assert_eq!(p2.file_name().unwrap(), "a_2.wav");
        let p3 = unique_path(dir.path(), "a.wav").unwrap();
        assert_eq!(p3.file_name().unwrap(), "a_3.wav");
    }

    #[test]
    fn export_name_strips_reserved_chars() {
        let out = sanitize_export_name("a/b:c*d?e\"f<g>h|i");
        assert!(!out.contains('/'));
        assert!(!out.contains(':'));
        assert!(!out.contains('*'));
        assert!(!out.contains('|'));
    }

    #[test]
    fn export_name_empty_falls_back() {
        assert_eq!(sanitize_export_name(""), "transcript");
        assert_eq!(sanitize_export_name("   "), "transcript");
    }

    #[test]
    fn romanize_converts_chinese_to_ascii_pinyin() {
        let out = romanize("项目会议");
        assert!(out.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        assert_eq!(out, "xiang_mu_hui_yi");
        // 中英混排：英文原样保留
        assert_eq!(romanize("周会 sync"), "zhou_hui_sync");
    }

    #[test]
    fn archive_name_uses_pinyin_for_chinese_topic() {
        let name = build_archive_name(0, "北京", "项目会议", "张三", "wav");
        let body = name.trim_end_matches(".wav");
        assert!(body.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
        assert!(name.contains("_bei_jing_"), "实际 {name}");
        assert!(name.contains("_xiang_mu_hui_yi_"), "实际 {name}");
        assert!(name.contains("_zhang_san.wav"), "实际 {name}");
    }

    fn insert_recording(
        conn: &Connection,
        uuid: &str,
        source_type: &str,
        raw: &str,
        status: &str,
        title: Option<&str>,
    ) {
        conn.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at)
             VALUES (?1, ?2, ?3, 'h', 1, 0, ?4, 1_700_000_000, 1_700_000_000)",
            rusqlite::params![uuid, source_type, raw, status],
        )
        .unwrap();
        if let Some(t) = title {
            conn.execute(
                "INSERT INTO transcript (uuid, recording_uuid, title, edit_content, created_at, updated_at)
                 VALUES (?1, ?2, ?3, '', 0, 0)",
                rusqlite::params![format!("t-{uuid}"), uuid, t],
            )
            .unwrap();
        }
    }

    fn archive_path(conn: &Connection, uuid: &str) -> (Option<String>, Option<String>, String) {
        conn.query_row(
            "SELECT archive_file_path, archive_error, raw_file_path
               FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    }

    #[test]
    fn archive_copy_keeps_source_and_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("raw.wav");
        std::fs::write(&src, b"audio").unwrap();
        let dest_dir = work.path().join("archive");

        insert_recording(
            &conn,
            "r1",
            "external",
            src.to_str().unwrap(),
            "success",
            Some("周会"),
        );

        let out = archive_recording(&conn, &dest_dir, ArchiveStrategy::Copy, "r1")
            .unwrap()
            .expect("应生成归档");
        assert!(out.is_file());
        assert!(src.is_file(), "复制策略必须保留原文件");

        let (archived, err, raw) = archive_path(&conn, "r1");
        assert_eq!(archived.as_deref(), Some(out.to_str().unwrap()));
        assert!(err.is_none());
        assert_eq!(raw, src.to_str().unwrap());

        // 再次归档：已有文件 → 跳过
        assert!(
            archive_recording(&conn, &dest_dir, ArchiveStrategy::Copy, "r1")
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn archive_move_moves_internal_but_copies_external() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let dest_dir = work.path().join("archive");

        let internal = work.path().join("internal.wav");
        std::fs::write(&internal, b"a").unwrap();
        insert_recording(
            &conn,
            "ri",
            "internal",
            internal.to_str().unwrap(),
            "success",
            None,
        );
        let out = archive_recording(&conn, &dest_dir, ArchiveStrategy::Move, "ri")
            .unwrap()
            .unwrap();
        assert!(out.is_file());
        assert!(!internal.exists(), "内置录音应被移动");
        let (archived, _, raw) = archive_path(&conn, "ri");
        assert_eq!(raw, out.to_str().unwrap());
        assert_eq!(archived.as_deref(), Some(out.to_str().unwrap()));

        let external = work.path().join("external.wav");
        std::fs::write(&external, b"b").unwrap();
        insert_recording(
            &conn,
            "re",
            "external",
            external.to_str().unwrap(),
            "success",
            None,
        );
        archive_recording(&conn, &dest_dir, ArchiveStrategy::Move, "re")
            .unwrap()
            .unwrap();
        assert!(external.is_file(), "外部录音即使选了 Move 也必须保留");
        let (archived, _, raw) = archive_path(&conn, "re");
        assert_eq!(raw, external.to_str().unwrap());
        assert!(archived.is_some());
    }

    #[test]
    fn archive_none_is_noop_and_missing_source_records_error() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("gone.wav");
        insert_recording(
            &conn,
            "r1",
            "external",
            src.to_str().unwrap(),
            "success",
            None,
        );

        assert!(
            archive_recording(
                &conn,
                &work.path().join("archive"),
                ArchiveStrategy::None,
                "r1"
            )
            .unwrap()
            .is_none()
        );

        let err = archive_recording(
            &conn,
            &work.path().join("archive"),
            ArchiveStrategy::Copy,
            "r1",
        )
        .unwrap_err();
        assert!(err.contains("不存在"), "实际 {err}");
        let (archived, archive_err, _) = archive_path(&conn, "r1");
        assert!(archived.is_none());
        assert!(archive_err.unwrap().contains("不存在"));
    }

    #[test]
    fn archive_rebuilds_when_previous_archive_file_is_gone() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("raw.wav");
        std::fs::write(&src, b"audio").unwrap();
        insert_recording(
            &conn,
            "r1",
            "external",
            src.to_str().unwrap(),
            "success",
            None,
        );

        // 模拟上一次归档文件被用户删掉
        conn.execute(
            "UPDATE recording SET archive_file_path = ?1 WHERE uuid = 'r1'",
            rusqlite::params![work.path().join("missing.wav").to_str().unwrap()],
        )
        .unwrap();

        let out = archive_recording(
            &conn,
            &work.path().join("archive"),
            ArchiveStrategy::Copy,
            "r1",
        )
        .unwrap()
        .expect("归档文件丢失时应重新生成");
        assert!(out.is_file());
    }

    #[test]
    fn archive_copy_rolls_back_when_recording_hash_changed_midflight() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("raw.wav");
        std::fs::write(&src, b"audio").unwrap();
        insert_recording(
            &conn,
            "r1",
            "external",
            src.to_str().unwrap(),
            "success",
            None,
        );
        let dest_dir = work.path().join("archive");

        // 读库（prepare）→ 复制文件（run）期间，重新扫描发现文件内容变了。
        let job = prepare_archive(&conn, &dest_dir, ArchiveStrategy::Copy, "r1")
            .unwrap()
            .expect("应生成归档任务");
        let dest = run_archive(&job).unwrap();
        assert!(dest.is_file());
        conn.execute(
            "UPDATE recording SET content_hash = 'h2', archive_error = NULL WHERE uuid = 'r1'",
            [],
        )
        .unwrap();

        let err = commit_archive(&conn, &job, &dest).unwrap_err();
        assert!(err.contains("变更"), "实际: {err}");
        assert!(!dest.exists(), "版本已变时不得保留本次归档副本");
        let (archived, archive_err, _) = archive_path(&conn, "r1");
        assert!(
            archived.is_none(),
            "新版本的 archive_file_path 不得指向旧副本"
        );
        assert!(archive_err.is_none(), "过期的归档失败不应记到新版本上");
    }

    #[test]
    fn archive_move_does_not_resurrect_deleted_source_midflight() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("internal.wav");
        std::fs::write(&src, b"audio").unwrap();
        insert_recording(
            &conn,
            "ri",
            "internal",
            src.to_str().unwrap(),
            "success",
            None,
        );
        let dest_dir = work.path().join("archive");

        let job = prepare_archive(&conn, &dest_dir, ArchiveStrategy::Move, "ri")
            .unwrap()
            .expect("应生成归档任务");
        let dest = run_archive(&job).unwrap();
        assert!(!src.exists(), "移动策略应已搬走内置录音");
        // 文件搬走后、写库前，录音记录被删除：UPDATE 0 行，不能静默成功。
        conn.execute("DELETE FROM recording WHERE uuid = 'ri'", [])
            .unwrap();

        let err = commit_archive(&conn, &job, &dest).unwrap_err();
        assert!(err.contains("删除") || err.contains("取消"), "实际: {err}");
        assert!(
            !src.exists(),
            "记录已删除时不得把归档文件放回扫描目录，否则会被当新录音重新入库"
        );
        assert!(dest.is_file(), "音频不能丢失：归档副本应保留在原归档路径");
    }

    #[test]
    fn archive_commit_db_error_rolls_back_files_and_records_error() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let work = tempfile::tempdir().unwrap();
        let src = work.path().join("internal.wav");
        std::fs::write(&src, b"audio").unwrap();
        insert_recording(
            &conn,
            "ri",
            "internal",
            src.to_str().unwrap(),
            "success",
            None,
        );
        let dest_dir = work.path().join("archive");

        let job = prepare_archive(&conn, &dest_dir, ArchiveStrategy::Move, "ri")
            .unwrap()
            .expect("应生成归档任务");
        let dest = run_archive(&job).unwrap();
        conn.execute(
            "CREATE TRIGGER fail_archive_update BEFORE UPDATE OF archive_file_path ON recording
             BEGIN SELECT RAISE(ABORT, 'boom'); END",
            [],
        )
        .unwrap();

        let err = commit_archive(&conn, &job, &dest).unwrap_err();
        assert!(err.contains("数据库更新失败"), "实际: {err}");
        assert!(src.is_file(), "数据库写失败必须恢复原文件");
        assert!(!dest.exists(), "回滚后归档目录不应留下副本");
        let (archived, archive_err, raw) = archive_path(&conn, "ri");
        assert!(archived.is_none());
        assert_eq!(raw, src.to_str().unwrap());
        assert!(archive_err.unwrap_or_default().contains("数据库更新失败"));
    }

    #[test]
    fn copy_failure_cleans_placeholder_and_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let dest = unique_path(dir.path(), "a.wav").unwrap();
        let missing = dir.path().join("missing.wav");

        assert!(copy_to(&missing, &dest).is_err());

        let left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert!(left.is_empty(), "失败后不应留下占位/临时文件: {left:?}");
    }

    #[test]
    fn archive_move_replaces_its_own_placeholder_without_pre_delete() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.wav");
        let dest = dir.path().join("archived.wav");
        std::fs::write(&src, b"real audio bytes").unwrap();
        // 模拟 unique_path 原子占好的 dest（create_new 出的空占位文件）。
        std::fs::File::create(&dest).unwrap();

        move_into_placeholder(&src, &dest).unwrap();

        assert_eq!(std::fs::read(&dest).unwrap(), b"real audio bytes");
        assert!(!src.exists(), "移动归档后源文件应被删除");
    }
}
