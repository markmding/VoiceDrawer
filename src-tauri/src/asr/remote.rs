//! VoiceDrawer · 声屉 —— 远端 ASR（OpenAI 兼容 `/v1/audio/transcriptions`）
//!
//! 关键行为（PRD §3.6.1）：
//! - **优先请求段落级时间戳**：先发 `response_format=verbose_json`；服务商明确返回 400/422 且只接受
//!   `json` 时，自动改用 `response_format=json` 重试一次（整篇作为单段、无时间戳），不阻断转写
//! - 兼容不同服务商的响应形态：有 `segments` 用段落，只有 `text` 则整体作为单段
//! - 响应里的 `start` / `end` 是**秒**，转换后写入 `start_ms` / `end_ms`
//!
//! 安全约束：API Key 只进 `Authorization` 请求头，**绝不写进日志或错误消息**；
//! base_url 中的 `user:pass@` 凭据同样脱敏。

use std::path::Path;
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;

use crate::types::{AsrResult, AsrSegment};

use super::{AsrError, AsrFuture, AsrProvider, redact_secret, redact_url_credentials};

/// 远端 ASR 提供者。
pub struct RemoteAsrProvider {
    base_url: String,
    api_key: String,
    model: String,
    timeout: Duration,
    client: reqwest::Client,
}

impl RemoteAsrProvider {
    /// 构造远端 ASR 提供者。
    ///
    /// - `base_url`：服务根地址，如 `https://api.example.com`。末尾可带 `/v1`，不会重复拼接
    /// - `api_key`：只写入请求头，不落日志
    /// - `model`：模型标识，如 `whisper-1`
    /// - `timeout`：单次请求超时
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        timeout: Duration,
    ) -> Result<Self, AsrError> {
        let base_url = base_url.into();
        let api_key = api_key.into();

        if base_url.trim().is_empty() {
            return Err(AsrError::NotConfigured(
                "未设置远端 ASR 服务地址（base_url）".to_string(),
            ));
        }
        if api_key.trim().is_empty() {
            return Err(AsrError::NotConfigured(
                "未设置远端 ASR 的 API Key".to_string(),
            ));
        }

        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| AsrError::Network(format!("构建 HTTP 客户端失败：{e}")))?;

        Ok(Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            model: model.into(),
            timeout,
            client,
        })
    }

    /// 请求超时
    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    /// 转写接口地址。
    ///
    /// base_url 已以 `/v1` 结尾时直接拼接，避免出现 `/v1/v1/...`。
    fn endpoint(&self) -> String {
        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/v1") {
            format!("{base}/audio/transcriptions")
        } else {
            format!("{base}/v1/audio/transcriptions")
        }
    }

    /// 脱敏：抹掉 api_key 与 URL 里的凭据。
    fn sanitize(&self, msg: &str) -> String {
        redact_url_credentials(&redact_secret(msg, &self.api_key))
    }

    /// 把 reqwest 错误映射到 [`AsrError`]。
    fn map_reqwest_error(&self, e: reqwest::Error) -> AsrError {
        if e.is_timeout() {
            return AsrError::Timeout(format!("请求超时（上限 {} 秒）", self.timeout.as_secs()));
        }
        AsrError::Network(self.sanitize(&format!("请求失败：{e}")))
    }

    /// 构造转写请求的 multipart 表单。
    fn build_form(
        &self,
        bytes: Vec<u8>,
        audio_path: &Path,
        lang: Option<&str>,
        prompt: Option<&str>,
        response_format: &str,
    ) -> Result<Form, AsrError> {
        let mut form = Form::new()
            .text("model", self.model.clone())
            .text("response_format", response_format.to_string());

        if let Some(l) = lang {
            let l = l.trim();
            if !l.is_empty() && l != "auto" {
                form = form.text("language", l.to_string());
            }
        }
        if let Some(p) = prompt.map(str::trim).filter(|p| !p.is_empty()) {
            form = form.text("prompt", p.to_string());
        }

        let part = Part::bytes(bytes).file_name(audio_file_name(audio_path));
        let part = match audio_mime(audio_path) {
            Some(mime) => part
                .mime_str(mime)
                .map_err(|_| AsrError::Client("无法构造上传分片".to_string()))?,
            None => part,
        };
        Ok(form.part("file", part))
    }

    /// 发送一次 multipart 请求并读取响应体（成功与失败都返回状态码与正文）。
    async fn send_form(&self, form: Form) -> Result<(StatusCode, String), AsrError> {
        let resp = self
            .client
            .post(self.endpoint())
            .bearer_auth(&self.api_key)
            .multipart(form)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|e| self.map_reqwest_error(e))?;
        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| AsrError::Network(self.sanitize(&format!("读取响应体失败：{e}"))))?;
        Ok((status, body))
    }

    /// 把 HTTP 状态码映射到 [`AsrError`]。
    fn map_status(&self, status: StatusCode, body: &str) -> AsrError {
        let snippet: String = body.chars().take(500).collect();
        let detail = format!("HTTP {}：{}", status.as_u16(), self.sanitize(&snippet));
        if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            AsrError::Auth(detail)
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            AsrError::RateLimited(detail)
        } else if status.is_server_error() {
            AsrError::Server(detail)
        } else {
            AsrError::Client(detail)
        }
    }
}

