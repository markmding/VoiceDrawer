//! VoiceDrawer · 声屉 —— LLM 能力抽象
//!
//! 本模块定义大模型调用的统一接口与错误分类：
//! - [`LlmProvider`]：OpenAI 兼容接口（[`openai::OpenAiLlmProvider`]）实现该 trait
//! - [`LlmError`]：带「可重试」语义的错误分类
//! - [`estimate_tokens`]：混合中英文的 token 估算，供 Map-Reduce 切块使用
//!
//! 安全约束：API Key 只进 `Authorization` 请求头，**绝不写进日志或错误消息**。

use std::future::Future;
use std::pin::Pin;

use crate::types::{LlmMessage, LlmResult};

pub mod openai;
pub mod prompt;
pub mod summarize;

/// 测试用的假 LLM（供其他模块的集成测试使用）。
#[cfg(test)]
pub mod testing {
    use super::{LlmError, LlmFuture, LlmMessage, LlmProvider, LlmResult};
    use std::sync::Mutex;

    /// 固定返回指定内容的假 LLM，并记录收到的 prompt。
    #[derive(Clone)]
    pub struct FakeLlm {
        response: String,
        seen: std::sync::Arc<Mutex<Vec<String>>>,
    }

    impl FakeLlm {
        /// 创建假 LLM
        pub fn new(response: impl Into<String>) -> Self {
            Self {
                response: response.into(),
                seen: std::sync::Arc::new(Mutex::new(Vec::new())),
            }
        }

        /// 取记录到的 prompt
        pub fn prompts(&self) -> Vec<String> {
            self.seen.lock().map(|v| v.clone()).unwrap_or_default()
        }
    }

    impl LlmProvider for FakeLlm {
        fn chat<'a>(
            &'a self,
            messages: &'a [LlmMessage],
            _temperature: Option<f32>,
            _max_tokens: Option<usize>,
        ) -> LlmFuture<'a> {
            Box::pin(async move {
                let prompt = messages
                    .iter()
                    .map(|m| m.content.as_str())
                    .collect::<Vec<_>>()
                    .join("\n");
                if let Ok(mut v) = self.seen.lock() {
                    v.push(prompt);
                }
                Ok(LlmResult {
                    content: self.response.clone(),
                    model: "fake".to_string(),
                    elapsed_ms: 0,
                    prompt_tokens: 0,
                    completion_tokens: 0,
                })
            })
        }

        fn name(&self) -> &str {
            "fake"
        }
    }

    /// 让未使用的类型不报警
    #[allow(dead_code)]
    fn _unused(_: LlmError) {}
}

/// LLM 调用返回的 Future。
///
/// 统一用装箱 Future 而非 `async fn in trait`，是为了保证返回值显式 `Send`——
/// Tauri command 与任务池都要跨线程 await 该 Future。
pub type LlmFuture<'a> = Pin<Box<dyn Future<Output = Result<LlmResult, LlmError>> + Send + 'a>>;

/// LLM 错误分类。
///
/// 分类依据 PRD §3.5.2 的重试策略：
/// 网络超时 / 5xx / 429 → 可重试；401 / 403 → 不重试；4xx 其他 → 不重试。
#[derive(Debug, Clone)]
pub enum LlmError {
    /// 未配置（缺 base_url、缺 api_key 等）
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
    /// 请求超时，可重试
    Timeout(String),
    /// 响应结构不符合预期，不可重试
    InvalidResponse(String),
}

