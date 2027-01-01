//! VoiceDrawer · 声屉 —— 自动整理流水线（PRD §3.7.2 Map-Reduce）
//!
//! ```text
//! 判定：ASR 文本 token 估算 ≤ 阈值(默认 24k)？
//!  ├─ 是 → 单次调用（快速路径）
//!  └─ 否 → Map-Reduce：
//!          ① 按段落边界切块（目标 8k token，重叠 1k）
//!          ② 并发逐块提炼（要点 / 议题 / 待办 / 关键决策）
//!          ③ 合并块结果 → 去重
//!          ④ 全局总结（结论 / 总体待办 / 主题与时间线）
//! ```
//!
//! 关键行为：
//! - 切块优先按 `AsrSegment` 的段落边界，**不腰斩句子**
//! - 单块失败不阻断整体，该块标注「（本段整理失败）」继续
//! - 输出为 Markdown

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::stream::{self, StreamExt};

use crate::types::{AsrSegment, LlmMessage};

use super::{LlmError, LlmProvider, estimate_tokens};

/// 默认的 Map 阈值（token）：不超过则走单次快路径
pub const DEFAULT_MAP_THRESHOLD_TOKENS: usize = 24_000;
/// Map 阶段单块目标 token
pub const DEFAULT_CHUNK_TOKENS: usize = 8_000;
/// Map 阶段块间重叠 token
pub const DEFAULT_OVERLAP_TOKENS: usize = 1_000;
/// Map 阶段并发上限
pub const DEFAULT_MAP_CONCURRENCY: usize = 4;
/// 单块整理失败时的占位标记
pub const CHUNK_FAILED_MARK: &str = "（本段整理失败）";

/// 快速路径与全局总结使用的系统提示
const SYSTEM_PROMPT: &str =
    "你是专业的会议记录整理助手。请只输出 Markdown，不要输出任何解释性前言或客套话。";
/// Map 阶段（单块提炼）的系统提示
const CHUNK_SYSTEM_PROMPT: &str = "你是专业的会议记录整理助手，负责从一段会议转写中提炼结构化要点。只输出 Markdown，不要编造转写中没有出现的内容。";
/// Reduce 阶段（全局总结）的系统提示
const GLOBAL_SYSTEM_PROMPT: &str = "你是专业的会议记录整理助手，负责把多个片段的要点合并为一份完整的 Markdown 会议纪要。只输出 Markdown，不要编造要点中没有出现的内容。";

/// Map 阶段分片结果的跨重试缓存。
///
/// 队列重试失败的 LLM 任务时会重新执行整个 `run_llm`、新建 `Summarizer`。
/// 若不做缓存，已经成功的 Map 分片会被重复调用（长文即重复计费与耗时）。
/// 只缓存**成功且非空**的分片；失败分片不写缓存，下次重试还会再调用。
/// 键 = 作用域（录音/输入版本/模型/参数，由调用方构造）+ Map 系统提示词 + 分片 prompt
/// 的 BLAKE3 指纹；输入、语言、提示词、模型任一变化都不会命中旧结果。
/// 作用域前缀里含录音 uuid，成功后由调用方 `clear_scope` 清理，避免手动重跑时复用。
#[derive(Default)]
pub struct ChunkCache {
    entries: Mutex<HashMap<String, ChunkCacheEntry>>,
}

/// 单条分片缓存：记录写入时间与最近命中时间。
struct ChunkCacheEntry {
    value: String,
    created_at: Instant,
    last_used: Instant,
}

/// 全局容量上限（条目数）：防止失败/删除录音的条目无限累积。
const CHUNK_CACHE_MAX_ENTRIES: usize = 4096;
/// 条目存活时间：超过后即使没被删除也不再复用，避免进程长寿时一直占内存。
const CHUNK_CACHE_TTL: Duration = Duration::from_secs(30 * 60);

impl ChunkCache {
    pub fn new() -> Self {
        Self::default()
    }

    fn get(&self, key: &str) -> Option<String> {
        let mut entries = self.entries.lock().ok()?;
        let now = Instant::now();
        let entry = entries.get_mut(key)?;
        if now.saturating_duration_since(entry.created_at) > CHUNK_CACHE_TTL {
            entries.remove(key);
            return None;
        }
        entry.last_used = now;
        Some(entry.value.clone())
    }

    fn put(&self, key: String, value: String) {
        if let Ok(mut entries) = self.entries.lock() {
            let now = Instant::now();
            prune_expired_chunk_entries(&mut entries, now);
            if !entries.contains_key(&key) && entries.len() >= CHUNK_CACHE_MAX_ENTRIES {
                if let Some(oldest) = entries
                    .iter()
                    .min_by_key(|(_, entry)| entry.last_used)
                    .map(|(k, _)| k.clone())
                {
                    entries.remove(&oldest);
                }
            }
            entries.insert(
                key,
                ChunkCacheEntry {
                    value,
                    created_at: now,
                    last_used: now,
                },
            );
        }
    }

    /// 清掉以 `prefix` 开头的条目。
    pub fn clear_scope(&self, prefix: &str) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.retain(|k, _| !k.starts_with(prefix));
        }
    }

    /// 删除某录音的全部缓存（录音被删除 / 回收时调用，防止脏条目留到进程退出）。
    pub fn clear_recording(&self, recording_uuid: &str) -> usize {
        let recording_prefix = format!("{recording_uuid}\u{1f}");
        if let Ok(mut entries) = self.entries.lock() {
            let before = entries.len();
            entries.retain(|k, _| !k.starts_with(&recording_prefix));
            return before.saturating_sub(entries.len());
        }
        0
    }

    /// 新一轮开始时丢掉同录音下其它作用域的旧条目，只保留当前作用域（防止无限累积）。
    pub fn retain_current_scope(&self, recording_uuid: &str, current_scope: &str) {
        let recording_prefix = format!("{recording_uuid}\u{1f}");
        if let Ok(mut entries) = self.entries.lock() {
            entries
                .retain(|k, _| !k.starts_with(&recording_prefix) || k.starts_with(current_scope));
            let now = Instant::now();
            prune_expired_chunk_entries(&mut entries, now);
            evict_oldest_chunk_entries(&mut entries, CHUNK_CACHE_MAX_ENTRIES);
        }
    }
}

fn prune_expired_chunk_entries(entries: &mut HashMap<String, ChunkCacheEntry>, now: Instant) {
    entries.retain(|_, entry| now.saturating_duration_since(entry.created_at) <= CHUNK_CACHE_TTL);
}