impl AsrProvider for RemoteAsrProvider {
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
            let started = Instant::now();

            let bytes = tokio::fs::read(audio_path).await.map_err(|e| {
                AsrError::Io(format!("读取音频文件 {} 失败：{e}", audio_path.display()))
            })?;

            // 优先请求段落级时间戳：逐句跳转与合并去重都依赖它。
            let form = self.build_form(bytes, audio_path, lang, prompt, "verbose_json")?;
            let (mut status, mut body) = self.send_form(form).await?;

            // 少数服务商（如只支持 json 的兼容网关）会以 400/422 拒绝 verbose_json。
            // 这类拒绝不是真正的失败：重读音频并改用 json 重试一次，整篇作为单段。
            if !status.is_success() && response_format_unsupported(status, &body) {
                let bytes = tokio::fs::read(audio_path).await.map_err(|e| {
                    AsrError::Io(format!("读取音频文件 {} 失败：{e}", audio_path.display()))
                })?;
                let form = self.build_form(bytes, audio_path, lang, prompt, "json")?;
                (status, body) = self.send_form(form).await?;
            }

            if !status.is_success() {
                return Err(self.map_status(status, &body));
            }

            let (text, segments) = parse_transcription_response(&body)?;

            Ok(AsrResult {
                text,
                segments,
                model: self.model.clone(),
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        })
    }

    fn name(&self) -> &str {
        "remote"
    }
}

/// 判断服务商是否只是拒绝了探针音频内容（静音 / 过短 / 空音频）。
///
/// 连通性自检发的是一小段静音 WAV；有些服务商在鉴权、模型都正常的前提下
/// 会因内容为空返回 400/422。这类拒绝说明接口链路与鉴权已通过，不能算配置失败；
/// 鉴权失败、模型不存在、404 等错误不在此列。
pub fn probe_audio_rejected(err: &AsrError) -> bool {
    let AsrError::Client(detail) = err else {
        return false;
    };
    let lower = detail.to_lowercase();
    const NEEDLES: &[&str] = &[
        "no speech",
        "speech not detected",
        "no speech detected",
        "silence",
        "silent",
        "too short",
        "empty audio",
        "audio is empty",
        "audio file is empty",
        "no audio",
        "no voice",
        "no valid speech",
        "静音",
        "未检测到语音",
        "没有检测到语音",
        "音频过短",
        "语音过短",
        "音频为空",
        "空音频",
        "无人声",
    ];
    NEEDLES.iter().any(|needle| lower.contains(needle))
}

/// 判断服务商是否明确拒绝了 `response_format=verbose_json`。
///
/// 只认 400/422，且响应体必须提到 `response_format` 或 `verbose_json`；
/// 其余错误（鉴权、限流、模型不存在、服务端错误等）照常返回，不重试。
fn response_format_unsupported(status: StatusCode, body: &str) -> bool {
    if status != StatusCode::BAD_REQUEST && status != StatusCode::UNPROCESSABLE_ENTITY {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    lower.contains("response_format") || lower.contains("verbose_json")
}

/// 由音频路径推断上传用的文件名。
///
/// 扩展名保持原样（大小写归一），文件名部分过滤掉可能破坏 multipart 头的字符。
fn audio_file_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .map(sanitize_file_component)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "audio".to_string());
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| sanitize_file_component(&e.to_ascii_lowercase()))
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| "wav".to_string());
    format!("{stem}.{ext}")
}

/// 过滤文件名片段，只保留字母、数字、点、下划线与连字符。
fn sanitize_file_component(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// 由音频扩展名推断 MIME 类型；未知扩展名返回 `None`（不设置 Content-Type）。
fn audio_mime(path: &Path) -> Option<&'static str> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    Some(match ext.as_str() {
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "m4a" | "mp4" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "webm" => "audio/webm",
        "wma" => "audio/x-ms-wma",
        _ => return None,
    })
}

