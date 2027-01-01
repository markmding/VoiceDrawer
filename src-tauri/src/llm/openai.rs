//! VoiceDrawer · 声屉 —— OpenAI 兼容 Chat Completion
//!
//! - POST `{base_url}/v1/chat/completions`
//! - **支持 SSE 流式**：`stream: true` 时解析 `data: {...}` 行，累积 `choices[0].delta.content`，
//!   遇到 `data: [DONE]` 结束
//! - 非流式读 `choices[0].message.content`
//!
//! 安全约束：API Key 只进 `Authorization` 请求头，**绝不写进日志或错误消息**。

use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::types::{LlmMessage, LlmResult};

use super::{
    LlmError, LlmFuture, LlmProvider, estimate_completion_tokens, estimate_prompt_tokens,
    redact_secret, redact_url_credentials,
};

/// OpenAI 兼容的 LLM 提供者。
pub struct OpenAiLlmProvider {
    base_url: String,
    api_key: String,
    model: String,
    timeout: Duration,
    temperature: Option<f32>,
    max_tokens: Option<usize>,
    client: reqwest::Client,
}

impl OpenAiLlmProvider {
    /// 构造 OpenAI 兼容的 LLM 提供者。
    ///
    /// - `base_url`：服务根地址，如 `https://api.example.com`。末尾可带 `/v1`，不会重复拼接
    /// - `api_key`：只写入请求头，不落日志
    /// - `model`：模型标识
    /// - `timeout`：单次请求超时
    /// - `temperature`：默认温度；`None` 表示不在请求体里带该字段
    /// - `max_tokens`：默认最大输出 token；`None` 表示不在请求体里带该字段
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        timeout: Duration,
        temperature: Option<f32>,
        max_tokens: Option<usize>,
    ) -> Result<Self, LlmError> {
        let base_url = base_url.into();
        let api_key = api_key.into();

        if base_url.trim().is_empty() {
            return Err(LlmError::NotConfigured(
                "未设置 LLM 服务地址（base_url）".to_string(),
            ));
        }
        if api_key.trim().is_empty() {
            return Err(LlmError::NotConfigured("未设置 LLM 的 API Key".to_string()));
        }

        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| LlmError::Network(format!("构建 HTTP 客户端失败：{e}")))?;

        Ok(Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            model: model.into(),
            timeout,
            temperature,
            max_tokens,
            client,
        })
    }

    /// 请求超时
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// 覆盖默认温度。
    pub fn set_temperature(&mut self, temperature: Option<f32>) {
        self.temperature = temperature;
    }

    /// 覆盖默认最大输出 token。
    pub fn set_max_tokens(&mut self, max_tokens: Option<usize>) {
        self.max_tokens = max_tokens;
    }

    /// 对话接口地址。
    ///
    /// base_url 已以 `/v1` 结尾时直接拼接，避免出现 `/v1/v1/...`。
    fn endpoint(&self) -> String {
        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/v1") {
            format!("{base}/chat/completions")
        } else {
            format!("{base}/v1/chat/completions")
        }
    }

    /// 组装请求体。
    fn build_body<'a>(
        &'a self,
        messages: &'a [LlmMessage],
        temperature: Option<f32>,
        max_tokens: Option<usize>,
        stream: bool,
    ) -> ChatRequest<'a> {
        ChatRequest {
            model: &self.model,
            messages,
            temperature: temperature.or(self.temperature),
            max_tokens: max_tokens.or(self.max_tokens),
            stream,
        }
    }

    /// 脱敏：抹掉 api_key 与 URL 里的凭据。
    fn sanitize(&self, msg: &str) -> String {
        redact_url_credentials(&redact_secret(msg, &self.api_key))
    }

    /// 把 reqwest 错误映射到 [`LlmError`]。
    fn map_reqwest_error(&self, e: reqwest::Error) -> LlmError {
        if e.is_timeout() {
            return LlmError::Timeout(format!("请求超时（上限 {} 秒）", self.timeout.as_secs()));
        }
        LlmError::Network(self.sanitize(&format!("请求失败：{e}")))
    }

    /// 把 HTTP 状态码映射到 [`LlmError`]。
    fn map_status(&self, status: StatusCode, body: &str) -> LlmError {
        let snippet: String = body.chars().take(500).collect();
        let detail = format!("HTTP {}：{}", status.as_u16(), self.sanitize(&snippet));
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            LlmError::Auth(detail)
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            LlmError::RateLimited(detail)
        } else if status.is_server_error() {
            LlmError::Server(detail)
        } else {
            LlmError::Client(detail)
        }
    }

    /// 发起一次请求并读取完整响应体。
    async fn post(&self, body: &ChatRequest<'_>) -> Result<reqwest::Response, LlmError> {
        let resp = self
            .client
            .post(self.endpoint())
            .bearer_auth(&self.api_key)
            .json(body)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| self.map_reqwest_error(e))?;

        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(self.map_status(status, &text));
        }
        Ok(resp)
    }
}

