//! VoiceDrawer · 声屉 —— 录音库增量扫描
//!
//! # 核心：stat 优先
//!
//! V1.0 规定扫描时「读取文件：md5值、文件字节大小、文件修改时间」，**MD5 在前**。
//! 1 小时录音 = 115MB，默认 30s 轮询意味着每文件每 30 秒全量读盘哈希，会打满磁盘。
//!
//! 正确顺序：
//!
//! ```text
//! 1. stat() → size + mtime
//! 2. 无记录            → 新增记录，算哈希，建任务
//! 3. 有记录且未变      → 跳过，不读文件内容
//! 4. 有记录且有变      → 算哈希
//!    ├─ 哈希相同       → 只更新 mtime（触碰），不重新处理
//!    └─ 哈希不同       → 判定变更，重置状态，重新入队
//! ```
//!
//! 哈希算法用 **BLAKE3**（比 MD5 快一个数量级，抗碰撞更强）。

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{Connection, OptionalExtension};

use crate::types::ScanSummary;

/// 支持的音频后缀
pub const AUDIO_EXTENSIONS: &[&str] = &["wav", "mp3", "m4a", "opus", "flac", "ogg", "aac", "wma"];

/// 扫描时访问数据库的最小接口。
///
/// 生产环境传 `Mutex<Connection>`：目录遍历、`stat`、BLAKE3 哈希都在锁外，
/// 只有「查已有记录」与「写回结果」两段取短锁。单测直接传 `&Connection`。
pub trait ScanStore {
    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String>;
}

impl ScanStore for Connection {
    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        f(self)
    }
}

impl ScanStore for Mutex<Connection> {
    fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> Result<T, String>) -> Result<T, String> {
        let conn = self.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        f(&conn)
    }
}

/// 扫描器
pub struct Scanner<'a, S: ScanStore + ?Sized = Connection> {
    store: &'a S,
    /// 入库后是否自动排队 ASR。关闭时只写录音记录，由用户手动触发转写——
    /// 「录音入库」与「转写」是两个独立环节，不该被扫描强行串起来。
    auto_asr: bool,
    /// 额外排除的目录（测试或调用方显式指定）；归档目录始终自动排除
    exclude: Option<std::path::PathBuf>,
}

impl<'a, S: ScanStore + ?Sized> Scanner<'a, S> {
    /// 创建扫描器（默认**只入库不转写**，与配置默认值一致）
    pub fn new(store: &'a S) -> Self {
        Self {
            store,
            auto_asr: false,
            exclude: None,
        }
    }

    /// 指定是否在入库后自动创建 ASR 任务
    pub fn with_auto_asr(mut self, auto: bool) -> Self {
        self.auto_asr = auto;
        self
    }

    /// 额外排除一个目录（归档目录无需指定，已自动排除）
    pub fn with_exclude(mut self, dir: impl Into<std::path::PathBuf>) -> Self {
        self.exclude = Some(dir.into());
        self
    }

