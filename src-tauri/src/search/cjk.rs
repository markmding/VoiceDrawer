//! VoiceDrawer · 声屉 —— CJK 文本切分
//!
//! # 为什么需要这一层
//!
//! SQLite FTS5 内置的两个分词器对中文都不可用：
//!
//! - `unicode61`（默认）把整段汉字当作**一个 token**，`MATCH '沙箱'` 匹配不到
//!   「沙箱环境部署完成了」；中文检索基准 nDCG@10 仅 **0.008**（近乎随机）
//! - `trigram` 要求查询 ≥3 字符，而中文最常见的查询是 2 字词，直接返回空；
//!   某法律文本子集上子串召回仅 **59.5%**
//!
//! # 方案
//!
//! **在应用层切分**，写入索引前与查询时使用完全相同的规则：
//!
//! - 连续 CJK 段 → 每个字的 **unigram** + 每两个相邻字的 **bigram**
//!   （bigram 保住 2 字词的精度，unigram 保证单字查询可用）
//! - 非 CJK 段（拉丁字母、数字、下划线）→ 按空白与标点切出完整词，原样保留，
//!   交给 `unicode61` 做大小写折叠等处理
//!
//! 切分结果用单空格连接存入 FTS5，索引表本身用 `tokenize='unicode61'`。
//! 高亮不使用 FTS5 的 `highlight()`（对中文不可靠），而是由应用层按切分
//! 结果反推位置还原（见 [`crate::search`]）。

/// 判断一个字符是否属于 CJK 统一表意文字（含常用扩展区）。
///
/// 覆盖：
/// - U+4E00–U+9FFF  基本区
/// - U+3400–U+4DBF  扩展 A
/// - U+F900–U+FAFF  兼容表意文字
/// - U+20000–U+2A6DF 扩展 B
/// - U+2A700–U+2EBEF 扩展 C-F
/// - U+30000–U+3134F 扩展 G-H
pub fn is_cjk(c: char) -> bool {
    let cp = c as u32;
    (0x4E00..=0x9FFF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0x20000..=0x2A6DF).contains(&cp)
        || (0x2A700..=0x2EBEF).contains(&cp)
        || (0x30000..=0x3134F).contains(&cp)
}

/// 判断字符是否属于「词内字符」（拉丁字母、数字、下划线）。
fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() && !is_cjk(c) || c == '_'
}

/// 把一段连续 CJK 文本切成 unigram + bigram。
///
/// 例：「会议记录」→ `会 议 记 录 会议 议记 记录`
fn tokenize_cjk_run(run: &str, out: &mut Vec<String>) {
    let chars: Vec<char> = run.chars().collect();
    for ch in &chars {
        out.push(ch.to_string());
    }
    for w in chars.windows(2) {
        let mut s = String::with_capacity(6);
        s.push(w[0]);
        s.push(w[1]);
        out.push(s);
    }
}

