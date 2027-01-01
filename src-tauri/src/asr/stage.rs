//! VoiceDrawer · 声屉 —— 外部插件输入路径的 ASCII 中转
//!
//! # 为什么需要
//!
//! whisper.cpp 在 Windows 上用 C 运行时的窄字符 `fopen` 打开音频，
//! 而它内部一律按 **UTF-8 字节**处理路径，`fopen` 却按系统 ANSI 代码页解释 ——
//! 名字里带中日韩字符的录音（`会议录音.wav`）因此打不开，插件报
//! `fail read input file`、退出码 11。这个问题在插件侧修不了，主程序只能绕。
//!
//! # 怎么做
//!
//! 路径本身是纯 ASCII 时**原样交给插件**，零开销；含非 ASCII 时，把音频
//! **复制**到一个纯 ASCII 的临时路径，把副本路径交给插件，转写完由
//! [`StagedInput`] 的 `Drop` 删除副本。
//!
//! **绝不重命名用户的录音文件** —— 录音库可能挂载着用户自己的历史目录，
//! 我们只有读的资格，没有改名的资格。
//!
//! 中转目录按以下顺序挑选第一个「路径纯 ASCII 且可写」的：
//! 数据目录 `tmp/` → 系统临时目录 → `%ProgramData%\VoiceDrawer\tmp`（Windows）。
//! 用户的 Windows 账户名本身是中文时，前两者都会带中文，所以还有第三档兜底。

use std::path::{Path, PathBuf};

use super::AsrError;

/// 中转目录名
const STAGE_DIR: &str = "voicedrawer-asr-stage";

/// 一次转写使用的输入文件。
///
/// `path()` 返回能安全交给外部插件的路径；若发生过暂存，`Drop` 时删除副本。
/// 用 Drop 而不是显式清理函数，是因为 ASR 路径上有成功、失败、超时、提前返回
/// 多个出口，手动清理必然漏掉一个。
pub struct StagedInput {
    path: PathBuf,
    cleanup: Option<PathBuf>,
}

impl StagedInput {
    /// 交给外部插件使用的路径
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 是否实际产生了副本（日志与测试用）
    pub fn staged(&self) -> bool {
        self.cleanup.is_some()
    }
}

impl Drop for StagedInput {
    fn drop(&mut self) {
        if let Some(p) = self.cleanup.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// 路径能否原样交给外部进程
pub fn is_portable_path(path: &Path) -> bool {
    path.to_string_lossy().is_ascii()
}

/// 为一次转写准备输入路径：ASCII 路径原样返回，否则复制到 ASCII 中转目录。
pub fn stage_input(audio: &Path) -> Result<StagedInput, AsrError> {
    if is_portable_path(audio) {
        return Ok(StagedInput {
            path: audio.to_path_buf(),
            cleanup: None,
        });
    }

    let dir = ascii_working_dir()?;
    // 扩展名决定 whisper 用哪种解码器，必须保留；扩展名本身非 ASCII 时退回 wav
    let ext = audio
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .filter(|e| e.is_ascii() && !e.is_empty())
        .unwrap_or_else(|| "wav".to_string());
    let dest = dir.join(format!("asr-in-{}.{ext}", uuid::Uuid::new_v4().simple()));

    // 同卷硬链接最省事，跨卷（或平台不支持）时退回复制
    if std::fs::hard_link(audio, &dest).is_err() {
        std::fs::copy(audio, &dest).map_err(|e| {
            AsrError::Io(format!(
                "音频路径含非 ASCII 字符（{}），复制到临时目录也失败：{e}",
                audio.display()
            ))
        })?;
    }
    eprintln!(
        "[VoiceDrawer] 音频路径含非 ASCII 字符，已暂存为 ASCII 中转文件：{}",
        dest.display()
    );

    Ok(StagedInput {
        path: dest.clone(),
        cleanup: Some(dest),
    })
}

/// 插件输出文件应落的目录（同样要求纯 ASCII —— whisper 写 JSON 也走窄字符接口）。
pub fn ascii_output_dir() -> PathBuf {
    ascii_working_dir().unwrap_or_else(|_| std::env::temp_dir())
}

/// 挑选一个「路径纯 ASCII 且可写」的中转目录，顺带清理 24 小时前的残留。
pub fn ascii_working_dir() -> Result<PathBuf, AsrError> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = crate::paths::chunks_dir() {
        candidates.push(dir.join(STAGE_DIR));
    }
    candidates.push(std::env::temp_dir().join(STAGE_DIR));
    #[cfg(target_os = "windows")]
    {
        if let Some(pd) = std::env::var_os("ProgramData") {
            candidates.push(PathBuf::from(pd).join("VoiceDrawer").join(STAGE_DIR));
        }
        candidates.push(PathBuf::from("C:\\Windows\\Temp").join(STAGE_DIR));
    }

    let mut last_err = String::from("没有可用的临时目录");
    for dir in candidates {
        if !is_portable_path(&dir) {
            continue;
        }
        match std::fs::create_dir_all(&dir) {
            Ok(()) => {
                sweep_stale(&dir);
                return Ok(dir);
            }
            Err(e) => last_err = format!("{}（{e}）", dir.display()),
        }
    }

    Err(AsrError::Plugin(format!(
        "无法创建 ASCII 临时目录：{last_err}。\
         可把数据目录换到纯英文路径（设置环境变量 VOICEDRAWER_DATA_DIR）后重试"
    )))
}

/// 清理中转目录里 24 小时前的残留（崩溃或强杀时来不及 Drop）。
fn sweep_stale(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(24 * 3600);
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        if meta.modified().map(|m| m < cutoff).unwrap_or(false) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vd-stage-test-{tag}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn ascii_path_passes_through() {
        let src = std::env::temp_dir().join("vd-stage-ascii.wav");
        std::fs::write(&src, b"RIFF").unwrap();
        let staged = stage_input(&src).unwrap();
        assert!(!staged.staged());
        assert_eq!(staged.path(), src.as_path());
        let _ = std::fs::remove_file(&src);
    }

    #[test]
    fn cjk_path_is_staged_and_cleaned_up() {
        let dir = unique_dir("cjk");
        let src = dir.join("会议录音.wav");
        std::fs::write(&src, b"RIFF-test-bytes").unwrap();

        let staged_path;
        {
            let staged = stage_input(&src).unwrap();
            assert!(staged.staged(), "非 ASCII 路径必须走暂存");
            assert!(
                is_portable_path(staged.path()),
                "暂存后路径必须是纯 ASCII：{}",
                staged.path().display()
            );
            let copied = std::fs::read(staged.path()).unwrap();
            assert_eq!(copied, b"RIFF-test-bytes");
            staged_path = staged.path().to_path_buf();
        }
        assert!(!staged_path.exists(), "Drop 后副本必须删除");
        assert!(src.exists(), "原文件绝不能被改动");
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stage_keeps_extension() {
        let dir = unique_dir("ext");
        let src = dir.join("录音.m4a");
        std::fs::write(&src, b"x").unwrap();
        let staged = stage_input(&src).unwrap();
        assert_eq!(
            staged.path().extension().and_then(|e| e.to_str()),
            Some("m4a"),
            "扩展名决定解码器，必须保留"
        );
        drop(staged);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn output_dir_is_ascii() {
        let dir = ascii_working_dir().expect("测试环境应能创建 ASCII 中转目录");
        assert!(is_portable_path(&dir));
    }
}