    /// 扫描一个库目录。
    ///
    /// 单个文件出错（权限、损坏等）不会中断整轮扫描，错误记入 `errors`。
    pub fn scan_library(
        &self,
        library_id: i64,
        root: &Path,
        recursive: bool,
    ) -> Result<ScanSummary, String> {
        if !root.exists() {
            return Err(format!("目录不存在: {}", root.display()));
        }
        if !root.is_dir() {
            return Err(format!("不是目录: {}", root.display()));
        }

        // 双保险：即使调用方误把文档库 id 传进来（如「开始处理」曾不过滤 media_kind），
        // 也绝不能用音频规则扫描文档目录并覆盖其扫描状态。
        let media_kind: Option<String> = self.store.with_conn(|conn| {
            conn.query_row(
                "SELECT media_kind FROM library WHERE id = ?1",
                rusqlite::params![library_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("查询库类型失败: {e}"))
        })?;
        match media_kind.as_deref() {
            Some("audio") => {}
            Some(other) => {
                return Err(format!(
                    "不是录音库：library id={library_id} (media_kind={other})"
                ));
            }
            None => return Err(format!("录音库不存在: {library_id}")),
        }

        let mut summary = ScanSummary {
            library_id,
            scanned: 0,
            added: 0,
            changed: 0,
            skipped: 0,
            missing: 0,
            skipped_links: 0,
            warnings: Vec::new(),
            errors: Vec::new(),
        };

        // 视频识别依赖外部 ffmpeg：缺工具时禁用（跳过并提示），不做静默兜底
        let ffmpeg_available = crate::audio::ffmpeg::available();
        let mut skipped_videos = 0usize;

        // 归档目录必须排除：把数据目录（或其父目录）挂成录音库时，
        // `assets/archive` 下的副本会被当成新录音再扫一遍，还能再归档一次。
        let mut excludes: Vec<std::path::PathBuf> = Vec::new();
        if let Some(d) = &self.exclude {
            excludes.push(d.clone());
        }
        if let Ok(d) = crate::paths::archive_audio_dir() {
            excludes.push(d);
        }

        let mut visited: std::collections::HashSet<String> = std::collections::HashSet::new();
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
                // 不跟随符号链接：目录链接可能成环，文件链接可能指向库外。
                // 静默跳过让人以为文件丢了，这里计数并在扫描摘要里提示。
                summary.skipped_links += 1;
                continue;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            if excludes.iter().any(|x| path.starts_with(x)) {
                continue;
            }
            let video = crate::audio::ffmpeg::is_video_file(path);
            if !is_audio_file(path) && !video {
                continue;
            }
            if video && !ffmpeg_available {
                skipped_videos += 1;
                continue;
            }
            visited.insert(path.display().to_string());
            summary.scanned += 1;
            if let Err(e) = self.scan_file(library_id, path, &mut summary) {
                summary.errors.push(format!("{}: {e}", path.display()));
            }
        }

        // 遍历结束后再判「文件已从库中消失」：只能看本轮没遇到、且磁盘上
        // 确实不存在的记录，非递归扫描漏掉的子目录文件不能误标。
        summary.missing = self.mark_missing(library_id, &visited)?;

        if !ffmpeg_available {
            summary
                .warnings
                .push("未检测到 ffmpeg：视频识别已禁用（需安装 ffmpeg/ffprobe）".to_string());
            if skipped_videos > 0 {
                summary.warnings.push(format!(
                    "已跳过 {skipped_videos} 个视频文件（未安装 ffmpeg，无法提取音轨）"
                ));
            }
        }

        Ok(summary)
    }

