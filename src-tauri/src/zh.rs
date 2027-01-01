//! 繁转简（OpenCC T2s）
//!
//! whisper 的中文识别结果常常是繁体（训练语料所致），直接落库会让
//! 「简体界面 + 繁体文稿」长期并存，检索与阅读都别扭。这里用纯 Rust 的
//! OpenCC 实现做 T2s 转换 —— 词典内嵌在 crate 里，不引入任何外部可执行文件，
//! 也不违反「主程序不捆绑外部二进制」的约束。
//!
//! **调用方负责决定要不要转**：日文里的汉字（東 / 學）也在 T2s 的映射表里，
//! 对日文文稿无条件转换会改坏正文。业务侧的判断见 [`crate::pipeline`]：
//! 只有「开启了简繁转换」且「识别语言是中文」时才调用。

use std::borrow::Cow;
use std::sync::OnceLock;

use ferrous_opencc::OpenCC;
use ferrous_opencc::config::BuiltinConfig;

/// 转换器初始化一次即可：词典是内嵌的静态数据，构建完成后可并发只读共享
/// （`ConversionChain` 内部只有 `Vec<Arc<dyn Dictionary + Send + Sync>>`）。
fn converter() -> Option<&'static OpenCC> {
    static CONVERTER: OnceLock<Option<OpenCC>> = OnceLock::new();
    CONVERTER
        .get_or_init(|| match OpenCC::from_config(BuiltinConfig::T2s) {
            Ok(conv) => Some(conv),
            Err(e) => {
                // 初始化失败不阻断转写：日志记一笔，原文照常入库
                eprintln!("繁转简初始化失败，将保留原文: {e}");
                None
            }
        })
        .as_ref()
}

/// 繁体 → 简体。
///
/// - 文本为空、或转换器初始化失败：原样返回（借用，不分配）
/// - 转换结果与原文相同（英文 / 数字 / 标点 / 本就是简体）：仍返回借用
///
/// 幂等：对已转换过的文本再转一次结果不变。
pub fn to_simplified(text: &str) -> Cow<'_, str> {
    if text.is_empty() {
        return Cow::Borrowed(text);
    }
    let Some(conv) = converter() else {
        return Cow::Borrowed(text);
    };
    let converted = conv.convert(text);
    if converted == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(converted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_traditional_to_simplified() {
        assert_eq!(to_simplified("開放中文轉換"), "开放中文转换");
        assert_eq!(
            to_simplified("會議記錄已經整理完成，請查閱。"),
            "会议记录已经整理完成，请查阅。"
        );
    }

    #[test]
    fn non_chinese_text_is_unchanged() {
        // 英文、数字、标点都不该被碰到
        let input = "VoiceDrawer 0.6.0 — meeting #12 (2026-11-27)";
        assert_eq!(to_simplified(input), input);
    }

    #[test]
    fn simplified_input_is_stable() {
        let input = "会议记录已经整理完成";
        assert_eq!(to_simplified(input), input);
    }

    #[test]
    fn conversion_is_idempotent() {
        let once = to_simplified("這裡有個問題：為什麼是繁體？").into_owned();
        let twice = to_simplified(&once).into_owned();
        assert_eq!(once, twice);
    }

    #[test]
    fn empty_string_is_borrowed_unchanged() {
        assert_eq!(to_simplified(""), "");
    }
}