/// 远端 ASR 响应体（`verbose_json` 形态）。
#[derive(Debug, Deserialize)]
struct VerboseJson {
    /// 完整文本
    #[serde(default)]
    text: Option<String>,
    /// 段落（带秒级时间戳）
    #[serde(default)]
    segments: Option<Vec<RawSegment>>,
    /// 有些服务把错误塞进 200 响应体
    #[serde(default)]
    error: Option<serde_json::Value>,
}

/// 单个段落（OpenAI 兼容形态）。
#[derive(Debug, Deserialize)]
struct RawSegment {
    /// 起始时间（秒）
    #[serde(default)]
    start: Option<f64>,
    /// 结束时间（秒）
    #[serde(default)]
    end: Option<f64>,
    /// 段落文本
    #[serde(default)]
    text: Option<String>,
    /// 说话人标识
    #[serde(default)]
    speaker: Option<String>,
}

/// 秒 → 毫秒。
///
/// 非有限值与负值归零；其余四舍五入到整数毫秒。
fn secs_to_ms(v: Option<f64>) -> i64 {
    match v {
        Some(s) if s.is_finite() && s > 0.0 => (s * 1000.0).round() as i64,
        _ => 0,
    }
}

/// 解析远端 ASR 的 JSON 响应。
///
/// 兼容三种形态：
/// 1. 有 `segments` → 逐段转换，`start` / `end` 从秒换算为毫秒
/// 2. 无 `segments` 但有 `text` → 整体作为单段
/// 3. 都没有 → 返回空文本与空段落
pub(crate) fn parse_transcription_response(
    json: &str,
) -> Result<(String, Vec<AsrSegment>), AsrError> {
    let v: VerboseJson = serde_json::from_str(json)
        .map_err(|e| AsrError::Server(format!("解析 ASR 响应失败：{e}")))?;

    if let Some(err) = v.error {
        let detail = err.to_string();
        let detail: String = detail.chars().take(300).collect();
        return Err(AsrError::Client(format!("ASR 服务返回错误：{detail}")));
    }

    let mut segments: Vec<AsrSegment> = Vec::new();
    if let Some(raw_segments) = v.segments {
        for s in raw_segments {
            let text = s.text.unwrap_or_default().trim().to_string();
            if text.is_empty() {
                continue;
            }
            segments.push(AsrSegment {
                start_ms: secs_to_ms(s.start),
                end_ms: secs_to_ms(s.end),
                text,
                speaker: s.speaker,
            });
        }
    }

    let text = match v.text {
        Some(t) if !t.trim().is_empty() => t,
        _ => segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    };

    if segments.is_empty() && !text.trim().is_empty() {
        segments.push(AsrSegment {
            start_ms: 0,
            end_ms: 0,
            text: text.trim().to_string(),
            speaker: None,
        });
    }

    Ok((text, segments))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_segments_and_converts_seconds_to_ms() {
        let json = r#"{
            "text": "大家好，我们开始今天的周会。",
            "segments": [
                {"start": 0.0, "end": 2.4, "text": "大家好"},
                {"start": 2.4, "end": 5.25, "text": "我们开始今天的周会。"}
            ]
        }"#;
        let (text, segments) = parse_transcription_response(json).unwrap();
        assert_eq!(text, "大家好，我们开始今天的周会。");
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 2400);
        assert_eq!(segments[1].start_ms, 2400);
        assert_eq!(segments[1].end_ms, 5250);
    }

    #[test]
    fn falls_back_to_single_segment_when_only_text() {
        let json = r#"{"text": "只有全文没有分段"}"#;
        let (text, segments) = parse_transcription_response(json).unwrap();
        assert_eq!(text, "只有全文没有分段");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 0);
        assert_eq!(segments[0].text, "只有全文没有分段");
    }

    #[test]
    fn drops_blank_segments() {
        let json = r#"{
            "text": "abc",
            "segments": [
                {"start": 0, "end": 1, "text": "  "},
                {"start": 1, "end": 2, "text": " abc "}
            ]
        }"#;
        let (text, segments) = parse_transcription_response(json).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "abc");
        assert_eq!(text, "abc");
    }

    #[test]
    fn empty_response_yields_nothing() {
        let (text, segments) = parse_transcription_response(r#"{"text": ""}"#).unwrap();
        assert!(text.is_empty());
        assert!(segments.is_empty());
    }

    #[test]
    fn invalid_json_is_error() {
        assert!(parse_transcription_response("not json").is_err());
    }

    #[test]
    fn error_payload_is_reported() {
        let json = r#"{"error": {"message": "bad request"}}"#;
        let err = parse_transcription_response(json).unwrap_err();
        assert!(matches!(err, AsrError::Client(_)));
    }

    #[test]
    fn endpoint_does_not_duplicate_v1() {
        let p =
            RemoteAsrProvider::new("https://api.example.com/", "k", "m", Duration::from_secs(1))
                .unwrap();
        assert_eq!(
            p.endpoint(),
            "https://api.example.com/v1/audio/transcriptions"
        );

        let p = RemoteAsrProvider::new(
            "https://api.example.com/v1",
            "k",
            "m",
            Duration::from_secs(1),
        )
        .unwrap();
        assert_eq!(
            p.endpoint(),
            "https://api.example.com/v1/audio/transcriptions"
        );
    }

    #[test]
    fn missing_config_is_rejected() {
        assert!(matches!(
            RemoteAsrProvider::new("", "k", "m", Duration::from_secs(1)),
            Err(AsrError::NotConfigured(_))
        ));
        assert!(matches!(
            RemoteAsrProvider::new("https://x", "  ", "m", Duration::from_secs(1)),
            Err(AsrError::NotConfigured(_))
        ));
    }

    #[test]
    fn status_mapping_matches_http_semantics() {
        let p = RemoteAsrProvider::new(
            "https://api.example.com",
            "secret-key",
            "m",
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(matches!(
            p.map_status(StatusCode::UNAUTHORIZED, ""),
            AsrError::Auth(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::FORBIDDEN, ""),
            AsrError::Auth(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::TOO_MANY_REQUESTS, ""),
            AsrError::RateLimited(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::INTERNAL_SERVER_ERROR, ""),
            AsrError::Server(_)
        ));
        assert!(matches!(
            p.map_status(StatusCode::BAD_REQUEST, ""),
            AsrError::Client(_)
        ));
    }

    #[test]
    fn error_message_never_contains_api_key() {
        let p = RemoteAsrProvider::new(
            "https://api.example.com",
            "sk-secret",
            "m",
            Duration::from_secs(1),
        )
        .unwrap();
        let err = p.map_status(StatusCode::UNAUTHORIZED, "token sk-secret rejected");
        let msg = err.to_string();
        assert!(!msg.contains("sk-secret"), "api key leaked: {msg}");
        assert!(msg.contains("***"));
    }

    #[test]
    fn error_message_redacts_url_credentials() {
        let p = RemoteAsrProvider::new(
            "https://u:p@api.example.com",
            "k",
            "m",
            Duration::from_secs(1),
        )
        .unwrap();
        let msg = p.sanitize("failed https://u:p@api.example.com/v1");
        assert!(!msg.contains("u:p"));
    }

    #[test]
    fn file_name_keeps_extension_and_sanitizes_stem() {
        let name = audio_file_name(Path::new("/tmp/my rec(1).wav"));
        assert_eq!(name, "my_rec_1_.wav");

        let name = audio_file_name(Path::new("/tmp/noext"));
        assert_eq!(name, "noext.wav");
    }

    #[test]
    fn mime_known_and_unknown() {
        assert_eq!(audio_mime(Path::new("a.wav")), Some("audio/wav"));
        assert_eq!(audio_mime(Path::new("a.opus")), Some("audio/opus"));
        assert_eq!(audio_mime(Path::new("a.bin")), None);
    }

    /// 极简 HTTP/1.1 假服务：按顺序回复预设响应，并收集每个请求的原始报文。
    async fn spawn_mock_server(
        responses: Vec<(u16, &'static str)>,
    ) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let mut bodies = Vec::new();
            for (status, body) in responses {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                let mut header_end: Option<usize> = None;
                let mut content_length: Option<usize> = None;
                loop {
                    let n = socket.read(&mut chunk).await.unwrap();
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if header_end.is_none() {
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = Some(pos + 4);
                            let headers = String::from_utf8_lossy(&buf[..pos]).to_ascii_lowercase();
                            content_length = headers.lines().find_map(|line| {
                                line.strip_prefix("content-length:")
                                    .and_then(|v| v.trim().parse().ok())
                            });
                        }
                    }
                    if let (Some(end), Some(len)) = (header_end, content_length) {
                        if buf.len() >= end + len {
                            break;
                        }
                    }
                }
                bodies.push(String::from_utf8_lossy(&buf).into_owned());
                let resp = format!(
                    "HTTP/1.1 {status} Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(resp.as_bytes()).await.unwrap();
                socket.shutdown().await.unwrap();
            }
            bodies
        });
        (format!("http://{addr}"), handle)
    }

    fn write_temp_audio() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.wav");
        std::fs::write(&path, b"RIFF....WAVE").unwrap();
        (dir, path)
    }

    #[test]
    fn detects_response_format_rejection() {
        assert!(response_format_unsupported(
            StatusCode::BAD_REQUEST,
            r#"{"error":{"message":"Only 'json' response_format is supported for transcription"}}"#
        ));
        assert!(response_format_unsupported(
            StatusCode::UNPROCESSABLE_ENTITY,
            "verbose_json is not supported"
        ));
        assert!(!response_format_unsupported(
            StatusCode::BAD_REQUEST,
            "model not found"
        ));
        assert!(!response_format_unsupported(
            StatusCode::UNAUTHORIZED,
            "response_format rejected"
        ));
    }

    #[test]
    fn detects_probe_audio_rejection_only_for_audio_content_errors() {
        assert!(probe_audio_rejected(&AsrError::Client(
            "HTTP 400：no speech detected in audio".to_string()
        )));
        assert!(probe_audio_rejected(&AsrError::Client(
            "HTTP 422：音频过短，至少需要 1 秒".to_string()
        )));
        assert!(probe_audio_rejected(&AsrError::Client(
            "HTTP 400：audio is empty".to_string()
        )));
        assert!(!probe_audio_rejected(&AsrError::Client(
            "HTTP 401：invalid api key".to_string()
        )));
        assert!(!probe_audio_rejected(&AsrError::Client(
            "HTTP 404：model not found".to_string()
        )));
        assert!(!probe_audio_rejected(&AsrError::Auth(
            "HTTP 403：forbidden".to_string()
        )));
        assert!(!probe_audio_rejected(&AsrError::Timeout(
            "请求超时".to_string()
        )));
    }

    #[tokio::test]
    async fn falls_back_to_json_when_provider_rejects_verbose_json() {
        let (base, handle) = spawn_mock_server(vec![
            (
                400,
                r#"{"error":{"code":400,"message":"Only 'json' response_format is supported for transcription","type":"invalid_request_error"}}"#,
            ),
            (200, r#"{"text":"回退成功"}"#),
        ])
        .await;
        let (_dir, path) = write_temp_audio();
        let p =
            RemoteAsrProvider::new(base, "sk-test", "whisper-1", Duration::from_secs(5)).unwrap();

        let result = p.transcribe(&path, Some("zh")).await.unwrap();
        assert_eq!(result.text, "回退成功");
        assert_eq!(result.segments.len(), 1);
        assert_eq!(result.segments[0].text, "回退成功");

        let bodies = handle.await.unwrap();
        assert_eq!(bodies.len(), 2, "should retry exactly once");
        assert!(bodies[0].contains("name=\"response_format\"\r\n\r\nverbose_json"));
        assert!(bodies[1].contains("name=\"response_format\"\r\n\r\njson"));
        assert!(!bodies[1].contains("verbose_json"));
    }

    #[tokio::test]
    async fn does_not_retry_unrelated_bad_request() {
        let (base, handle) =
            spawn_mock_server(vec![(400, r#"{"error":{"message":"model not found"}}"#)]).await;
        let (_dir, path) = write_temp_audio();
        let p = RemoteAsrProvider::new(base, "sk-test", "m", Duration::from_secs(5)).unwrap();

        let err = p.transcribe(&path, None).await.unwrap_err();
        assert!(matches!(err, AsrError::Client(_)));
        let bodies = handle.await.unwrap();
        assert_eq!(bodies.len(), 1, "unrelated 400 must not retry");
    }

    #[tokio::test]
    async fn keeps_verbose_json_segments_when_supported() {
        let (base, handle) = spawn_mock_server(vec![(
            200,
            r#"{"text":"你好世界","segments":[{"start":0,"end":1.5,"text":"你好"},{"start":1.5,"end":3,"text":"世界"}]}"#,
        )])
        .await;
        let (_dir, path) = write_temp_audio();
        let p = RemoteAsrProvider::new(base, "sk-test", "m", Duration::from_secs(5)).unwrap();

        let result = p.transcribe(&path, None).await.unwrap();
        assert_eq!(result.text, "你好世界");
        assert_eq!(result.segments.len(), 2);
        assert_eq!(result.segments[1].end_ms, 3000);
        let bodies = handle.await.unwrap();
        assert_eq!(bodies.len(), 1);
        assert!(bodies[0].contains("name=\"response_format\"\r\n\r\nverbose_json"));
    }
}