fn evict_oldest_chunk_entries(entries: &mut HashMap<String, ChunkCacheEntry>, max: usize) {
    while entries.len() > max {
        let Some(oldest) = entries
            .iter()
            .min_by_key(|(_, entry)| entry.last_used)
            .map(|(k, _)| k.clone())
        else {
            break;
        };
        entries.remove(&oldest);
    }
}

/// 缓存键：作用域 + Map 系统提示词 + 分片 prompt 的 BLAKE3 指纹。
fn chunk_cache_key(scope: &str, map_system: &str, prompt: &str) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(scope.as_bytes());
    hasher.update(b"\0");
    hasher.update(map_system.as_bytes());
    hasher.update(b"\0");
    hasher.update(prompt.as_bytes());
    format!("{scope}\u{1f}{}", hasher.finalize().to_hex())
}

/// 文稿整理器。
pub struct Summarizer {
    provider: Arc<dyn LlmProvider>,
    template: String,
    /// 快速路径的系统提示词
    system_prompt: String,
    /// Map 阶段（单块提炼）的系统提示词
    map_system_prompt: String,
    /// Reduce 阶段（全局合并）的系统提示词
    global_system_prompt: String,
    map_threshold_tokens: usize,
    chunk_tokens: usize,
    overlap_tokens: usize,
    concurrency: usize,
    /// 跨重试复用 Map 分片结果的缓存（None = 不缓存）
    chunk_cache: Option<Arc<ChunkCache>>,
    /// 缓存作用域（应包含录音/输入版本/模型等，由调用方提供）
    chunk_cache_scope: String,
}

impl Summarizer {
    /// 构造整理器。
    ///
    /// - `provider`：LLM 提供者
    /// - `template`：提示模板，支持 `{{transcript}}` 与 `{{language}}` 占位符
    ///
    /// 三段系统提示词默认取内置常量，用 [`Self::with_system_prompts`] 覆盖。
    pub fn new(provider: Arc<dyn LlmProvider>, template: impl Into<String>) -> Self {
        Self {
            provider,
            template: template.into(),
            system_prompt: SYSTEM_PROMPT.to_string(),
            map_system_prompt: CHUNK_SYSTEM_PROMPT.to_string(),
            global_system_prompt: GLOBAL_SYSTEM_PROMPT.to_string(),
            map_threshold_tokens: DEFAULT_MAP_THRESHOLD_TOKENS,
            chunk_tokens: DEFAULT_CHUNK_TOKENS,
            overlap_tokens: DEFAULT_OVERLAP_TOKENS,
            concurrency: DEFAULT_MAP_CONCURRENCY,
            chunk_cache: None,
            chunk_cache_scope: String::new(),
        }
    }

    /// 覆盖三段系统提示词（来自提示词模板，用户可编辑）。
    pub fn with_system_prompts(
        mut self,
        system: impl Into<String>,
        map_system: impl Into<String>,
        reduce_system: impl Into<String>,
    ) -> Self {
        self.system_prompt = system.into();
        self.map_system_prompt = map_system.into();
        self.global_system_prompt = reduce_system.into();
        self
    }

    /// 覆盖 Map 阈值（token）。
    pub fn with_map_threshold(mut self, tokens: usize) -> Self {
        self.map_threshold_tokens = tokens;
        self
    }

    /// 覆盖切块参数（单块目标 token、块间重叠 token）。
    pub fn with_chunking(mut self, chunk_tokens: usize, overlap_tokens: usize) -> Self {
        self.chunk_tokens = chunk_tokens.max(1);
        self.overlap_tokens = overlap_tokens;
        self
    }

    /// 覆盖 Map 阶段并发上限。
    pub fn with_concurrency(mut self, concurrency: usize) -> Self {
        self.concurrency = concurrency.max(1);
        self
    }

    /// 启用跨重试的 Map 分片缓存。`scope` 必须能唯一代表「同一输入 + 同一模型/参数」，
    /// 例如录音 uuid + 输入哈希 + 模型名（作用域变化时不会命中旧缓存）。
    pub fn with_chunk_cache(mut self, cache: Arc<ChunkCache>, scope: impl Into<String>) -> Self {
        self.chunk_cache = Some(cache);
        self.chunk_cache_scope = scope.into();
        self
    }

    /// 整理转写文本，产出 Markdown 文稿。
    ///
    /// - `transcript`：完整转写文本
    /// - `segments`：带时间戳的段落；为空时按纯文本切块
    /// - `language`：输出语言（如 `zh` / `en`）
    pub async fn summarize(
        &self,
        transcript: &str,
        segments: &[AsrSegment],
        language: &str,
    ) -> Result<String, LlmError> {
        let total = estimate_tokens(transcript);
        if total <= self.map_threshold_tokens {
            return self.fast_path(transcript, language).await;
        }
        self.map_reduce(transcript, segments, language).await
    }

    /// 单次快路径：模板拼好 prompt，调一次 LLM。
    async fn fast_path(&self, transcript: &str, language: &str) -> Result<String, LlmError> {
        let prompt = render_template(&self.template, transcript, language);
        let messages = vec![
            LlmMessage::system(&self.system_prompt),
            LlmMessage::user(prompt),
        ];
        let result = self.provider.chat(&messages, None, None).await?;
        Ok(result.content)
    }