    /// 把「记录还在、文件已不在磁盘」的录音标记为 `missing`。
    ///
    /// 标记后界面显示「文件已丢失」，批量处理不再反复往错误列表里塞
    /// 「录音文件不存在」。文件恢复后再扫一次会自动回到 `pending`。
    fn mark_missing(
        &self,
        library_id: i64,
        visited: &std::collections::HashSet<String>,
    ) -> Result<usize, String> {
        let rows: Vec<(i64, String)> = self.store.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, raw_file_path FROM recording
                     WHERE library_id = ?1 AND status <> 'missing'",
                )
                .map_err(|e| format!("查询录音记录失败: {e}"))?;
            let it = stmt
                .query_map(rusqlite::params![library_id], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| format!("查询录音记录失败: {e}"))?;
            Ok(it.filter_map(Result::ok).collect())
        })?;

        // stat 放在锁外：上万条记录的库逐条检查会很慢，别拖住其他命令
        let gone: Vec<i64> = rows
            .into_iter()
            .filter(|(_, p)| !visited.contains(p) && !Path::new(p).exists())
            .map(|(id, _)| id)
            .collect();
        if gone.is_empty() {
            return Ok(0);
        }

        let now = chrono::Utc::now().timestamp();
        self.store.with_conn(|conn| {
            let tx = conn
                .unchecked_transaction()
                .map_err(|e| format!("开启事务失败: {e}"))?;
            for id in &gone {
                tx.execute(
                    "UPDATE recording SET status = 'missing', updated_at = ?1 WHERE id = ?2",
                    rusqlite::params![now, id],
                )
                .map_err(|e| format!("标记文件丢失失败: {e}"))?;
            }
            tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;
            Ok(gone.len())
        })
    }

    /// 扫描单个文件（stat 优先，哈希在锁外）
    ///
    /// 锁只包住「查已有记录」与「写回结果」两段；可能持续数秒的文件哈希
    /// 不持锁 —— 大库首次扫描时列表与任务轮询仍然可用。
    fn scan_file(
        &self,
        library_id: i64,
        path: &Path,
        summary: &mut ScanSummary,
    ) -> Result<(), String> {
        let meta = std::fs::metadata(path).map_err(|e| format!("读取元数据失败: {e}"))?;
        let size = meta.len() as i64;
        // mtime 统一为 Unix 毫秒：同一秒内、同字节数的内容替换必须能被 stat 识别，
        // 截断成秒会永久误判为 Skip。只用于变更检测，不参与展示。
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let path_str = path.display().to_string();
        let now = chrono::Utc::now().timestamp();

        // ① 短锁：读已有记录。uuid、旧归档路径与状态一并取出，避免后续再查。
        struct Existing {
            id: i64,
            size: i64,
            mtime: i64,
            hash: String,
            uuid: String,
            archive: Option<String>,
            status: String,
        }
        let existing: Option<Existing> = self.store.with_conn(|conn| {
            conn.query_row(
                "SELECT id, file_size, mtime, content_hash, uuid, archive_file_path, status
                 FROM recording
                 WHERE library_id = ?1 AND raw_file_path = ?2",
                rusqlite::params![library_id, &path_str],
                |r| {
                    Ok(Existing {
                        id: r.get(0)?,
                        size: r.get(1)?,
                        mtime: r.get(2)?,
                        hash: r.get(3)?,
                        uuid: r.get(4)?,
                        archive: r.get(5)?,
                        status: r.get(6)?,
                    })
                },
            )
            .optional()
            .map_err(|e| format!("查询记录失败: {e}"))
        })?;

        // ② 无锁：需要时才读文件算哈希
        enum Plan {
            Skip,
            /// 文件曾被标记为「丢失」，现在又出现了：只把状态恢复
            Restore {
                id: i64,
            },
            Touch {
                id: i64,
            },
            Add {
                uuid: String,
                hash: String,
                ignored: bool,
                reason: Option<String>,
            },
            Changed {
                id: i64,
                uuid: String,
                hash: String,
                stale_archive: Option<String>,
                ignored: bool,
                reason: Option<String>,
            },
        }
        let plan = match existing {
            None => Plan::Add {
                uuid: uuid::Uuid::new_v4().to_string(),
                hash: hash_file(path)?,
                ignored: false,
                reason: None,
            },
            Some(old) => {
                if old.size == size && old.mtime == mtime {
                    if old.status == "missing" {
                        Plan::Restore { id: old.id }
                    } else {
                        Plan::Skip
                    }
                } else {
                    let hash = hash_file(path)?;
                    if hash == old.hash {
                        // 内容相同，仅元数据变了（触碰）
                        Plan::Touch { id: old.id }
                    } else {
                        Plan::Changed {
                            id: old.id,
                            uuid: old.uuid,
                            hash,
                            stale_archive: old.archive,
                            ignored: false,
                            reason: None,
                        }
                    }
                }
            }
        };

        // 视频文件：新增 / 内容变了时做一次简单音轨检测（未变的文件不重复跑 ffmpeg）。
        // 无音轨 / 空音轨 / 静音 → 入库但自动忽略（进忽略清单）、不送转写。
        let plan = match plan {
            Plan::Add { uuid, hash, .. } => {
                let (ignored, reason) = video_verdict(path)?;
                Plan::Add {
                    uuid,
                    hash,
                    ignored,
                    reason,
                }
            }
            Plan::Changed {
                id,
                uuid,
                hash,
                stale_archive,
                ..
            } => {
                let (ignored, reason) = video_verdict(path)?;
                Plan::Changed {
                    id,
                    uuid,
                    hash,
                    stale_archive,
                    ignored,
                    reason,
                }
            }
            other => other,
        };

        // ③ 短锁：写回结果，并在同一锁内完成任务入队
        enum Outcome {
            Added,
            Changed,
            Skipped,
        }
        let (outcome, stale_to_remove) = self.store.with_conn(|conn| {
            let mut stale_to_remove = None;
            let outcome = match plan {
                Plan::Skip => Outcome::Skipped,
                Plan::Restore { id } => {
                    // 文件回来了、内容没变：只把「丢失」状态恢复
                    conn.execute(
                        "UPDATE recording SET status = 'pending', updated_at = ?1 WHERE id = ?2",
                        rusqlite::params![now, id],
                    )
                    .map_err(|e| format!("恢复记录状态失败: {e}"))?;
                    Outcome::Skipped
                }
                Plan::Touch { id } => {
                    conn.execute(
                        "UPDATE recording SET mtime = ?1, updated_at = ?2,
                                status = CASE WHEN status = 'missing' THEN 'pending' ELSE status END
                          WHERE id = ?3",
                        rusqlite::params![mtime, now, id],
                    )
                    .map_err(|e| format!("更新时间失败: {e}"))?;
                    Outcome::Skipped
                }
                Plan::Add { uuid, hash, ignored, reason } => {
                    // 哈希在锁外完成，期间可能有另一轮扫描抢先插入同一路径。
                    // 无唯一索引兜底，用 NOT EXISTS 保证不会插出重复记录。
                    let inserted = conn
                        .execute(
                            "INSERT INTO recording
                             (uuid, library_id, source_type, raw_file_path, content_hash, hash_algo,
                              file_size, mtime, status, created_at, updated_at, ignored, error_msg)
                             SELECT ?1, ?2, 'external', ?3, ?4, 'blake3', ?5, ?6, 'pending', ?7, ?7, ?8, ?9
                             WHERE NOT EXISTS (
                                 SELECT 1 FROM recording WHERE library_id = ?2 AND raw_file_path = ?3
                             )",
                            rusqlite::params![
                                uuid,
                                library_id,
                                &path_str,
                                hash,
                                size,
                                mtime,
                                now,
                                if ignored { 1 } else { 0 },
                                reason
                            ],
                        )
                        .map_err(|e| format!("新增记录失败: {e}"))?;
                    if inserted > 0 {
                        if !ignored {
                            self.enqueue_asr(conn, &uuid)?;
                        }
                        Outcome::Added
                    } else {
                        Outcome::Skipped
                    }
                }
                Plan::Changed { id, uuid, hash, stale_archive, ignored, reason } => {
                    if crate::audio::ffmpeg::is_video_file(path) {
                        // 视频：把检测结论写回 ignored / error_msg —— 内容变成静音的
                        // 视频也会挪进忽略清单，变成有声的则自动恢复
                        conn.execute(
                            "UPDATE recording SET content_hash = ?1, file_size = ?2, mtime = ?3,
                                    status = 'pending', error_msg = ?5, ignored = ?6,
                                    archive_file_path = NULL, archive_error = NULL,
                                    updated_at = ?4
                             WHERE id = ?7",
                            rusqlite::params![
                                hash,
                                size,
                                mtime,
                                now,
                                reason,
                                if ignored { 1 } else { 0 },
                                id
                            ],
                        )
                        .map_err(|e| format!("更新记录失败: {e}"))?;
                    } else {
                        conn.execute(
                            "UPDATE recording SET content_hash = ?1, file_size = ?2, mtime = ?3,
                                    status = 'pending', error_msg = NULL,
                                    archive_file_path = NULL, archive_error = NULL,
                                    updated_at = ?4
                             WHERE id = ?5",
                            rusqlite::params![hash, size, mtime, now, id],
                        )
                        .map_err(|e| format!("更新记录失败: {e}"))?;
                    }
                    stale_to_remove = stale_archive;

                    // 文件内容变了：旧纪要对应的音频已不存在，必须当场失效。
                    // 否则在用户点「开始」重新转写之前，纪要库与编辑器仍会把
                    // 一段对不上新音频的旧纪要当成有效稿。手写的 edit_content 不动。
                    let transcript_uuid: Option<String> = conn
                        .query_row(
                            "SELECT uuid FROM transcript WHERE recording_uuid = ?1",
                            rusqlite::params![uuid],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(|e| format!("查询文稿失败: {e}"))?;
                    if let Some(tuuid) = transcript_uuid {
                        conn.execute(
                            "UPDATE transcript
                                SET polished_text = NULL, llm_model = NULL, updated_at = ?1
                              WHERE uuid = ?2",
                            rusqlite::params![now, tuuid],
                        )
                        .map_err(|e| format!("清除旧纪要失败: {e}"))?;
                        let _ = crate::kb::store::remove_transcript(conn, &tuuid);
                        // 清掉的提炼稿也曾在全文索引里，必须同步重写，
                        // 否则搜索仍会命中已失效的旧纪要。
                        let _ = crate::reindex_transcript(conn, &tuuid);
                    }

                    if !ignored {
                        self.enqueue_asr(conn, &uuid)?;
                    }
                    Outcome::Changed
                }
            };
            Ok((outcome, stale_to_remove))
        })?;

        match outcome {
            Outcome::Added => summary.added += 1,
            Outcome::Changed => summary.changed += 1,
            Outcome::Skipped => summary.skipped += 1,
        }

        // 只删真的归档副本，别把用户目录里的新文件当成旧归档删掉。
        // 文件删除放在锁外，避免磁盘慢时拖住其他命令。
        if let Some(old) = stale_to_remove {
            if old != path_str {
                let _ = std::fs::remove_file(&old);
            }
        }
        Ok(())
    }

    /// 为录音入队 ASR 任务（幂等）
    fn enqueue_asr(&self, conn: &Connection, uuid: &str) -> Result<(), String> {
        if !self.auto_asr {
            return Ok(());
        }
        let now = chrono::Utc::now().timestamp();
        conn.execute(
            "INSERT OR IGNORE INTO task_queue
             (recording_uuid, task_type, stage, status, created_at, updated_at)
             VALUES (?1, 'asr', 'asr', 'pending', ?2, ?2)",
            rusqlite::params![uuid, now],
        )
        .map_err(|e| format!("任务入队失败: {e}"))?;
        Ok(())
    }
}

