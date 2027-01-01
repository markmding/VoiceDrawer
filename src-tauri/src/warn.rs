//! 用户可见提示与命令错误的稳定错误码
//!
//! 后端不拼人类可读句子：日志保持语言中立，界面文案由前端按当前界面语言
//! 翻译。每个码只带稳定 `code` 与插值 `params`：
//!
//! - [`UserNotice`]：警告 / 提示（词典键 `notice.<code>`）
//! - [`AppError`]：命令错误（词典键 `error.<code>`，`message` 作为原始细节兜底）
//!
//! **不要把这些码翻译成中文**：改文案只改前端词典；改码等于破坏前端映射。
//! 新增码时同步四份词典，并加到 `src/lib/warnings.svelte.ts` 的映射表里。

use std::collections::BTreeMap;

/// 一条用户可见提示
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UserNotice {
    /// 稳定错误码，对应前端词典 `notice.<code>`
    pub code: String,
    /// 词典里的插值参数（数量、路径、原始错误文本等）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
}

impl UserNotice {
    /// 新建一条提示
    pub fn new(code: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            params: BTreeMap::new(),
        }
    }

    /// 追加一个插值参数
    pub fn param(mut self, key: &str, value: impl Into<String>) -> Self {
        self.params.insert(key.to_string(), value.into());
        self
    }
}

/// 命令错误：带稳定 code，前端按当前语言渲染；`message` 保留原始细节。
///
/// 没有登记 code 的错误用 `"error"`，前端原样显示 `message` —— 这样把
/// 某个命令从 `String` 换成 `AppError` 不会改变未迁移部分的显示效果。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppError {
    /// 稳定错误码，对应前端词典 `error.<code>`
    pub code: String,
    /// 词典里的插值参数
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, String>,
    /// 原始错误文本（日志 / 词典缺失时兜底）
    pub message: String,
}

impl AppError {
    /// 新建一条带码的错误
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            params: BTreeMap::new(),
            message: message.into(),
        }
    }

    /// 追加一个插值参数
    pub fn param(mut self, key: &str, value: impl Into<String>) -> Self {
        self.params.insert(key.to_string(), value.into());
        self
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}

impl From<String> for AppError {
    fn from(message: String) -> Self {
        Self::new("error", message)
    }
}

impl From<&str> for AppError {
    fn from(message: &str) -> Self {
        Self::new("error", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_are_optional_and_roundtrip() {
        let plain = UserNotice::new("config.migrated");
        let json = serde_json::to_string(&plain).unwrap();
        assert!(!json.contains("params"), "没有参数时不要输出空对象: {json}");

        let with = UserNotice::new("config.parseFailed").param("error", "EOF");
        let back: UserNotice =
            serde_json::from_str(&serde_json::to_string(&with).unwrap()).unwrap();
        assert_eq!(back, with);
        assert_eq!(back.params.get("error").map(String::as_str), Some("EOF"));
    }

    #[test]
    fn app_error_from_string_keeps_message() {
        let e: AppError = "原始错误".to_string().into();
        assert_eq!(e.code, "error");
        assert!(e.params.is_empty());
        assert_eq!(e.to_string(), "原始错误");

        let tagged = AppError::new("library.pathMissing", "目录不存在").param("path", "D:/rec");
        let json = serde_json::to_string(&tagged).unwrap();
        assert!(json.contains("\"code\":\"library.pathMissing\""));
        assert!(json.contains("\"path\":\"D:/rec\""));
    }
}
