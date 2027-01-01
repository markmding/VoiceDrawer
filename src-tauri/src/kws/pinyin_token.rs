//! VoiceDrawer · 声屉 —— 汉字 → KWS 拼音 token 转换
//!
//! # sherpa-onnx KWS 的建模单元
//!
//! 中文 KWS 模型**不按汉字建模，而是按「声母 + 带声调韵母」建模**。
//! `tokens.txt` 里是 227 个 token，例如：
//!
//! ```text
//! zh  ch  sh  y  w  r  j  q  x  ...      ← 声母
//! ā á ǎ à  ē é ě è  ī í ǐ ì  ...      ← 带声调韵母
//! ```
//!
//! 一个汉字要拆成**声母 + 带声调韵母**两个 token。
//! 「小爱同学」→ `x iǎo ài t óng x ué @小爱同学`
//!
//! # 关键点：必须带声调
//!
//! 无声调拼音（`ji` 而不是 `jǐ`）**不在 token 表里**，模型无法匹配。
//! 声母表来自 tokens.txt 的实际内容（zh/ch/sh/y/w/r/j/q/x…），
//! 韵母必须保留声调符号。

use std::collections::HashSet;

/// 声母表
///
/// 按**最长优先**匹配（`zh`/`ch`/`sh` 必须先于 `z`/`c`/`s` 尝试）。
const INITIALS: &[&str] = &[
    "zh", "ch", "sh", "b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "r",
    "z", "c", "s", "y", "w",
];

/// 从 tokens.txt 读取模型的真实词表。
///
/// **为什么不硬编码韵母表**：模型的韵母写法与直觉差异很大——它用 `iàn`/`iāo`
/// （i + 韵母）而不是 `ian`/`ao`，还有 `áng`/`ǎng`/`ē` 等。硬编码一份表必然
/// 与某版模型对不上，导致「拼音转换成功但模型识别不出来」这种极难排查的问题。
/// 直接从模型词表读，**永远与模型一致**。
pub struct Vocab {
    /// 全部 token
    pub all: HashSet<String>,
    /// 声母集合
    pub initials: HashSet<String>,
    /// 韵母集合（去掉声母前缀后的部分）
    pub finals: HashSet<String>,
}

impl Vocab {
    /// 从 tokens.txt 加载词表。
    pub fn load(tokens_file: &std::path::Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(tokens_file)
            .map_err(|e| format!("读取 tokens.txt 失败: {e}"))?;
        Ok(Self::from_text(&text))
    }

    /// 从词表文本解析
    pub fn from_text(text: &str) -> Self {
        let mut all = HashSet::new();
        for line in text.lines() {
            if let Some(sym) = line.split_whitespace().next() {
                if !sym.is_empty() {
                    all.insert(sym.to_string());
                }
            }
        }

        // 声母 = 词表里存在的**辅音**声母
        //
        // 注意：`í` `ī` `ǐ` `ì` `ā` `ē` `ō` `ū` 这些虽然也是单字母，
        // 但它们是**零声母音节的韵母**，不是声母。若把它们当声母剥离，
        // `tíng` 会被错误拆成 `t` + `ing`（ing 不在词表）导致转换失败。
        let initials: HashSet<String> = INITIALS
            .iter()
            .filter(|i| all.contains(**i))
            .map(|i| i.to_string())
            .collect();

        // 韵母 = 全部 token 去掉声母前缀后的剩余部分
        //
        // 按**最长声母优先**剥离（`zhōng` → `ōng` 而非 `hōng`），
        // 且只有剥离后仍在词表里的才算韵母。
        let mut finals: HashSet<String> = HashSet::new();
        for tok in &all {
            if initials.contains(tok) {
                continue; // 纯声母 token（如 m/n）本身不是韵母
            }
            let mut stripped = false;
            for &init in INITIALS {
                if !initials.contains(init) {
                    continue;
                }
                if let Some(rest) = tok.strip_prefix(init) {
                    if !rest.is_empty() && all.contains(rest) {
                        finals.insert(rest.to_string());
                    }
                    stripped = true;
                    break;
                }
            }
            if !stripped {
                // 没被任何声母剥掉 → 整个 token 就是韵母
                finals.insert(tok.clone());
            }
        }

        Self {
            all,
            initials,
            finals,
        }
    }

    /// 是否是合法韵母
    pub fn is_final(&self, s: &str) -> bool {
        self.finals.contains(s)
    }

    /// 是否是合法声母
    pub fn is_initial(&self, s: &str) -> bool {
        self.initials.contains(s)
    }
}

/// 转换错误
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinyinTokenError {
    /// 字符没有拼音
    NoPinyin(char),
    /// 拼音无法拆成模型支持的声母+韵母
    Unsupported(String),
}

