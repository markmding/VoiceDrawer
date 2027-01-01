//! VoiceDrawer · 声屉 —— 远端 OpenAI 兼容 embedding
//!
//! 请求 `POST {base_url}/v1/embeddings`，响应按 `index` 排序后与输入对齐。

use std::time::Duration;

use crate::kb::chunk::CHUNKER_VERSION;

use super::{EmbeddingError, EmbeddingProvider, redact};

/// 远端 OpenAI 兼容 embedding 提供者
pub struct RemoteEmbeddingProvider {
    client: reqwest::Client,
    base_url: String,
    api_key: String,
    model: String,
    dimension: usize,
}

impl RemoteEmbeddingProvider {
    /// 创建提供者
    ///
    /// `dimension` 为预期的向量维度（OpenAI 兼容服务通常有固定维度）。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model: impl Into<String>,
        timeout: Duration,
        dimension: usize,
    ) -> Result<Self, EmbeddingError> {
        let base_url = base_url.into();
        let api_key = api_key.into();
        let model = model.into();

        if base_url.trim().is_empty() {
            return Err(EmbeddingError::NotConfigured("base_url 为空".into()));
        }
        if api_key.trim().is_empty() {
            return Err(EmbeddingError::NotConfigured("API Key 为空".into()));
        }

        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| EmbeddingError::Network(format!("创建 HTTP 客户端失败: {e}")))?;

        Ok(Self {
            client,
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            api_key,
            model,
            dimension,
        })
    }

    /// 向量接口地址。
    ///
    /// base_url 已以 `/v1` 结尾时直接拼接，避免出现 `/v1/v1/embeddings`（与 LLM 客户端同口径）。
    fn endpoint(&self) -> String {
        let base = self.base_url.trim_end_matches('/');
        if base.ends_with("/v1") {
            format!("{base}/embeddings")
        } else {
            format!("{base}/v1/embeddings")
        }
    }
}

/// 请求体
#[derive(serde::Serialize)]
struct EmbeddingRequest<'a> {
    model: &'a str,
    input: &'a [String],
}

/// 响应体
#[derive(serde::Deserialize)]
struct EmbeddingResponse {
    data: Vec<super::IndexedEmbedding>,
}

impl EmbeddingProvider for RemoteEmbeddingProvider {
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<Vec<f32>>, EmbeddingError>> + Send + 'a>,
    > {
        Box::pin(async move {
            if texts.is_empty() {
                return Ok(Vec::new());
            }

            let req = EmbeddingRequest {
                model: &self.model,
                input: texts,
            };

            let resp = self
                .client
                .post(self.endpoint())
                .header("Authorization", format!("Bearer {}", self.api_key))
                .header("Content-Type", "application/json")
                .json(&req)
                .send()
                .await
                .map_err(|e| {
                    if e.is_timeout() {
                        EmbeddingError::Timeout(e.to_string())
                    } else {
                        EmbeddingError::Network(redact(&e.to_string(), &self.api_key))
                    }
                })?;

            let status = resp.status();
            if !status.is_success() {
                let body = resp.text().await.unwrap_or_default();
                let msg = redact(&body, &self.api_key);
                return Err(match status.as_u16() {
                    401 | 403 => EmbeddingError::Auth(msg),
                    429 => EmbeddingError::RateLimited(msg),
                    500..=599 => EmbeddingError::Server(msg),
                    _ => EmbeddingError::Client(msg),
                });
            }

            let data: EmbeddingResponse = resp
                .json()
                .await
                .map_err(|e| EmbeddingError::InvalidResponse(e.to_string()))?;

            super::align_indexed_embeddings(data.data, texts.len(), self.dimension, "期望")
        })
    }

    fn model(&self) -> &str {
        &self.model
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn signature(&self) -> String {
        format!(
            "remote|{}|{}|{}",
            self.model, self.dimension, CHUNKER_VERSION
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_rejects_empty_config() {
        assert!(RemoteEmbeddingProvider::new("", "k", "m", Duration::from_secs(1), 768).is_err());
        assert!(
            RemoteEmbeddingProvider::new("http://x", "", "m", Duration::from_secs(1), 768).is_err()
        );
    }

    #[test]
    fn signature_includes_provider_and_dimension() {
        let p = RemoteEmbeddingProvider::new(
            "http://x",
            "k",
            "text-embedding-3-small",
            Duration::from_secs(1),
            1536,
        )
        .unwrap();
        let sig = p.signature();
        assert!(sig.starts_with("remote|text-embedding-3-small|1536|"));
        assert!(sig.ends_with(CHUNKER_VERSION));
    }

    #[test]
    fn endpoint_does_not_duplicate_v1() {
        let mk = |base: &str| {
            RemoteEmbeddingProvider::new(base, "k", "m", Duration::from_secs(1), 768)
                .unwrap()
                .endpoint()
        };
        assert_eq!(
            mk("https://api.example.com"),
            "https://api.example.com/v1/embeddings"
        );
        assert_eq!(
            mk("https://api.example.com/"),
            "https://api.example.com/v1/embeddings"
        );
        // 与 LLM 客户端同口径：base_url 已带 /v1（含尾斜杠/空白）不能再拼一次。
        assert_eq!(
            mk("https://api.example.com/v1"),
            "https://api.example.com/v1/embeddings"
        );
        assert_eq!(
            mk(" https://api.example.com/v1/ "),
            "https://api.example.com/v1/embeddings"
        );
    }
}
