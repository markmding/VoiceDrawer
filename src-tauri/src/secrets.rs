//! VoiceDrawer · 声屉 —— 密钥链
//!
//! API Key 只写入系统原生凭据存储：
//!
//! - Windows：Credential Manager
//! - macOS：Keychain
//! - Linux：Secret Service（GNOME Keyring / KWallet）
//!
//! **不启用可能落盘的明文 store**（如 sqlite store）。Linux 上没有 Secret
//! Service 时返回明确错误，由用户决定是否改用其他方式，而不是静默把密钥
//! 写到磁盘上。
//!
//! 密钥在密钥链中的账号名由配置里的 `api_key_ref` 指定（如 `asr.default`、
//! `llm.default`），配置文件中**只有这个引用标识，没有密钥本身**。

use keyring::{Entry, Error as KeyringError};

use crate::paths;

/// 密钥存储错误
#[derive(Debug)]
pub enum SecretError {
    /// 密钥不存在
    NotFound,
    /// 平台不支持或后端不可用
    Unavailable(String),
    /// 其他 IO 错误
    Io(String),
}

impl std::fmt::Display for SecretError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SecretError::NotFound => write!(f, "未找到密钥"),
            SecretError::Unavailable(m) => write!(f, "系统密钥链不可用: {m}"),
            SecretError::Io(m) => write!(f, "密钥链操作失败: {m}"),
        }
    }
}

impl std::error::Error for SecretError {}

impl SecretError {
    /// 转成带稳定 code 的命令错误（前端按界面语言渲染）。
    ///
    /// 密钥链的失败原因（平台差异、Linux 缺 Secret Service、编码问题）保留在
    /// `detail` 参数里，供词典句子追加上去。
    pub fn to_app_error(&self) -> crate::warn::AppError {
        match self {
            SecretError::NotFound => crate::warn::AppError::new("secret.notFound", "未找到密钥"),
            SecretError::Unavailable(m) => {
                crate::warn::AppError::new("secret.unavailable", format!("系统密钥链不可用: {m}"))
                    .param("detail", m.clone())
            }
            SecretError::Io(m) => {
                crate::warn::AppError::new("secret.failed", format!("密钥链操作失败: {m}"))
                    .param("detail", m.clone())
            }
        }
    }
}

fn entry(account: &str) -> Result<Entry, SecretError> {
    Entry::new(&paths::keyring_service(), account).map_err(|e| map_error(e, "创建密钥条目失败"))
}

fn map_error(e: KeyringError, ctx: &str) -> SecretError {
    match e {
        KeyringError::NoEntry => SecretError::NotFound,
        KeyringError::PlatformFailure(err) => {
            // Linux 上没有 Secret Service 时会走到这里
            let msg = err.to_string();
            if msg.contains("No such interface")
                || msg.contains("org.freedesktop.secrets")
                || msg.contains("secret service")
                || msg.contains("Secret Service")
            {
                SecretError::Unavailable(format!(
                    "{ctx}: 系统未提供 Secret Service（Linux 需安装并解锁 GNOME Keyring 或 KWallet）"
                ))
            } else {
                SecretError::Unavailable(format!("{ctx}: {msg}"))
            }
        }
        KeyringError::Ambiguous(_) => {
            SecretError::Unavailable(format!("{ctx}: 密钥链中存在多个同名条目"))
        }
        KeyringError::BadEncoding(_) => SecretError::Io(format!("{ctx}: 密钥编码无效")),
        other => SecretError::Io(format!("{ctx}: {other}")),
    }
}

/// 写入密钥。
pub fn set_secret(account: &str, value: &str) -> Result<(), SecretError> {
    let e = entry(account)?;
    e.set_password(value)
        .map_err(|err| map_error(err, "写入密钥失败"))
}

/// 读取密钥。
pub fn get_secret(account: &str) -> Result<String, SecretError> {
    let e = entry(account)?;
    e.get_password()
        .map_err(|err| map_error(err, "读取密钥失败"))
}

/// 删除密钥。
pub fn delete_secret(account: &str) -> Result<(), SecretError> {
    let e = entry(account)?;
    e.delete_credential()
        .map_err(|err| map_error(err, "删除密钥失败"))
}

/// 检查密钥是否存在。
pub fn has_secret(account: &str) -> bool {
    get_secret(account).is_ok()
}

/// 密钥链可用性诊断（用于设置页展示）。
pub fn probe() -> Result<(), String> {
    match entry("__probe__") {
        Ok(_) => Ok(()),
        Err(SecretError::Unavailable(m)) => Err(m),
        Err(e) => Err(e.to_string()),
    }
}

/// 从配置读取密钥；缺失时返回 `None` 而非报错（调用方决定是否提示）。
pub fn resolve_optional(account: &str) -> Option<String> {
    get_secret(account).ok().filter(|s| !s.trim().is_empty())
}

/// 从配置读取密钥；缺失时返回错误。
pub fn resolve(account: &str) -> Result<String, String> {
    match get_secret(account) {
        Ok(s) if !s.trim().is_empty() => Ok(s),
        Ok(_) => Err(format!("密钥 `{account}` 为空")),
        Err(SecretError::NotFound) => Err(format!("未设置密钥 `{account}`，请在设置中填写")),
        Err(e) => Err(e.to_string()),
    }
}

/// 脱敏显示密钥（设置页展示用）。
///
/// 只显示首尾各 4 个字符，长度不足时全部打码。
pub fn mask(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 8 {
        return "•".repeat(chars.len().max(4));
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}{}{tail}", "•".repeat(8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_hides_middle() {
        assert_eq!(mask("sk-1234567890abcdef"), "sk-1••••••••cdef");
    }

    #[test]
    fn mask_short_value_fully_hidden() {
        let out = mask("short");
        assert!(!out.contains('s'));
        assert!(!out.contains('t'));
    }

    #[test]
    fn mask_empty_value() {
        assert_eq!(mask(""), "••••");
    }

    #[test]
    fn missing_secret_is_not_found() {
        // 用一个几乎不可能存在的账号名测试
        match get_secret("voicedrawer.test.definitely.missing") {
            Err(SecretError::NotFound) => {}
            Err(SecretError::Unavailable(_)) => {}
            other => panic!("不应返回 Ok，实际: {other:?}"),
        }
    }

    #[test]
    fn resolve_reports_missing_key() {
        let err = resolve("voicedrawer.test.definitely.missing").unwrap_err();
        assert!(err.contains("未设置密钥") || err.contains("系统密钥链不可用"));
    }
}
