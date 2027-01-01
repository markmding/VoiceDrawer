//! VoiceDrawer · 声屉 —— 存储空间清理
//!
//! 应用运行过程中会在**系统临时目录**与**数据目录的 tmp/** 下产生一批可再生的
//! 中间文件（server 日志、转写探针、导出中转、分片音频等）。正常情况下各自的
//! 生命周期由创建方负责清理，但崩溃 / 强杀 / 断电时会残留 —— 时间一长能占掉
//! 几百 MB。这里提供「统计 + 清理」两个入口给设置页的「清理存储空间」按钮。
//!
//! # 安全边界（硬约束）
//!
//! **只清理明确属于本应用的可再生产物**：
//!
//! - 只处理白名单里那几类路径，路径全部由后端计算，**不接受前端传路径**；
//! - 绝不触碰 `assets/`（录音原件与归档）、`app.db`、`config.json`、
//!   `plugins/`、`models/` —— 那些是用户的不可再生资产；
//! - 有任务在跑时**整体拒绝**：正在写入的分片 / 正在用的探针被删会让任务失败；
//! - 单类清理失败不影响其他类，失败原因逐条回传。

use std::path::{Path, PathBuf};

/// 临时目录下本应用的专属子目录名（与 `kb::embedding::local` 的日志目录一致）
const TEMP_APP_DIR: &str = "voicedrawer";
/// ASR 探针文件名（与 `connectivity` 一致）
const ASR_PROBE_FILE: &str = "voicedrawer-asr-probe.wav";
/// 导出临时目录前缀（与 `export::mod` 一致）
const EXPORT_TMP_PREFIX: &str = "voicedrawer-export-";
/// ASR ASCII 中转目录名（与 `asr::stage` 一致）
const ASR_STAGE_DIR: &str = "voicedrawer-asr-stage";
/// server 日志保留天数：超过这个天数的旧日志在启动时自动清掉
const LOG_RETENTION_DAYS: u64 = 7;

/// 一类可清理产物
#[derive(Debug, Clone, serde::Serialize)]
pub struct StorageCategory {
    /// 稳定标识（前端据此取本地化名称）
    pub id: String,
    /// 代表性路径（界面展示用）
    pub path: String,
    /// 文件 / 目录条目数
    pub count: u64,
    /// 占用字节数
    pub bytes: u64,
}

/// 存储占用总览
#[derive(Debug, Clone, serde::Serialize)]
pub struct StorageUsage {
    pub categories: Vec<StorageCategory>,
    /// 合计可释放字节
    pub total_bytes: u64,
    /// 当前排队 / 运行中的任务数 —— 大于 0 时清理会被拒绝
    pub active_tasks: u64,
}

/// 单类清理结果
#[derive(Debug, Clone, serde::Serialize)]
pub struct CleanupOutcome {
    pub id: String,
    /// 实际释放字节
    pub freed_bytes: u64,
    /// 实际删除的条目数
    pub removed: u64,
    /// 失败原因（空表示全成功）
    pub errors: Vec<String>,
}

/// 递归统计目录内的文件数与字节数（不跟随符号链接，避免环）。
fn dir_stats(path: &Path) -> (u64, u64) {
    let mut count = 0u64;
    let mut bytes = 0u64;
    let Ok(entries) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            let (c, b) = dir_stats(&entry.path());
            count += c;
            bytes += b;
        } else if meta.is_file() {
            count += 1;
            bytes += meta.len();
        }
    }
    (count, bytes)
}

/// 统计单个文件
fn file_stat(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    meta.is_file().then_some((1, meta.len()))
}

/// `%TEMP%/voicedrawer/logs` 里的 llama-server 日志文件
fn server_log_files() -> Vec<PathBuf> {
    let dir = std::env::temp_dir().join(TEMP_APP_DIR);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("llama-server-") && n.ends_with(".log"))
                    .unwrap_or(false)
        })
        .collect()
}

/// 导出临时目录（`voicedrawer-export-<pid>-<uuid>`）
fn export_tmp_dirs() -> Vec<PathBuf> {
    let dir = std::env::temp_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with(EXPORT_TMP_PREFIX))
                    .unwrap_or(false)
        })
        .collect()
}

/// ASR ASCII 中转目录的全部候选位置（与 `asr::stage` 的查找顺序一致）
fn asr_stage_dirs() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = crate::paths::chunks_dir() {
        out.push(dir.join(ASR_STAGE_DIR));
    }
    out.push(std::env::temp_dir().join(ASR_STAGE_DIR));
    #[cfg(target_os = "windows")]
    {
        if let Some(pd) = std::env::var_os("ProgramData") {
            out.push(PathBuf::from(pd).join("VoiceDrawer").join(ASR_STAGE_DIR));
        }
        out.push(PathBuf::from("C:\\Windows\\Temp").join(ASR_STAGE_DIR));
    }
    // 同一条路径可能被重复推入，去重保持顺序
    out.dedup();
    out
}

/// 数据目录下 `tmp/chunks/` 里的残留子目录（分片音频 / 说话人分离中间件）。
///
/// 只取**子目录**本身，不碰 `tmp/chunks` 目录；也绝不碰 `tmp/` 之外任何东西。
fn chunk_leftover_dirs() -> Vec<PathBuf> {
    let Ok(root) = crate::paths::chunks_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n != ASR_STAGE_DIR)
                    .unwrap_or(false)
        })
        .collect()
}

/// 统计一组路径（文件或目录）的条目数与字节数。
fn stat_all(paths: &[PathBuf]) -> (u64, u64) {
    let mut count = 0u64;
    let mut bytes = 0u64;
    for p in paths {
        if p.is_dir() {
            let (c, b) = dir_stats(p);
            count += c;
            bytes += b;
        } else if let Some((c, b)) = file_stat(p) {
            count += c;
            bytes += b;
        }
    }
    (count, bytes)
}