impl std::fmt::Display for PinyinTokenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PinyinTokenError::NoPinyin(c) => write!(f, "字符「{c}」没有拼音"),
            PinyinTokenError::Unsupported(p) => {
                write!(f, "拼音「{p}」无法拆成模型支持的声母+韵母")
            }
        }
    }
}

/// 把带声调的拼音音节拆成「声母 + 韵母」。
///
/// 例：`jǐ` → `("j", "ǐ")`，`ài` → `("", "ài")`（零声母）。
///
/// 用模型词表校验，避免「转换成功但模型认不出」。
fn split_syllable(pinyin: &str, vocab: &Vocab) -> Result<(String, String), PinyinTokenError> {
    let lower = pinyin.to_lowercase();

    // 尝试匹配声母（最长优先）
    for &init in INITIALS {
        if !vocab.is_initial(init) {
            continue;
        }
        if let Some(rest) = lower.strip_prefix(init) {
            if rest.is_empty() {
                // 整个音节就是声母（如 "m"、"n"），这类字不适用于 KWS
                return Err(PinyinTokenError::Unsupported(pinyin.to_string()));
            }
            if vocab.is_final(rest) {
                return Ok((init.to_string(), rest.to_string()));
            }
            // j/q/x + u → 模型用 ü 表示；y/w + u 同理
            if rest == "u" {
                let v: String = if init == "y" || init == "w" {
                    String::new()
                } else {
                    init.to_string()
                };
                if vocab.is_final("ü") {
                    return Ok((v, "ü".to_string()));
                }
            }
            return Err(PinyinTokenError::Unsupported(pinyin.to_string()));
        }
    }

    // 没有声母（零声母音节）：整个音节作为韵母
    if vocab.is_final(&lower) {
        return Ok((String::new(), lower));
    }

    Err(PinyinTokenError::Unsupported(pinyin.to_string()))
}
/// 把一个汉字转成 token 序列。
///
/// 例：`「小」` → `["x", "iǎo"]`
pub fn char_to_tokens(c: char, vocab: &Vocab) -> Result<Vec<String>, PinyinTokenError> {
    use pinyin::ToPinyin;

    let pinyin = c
        .to_pinyin()
        .map(|p| p.with_tone().to_string())
        .ok_or(PinyinTokenError::NoPinyin(c))?;

    let (initial, final_) = split_syllable(&pinyin, vocab)?;
    let mut out = Vec::new();
    if !initial.is_empty() {
        out.push(initial);
    }
    out.push(final_);
    Ok(out)
}

/// 把一个词转成 sherpa-onnx 的关键词行格式。
///
/// 例：`「小爱同学」` → `x iǎo ài t óng x ué @小爱同学`
///
/// - 中文按「声母 + 带声调韵母」拆分
/// - 英文保留原样（小写），由模型的英文词典处理
/// - 词中的空格替换为下划线（模型要求原词不含空格）
pub fn word_to_keyword_line(word: &str, vocab: &Vocab) -> Result<String, PinyinTokenError> {
    let mut tokens: Vec<String> = Vec::new();

    for ch in word.chars() {
        if ch.is_ascii_alphanumeric() {
            tokens.push(ch.to_ascii_lowercase().to_string());
        } else if ch == '_' {
            tokens.push("_".to_string());
        } else if is_cjk(ch) {
            tokens.extend(char_to_tokens(ch, vocab)?);
        }
        // 其他字符（空格、标点）跳过
    }

    if tokens.is_empty() {
        return Err(PinyinTokenError::Unsupported(word.to_string()));
    }

    // 原词里的空格换成下划线（模型要求）
    let display = word.replace(' ', "_");
    Ok(format!("{} @{display}", tokens.join(" ")))
}

/// 判断是否 CJK 字符
pub fn is_cjk(c: char) -> bool {
    let cp = c as u32;
    (0x4E00..=0x9FFF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0x20000..=0x2A6DF).contains(&cp)
}

/// 生成关键词缓冲区（多行，每行一个关键词）。
///
/// 格式与 sherpa-onnx 的 keywords.txt 一致：
/// `<token 序列> @<原词>`
pub fn build_keywords_buf(words: &[String], vocab: &Vocab) -> Result<String, PinyinTokenError> {
    let mut lines = Vec::new();
    for w in words {
        let trimmed = w.trim();
        if trimmed.is_empty() {
            continue;
        }
        match word_to_keyword_line(trimmed, vocab) {
            Ok(line) => lines.push(line),
            Err(e) => {
                eprintln!("[VoiceDrawer] 跳过无法转换的关键词「{trimmed}」: {e}");
            }
        }
    }
    Ok(lines.join("\n"))
}

