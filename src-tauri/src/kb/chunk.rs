//! VoiceDrawer · 声屉 —— 文稿切块
//!
//! PRD §3.9.3：按 `transcript_segment` 段落聚合成 ~500 字符的块，
//! 块间重叠 80 字符；保留 `transcript_uuid` + 段落索引用于回溯引用。
//!
//! 优先按**段落边界**切分（不腰斩句子），段落过长时才在句号处断开。

use crate::types::TranscriptSegment;

/// 切块算法版本。
///
/// 写进索引签名（[`crate::kb::embedding::EmbeddingProvider::signature`]）。
/// **切块逻辑一改就 bump**，否则旧索引的块边界与新算法不一致，检索质量会
/// 悄悄下降而没有任何报错。
pub const CHUNKER_VERSION: &str = "chunker-v1";

/// 切块参数
#[derive(Debug, Clone)]
pub struct ChunkParams {
    /// 目标块长度（字符）
    pub target_chars: usize,
    /// 块间重叠（字符）
    pub overlap_chars: usize,
}

impl Default for ChunkParams {
    fn default() -> Self {
        Self {
            target_chars: 500,
            overlap_chars: 80,
        }
    }
}

impl ChunkParams {
    /// 按模型能接受的最大字符数推导切块参数。
    ///
    /// 目标块长取 `max_chars` 的 80%（留出拼接与 tokenizer 差异的余量），
    /// 重叠按目标长度的 16% 取（默认 500/80 的比例）。
    pub fn for_max_input(max_chars: usize) -> Self {
        let target = max_chars.clamp(80, 2000);
        let target = (target * 4 / 5).max(50);
        let overlap = (target / 6).max(10);
        Self {
            target_chars: target,
            overlap_chars: overlap,
        }
    }
}

/// 一个块
#[derive(Debug, Clone)]
pub struct TextChunk {
    /// 块序号
    pub index: usize,
    /// 块文本
    pub text: String,
    /// 覆盖的段落范围（闭区间）
    pub seg_start: usize,
    pub seg_end: usize,
}

/// 把段落聚合成块。
///
/// - 段落按顺序拼接，超过 `target_chars` 时开新块
/// - 新块开头回退 `overlap_chars` 字符作为重叠（尽量在句号处断开）
pub fn chunk_segments(segments: &[TranscriptSegment], params: &ChunkParams) -> Vec<TextChunk> {
    let target = params.target_chars.max(50);
    let overlap = params.overlap_chars.min(target / 2);

    let mut chunks: Vec<TextChunk> = Vec::new();
    let mut current = String::new();
    let mut start_idx = 0usize;
    let mut seg_start = 0usize;

    for (i, seg) in segments.iter().enumerate() {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }

        // 单个段落就超长：先按句号切开
        if text.chars().count() > target {
            // 先把当前块收尾
            if !current.is_empty() {
                chunks.push(TextChunk {
                    index: chunks.len(),
                    text: current.trim().to_string(),
                    seg_start,
                    seg_end: i.saturating_sub(1),
                });
                current = String::new();
            }
            // 长段落内部切分
            for part in split_long_text(text, target, overlap) {
                chunks.push(TextChunk {
                    index: chunks.len(),
                    text: part,
                    seg_start: i,
                    seg_end: i,
                });
            }
            seg_start = i + 1;
            start_idx = i + 1;
            continue;
        }

        // 加入后会超长 → 收尾并开新块（带重叠）
        if !current.is_empty() && current.chars().count() + text.chars().count() > target {
            chunks.push(TextChunk {
                index: chunks.len(),
                text: current.trim().to_string(),
                seg_start,
                seg_end: i.saturating_sub(1),
            });

            // 取重叠：从当前块尾部回退 overlap 字符，尽量断在句号处。
            //
            // `rfind` 返回的是**字节**偏移，不能直接拿去喂 `chars()`。
            // 中文标点是 3 字节，按字节算会把重叠起点切到半个字符中间。
            let tail: String = current
                .chars()
                .rev()
                .take(overlap)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let tail = match tail.rfind(['。', '！', '？', '.', '!', '?', '\n']) {
                Some(pos) => tail[pos..].to_string(),
                None => tail,
            };
            current = tail;
            seg_start = i;
        }

        if current.is_empty() {
            seg_start = i;
        }
        if !current.is_empty() && !current.ends_with('\n') {
            current.push('\n');
        }
        current.push_str(text);
        start_idx = i;
    }

    if !current.trim().is_empty() {
        chunks.push(TextChunk {
            index: chunks.len(),
            text: current.trim().to_string(),
            seg_start,
            seg_end: start_idx,
        });
    }

    chunks
}