/// 代表性路径（列表为空时给一个说明性占位）
fn repr_path(paths: &[PathBuf]) -> String {
    match paths.first() {
        Some(p) => p.display().to_string(),
        None => std::env::temp_dir()
            .join(TEMP_APP_DIR)
            .display()
            .to_string(),
    }
}

/// 收集全部可清理分类：(id, 路径列表)
fn collect() -> Vec<(&'static str, Vec<PathBuf>)> {
    let probe = std::env::temp_dir().join(ASR_PROBE_FILE);
    let mut categories: Vec<(&'static str, Vec<PathBuf>)> = vec![
        ("serverLogs", server_log_files()),
        (
            "asrProbe",
            if probe.is_file() {
                vec![probe]
            } else {
                Vec::new()
            },
        ),
        ("exportTmp", export_tmp_dirs()),
        ("asrStage", asr_stage_dirs()),
        ("chunks", chunk_leftover_dirs()),
    ];
    // 空的分类不展示（用户看到一堆 0 B 行只会困惑）
    categories.retain(|(_, paths)| !paths.is_empty());
    categories
}

/// 统计当前可清理的存储占用。
pub fn usage(active_tasks: u64) -> StorageUsage {
    let categories: Vec<StorageCategory> = collect()
        .into_iter()
        .map(|(id, paths)| {
            let (count, bytes) = stat_all(&paths);
            StorageCategory {
                id: id.to_string(),
                path: repr_path(&paths),
                count,
                bytes,
            }
        })
        .filter(|c| c.count > 0)
        .collect();

    let total_bytes = categories.iter().map(|c| c.bytes).sum();
    StorageUsage {
        categories,
        total_bytes,
        active_tasks,
    }
}

/// 删除一组路径（目录递归、文件直删），返回 (删除条目数, 释放字节, 错误)
fn remove_all(paths: &[PathBuf]) -> (u64, u64, Vec<String>) {
    let mut removed = 0u64;
    let mut freed = 0u64;
    let mut errors = Vec::new();

    for path in paths {
        let (count, bytes) = if path.is_dir() {
            dir_stats(path)
        } else {
            file_stat(path).unwrap_or((0, 0))
        };
        let result = if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };
        match result {
            Ok(()) => {
                removed += count.max(1);
                freed += bytes;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => errors.push(format!("{}: {e}", path.display())),
        }
    }

    (removed, freed, errors)
}

/// 执行清理。
///
/// `active_tasks > 0` 时**拒绝** —— 正在写的分片 / 正在用的探针被删会让任务失败，
/// 而用户点这个按钮时通常并不知道有任务在跑。
pub fn cleanup(active_tasks: u64) -> Result<Vec<CleanupOutcome>, String> {
    if active_tasks > 0 {
        return Err(format!(
            "有 {active_tasks} 个任务正在运行，请等它们结束后再清理"
        ));
    }

    let outcomes = collect()
        .into_iter()
        .map(|(id, paths)| {
            let (removed, freed_bytes, errors) = remove_all(&paths);
            CleanupOutcome {
                id: id.to_string(),
                freed_bytes,
                removed,
                errors,
            }
        })
        .collect();

    Ok(outcomes)
}

/// 启动时自动清理超过保留期的 server 日志。
///
/// 日志每次启动本地向量 server 就新增一个文件，**从不自动清理会无限累积**。
/// 这里按修改时间剔除旧文件；失败静默（清理失败不该阻塞启动）。
pub fn prune_old_server_logs() -> u64 {
    let cutoff = std::time::SystemTime::now()
        .checked_sub(std::time::Duration::from_secs(
            LOG_RETENTION_DAYS * 24 * 3600,
        ))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);

    let mut removed = 0u64;
    for path in server_log_files() {
        let older = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .map(|m| m < cutoff)
            .unwrap_or(false);
        if older && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_stats_counts_nested_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("a/b")).unwrap();
        std::fs::write(dir.path().join("a/x.bin"), vec![0u8; 10]).unwrap();
        std::fs::write(dir.path().join("a/b/y.bin"), vec![0u8; 20]).unwrap();

        let (count, bytes) = dir_stats(dir.path());
        assert_eq!(count, 2);
        assert_eq!(bytes, 30);
    }

    #[test]
    fn dir_stats_tolerates_missing_dir() {
        let missing = std::env::temp_dir().join("vd-storage-missing-dir-xyz");
        assert_eq!(dir_stats(&missing), (0, 0));
    }

    #[test]
    fn cleanup_refuses_while_tasks_run() {
        // 有任务在跑时必须拒绝，且**不删除任何东西**
        let err = cleanup(1).unwrap_err();
        assert!(err.contains("正在运行"), "错误信息应说清原因：{err}");
    }

    #[test]
    fn remove_all_reports_missing_as_success() {
        // 文件本来就不在 = 目标已达成，不该算错误
        let missing = std::env::temp_dir().join("vd-storage-never-existed.bin");
        let (removed, freed, errors) = remove_all(&[missing]);
        assert_eq!(removed, 0);
        assert_eq!(freed, 0);
        assert!(errors.is_empty());
    }

    #[test]
    fn remove_all_deletes_nested_dir() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("export");
        std::fs::create_dir_all(target.join("sub")).unwrap();
        std::fs::write(target.join("sub/f.md"), vec![0u8; 7]).unwrap();

        let (removed, freed, errors) = remove_all(&[target.clone()]);
        assert_eq!(removed, 1);
        assert_eq!(freed, 7);
        assert!(errors.is_empty());
        assert!(!target.exists());
    }
}