/// 视频文件的音轨检测：无音轨 / 空音轨 / 整段静音 → 自动忽略（进忽略清单、不送转写）
fn video_verdict(path: &Path) -> Result<(bool, Option<String>), String> {
    if !crate::audio::ffmpeg::is_video_file(path) {
        return Ok((false, None));
    }
    use crate::audio::ffmpeg::AudioVerdict;
    Ok(match crate::audio::ffmpeg::video_audio_verdict(path)? {
        AudioVerdict::Ok => (false, None),
        AudioVerdict::NoTrack => (true, Some("视频中没有音轨".to_string())),
        AudioVerdict::Empty => (true, Some("音轨为空（时长为 0）".to_string())),
        AudioVerdict::Silent => (true, Some("音轨是静音的".to_string())),
    })
}

/// 判断是否为支持的音频文件
pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .map(|e| AUDIO_EXTENSIONS.contains(&e.as_str()))
        .unwrap_or(false)
}

/// 计算文件的 BLAKE3 哈希
pub fn hash_file(path: &Path) -> Result<String, String> {
    use std::io::Read;

    let mut file = std::fs::File::open(path).map_err(|e| format!("打开文件失败: {e}"))?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("读取文件失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        db::migrate(&conn).unwrap();
        // 建一个库
        conn.execute(
            "INSERT INTO library (name, path, kind, enabled, created_at) VALUES ('t', '/tmp/x', 'external', 1, 0)",
            [],
        )
        .unwrap();
        conn
    }

    fn make_wav(path: &Path, secs: f64) {
        let rate = 16_000u32;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for _ in 0..(rate as f64 * secs) as u32 {
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn audio_extension_detection() {
        assert!(is_audio_file(Path::new("a.wav")));
        assert!(is_audio_file(Path::new("a.MP3")));
        assert!(is_audio_file(Path::new("a.m4a")));
        assert!(!is_audio_file(Path::new("a.txt")));
        assert!(!is_audio_file(Path::new("a")));
    }

    #[test]
    fn scan_adds_new_files() {
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.scanned, 1);
        assert_eq!(sum.added, 1);
        assert_eq!(sum.changed, 0);

        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn scan_detects_same_size_subsecond_mtime_change() {
        use std::time::{Duration, UNIX_EPOCH};

        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.wav");
        make_wav(&f, 0.1);
        let base = UNIX_EPOCH + Duration::from_millis(1_760_000_000_250);
        {
            let file = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
            file.set_modified(base).unwrap();
        }
        let conn = setup();
        let s = Scanner::new(&conn);
        assert_eq!(s.scan_library(1, dir.path(), true).unwrap().added, 1);

        // 同样的字节数、同一秒内的 0.5 秒后替换内容：旧实现把 mtime 截成秒会跳过。
        let mut bytes = std::fs::read(&f).unwrap();
        bytes[44] ^= 0x7f; // data 区首个字节，大小不变、哈希改变
        std::fs::write(&f, &bytes).unwrap();
        {
            let file = std::fs::OpenOptions::new().write(true).open(&f).unwrap();
            file.set_modified(base + Duration::from_millis(500))
                .unwrap();
        }
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.changed, 1, "毫秒级 mtime + 哈希变化应触发重扫: {sum:?}");
        assert_eq!(sum.skipped, 0);
        assert_eq!(sum.added, 0);
    }

    #[test]
    fn scan_skips_unchanged_files() {
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        s.scan_library(1, dir.path(), true).unwrap();
        // 第二次扫描：文件未变 → 跳过
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 0);
        assert_eq!(sum.changed, 0);
        assert_eq!(sum.skipped, 1);

        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "不应产生重复记录");
    }

    #[test]
    fn scan_detects_content_change() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.wav");
        make_wav(&f, 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        s.scan_library(1, dir.path(), true).unwrap();

        // 模拟旧音频已归档：内容变更后这份副本必须随旧音频一起失效
        let stale = dir.path().join("stale_archive.wav");
        std::fs::write(&stale, b"old").unwrap();
        conn.execute(
            "UPDATE recording SET archive_file_path = ?1",
            rusqlite::params![stale.to_str().unwrap()],
        )
        .unwrap();

        // 改内容：写更长且修改 mtime
        std::thread::sleep(std::time::Duration::from_millis(1100));
        make_wav(&f, 0.2);

        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.changed, 1, "内容变更应被识别: {sum:?}");

        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "变更应更新原记录而非新增");

        let (archived, archive_err): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT archive_file_path, archive_error FROM recording",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(archived.is_none(), "内容变更后旧归档路径必须清空");
        assert!(archive_err.is_none());
        assert!(!stale.exists(), "旧归档副本应被清理");
    }

    #[test]
    fn scan_content_change_refreshes_transcript_fulltext_index() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.wav");
        make_wav(&f, 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        s.scan_library(1, dir.path(), true).unwrap();

        let rec_uuid: String = conn
            .query_row("SELECT uuid FROM recording", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO transcript
             (uuid, recording_uuid, title, raw_asr_text, polished_text, created_at, updated_at)
             VALUES ('t-1', ?1, '会议', '原始内容里有预算', '提炼稿独有词量子纠缠', 0, 0)",
            rusqlite::params![rec_uuid],
        )
        .unwrap();
        let tid: i64 = conn
            .query_row("SELECT id FROM transcript WHERE uuid = 't-1'", [], |r| {
                r.get(0)
            })
            .unwrap();
        crate::reindex_transcript(&conn, "t-1").unwrap();
        let searcher = crate::search::Searcher::new(&conn);
        assert_eq!(
            searcher.search("量子纠缠", 10).unwrap().len(),
            1,
            "旧提炼稿应在索引里"
        );

        std::thread::sleep(std::time::Duration::from_millis(1100));
        make_wav(&f, 0.2);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.changed, 1, "内容变更应被识别: {sum:?}");

        let polished: Option<String> = conn
            .query_row(
                "SELECT polished_text FROM transcript WHERE id = ?1",
                [tid],
                |r| r.get(0),
            )
            .unwrap();
        assert!(polished.is_none(), "旧纪要应已清空");
        assert_eq!(
            searcher.search("量子纠缠", 10).unwrap().len(),
            0,
            "清空旧纪要后全文索引也必须同步，不能仍搜到旧提炼稿"
        );
        assert_eq!(
            searcher.search("预算", 10).unwrap().len(),
            1,
            "原文仍应可检索"
        );
    }

    #[test]
    fn scan_only_imports_by_default() {
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        s.scan_library(1, dir.path(), true).unwrap();
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM task_queue", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "默认只入库，不自动排队转写");
    }

    #[test]
    fn scan_creates_task_when_auto_asr_enabled() {
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let conn = setup();
        let s = Scanner::new(&conn).with_auto_asr(true);
        s.scan_library(1, dir.path(), true).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM task_queue WHERE task_type='asr'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn scan_handles_cjk_file_name() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("产品评审会议.wav");
        make_wav(&f, 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 1, "中文文件名必须能正常入库");

        let stored: String = conn
            .query_row("SELECT raw_file_path FROM recording", [], |r| r.get(0))
            .unwrap();
        assert!(
            stored.ends_with("产品评审会议.wav"),
            "原始路径要原样保留：{stored}"
        );
    }

    #[test]
    fn scans_through_mutex_store() {
        // 生产路径用 `Mutex<Connection>`：遍历/哈希在锁外，锁只在读写记录时取。
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let store = std::sync::Mutex::new(setup());
        let s = Scanner::new(&store);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 1);

        let n: i64 = store
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn scan_missing_dir_returns_error() {
        let conn = setup();
        let s = Scanner::new(&conn);
        assert!(
            s.scan_library(1, Path::new("/nonexistent/path/xyz"), true)
                .is_err()
        );
    }

    #[test]
    fn scan_skips_excluded_directory() {
        // 归档目录（或调用方显式排除的目录）下的音频不能再被当成新录音
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let archive = dir.path().join("archive");
        std::fs::create_dir_all(&archive).unwrap();
        make_wav(&archive.join("b.wav"), 0.1);

        let conn = setup();
        let s = Scanner::new(&conn).with_exclude(archive.clone());
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.scanned, 1, "排除目录下的音频不应计入扫描");
        assert_eq!(sum.added, 1);
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn scan_marks_missing_files_and_restores_them() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("a.wav");
        make_wav(&f, 0.1);
        let conn = setup();
        let s = Scanner::new(&conn);
        s.scan_library(1, dir.path(), true).unwrap();

        std::fs::remove_file(&f).unwrap();
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.missing, 1, "文件消失应被标记: {sum:?}");
        let status: String = conn
            .query_row("SELECT status FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status, "missing");

        // 已经标过的不要每轮都报一次
        let sum2 = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum2.missing, 0, "已标记的记录不应重复计数: {sum2:?}");

        // 文件恢复：状态回到 pending，不新增记录
        make_wav(&f, 0.1);
        let sum3 = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum3.added, 0, "恢复不能当成新文件");
        let status2: String = conn
            .query_row("SELECT status FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(status2, "pending", "文件恢复后应回到待处理");
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn hash_is_stable_and_differs() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.bin");
        let b = dir.path().join("b.bin");
        std::fs::write(&a, b"hello").unwrap();
        std::fs::write(&b, b"world").unwrap();
        assert_eq!(hash_file(&a).unwrap(), hash_file(&a).unwrap());
        assert_ne!(hash_file(&a).unwrap(), hash_file(&b).unwrap());
    }

    /// 用系统 ffmpeg 生成一个极小的 mp4；没有 ffmpeg 时返回 false（测试跳过）
    fn make_mp4(dir: &Path, name: &str, with_audio: bool, silent: bool) -> bool {
        if !crate::audio::ffmpeg::available() {
            return false;
        }
        let (ffmpeg, _) = crate::audio::ffmpeg::tools().unwrap();
        let out = dir.join(name);
        let mut cmd = std::process::Command::new(&ffmpeg);
        crate::proc::silent(&mut cmd);
        cmd.args(["-hide_banner", "-nostdin", "-y", "-v", "error"]);
        if with_audio {
            if silent {
                cmd.args(["-f", "lavfi", "-i", "anullsrc=r=8000:cl=mono"]);
            } else {
                cmd.args(["-f", "lavfi", "-i", "sine=frequency=440:duration=1"]);
            }
        }
        cmd.args(["-f", "lavfi", "-i", "color=c=black:s=64x64:d=1"]);
        cmd.args(["-shortest", "-c:v", "mpeg4"]);
        if with_audio {
            cmd.args(["-c:a", "aac"]);
        }
        cmd.arg(&out);
        cmd.status().map(|s| s.success()).unwrap_or(false)
    }

    #[test]
    fn video_with_audio_is_scanned_normally() {
        let dir = tempfile::tempdir().unwrap();
        if !make_mp4(dir.path(), "talk.mp4", true, false) {
            return;
        }
        let conn = setup();
        let s = Scanner::new(&conn);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 1, "有声视频应正常入库");
        let (ignored, err): (i64, Option<String>) = conn
            .query_row("SELECT ignored, error_msg FROM recording", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(ignored, 0, "有声视频不应被忽略: {err:?}");
    }

    #[test]
    fn silent_video_is_ignored_and_not_transcribed() {
        let dir = tempfile::tempdir().unwrap();
        if !make_mp4(dir.path(), "muted.mp4", true, true) {
            return;
        }
        let conn = setup();
        let s = Scanner::new(&conn).with_auto_asr(true);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 1, "静音视频也要入库（标记后进忽略清单）");
        let (ignored, err): (i64, Option<String>) = conn
            .query_row("SELECT ignored, error_msg FROM recording", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(ignored, 1, "静音视频应被自动忽略");
        assert!(err.unwrap_or_default().contains("静音"));
        let tasks: i64 = conn
            .query_row("SELECT COUNT(*) FROM task_queue", [], |r| r.get(0))
            .unwrap();
        assert_eq!(tasks, 0, "被忽略的视频不得入队转写");
    }

    #[test]
    fn scan_library_rejects_document_library() {
        let dir = tempfile::tempdir().unwrap();
        make_wav(&dir.path().join("a.wav"), 0.1);
        let conn = setup();
        conn.execute(
            "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
             VALUES ('docs', ?1, 'external', 'document', 1, 0)",
            rusqlite::params![dir.path().display().to_string()],
        )
        .unwrap();
        let doc_id = conn.last_insert_rowid();

        let s = Scanner::new(&conn);
        let err = s
            .scan_library(doc_id, dir.path(), true)
            .expect_err("文档库必须被录音扫描器拒绝");
        assert!(
            err.contains("不是录音库") || err.contains("document"),
            "错误应明确指出库类型不符: {err}"
        );
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM recording", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "文档库目录不得写入录音表");
    }

    #[test]
    fn video_without_audio_track_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        if !make_mp4(dir.path(), "no-audio.mp4", false, false) {
            return;
        }
        let conn = setup();
        let s = Scanner::new(&conn);
        let sum = s.scan_library(1, dir.path(), true).unwrap();
        assert_eq!(sum.added, 1);
        let (ignored, err): (i64, Option<String>) = conn
            .query_row("SELECT ignored, error_msg FROM recording", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(ignored, 1);
        assert!(err.unwrap_or_default().contains("没有音轨"));
    }
}
