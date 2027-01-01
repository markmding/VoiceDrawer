//! VoiceDrawer · 声屉 —— 隐藏水印
//!
//! 与 Story Drawer / 故屉 同一纪律：界面不可见，但可提取验证作者身份。
//!
//! - `/api/health` 的 `watermark` 字段
//! - 响应头 `X-StoryDrawer-Watermark`
//! - 构建产物 index.html 的隐藏 meta 与 JS 字面量
//!
//! **种子字符串必须与前端 `src/lib/brand.ts` 逐字符一致**，
//! 否则启动自检会失败并拒绝启动。

use sha2::{Digest, Sha256};

/// 水印种子（必须与 src/lib/brand.ts 的 `watermarkSeed` 一致）
pub const WATERMARK_SEED: &str = "VoiceDrawer/声屉|MARK#EZVE.COM";

/// 作者标记
pub const AUTHOR_MARK: &str = "MARK#EZVE.COM";

/// 响应头名
pub const WATERMARK_HEADER: &str = "X-StoryDrawer-Watermark";

/// 计算水印签名：sha256(seed) 的前 24 位十六进制
pub fn watermark_signature() -> String {
    let digest = Sha256::digest(WATERMARK_SEED.as_bytes());
    let hex = format!("{:x}", digest);
    hex[..24].to_string()
}

/// 期望的签名常量。改动种子时必须同步更新。
pub const EXPECTED_SIGNATURE: &str = "445bd5617bc9ae34081ae7a3";

/// 启动自检：签名不匹配说明前后端种子漂移，拒绝启动。
pub fn verify() -> Result<(), String> {
    let actual = watermark_signature();
    if actual != EXPECTED_SIGNATURE {
        return Err(format!(
            "水印签名校验失败：期望 {EXPECTED_SIGNATURE}，实际 {actual}。\
             请检查 src-tauri/src/watermark.rs 与 src/lib/brand.ts 的种子是否一致。"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_matches_expected() {
        assert_eq!(watermark_signature(), EXPECTED_SIGNATURE);
    }

    #[test]
    fn signature_is_24_hex_chars() {
        let s = watermark_signature();
        assert_eq!(s.len(), 24);
        assert!(s.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn verify_passes() {
        verify().expect("水印签名应校验通过");
    }
}