impl LlmProvider for OpenAiLlmProvider {
    fn chat<'a>(
        &'a self,
        messages: &'a [LlmMessage],
        temperature: Option<f32>,
        max_tokens: Option<usize>,
    ) -> LlmFuture<'a> {
        Box::pin(async move {
            let started = Instant::now();
            let body = self.build_body(messages, temperature, max_tokens, false);
            let resp = self.post(&body).await?;

            let text = resp
                .text()
                .await
                .map_err(|e| LlmError::Network(self.sanitize(&format!("读取响应体失败：{e}"))))?;

            let (content, model) = parse_chat_response(&text)?;
            let content = content.trim().to_string();

            Ok(LlmResult {
                prompt_tokens: estimate_prompt_tokens(messages),
                completion_tokens: estimate_completion_tokens(&content),
                content,
                model,
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        })
    }

    fn chat_stream<'a>(
        &'a self,
        messages: &'a [LlmMessage],
        temperature: Option<f32>,
        max_tokens: Option<usize>,
    ) -> LlmFuture<'a> {
        Box::pin(async move {
            let started = Instant::now();
            let body = self.build_body(messages, temperature, max_tokens, true);
            let resp = self.post(&body).await?;

            let (content, model) = read_sse(resp).await?;
            let content = content.trim().to_string();

            Ok(LlmResult {
                prompt_tokens: estimate_prompt_tokens(messages),
                completion_tokens: estimate_completion_tokens(&content),
                content,
                model,
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        })
    }

    fn name(&self) -> &str {
        "openai"
    }
}

/// Chat Completion 请求体。
#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: &'a [LlmMessage],
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<usize>,
    stream: bool,
}

/// Chat Completion 响应体。
#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
    /// 有些服务把错误塞进 200 响应体
    #[serde(default)]
    error: Option<serde_json::Value>,
}

/// 单个候选结果。
#[derive(Debug, Deserialize)]
struct ChatChoice {
    #[serde(default)]
    message: Option<ChatMessage>,
    /// 流式响应里的增量
    #[serde(default)]
    delta: Option<ChatDelta>,
}

/// 非流式的消息体。
#[derive(Debug, Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: Option<String>,
}

/// 流式的增量体。
#[derive(Debug, Deserialize)]
struct ChatDelta {
    #[serde(default)]
    content: Option<String>,
}

/// SSE 单条事件的数据体。
#[derive(Debug, Deserialize)]
struct SseChunk {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    choices: Vec<ChatChoice>,
}

/// 解析非流式的 Chat Completion 响应。
///
/// 返回 `(正文, 模型名)`；模型名缺失时回退为空串。
pub(crate) fn parse_chat_response(json: &str) -> Result<(String, String), LlmError> {
    let v: ChatResponse = serde_json::from_str(json)
        .map_err(|e| LlmError::InvalidResponse(format!("解析响应失败：{e}")))?;

    if let Some(err) = v.error {
        let detail: String = err.to_string().chars().take(300).collect();
        return Err(LlmError::Client(format!("LLM 服务返回错误：{detail}")));
    }

    let content = v
        .choices
        .first()
        .and_then(|c| c.message.as_ref())
        .and_then(|m| m.content.clone())
        .ok_or_else(|| {
            LlmError::InvalidResponse("响应缺少 choices[0].message.content".to_string())
        })?;

    Ok((content, v.model.unwrap_or_default()))
}

