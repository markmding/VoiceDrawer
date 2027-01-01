//! 外部命令行工具的探测。
//!
//! 目前只有 ffmpeg：它**暂时不参与任何功能**，音频解码走 symphonia（纯 Rust，
//! 不需要外部进程）。这里只做「装没装、是哪一版」的体检，供设置页展示 ——
//! 将来若要支持 symphonia 解不了的格式（如部分 AMR、opus-in-ogg 变体），
//! 才有现成的查找入口。
//!
//! 查找顺序和 pandoc 不同：**先看 exe 同级，再查 PATH**。ffmpeg 的 PATH 版本
//! 往往来自某个装了它的软件（OBS、剪辑工具带的旧构建），而用户为了让便携包
//! 能用，会主动把 `ffmpeg.exe` 放在程序目录 —— 就近的那份才是他想要的。
//!
//! 与 pandoc 一致：调用走 argv 数组、不经 shell，子进程加 [`crate::proc::silent`]
//! 以免 Windows 上闪黑框。

use std::path::{Path, PathBuf};
use std::process::Command;

/// ffmpeg 探测结果
#[derive(Debug, Clone)]
pub struct FfmpegProbe {
    /// 可执行文件路径
    pub path: PathBuf,
    /// 版本号（如 `6.1.1`）；找到了文件但跑不起来时为 `None`
    pub version: Option<String>,
}

/// 平台对应的可执行文件名
fn exe_name() -> &'static str {
    if cfg!(windows) {
        "ffmpeg.exe"
    } else {
        "ffmpeg"
    }
}

/// 查找 ffmpeg：exe 同级 → PATH。
pub fn find_ffmpeg() -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();

    // ① 程序目录（便携包用户把 ffmpeg.exe 和 VoiceDrawer.exe 放一起）
    if let Some(parent) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        dirs.push(parent);
    }

    // ② PATH 的每个目录
    if let Some(path_var) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path_var));
    }

    find_ffmpeg_in(&dirs)
}

/// 在给定目录依次查找，先命中者生效。拆出来是为了能脱离真实 PATH 做单测。
fn find_ffmpeg_in(dirs: &[PathBuf]) -> Option<PathBuf> {
    let name = exe_name();
    dirs.iter()
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// 取 ffmpeg 版本号：`ffmpeg -version` 的首行形如
/// `ffmpeg version 6.1.1-full_build-www.gyan.dev Copyright (c) ...`
///
/// 只取版本 token（第 3 段），不保留后面的构建方后缀说明 —— 设置页那一行放不下，
/// 完整路径另有展示。解析失败返回 `None`，调用方按「认不出」处理而不是报错。
pub fn ffmpeg_version(ffmpeg: &Path) -> Option<String> {
    let mut cmd = Command::new(ffmpeg);
    crate::proc::silent(&mut cmd);
    cmd.arg("-version");
    let out = crate::export::run_with_timeout(cmd, crate::proc::VERSION_PROBE_TIMEOUT).ok()?;
    if !out.status.success() {
        return None;
    }
    parse_ffmpeg_version(&String::from_utf8_lossy(&out.stdout))
}

/// 从 `ffmpeg -version` 的输出里抠版本号（纯函数，便于单测）
pub fn parse_ffmpeg_version(stdout: &str) -> Option<String> {
    let line = stdout.lines().next()?;
    let rest = line.strip_prefix("ffmpeg version ")?;
    let token = rest.split_whitespace().next()?;
    let token = token.trim_end_matches(',');
    if token.is_empty() || token == "unknown" {
        return None;
    }
    Some(token.to_string())
}

/// 完整探测：没找到 → `None`；找到了但 `-version` 失败 → 版本为 `None`。
pub fn probe_ffmpeg() -> Option<FfmpegProbe> {
    let path = find_ffmpeg()?;
    let version = ffmpeg_version(&path);
    Some(FfmpegProbe { path, version })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_version_lines() {
        let gyan = "ffmpeg version 6.1.1-full_build-www.gyan.dev Copyright (c) 2000-2023 the FFmpeg developers\nbuilt with gcc 12.2.0";
        assert_eq!(
            parse_ffmpeg_version(gyan).as_deref(),
            Some("6.1.1-full_build-www.gyan.dev")
        );

        let plain = "ffmpeg version 7.0.2 Copyright (c) 2000-2024 the FFmpeg developers";
        assert_eq!(parse_ffmpeg_version(plain).as_deref(), Some("7.0.2"));

        // 带逗号的发行版（部分 Linux 打包会加），逗号要去掉
        let comma = "ffmpeg version 6.1.1, Copyright (c) 2000-2023 the FFmpeg developers";
        assert_eq!(parse_ffmpeg_version(comma).as_deref(), Some("6.1.1"));
    }

    #[test]
    fn rejects_unrecognised_output() {
        assert_eq!(parse_ffmpeg_version(""), None);
        assert_eq!(parse_ffmpeg_version("ffmpeg version unknown\n"), None);
        // 有的构建只吐一行 usage，没有 version 段
        assert_eq!(parse_ffmpeg_version("Usage: ffmpeg [options]\n"), None);
    }

    #[test]
    fn missing_binary_yields_none_instead_of_panicking() {
        let dir = std::env::temp_dir().join("voicedrawer-ffmpeg-probe-missing");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(find_ffmpeg_in(std::slice::from_ref(&dir)).is_none());

        // 文件不存在时 `-version` 也要安静地返回 None
        let nowhere = dir.join("definitely-not-ffmpeg");
        assert_eq!(ffmpeg_version(&nowhere), None);
        let _ = std::fs::remove_dir(&dir);
    }
}
