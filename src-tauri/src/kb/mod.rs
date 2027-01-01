//! VoiceDrawer · 声屉 —— 向量知识库
//!
//! PRD §3.9.3：把已整理的文稿向量化，用自然语言提问检索相关历史记录。
//!
//! # 组成
//!
//! - [`embedding`]：向量化来源（远端 OpenAI 兼容 / 本地 llama.cpp 插件）
//! - [`chunk`]：文稿切块（按段落聚合成目标长度的块）
//! - [`store`]：sqlite-vec 存储与相似度检索
//! - [`rag`]：检索 → 拼上下文 → 调 LLM 生成带引用的答案
//!
//! # 关键约束
//!
//! - sqlite-vec 仍处 **pre-v1**，破坏性变更多，**必须锁版本**
//! - 索引签名（provider + 模型 + 维度 + 切块版本）不一致时**拒绝查询并提示重建**，
//!   不能只看维度 —— 同维度不同模型的向量空间不同
//! - 向量维度写在 `kb_vec_<dim>` 的表定义里，维度变化时新表与旧表可以并存
//! - 远端与本地 provider **不静默互相回退**：两者向量空间不同

pub mod chunk;
pub mod embedding;
pub mod rag;
pub mod store;

use rusqlite::Connection;

/// 向量库管理器
pub struct KnowledgeBase<'a> {
    conn: &'a Connection,
}

impl<'a> KnowledgeBase<'a> {
    /// 创建管理器
    ///
    /// **注意**：sqlite-vec 的自动扩展注册必须发生在 `Connection::open` **之前**，
    /// 由 `lib.rs::run()` 统一负责；这里不再注册（晚了不生效）。
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// 取当前索引的向量维度（未建索引时返回 None）
    pub fn dimension(&self) -> Option<usize> {
        store::current_dimension(self.conn)
    }

    /// 当前使用的 embedding 模型
    pub fn embedding_model(&self) -> Option<String> {
        store::current_model(self.conn)
    }
}

/// 知识库状态（前端「知识库」页与「模型设置」页共用）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KbStatus {
    /// 是否在模型设置中启用
    pub enabled: bool,
    /// 当前配置的来源：`remote` / `local`
    pub provider: String,
    /// 当前索引的向量维度
    pub dimension: Option<usize>,
    /// 当前索引记录的模型
    pub model: Option<String>,
    /// 已索引的块数
    pub chunk_count: usize,
    /// 最近一次索引更新（秒），取 kb_doc_state 的最大 indexed_at
    pub indexed_at: Option<i64>,
    /// 建立索引时写入的签名
    pub indexed_signature: Option<String>,
    /// 当前 provider 能产出的签名（provider 不可用时为 `None`）
    pub current_signature: Option<String>,
    /// 索引签名与当前 provider 不一致 —— 必须重建
    pub stale: bool,
    /// 本地模式下的插件 id
    pub plugin_id: Option<String>,
    /// 本地插件是否可用（远端模式恒为 true）
    pub plugin_ready: bool,
    /// provider 构造失败的原因（缺插件、缺密钥等）
    pub error: Option<String>,
}

impl KbStatus {
    /// 是否已建索引
    pub fn is_ready(&self) -> bool {
        self.dimension.is_some() && self.chunk_count > 0
    }
}

fn default_retrieval() -> String {
    "vector".to_string()
}

/// 证据级别（结构化字段，供前端提示与观测日志使用）
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RagEvidence {
    /// 向量相似度达到阈值
    Strong,
    /// 只有弱相关向量候选，或来自关键词补召回
    Weak,
    /// 没有可用候选
    #[default]
    None,
}

/// 问答结果状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RagStatus {
    /// 强证据下由模型生成回答
    #[default]
    Answered,
    /// 弱证据下由模型生成回答，应提示用户核对来源
    WeakEvidence,
    /// 没有可用候选；不调用 LLM
    NoEvidence,
    /// 调用了 LLM 但没有返回有效内容
    EmptyAnswer,
}

/// 检索命中
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KbHit {
    /// 文稿 uuid
    pub transcript_uuid: String,
    /// 文稿标题
    pub title: String,
    /// 命中的文本块
    pub text: String,
    /// 相似度（余弦，越大越相似）
    pub score: f64,
    /// 块在文稿中的序号
    pub chunk_idx: usize,
    /// 来源：`raw`（ASR 原文）/ `final`（定稿）
    pub source_kind: String,
    /// 命中来源：`vector`（向量检索）或 `keyword`（FTS 关键词补召回）
    #[serde(default = "default_retrieval")]
    pub retrieval: String,
}

/// 问答结果
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RagAnswer {
    /// LLM 生成的答案（`empty` 为真时为空串）
    pub answer: String,
    /// 引用的来源
    pub sources: Vec<KbSource>,
    /// 兼容旧前端：没有可用证据时为真；新前端优先看 `status`
    #[serde(default)]
    pub empty: bool,
    /// 结构化结果状态
    #[serde(default)]
    pub status: RagStatus,
    /// 证据级别
    #[serde(default)]
    pub evidence: RagEvidence,
}

/// 答案来源
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KbSource {
    pub transcript_uuid: String,
    pub title: String,
    /// 命中片段
    pub snippet: String,
    pub score: f64,
    /// 来源：`raw`（ASR 原文）/ `final`（定稿）
    pub source_kind: String,
    /// 命中来源：`vector` 或 `keyword`
    #[serde(default = "default_retrieval")]
    pub retrieval: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn dimension_on_empty_db_is_none() {
        let conn = Connection::open_in_memory().unwrap();
        db::migrate(&conn).unwrap();
        let kb = KnowledgeBase::new(&conn);
        assert_eq!(kb.dimension(), None);
        assert_eq!(kb.embedding_model(), None);
        assert_eq!(store::count_chunks(&conn), 0);
    }
}