    /// Map-Reduce 路径：切块 → 并发提炼 → 合并去重 → 全局总结。
    async fn map_reduce(
        &self,
        transcript: &str,
        segments: &[AsrSegment],
        language: &str,
    ) -> Result<String, LlmError> {
        let chunks = build_chunks(segments, transcript, self.chunk_tokens, self.overlap_tokens);
        if chunks.is_empty() {
            // 没有可切分的内容，退回单次调用
            return self.fast_path(transcript, language).await;
        }
        let chunk_count = chunks.len();

        // ② 并发逐块提炼（单块失败只标记，不阻断整体）
        let provider = Arc::clone(&self.provider);
        // 系统提示词要进闭包，先取出来再逐块克隆
        let map_system = self.map_system_prompt.clone();
        let chunk_cache = self.chunk_cache.clone();
        let cache_scope = self.chunk_cache_scope.clone();
        let results: Vec<(usize, String, bool, Option<LlmError>)> =
            stream::iter(chunks.into_iter().map(|chunk| {
                let provider = Arc::clone(&provider);
                let map_system = map_system.clone();
                let chunk_cache = chunk_cache.clone();
                let cache_scope = cache_scope.clone();
                async move {
                    // 上次尝试中已成功的分片直接命中缓存，不再重复调 LLM。
                    // 失败标记和空响应不写缓存，下次重试仍会真实调用。
                    let prompt = build_chunk_prompt(&chunk, language);
                    let cache_key = chunk_cache_key(&cache_scope, &map_system, &prompt);
                    if let Some(hit) = chunk_cache.as_ref().and_then(|c| c.get(&cache_key)) {
                        return (chunk.index, hit, false, None);
                    }
                    match map_chunk(provider.as_ref(), &chunk, language, &map_system).await {
                        Ok(t) => {
                            if let Some(c) = chunk_cache.as_ref() {
                                if !t.trim().is_empty() {
                                    c.put(cache_key, t.clone());
                                }
                            }
                            (chunk.index, t, false, None)
                        }
                        Err(e) => {
                            eprintln!(
                                "[VoiceDrawer] summarize chunk {} failed: {e}",
                                chunk.index + 1
                            );
                            (chunk.index, CHUNK_FAILED_MARK.to_string(), true, Some(e))
                        }
                    }
                }
            }))
            .buffer_unordered(self.concurrency)
            .collect()
            .await;

        let mut ordered = results;
        ordered.sort_by_key(|(idx, _, _, _)| *idx);

        // 确定性错误（鉴权失败、客户端拒绝等）即使只命中部分分片也必须暴露，
        // 不能带着「本段整理失败」标记假装整体成功，把真实原因藏起来。
        if let Some(err) = ordered
            .iter()
            .filter_map(|(_, _, _, e)| e.as_ref())
            .find(|e| !e.is_retryable())
        {
            return Err(err.clone());
        }

        let failed_indices: Vec<usize> = ordered
            .iter()
            .filter(|(_, _, failed, _)| *failed)
            .map(|(idx, _, _, _)| idx + 1)
            .collect();
        if !failed_indices.is_empty() {
            // 走到这里的失败都已是可重试错误（非可重试上面已直接返回）。
            // 不能带着失败标记静默成功：否则失败分片永远不会被再次请求，
            // 用户拿到的是一份缺段却看起来正常的整理稿。返回带原始分类的
            // 错误让队列重试；已成功的分片在 ChunkCache 中，重试只补失败块。
            let detail = ordered
                .iter()
                .filter_map(|(_, _, _, e)| e.as_ref())
                .next()
                .cloned();
            let message = if failed_indices.len() >= chunk_count {
                match &detail {
                    Some(e) => format!("全部 {chunk_count} 个文本块整理失败，未生成整理稿：{e}"),
                    None => format!("全部 {chunk_count} 个文本块整理失败，未生成整理稿"),
                }
            } else {
                let idxs = failed_indices
                    .iter()
                    .map(|i| i.to_string())
                    .collect::<Vec<_>>()
                    .join("、");
                match &detail {
                    Some(e) => format!(
                        "部分文本块整理失败（第 {idxs} 段，共 {chunk_count} 块），未生成整理稿：{e}"
                    ),
                    None => format!(
                        "部分文本块整理失败（第 {idxs} 段，共 {chunk_count} 块），未生成整理稿"
                    ),
                }
            };
            return Err(match detail {
                Some(e) => e.with_message(message),
                None => LlmError::InvalidResponse(message),
            });
        }

        // ③ 合并 + 去重
        let merged = merge_dedup(ordered.iter().map(|(_, t, _, _)| t.as_str()));

        // ④ 全局总结：最终成品必须遵循用户选择的整理模板正文。
        // Map 阶段只负责按模板的 map_system_prompt 提炼分片要点（中间产物），
        // Reduce 阶段把合并后的要点作为 {{transcript}} 代入模板正文渲染，
        // 因此模板里的小节标题、格式与约束在长文稿上同样生效。
        let prompt = build_global_prompt(&self.template, &merged, language, chunk_count);
        let messages = vec![
            LlmMessage::system(&self.global_system_prompt),
            LlmMessage::user(prompt),
        ];
        match self.provider.chat(&messages, None, None).await {
            Ok(result) if !result.content.trim().is_empty() => Ok(result.content),
            // 全局总结调用失败或返回空：把错误交还给调用方（可重试），
            // 而不是用只有片段的 merged 假装「整理成功」。
            Ok(_) => Err(LlmError::InvalidResponse(
                "全局整理返回空内容，未生成整理稿".to_string(),
            )),
            Err(e) => Err(e),
        }
    }
}

/// Map 阶段的一个文本块。
#[derive(Debug, Clone)]
pub struct Chunk {
    /// 块序号（从 0 开始）
    pub index: usize,
    /// 块起始毫秒
    pub start_ms: i64,
    /// 块结束毫秒
    pub end_ms: i64,
    /// 块内文本
    pub text: String,
}

/// 切块的最小单位。
struct Unit {
    text: String,
    start_ms: i64,
    end_ms: i64,
}

/// 按段落边界把转写内容切成若干块。
///
/// 优先使用 `segments` 的边界（不腰斩句子）；没有分段时按行切分纯文本。
pub fn build_chunks(
    segments: &[AsrSegment],
    transcript: &str,
    target_tokens: usize,
    overlap_tokens: usize,
) -> Vec<Chunk> {
    let units: Vec<Unit> = if !segments.is_empty() {
        segments
            .iter()
            .filter(|s| !s.text.trim().is_empty())
            .map(|s| Unit {
                text: s.text.trim().to_string(),
                start_ms: s.start_ms,
                end_ms: s.end_ms,
            })
            .collect()
    } else {
        transcript
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| Unit {
                text: l.to_string(),
                start_ms: 0,
                end_ms: 0,
            })
            .collect()
    };

    chunk_units(&units, target_tokens, overlap_tokens)
}