impl LlmError {
    /// 判断该错误是否值得重试。
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            LlmError::Network(_)
                | LlmError::RateLimited(_)
                | LlmError::Server(_)
                | LlmError::Timeout(_)
        )
    }

    /// 保留错误分类（从而保留 `is_retryable` / `code` 语义），替换展示消息。
    pub fn with_message(&self, message: String) -> Self {
        match self {
            LlmError::NotConfigured(_) => LlmError::NotConfigured(message),
            LlmError::Network(_) => LlmError::Network(message),
            LlmError::Auth(_) => LlmError::Auth(message),
            LlmError::RateLimited(_) => LlmError::RateLimited(message),
            LlmError::Server(_) => LlmError::Server(message),
            LlmError::Client(_) => LlmError::Client(message),
            LlmError::Timeout(_) => LlmError::Timeout(message),
            LlmError::InvalidResponse(_) => LlmError::InvalidResponse(message),
        }
    }

    /// 稳定的机器可读错误码，供前端 `ErrorInfo.code` 使用。
    pub fn code(&self) -> &'static str {
        match self {
            LlmError::NotConfigured(_) => "not_configured",
            LlmError::Network(_) => "network",
            LlmError::Auth(_) => "auth",
            LlmError::RateLimited(_) => "rate_limited",
            LlmError::Server(_) => "server",
            LlmError::Client(_) => "client",
            LlmError::Timeout(_) => "timeout",
            LlmError::InvalidResponse(_) => "invalid_response",
        }
    }
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmError::NotConfigured(m) => write!(f, "未配置 LLM：{m}"),
            LlmError::Network(m) => write!(f, "网络错误：{m}"),
            LlmError::Auth(m) => write!(f, "鉴权失败：{m}"),
            LlmError::RateLimited(m) => write!(f, "请求被限流：{m}"),
            LlmError::Server(m) => write!(f, "服务端错误：{m}"),
            LlmError::Client(m) => write!(f, "请求被拒绝：{m}"),
            LlmError::Timeout(m) => write!(f, "执行超时：{m}"),
            LlmError::InvalidResponse(m) => write!(f, "响应格式错误：{m}"),
        }
    }
}

impl std::error::Error for LlmError {}

impl From<LlmError> for String {
    /// 转成 Tauri command 约定的 `String` 错误。
    fn from(e: LlmError) -> Self {
        e.to_string()
    }
}

/// LLM 能力接口。
///
/// 兼容 OpenAI Chat Completion 协议的服务商实现该 trait。
pub trait LlmProvider: Send + Sync {
    /// 一次性对话补全。
    ///
    /// - `messages`：对话消息
    /// - `temperature`：温度覆盖；`None` 表示用实现自身的默认值
    /// - `max_tokens`：最大输出 token 覆盖；`None` 表示用实现自身的默认值
    fn chat<'a>(
        &'a self,
        messages: &'a [LlmMessage],
        temperature: Option<f32>,
        max_tokens: Option<usize>,
    ) -> LlmFuture<'a>;

    /// 流式对话补全。
    ///
    /// 默认实现回落到非流式 [`LlmProvider::chat`]——对不区分流式/非流式的服务商足够用。
    fn chat_stream<'a>(
        &'a self,
        messages: &'a [LlmMessage],
        temperature: Option<f32>,
        max_tokens: Option<usize>,
    ) -> LlmFuture<'a> {
        Box::pin(async move { self.chat(messages, temperature, max_tokens).await })
    }

    /// 提供者名称（用于日志与 UI 展示）
    fn name(&self) -> &str;
}

/// 判断字符是否属于 CJK 文字、标点或全角范围。
///
/// 用于区分中英文 token 密度：中文约 1.5 字符/token，其他约 4 字符/token。
pub fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF    // 韩文字母
        | 0x2E80..=0x2FFF  // CJK 部首补充
        | 0x3000..=0x303F  // CJK 标点
        | 0x3040..=0x30FF  // 假名
        | 0x3130..=0x318F  // 韩文兼容字母
        | 0x3400..=0x4DBF  // CJK 扩展 A
        | 0x4E00..=0x9FFF  // CJK 基本区
        | 0xA960..=0xA97F  // CJK 扩展 B 补充
        | 0xAC00..=0xD7AF  // 韩文音节
        | 0xF900..=0xFAFF  // CJK 兼容表意
        | 0xFF00..=0xFFEF  // 全角形式
    )
}