/// 判断一行 SSE 是否是结束标记。
pub(crate) fn sse_is_done(line: &str) -> bool {
    let t = line.trim();
    t.strip_prefix("data:").map(|d| d.trim()) == Some("[DONE]")
}

/// 从一行 SSE 中提取增量正文与模型名。
///
/// 非 `data:` 行、结束标记、无法解析的行都返回 `None`。
fn sse_line_parts(line: &str) -> Option<(Option<String>, Option<String>)> {
    let t = line.trim();
    let payload = t.strip_prefix("data:")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let chunk: SseChunk = serde_json::from_str(payload).ok()?;
    let content = chunk
        .choices
        .first()
        .and_then(|c| c.delta.as_ref())
        .and_then(|d| d.content.clone())
        .filter(|s| !s.is_empty());
    Some((chunk.model, content))
}

/// 从一行 SSE 中提取增量正文。
///
/// 非 `data:` 行、结束标记、空增量都返回 `None`。
#[cfg(test)]
pub(crate) fn sse_line_content(line: &str) -> Option<String> {
    sse_line_parts(line).and_then(|(_, content)| content)
}

/// SSE 增量累加器：把 `data:` 行累积成完整正文。
#[derive(Debug, Default)]
struct SseAccumulator {
    content: String,
    model: String,
}

impl SseAccumulator {
    /// 喂入一行 SSE；返回 `false` 表示流已结束（`data: [DONE]`）。
    fn push_line(&mut self, line: &str) -> bool {
        if sse_is_done(line) {
            return false;
        }
        if let Some((model, content)) = sse_line_parts(line) {
            if self.model.is_empty() {
                if let Some(m) = model {
                    self.model = m;
                }
            }
            if let Some(c) = content {
                self.content.push_str(&c);
            }
        }
        true
    }
}

/// 解析一组 SSE 行，返回累积正文。
///
/// 遇到 `data: [DONE]` 即停止。无法解析的行被忽略。
#[cfg(test)]
pub(crate) fn parse_sse_lines<I: IntoIterator<Item = String>>(lines: I) -> String {
    let mut acc = SseAccumulator::default();
    for line in lines {
        if !acc.push_line(&line) {
            break;
        }
    }
    acc.content
}

/// 把 `chunk` 追加进字节缓冲，并只对**完整行**（以 `\n` 为止）解码后送入累加器。
///
/// 关键：UTF-8 多字节字符（中文 3 字节等）可能被网络分片切成两半；若每个网络
/// chunk 单独 `from_utf8_lossy` 会在边界产生 U+FFFD 替换符。这里缓冲原始字节，
/// 等到行尾才解码，未完成的行留到下一个 chunk 继续拼。返回 `false` 表示
/// 已收到 `[DONE]`，调用方应停止读取。
fn feed_sse_bytes(buf: &mut Vec<u8>, acc: &mut SseAccumulator, chunk: &[u8]) -> bool {
    buf.extend_from_slice(chunk);
    let mut start = 0usize;
    let mut done = false;
    // 用消费偏移扫描完整行，最后一次性搬移剩余字节；避免每行 drain 从头
    // 搬移整块缓冲造成的 O(n²)。
    while let Some(rel) = buf[start..].iter().position(|&b| b == b'\n') {
        let end = start + rel + 1;
        let line = String::from_utf8_lossy(&buf[start..end]);
        if !acc.push_line(&line) {
            start = end;
            done = true;
            break;
        }
        start = end;
    }
    if start > 0 {
        buf.drain(..start);
    }
    !done
}