/// 贪心切块：累积到目标 token 即收口，并回退一段作为下一块的重叠。
///
/// 单个超长段落（超过目标预算）单独成块，既不与前后块拼接，也不进入重叠
/// 回退集合——否则它会跟着每个后续块反复出现，造成 token 二次方增长。
fn chunk_units(units: &[Unit], target_tokens: usize, overlap_tokens: usize) -> Vec<Chunk> {
    let target = target_tokens.max(1);
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut current: Vec<&Unit> = Vec::new();
    let mut tokens = 0usize;

    for unit in units {
        let unit_tokens = estimate_tokens(&unit.text);
        if unit_tokens > target {
            // 先收口已经攒下的正常块，再把超长段单独输出，下一块从空状态重建。
            if !current.is_empty() {
                chunks.push(make_chunk(chunks.len(), &current));
                current.clear();
                tokens = 0;
            }
            chunks.push(make_chunk(chunks.len(), &[unit]));
            continue;
        }
        if !current.is_empty() && tokens + unit_tokens > target {
            chunks.push(make_chunk(chunks.len(), &current));

            // 回退：保留尾部若干单位作为下一块的重叠，且总 token 不超过
            // 重叠预算；同时给本块新加的单位留出空间，避免重叠把块撑超目标。
            let overlap_budget = overlap_tokens.min(target.saturating_sub(unit_tokens));
            let mut back: Vec<&Unit> = Vec::new();
            let mut back_tokens = 0usize;
            while back_tokens < overlap_budget {
                let Some(last) = current.last() else {
                    break;
                };
                let last_tokens = estimate_tokens(&last.text);
                if back_tokens + last_tokens > overlap_budget {
                    break;
                }
                let Some(popped) = current.pop() else {
                    break;
                };
                back_tokens += last_tokens;
                back.push(popped);
            }
            back.reverse();
            current = back;
            tokens = back_tokens;
        }
        current.push(unit);
        tokens += unit_tokens;
    }

    if !current.is_empty() {
        chunks.push(make_chunk(chunks.len(), &current));
    }
    chunks
}

/// 由一组单位构造块。
fn make_chunk(index: usize, units: &[&Unit]) -> Chunk {
    let text = units
        .iter()
        .map(|u| u.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let start_ms = units.first().map(|u| u.start_ms).unwrap_or(0);
    let end_ms = units.last().map(|u| u.end_ms).unwrap_or(0);
    Chunk {
        index,
        start_ms,
        end_ms,
        text,
    }
}

/// Map 阶段：对单个块调用 LLM 提炼要点。
///
/// `system_prompt` 由调用方传入（来自用户可编辑的提示词模板）——
/// 自由函数拿不到 `self`，只能显式传。
async fn map_chunk(
    provider: &dyn LlmProvider,
    chunk: &Chunk,
    language: &str,
    system_prompt: &str,
) -> Result<String, LlmError> {
    let prompt = build_chunk_prompt(chunk, language);
    let messages = vec![LlmMessage::system(system_prompt), LlmMessage::user(prompt)];
    let result = provider.chat(&messages, None, None).await?;
    Ok(result.content)
}

/// 构造单块提炼的 prompt。
fn build_chunk_prompt(chunk: &Chunk, language: &str) -> String {
    format!(
        "以下是会议转写的第 {idx} 段（时间范围 {start} - {end}）。\n\
         请提炼本段的：要点、议题、待办事项、关键决策。\n\
         输出语言：{language}\n\n\
         ---\n{text}\n---",
        idx = chunk.index + 1,
        start = format_ms(chunk.start_ms),
        end = format_ms(chunk.end_ms),
        language = language,
        text = chunk.text,
    )
}

/// 构造全局总结的 prompt：把合并后的要点代入用户模板正文的 `{{transcript}}`。
fn build_global_prompt(template: &str, merged: &str, language: &str, chunk_count: usize) -> String {
    let user_prompt = render_template(template, merged, language);
    format!(
        "以下是 {n} 个转写片段提炼出的要点（已去重，可能仍有重复或表述不一致）。\
         请按下面的整理模板要求，将这些要点合并为一份完整的 Markdown 文稿。\
         若要点中标注「{mark}」，请在对应位置注明该部分缺失。\n\
         输出语言：{language}\n\n\
         ---\n{user_prompt}\n---",
        n = chunk_count,
        mark = CHUNK_FAILED_MARK,
        language = language,
        user_prompt = user_prompt,
    )
}

/// 找出模板里的占位符：返回 `(去掉内侧空白后的名字, 起始字节, 结束字节)`。
///
/// `{{transcript}}`、`{{ transcript }}`、`{{transcript }}` 都算 transcript；
/// 未知占位符也会返回，由渲染方决定原样保留。未闭合的 `{{` 不算占位符；
/// 它后面若还有合法的 `{{name}}`，跳过外层从内层继续扫描，不能提前结束。
fn placeholders(template: &str) -> Vec<(&str, usize, usize)> {
    let mut spans = Vec::new();
    let mut cursor = 0usize;
    while let Some(rel) = template[cursor..].find("{{") {
        let start = cursor + rel;
        let after = &template[start + 2..];
        let Some(close) = after.find("}}") else {
            break;
        };
        let inner = &after[..close];
        if let Some(nested) = inner.find("{{") {
            // 外层 `{{` 到 `}}` 之间又出现了 `{{`，说明外层未闭合，
            // 跳过外层，从更靠内的 `{{` 重新开始匹配。
            cursor = start + 2 + nested;
            continue;
        }
        let end = start + 2 + close + 2;
        spans.push((inner.trim(), start, end));
        cursor = end;
    }
    spans
}

/// 模板是否含有某个占位符（内侧允许空白）。
pub fn has_placeholder(template: &str, name: &str) -> bool {
    placeholders(template).iter().any(|(n, _, _)| *n == name)
}

/// 单遍替换模板占位符。
///
/// - 占位符内侧的空白被忽略：`{{transcript}}` 与 `{{ transcript }}` 等价；
/// - 未知占位符原样保留；
/// - 替换进去的正文不再参与扫描：正文里出现 `{{language}}` 之类的文字不会被
///   二次替换，也不会把正文里的 `{{transcript}}` 再展开一遍。
pub fn render_placeholders(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut cursor = 0;
    for (name, start, end) in placeholders(template) {
        out.push_str(&template[cursor..start]);
        match values.iter().find(|(n, _)| *n == name) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&template[start..end]),
        }
        cursor = end;
    }
    out.push_str(&template[cursor..]);
    out
}

/// 替换整理/润色模板的占位符。
///
/// 支持 `{{transcript}}` 与 `{{language}}`（含内侧带空白的写法）；
/// 未知占位符原样保留，交给用户自行处理。
pub fn render_template(template: &str, transcript: &str, language: &str) -> String {
    render_placeholders(
        template,
        &[("transcript", transcript), ("language", language)],
    )
}

