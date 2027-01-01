//! VoiceDrawer · 声屉 —— 向量化来源
//!
//! PRD §3.9.3：embedding 来源可插拔。当前有两条路：
//!
//! - [`remote`]：远端 OpenAI 兼容 `/v1/embeddings`
//! - [`local`]：`plugins/embedding/<id>/` 下的 llama.cpp 插件（独立子进程）
//!
//! 两者产出的向量空间**不通用**，因此：
//!
//! - provider 必须由用户显式选择，**不做远端失败回落本地**
//! - 索引签名（[`EmbeddingProvider::signature`]）记录 provider + 模型 + 维度 +
//!   切块版本，签名不一致时拒绝查询并要求重建
//!
//! # 安全约束
//!
//! API Key 只进请求头，**绝不写进日志或错误消息**。本地插件不接触任何密钥。

pub mod local;
pub mod remote;

pub use local::{EmbeddingPlugin, EmbeddingPluginManifest, LocalEmbeddingProvider};
pub use remote::RemoteEmbeddingProvider;

/// 向量化错误
#[derive(Debug)]
pub enum EmbeddingError {
    NotConfigured(String),
    Network(String),
    Auth(String),
    RateLimited(String),
    Server(String),
    Client(String),
    Timeout(String),
    InvalidResponse(String),
    /// 本地插件加载或执行错误
    Plugin(String),
}

impl std::fmt::Display for EmbeddingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmbeddingError::NotConfigured(m) => write!(f, "未配置 embedding 服务: {m}"),
            EmbeddingError::Network(m) => write!(f, "embedding 请求失败: {m}"),
            EmbeddingError::Auth(m) => write!(f, "embedding 鉴权失败: {m}"),
            EmbeddingError::RateLimited(m) => write!(f, "embedding 请求过于频繁: {m}"),
            EmbeddingError::Server(m) => write!(f, "embedding 服务端错误: {m}"),
            EmbeddingError::Client(m) => write!(f, "embedding 请求被拒绝: {m}"),
            EmbeddingError::Timeout(m) => write!(f, "embedding 请求超时: {m}"),
            EmbeddingError::InvalidResponse(m) => write!(f, "embedding 响应格式错误: {m}"),
            EmbeddingError::Plugin(m) => write!(f, "本地 embedding 插件错误: {m}"),
        }
    }
}

impl std::error::Error for EmbeddingError {}

impl EmbeddingError {
    /// 是否可重试
    ///
    /// 本地插件的失败（缺模型、OOM、退出码非 0）**不重试**：重跑一次只会
    /// 再等一次超时，不会自己好起来。
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            EmbeddingError::Network(_)
                | EmbeddingError::RateLimited(_)
                | EmbeddingError::Server(_)
                | EmbeddingError::Timeout(_)
        )
    }

    /// 稳定的机器可读错误码（供前端映射文案）
    pub fn code(&self) -> &'static str {
        match self {
            EmbeddingError::NotConfigured(_) => "not_configured",
            EmbeddingError::Network(_) => "network",
            EmbeddingError::Auth(_) => "auth",
            EmbeddingError::RateLimited(_) => "rate_limited",
            EmbeddingError::Server(_) => "server",
            EmbeddingError::Client(_) => "client",
            EmbeddingError::Timeout(_) => "timeout",
            EmbeddingError::InvalidResponse(_) => "invalid_response",
            EmbeddingError::Plugin(_) => "plugin",
        }
    }
}

/// 向量服务返回的单条结果（`index` 声明它对应批次里的哪条输入）。
#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct IndexedEmbedding {
    pub index: usize,
    pub embedding: Vec<f32>,
}

/// 按 `index` 把响应结果对齐回输入顺序，并校验索引是 `0..expected` 的排列。
///
/// 不能只按 `index` 排序后比数量：服务端若返回重复索引（如两条 `index=0`）
/// 或越界索引，数量仍可能相等，但向量会静默错配到别的文本上。
pub(crate) fn align_indexed_embeddings(
    items: Vec<IndexedEmbedding>,
    expected: usize,
    dimension: usize,
    dimension_label: &str,
) -> Result<Vec<Vec<f32>>, EmbeddingError> {
    if items.len() != expected {
        return Err(EmbeddingError::InvalidResponse(format!(
            "返回的向量数量与输入不符：输入 {expected}，返回 {}",
            items.len()
        )));
    }
    let mut slots: Vec<Option<Vec<f32>>> = vec![None; expected];
    for item in items {
        if item.index >= expected {
            return Err(EmbeddingError::InvalidResponse(format!(
                "返回的向量索引越界：{}（输入 {expected}）",
                item.index
            )));
        }
        if slots[item.index].is_some() {
            return Err(EmbeddingError::InvalidResponse(format!(
                "返回了重复的向量索引：{}",
                item.index
            )));
        }
        if item.embedding.len() != dimension {
            return Err(EmbeddingError::InvalidResponse(format!(
                "向量维度不符：{dimension_label} {dimension}，实际 {}",
                item.embedding.len()
            )));
        }
        slots[item.index] = Some(item.embedding);
    }
    let mut out = Vec::with_capacity(expected);
    for (i, slot) in slots.into_iter().enumerate() {
        match slot {
            Some(v) => out.push(v),
            None => {
                return Err(EmbeddingError::InvalidResponse(format!(
                    "返回的向量缺少索引：{i}"
                )));
            }
        }
    }
    Ok(out)
}