/// 把一段非 CJK 文本按词边界切分，保留原样（大小写等交给 unicode61）。
fn tokenize_latin_run(run: &str, out: &mut Vec<String>) {
    let mut cur = String::new();
    for ch in run.chars() {
        if is_word_char(ch) {
            cur.push(ch);
        } else {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
}

/// 把文本切成 token 序列（**不含**分隔符）。
///
/// 索引与查询必须使用**完全相同**的规则，否则查询会匹配不到。
pub fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cjk_run = String::new();
    let mut latin_run = String::new();

    let flush_cjk = |run: &mut String, out: &mut Vec<String>| {
        if !run.is_empty() {
            tokenize_cjk_run(run, out);
            run.clear();
        }
    };
    let flush_latin = |run: &mut String, out: &mut Vec<String>| {
        if !run.is_empty() {
            tokenize_latin_run(run, out);
            run.clear();
        }
    };

    for ch in text.chars() {
        if is_cjk(ch) {
            flush_latin(&mut latin_run, &mut out);
            cjk_run.push(ch);
        } else {
            flush_cjk(&mut cjk_run, &mut out);
            if is_word_char(ch) {
                latin_run.push(ch);
            } else {
                flush_latin(&mut latin_run, &mut out);
            }
        }
    }
    flush_cjk(&mut cjk_run, &mut out);
    flush_latin(&mut latin_run, &mut out);

    out
}

/// 写入 FTS5 前的索引形式：token 用单空格连接。
pub fn tokenize_for_index(text: &str) -> String {
    tokenize(text).join(" ")
}

/// 查询前的形式：与索引完全一致。
pub fn tokenize_for_query(text: &str) -> String {
    tokenize(text).join(" ")
}

/// 把用户查询转成 FTS5 的 MATCH 表达式。
///
/// **切分后的 token 必须加引号**，否则中文 bigram 会被 FTS5 当作语法符号
/// （`-`、`*`、`:` 等有特殊含义），导致语法错误或漏匹配。
///
/// 多个 token 之间用空格连接表示 AND 关系。
pub fn build_match_query(text: &str) -> Option<String> {
    let tokens = tokenize(text);
    if tokens.is_empty() {
        return None;
    }
    Some(
        tokens
            .iter()
            .map(|t| format!("\"{}\"", t.replace('"', "")))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

/// 高亮标记
pub const HL_START: char = '\u{2039}'; // ‹
pub const HL_END: char = '\u{203A}'; // ›

/// 在原文中标注命中片段，返回带 `‹›` 标记的文本。
///
/// 用于生成检索结果摘要。匹配判定基于 token 集合：若原文的 token 集合与
/// 查询 token 集合有交集，则该 token 所在位置被标注。
pub fn highlight(original: &str, query: &str, context_chars: usize) -> String {
    // FTS5 unicode61 对拉丁字母大小写不敏感；高亮必须用同一条口径，
    // 否则搜索能命中、摘要却不高亮（甚至落到无命中的前缀摘要）。
    let tokens = query_token_sets(query);
    if tokens.is_empty() {
        return original.chars().take(context_chars * 2).collect();
    }

    // 第一遍只找第一个命中，找到即停（不构造整篇正文的 token/字符串表）。
    let mut first: Option<(usize, usize)> = None;
    scan_matches(original, &tokens, None, |s, e| {
        first = Some((s, e));
        false
    });
    let Some((first_s, first_e)) = first else {
        return original.chars().take(context_chars * 2).collect();
    };

    let total_chars = original.chars().count();
    let start = first_s.saturating_sub(context_chars);
    let end = (first_e + context_chars).min(total_chars);

    // 第二遍只扫描到窗口末端，并且只保留窗口内的字符与命中区间；
    // 窗口长度约 2*context + 命中长度，不再为整篇正文逐字分配。
    let mut spans: Vec<(usize, usize)> = Vec::new();
    scan_matches(original, &tokens, Some(end), |s, e| {
        if e > start && s < end {
            spans.push((s, e));
        }
        true
    });
    spans.sort_unstable();

    // 合并重叠区间
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in spans {
        match merged.last_mut() {
            Some(last) if s <= last.1 => {
                last.1 = last.1.max(e);
            }
            _ => merged.push((s, e)),
        }
    }

    let window: Vec<char> = original
        .chars()
        .enumerate()
        .skip(start)
        .take(end.saturating_sub(start))
        .map(|(_, ch)| ch)
        .collect();
    let mut out = String::new();
    let mut mi = 0usize;
    for (offset, ch) in window.iter().enumerate() {
        let idx = start + offset;
        while mi < merged.len() && idx >= merged[mi].1 {
            mi += 1;
        }
        match merged.get(mi) {
            Some((s, e)) if idx >= *s && idx < *e => {
                if idx == *s {
                    out.push(HL_START);
                }
                out.push(*ch);
                if idx + 1 == *e {
                    out.push(HL_END);
                }
            }
            _ => out.push(*ch),
        }
    }
    if start > 0 {
        out.insert(0, '…');
    }
    if end < total_chars {
        out.push('…');
    }
    out
}

/// 查询侧 token 分类：CJK 单字、CJK 二字组、拉丁/数字整词（小写）。
struct QueryTokenSets {
    cjk_singles: std::collections::HashSet<char>,
    cjk_bigrams: std::collections::HashSet<(char, char)>,
    words: std::collections::HashSet<String>,
}

impl QueryTokenSets {
    fn is_empty(&self) -> bool {
        self.cjk_singles.is_empty() && self.cjk_bigrams.is_empty() && self.words.is_empty()
    }
}

fn query_token_sets(query: &str) -> QueryTokenSets {
    let mut sets = QueryTokenSets {
        cjk_singles: std::collections::HashSet::new(),
        cjk_bigrams: std::collections::HashSet::new(),
        words: std::collections::HashSet::new(),
    };
    for token in tokenize(query) {
        let lowered = token.to_lowercase();
        let chars: Vec<char> = lowered.chars().collect();
        match chars.as_slice() {
            [ch] if is_cjk(*ch) => {
                sets.cjk_singles.insert(*ch);
            }
            [a, b] if is_cjk(*a) && is_cjk(*b) => {
                sets.cjk_bigrams.insert((*a, *b));
            }
            _ => {
                sets.words.insert(lowered);
            }
        }
    }
    sets
}

/// 扫描正文并回调每个命中区间（按字符下标）。`max_chars` 限制只扫描前 N 个字符；
/// 回调返回 `false` 时立即停止。不创建逐字符字符串，拉丁词最多复用一个临时缓冲。
fn flush_word_match(
    q: &QueryTokenSets,
    word: &mut String,
    word_start: usize,
    word_len: &mut usize,
    on_match: &mut impl FnMut(usize, usize) -> bool,
) -> bool {
    let matched = *word_len > 0 && q.words.contains(word.as_str());
    let start = word_start;
    let len = *word_len;
    word.clear();
    *word_len = 0;
    if matched {
        on_match(start, start + len)
    } else {
        true
    }
}

fn scan_matches(
    original: &str,
    q: &QueryTokenSets,
    max_chars: Option<usize>,
    mut on_match: impl FnMut(usize, usize) -> bool,
) {
    let mut cjk_prev: Option<(usize, char)> = None;
    let mut word = String::new();
    let mut word_start = 0usize;
    let mut word_len = 0usize;

    let mut truncated = false;
    for (idx, ch) in original.chars().enumerate() {
        if max_chars.is_some_and(|limit| idx >= limit) {
            truncated = true;
            break;
        }
        if is_cjk(ch) {
            if !flush_word_match(q, &mut word, word_start, &mut word_len, &mut on_match) {
                return;
            }
            if let Some((prev_idx, prev_ch)) = cjk_prev {
                if q.cjk_bigrams.contains(&(prev_ch, ch)) && !on_match(prev_idx, idx + 1) {
                    return;
                }
            }
            if q.cjk_singles.contains(&ch) && !on_match(idx, idx + 1) {
                return;
            }
            cjk_prev = Some((idx, ch));
        } else if is_word_char(ch) {
            cjk_prev = None;
            if word_len == 0 {
                word_start = idx;
            }
            for lc in ch.to_lowercase() {
                word.push(lc);
            }
            word_len += 1;
        } else {
            cjk_prev = None;
            if !flush_word_match(q, &mut word, word_start, &mut word_len, &mut on_match) {
                return;
            }
        }
    }
    // 第二遍按窗口截断时，末尾可能只读到某个拉丁词的前缀；不能把截断的
    // 前缀当成完整 token 去匹配（否则会高亮一个 FTS 根本不会命中的词）。
    if !truncated {
        let _ = flush_word_match(q, &mut word, word_start, &mut word_len, &mut on_match);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cjk_run_produces_unigrams_and_bigrams() {
        let tokens = tokenize("会议记录");
        assert!(tokens.contains(&"会".to_string()));
        assert!(tokens.contains(&"议".to_string()));
        assert!(tokens.contains(&"会议".to_string()));
        assert!(tokens.contains(&"议记".to_string()));
        assert!(tokens.contains(&"记录".to_string()));
        assert_eq!(tokens.len(), 7); // 4 unigram + 3 bigram
    }

    #[test]
    fn latin_words_preserved() {
        let tokens = tokenize("Hello World");
        assert!(tokens.contains(&"Hello".to_string()));
        assert!(tokens.contains(&"World".to_string()));
    }

    #[test]
    fn mixed_content() {
        let tokens = tokenize("项目 meeting 记录");
        assert!(tokens.contains(&"项目".to_string()));
        assert!(tokens.contains(&"meeting".to_string()));
        assert!(tokens.contains(&"记录".to_string()));
    }

    #[test]
    fn index_and_query_tokenization_identical() {
        let text = "沙箱环境部署完成了";
        assert_eq!(tokenize_for_index(text), tokenize_for_query(text));
    }

    #[test]
    fn match_query_quotes_tokens() {
        let q = build_match_query("会议记录").unwrap();
        assert!(q.contains("\"会议\""));
        assert!(q.contains("\"记录\""));
    }

    #[test]
    fn match_query_empty_returns_none() {
        assert!(build_match_query("").is_none());
        assert!(build_match_query("   ").is_none());
        assert!(build_match_query("!!!").is_none());
    }

    #[test]
    fn highlight_marks_hit() {
        let out = highlight("今天讨论沙箱环境部署的方案", "沙箱", 10);
        assert!(out.contains(HL_START));
        assert!(out.contains(HL_END));
        assert!(out.contains("沙箱"));
    }

    #[test]
    fn highlight_no_hit_returns_prefix() {
        // 查询词必须与原文无任何共同字符。
        // 注意不能用「完全不相关的词」——它含「的」，原文也有「的」，会正常命中。
        let out = highlight("今天讨论沙箱环境部署的方案", "股票基金", 10);
        assert!(!out.contains(HL_START), "无共同字符时不应有高亮: {out}");
    }

    #[test]
    fn highlight_window_is_bounded_to_first_hit() {
        // 回归：关键词在全文首尾各出现一次时，旧实现从首个命中一直画到末个命中，
        // 结果页把中间整篇正文当摘要返回。摘要必须只围绕第一个命中。
        let body = format!("沙箱{}结尾又提到沙箱", "填充内容".repeat(200));
        let out = highlight(&body, "沙箱", 10);
        let len = out.chars().count();
        assert!(
            len <= 10 + 2 + 10 + 4,
            "摘要应被限制在首个命中附近，实际 {len} 字符: {out}"
        );
    }

    #[test]
    fn highlight_matches_latin_case_insensitively() {
        let out = highlight("We will review the Budget report", "budget", 20);
        assert!(
            out.contains(&format!("{HL_START}Budget{HL_END}")),
            "查询小写也要高亮原文的大写写法: {out}"
        );
        let out = highlight("We will review the budget report", "Budget", 20);
        assert!(
            out.contains(&format!("{HL_START}budget{HL_END}")),
            "查询大写也要高亮原文的小写写法: {out}"
        );
        let out = highlight("We will review the BUDGET report", "Budget", 20);
        assert!(
            out.contains(&format!("{HL_START}BUDGET{HL_END}")),
            "大小写都不同仍应高亮原文原样: {out}"
        );
    }

    #[test]
    fn is_cjk_boundaries() {
        assert!(is_cjk('会'));
        assert!(is_cjk('𠀀')); // 扩展 B
        assert!(!is_cjk('a'));
        assert!(!is_cjk('1'));
        assert!(!is_cjk('，'));
    }
}