/// 合并多块要点并按行去重。
///
/// 归一化：去空白、去 Markdown 列表符号、去序号、压缩内部空白；
/// 归一化后相同的行只保留首次出现。
pub fn merge_dedup<'a, I: IntoIterator<Item = &'a str>>(texts: I) -> String {
    let mut seen: HashSet<String> = HashSet::new();
    let mut lines: Vec<String> = Vec::new();
    for text in texts {
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let norm = normalize_line(trimmed);
            if norm.is_empty() {
                continue;
            }
            if !seen.insert(norm) {
                continue;
            }
            lines.push(trimmed.to_string());
        }
    }
    lines.join("\n")
}

/// 归一化一行以便比较。
fn normalize_line(line: &str) -> String {
    let mut t = line.trim();
    // 去掉 Markdown 列表符号与标题井号
    for marker in ['-', '*', '+', '•', '·', '#'] {
        t = t.trim_start_matches(marker).trim_start();
    }
    // 去掉 "1. " / "2) " 这类序号
    t = strip_leading_index(t);
    // 压缩内部空白
    t.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// 去掉行首的阿拉伯数字序号。
///
/// 支持 `1. ` / `2) ` / `3、` / `4: ` 四种分隔符。
fn strip_leading_index(s: &str) -> &str {
    let mut digits = 0usize;
    let mut sep: Option<usize> = None;
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() {
            digits += 1;
            continue;
        }
        if digits > 0 && matches!(c, '.' | ')' | '、' | ':') {
            sep = Some(i);
        }
        break;
    }
    match sep {
        // sep 指向分隔符首字节；分隔符可能占多个字节（如 `、`），需按字符边界跳过
        Some(i) => {
            let rest = &s[i..];
            let mut it = rest.char_indices();
            it.next();
            it.as_str().trim_start()
        }
        None => s,
    }
}

