//! VoiceDrawer · 声屉 —— 检索增强问答（RAG）
//!
//! 流程：
//!
//! ```text
//! 用户问题
//!   → 向量化
//!   → 相似度检索 Top-K
//!   → 拼上下文（带来源标记）
//!   → 调 LLM 生成答案
//!   → 答案 + 来源引用
//! ```
//!
//! **答案必须附带来源引用**（PRD §3.9.3），否则用户无法验证答案可靠性。
//!
//! # 索引内容
//!
//! 每篇文稿最多两种块：
//!
//! - `raw`：ASR 原始转写（只读）。有段落时按段落切，没有段落时按整段文本切
//! - `final`：当前定稿 —— `edit_content` 优先，为空时用 `polished_text`
//!
//! 两者都为空才跳过该文稿。**不重复索引 `polished` 和 `edit_content`**：
//! 它们是同一份内容的不同版本，同时进索引会让 top_k 被近似重复的块占满。

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use blake3;
use rusqlite::{Connection, OptionalExtension};

use super::chunk::ChunkParams;
use super::embedding::EmbeddingProvider;
use super::store;
use super::{KbHit, KbSource, RagAnswer, RagEvidence, RagStatus};
use crate::llm::LlmProvider;
use crate::types::LlmMessage;
use crate::types::TranscriptSegment;

/// 问答上下文
///
/// `db` 是**共享锁句柄**而不是 `&Connection`：网络调用（embedding / LLM）
/// 必须发生在**不持锁**的状态下，否则一次远端往返就会把整个应用的数据库
/// 操作卡住（重建索引、问答期间录音库与文稿页全部无响应）。
pub struct RagContext {
    pub db: Arc<Mutex<Connection>>,
    pub embedder: Arc<dyn EmbeddingProvider>,
    pub llm: Arc<dyn LlmProvider>,
    /// 检索返回的块数（候选池大小；过滤后实际返回数 ≤ top_k）
    pub top_k: usize,
    /// 相似度阈值：达到它的块作为强证据直接返回；全部低于阈值时
    /// 不再直接判空，而是把低分候选作为弱证据，并叠加全文关键词补召回。
    ///
    /// 本地小模型（如 bge-small-zh 512 维）与远端大模型的余弦分布差异很大：
    /// 本地模型「相关」与「不相关」的分数都偏窄，阈值过高会误杀；
    /// 0.25 是宽松下限，把「明显不相关」的块挡掉，相关块基本都能通过。
    pub min_score: f64,
    /// 每篇文稿最多返回几块。raw 与 final 高度重叠，不限制的话
    /// 同一篇文稿的多块会挤占 top_k，用户看到的来源高度重复。
    pub max_chunks_per_transcript: usize,
    /// 系统提示词（来自提示词模板；None 时用内置兜底）
    pub system_prompt: Option<String>,
    /// 用户提示词模板（含 `{{context}}` / `{{question}}` 占位符；空时用内置 RAG_PROMPT）
    pub user_prompt: Option<String>,
    /// 本次请求的提示词模板 id（仅用于结构化运行日志，不参与检索）
    pub template_id: Option<i64>,
}

/// 检索默认阈值（代码常量，不暴露到 UI）
pub const DEFAULT_MIN_SCORE: f64 = 0.25;
/// 每篇文稿默认最多返回的块数
pub const DEFAULT_MAX_CHUNKS_PER_TRANSCRIPT: usize = 2;

/// 一篇待索引的文稿
#[derive(Clone)]
pub struct DocInput {
    pub uuid: String,
    pub title: String,
    pub segments: Vec<TranscriptSegment>,
    /// ASR 原始文本（没有段落时用作兜底）
    pub raw_text: Option<String>,
    /// 当前定稿（`edit_content` 优先，否则 `polished_text`）
    pub final_text: Option<String>,
}

/// 计算 raw / final 来源内容的 BLAKE3 哈希（增量索引用）。
///
/// 空内容（`None` 或全空白）返回空字符串，表示「该来源无内容」——
/// 与「上次也是空」一致时跳过，不会误判为「变了」。
pub fn source_hash(text: Option<&str>) -> String {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => blake3::hash(t.as_bytes()).to_hex().to_string(),
        None => String::new(),
    }
}

/// 计算 raw 来源的 BLAKE3 哈希。
///
/// 段落优先：段落非空时取全部段落文本拼接（与切块输入一致）；
/// 无段落时取 `raw_text`。两者都空返回空串。
pub fn raw_content_hash(doc: &DocInput) -> String {
    if !doc.segments.is_empty() {
        let joined: String = doc
            .segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        return source_hash(Some(joined.as_str()));
    }
    source_hash(doc.raw_text.as_deref())
}

/// 取数据库锁，锁中毒时返回可读错误。
fn lock_db(db: &Arc<Mutex<Connection>>) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
    db.lock().map_err(|_| "数据库锁已中毒".to_string())
}

/// 索引写入/重建的进程级异步串行门。
///
/// 单飞保证同一时刻只有一个索引流程在跑（后台 flush 与手动重建不会互相覆盖）；
/// 但快照可能在拿门之前就已读取，所以提交时仍会用 [`doc_snapshot_matches_db`]
/// 校验内容代际，防止把过期快照写回。
fn kb_index_gate() -> &'static tokio::sync::Mutex<()> {
    static GATE: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    GATE.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// 从数据库读取一篇文稿的当前索引输入（与 `lib.rs` 的加载口径一致）。
