//! VoiceDrawer · 声屉 —— ASR 能力抽象
//!
//! 本模块定义语音识别（ASR）的统一接口、错误分类与本地插件模型：
//! - [`AsrProvider`]：远端服务与本地插件共用的能力接口
//! - [`AsrError`]：带「可重试」语义的错误分类，供任务池决定是否重试
//! - [`AsrPluginManifest`] / [`AsrPlugin`]：本地插件的 `manifest.json` 结构与解析结果
//!
//! 硬约束（PRD §3.6）：
//! - **必须请求段落级时间戳**，逐句跳转与合并去重都依赖它
//! - API Key 只进请求头，**绝不写进日志或错误消息**
//! - 本地插件以独立进程调用，参数走 argv 数组，**绝不经 shell**

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::plugins::RuntimeMode;
use crate::types::AsrResult;

pub mod local;
pub mod remote;
pub mod stage;

pub use remote::RemoteAsrProvider;

/// ASR 调用返回的 Future。
///
/// 统一用装箱 Future 而非 `async fn in trait`，是为了保证返回值显式 `Send`——
/// Tauri command 与任务池都要跨线程 await 该 Future。
pub type AsrFuture<'a> = Pin<Box<dyn Future<Output = Result<AsrResult, AsrError>> + Send + 'a>>;

/// ASR 错误分类。
///
/// 分类依据 PRD §3.5.2 的重试策略：
/// 网络超时 / 5xx / 429 → 可重试；401 / 403 → 不重试；4xx 其他 → 不重试。
#[derive(Debug, Clone)]
pub enum AsrError {
    /// 未配置（缺 base_url、缺 api_key、插件未安装等）
    NotConfigured(String),
    /// 网络层错误，可重试
    Network(String),
    /// 鉴权失败（401 / 403），不可重试
    Auth(String),
    /// 触发限流（429），可重试
    RateLimited(String),
    /// 服务端错误（5xx），可重试
    Server(String),
    /// 客户端错误（4xx 其他），不可重试
    Client(String),
    /// 本地文件读写错误
    Io(String),
    /// 本地插件加载或执行错误
    Plugin(String),
    /// 执行超时，可重试
    Timeout(String),
}

impl AsrError {
    /// 判断该错误是否值得重试。
    ///
    /// 对齐 PRD §3.5.2：网络超时、5xx、429 可重试；鉴权失败与其余客户端错误不可重试。
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            AsrError::Network(_)
                | AsrError::RateLimited(_)
                | AsrError::Server(_)
                | AsrError::Timeout(_)
        )
    }

    /// 稳定的机器可读错误码，供前端 `ErrorInfo.code` 使用。
    pub fn code(&self) -> &'static str {
        match self {
            AsrError::NotConfigured(_) => "not_configured",
            AsrError::Network(_) => "network",
            AsrError::Auth(_) => "auth",
            AsrError::RateLimited(_) => "rate_limited",
            AsrError::Server(_) => "server",
            AsrError::Client(_) => "client",
            AsrError::Io(_) => "io",
            AsrError::Plugin(_) => "plugin",
            AsrError::Timeout(_) => "timeout",
        }
    }
}

impl std::fmt::Display for AsrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AsrError::NotConfigured(m) => write!(f, "未配置 ASR：{m}"),
            AsrError::Network(m) => write!(f, "网络错误：{m}"),
            AsrError::Auth(m) => write!(f, "鉴权失败：{m}"),
            AsrError::RateLimited(m) => write!(f, "请求被限流：{m}"),
            AsrError::Server(m) => write!(f, "服务端错误：{m}"),
            AsrError::Client(m) => write!(f, "请求被拒绝：{m}"),
            AsrError::Io(m) => write!(f, "文件读写失败：{m}"),
            AsrError::Plugin(m) => write!(f, "本地插件错误：{m}"),
            AsrError::Timeout(m) => write!(f, "执行超时：{m}"),
        }
    }
}

impl std::error::Error for AsrError {}

impl From<AsrError> for String {
    /// 转成 Tauri command 约定的 `String` 错误。
    fn from(e: AsrError) -> Self {
        e.to_string()
    }
}

impl From<std::io::Error> for AsrError {
    fn from(e: std::io::Error) -> Self {
        AsrError::Io(e.to_string())
    }
}

