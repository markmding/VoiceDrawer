/**
 * VoiceDrawer · 声屉 —— 品牌常量
 *
 * 家族标识与 Story Drawer / 故屉 保持一致：
 *   Story Drawer / 故屉   →  几屉旧文，半匣思绪。
 *   VoiceDrawer / 声屉    →  几屉旧文，半匣思绪。
 *
 * 水印种子与签名由 src-tauri/src/watermark.rs 持有，
 * 两处种子字符串必须逐字符一致，否则启动自检会失败。
 */

export const BRAND = {
  /** 英文产品名 */
  name: "VoiceDrawer",
  /** 中文产品名 */
  nameZh: "声屉",
  /** 家族口号 */
  slogan: "几屉旧文，半匣思绪。",
  /** 作者 */
  author: "EZVE",
  /** 反馈邮箱（关于页「赞助与建议」展示，替代作者署名） */
  feedbackEmail: "MARK@EZVE.COM",
  /** 隐藏水印标记 */
  authorMark: "MARK#EZVE.COM",
  /** 水印种子（必须与 src-tauri/src/watermark.rs 一致） */
  watermarkSeed: "VoiceDrawer/声屉|MARK#EZVE.COM",
  /** 水印签名 sha256 前 24 位 */
  watermarkSignature: "445bd5617bc9ae34081ae7a3",
} as const;

/** 完整品牌名，如「VoiceDrawer / 声屉」 */
export const BRAND_FULL = `${BRAND.name} / ${BRAND.nameZh}`;

/** 页面标题 */
export const APP_TITLE = `${BRAND.name} ${BRAND.nameZh}`;

/**
 * 构建期注入隐藏水印（构建脚本会替换此处占位符）。
 * 与 Story Drawer 同一纪律：界面不可见，但可提取验证作者身份。
 */
export const WATERMARK_MARKER = BRAND.authorMark;