/// 校验一批 token 是否都在模型的词表里。
///
/// 用于开发期排查：若返回缺失的 token，说明转换逻辑与模型不匹配。
pub fn validate_tokens(vocab: &Vocab, keywords: &[String]) -> Vec<String> {
    let mut missing = Vec::new();
    for w in keywords {
        if let Ok(line) = word_to_keyword_line(w, vocab) {
            for tok in line.split_whitespace() {
                if tok.starts_with('@') {
                    continue;
                }
                if !vocab.all.contains(tok) && !missing.contains(&tok.to_string()) {
                    missing.push(tok.to_string());
                }
            }
        }
    }
    missing
}
#[cfg(test)]
mod tests {
    use super::*;

    /// 真实模型的 tokens.txt 全文（用于测试转换结果）
    ///
    /// 取自 sherpa-onnx-kws-zipformer-zh-en-3M 的 tokens.txt，
    /// 共 227 个 token。测试用真实词表而非手写样本，避免样本不全导致误判。
    const REAL_TOKENS: &str = include_str!("../../testdata/kws_tokens.txt");
    fn vocab() -> Vocab {
        Vocab::from_text(REAL_TOKENS)
    }

    #[test]
    fn splits_initial_and_final() {
        let v = vocab();
        assert_eq!(split_syllable("jǐ", &v).unwrap(), ("j".into(), "ǐ".into()));
        assert_eq!(
            split_syllable("zhōng", &v).unwrap(),
            ("zh".into(), "ōng".into())
        );
        assert_eq!(split_syllable("ài", &v).unwrap(), ("".into(), "ài".into()));
    }

    #[test]
    fn splits_model_style_finals() {
        let v = vocab();
        // 模型用 iàn / iāo / āi 这类写法，不是 ian / ao / ai
        assert_eq!(
            split_syllable("xiàn", &v).unwrap(),
            ("x".into(), "iàn".into())
        );
        assert_eq!(
            split_syllable("xiǎo", &v).unwrap(),
            ("x".into(), "iǎo".into())
        );
        assert_eq!(
            split_syllable("kāi", &v).unwrap(),
            ("k".into(), "āi".into())
        );
    }

    #[test]
    fn char_to_tokens_xiao() {
        let v = vocab();
        assert_eq!(char_to_tokens('小', &v).unwrap(), vec!["x", "iǎo"]);
    }

    #[test]
    fn char_to_tokens_ai() {
        let v = vocab();
        // 「爱」是零声母音节 → 只有韵母 token
        assert_eq!(char_to_tokens('爱', &v).unwrap(), vec!["ài"]);
    }

    #[test]
    fn word_line_format_matches_model() {
        let v = vocab();
        let line = word_to_keyword_line("小爱同学", &v).unwrap();
        assert_eq!(line, "x iǎo ài t óng x ué @小爱同学");
        // 与模型自带 keywords.txt 的那一行逐字符一致
    }

    #[test]
    fn word_line_keeps_at_and_original() {
        let v = vocab();
        let line = word_to_keyword_line("你好军哥", &v).unwrap();
        assert_eq!(line, "n ǐ h ǎo j ūn g ē @你好军哥");
    }

    #[test]
    fn command_words_convert() {
        let v = vocab();
        for w in ["开始", "结束", "暂停", "继续"] {
            let line = word_to_keyword_line(w, &v).unwrap();
            assert!(line.ends_with(&format!("@{w}")), "{w} -> {line}");
        }
    }

    #[test]
    fn all_tokens_exist_in_model_vocab() {
        let v = vocab();
        let words: Vec<String> = [
            "小爱同学",
            "你好军哥",
            "小米小米",
            "林美丽",
            "开始",
            "结束",
            "暂停",
            "继续",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let missing = validate_tokens(&v, &words);
        assert!(missing.is_empty(), "缺失 token: {missing:?}");
    }

    #[test]
    fn english_preserved_lowercase() {
        let v = vocab();
        let line = word_to_keyword_line("hello", &v).unwrap();
        assert_eq!(line, "h e l l o @hello");
    }

    #[test]
    fn space_replaced_in_display() {
        let v = vocab();
        let line = word_to_keyword_line("hello world", &v).unwrap();
        assert!(line.ends_with("@hello_world"));
    }

    #[test]
    fn non_pinyin_char_rejected() {
        let v = vocab();
        assert!(char_to_tokens('🎤', &v).is_err());
    }

    #[test]
    fn keywords_buf_multiple_lines() {
        let v = vocab();
        let buf = build_keywords_buf(&["开始".into(), "结束".into()], &v).unwrap();
        assert_eq!(buf.lines().count(), 2);
        assert!(buf.contains("@开始"));
        assert!(buf.contains("@结束"));
    }
}