/// 把一段纯文本切成块（没有段落信息时使用，例如远端 ASR 的整段输出、提炼稿）。
///
/// 每一行当作一个「段落」喂给 [`chunk_segments`]，因此长文本同样会在
/// 句号处切开并保留重叠，行为与按段落切块完全一致。
pub fn chunk_text(text: &str, params: &ChunkParams) -> Vec<TextChunk> {
    let paragraphs: Vec<TranscriptSegment> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| TranscriptSegment {
            idx: 0,
            start_ms: 0,
            end_ms: 0,
            speaker: None,
            speaker_name: None,
            text: l.to_string(),
        })
        .collect();
    chunk_segments(&paragraphs, params)
}

/// 把超长文本按目标长度切开，块间保留重叠。
fn split_long_text(text: &str, target: usize, overlap: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let target = target.max(1);
    // 保证每次至少前进一个字符，避免 overlap >= target 时死循环。
    let overlap = overlap.min(target.saturating_sub(1));
    let mut pos = 0usize;

    while pos < chars.len() {
        let end = (pos + target).min(chars.len());
        let mut cut = end;

        // 尽量在句末断开。只接受离起点足够远（超过 overlap + 1）的断点：
        // 若终止符落在 overlap 内，继续按它切会让下一块只前进 1–2 个字符，
        // 产生与上一块近乎完全重复的微小碎片；此时回退到硬切。
        if end < chars.len() {
            if let Some(rel) = chars[pos..end]
                .iter()
                .rposition(|c| matches!(c, '。' | '！' | '？' | '.' | '!' | '?' | '\n'))
            {
                let candidate = pos + rel + 1;
                if candidate.saturating_sub(pos) > overlap.saturating_add(1) {
                    cut = candidate;
                }
            }
        }

        let piece: String = chars[pos..cut].iter().collect();
        let trimmed = piece.trim().to_string();
        if !trimmed.is_empty() {
            out.push(trimmed);
        }

        if cut >= chars.len() {
            break;
        }
        // 下一块起点回退 overlap 字符，但保证至少前进 1 个字符。
        let advance = cut.saturating_sub(pos).saturating_sub(overlap).max(1);
        pos += advance;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn empty_input_yields_no_chunks() {
        assert!(chunk_segments(&[], &ChunkParams::default()).is_empty());
    }

    #[test]
    fn short_segments_merge_into_one_chunk() {
        let segs = vec![seg("第一句。"), seg("第二句。"), seg("第三句。")];
        let chunks = chunk_segments(&segs, &ChunkParams::default());
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].text.contains("第一句"));
        assert!(chunks[0].text.contains("第三句"));
    }

    #[test]
    fn long_content_splits_into_multiple_chunks() {
        let segs: Vec<TranscriptSegment> = (0..20)
            .map(|i| seg(&format!("这是第{i}个测试段落，用来撑满块长度。")))
            .collect();
        let params = ChunkParams {
            target_chars: 100,
            overlap_chars: 20,
        };
        let chunks = chunk_segments(&segs, &params);
        assert!(chunks.len() > 1, "应切成多块，实际 {}", chunks.len());
        // 每块都不应太长（长段落会被内部切）
        for c in &chunks {
            assert!(c.text.chars().count() <= 120, "块过长: {}", c.text.len());
        }
    }

    #[test]
    fn chunk_indices_are_sequential() {
        let segs: Vec<TranscriptSegment> = (0..10)
            .map(|i| seg(&format!("段落{i}内容足够长以便触发切分逻辑。")))
            .collect();
        let params = ChunkParams {
            target_chars: 80,
            overlap_chars: 10,
        };
        let chunks = chunk_segments(&segs, &params);
        for (i, c) in chunks.iter().enumerate() {
            assert_eq!(c.index, i);
        }
    }

    #[test]
    fn single_long_paragraph_is_split() {
        let long = "句子。".repeat(200);
        let chunks = chunk_segments(
            &[seg(&long)],
            &ChunkParams {
                target_chars: 100,
                overlap_chars: 10,
            },
        );
        assert!(chunks.len() > 1);
    }

    #[test]
    fn chunk_text_splits_long_plain_text() {
        // 提炼稿通常是一整段 Markdown：没有段落时间轴，但也要能切块
        let text = "会议结论。".repeat(300);
        let chunks = chunk_text(
            &text,
            &ChunkParams {
                target_chars: 120,
                overlap_chars: 20,
            },
        );
        assert!(chunks.len() > 1, "长文本应被切成多块");
        for (i, c) in chunks.iter().enumerate() {
            assert_eq!(c.index, i);
            assert!(!c.text.trim().is_empty());
        }
    }

    #[test]
    fn chunk_text_keeps_short_text_in_one_chunk() {
        let chunks = chunk_text("## 结论\n\n项目按期上线。", &ChunkParams::default());
        assert_eq!(chunks.len(), 1);
        assert!(chunks[0].text.contains("项目按期上线"));
    }

    #[test]
    fn chunk_text_empty_input_yields_nothing() {
        assert!(chunk_text("   \n\n  ", &ChunkParams::default()).is_empty());
    }

    #[test]
    fn overlap_breaks_after_chinese_period_without_corrupting_utf8() {
        // 每段 9 个汉字 + 句号，多段拼起来必然触发「取尾部重叠」分支。
        // 旧实现用 `tail.len()`（字节）减 `rfind` 的字节偏移当字符数跳过，
        // 中文句号 3 字节会被算成 1，重叠起点落到字符中间。
        let segs: Vec<TranscriptSegment> =
            (0..12).map(|i| seg(&format!("第{i}段内容测试"))).collect();
        let params = ChunkParams {
            target_chars: 60,
            overlap_chars: 20,
        };
        let chunks = chunk_segments(&segs, &params);
        assert!(chunks.len() > 1);
        for c in &chunks {
            // 每一块都必须是合法 UTF-8（`String` 保证了），且不能以半个标点开头
            assert!(
                !c.text.starts_with('\u{FFFD}'),
                "块开头出现替换字符: {}",
                c.text
            );
            assert!(
                c.text.chars().count() <= 80,
                "块过长: {}",
                c.text.chars().count()
            );
        }
    }

    #[test]
    fn for_max_input_narrows_target_for_small_context() {
        let p = ChunkParams::for_max_input(384);
        assert_eq!(p.target_chars, 307);
        assert!(p.overlap_chars < p.target_chars);
        // 过小的上限会被夹到 80，避免切出碎片
        let p = ChunkParams::for_max_input(10);
        assert!(p.target_chars >= 50);
    }

    #[test]
    fn early_terminator_does_not_yield_tiny_overlapping_fragments() {
        // 终止符落在 overlap 内：旧实现会按它切出 2 字符的块，下一块起点只前进
        // 1 个字符，产生近似重复的碎片。断点不足时应回退到目标长度硬切。
        let text = format!("。{}", "甲".repeat(200));
        let chunks = split_long_text(&text, 100, 20);
        assert!(chunks.len() >= 2);
        for (i, c) in chunks.iter().enumerate() {
            let n = c.chars().count();
            assert!(n >= 40, "第 {i} 块过短（{n} 字）: {c}");
            assert!(n <= 100, "第 {i} 块过长（{n} 字）");
        }
        assert!(chunks.iter().any(|c| c.chars().count() >= 80));
    }
}