/// ASR 能力接口。
///
/// 远端服务（[`remote::RemoteAsrProvider`]）与本地插件
/// （[`local::LocalAsrProvider`]）都实现该 trait，任务池据此统一调度。
pub trait AsrProvider: Send + Sync {
    /// 转写一个音频文件。
    ///
    /// - `audio_path`：待转写的音频文件路径
    /// - `lang`：语言提示（如 `zh` / `en`）；`None` 表示交由实现自行决定
    ///
    /// 返回的 Future 必须 `Send`，以便在 Tauri command 与任务池中跨线程 await。
    fn transcribe<'a>(&'a self, audio_path: &'a Path, lang: Option<&'a str>) -> AsrFuture<'a>;

    /// 带 ASR initial prompt 的转写。
    ///
    /// 默认忽略 prompt 退回 [`Self::transcribe`]：不支持提示词的自定义 CLI 插件
    /// 用这个默认实现；本地 whisper / 远端 OpenAI 兼容接口会覆盖它。
    fn transcribe_with_prompt<'a>(
        &'a self,
        audio_path: &'a Path,
        lang: Option<&'a str>,
        _prompt: Option<&'a str>,
    ) -> AsrFuture<'a> {
        self.transcribe(audio_path, lang)
    }

    /// 提供者名称（用于日志与 UI 展示）
    fn name(&self) -> &str;
}

/// 远端优先、本地兜底的 ASR 组合提供者（**过渡期保留**）。
///
/// # 策略
///
/// 1. 远端配置有效（base_url + API Key + model 齐全）时**先走远端** —— 识别质量通常更好
/// 2. 远端失败就**立刻**改走本地插件，同一段音频不必连挂两次
/// 3. 第一次远端失败后，本轮任务剩余分片直接走本地（`remote_down`），
///    否则长录音会在每个分片上都白等一次超时
///
/// 远端/本地任一缺失时退化为单提供者；两者都不可用时由调用方在构造阶段报错。
///
/// > **注意**：0.15.1 起主链路（`pipeline::build_asr_provider`）改为按
/// > `config.asr.provider` **显式选择**远端或本地（与向量库同构），
/// > 不再隐式回落。本类型仅保留给测试与将来可能的复合场景，主链路不再使用。
#[cfg(test)]
pub struct FallbackAsrProvider {
    remote: Option<std::sync::Arc<dyn AsrProvider>>,
    local: Option<std::sync::Arc<dyn AsrProvider>>,
    /// 本轮任务内远端已确认不可用
    remote_down: std::sync::atomic::AtomicBool,
}

#[cfg(test)]
impl FallbackAsrProvider {
    /// 组合远端与本地提供者。两者都为 `None` 时返回 [`AsrError::NotConfigured`]。
    pub fn new(
        remote: Option<std::sync::Arc<dyn AsrProvider>>,
        local: Option<std::sync::Arc<dyn AsrProvider>>,
    ) -> Result<Self, AsrError> {
        if remote.is_none() && local.is_none() {
            return Err(AsrError::NotConfigured(
                "既没有可用的远端 ASR 配置，也没有可用的本地 ASR 插件".to_string(),
            ));
        }
        Ok(Self {
            remote,
            local,
            remote_down: std::sync::atomic::AtomicBool::new(false),
        })
    }

    /// 是否有远端提供者参与
    pub fn has_remote(&self) -> bool {
        self.remote.is_some()
    }

    /// 是否有本地提供者参与
    pub fn has_local(&self) -> bool {
        self.local.is_some()
    }
}