/// 毫秒 → `HH:MM:SS`。
fn format_ms(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{LlmMessage, LlmResult};
    use std::sync::Mutex;

    /// 测试用的假 LLM：按 prompt 内容返回内容，避免并发下的顺序不确定性。
    #[derive(Clone)]
    struct FakeProvider {
        /// map 阶段（单块提炼）的返回内容
        map_response: String,
        /// reduce 阶段（全局总结）的返回内容
        global_response: String,
        /// 快路径的返回内容
        fast_response: String,
        /// 命中该子串时模拟失败
        fail_containing: Option<String>,
        /// 命中这些子串时只失败一次（模拟队列重试后恢复）；Arc 让 clone 共享消费状态
        fail_once_containing: Arc<Mutex<Vec<String>>>,
        /// 记录收到的 prompt
        seen: Arc<Mutex<Vec<String>>>,
    }

    impl FakeProvider {
        fn new(map: &str, global: &str, fast: &str) -> Self {
            Self {
                map_response: map.to_string(),
                global_response: global.to_string(),
                fast_response: fast.to_string(),
                fail_containing: None,
                fail_once_containing: Arc::new(Mutex::new(Vec::new())),
                seen: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn failing_on(mut self, marker: &str) -> Self {
            self.fail_containing = Some(marker.to_string());
            self
        }

        fn failing_once_on(self, marker: &str) -> Self {
            self.fail_once_containing
                .lock()
                .unwrap()
                .push(marker.to_string());
            self
        }

        fn prompts(&self) -> Vec<String> {
            self.seen.lock().unwrap().clone()
        }
    }

    impl LlmProvider for FakeProvider {
        fn chat<'a>(
            &'a self,
            messages: &'a [LlmMessage],
            _temperature: Option<f32>,
            _max_tokens: Option<usize>,
        ) -> super::super::LlmFuture<'a> {
            Box::pin(async move {
                let prompt = messages
                    .iter()
                    .map(|m| m.content.clone())
                    .collect::<Vec<_>>()
                    .join("\n");
                self.seen.lock().unwrap().push(prompt.clone());

                {
                    let mut once = self.fail_once_containing.lock().unwrap();
                    if let Some(pos) = once.iter().position(|m| prompt.contains(m.as_str())) {
                        once.remove(pos);
                        return Err(LlmError::Server("boom once".to_string()));
                    }
                }

                if let Some(marker) = &self.fail_containing {
                    if prompt.contains(marker.as_str()) {
                        return Err(LlmError::Server("boom".to_string()));
                    }
                }

                // 按 prompt 形态区分阶段：map 是「会议转写的第 N 段」，reduce 是「N 个转写片段」
                let content = if prompt.contains("个转写片段提炼出的要点") {
                    self.global_response.clone()
                } else if prompt.contains("会议转写的第") {
                    self.map_response.clone()
                } else {
                    self.fast_response.clone()
                };

                Ok(LlmResult {
                    content,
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

    fn seg(text: &str, start_ms: i64, end_ms: i64) -> AsrSegment {
        AsrSegment {
            start_ms,
            end_ms,
            text: text.to_string(),
            speaker: None,
        }
    }

    #[test]
    fn template_replaces_placeholders() {
        let out = render_template("语言：{{language}}\n---\n{{transcript}}", "会议内容", "zh");
        assert_eq!(out, "语言：zh\n---\n会议内容");
    }

    #[test]
    fn template_handles_spaced_placeholders() {
        let out = render_template("{{ transcript }}|{{ language }}", "T", "en");
        assert_eq!(out, "T|en");
    }

    #[test]
    fn template_keeps_unknown_placeholders() {
        let out = render_template("{{unknown}}", "T", "en");
        assert_eq!(out, "{{unknown}}");
    }

    #[test]
    fn template_handles_half_spaced_placeholders() {
        let out = render_template(
            "{{transcript }}|{{ transcript}}|{{language }}|{{ language}}",
            "T",
            "en",
        );
        assert_eq!(out, "T|T|en|en");
    }

    #[test]
    fn template_does_not_rescan_inserted_transcript() {
        let out = render_template(
            "{{transcript}}\n语言：{{language}}",
            "正文里提到 {{language}} 与 {{transcript}}",
            "zh",
        );
        assert_eq!(out, "正文里提到 {{language}} 与 {{transcript}}\n语言：zh");
    }

    #[test]
    fn template_preserves_unterminated_placeholder() {
        assert_eq!(
            render_template("前 {{transcript", "T", "en"),
            "前 {{transcript"
        );
    }

    #[test]
    fn unterminated_placeholder_prefix_does_not_hide_later_placeholders() {
        let tpl = "前 {{未闭合 {{transcript}} 后 {{language}}";
        assert!(
            has_placeholder(tpl, "transcript"),
            "未闭合的 {{ 不应吞掉后面的合法占位符"
        );
        assert!(has_placeholder(tpl, "language"));
        assert_eq!(render_template(tpl, "正文", "zh"), "前 {{未闭合 正文 后 zh");
        assert!(!has_placeholder("前 {{未闭合 {{transcript", "transcript"));
    }

    #[test]
    fn has_placeholder_accepts_inner_whitespace_only() {
        for tpl in [
            "{{transcript}}",
            "{{ transcript }}",
            "{{transcript }}",
            "{{ transcript}}",
        ] {
            assert!(has_placeholder(tpl, "transcript"), "{tpl:?}");
        }
        assert!(!has_placeholder("{transcript}", "transcript"));
        assert!(!has_placeholder("{{transcriptx}}", "transcript"));
        assert!(!has_placeholder("{{}}", "transcript"));
        assert!(has_placeholder("前 {{ language }} 后", "language"));
    }

    #[test]
    fn merge_dedup_removes_repeated_lines() {
        let merged = merge_dedup(vec!["- 要点 A\n- 要点 B", "- 要点 A\n* 要点 C"]);
        // 保留首次出现的原文行，重复行按归一化结果剔除
        assert_eq!(merged, "- 要点 A\n- 要点 B\n* 要点 C");
    }

    #[test]
    fn merge_dedup_normalizes_markers_and_indexes() {
        let merged = merge_dedup(vec!["## 结论\n1. 同意上线\n", "结论\n1、同意上线"]);
        assert_eq!(merged, "## 结论\n1. 同意上线");
    }

    #[test]
    fn chunks_respect_segment_boundaries() {
        let segments: Vec<AsrSegment> = (0..10)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let chunks = build_chunks(&segments, "", 5, 1);
        assert!(chunks.len() > 1);
        // 每块的文本必须是完整段落的拼接，不腰斩
        for c in &chunks {
            assert!(c.text.contains('句'));
            assert!(!c.text.is_empty());
            assert!(c.end_ms >= c.start_ms);
        }
        // 块序号连续
        for (i, c) in chunks.iter().enumerate() {
            assert_eq!(c.index, i);
        }
    }

    #[test]
    fn chunks_overlap_between_neighbors() {
        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("S{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let chunks = build_chunks(&segments, "", 3, 2);
        assert!(chunks.len() >= 2);
        // 相邻块有交集（重叠）
        let first: Vec<&str> = chunks[0].text.split('\n').collect();
        let second: Vec<&str> = chunks[1].text.split('\n').collect();
        assert!(
            first.iter().any(|l| second.contains(l)),
            "expected overlapping chunks, got {:?} / {:?}",
            first,
            second
        );
    }

    #[test]
    fn chunks_without_segments_use_transcript_lines() {
        let transcript = "第一行\n第二行\n第三行";
        let chunks = build_chunks(&[], transcript, 2, 0);
        assert!(chunks.len() >= 2);
        assert!(chunks[0].text.contains("第一行"));
    }

    #[test]
    fn chunks_empty_input_is_empty() {
        assert!(build_chunks(&[], "", 100, 10).is_empty());
    }

    #[test]
    fn oversized_unit_is_its_own_chunk_and_not_repeated_as_overlap() {
        let huge = "超长段落".repeat(80);
        let segments = vec![
            seg("短句甲", 0, 1000),
            seg(&huge, 1000, 2000),
            seg("短句乙", 2000, 3000),
            seg("短句丙", 3000, 4000),
            seg("短句丁", 4000, 5000),
        ];
        let chunks = build_chunks(&segments, "", 10, 4);

        assert_eq!(
            chunks.iter().filter(|c| c.text.contains(&huge)).count(),
            1,
            "超长段落只能出现一次，不能作为重叠被后续块反复携带"
        );
        let huge_chunk = chunks
            .iter()
            .find(|c| c.text.contains(&huge))
            .expect("应有包含超长段的块");
        assert_eq!(huge_chunk.text, huge, "超长段应独占一块，不与邻段拼接");
        for chunk in &chunks {
            if chunk.index != huge_chunk.index {
                assert!(
                    estimate_tokens(&chunk.text) <= 10,
                    "普通块不应被重叠撑超预算: {} tokens, text={:?}",
                    estimate_tokens(&chunk.text),
                    chunk.text
                );
            }
        }
    }

    #[test]
    fn chunk_overlap_budget_is_never_exceeded() {
        // 每个单位约 2 token，目标 8、重叠预算 2：任何块不得因回退而超预算。
        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let chunks = build_chunks(&segments, "", 8, 2);
        assert!(chunks.len() >= 2);
        for chunk in &chunks {
            assert!(
                estimate_tokens(&chunk.text) <= 8,
                "块超出目标预算: {} tokens, text={:?}",
                estimate_tokens(&chunk.text),
                chunk.text
            );
        }
    }

    #[tokio::test]
    async fn fast_path_when_under_threshold() {
        let provider = Arc::new(FakeProvider::new("块要点", "# 全局结论", "# 纪要\n内容"));
        let summarizer = Summarizer::new(provider.clone(), "{{transcript}}|{{language}}");
        let out = summarizer
            .summarize("很短的一段转写", &[], "zh")
            .await
            .unwrap();
        assert_eq!(out, "# 纪要\n内容");
        // 快路径只调一次
        assert_eq!(provider.prompts().len(), 1);
    }

    #[tokio::test]
    async fn map_reduce_path_calls_map_then_global() {
        let provider = Arc::new(FakeProvider::new("块要点", "# 全局结论", "快路径"));
        let summarizer =
            Summarizer::new(provider.clone() as Arc<dyn LlmProvider>, "{{transcript}}")
                .with_map_threshold(10)
                .with_chunking(5, 1);

        let segments: Vec<AsrSegment> = (0..10)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");

        let out = summarizer
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap();
        assert_eq!(out, "# 全局结论");

        let seen = provider.prompts();
        assert!(seen.len() >= 2, "expected map + global calls");
        assert!(
            seen.iter().any(|p| p.contains("会议转写的第")),
            "expected map stage calls"
        );
        assert!(
            seen.iter().any(|p| p.contains("个转写片段提炼出的要点")),
            "expected global summary call"
        );
    }

    #[tokio::test]
    async fn map_reduce_global_prompt_uses_selected_template_body() {
        let template = "## 必须章节\n请严格按此结构输出。\n\n转写文本：\n{{transcript}}\n输出语言：{{language}}";
        let provider = Arc::new(FakeProvider::new("块要点", "# 自定义模板产物", "快路径"));
        let summarizer = Summarizer::new(provider.clone() as Arc<dyn LlmProvider>, template)
            .with_system_prompts("sys", "map-sys", "reduce-sys")
            .with_map_threshold(5)
            .with_chunking(3, 0);

        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");

        let out = summarizer
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap();
        assert_eq!(out, "# 自定义模板产物");

        let seen = provider.prompts();
        let global = seen
            .iter()
            .find(|p| p.contains("个转写片段提炼出的要点"))
            .expect("应有全局总结调用");
        assert!(
            global.contains("## 必须章节"),
            "全局整理必须使用用户选择的模板正文: {global}"
        );
        assert!(
            global.contains("输出语言：zh"),
            "模板里的 {{language}} 应被替换: {global}"
        );
        assert!(
            global.contains("块要点"),
            "合并后的分块要点应代入模板的 {{{{transcript}}}}: {global}"
        );
        assert!(
            !global.contains("主题与时间线"),
            "长文稿不应再使用写死的会议纪要 prompt: {global}"
        );
    }

    #[tokio::test]
    async fn partial_chunk_failure_is_retryable_and_names_missing_chunks() {
        // 只有「第 1 段」的 map 调用失败：不能静默带标记成功返回，
        // 必须把可重试错误暴露给任务队列，让重试只补失败块。
        let provider = Arc::new(
            FakeProvider::new("块要点", "# 全局结论", "快路径").failing_on("会议转写的第 1 段"),
        );
        let summarizer = Summarizer::new(provider.clone(), "{{transcript}}")
            .with_map_threshold(5)
            .with_chunking(3, 0);

        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");

        let err = summarizer
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap_err();
        assert!(err.is_retryable(), "部分失败的可重试分类必须保留: {err:?}");
        assert!(
            matches!(err, LlmError::Server(_)),
            "unexpected error: {err:?}"
        );
        assert!(
            err.to_string().contains("部分文本块整理失败") && err.to_string().contains("第 1 段"),
            "错误应指明失败分片: {err}"
        );
        assert!(
            !provider
                .prompts()
                .iter()
                .any(|p| p.contains("个转写片段提炼出的要点")),
            "有失败块时不应继续调用全局总结"
        );
    }

    #[tokio::test]
    async fn global_failure_is_returned_as_error() {
        let provider = Arc::new(
            FakeProvider::new("要点A", "# 全局结论", "快路径").failing_on("个转写片段提炼出的要点"),
        );
        let summarizer = Summarizer::new(provider.clone(), "{{transcript}}")
            .with_map_threshold(5)
            .with_chunking(3, 0);

        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");

        // 全局失败不再把只有分块要点拼凑出的 merged 当成整理稿写回；
        // 返回 Err 让调用方保留原有 polished_text 并走失败状态。
        let err = summarizer
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap_err();
        assert!(
            matches!(err, LlmError::Server(_)),
            "unexpected error: {err:?}"
        );
    }

    #[tokio::test]
    async fn all_chunks_failing_is_returned_as_error() {
        let provider = Arc::new(
            FakeProvider::new("块要点", "# 全局结论", "快路径").failing_on("会议转写的第"),
        );
        let summarizer = Summarizer::new(provider.clone(), "{{transcript}}")
            .with_map_threshold(5)
            .with_chunking(3, 0);
        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");

        let err = summarizer
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("全部"), "unexpected error: {err}");
        assert!(err.is_retryable(), "全失败时 5xx/超时分类必须保留: {err:?}");
        assert!(
            matches!(err, LlmError::Server(_)),
            "unexpected error: {err:?}"
        );
        // 全部 map 失败后不应再调用全局总结
        assert!(
            !provider
                .prompts()
                .iter()
                .any(|p| p.contains("个转写片段提炼出的要点"))
        );
    }

    #[test]
    fn format_ms_is_hhmmss() {
        assert_eq!(format_ms(0), "00:00:00");
        assert_eq!(format_ms(3_661_000), "01:01:01");
        assert_eq!(format_ms(-5), "00:00:00");
    }

    #[test]
    fn strip_leading_index_handles_variants() {
        assert_eq!(strip_leading_index("1. abc"), "abc");
        assert_eq!(strip_leading_index("12) abc"), "abc");
        assert_eq!(strip_leading_index("1、abc"), "abc");
        assert_eq!(strip_leading_index("abc"), "abc");
    }

    #[tokio::test]
    async fn retry_reuses_succeeded_chunks_and_only_retries_failed_chunks() {
        let provider = Arc::new(
            FakeProvider::new("块要点", "# 全局结论", "快路径")
                .failing_once_on("会议转写的第 1 段")
                .failing_once_on("个转写片段提炼出的要点"),
        );
        let cache = Arc::new(ChunkCache::new());
        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");
        let scope = "rec-1\u{1f}model-v1";
        let make = || {
            Summarizer::new(provider.clone() as Arc<dyn LlmProvider>, "{{transcript}}")
                .with_map_threshold(5)
                .with_chunking(3, 0)
                .with_chunk_cache(cache.clone(), scope)
        };

        // 第一次：第 1 块失败、其余块成功 → 部分失败直接 Err，进入队列重试，
        // 且不应再调用全局总结。
        assert!(
            make()
                .summarize(&transcript, &segments, "zh")
                .await
                .is_err()
        );
        let first = provider.prompts();
        let first_maps = first.iter().filter(|p| p.contains("会议转写的第")).count();
        let first_globals = first
            .iter()
            .filter(|p| p.contains("个转写片段提炼出的要点"))
            .count();
        assert!(first_maps >= 2, "应切成多个分片");
        assert_eq!(first_globals, 0, "部分分片失败时不应继续全局总结");

        // 第二次重试：只补失败的第 1 块（其余命中缓存），但全局总结这次失败 → 仍 Err。
        assert!(
            make()
                .summarize(&transcript, &segments, "zh")
                .await
                .is_err()
        );
        let second = provider.prompts();
        let second_maps = second.iter().filter(|p| p.contains("会议转写的第")).count();
        let second_globals = second
            .iter()
            .filter(|p| p.contains("个转写片段提炼出的要点"))
            .count();
        assert_eq!(
            second_maps,
            first_maps + 1,
            "重试只重跑上次失败的第 1 个分片，其余已完成分片命中缓存"
        );
        assert_eq!(second_globals, 1, "所有分片就绪后才调用全局总结");

        // 第三次重试：所有分片命中缓存，只需重跑上次失败的全局总结。
        let out = make()
            .summarize(&transcript, &segments, "zh")
            .await
            .unwrap();
        assert_eq!(out, "# 全局结论");
        let all = provider.prompts();
        let maps_after = all.iter().filter(|p| p.contains("会议转写的第")).count();
        let globals_after = all
            .iter()
            .filter(|p| p.contains("个转写片段提炼出的要点"))
            .count();
        assert_eq!(maps_after, second_maps, "所有分片已缓存，不应再次调用 Map");
        assert_eq!(globals_after, 2, "失败的全局总结要重跑");
    }

    async fn cached_summary(
        provider: &Arc<FakeProvider>,
        cache: &Arc<ChunkCache>,
        transcript: &str,
        segments: &[AsrSegment],
        scope: &str,
        lang: &str,
        map_system: &str,
    ) -> String {
        Summarizer::new(provider.clone() as Arc<dyn LlmProvider>, "{{transcript}}")
            .with_map_threshold(5)
            .with_chunking(3, 0)
            .with_system_prompts("sys", map_system, "reduce sys")
            .with_chunk_cache(cache.clone(), scope)
            .summarize(transcript, segments, lang)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn chunk_cache_key_respects_scope_language_and_system_prompt() {
        let provider = Arc::new(FakeProvider::new("块要点", "# 全局结论", "快路径"));
        let cache = Arc::new(ChunkCache::new());
        let segments: Vec<AsrSegment> = (0..8)
            .map(|i| seg(&format!("句子{i}"), i * 1000, i * 1000 + 900))
            .collect();
        let transcript: String = segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("");
        let maps = |p: &Arc<FakeProvider>| {
            p.prompts()
                .iter()
                .filter(|x| x.contains("会议转写的第"))
                .count()
        };

        cached_summary(
            &provider,
            &cache,
            &transcript,
            &segments,
            "scope-a",
            "zh",
            "map-a",
        )
        .await;
        let maps_a = maps(&provider);
        assert!(maps_a >= 2);
        // 同作用域/语言/系统提示：全部命中缓存，不新增 Map 调用。
        cached_summary(
            &provider,
            &cache,
            &transcript,
            &segments,
            "scope-a",
            "zh",
            "map-a",
        )
        .await;
        assert_eq!(maps(&provider), maps_a, "相同输入必须命中缓存");

        // 作用域变了（如换模型/输入版本）：不能复用旧结果。
        cached_summary(
            &provider,
            &cache,
            &transcript,
            &segments,
            "scope-b",
            "zh",
            "map-a",
        )
        .await;
        let maps_b = maps(&provider);
        assert!(maps_b >= maps_a * 2);

        // 输出语言变了：Map prompt 带语言，缓存键必须不同。
        cached_summary(
            &provider,
            &cache,
            &transcript,
            &segments,
            "scope-b",
            "en",
            "map-a",
        )
        .await;
        let maps_en = maps(&provider);
        assert!(maps_en > maps_b);

        // Map 系统提示词变了：不能复用旧结果。
        cached_summary(
            &provider,
            &cache,
            &transcript,
            &segments,
            "scope-b",
            "en",
            "map-b",
        )
        .await;
        assert!(maps(&provider) > maps_en);
    }

    #[test]
    fn chunk_cache_cleanup_uses_complete_scope_prefix() {
        let cache = ChunkCache::new();
        cache.put("rec-1\u{1f}scope-a\u{1f}hash".to_string(), "v".to_string());
        cache.put("rec-10\u{1f}scope-a\u{1f}hash".to_string(), "v".to_string());
        cache.clear_scope("rec-1\u{1f}scope-a\u{1f}");
        assert!(cache.get("rec-1\u{1f}scope-a\u{1f}hash").is_none());
        assert!(
            cache.get("rec-10\u{1f}scope-a\u{1f}hash").is_some(),
            "清 rec-1 的作用域不能误伤 rec-10"
        );
    }

    #[test]
    fn chunk_cache_clear_recording_removes_all_scopes_for_recording() {
        let cache = ChunkCache::new();
        cache.put("rec-1\u{1f}scope-a\u{1f}h1".to_string(), "v1".to_string());
        cache.put("rec-1\u{1f}scope-b\u{1f}h2".to_string(), "v2".to_string());
        cache.put("rec-10\u{1f}scope-a\u{1f}h3".to_string(), "v3".to_string());
        assert_eq!(cache.clear_recording("rec-1"), 2);
        assert!(cache.get("rec-1\u{1f}scope-a\u{1f}h1").is_none());
        assert!(cache.get("rec-1\u{1f}scope-b\u{1f}h2").is_none());
        assert!(cache.get("rec-10\u{1f}scope-a\u{1f}h3").is_some());
    }

    #[test]
    fn chunk_cache_evicts_oldest_when_capacity_exceeded() {
        let cache = ChunkCache::new();
        for i in 0..CHUNK_CACHE_MAX_ENTRIES {
            cache.put(format!("k{i}"), format!("v{i}"));
        }
        // 触碰一下 k0，使其成为最近使用；容量满后再插入应淘汰 k1。
        assert!(cache.get("k0").is_some());
        cache.put("overflow".to_string(), "v".to_string());
        assert!(cache.get("k0").is_some(), "最近使用的条目不应被淘汰");
        assert!(cache.get("k1").is_none(), "最久未使用的条目应被淘汰");
        assert!(cache.get("overflow").is_some());
    }

    #[test]
    fn chunk_cache_expires_entries_after_ttl() {
        let cache = ChunkCache::new();
        cache.put("stale".to_string(), "v".to_string());
        {
            let mut entries = cache.entries.lock().unwrap();
            let entry = entries.get_mut("stale").unwrap();
            entry.created_at = Instant::now() - (CHUNK_CACHE_TTL + Duration::from_secs(1));
        }
        assert!(cache.get("stale").is_none(), "过期条目不得再命中");
        // put 时也会顺手清掉过期条目。
        cache.put("stale2".to_string(), "v".to_string());
        {
            let mut entries = cache.entries.lock().unwrap();
            let entry = entries.get_mut("stale2").unwrap();
            entry.created_at = Instant::now() - (CHUNK_CACHE_TTL + Duration::from_secs(1));
        }
        cache.put("fresh".to_string(), "v".to_string());
        let entries = cache.entries.lock().unwrap();
        assert!(!entries.contains_key("stale2"), "写入时应清理过期条目");
        assert!(entries.contains_key("fresh"));
    }
}