///
/// `ignored = 1`、已被删除或查询不到时返回 `Ok(None)`；SQL 错误必须上抛，
/// 不能当成「不存在」继续写索引。
fn load_doc_from_db(conn: &Connection, uuid: &str) -> Result<Option<DocInput>, String> {
    let row: Option<(String, Option<String>, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT title, raw_asr_text, polished_text, edit_content
               FROM transcript WHERE uuid = ?1 AND ignored = 0",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(|e| format!("读取文稿失败: {e}"))?;
    let Some((title, raw, polished, edit)) = row else {
        return Ok(None);
    };

    let mut stmt = conn
        .prepare(
            "SELECT idx, start_ms, end_ms, speaker, speaker_name, text
               FROM transcript_segment WHERE transcript_uuid = ?1 ORDER BY idx",
        )
        .map_err(|e| format!("读取文稿段落失败: {e}"))?;
    let segments = stmt
        .query_map(rusqlite::params![uuid], |r| {
            Ok(TranscriptSegment {
                idx: r.get(0)?,
                start_ms: r.get(1)?,
                end_ms: r.get(2)?,
                speaker: r.get(3)?,
                speaker_name: r.get(4)?,
                text: r.get(5)?,
            })
        })
        .map_err(|e| format!("读取文稿段落失败: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("读取文稿段落失败: {e}"))?;

    let final_text = edit
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| {
            polished
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        });

    Ok(Some(DocInput {
        uuid: uuid.to_string(),
        title,
        segments,
        raw_text: raw,
        final_text,
    }))
}

/// 调用方传入的快照是否仍与数据库中的当前内容一致（内容代际校验）。
fn doc_snapshot_matches_db(conn: &Connection, doc: &DocInput) -> Result<bool, String> {
    let Some(current) = load_doc_from_db(conn, &doc.uuid)? else {
        return Ok(false);
    };
    Ok(raw_content_hash(&current) == raw_content_hash(doc)
        && source_hash(current.final_text.as_deref()) == source_hash(doc.final_text.as_deref()))
}

/// 问答提示词模板
/// 与内置「知识库问答」预设的用户提示词同源（提示词模板种子用同一常量）。
pub const RAG_PROMPT: &str = crate::llm::prompt::BUILTIN_KB_USER;

/// 渲染知识库问答模板（`{{context}}` / `{{question}}`）。
///
/// 与整理模板共用同一套单遍占位符口径：内侧允许空白、未知占位符保留、
/// 替换进去的证据与问题不再被二次扫描。
pub fn render_kb_prompt(template: &str, context: &str, question: &str) -> String {
    crate::llm::summarize::render_placeholders(
        template,
        &[("context", context), ("question", question)],
    )
}

/// 校验索引签名是否与当前 provider 一致。
///
/// 旧索引（迁移 v4 之前）没有签名，退化为只比维度；一旦重建过就会写入签名。
fn check_index_signature(
    conn: &Connection,
    embedder: &dyn EmbeddingProvider,
) -> Result<(), String> {
    let current = embedder.signature();
    if let Some(indexed) = store::current_signature(conn) {
        if indexed != current {
            return Err(format!(
                "索引签名不匹配：索引由「{indexed}」建立，当前为「{current}」。请重建索引。"
            ));
        }
    } else if let Some(dim) = store::current_dimension(conn) {
        if dim != embedder.dimension() {
            return Err(format!(
                "embedding 维度不匹配：索引为 {dim}，当前模型为 {}。请重建索引。",
                embedder.dimension()
            ));
        }
    }
    Ok(())
}

/// 检索结果 + 证据级别
#[derive(Debug, Clone)]
pub struct Retrieval {
    pub hits: Vec<KbHit>,
    pub evidence: RagEvidence,
}

/// 执行检索（不调用 LLM）
pub async fn retrieve(ctx: &RagContext, question: &str) -> Result<Vec<KbHit>, String> {
    Ok(retrieve_with_evidence(ctx, question).await?.hits)
}

/// 执行检索并返回证据级别。
///
/// 分级规则（0.49.7）：
/// 1. 向量相似度达到 `min_score` → `Strong`（保持原有的高分块语义）；
/// 2. 全部低于阈值 → 不直接判空：保留低分候选作弱证据，并用全文
///    `search_relaxed` 做一次关键词补召回，合并后标为 `Weak`；
/// 3. 索引为空或没有任何可用块 → `None`（不调用 LLM）。
pub async fn retrieve_with_evidence(ctx: &RagContext, question: &str) -> Result<Retrieval, String> {
    let dimension = ctx.embedder.dimension();

    // 签名校验（短暂持锁）
    {
        let db = lock_db(&ctx.db)?;
        check_index_signature(&db, ctx.embedder.as_ref())?;
        if store::count_chunks(&db) == 0 {
            eprintln!(
                "[VoiceDrawer] kb_retrieve evidence=none vector_candidates=0 hits=0 top_score=0.0000 template_id={:?} llm_called=false",
                ctx.template_id
            );
            return Ok(Retrieval {
                hits: Vec::new(),
                evidence: RagEvidence::None,
            });
        }
    }

    // 向量化问题 —— **不持锁**，远端往返期间应用其它数据库操作照常进行
    let vectors = ctx
        .embedder
        .embed(&[question.to_string()])
        .await
        .map_err(|e| e.to_string())?;
    let query = vectors
        .into_iter()
        .next()
        .ok_or_else(|| "embedding 未返回向量".to_string())?;

    // 候选池取 top_k 的倍数，给阈值过滤与每篇限额留出余量（候选数 ≥ 限额 × 候选文稿数）
    let candidates = ctx.top_k.saturating_mul(4).max(ctx.top_k).max(1);
    let scored = {
        let db = lock_db(&ctx.db)?;
        store::search(&db, &query, dimension, candidates)
            .map_err(|e| format!("向量检索失败: {e}"))?
    };

    // 块信息一次批量读（持锁），**保留全部候选分数**，过滤在锁外做：
    // 低于阈值的不再直接丢弃，而是留作弱证据候选。
    // 用 IN (...) + INNER JOIN 一次取回并过滤孤儿向量/已忽略文稿，
    // 避免每个候选一次 query_row，也避免孤儿向量白占候选名额。
    let rows: Vec<(i64, f64, String, String, usize, String, String)> = {
        let db = lock_db(&ctx.db)?;
        if scored.is_empty() {
            Vec::new()
        } else {
            let ids: Vec<i64> = scored.iter().map(|(id, _)| *id).collect();
            let placeholders = (1..=ids.len())
                .map(|i| format!("?{i}"))
                .collect::<Vec<_>>()
                .join(",");
            let mut fetched: HashMap<i64, (String, String, usize, String, String)> = {
                let mut stmt = db
                    .prepare(&format!(
                        "SELECT c.id, c.transcript_uuid, t.title, c.chunk_idx, c.text, c.source_kind
                         FROM kb_chunk c
                         INNER JOIN transcript t ON t.uuid = c.transcript_uuid
                         WHERE c.id IN ({placeholders}) AND COALESCE(t.ignored, 0) = 0"
                    ))
                    .map_err(|e| format!("读取检索结果失败: {e}"))?;
                let mapped = stmt
                    .query_map(rusqlite::params_from_iter(ids.iter()), |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            (
                                r.get::<_, String>(1)?,
                                r.get::<_, String>(2)?,
                                r.get::<_, usize>(3)?,
                                r.get::<_, String>(4)?,
                                r.get::<_, String>(5)?,
                            ),
                        ))
                    })
                    .map_err(|e| format!("读取检索结果失败: {e}"))?;
                mapped
                    .collect::<rusqlite::Result<HashMap<_, _>>>()
                    .map_err(|e| format!("读取检索结果失败: {e}"))?
            };
            let mut rows = Vec::with_capacity(fetched.len());
            // 保持 KNN 的相似度降序；已被删除/忽略的候选自然跳过。
            for (chunk_id, score) in scored {
                if let Some((uuid, title, chunk_idx, text, kind)) = fetched.remove(&chunk_id) {
                    rows.push((chunk_id, score, uuid, title, chunk_idx, text, kind));
                }
            }
            rows
        }
    };

    let strong_rows: Vec<(i64, f64, String, String, usize, String, String)> = rows
        .iter()
        .filter(|r| r.1 >= ctx.min_score)
        .cloned()
        .collect();
    let strong_hits = filter_hits(&strong_rows, ctx.max_chunks_per_transcript, ctx.top_k);
    if !strong_hits.is_empty() {
        eprintln!(
            "[VoiceDrawer] kb_retrieve evidence=strong vector_candidates={} hits={} top_score={:.4} template_id={:?} llm_called=false",
            rows.len(),
            strong_hits.len(),
            strong_hits.first().map(|h| h.score).unwrap_or(0.0),
            ctx.template_id
        );
        return Ok(Retrieval {
            hits: strong_hits,
            evidence: RagEvidence::Strong,
        });
    }

    // 低于阈值：向量弱候选 + 全文关键词补召回（自然语言问句用 OR 放宽）。
    let vector_weak = filter_hits(&rows, ctx.max_chunks_per_transcript, ctx.top_k);
    let vector_weak_len = vector_weak.len();
    let keyword_hits = keyword_fallback(ctx, question)?;
    let keyword_hits_len = keyword_hits.len();
    let merged = merge_weak_hits(
        keyword_hits,
        vector_weak,
        ctx.max_chunks_per_transcript,
        ctx.top_k,
    );
    let evidence = if merged.is_empty() {
        RagEvidence::None
    } else {
        RagEvidence::Weak
    };
    eprintln!(
        "[VoiceDrawer] kb_retrieve evidence={:?} vector_candidates={} weak_vector={} keyword_hits={} hits={} top_score={:.4} template_id={:?} llm_called=false",
        evidence,
        rows.len(),
        vector_weak_len,
        keyword_hits_len,
        merged.len(),
        rows.first().map(|r| r.1).unwrap_or(0.0),
        ctx.template_id
    );
    Ok(Retrieval {
        hits: merged,
        evidence,
    })
}

