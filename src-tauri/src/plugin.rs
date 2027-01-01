//! VoiceDrawer · 声屉 —— 本地插件通用工具
//!
//! ASR 与 embedding 插件都以**独立子进程**调用（硬约束 #5），两边需要的
//! 底层能力相同：
//!
//! - 宽容读取插件写出的文本（第三方程序不保证 UTF-8）
//! - 把 manifest 里的相对路径解析到插件目录内，拒绝越界
//! - 带超时地跑子进程，并发抽干 stdout/stderr，避免管道写满死锁
//!
//! 这些函数不绑定任何具体插件类型，错误统一用 `String` / [`ProcError`]，
//! 由调用方映射成 `AsrError` / `EmbeddingError`。

use std::path::{Component, Path, PathBuf};
use std::process::ExitStatus;
use std::time::Duration;

use tokio::io::AsyncReadExt;

/// 失败时从 stderr 尾部保留的字符数
pub const STDERR_TAIL_CHARS: usize = 500;

/// 子进程执行结果
#[derive(Debug)]
pub struct ProcOutcome {
    /// 退出状态
    pub status: ExitStatus,
    /// stdout 内容
    pub stdout: Vec<u8>,
    /// stderr 尾部（已截断）
    pub stderr: String,
}

/// 子进程执行失败
#[derive(Debug)]
pub enum ProcError {
    /// 启动失败（找不到可执行文件、权限不足等）
    Spawn(String),
    /// 等待进程结束时出错
    Wait(String),
    /// 超过超时上限，进程已被 kill
    Timeout(Duration),
}

impl std::fmt::Display for ProcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProcError::Spawn(m) => write!(f, "启动插件进程失败：{m}"),
            ProcError::Wait(m) => write!(f, "等待插件进程结束失败：{m}"),
            ProcError::Timeout(d) => {
                write!(f, "插件执行超时（上限 {} 秒）", d.as_secs())
            }
        }
    }
}

impl std::error::Error for ProcError {}

/// 读取插件写出的文本（JSON / 清单），**按容错方式解码**。
///
/// 插件是第三方程序，它写什么字节我们管不着。严格解码遇到一个坏字节就
/// 整份放弃，会让「一个坏字」变成「整次转写失败」。这里只把真正的 IO
/// 错误（文件不存在、没权限）当错误，内容问题降级为替换字符。
pub fn read_text_lossy(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 把 manifest 里的相对路径解析为插件目录内的绝对路径。
///
/// 拒绝绝对路径、根相对路径与 `..`，避免插件越出自身目录。
pub fn resolve_within(dir: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(format!("插件路径必须是相对路径：{rel}"));
    }
    // `RootDir` 覆盖 Windows 的根相对路径（如 `\foo`），`Prefix` 覆盖盘符与 UNC
    if p.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(format!("插件路径不得越出插件目录：{rel}"));
    }
    Ok(dir.join(p))
}

/// 取字节流的尾部若干字符，并剔除控制字符（保留换行与制表符）。
pub fn tail_text(bytes: &[u8], max_chars: usize) -> String {
    let raw = String::from_utf8_lossy(bytes);
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let cleaned = cleaned.trim();
    let count = cleaned.chars().count();
    if count <= max_chars {
        return cleaned.to_string();
    }
    cleaned.chars().skip(count - max_chars).collect()
}

/// 子进程 stdout 最多保留的字节数（8 MB）
pub const STDOUT_LIMIT_BYTES: usize = 8 * 1024 * 1024;

/// 子进程 stderr 最多保留的字节数（64 KB，展示前还会 tail）
pub const STDERR_LIMIT_BYTES: usize = 64 * 1024;

/// 读到 EOF，只保留前 `limit` 字节。
///
/// 超出部分**必须继续读走丢弃**：直接停读会让子进程卡在写满的管道上，
/// 永远退不出来。返回值第二项表示是否发生了截断。
pub fn read_capped<R: std::io::Read>(r: &mut R, limit: usize) -> std::io::Result<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    let mut truncated = false;
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        let room = limit.saturating_sub(out.len());
        let take = n.min(room);
        out.extend_from_slice(&buf[..take]);
        if take < n {
            truncated = true;
        }
    }
    Ok((out, truncated))
}

