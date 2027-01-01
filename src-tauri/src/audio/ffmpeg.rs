//! 外部 ffmpeg：视频取音轨、空音轨 / 静音检测。
//!
//! 项目不捆绑外部二进制（与 pandoc 同一条约定：不把第三方可执行打进产物）。
//! 只通过 argv 调用系统里已安装的 `ffmpeg` / `ffprobe`（同一套安装，缺任意一个
//! 即视为不可用）；缺工具时明确报错，由扫描层禁用视频识别并给出提示，
//! 不做静默兜底。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// 需要通过 ffmpeg 取音轨的视频扩展名。
///
/// 这里的清单只决定「扫不扫」，能不能处理还看 ffmpeg 在不在（见 [`available`]）。
/// `.mp4` 也可能只装音频，仍走 ffmpeg —— symphonia 的 isomp4 只认纯音频容器。
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mov", "mkv", "webm", "avi", "flv", "wmv", "m4v", "mpg", "mpeg", "ts", "3gp",
];

/// 判断是否是需要 ffmpeg 取音轨的视频文件
pub fn is_video_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .map(|e| VIDEO_EXTENSIONS.contains(&e.as_str()))
        .unwrap_or(false)
}

/// ffmpeg 与 ffprobe 两个可执行文件（同一安装内，缺一视为不可用）
pub fn tools() -> Option<(PathBuf, PathBuf)> {
    let ffmpeg = find_exe("ffmpeg")?;
    let ffprobe = find_exe("ffprobe")?;
    Some((ffmpeg, ffprobe))
}

/// 环境里是否有可用的 ffmpeg（视频识别是否启用）
pub fn available() -> bool {
    tools().is_some()
}

fn find_exe(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(&exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// 视频音轨的「简单检测」结论
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioVerdict {
    /// 有音轨、有声音
    Ok,
    /// 容器里没有音频流
    NoTrack,
    /// 有音频流但时长为 0 / 抽不出任何采样
    Empty,
    /// 有音轨但整段静音
    Silent,
}

/// 静音阈值（dBFS，峰值）。取 -60 dB：数字静音是 -inf，常见底噪 -70~-90 dB；
/// 宁可漏报也不误杀轻声讲话（这只是「简单检测」）。
const SILENCE_MAX_DB: f64 = -60.0;

/// 对视频文件做一次简单音轨检测。
///
/// 步骤：ffprobe 查有没有音频流与时长 → ffmpeg 把音轨解成 8kHz 单声道 s16le，
/// 流式统计峰值与采样数（不整段进内存）。
pub fn video_audio_verdict(path: &Path) -> Result<AudioVerdict, String> {
    let (ffmpeg, ffprobe) =
        tools().ok_or_else(|| "未找到 ffmpeg（含 ffprobe），视频识别已禁用".to_string())?;

    // ① ffprobe：有没有音频流 + 容器时长（不解码，快）
    let mut probe_cmd = Command::new(&ffprobe);
    crate::proc::silent(&mut probe_cmd);
    let out = probe_cmd
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=codec_type:format=duration",
            "-of",
            "default=noprint_wrappers=1",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("调用 ffprobe 失败: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        return Err(format!("ffprobe 无法读取文件: {msg}"));
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let has_audio = stdout.lines().any(|l| l.trim() == "codec_type=audio");
    if !has_audio {
        return Ok(AudioVerdict::NoTrack);
    }
    let duration: f64 = stdout
        .lines()
        .find_map(|l| l.strip_prefix("duration="))
        .and_then(|v| v.trim().parse::<f64>().ok())
        .unwrap_or(0.0);
    if duration <= 0.0 {
        return Ok(AudioVerdict::Empty);
    }

    // ② ffmpeg：把音轨解成 8kHz 单声道 s16le，流式统计峰值与采样数
    let mut audio_cmd = Command::new(&ffmpeg);
    crate::proc::silent(&mut audio_cmd);
    let mut child = audio_cmd
        .args(["-hide_banner", "-nostdin", "-v", "error", "-i"])
        .arg(path)
        .args(["-vn", "-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("调用 ffmpeg 失败: {e}"))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "无法读取 ffmpeg 输出".to_string())?;
    let mut reader = std::io::BufReader::new(stdout);
    let mut buf = [0u8; 64 * 1024];
    let mut peak: u32 = 0;
    let mut samples: u64 = 0;
    let mut leftover: Option<u8> = None;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("读取 ffmpeg 输出失败: {e}"))?;
        if n == 0 {
            break;
        }
        let mut i = 0usize;
        if let Some(lo) = leftover.take() {
            // 上一块剩了半个采样：和这块第一个字节拼起来
            let sample = i16::from_le_bytes([lo, buf[0]]);
            peak = peak.max((sample as i32).unsigned_abs());
            samples += 1;
            i = 1;
        }
        while i + 1 < n {
            let sample = i16::from_le_bytes([buf[i], buf[i + 1]]);
            peak = peak.max((sample as i32).unsigned_abs());
            samples += 1;
            i += 2;
        }
        if i < n {
            leftover = Some(buf[i]);
        }
    }
    let stderr = child
        .stderr
        .take()
        .map(|mut e| {
            let mut s = String::new();
            let _ = e.read_to_string(&mut s);
            s
        })
        .unwrap_or_default();
    let status = child
        .wait()
        .map_err(|e| format!("等待 ffmpeg 结束失败: {e}"))?;
    if !status.success() && samples == 0 {
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim();
        return Err(format!("ffmpeg 无法提取音轨: {msg}"));
    }
    if samples == 0 {
        return Ok(AudioVerdict::Empty);
    }
    let peak_db = 20.0 * (peak.max(1) as f64 / 32768.0).log10();
    if peak_db <= SILENCE_MAX_DB {
        Ok(AudioVerdict::Silent)
    } else {
        Ok(AudioVerdict::Ok)
    }
}

/// 用 ffmpeg 把视频/音频源抽成 16kHz 单声道 16bit WAV。
///
/// 结果写到 `out_path`（已存在会被覆盖）；调用方负责清理。
pub fn extract_wav(src: &Path, out_path: &Path) -> Result<(), String> {
    let (ffmpeg, _) = tools()
        .ok_or_else(|| "未找到 ffmpeg，无法读取视频/该格式音频；请先安装 ffmpeg".to_string())?;
    let mut extract_cmd = Command::new(&ffmpeg);
    crate::proc::silent(&mut extract_cmd);
    let out = extract_cmd
        .args(["-hide_banner", "-nostdin", "-y", "-v", "error", "-i"])
        .arg(src)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
        .arg(out_path)
        .output()
        .map_err(|e| format!("调用 ffmpeg 失败: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_string();
        let _ = std::fs::remove_file(out_path);
        return Err(format!("ffmpeg 抽取音频失败: {msg}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_extension_detection() {
        assert!(is_video_file(Path::new("a/b/clip.MP4")));
        assert!(is_video_file(Path::new("meeting.mkv")));
        assert!(!is_video_file(Path::new("a.wav")));
        assert!(!is_video_file(Path::new("no-ext")));
    }

    #[test]
    fn missing_tools_is_reported() {
        // 只验证缺工具时的错误文本，不假设环境一定有 ffmpeg
        if tools().is_none() {
            let err = video_audio_verdict(Path::new("whatever.mp4")).unwrap_err();
            assert!(err.contains("ffmpeg"), "错误应点名 ffmpeg: {err}");
        }
    }
}