/// 弱向量召回之后的全文关键词补召回。
///
/// FTS 仍然按文稿粒度匹配（应用层 CJK 切分、OR 放宽），随后在每篇匹配
/// 文稿的 `kb_chunk` 中按查询 token 的包含数量挑选最相关的块。关键词块的
/// `score` 固定为 0（不是余弦值），前端凭 `retrieval == "keyword"` 显示
/// 「关键词命中」而非伪造相似度数字。
fn keyword_fallback(ctx: &RagContext, question: &str) -> Result<Vec<KbHit>, String> {
    let top_k = ctx.top_k.max(1);
    let db = lock_db(&ctx.db)?;
    let searcher = crate::search::Searcher::new(&db);
    let fts_limit = ctx.top_k.saturating_mul(2).clamp(4, 30);
    let transcript_hits = searcher
        .search_relaxed(question, fts_limit)
        .map_err(|e| format!("关键词补召回失败: {e}"))?;
    if transcript_hits.is_empty() {
        return Ok(Vec::new());
    }

    let mut tokens: Vec<String> = crate::search::cjk::tokenize(question)
        .into_iter()
        .filter(|t| t.chars().count() >= 2)
        .collect();
    if tokens.is_empty() {
        tokens = crate::search::cjk::tokenize(question);
    }
    tokens.sort();
    tokens.dedup();

    // 一次取回所有匹配文稿的块，避免每篇文稿重复 prepare / 全表扫描。
    let mut by_transcript: HashMap<String, Vec<(usize, String, String)>> = HashMap::new();
    {
        let uuids: Vec<&str> = transcript_hits
            .iter()
            .map(|h| h.transcript_uuid.as_str())
            .collect();
        let placeholders = (1..=uuids.len())
            .map(|i| format!("?{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let mut stmt = db
            .prepare(&format!(
                "SELECT transcript_uuid, chunk_idx, text, source_kind FROM kb_chunk
                  WHERE transcript_uuid IN ({placeholders})
                  ORDER BY transcript_uuid, chunk_idx"
            ))
            .map_err(|e| format!("准备关键词块查询失败: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(uuids), |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, usize>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| format!("执行关键词块查询失败: {e}"))?;
        for row in rows {
            let (uuid, chunk_idx, text, source_kind) =
                row.map_err(|e| format!("读取关键词块失败: {e}"))?;
            by_transcript
                .entry(uuid)
                .or_default()
                .push((chunk_idx, text, source_kind));
        }
    }

    let max_per_transcript = ctx.max_chunks_per_transcript.max(1);
    let mut out = Vec::new();
    for hit in transcript_hits {
        let rows = by_transcript
            .remove(&hit.transcript_uuid)
            .unwrap_or_default();
        let mut chunks: Vec<(usize, usize, String, String)> = Vec::new();
        for (chunk_idx, text, source_kind) in rows {
            let overlap = tokens
                .iter()
                .filter(|token| text.contains(token.as_str()))
                .count();
            if overlap > 0 {
                chunks.push((overlap, chunk_idx, text, source_kind));
            }
        }
        chunks.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, chunk_idx, text, source_kind) in chunks.into_iter().take(max_per_transcript) {
            out.push(KbHit {
                transcript_uuid: hit.transcript_uuid.clone(),
                title: display_title(&hit.title),
                text,
                score: 0.0,
                chunk_idx,
                source_kind,
                retrieval: "keyword".to_string(),
            });
            if out.len() >= top_k {
                return Ok(out);
            }
        }
    }
    Ok(out)
}

/// 把向量弱候选与关键词补召回统一合并。
///
/// - 两条链路合计每篇文稿最多 `max_chunks_per_transcript` 块，
///   不再各自限额后拼接导致上限翻倍或关键词挤掉向量弱候选；
/// - 按分数降序交错合并（同分时关键词在前，保持既有标签语义）；
/// - 同一块（文稿 + chunk_idx + source_kind）被两条链路同时命中时只保留先出现的
///   关键词命中，避免同一内容重复占位。
fn merge_weak_hits(
    keyword_hits: Vec<KbHit>,
    vector_weak: Vec<KbHit>,
    max_chunks_per_transcript: usize,
    top_k: usize,
) -> Vec<KbHit> {
    let limit = top_k.max(1);
    let per_transcript_cap = max_chunks_per_transcript.max(1);
    let mut seen: HashSet<(String, usize, String)> = HashSet::new();
    let mut candidates: Vec<KbHit> = Vec::with_capacity(keyword_hits.len() + vector_weak.len());
    for hit in keyword_hits.into_iter().chain(vector_weak) {
        let key = (
            hit.transcript_uuid.clone(),
            hit.chunk_idx,
            hit.source_kind.clone(),
        );
        if seen.insert(key) {
            candidates.push(hit);
        }
    }
    candidates.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for hit in candidates {
        let count = counts.entry(hit.transcript_uuid.clone()).or_insert(0);
        if *count >= per_transcript_cap {
            continue;
        }
        *count += 1;
        out.push(hit);
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn display_title(title: &str) -> String {
    if title.is_empty() {
        "未命名文稿".into()
    } else {
        title.to_string()
    }
}

/// 把候选块过滤成最终命中列表。
///
/// 规则（方案 P2-13 / 0.49.7）：
/// - 上游先只用达到阈值的块；若无强命中，则把全部低分候选作为弱证据
///   复用本函数限额过滤；
/// - 每篇文稿最多 `max_per_transcript` 块（默认 2）；
/// - 同篇 raw 与 final 都命中时，**final 优先**占据名额，raw 只在名额有剩余时补位；
/// - 总数硬上限 `top_k`。
fn filter_hits(
    rows: &[(i64, f64, String, String, usize, String, String)],
    max_per_transcript: usize,
    top_k: usize,
) -> Vec<KbHit> {
    // row 布局：(chunk_id, score, uuid, title, chunk_idx, text, kind)
    // rows 已按分数降序（store::search 保证）

    // 按「组内最高分」排序文稿，高分文稿先占名额
    let mut groups: Vec<(String, f64)> = Vec::new();
    for row in rows {
        match groups.iter_mut().find(|(u, _)| u == &row.2) {
            Some((_, s)) => *s = s.max(row.1),
            None => groups.push((row.2.clone(), row.1)),
        }
    }
    groups.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut out: Vec<KbHit> = Vec::new();
    for (uuid, _) in groups {
        let group: Vec<&(i64, f64, String, String, usize, String, String)> =
            rows.iter().filter(|r| r.2 == uuid).collect();
        // 组内 final 块排前（stable，同 kind 内保持分数降序）
        let mut ordered: Vec<usize> = (0..group.len()).collect();
        ordered.sort_by(|&a, &b| {
            let ka = group[a].6 == "final";
            let kb = group[b].6 == "final";
            if ka != kb {
                return kb.cmp(&ka); // final 在前
            }
            group[b]
                .1
                .partial_cmp(&group[a].1)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for idx in ordered.into_iter().take(max_per_transcript.max(1)) {
            let (_, score, _, title, chunk_idx, text, kind) = group[idx];
            out.push(KbHit {
                transcript_uuid: uuid.clone(),
                title: if title.is_empty() {
                    "未命名文稿".into()
                } else {
                    title.clone()
                },
                text: text.clone(),
                score: *score,
                chunk_idx: *chunk_idx,
                source_kind: kind.clone(),
                retrieval: "vector".to_string(),
            });
            if out.len() >= top_k {
                break;
            }
        }
        if out.len() >= top_k {
            break;
        }
    }
    // 全局分数降序
    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(top_k.max(1));
    out
}

/// 执行完整问答（检索 + 生成）
pub async fn answer(ctx: &RagContext, question: &str) -> Result<RagAnswer, String> {
    let Retrieval { hits, evidence } = retrieve_with_evidence(ctx, question).await?;

    if hits.is_empty() {
        eprintln!(
            "[VoiceDrawer] kb_answer evidence={:?} status=NoEvidence hits=0 top_score=0.0000 template_id={:?} llm_called=false",
            evidence, ctx.template_id
        );
        return Ok(RagAnswer {
            answer: String::new(),
            sources: Vec::new(),
            empty: true,
            status: RagStatus::NoEvidence,
            evidence: RagEvidence::None,
        });
    }

    // 按文稿分组拼上下文：同一篇的多块共用一个编号，编号与来源列表一一对应，
    // 避免回答里的 [1]/[2] 指向列表里重复出现的同一篇文稿。
    let mut groups: Vec<(&str, &str, Vec<&KbHit>)> = Vec::new();
    for h in &hits {
        match groups
            .iter_mut()
            .find(|(u, _, _)| *u == h.transcript_uuid.as_str())
        {
            Some((_, _, chunks)) => chunks.push(h),
            None => groups.push((h.transcript_uuid.as_str(), h.title.as_str(), vec![h])),
        }
    }
    let mut context = String::new();
    for (i, (_, title, chunks)) in groups.iter().enumerate() {
        context.push_str(&format!("[{}] 《{}》\n", i + 1, title));
        for h in chunks {
            context.push_str(&h.text);
            context.push_str("\n\n");
        }
    }

    let template = ctx
        .user_prompt
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(RAG_PROMPT);
    let prompt = render_kb_prompt(template, &context, question);

    // 模板只控制回答风格；证据契约与本次证据强弱由宿主强制前置注入，
    // 即使用户自定义了系统提示词也无法绕过「不编造 / 部分可答 / 自然建议」。
    let fallback_style = crate::llm::prompt::BUILTIN_KB_SYSTEM;
    let style = ctx
        .system_prompt
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback_style);
    let weak = evidence == RagEvidence::Weak;
    let messages = vec![
        LlmMessage::system(crate::llm::prompt::compose_kb_system_prompt(style, weak)),
        LlmMessage::user(prompt),
    ];
    let result = ctx
        .llm
        .chat(&messages, None, None)
        .await
        .map_err(|e| format!("LLM 调用失败: {e}"))?;

    // 来源按文稿去重：每篇一条。强证据/弱向量按分数降序；弱证据合并时
    // 关键词命中块在前（score 固定 0），因此这里取每组排在前面的块。
    let sources = groups
        .iter()
        .map(|(uuid, title, chunks)| {
            let best = chunks[0];
            KbSource {
                transcript_uuid: uuid.to_string(),
                title: title.to_string(),
                snippet: best.text.chars().take(200).collect(),
                score: best.score,
                source_kind: best.source_kind.clone(),
                retrieval: best.retrieval.clone(),
            }
        })
        .collect::<Vec<_>>();

    let content = result.content;
    let status = if content.trim().is_empty() {
        RagStatus::EmptyAnswer
    } else if weak {
        RagStatus::WeakEvidence
    } else {
        RagStatus::Answered
    };
    eprintln!(
        "[VoiceDrawer] kb_answer evidence={:?} status={:?} hits={} top_score={:.4} template_id={:?} llm_called=true",
        evidence,
        status,
        hits.len(),
        hits.first().map(|h| h.score).unwrap_or(0.0),
        ctx.template_id
    );

    Ok(RagAnswer {
        answer: content,
        sources,
        empty: false,
        status,
        evidence,
    })
}

/// 把一篇文稿的原始转写与定稿切成块（`(文本, 来源, 来源哈希)`）。
///
/// 切块目标长度由 `embedder.max_input_chars()` 推导：本地 512 token 模型
/// 的块长比远端模型短，否则会超出模型上下文直接报错。
///
/// 第三个元素是该块来源内容（raw 或 final）的 BLAKE3 哈希：
/// 同一来源切出的所有块共享同一个哈希，增量索引时据此判断「来源内容
/// 是否变过」——没变过的来源整体跳过重嵌。
fn build_chunks_with_hash(
    embedder: &dyn EmbeddingProvider,
    doc: &DocInput,
) -> Vec<(String, &'static str, String)> {
    let params = ChunkParams::for_max_input(embedder.max_input_chars());
    let mut out: Vec<(String, &'static str, String)> = Vec::new();

    let raw_hash = raw_content_hash(doc);
    let final_hash = source_hash(doc.final_text.as_deref());

    // 原始转写：段落优先，没有段落才用整段文本（避免同一内容索引两遍）
    if !doc.segments.is_empty() {
        for c in super::chunk::chunk_segments(&doc.segments, &params) {
            out.push((c.text, "raw", raw_hash.clone()));
        }
    } else if !raw_hash.is_empty() {
        for c in super::chunk::chunk_text(doc.raw_text.as_deref().unwrap(), &params) {
            out.push((c.text, "raw", raw_hash.clone()));
        }
    }

    // 定稿
    if !final_hash.is_empty() {
        for c in super::chunk::chunk_text(doc.final_text.as_deref().unwrap(), &params) {
            out.push((c.text, "final", final_hash.clone()));
        }
    }

    out
}

/// 批量向量化并校验数量。
async fn embed_chunks(
    embedder: &Arc<dyn EmbeddingProvider>,
    chunks: &[(String, &'static str, String)],
) -> Result<Vec<Vec<f32>>, String> {
    let texts: Vec<String> = chunks.iter().map(|(t, _, _)| t.clone()).collect();
    let vectors = embedder
        .embed(&texts)
        .await
        .map_err(|e| format!("向量化失败: {e}"))?;
    if vectors.len() != texts.len() {
        return Err(format!(
            "向量化数量不匹配：块数 {}，向量数 {}",
            texts.len(),
            vectors.len()
        ));
    }
    Ok(vectors)
}

/// 把一个文稿的块写进库（调用方负责事务与清理旧块）。
fn write_chunks(
    conn: &Connection,
    uuid: &str,
    chunks: &[(String, &'static str, String)],
    vectors: &[Vec<f32>],
    embedder: &dyn EmbeddingProvider,
) -> Result<(), String> {
    let dimension = embedder.dimension();
    let model = embedder.model();
    for (idx, ((text, kind, source_hash), vector)) in chunks.iter().zip(vectors.iter()).enumerate()
    {
        store::upsert_chunk(
            conn,
            uuid,
            idx,
            text,
            vector,
            dimension,
            model,
            kind,
            Some(source_hash),
        )
        .map_err(|e| format!("写入第 {} 块向量失败: {e}", idx + 1))?;
    }
    Ok(())
}

/// 把一篇文稿索引进知识库，返回写入的块数。
///
/// 单篇事务化：先算完向量，再在一个事务里「删旧块 + 写新块 + 写签名 + 写文档状态」。
/// 任何一步失败都回滚，旧索引原样保留。
///
/// 增量语义（P2-12）：
/// - 每个 chunk 的 `source_hash` 记录其来源内容（raw 或 final）的 BLAKE3；
/// - 事务提交前写 `kb_doc_state`（raw_hash / final_hash / signature / indexed_at / chunk_count），
///   下次重建时若该篇的 raw 与 final 哈希均未变，可跳过重嵌。
pub async fn index_transcript(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    transcript_uuid: &str,
    title: &str,
    segments: &[TranscriptSegment],
    final_text: Option<&str>,
    raw_text: Option<&str>,
) -> Result<usize, String> {
    let _gate = kb_index_gate().lock().await;
    index_transcript_locked(
        db,
        embedder,
        transcript_uuid,
        title,
        segments,
        final_text,
        raw_text,
        false,
    )
    .await
}

/// [`index_transcript`] 的内部实现；`validate = true` 时在提交事务内校验
/// 调用方快照仍与数据库当前内容一致，避免并发保存把旧内容写回。
#[allow(clippy::too_many_arguments)]
async fn index_transcript_locked(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    transcript_uuid: &str,
    title: &str,
    segments: &[TranscriptSegment],
    final_text: Option<&str>,
    raw_text: Option<&str>,
    validate: bool,
) -> Result<usize, String> {
    let doc = DocInput {
        uuid: transcript_uuid.to_string(),
        title: title.to_string(),
        segments: segments.to_vec(),
        raw_text: raw_text.map(str::to_string),
        final_text: final_text.map(str::to_string),
    };

    let chunks = build_chunks_with_hash(embedder.as_ref(), &doc);

    // 内容被清空时也要把旧块删掉，否则检索会一直命中已删除的内容
    if chunks.is_empty() {
        let raw_hash = raw_content_hash(&doc);
        let final_hash = source_hash(doc.final_text.as_deref());
        let mut guard = lock_db(db)?;
        let tx = guard
            .transaction()
            .map_err(|e| format!("开启事务失败: {e}"))?;
        if validate && !doc_snapshot_matches_db(&tx, &doc)? {
            return Err("文稿内容在索引过程中已更新，已取消写入过期索引".to_string());
        }
        store::remove_transcript(&tx, &doc.uuid).map_err(|e| format!("清理旧索引失败: {e}"))?;
        store::record_doc_state(
            &tx,
            &doc.uuid,
            &raw_hash,
            &final_hash,
            &embedder.signature(),
            0,
        )
        .map_err(|e| format!("写入文档状态失败: {e}"))?;
        tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;
        return Ok(0);
    }

    // 向量化 —— **不持锁**
    let vectors = embed_chunks(embedder, &chunks).await?;

    let raw_hash = raw_content_hash(&doc);
    let final_hash = source_hash(doc.final_text.as_deref());

    let mut guard = lock_db(db)?;
    let tx = guard
        .transaction()
        .map_err(|e| format!("开启事务失败: {e}"))?;
    if validate && !doc_snapshot_matches_db(&tx, &doc)? {
        return Err("文稿内容在索引过程中已更新，已取消写入过期索引".to_string());
    }
    // 单篇替换：清掉该文稿的旧块（vec0 向量删除在内存库中可能报内部
    // 错误，`remove_transcript` 内部已容错，这里再兜一层），然后写新块。
    store::remove_transcript(&tx, &doc.uuid).map_err(|e| format!("清理旧索引失败: {e}"))?;
    write_chunks(&tx, &doc.uuid, &chunks, &vectors, embedder.as_ref())?;
    store::set_signature(&tx, &embedder.signature())
        .map_err(|e| format!("写入索引签名失败: {e}"))?;
    store::record_doc_state(
        &tx,
        &doc.uuid,
        &raw_hash,
        &final_hash,
        &embedder.signature(),
        chunks.len(),
    )
    .map_err(|e| format!("写入文档状态失败: {e}"))?;
    tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;

    Ok(chunks.len())
}

/// 全量重建：先算完所有文稿的向量，再在一个事务里整体替换。
///
/// 这样「第 N 篇失败」不会像旧的「先 clear 再逐篇写」那样把整个索引弄丢：
/// 要么全部换成新的，要么保持原样。
///
/// 内存占用 = 全部块数 × 维度 × 4 字节；数千块 / 1536 维约几十 MB，可接受。
/// 超大库的流式重建是 P3 的事。
pub async fn index_all(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    docs: &[DocInput],
) -> Result<usize, String> {
    let _gate = kb_index_gate().lock().await;
    let mut prepared: Vec<(
        &DocInput,
        Vec<(String, &'static str, String)>,
        Vec<Vec<f32>>,
    )> = Vec::with_capacity(docs.len());
    let mut total = 0usize;

    for doc in docs {
        let chunks = build_chunks_with_hash(embedder.as_ref(), doc);
        if chunks.is_empty() {
            continue;
        }
        let vectors = embed_chunks(embedder, &chunks).await?;
        total += chunks.len();
        prepared.push((doc, chunks, vectors));
    }

    let mut guard = lock_db(db)?;
    let tx = guard
        .transaction()
        .map_err(|e| format!("开启事务失败: {e}"))?;
    for (doc, _, _) in &prepared {
        if !doc_snapshot_matches_db(&tx, doc)? {
            return Err("文稿内容在全量重建过程中已更新，已取消本次重建".to_string());
        }
    }
    // 清掉旧维度表与旧块；只有 vec0 虚拟表删除的已知内部错误被 `clear`
    // 内部容错，其余 SQL 错误必须传播并回滚整个重建。
    store::clear(&tx).map_err(|e| format!("清空旧索引失败: {e}"))?;
    for (doc, chunks, vectors) in &prepared {
        write_chunks(&tx, &doc.uuid, chunks, vectors, embedder.as_ref())?;
        let raw_hash = raw_content_hash(doc);
        let final_hash = source_hash(doc.final_text.as_deref());
        store::record_doc_state(
            &tx,
            &doc.uuid,
            &raw_hash,
            &final_hash,
            &embedder.signature(),
            chunks.len(),
        )
        .map_err(|e| format!("写入文档状态失败: {e}"))?;
    }
    let _ = store::prune_other_dimensions(&tx, embedder.dimension());
    store::set_signature(&tx, &embedder.signature())
        .map_err(|e| format!("写入索引签名失败: {e}"))?;
    tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;

    Ok(total)
}

/// 增量索引：只重嵌「内容变过」的文稿，未变的直接复用旧向量。
///
/// 前提（调用方负责）：
/// - 当前 provider 的索引签名与库里已建索引一致（`check_index_signature` 通过）；
/// - 否则必须走 [`index_all`] 全量重建（签名变化意味着向量空间不同，旧向量作废）。
///
/// 判定规则（P2-12）：
/// - 读 `kb_doc_state` 里该文稿上次的 raw / final 哈希；
/// - 与当前内容算出的哈希比对，**两边都没变 → 跳过**（不重新 embedding，
///   旧块与旧向量保留）；
/// - 任一来源变了 → 调 [`index_transcript`] 重新切块 + 向量化 + 写文档状态；
/// - 文稿被删（`kb_doc_state` 有行但文稿已不在）→ 调 [`index_transcript`]
///   的空内容路径清掉残留块。
///
/// 返回 `(重嵌的文稿数, 跳过的文稿数, 新写入的块总数)`。
pub async fn index_incremental(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    docs: &[DocInput],
) -> Result<(usize, usize, usize), String> {
    index_incremental_impl(db, embedder, docs, true).await
}

/// 单篇文稿的增量同步：只处理传入的这一篇，**不清理**其它不在列表中的文稿。
///
/// 供后台单篇 flush 使用，避免把「只传了一篇」误当成全量快照而删掉其它索引。
pub async fn index_incremental_single(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    docs: &[DocInput],
) -> Result<(usize, usize, usize), String> {
    index_incremental_impl(db, embedder, docs, false).await
}

async fn index_incremental_impl(
    db: &Arc<Mutex<Connection>>,
    embedder: &Arc<dyn EmbeddingProvider>,
    docs: &[DocInput],
    reconcile_removed: bool,
) -> Result<(usize, usize, usize), String> {
    let _gate = kb_index_gate().lock().await;
    let mut reindexed = 0usize;
    let mut skipped = 0usize;
    let mut total_chunks = 0usize;

    // 协调清理：已从 docs 列表消失（被删除 / 清空 / ignored）的文稿，
    // 其旧块必须移除，否则仍能通过知识库检索到已删除内容。
    if reconcile_removed {
        let state_uuids = {
            let guard = lock_db(db)?;
            store::list_doc_state_uuids(&guard)
                .map_err(|e| format!("读取知识库文档状态失败: {e}"))?
        };
        let doc_uuids: std::collections::BTreeSet<&str> =
            docs.iter().map(|d| d.uuid.as_str()).collect();
        for uuid in state_uuids
            .into_iter()
            .filter(|u| !doc_uuids.contains(u.as_str()))
        {
            let mut guard = lock_db(db)?;
            let tx = guard
                .transaction()
                .map_err(|e| format!("开启事务失败: {e}"))?;
            // remove_transcript 同时清掉 kb_chunk、向量表行与 kb_doc_state；
            // 文稿已不在 docs 中，不需要再写状态行。
            store::remove_transcript(&tx, &uuid)
                .map_err(|e| format!("清理已移除文稿 {uuid} 的旧索引失败: {e}"))?;
            tx.commit().map_err(|e| format!("提交事务失败: {e}"))?;
        }
    }

    for doc in docs {
        // 取该文稿上次索引的内容哈希（未索引过 / 表不存在时为 None）
        let prev: Option<(String, String)> = {
            let guard = lock_db(db)?;
            store::get_doc_state(&guard, &doc.uuid)
        };

        let cur_raw = raw_content_hash(doc);
        let cur_final = source_hash(doc.final_text.as_deref());

        // 两边都没变 → 跳过（旧块与旧向量保留，不动 doc_state）
        if let Some((prev_raw, prev_final)) = &prev {
            if prev_raw == &cur_raw && prev_final == &cur_final {
                skipped += 1;
                // 跳过的文稿其旧块数从 kb_chunk 统计（用于回报总量）
                total_chunks += {
                    let guard = lock_db(db)?;
                    guard
                        .query_row(
                            "SELECT COUNT(*) FROM kb_chunk WHERE transcript_uuid = ?1",
                            rusqlite::params![doc.uuid],
                            |r| r.get(0),
                        )
                        .unwrap_or(0)
                };
                continue;
            }
        }

        // 内容变了（或首次索引）：重新切块 + 向量化 + 写文档状态。
        // 这里走带内容代际校验的内部路径：嵌入期间文稿若又被保存，提交会被取消。
        let n = index_transcript_locked(
            db,
            embedder,
            &doc.uuid,
            &doc.title,
            &doc.segments,
            doc.final_text.as_deref(),
            doc.raw_text.as_deref(),
            true,
        )
        .await?;
        reindexed += 1;
        total_chunks += n;
    }

    Ok((reindexed, skipped, total_chunks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    /// 固定向量的假 embedding 提供者
    struct FakeEmbedder {
        dim: usize,
        model: &'static str,
    }

    impl EmbeddingProvider for FakeEmbedder {
        fn embed<'a>(
            &'a self,
            texts: &'a [String],
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<
                        Output = Result<Vec<Vec<f32>>, super::super::embedding::EmbeddingError>,
                    > + Send
                    + 'a,
            >,
        > {
            Box::pin(async move {
                Ok(texts
                    .iter()
                    .map(|t| {
                        let mut v = vec![0.0f32; self.dim];
                        // 用文本长度做一个确定性的"语义"
                        v[0] = (t.chars().count() as f32) / 100.0;
                        v
                    })
                    .collect())
            })
        }
        fn model(&self) -> &str {
            self.model
        }
        fn dimension(&self) -> usize {
            self.dim
        }
    }

    fn seg(text: &str) -> TranscriptSegment {
        TranscriptSegment {
            idx: 0,
            start_ms: 0,
            end_ms: 1000,
            speaker: None,
            speaker_name: None,
            text: text.to_string(),
        }
    }

    fn embedder(dim: usize) -> Arc<dyn EmbeddingProvider> {
        Arc::new(FakeEmbedder { dim, model: "fake" })
    }

    /// 建一个内存库并插入若干 transcript
    fn setup_db(uuids: &[&str]) -> Arc<Mutex<Connection>> {
        store::register_extension();
        let conn = Arc::new(Mutex::new(Connection::open_in_memory().unwrap()));
        db::migrate(&conn.lock().unwrap()).unwrap();
        for u in uuids {
            conn.lock()
                .unwrap()
                .execute(
                    "INSERT INTO transcript (uuid, title, edit_content, created_at, updated_at)
                     VALUES (?1, '测试', '', 0, 0)",
                    rusqlite::params![u],
                )
                .unwrap();
        }
        conn
    }

    /// 把测试快照写入数据库，使内容代际校验能够与真实生产路径一致。
    fn store_doc_in_db(conn: &Arc<Mutex<Connection>>, doc: &DocInput) {
        let guard = conn.lock().unwrap();
        guard
            .execute(
                "UPDATE transcript
                    SET title = ?1, raw_asr_text = ?2, polished_text = NULL,
                        edit_content = ?3, ignored = 0
                  WHERE uuid = ?4",
                rusqlite::params![
                    doc.title,
                    doc.raw_text,
                    doc.final_text.clone().unwrap_or_default(),
                    doc.uuid
                ],
            )
            .unwrap();
        guard
            .execute(
                "DELETE FROM transcript_segment WHERE transcript_uuid = ?1",
                rusqlite::params![&doc.uuid],
            )
            .unwrap();
        for (i, s) in doc.segments.iter().enumerate() {
            guard
                .execute(
                    "INSERT INTO transcript_segment
                        (transcript_uuid, idx, start_ms, end_ms, speaker, speaker_name, text)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![
                        &doc.uuid,
                        i as i64,
                        s.start_ms,
                        s.end_ms,
                        s.speaker,
                        s.speaker_name,
                        s.text
                    ],
                )
                .unwrap();
        }
    }

    fn store_docs_in_db(conn: &Arc<Mutex<Connection>>, docs: &[DocInput]) {
        for doc in docs {
            store_doc_in_db(conn, doc);
        }
    }

    #[tokio::test]
    async fn index_and_retrieve() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let segs = vec![seg("沙箱环境部署的方案讨论"), seg("定价策略与市场分析")];

        let n = index_transcript(&conn, &e, "t1", "测试文稿", &segs, None, None)
            .await
            .unwrap();
        assert!(n > 0);

        let ctx = RagContext {
            db: conn.clone(),
            embedder: e.clone(),
            llm: Arc::new(crate::llm::testing::FakeLlm::new("答案")),
            top_k: 5,
            min_score: 0.0,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let hits = retrieve(&ctx, "沙箱环境部署").await.unwrap();
        assert!(!hits.is_empty());
        assert_eq!(hits[0].transcript_uuid, "t1");
        assert_eq!(hits[0].source_kind, "raw");
    }

    #[tokio::test]
    async fn signature_mismatch_is_rejected() {
        let conn = setup_db(&["t1"]);
        let a = embedder(4);
        index_transcript(&conn, &a, "t1", "标题", &[seg("内容")], None, None)
            .await
            .unwrap();

        // 换一个同维度但不同模型的 provider —— 只看维度发现不了
        let b: Arc<dyn EmbeddingProvider> = Arc::new(FakeEmbedder {
            dim: 4,
            model: "other",
        });
        let ctx = RagContext {
            db: conn.clone(),
            embedder: b,
            llm: Arc::new(crate::llm::testing::FakeLlm::new("x")),
            top_k: 5,
            min_score: 0.0,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let err = retrieve(&ctx, "问题").await.unwrap_err();
        assert!(err.contains("签名不匹配"), "{err}");
        assert!(err.contains("重建索引"), "{err}");
    }

    #[tokio::test]
    async fn dimension_mismatch_is_rejected_for_legacy_index() {
        let conn = setup_db(&["t1"]);
        let a = embedder(4);
        index_transcript(&conn, &a, "t1", "标题", &[seg("内容")], None, None)
            .await
            .unwrap();
        // 模拟迁移前的老索引：清掉签名，只留维度
        {
            let guard = conn.lock().unwrap();
            store::set_meta(&guard, "signature", "").unwrap();
        }

        let other = embedder(8);
        let ctx = RagContext {
            db: conn.clone(),
            embedder: other,
            llm: Arc::new(crate::llm::testing::FakeLlm::new("x")),
            top_k: 5,
            min_score: 0.0,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let err = retrieve(&ctx, "问题").await.unwrap_err();
        assert!(err.contains("维度不匹配"), "{err}");
        assert!(err.contains("重建索引"), "{err}");
    }

    #[tokio::test]
    async fn network_calls_do_not_hold_the_db_lock() {
        // 向量化与 LLM 调用是远端往返，绝不能把数据库锁一起攥住 ——
        // 否则一次重建索引/问答就会让整个应用的数据库操作卡死。
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let segs = vec![seg("内容")];

        let probe_conn = conn.clone();
        let acquired = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let acquired_probe = acquired.clone();
        let probe = tokio::spawn(async move {
            for _ in 0..200 {
                if let Ok(g) = probe_conn.try_lock() {
                    drop(g);
                    acquired_probe.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                tokio::task::yield_now().await;
            }
        });

        index_transcript(&conn, &e, "t1", "标题", &segs, None, None)
            .await
            .unwrap();
        probe.await.unwrap();

        assert!(
            acquired.load(std::sync::atomic::Ordering::SeqCst) > 0,
            "向量化期间应能拿到数据库锁（说明网络调用没有一直持锁）"
        );
    }

    #[tokio::test]
    async fn indexing_two_transcripts_keeps_both() {
        let conn = setup_db(&["t1", "t2"]);
        let e = embedder(4);

        index_transcript(&conn, &e, "t1", "甲", &[seg("甲的内容")], None, None)
            .await
            .unwrap();
        index_transcript(&conn, &e, "t2", "乙", &[seg("乙的内容")], None, None)
            .await
            .unwrap();

        assert_eq!(
            store::count_chunks(&conn.lock().unwrap()),
            2,
            "两篇文稿的块都必须留下"
        );
    }

    #[tokio::test]
    async fn reindexing_same_transcript_does_not_double() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let segs = vec![seg("第一段"), seg("第二段")];

        let first = index_transcript(&conn, &e, "t1", "甲", &segs, None, None)
            .await
            .unwrap();
        let second = index_transcript(&conn, &e, "t1", "甲", &segs, None, None)
            .await
            .unwrap();

        assert!(first > 0);
        assert_eq!(first, second);
        assert_eq!(
            store::count_chunks(&conn.lock().unwrap()),
            first,
            "重复索引不该累积"
        );
    }

    #[tokio::test]
    async fn final_only_transcript_is_indexed() {
        // 只有定稿、没有任何段落的文稿（例如手写/导入）也要能被检索
        let conn = setup_db(&["t1"]);
        let e = embedder(4);

        let n = index_transcript(
            &conn,
            &e,
            "t1",
            "甲",
            &[],
            Some("## 结论\n项目按期上线。"),
            None,
        )
        .await
        .unwrap();
        assert!(n > 0, "只有定稿的文稿也应写入索引");
        let kinds: Vec<String> = conn
            .lock()
            .unwrap()
            .prepare("SELECT DISTINCT source_kind FROM kb_chunk")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(kinds, vec!["final"]);
    }

    #[tokio::test]
    async fn raw_and_final_are_indexed_separately() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);

        let raw_only = index_transcript(&conn, &e, "t1", "甲", &[seg("原始转写内容")], None, None)
            .await
            .unwrap();
        let with_final = index_transcript(
            &conn,
            &e,
            "t1",
            "甲",
            &[seg("原始转写内容")],
            Some("提炼后的结论"),
            None,
        )
        .await
        .unwrap();

        assert_eq!(with_final, raw_only + 1, "定稿应额外增加块");
        let kinds: Vec<String> = conn
            .lock()
            .unwrap()
            .prepare("SELECT source_kind FROM kb_chunk ORDER BY chunk_idx")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(kinds, vec!["raw", "final"]);
    }

    #[tokio::test]
    async fn remote_asr_without_segments_is_indexed_from_raw_text() {
        // 远端 ASR 常常只返回整段文本，没有段落时间轴
        let conn = setup_db(&["t1"]);
        let e = embedder(4);

        let n = index_transcript(
            &conn,
            &e,
            "t1",
            "甲",
            &[],
            None,
            Some("一整段没有分段的转写文本。"),
        )
        .await
        .unwrap();
        assert!(n > 0, "没有段落时应该用原文兜底切块");
    }

    #[tokio::test]
    async fn index_all_replaces_everything_atomically() {
        let conn = setup_db(&["t1", "t2"]);
        let e = embedder(4);

        let docs = vec![
            DocInput {
                uuid: "t1".into(),
                title: "甲".into(),
                segments: vec![seg("甲的内容")],
                raw_text: None,
                final_text: Some("甲的定稿".into()),
            },
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("乙的内容")],
                raw_text: None,
                final_text: None,
            },
        ];
        store_docs_in_db(&conn, &docs);
        let n = index_all(&conn, &e, &docs).await.unwrap();
        assert_eq!(n, 3, "甲 raw+final，乙 raw");
        assert_eq!(store::count_chunks(&conn.lock().unwrap()), 3);
        assert_eq!(
            store::current_signature(&conn.lock().unwrap()).as_deref(),
            Some(e.signature().as_str())
        );

        // 第二次用更少的内容重建：旧块必须被整体替换，不残留
        let docs = vec![DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: vec![seg("甲的新内容")],
            raw_text: None,
            final_text: None,
        }];
        store_docs_in_db(&conn, &docs);
        let n = index_all(&conn, &e, &docs).await.unwrap();
        assert_eq!(n, 1);
        assert_eq!(store::count_chunks(&conn.lock().unwrap()), 1);
    }

    #[tokio::test]
    async fn index_all_keeps_old_index_when_a_doc_fails() {
        // 第 2 篇向量化失败时，第 1 篇也不能被提前写进去 —— 全有或全无
        struct FlakyEmbedder {
            dim: usize,
        }
        impl EmbeddingProvider for FlakyEmbedder {
            fn embed<'a>(
                &'a self,
                texts: &'a [String],
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<Vec<Vec<f32>>, super::super::embedding::EmbeddingError>,
                        > + Send
                        + 'a,
                >,
            > {
                Box::pin(async move {
                    if texts.iter().any(|t| t.contains("毒")) {
                        return Err(super::super::embedding::EmbeddingError::Plugin(
                            "boom".into(),
                        ));
                    }
                    Ok(texts.iter().map(|_| vec![1.0f32; self.dim]).collect())
                })
            }
            fn model(&self) -> &str {
                "flaky"
            }
            fn dimension(&self) -> usize {
                self.dim
            }
        }

        let conn = setup_db(&["t1", "t2"]);
        let good = embedder(4);
        let docs = vec![DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: vec![seg("原有内容")],
            raw_text: None,
            final_text: None,
        }];
        store_docs_in_db(&conn, &docs);
        index_all(&conn, &good, &docs).await.unwrap();
        let before = store::count_chunks(&conn.lock().unwrap());

        let flaky: Arc<dyn EmbeddingProvider> = Arc::new(FlakyEmbedder { dim: 4 });
        let docs = vec![
            DocInput {
                uuid: "t1".into(),
                title: "甲".into(),
                segments: vec![seg("新内容")],
                raw_text: None,
                final_text: None,
            },
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("有毒的内容")],
                raw_text: None,
                final_text: None,
            },
        ];
        store_docs_in_db(&conn, &docs);
        assert!(index_all(&conn, &flaky, &docs).await.is_err());
        assert_eq!(
            store::count_chunks(&conn.lock().unwrap()),
            before,
            "失败后旧索引必须原样保留"
        );
    }

    /// 检索过滤：每篇最多 N 块 + final 优先 + min_score 阈值
    #[test]
    fn filter_hits_caps_per_transcript_and_prefers_final() {
        // 每篇 3 块（raw, raw, final），限额 2 → final + 高分 raw 留下，低分 raw 丢弃
        let rows: Vec<(i64, f64, String, String, usize, String, String)> = vec![
            // t1: 3 块（分数 0.9 / 0.8 / 0.7，前两块是 final）
            (
                1,
                0.9,
                "t1".into(),
                "甲".into(),
                0,
                "final 高".into(),
                "final".into(),
            ),
            (
                2,
                0.8,
                "t1".into(),
                "甲".into(),
                1,
                "raw 中".into(),
                "raw".into(),
            ),
            (
                3,
                0.7,
                "t1".into(),
                "甲".into(),
                2,
                "raw 低".into(),
                "raw".into(),
            ),
            // t2: 1 块
            (
                4,
                0.6,
                "t2".into(),
                "乙".into(),
                0,
                "final".into(),
                "final".into(),
            ),
        ];
        let hits = filter_hits(&rows, 2, 8);
        assert_eq!(hits.len(), 3, "t1 限 2 块 + t2 1 块");
        // t1 保留的是 final(0.9) 与 raw(0.8)，低分 raw(0.7) 被丢弃
        let t1: Vec<&KbHit> = hits.iter().filter(|h| h.transcript_uuid == "t1").collect();
        assert_eq!(t1.len(), 2);
        assert_eq!(t1[0].source_kind, "final", "组内 final 必须排前");
        assert!((t1[0].score - 0.9).abs() < 1e-9);
        assert_eq!(t1[1].source_kind, "raw");
        assert!((t1[1].score - 0.8).abs() < 1e-9);
        // 全局降序
        assert!(hits[0].score >= hits[1].score);
        assert!(hits[1].score >= hits[2].score);
    }

    /// top_k 硬上限生效：候选 10 篇 × 各 2 块，top_k=5 时只留 5
    #[test]
    fn filter_hits_respects_top_k() {
        let mut rows: Vec<(i64, f64, String, String, usize, String, String)> = Vec::new();
        for i in 0..10 {
            rows.push((
                i as i64,
                1.0 - i as f64 * 0.01,
                format!("t{i}"),
                format!("文{i}"),
                0,
                "x".into(),
                "raw".into(),
            ));
        }
        let hits = filter_hits(&rows, 2, 5);
        assert_eq!(hits.len(), 5, "top_k 是全局硬上限");
        // 高分文稿优先占名额
        assert_eq!(hits[0].transcript_uuid, "t0");
        assert_eq!(hits[4].transcript_uuid, "t4");
    }

    /// 全部低于阈值 → 空结果（由上游 min_score 过滤保证，这里验证空输入）
    #[test]
    fn filter_hits_empty_input_is_empty() {
        let hits = filter_hits(&[], 2, 8);
        assert!(hits.is_empty());
    }

    /// 每篇只有 raw 块时，限额正常生效（final 优先规则退化为纯分数排序）
    #[test]
    fn filter_hits_all_raw_respects_cap() {
        let rows: Vec<(i64, f64, String, String, usize, String, String)> = vec![
            (
                1,
                0.9,
                "t1".into(),
                "甲".into(),
                0,
                "a".into(),
                "raw".into(),
            ),
            (
                2,
                0.85,
                "t1".into(),
                "甲".into(),
                1,
                "b".into(),
                "raw".into(),
            ),
            (
                3,
                0.8,
                "t1".into(),
                "甲".into(),
                2,
                "c".into(),
                "raw".into(),
            ),
        ];
        let hits = filter_hits(&rows, 2, 8);
        assert_eq!(hits.len(), 2, "限额 2，第 3 块丢弃");
        assert!((hits[0].score - 0.9).abs() < 1e-9);
        assert!((hits[1].score - 0.85).abs() < 1e-9);
    }

    /// 增量索引：raw / final 内容哈希写入 kb_doc_state，未变可识别
    #[tokio::test]
    async fn index_transcript_records_doc_state_hashes() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let segs = vec![seg("原始转写内容")];

        index_transcript(&conn, &e, "t1", "甲", &segs, Some("定稿内容"), None)
            .await
            .unwrap();

        // raw 哈希 = 段落拼接内容的 BLAKE3（source_hash 取 segments 非空时的整体）
        let guard = conn.lock().unwrap();
        let (raw_hash, final_hash) = store::get_doc_state(&guard, "t1").unwrap();
        assert!(!raw_hash.is_empty(), "raw 有段落内容，哈希非空");
        assert!(!final_hash.is_empty(), "final 有内容，哈希非空");
        assert_ne!(raw_hash, final_hash, "raw 与 final 哈希不同");

        // 空内容哈希为空串
        let empty = source_hash(None);
        assert!(empty.is_empty());
        let empty2 = source_hash(Some("   "));
        assert!(empty2.is_empty());
    }

    /// 段落非空时 raw 哈希取段落拼接，不受 raw_text 字段影响
    #[tokio::test]
    async fn raw_hash_uses_segments_when_present() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let segs = vec![seg("段落一"), seg("段落二")];

        // raw_text 故意放一个不同的值：段落非空时哈希应基于段落，而非 raw_text
        index_transcript(&conn, &e, "t1", "甲", &segs, None, Some("未使用的整段文本"))
            .await
            .unwrap();

        let doc = DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: segs.clone(),
            raw_text: Some("未使用的整段文本".into()),
            final_text: None,
        };
        let expected = raw_content_hash(&doc);
        let (raw_hash, _) = store::get_doc_state(&conn.lock().unwrap(), "t1").unwrap();
        assert_eq!(raw_hash, expected, "段落非空时哈希基于段落拼接");
    }

    /// 增量索引：内容未变时 get_doc_state 返回的哈希与当前内容一致
    #[tokio::test]
    async fn index_transcript_unchanged_content_is_detectable() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);

        // 第一次索引
        index_transcript(&conn, &e, "t1", "甲", &[seg("内容A")], Some("定稿A"), None)
            .await
            .unwrap();
        let s1 = store::get_doc_state(&conn.lock().unwrap(), "t1").unwrap();

        // 内容不变再索引一次：哈希应当相同（调用方据此跳过重嵌）
        index_transcript(&conn, &e, "t1", "甲", &[seg("内容A")], Some("定稿A"), None)
            .await
            .unwrap();
        let s2 = store::get_doc_state(&conn.lock().unwrap(), "t1").unwrap();
        assert_eq!(s1, s2, "内容未变，文档状态哈希应保持一致");

        // 改了 final：哈希应变化
        index_transcript(&conn, &e, "t1", "甲", &[seg("内容A")], Some("定稿B"), None)
            .await
            .unwrap();
        let s3 = store::get_doc_state(&conn.lock().unwrap(), "t1").unwrap();
        assert_eq!(s3.0, s1.0, "raw 未变");
        assert_ne!(s3.1, s1.1, "final 变了，哈希应不同");
    }

    /// 增量索引：删除文稿后 doc_state 也清掉
    #[tokio::test]
    async fn remove_transcript_clears_doc_state() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        index_transcript(&conn, &e, "t1", "甲", &[seg("内容")], None, None)
            .await
            .unwrap();
        assert!(store::get_doc_state(&conn.lock().unwrap(), "t1").is_some());

        {
            let guard = conn.lock().unwrap();
            store::remove_transcript(&guard, "t1").unwrap();
        }
        // remove_transcript 应连带清掉该文稿的 doc_state
        let guard = conn.lock().unwrap();
        assert_eq!(store::count_chunks(&guard), 0);
        assert!(
            store::get_doc_state(&guard, "t1").is_none(),
            "删除文稿后 doc_state 必须清掉，否则下次增量判断会误判未变"
        );
    }

    /// 增量索引：内容未变的文稿被跳过，变过的重新索引
    #[tokio::test]
    async fn index_incremental_skips_unchanged_docs() {
        let conn = setup_db(&["t1", "t2"]);
        let e = embedder(4);

        let docs = vec![
            DocInput {
                uuid: "t1".into(),
                title: "甲".into(),
                segments: vec![seg("甲的内容")],
                raw_text: None,
                final_text: Some("甲的定稿".into()),
            },
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("乙的内容")],
                raw_text: None,
                final_text: None,
            },
        ];

        store_docs_in_db(&conn, &docs);
        // 第一次全量
        index_all(&conn, &e, &docs).await.unwrap();
        let before = store::count_chunks(&conn.lock().unwrap());

        // 内容完全不变 → 全部跳过
        let (reindexed, skipped, total) = index_incremental(&conn, &e, &docs).await.unwrap();
        assert_eq!(reindexed, 0, "内容未变不应重嵌");
        assert_eq!(skipped, 2, "两篇都应被跳过");
        assert_eq!(total, before, "跳过后块总数不变");

        // 只改 t2 的 final：t1 跳过，t2 重嵌
        let docs2 = vec![
            docs[0].clone(),
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("乙的内容")],
                raw_text: None,
                final_text: Some("乙的新定稿".into()),
            },
        ];
        store_docs_in_db(&conn, &docs2);
        let (reindexed2, skipped2, _) = index_incremental(&conn, &e, &docs2).await.unwrap();
        assert_eq!(reindexed2, 1, "只有 t2 重嵌");
        assert_eq!(skipped2, 1, "t1 被跳过");
    }

    /// 增量索引：新增文稿（从未索引过）会被正常索引
    #[tokio::test]
    async fn index_incremental_indexes_new_docs() {
        let conn = setup_db(&["t1", "t2", "t3"]);
        let e = embedder(4);

        // 先只索引 t1
        let docs = vec![DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: vec![seg("甲的内容")],
            raw_text: None,
            final_text: None,
        }];
        store_docs_in_db(&conn, &docs);
        index_incremental(&conn, &e, &docs).await.unwrap();

        // 再索引 t1 + t2 + t3：t1 跳过，t2/t3 首次索引
        let docs = vec![
            docs[0].clone(),
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("乙的内容")],
                raw_text: None,
                final_text: None,
            },
            DocInput {
                uuid: "t3".into(),
                title: "丙".into(),
                segments: vec![seg("丙的内容")],
                raw_text: None,
                final_text: None,
            },
        ];
        store_docs_in_db(&conn, &docs);
        let (reindexed, skipped, _) = index_incremental(&conn, &e, &docs).await.unwrap();
        assert_eq!(reindexed, 2, "t2 与 t3 首次索引");
        assert_eq!(skipped, 1, "t1 未变被跳过");
    }

    #[tokio::test]
    async fn index_incremental_cleans_removed_docs_but_single_sync_does_not() {
        let conn = setup_db(&["t1", "t2"]);
        let e = embedder(4);
        let docs = vec![
            DocInput {
                uuid: "t1".into(),
                title: "甲".into(),
                segments: vec![seg("甲的内容")],
                raw_text: None,
                final_text: None,
            },
            DocInput {
                uuid: "t2".into(),
                title: "乙".into(),
                segments: vec![seg("乙的内容")],
                raw_text: None,
                final_text: None,
            },
        ];
        store_docs_in_db(&conn, &docs);
        index_incremental(&conn, &e, &docs).await.unwrap();
        assert!(store::count_chunks(&conn.lock().unwrap()) >= 2);

        // 单篇同步（只传 t2）不能把 t1 当成已删除而清掉
        let only_t2 = vec![docs[1].clone()];
        index_incremental_single(&conn, &e, &only_t2).await.unwrap();
        {
            let guard = conn.lock().unwrap();
            let t1_chunks: i64 = guard
                .query_row(
                    "SELECT COUNT(*) FROM kb_chunk WHERE transcript_uuid = 't1'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(t1_chunks > 0, "单篇同步不应清理其它文稿");
        }

        // 全量增量不再包含 t1（被删除/清空/忽略）→ 旧块与状态都应清理
        let (_, skipped, total) = index_incremental(&conn, &e, &only_t2).await.unwrap();
        assert_eq!(skipped, 1);
        let guard = conn.lock().unwrap();
        let t1_chunks: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM kb_chunk WHERE transcript_uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(t1_chunks, 0, "已移除文稿的旧块必须清理");
        assert!(store::get_doc_state(&guard, "t1").is_none());
        assert!(store::get_doc_state(&guard, "t2").is_some());
        let t2_chunks: i64 = guard
            .query_row(
                "SELECT COUNT(*) FROM kb_chunk WHERE transcript_uuid = 't2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(total as i64, t2_chunks);
    }

    #[tokio::test]
    async fn index_incremental_rejects_stale_snapshot_after_concurrent_edit() {
        struct GatedEmbedder {
            dim: usize,
            started: Arc<tokio::sync::Notify>,
            release: Arc<tokio::sync::Notify>,
        }
        impl EmbeddingProvider for GatedEmbedder {
            fn embed<'a>(
                &'a self,
                texts: &'a [String],
            ) -> std::pin::Pin<
                Box<
                    dyn std::future::Future<
                            Output = Result<Vec<Vec<f32>>, super::super::embedding::EmbeddingError>,
                        > + Send
                        + 'a,
                >,
            > {
                let started = self.started.clone();
                let release = self.release.clone();
                let dim = self.dim;
                let n = texts.len();
                Box::pin(async move {
                    started.notify_one();
                    release.notified().await;
                    Ok((0..n).map(|_| vec![1.0f32; dim]).collect())
                })
            }
            fn model(&self) -> &str {
                "gated"
            }
            fn dimension(&self) -> usize {
                self.dim
            }
        }

        let conn = setup_db(&["t1"]);
        let started = Arc::new(tokio::sync::Notify::new());
        let release = Arc::new(tokio::sync::Notify::new());
        let gated: Arc<dyn EmbeddingProvider> = Arc::new(GatedEmbedder {
            dim: 4,
            started: started.clone(),
            release: release.clone(),
        });
        let v1 = DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: vec![seg("版本一的内容")],
            raw_text: None,
            final_text: None,
        };
        let v2 = DocInput {
            uuid: "t1".into(),
            title: "甲".into(),
            segments: vec![seg("版本二的新内容")],
            raw_text: None,
            final_text: None,
        };
        store_doc_in_db(&conn, &v1);

        let conn_task = conn.clone();
        let embedder_task = gated.clone();
        let snapshot = v1.clone();
        let handle = tokio::spawn(async move {
            index_incremental(&conn_task, &embedder_task, &[snapshot]).await
        });
        started.notified().await;
        // 嵌入尚未完成时用户保存了新内容
        store_doc_in_db(&conn, &v2);
        release.notify_one();
        let res = handle.await.unwrap();
        let err = res.expect_err("内容在嵌入期间更新，过期快照必须被拒绝");
        assert!(err.contains("已更新"), "{err}");
        assert_eq!(
            store::count_chunks(&conn.lock().unwrap()),
            0,
            "过期快照的块不能写入索引"
        );

        // 用新快照重试成功，索引里只有新内容
        let (reindexed, _, n) = index_incremental(&conn, &embedder(4), &[v2]).await.unwrap();
        assert_eq!(reindexed, 1);
        assert!(n > 0);
        let text: String = conn
            .lock()
            .unwrap()
            .query_row(
                "SELECT group_concat(text, '') FROM kb_chunk WHERE transcript_uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(text.contains("版本二"), "{text}");
    }

    #[tokio::test]
    async fn no_index_reports_no_evidence_without_calling_llm() {
        let conn = setup_db(&["t1"]);
        let fake = Arc::new(crate::llm::testing::FakeLlm::new("不应被调用"));
        let llm: Arc<dyn crate::llm::LlmProvider> = fake.clone();
        let ctx = RagContext {
            db: conn.clone(),
            embedder: embedder(4),
            llm,
            top_k: 5,
            min_score: 0.25,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let ans = answer(&ctx, "中国网信网是什么机构").await.unwrap();
        assert!(ans.empty, "兼容字段 empty 在无证据时为真");
        assert_eq!(ans.status, RagStatus::NoEvidence);
        assert_eq!(ans.evidence, RagEvidence::None);
        assert!(ans.sources.is_empty());
        assert!(fake.prompts().is_empty(), "无证据时不该调用 LLM");
    }

    #[tokio::test]
    async fn weak_vector_candidates_are_answered_with_shared_contract() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        index_transcript(
            &conn,
            &e,
            "t1",
            "测试文稿",
            &[seg("项目计划周四发布")],
            None,
            None,
        )
        .await
        .unwrap();
        let fake = Arc::new(crate::llm::testing::FakeLlm::new("项目计划周四发布 [1]"));
        let llm: Arc<dyn crate::llm::LlmProvider> = fake.clone();
        let ctx = RagContext {
            db: conn.clone(),
            embedder: e.clone(),
            llm,
            top_k: 5,
            // 故意让所有向量分数都低于阈值（FakeEmbedder 的分数约为 1）
            min_score: 2.0,
            max_chunks_per_transcript: 2,
            system_prompt: Some("CUSTOM-STYLE-ONLY".into()),
            user_prompt: None,
            template_id: None,
        };
        let question = "unrelated latin question";
        let retrieval = retrieve_with_evidence(&ctx, question).await.unwrap();
        assert_eq!(retrieval.evidence, RagEvidence::Weak);
        assert!(!retrieval.hits.is_empty(), "低分向量候选不能直接丢弃");
        assert!(retrieval.hits.iter().all(|h| h.retrieval == "vector"));

        let ans = answer(&ctx, question).await.unwrap();
        assert_eq!(ans.status, RagStatus::WeakEvidence);
        assert_eq!(ans.evidence, RagEvidence::Weak);
        assert!(!ans.empty);
        assert_eq!(ans.answer, "项目计划周四发布 [1]");
        assert_eq!(ans.sources.len(), 1);
        assert_eq!(ans.sources[0].retrieval, "vector");
        let prompts = fake.prompts();
        assert_eq!(prompts.len(), 1);
        assert!(
            prompts[0].contains(crate::llm::prompt::KB_ANSWER_CONTRACT),
            "自定义模板也必须收到宿主统一的证据契约"
        );
        assert!(prompts[0].contains(crate::llm::prompt::KB_EVIDENCE_WEAK_NOTE));
        assert!(prompts[0].contains("CUSTOM-STYLE-ONLY"), "模板风格仍应保留");
    }

    #[tokio::test]
    async fn weak_evidence_uses_relaxed_keyword_fallback_and_marks_sources() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        let body = "中国网信网是国家互联网信息办公室主办的官方网站";
        index_transcript(&conn, &e, "t1", "中国网信网", &[seg(body)], None, None)
            .await
            .unwrap();
        {
            let db = conn.lock().unwrap();
            let id: i64 = db
                .query_row("SELECT id FROM transcript WHERE uuid = 't1'", [], |r| {
                    r.get(0)
                })
                .unwrap();
            crate::search::Searcher::new(&db)
                .index_transcript(id, "中国网信网", body)
                .unwrap();
        }
        let question = "中国网信网是什么机构";
        {
            let db = conn.lock().unwrap();
            let searcher = crate::search::Searcher::new(&db);
            assert!(
                searcher.search(question, 10).unwrap().is_empty(),
                "测试前提：严格 AND 检索会漏掉这个问句"
            );
            assert!(!searcher.search_relaxed(question, 10).unwrap().is_empty());
        }

        let fake = Arc::new(crate::llm::testing::FakeLlm::new(
            "中国网信网是国家互联网信息办公室主办的官方网站 [1]",
        ));
        let llm: Arc<dyn crate::llm::LlmProvider> = fake.clone();
        let ctx = RagContext {
            db: conn.clone(),
            embedder: e.clone(),
            llm,
            top_k: 5,
            min_score: 2.0,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let retrieval = retrieve_with_evidence(&ctx, question).await.unwrap();
        assert_eq!(retrieval.evidence, RagEvidence::Weak);
        let keyword: Vec<&KbHit> = retrieval
            .hits
            .iter()
            .filter(|h| h.retrieval == "keyword")
            .collect();
        assert!(!keyword.is_empty(), "弱向量之外应有全文关键词补召回");
        assert!(keyword.iter().any(|h| h.text.contains("中国网信网")));
        assert!(
            keyword.iter().all(|h| h.score == 0.0),
            "关键词块不伪造余弦分数"
        );

        let ans = answer(&ctx, question).await.unwrap();
        assert_eq!(ans.status, RagStatus::WeakEvidence);
        assert_eq!(ans.evidence, RagEvidence::Weak);
        assert!(!ans.empty);
        assert!(
            ans.sources.iter().any(|s| s.retrieval == "keyword"),
            "弱证据来源应标出关键词补召回"
        );
        let prompts = fake.prompts();
        assert_eq!(prompts.len(), 1);
        assert!(prompts[0].contains(crate::llm::prompt::KB_EVIDENCE_WEAK_NOTE));
        assert!(prompts[0].contains(crate::llm::prompt::BUILTIN_KB_SYSTEM));
    }

    #[tokio::test]
    async fn empty_model_reply_is_not_reported_as_answered() {
        let conn = setup_db(&["t1"]);
        let e = embedder(4);
        index_transcript(
            &conn,
            &e,
            "t1",
            "测试文稿",
            &[seg("沙箱环境部署的方案讨论")],
            None,
            None,
        )
        .await
        .unwrap();
        let fake = Arc::new(crate::llm::testing::FakeLlm::new("   "));
        let llm: Arc<dyn crate::llm::LlmProvider> = fake.clone();
        let ctx = RagContext {
            db: conn.clone(),
            embedder: e.clone(),
            llm,
            top_k: 5,
            min_score: 0.0,
            max_chunks_per_transcript: 2,
            system_prompt: None,
            user_prompt: None,
            template_id: None,
        };
        let ans = answer(&ctx, "沙箱环境部署").await.unwrap();
        assert_eq!(ans.evidence, RagEvidence::Strong);
        assert_eq!(ans.status, RagStatus::EmptyAnswer);
        assert_eq!(ans.answer, "   ");
        assert!(!ans.empty, "这不是检索无证据，而是模型空答复");
        assert!(!ans.sources.is_empty());
        let prompts = fake.prompts();
        assert_eq!(prompts.len(), 1);
        assert!(prompts[0].contains(crate::llm::prompt::KB_EVIDENCE_STRONG_NOTE));
    }

    #[test]
    fn kb_prompt_renders_spaced_placeholders_without_rescanning_context() {
        let out = render_kb_prompt(
            "{{ context }}\n问题：{{ question }}",
            "证据里出现 {{question}} 与 {{context}}",
            "预算多少？",
        );
        assert_eq!(
            out,
            "证据里出现 {{question}} 与 {{context}}\n问题：预算多少？"
        );
    }

    fn weak_hit(uuid: &str, chunk_idx: usize, score: f64, retrieval: &str) -> KbHit {
        KbHit {
            transcript_uuid: uuid.to_string(),
            title: uuid.to_string(),
            text: format!("{uuid}-{chunk_idx}"),
            score,
            chunk_idx,
            source_kind: "raw".to_string(),
            retrieval: retrieval.to_string(),
        }
    }

    #[test]
    fn merge_weak_hits_interleaves_scores_and_caps_per_transcript() {
        let keyword = vec![
            weak_hit("a", 0, 0.0, "keyword"),
            weak_hit("b", 0, 0.0, "keyword"),
        ];
        let vector = vec![
            weak_hit("a", 1, 0.8, "vector"),
            weak_hit("a", 2, 0.7, "vector"),
            weak_hit("c", 0, 0.6, "vector"),
        ];
        let merged = merge_weak_hits(keyword, vector, 2, 10);
        let keys: Vec<(&str, usize)> = merged
            .iter()
            .map(|h| (h.transcript_uuid.as_str(), h.chunk_idx))
            .collect();
        // 高分的向量弱候选先于 0 分关键词进入；a 文稿两条链路合计封顶 2 块，
        // 关键词 a0 被上限拦下，不会把 a 的向量候选或 b 的位置挤掉。
        assert_eq!(keys, vec![("a", 1), ("a", 2), ("c", 0), ("b", 0)]);
        assert_eq!(
            merged.iter().filter(|h| h.transcript_uuid == "a").count(),
            2
        );
    }

    #[test]
    fn merge_weak_hits_keeps_keyword_label_for_same_chunk() {
        let keyword = vec![weak_hit("a", 0, 0.0, "keyword")];
        let vector = vec![weak_hit("a", 0, 0.9, "vector")];
        let merged = merge_weak_hits(keyword, vector, 2, 5);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].retrieval, "keyword");
    }
}