#[cfg(test)]
impl AsrProvider for FallbackAsrProvider {
    fn transcribe<'a>(&'a self, audio_path: &'a Path, lang: Option<&'a str>) -> AsrFuture<'a> {
        self.transcribe_with_prompt(audio_path, lang, None)
    }

    fn transcribe_with_prompt<'a>(
        &'a self,
        audio_path: &'a Path,
        lang: Option<&'a str>,
        prompt: Option<&'a str>,
    ) -> AsrFuture<'a> {
        Box::pin(async move {
            let mut remote_error: Option<AsrError> = None;

            if let Some(remote) = self.remote.as_ref() {
                if !self.remote_down.load(std::sync::atomic::Ordering::Relaxed) {
                    match remote
                        .transcribe_with_prompt(audio_path, lang, prompt)
                        .await
                    {
                        Ok(result) => return Ok(result),
                        Err(e) => {
                            // 任何失败都标记本轮远端不可用：鉴权/配置错误下重试无意义，
                            // 网络错误下只会在每个分片上重复等超时。
                            self.remote_down
                                .store(true, std::sync::atomic::Ordering::Relaxed);
                            eprintln!("[VoiceDrawer] 远端 ASR 失败，改用本地插件：{e}");
                            remote_error = Some(e);
                        }
                    }
                }
            }

            let Some(local) = self.local.as_ref() else {
                // 没有本地兜底：原样抛出远端错误，保留可重试语义
                return Err(remote_error.unwrap_or_else(|| {
                    AsrError::NotConfigured("本地 ASR 插件不可用".to_string())
                }));
            };

            match local.transcribe_with_prompt(audio_path, lang, prompt).await {
                Ok(result) => Ok(result),
                Err(local_err) => {
                    // 两边都失败：把两条错误都带上，用户才知道该修哪边。
                    // 归类为 Plugin（不可重试）—— 本地插件失败几乎都是环境问题，
                    // 自动重试只会重复弹进程、重复失败。
                    Err(AsrError::Plugin(match remote_error {
                        Some(r) => format!("远端与本地均失败。远端：{r}；本地：{local_err}"),
                        None => format!("本地插件失败：{local_err}"),
                    }))
                }
            }
        })
    }

    fn name(&self) -> &str {
        "asr.remote-first"
    }
}

/// 本地 ASR 插件的 `manifest.json` 结构。
///
/// 字段与 PRD §5 的插件包规范一致；未知字段（如 `runtime` / `sha256`）会被忽略。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrPluginManifest {
    /// 插件唯一 id（形如 `asr.whisper-local`）
    pub id: String,
    /// 展示名
    #[serde(default)]
    pub name: String,
    /// 插件版本（独立于主程序版本）
    #[serde(default)]
    pub version: String,
    /// 插件类型：`whisper-cli` / `custom-cli` / `sherpa-onnx-sensevoice`
    #[serde(rename = "type", default)]
    pub plugin_type: String,
    /// 目标平台：`any` / `windows` / `linux` / `macos`
    #[serde(default = "default_any")]
    pub platform: String,
    /// 目标架构：`any` / `x86_64` / `aarch64`
    #[serde(default = "default_any")]
    pub arch: String,
    /// 可执行文件名：`bundled` 时相对插件目录；`system` 时是 PATH 里的命令名。
    pub entry: String,
    /// 运行时来源（PRD §5.10）：`system` = 调用系统环境（默认最小包）；
    /// `bundled` = 随包自带（plus 集成包）。缺省 `bundled`，兼容旧清单。
    #[serde(default)]
    pub runtime_mode: RuntimeMode,
    /// 模型文件路径（相对插件目录），可缺省
    #[serde(default)]
    pub model: Option<String>,
    /// 附加模型文件（键为用途，值为相对插件目录的路径）；如 SenseVoice 的
    /// `tokens`。路径加载时同样经过插件目录沙箱校验。
    #[serde(default)]
    pub model_files: HashMap<String, String>,
    /// 能力标记，如 `asr` / `asr.timestamps`
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// 插件自定义参数（键值对，值类型随插件而定）
    #[serde(default)]
    pub args: HashMap<String, serde_json::Value>,
}

fn default_any() -> String {
    "any".to_string()
}

impl AsrPluginManifest {
    /// 读取 `args` 中的字符串参数。
    pub fn arg_str(&self, key: &str) -> Option<&str> {
        self.args.get(key).and_then(|v| v.as_str())
    }

    /// 读取 `args` 中的整数参数（兼容 JSON 数字与数字字符串）。
    pub fn arg_u64(&self, key: &str) -> Option<u64> {
        let v = self.args.get(key)?;
        if let Some(n) = v.as_u64() {
            return Some(n);
        }
        v.as_str().and_then(|s| s.trim().parse::<u64>().ok())
    }
}

