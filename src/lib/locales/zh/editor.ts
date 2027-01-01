// 文稿编辑页（EditorPage.svelte）的界面文案 —— 简体中文
//
// 技术标识（Markdown / ASR / PDF / DOCX 等）保留原文，不翻译。
export const editor: Record<string, string> = {
  // ── 空状态与加载 ──
  "editor.noTranscriptSelected": "请从「文稿库」选择一篇文稿。",
  "editor.goToLibrary": "去文稿库",
  "editor.loading": "加载中…",

  // ── 工具栏 ──
  "editor.back": "返回",
  "editor.unsavedLeave":
    "这篇文稿还没保存成功，仍要离开吗？未保存的修改会丢失。",
  "editor.leaveAnyway": "放弃修改并离开",
  "editor.saving": "保存中…",
  "editor.savedAt": "已保存 {time}",
  "editor.edited": "已编辑",
  "editor.notModified": "未修改",
  "editor.editMode": "编辑",
  "editor.previewMode": "预览",
  "editor.rawAsr": "原始转写",
  "editor.exportPlugin": "导出插件",
  "editor.exportPluginNone": "默认样式",
  "editor.exportFormat": "导出格式",
  "editor.exportAction": "导出",
  "editor.exporting": "导出中…",
  "editor.exportNeedsPandoc": "未检测到 pandoc：只能导出 Markdown。",
  "editor.editBaseStale": "转写已更新：这份手稿基于旧转写，重新整理前请核对内容。",

  // ── 原始 ASR 面板 ──
  "editor.rawAsrPanelTitle": "原始转写文本（只读基准，不会被润色覆盖）",

  // ── 操作与提示 ──
  "editor.renameTitlePrompt": "新标题",
  "editor.exportedTo": "已导出到 {path}",
  "editor.exportedWithWarnings": "已导出到 {path}，但存在以下警告：",
  "editor.polish": "润色",
  "editor.polishQueued": "已加入润色队列，完成后自动刷新",
  "editor.polishFailed": "润色失败",
  "editor.source.raw": "原始转写",
  "editor.source.polished": "纪要稿",
  "editor.source.edit": "编辑稿",
};