/// 估算一段文本的 token 数。
///
/// 中文按 1.5 字符/token，其他按 4 字符/token，混合文本按字符分别累加后向上取整。
/// 该估算只用于 Map-Reduce 的切块阈值判断，不追求与服务端 tokenizer 完全一致。
pub fn estimate_tokens(text: &str) -> usize {
    let mut cjk = 0usize;
    let mut other = 0usize;
    for c in text.chars() {
        if is_cjk(c) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    let t = cjk as f64 / 1.5 + other as f64 / 4.0;
    t.ceil() as usize
}

/// 估算请求 prompt 的 token 数（内容字符数 / 2 + 每条消息 4 的固定开销）。
pub fn estimate_prompt_tokens(messages: &[LlmMessage]) -> usize {
    let chars: usize = messages.iter().map(|m| m.content.chars().count()).sum();
    chars / 2 + messages.len() * 4
}

/// 估算输出 token 数（字符数 / 2）。
pub fn estimate_completion_tokens(text: &str) -> usize {
    text.chars().count() / 2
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
        assert!(LlmError::Network("x".into()).is_retryable());
        assert!(LlmError::RateLimited("x".into()).is_retryable());
        assert!(LlmError::Server("x".into()).is_retryable());
        assert!(LlmError::Timeout("x".into()).is_retryable());

        assert!(!LlmError::Auth("x".into()).is_retryable());
        assert!(!LlmError::Client("x".into()).is_retryable());
        assert!(!LlmError::NotConfigured("x".into()).is_retryable());
        assert!(!LlmError::InvalidResponse("x".into()).is_retryable());
    }

    #[test]
    fn error_codes_are_stable() {
        assert_eq!(LlmError::Auth("x".into()).code(), "auth");
        assert_eq!(
            LlmError::InvalidResponse("x".into()).code(),
            "invalid_response"
        );
    }

    #[test]
    fn estimate_tokens_chinese_is_denser_than_english() {
        // 同等字符数下，中文的 token 数明显多于英文
        let zh = "这是一段中文会议记录内容"; // 12 个 CJK 字符 → 12/1.5 = 8
        let en = "abcdefghijkl"; // 12 个 ASCII 字符 → 12/4 = 3
        assert_eq!(estimate_tokens(zh), 8);
        assert_eq!(estimate_tokens(en), 3);
        assert!(estimate_tokens(zh) > estimate_tokens(en));
    }

    #[test]
    fn estimate_tokens_empty_is_zero() {
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn estimate_tokens_mixed_text_uses_both_densities() {
        // 4 个 CJK（4/1.5 ≈ 2.67）+ 8 个 ASCII（8/4 = 2）= 4.67 → 向上取整 5
        let mixed = "会议记录abcdefgh";
        assert_eq!(estimate_tokens(mixed), 5);
    }

    #[test]
    fn estimate_tokens_scales_with_length() {
        let short = "会议";
        let long = "会议".repeat(100);
        // 向上取整发生在求和之后，因此不是严格线性，但应显著增长
        assert!(estimate_tokens(&long) > estimate_tokens(short) * 50);
        assert!(estimate_tokens(&long) <= estimate_tokens(short) * 100);
    }

    #[test]
    fn is_cjk_detection() {
        assert!(is_cjk('中'));
        assert!(is_cjk('，'));
        assert!(!is_cjk('a'));
        assert!(!is_cjk(' '));
    }

    #[test]
    fn estimate_prompt_tokens_adds_per_message_overhead() {
        let messages = vec![LlmMessage::user("abcd"), LlmMessage::system("efgh")];
        // 8 字符 / 2 + 2 条消息 * 4
        assert_eq!(estimate_prompt_tokens(&messages), 4 + 8);
    }

    #[test]
    fn estimate_completion_tokens_is_half_chars() {
        assert_eq!(estimate_completion_tokens("abcd"), 2);
    }

    #[test]
    fn redact_helpers() {
        assert_eq!(redact_secret("key=sk-1", "sk-1"), "key=***");
        assert_eq!(
            redact_url_credentials("https://u:p@h/v1"),
            "https://***@h/v1"
        );
    }
}