/// 已解析的本地 ASR 插件（manifest + 绝对路径）。
#[derive(Debug, Clone)]
pub struct AsrPlugin {
    /// 原始 manifest
    pub manifest: AsrPluginManifest,
    /// 插件目录
    pub dir: PathBuf,
    /// 可执行文件绝对路径
    pub entry_path: PathBuf,
    /// 模型文件绝对路径
    pub model_path: Option<PathBuf>,
    /// 附加模型文件的绝对路径（键为用途）
    pub model_files: HashMap<String, PathBuf>,
}

impl AsrPlugin {
    /// 判断插件的 platform / arch 是否与当前运行环境匹配。
    ///
    /// manifest 里写 `any` 表示不限；写具体值时必须完全匹配。
    pub fn is_compatible(&self) -> bool {
        platform_matches(&self.manifest.platform) && arch_matches(&self.manifest.arch)
    }

    /// 是否具备段落级时间戳能力。
    pub fn supports_timestamps(&self) -> bool {
        self.manifest
            .capabilities
            .iter()
            .any(|c| c == "asr.timestamps" || c == "timestamps")
    }

    /// 插件当前是否可用（平台匹配 + 可执行文件存在）。
    pub fn is_usable(&self) -> bool {
        self.is_compatible()
            && crate::plugins::entry_exists(&self.entry_path, self.manifest.runtime_mode)
    }

    /// 转换为前端展示用的插件信息。
    ///
    /// `enabled` 由调用方给出——是否启用取决于用户配置，不在此处决定。
    pub fn to_info(&self, enabled: bool, source: &str) -> crate::types::AsrPluginInfo {
        crate::types::AsrPluginInfo {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            version: self.manifest.version.clone(),
            plugin_type: self.manifest.plugin_type.clone(),
            platform: self.manifest.platform.clone(),
            capabilities: self.manifest.capabilities.clone(),
            entry_path: self.entry_path.to_string_lossy().to_string(),
            entry_exists: crate::plugins::entry_exists(
                &self.entry_path,
                self.manifest.runtime_mode,
            ),
            runtime_mode: self.manifest.runtime_mode.as_str().to_string(),
            model_path: self
                .model_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            // 多文件模型（如 SenseVoice 的 ONNX + tokens）必须全部存在才算就绪。
            model_exists: self.model_path.as_ref().is_some_and(|p| p.is_file())
                && self.model_files.values().all(|p| p.is_file()),
            enabled,
            source: source.to_string(),
            error: None,
        }
    }
}

/// 判断 manifest 声明的平台是否匹配当前系统。
pub fn platform_matches(declared: &str) -> bool {
    let d = declared.trim().to_ascii_lowercase();
    d.is_empty() || d == "any" || d == "*" || d == current_platform()
}

/// 判断 manifest 声明的架构是否匹配当前系统。
pub fn arch_matches(declared: &str) -> bool {
    let d = declared.trim().to_ascii_lowercase();
    d.is_empty() || d == "any" || d == "*" || d == current_arch()
}

/// 当前操作系统标识（`windows` / `macos` / `linux` / `unknown`）。
pub fn current_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unknown"
    }
}

/// 当前 CPU 架构标识（`x86_64` / `aarch64` / `unknown`）。
pub fn current_arch() -> &'static str {
    if cfg!(target_arch = "x86_64") {
        "x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "unknown"
    }
}

/// 把文本中出现的密钥字面量替换为掩码。
///
/// 用于确保 API Key 不会随错误信息或日志泄漏。
pub fn redact_secret(text: &str, secret: &str) -> String {
    if secret.trim().is_empty() {
        return text.to_string();
    }
    text.replace(secret, "***")
}