/// [`read_capped`] 的异步版本（tokio）。
pub async fn read_capped_async<R: tokio::io::AsyncRead + Unpin>(
    r: &mut R,
    limit: usize,
) -> std::io::Result<(Vec<u8>, bool)> {
    let mut out = Vec::new();
    let mut buf = [0u8; 64 * 1024];
    let mut truncated = false;
    loop {
        let n = r.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let room = limit.saturating_sub(out.len());
        let take = n.min(room);
        out.extend_from_slice(&buf[..take]);
        if take < n {
            truncated = true;
        }
    }
    Ok((out, truncated))
}

/// 启动子进程并在超时内等待结束。
///
/// stdout/stderr 必须由调用方设为 `piped()`；这里会并发读取，避免子进程
/// 写满管道后阻塞。超时后 kill 子进程并返回 [`ProcError::Timeout`]。
pub async fn run_with_timeout(
    mut cmd: tokio::process::Command,
    timeout: Duration,
) -> Result<ProcOutcome, ProcError> {
    let mut child = cmd.spawn().map_err(|e| ProcError::Spawn(e.to_string()))?;
    // 主程序退出时由 proc::kill_all_children 统一终止；正常结束时守卫自动注销。
    let _guard = crate::proc::ChildGuard::new(child.id());

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_task = stdout.map(|mut s| {
        tokio::spawn(async move {
            read_capped_async(&mut s, STDOUT_LIMIT_BYTES)
                .await
                .unwrap_or_default()
        })
    });
    let err_task = stderr.map(|mut s| {
        tokio::spawn(async move {
            read_capped_async(&mut s, STDERR_LIMIT_BYTES)
                .await
                .unwrap_or_default()
        })
    });

    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(result) => result.map_err(|e| ProcError::Wait(e.to_string()))?,
        Err(_) => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            return Err(ProcError::Timeout(timeout));
        }
    };

    let (stdout_bytes, _) = match out_task {
        Some(t) => t.await.unwrap_or_default(),
        None => (Vec::new(), false),
    };
    let (stderr_bytes, stderr_truncated) = match err_task {
        Some(t) => t.await.unwrap_or_default(),
        None => (Vec::new(), false),
    };

    let mut tail = tail_text(&stderr_bytes, STDERR_TAIL_CHARS);
    if stderr_truncated {
        // 截断要明确标注：否则用户会以为这就是插件的全部输出
        if !tail.is_empty() {
            tail.push('\n');
        }
        tail.push_str("[output truncated]");
    }

    Ok(ProcOutcome {
        status,
        stdout: stdout_bytes,
        stderr: tail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_within_accepts_nested_relative_path() {
        let dir = Path::new("/tmp/plugin");
        assert_eq!(
            resolve_within(dir, "models/a.gguf").unwrap(),
            dir.join("models/a.gguf")
        );
    }

    #[test]
    fn resolve_within_rejects_escape() {
        let dir = Path::new("/tmp/plugin");
        assert!(resolve_within(dir, "../secret").is_err());
        assert!(resolve_within(dir, "/etc/passwd").is_err());
        #[cfg(windows)]
        {
            assert!(resolve_within(dir, r"C:\Windows\system32").is_err());
            assert!(resolve_within(dir, r"\Windows\system32").is_err());
        }
    }

    #[test]
    fn tail_text_keeps_last_chars() {
        assert_eq!(tail_text(b"abcdef", 3), "def");
        assert_eq!(tail_text(b"abc", 10), "abc");
    }

    #[test]
    fn read_capped_keeps_limit_and_reports_truncation() {
        let data = [7u8; 100];
        let (buf, truncated) = read_capped(&mut &data[..], 10).unwrap();
        assert_eq!(buf.len(), 10, "只保留上限以内的字节");
        assert!(truncated);

        let (all, truncated) = read_capped(&mut &data[..], 1000).unwrap();
        assert_eq!(all.len(), 100);
        assert!(!truncated);
    }
}