/// 读取 SSE 响应流并累积正文。
async fn read_sse(resp: reqwest::Response) -> Result<(String, String), LlmError> {
    let mut stream = resp.bytes_stream();
    let mut buf: Vec<u8> = Vec::new();
    let mut acc = SseAccumulator::default();

    'outer: while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| LlmError::Network(format!("读取流式响应失败：{e}")))?;
        if !feed_sse_bytes(&mut buf, &mut acc, &chunk) {
            break 'outer;
        }
    }

    // 处理结尾没有换行的残留（最后一行可能没有换行）。
    if !buf.is_empty() {
        let tail = String::from_utf8_lossy(&buf);
        if !tail.trim().is_empty() {
            acc.push_line(&tail);
        }
    }

    Ok((acc.content, acc.model))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_non_streaming_response() {
        let json = r#"{
            "model": "gpt-4o-mini",
            "choices": [{"index": 0, "message": {"role": "assistant", "content": "会议纪要如下"}}]
        }"#;
        let (content, model) = parse_chat_response(json).unwrap();
        assert_eq!(content, "会议纪要如下");
        assert_eq!(model, "gpt-4o-mini");
    }

    #[test]
    fn missing_content_is_invalid_response() {
        let json = r#"{"model":"m","choices":[]}"#;
        let err = parse_chat_response(json).unwrap_err();
        assert!(matches!(err, LlmError::InvalidResponse(_)));
    }

    #[test]
    fn malformed_json_is_invalid_response() {
        assert!(matches!(
            parse_chat_response("{oops"),
            Err(LlmError::InvalidResponse(_))
        ));
    }

    #[test]
    fn error_payload_is_client_error() {
        let json = r#"{"error":{"message":"bad"}}"#;
        assert!(matches!(
            parse_chat_response(json),
            Err(LlmError::Client(_))
        ));
    }

    #[test]
    fn parses_sse_lines_and_stops_at_done() {
        let lines = vec![
            "data: {\"model\":\"m\",\"choices\":[{\"delta\":{\"content\":\"你好\"}}]}".to_string(),
            String::new(),
            "data: {\"choices\":[{\"delta\":{\"content\":\"，世界\"}}]}".to_string(),
            "data: [DONE]".to_string(),
            "data: {\"choices\":[{\"delta\":{\"content\":\"不应出现\"}}]}".to_string(),
        ];
        let content = parse_sse_lines(lines);
        assert_eq!(content, "你好，世界");
    }

    #[test]
    fn sse_line_content_ignores_non_data_lines() {
        assert_eq!(sse_line_content(": keep-alive"), None);
        assert_eq!(sse_line_content("event: message"), None);
        assert_eq!(sse_line_content("data: [DONE]"), None);
        assert_eq!(sse_line_content("data: {}"), None);
    }

    #[test]
    fn sse_line_content_handles_null_content() {
        assert_eq!(
            sse_line_content(r#"data: {"choices":[{"delta":{}}]}"#),
            None
        );
        assert_eq!(
            sse_line_content(r#"data: {"choices":[{"delta":{"content":null}}]}"#),
            None
        );
    }

    #[test]
    fn sse_is_done_detects_marker() {
        assert!(sse_is_done("data: [DONE]"));
        assert!(sse_is_done("data:[DONE]"));
        assert!(!sse_is_done("data: {}"));
    }

    #[test]
    fn sse_accumulator_captures_model_name() {
        let mut acc = super::SseAccumulator::default();
        assert!(
            acc.push_line(
                r#"data: {"model":"gpt-4o-mini","choices":[{"delta":{"content":"hi"}}]}"#
            )
        );
        assert_eq!(acc.content, "hi");
        assert_eq!(acc.model, "gpt-4o-mini");
    }

    #[test]
    fn sse_accumulator_stops_at_done() {
        let mut acc = super::SseAccumulator::default();
        assert!(acc.push_line(r#"data: {"choices":[{"delta":{"content":"a"}}]}"#));
        assert!(!acc.push_line("data: [DONE]"));
        assert_eq!(acc.content, "a");
    }

    #[test]
    fn sse_utf8_split_across_network_chunks_is_not_corrupted() {
        let line = "data: {\"choices\":[{\"delta\":{\"content\":\"你好，世界\"}}]}\n";
        let bytes = line.as_bytes();
        // 在「你」的 3 字节 UTF-8 序列中间切开，模拟网络分片边界。
        let split = line.find('你').unwrap() + 1;
        let mut buf = Vec::new();
        let mut acc = super::SseAccumulator::default();
        assert!(feed_sse_bytes(&mut buf, &mut acc, &bytes[..split]));
        assert_eq!(acc.content, "", "整行还没到齐，不应提前解码");
        assert_eq!(buf.len(), split, "半个 UTF-8 字符留在字节缓冲里");
        assert!(feed_sse_bytes(&mut buf, &mut acc, &bytes[split..]));
        assert!(buf.is_empty());
        assert_eq!(
            acc.content, "你好，世界",
            "跨 chunk 的 UTF-8 不能被替换成 U+FFFD"
        );
        assert!(!acc.content.contains('\u{FFFD}'));
    }

    #[test]
    fn endpoint_does_not_duplicate_v1() {
        let p = OpenAiLlmProvider::new(
            "https://api.example.com/",
            "k",
            "m",
            Duration::from_secs(1),
            None,
            None,
        )
        .unwrap();
        assert_eq!(p.endpoint(), "https://api.example.com/v1/chat/completions");

        let p = OpenAiLlmProvider::new(
            "https://api.example.com/v1",
            "k",
            "m",
            Duration::from_secs(1),
            None,
            None,
        )
        .unwrap();
        assert_eq!(p.endpoint(), "https://api.example.com/v1/chat/completions");
    }

    #[test]
    fn missing_config_is_rejected() {
        assert!(matches!(
            OpenAiLlmProvider::new("", "k", "m", Duration::from_secs(1), None, None),
            Err(LlmError::NotConfigured(_))
        ));
        assert!(matches!(
            OpenAiLlmProvider::new("https://x", " ", "m", Duration::from_secs(1), None, None),
            Err(LlmError::NotConfigured(_))
        ));
    }

    #[test]
    fn request_body_omits_unset_optional_fields() {
        let p = OpenAiLlmProvider::new(
            "https://api.example.com",
            "k",
            "gpt-4o-mini",
            Duration::from_secs(1),
            None,
            None,
        )
        .unwrap();
        let messages = vec![LlmMessage::user("hi")];
        let body = p.build_body(&messages, None, None, false);
        let json = serde_json::to_string(&body).unwrap();
        assert!(json.contains("\"model\":\"gpt-4o-mini\""));
        assert!(json.contains("\"stream\":false"));
        assert!(!json.contains("temperature"));
        assert!(!json.contains("max_tokens"));
    }

    #[test]
    fn request_body_includes_overrides() {
        let p = OpenAiLlmProvider::new(
            "https://api.example.com",
            "k",
            "m",
            Duration::from_secs(1),
            Some(0.3),
            Some(512),
        )
        .unwrap();
        let messages = vec![LlmMessage::user("hi")];
        let body = p.build_body(&messages, Some(0.9), Some(128), true);
        let json = serde_json::to_string(&body).unwrap();
        assert!(json.contains("\"temperature\":0.9"));
        assert!(json.contains("\"max_tokens\":128"));
        assert!(json.contains("\"stream\":true"));
    }

    #[test]
    fn status_mapping_matches_http_semantics() {
        let p = OpenAiLlmProvider::new(
            "https://api.example.com",
            "sk-secret",
            "m",
            Duration::from_secs(1),
            None,
            None,
        )
        .unwrap();
        assert!(matches!(
            p.map_status(StatusCode::UNAUTHORIZED, ""),
            LlmError::Auth(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::FORBIDDEN, ""),
            LlmError::Auth(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::TOO_MANY_REQUESTS, ""),
            LlmError::RateLimited(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::BAD_GATEWAY, ""),
            LlmError::Server(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::BAD_REQUEST, ""),
            LlmError::Client(_)
        ));
    }

    #[test]
    fn error_message_never_contains_api_key() {
        let p = OpenAiLlmProvider::new(
            "https://api.example.com",
            "sk-secret",
            "m",
            Duration::from_secs(1),
            None,
            None,
        )
        .unwrap();
        let msg = p
            .map_status(StatusCode::UNAUTHORIZED, "sk-secret invalid")
            .to_string();
        assert!(!msg.contains("sk-secret"), "api key leaked: {msg}");
    }
}