/// 脱敏 URL 中的 `user:pass@` 凭据段。
///
/// 只处理 `://` 之后的 authority 部分，不动路径与查询串。
pub fn redact_url_credentials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find("://") {
        let (head, tail) = rest.split_at(idx + 3);
        out.push_str(head);
        let end = tail
            .find(['/', ' ', '"', '\'', '?', '#', '\t'])
            .unwrap_or(tail.len());
        let (authority, remainder) = tail.split_at(end);
        match authority.rfind('@') {
            Some(at) => {
                out.push_str("***@");
                out.push_str(&authority[at + 1..]);
            }
            None => out.push_str(authority),
        }
        rest = remainder;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retryable_classification_matches_prd() {
        assert!(AsrError::Network("x".into()).is_retryable());
        assert!(AsrError::RateLimited("x".into()).is_retryable());
        assert!(AsrError::Server("x".into()).is_retryable());
        assert!(AsrError::Timeout("x".into()).is_retryable());

        assert!(!AsrError::Auth("x".into()).is_retryable());
        assert!(!AsrError::Client("x".into()).is_retryable());
        assert!(!AsrError::NotConfigured("x".into()).is_retryable());
        assert!(!AsrError::Io("x".into()).is_retryable());
        assert!(!AsrError::Plugin("x".into()).is_retryable());
    }

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(AsrError::Auth("x".into()).code(), "auth");
        assert_eq!(AsrError::Timeout("x".into()).code(), "timeout");
        assert_eq!(AsrError::Plugin("x".into()).code(), "plugin");
    }

    #[test]
    fn display_is_human_readable() {
        let msg = AsrError::RateLimited("HTTP 429".into()).to_string();
        assert!(msg.contains("429"));
        assert!(msg.contains("限流"));
    }

    #[test]
    fn manifest_parses_reference_layout() {
        let raw = r#"{
            "schema_version": 1,
            "id": "asr.whisper-local",
            "name": "Whisper 本地识别",
            "version": "1.0.0",
            "type": "whisper-cli",
            "platform": "any",
            "arch": "any",
            "entry": "whisper-cli.exe",
            "model": "models/ggml-base.bin",
            "capabilities": ["asr", "asr.timestamps"],
            "args": { "threads": 4, "language": "auto" },
            "runtime": { "min_ram_mb": 512 }
        }"#;
        let m: AsrPluginManifest = serde_json::from_str(raw).expect("manifest should parse");
        assert_eq!(m.id, "asr.whisper-local");
        assert_eq!(m.plugin_type, "whisper-cli");
        assert_eq!(m.entry, "whisper-cli.exe");
        assert_eq!(m.model.as_deref(), Some("models/ggml-base.bin"));
        assert_eq!(m.arg_u64("threads"), Some(4));
        assert_eq!(m.arg_str("language"), Some("auto"));
        assert!(m.capabilities.contains(&"asr.timestamps".to_string()));
    }

    #[test]
    fn manifest_arg_accepts_numeric_string() {
        let raw = r#"{"id":"x","type":"custom-cli","entry":"a.sh","args":{"threads":"8"}}"#;
        let m: AsrPluginManifest = serde_json::from_str(raw).unwrap();
        assert_eq!(m.arg_u64("threads"), Some(8));
        assert_eq!(m.arg_u64("missing"), None);
    }

    #[test]
    fn platform_and_arch_matching() {
        assert!(platform_matches("any"));
        assert!(platform_matches(""));
        assert!(platform_matches(current_platform()));
        assert!(!platform_matches("plan9"));
        assert!(arch_matches("any"));
        assert!(arch_matches(current_arch()));
    }

    #[test]
    fn redact_secret_masks_key() {
        let out = redact_secret("failed with sk-abc123", "sk-abc123");
        assert_eq!(out, "failed with ***");
        assert!(!out.contains("sk-abc123"));
    }

    #[test]
    fn redact_secret_ignores_empty() {
        assert_eq!(redact_secret("plain", ""), "plain");
    }

    #[test]
    fn redact_url_credentials_masks_userinfo() {
        let out = redact_url_credentials("failed to reach https://user:pw@example.com/v1/x");
        assert!(!out.contains("user:pw"));
        assert!(out.contains("https://***@example.com/v1/x"));
    }

    #[test]
    fn redact_url_credentials_keeps_plain_url() {
        let out = redact_url_credentials("https://example.com/v1/x");
        assert_eq!(out, "https://example.com/v1/x");
    }

    // ── 远端优先 / 本地兜底 ──

    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// 桩提供者：固定成功或固定失败，并记录被调用次数
    struct Stub {
        label: &'static str,
        error: Option<AsrError>,
        calls: Arc<AtomicUsize>,
    }

    impl Stub {
        fn ok(label: &'static str, calls: Arc<AtomicUsize>) -> Arc<dyn AsrProvider> {
            Arc::new(Self {
                label,
                error: None,
                calls,
            })
        }
        fn fail(
            label: &'static str,
            error: AsrError,
            calls: Arc<AtomicUsize>,
        ) -> Arc<dyn AsrProvider> {
            Arc::new(Self {
                label,
                error: Some(error),
                calls,
            })
        }
    }

    impl AsrProvider for Stub {
        fn transcribe<'a>(&'a self, _audio: &'a Path, _lang: Option<&'a str>) -> AsrFuture<'a> {
            Box::pin(async move {
                self.calls.fetch_add(1, Ordering::Relaxed);
                match &self.error {
                    Some(e) => Err(e.clone()),
                    None => Ok(AsrResult {
                        text: format!("from {}", self.label),
                        segments: Vec::new(),
                        model: self.label.to_string(),
                        elapsed_ms: 1,
                    }),
                }
            })
        }

        fn name(&self) -> &str {
            self.label
        }
    }

    #[tokio::test]
    async fn remote_first_is_used_when_it_works() {
        let remote_calls = Arc::new(AtomicUsize::new(0));
        let local_calls = Arc::new(AtomicUsize::new(0));
        let p = FallbackAsrProvider::new(
            Some(Stub::ok("remote", remote_calls.clone())),
            Some(Stub::ok("local", local_calls.clone())),
        )
        .unwrap();

        let r = p.transcribe(Path::new("a.wav"), Some("zh")).await.unwrap();
        assert_eq!(r.text, "from remote");
        assert_eq!(remote_calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            local_calls.load(Ordering::Relaxed),
            0,
            "远端成功时不该动本地插件"
        );
    }

    #[tokio::test]
    async fn falls_back_to_local_and_stops_retrying_remote() {
        let remote_calls = Arc::new(AtomicUsize::new(0));
        let local_calls = Arc::new(AtomicUsize::new(0));
        let p = FallbackAsrProvider::new(
            Some(Stub::fail(
                "remote",
                AsrError::Network("timeout".into()),
                remote_calls.clone(),
            )),
            Some(Stub::ok("local", local_calls.clone())),
        )
        .unwrap();

        let first = p.transcribe(Path::new("a.wav"), None).await.unwrap();
        let second = p.transcribe(Path::new("b.wav"), None).await.unwrap();
        assert_eq!(first.text, "from local");
        assert_eq!(second.text, "from local");
        assert_eq!(
            remote_calls.load(Ordering::Relaxed),
            1,
            "远端失败后本轮不再重试，避免每个分片都白等一次超时"
        );
        assert_eq!(local_calls.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn local_only_works_without_remote_config() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = FallbackAsrProvider::new(None, Some(Stub::ok("local", calls))).unwrap();
        assert!(!p.has_remote());
        assert_eq!(
            p.transcribe(Path::new("a.wav"), None).await.unwrap().text,
            "from local"
        );
    }

    #[tokio::test]
    async fn both_providers_missing_is_not_configured() {
        assert!(matches!(
            FallbackAsrProvider::new(None, None),
            Err(AsrError::NotConfigured(_))
        ));
    }

    #[tokio::test]
    async fn both_failing_reports_both_causes() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = FallbackAsrProvider::new(
            Some(Stub::fail(
                "remote",
                AsrError::Auth("401".into()),
                calls.clone(),
            )),
            Some(Stub::fail(
                "local",
                AsrError::Plugin("fail read input file".into()),
                calls,
            )),
        )
        .unwrap();

        let err = p.transcribe(Path::new("a.wav"), None).await.unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("远端"), "错误里要能看出远端也失败过：{msg}");
        assert!(msg.contains("本地"), "错误里要能看出本地失败原因：{msg}");
        assert!(
            !err.is_retryable(),
            "两边都失败属于环境问题，自动重试无意义"
        );
    }

    #[tokio::test]
    async fn remote_only_failure_keeps_retry_semantics() {
        let calls = Arc::new(AtomicUsize::new(0));
        let p = FallbackAsrProvider::new(
            Some(Stub::fail(
                "remote",
                AsrError::Network("reset".into()),
                calls,
            )),
            None,
        )
        .unwrap();
        let err = p.transcribe(Path::new("a.wav"), None).await.unwrap_err();
        assert!(err.is_retryable(), "没有本地兜底时，网络错误仍应可重试");
    }
}