/// 向量化提供者
pub trait EmbeddingProvider: Send + Sync {
    /// 把一批文本转为向量
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<Vec<f32>>, EmbeddingError>> + Send + 'a>,
    >;

    /// 模型标识
    fn model(&self) -> &str;

    /// 向量维度
    fn dimension(&self) -> usize;

    /// 索引签名：provider + 模型 + 维度 + 切块版本。
    ///
    /// 写入 `kb_meta.signature`，查询时与当前 provider 比对。**只看维度不够**：
    /// 两个同维度模型（如两个 1536 维模型）的向量空间不同，混用会静默出错。
    fn signature(&self) -> String {
        format!(
            "{}|{}|{}",
            self.model(),
            self.dimension(),
            super::chunk::CHUNKER_VERSION
        )
    }

    /// 单块最大字符数。默认 500；本地模型按上下文窗口收窄。
    fn max_input_chars(&self) -> usize {
        500
    }
}

/// 把密钥从文本中抹掉
pub(crate) fn redact(text: &str, secret: &str) -> String {
    if secret.is_empty() {
        return text.to_string();
    }
    text.replace(secret, "***")
}

/// 计算余弦相似度
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let x = *x as f64;
        let y = *y as f64;
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    dot / (na.sqrt() * nb.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_of_identical_is_one() {
        let v = vec![0.1f32, 0.2, 0.3];
        assert!((cosine_similarity(&v, &v) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn cosine_of_orthogonal_is_zero() {
        let a = vec![1.0f32, 0.0];
        let b = vec![0.0f32, 1.0];
        assert!(cosine_similarity(&a, &b).abs() < 1e-6);
    }

    #[test]
    fn cosine_mismatched_length_is_zero() {
        assert_eq!(cosine_similarity(&[1.0, 2.0], &[1.0]), 0.0);
    }

    #[test]
    fn cosine_zero_vector_is_zero() {
        assert_eq!(cosine_similarity(&[0.0, 0.0], &[1.0, 1.0]), 0.0);
    }

    #[test]
    fn redact_removes_secret() {
        let out = redact("failed with sk-secret-key", "sk-secret-key");
        assert!(!out.contains("sk-secret-key"));
        assert!(out.contains("***"));
    }

    #[test]
    fn align_embeddings_maps_shuffled_indices_to_input_order() {
        let items = vec![
            IndexedEmbedding {
                index: 1,
                embedding: vec![2.0, 2.0],
            },
            IndexedEmbedding {
                index: 0,
                embedding: vec![1.0, 1.0],
            },
        ];
        let aligned = align_indexed_embeddings(items, 2, 2, "期望").unwrap();
        assert_eq!(aligned, vec![vec![1.0, 1.0], vec![2.0, 2.0]]);
    }

    #[test]
    fn align_embeddings_rejects_duplicate_index() {
        let items = vec![
            IndexedEmbedding {
                index: 0,
                embedding: vec![1.0, 1.0],
            },
            IndexedEmbedding {
                index: 0,
                embedding: vec![2.0, 2.0],
            },
        ];
        let err = align_indexed_embeddings(items, 2, 2, "期望").unwrap_err();
        assert!(err.to_string().contains("重复的向量索引"), "{err}");
    }

    #[test]
    fn align_embeddings_rejects_out_of_range_index() {
        let items = vec![
            IndexedEmbedding {
                index: 0,
                embedding: vec![1.0, 1.0],
            },
            IndexedEmbedding {
                index: 2,
                embedding: vec![2.0, 2.0],
            },
        ];
        let err = align_indexed_embeddings(items, 2, 2, "期望").unwrap_err();
        assert!(err.to_string().contains("索引越界"), "{err}");
    }

    #[test]
    fn align_embeddings_rejects_missing_items() {
        let items = vec![IndexedEmbedding {
            index: 0,
            embedding: vec![1.0, 1.0],
        }];
        let err = align_indexed_embeddings(items, 2, 2, "期望").unwrap_err();
        assert!(err.to_string().contains("数量与输入不符"), "{err}");
    }

    #[test]
    fn align_embeddings_rejects_wrong_dimension() {
        let items = vec![IndexedEmbedding {
            index: 0,
            embedding: vec![1.0],
        }];
        let err = align_indexed_embeddings(items, 1, 2, "期望").unwrap_err();
        assert!(err.to_string().contains("向量维度不符"), "{err}");
    }
}
