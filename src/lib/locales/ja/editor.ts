// 文稿編集ページ（EditorPage.svelte）のUI文言 —— 日本語
//
// 技術識別子（Markdown / ASR / PDF / DOCX など）は原文のまま保持し、翻訳しません。
export const editor: Record<string, string> = {
  // ── 空の状態と読み込み ──
  "editor.noTranscriptSelected": "「文稿ライブラリ」から文稿を選択してください。",
  "editor.goToLibrary": "文稿ライブラリへ",
  "editor.loading": "読み込み中…",

  // ── ツールバー ──
  "editor.back": "戻る",
  "editor.unsavedLeave":
    "この原稿はまだ保存できていません。未保存の変更を破棄して移動しますか？",
  "editor.leaveAnyway": "変更を破棄して移動",
  "editor.saving": "保存中…",
  "editor.savedAt": "{time} に保存しました",
  "editor.edited": "編集済み",
  "editor.notModified": "未変更",
  "editor.editMode": "編集",
  "editor.previewMode": "プレビュー",
  "editor.rawAsr": "元の書き起こし",
  "editor.exportPlugin": "エクスポートプラグイン",
  "editor.exportPluginNone": "既定スタイル",
  "editor.exportFormat": "書き出し形式",
  "editor.exportAction": "書き出す",
  "editor.exporting": "書き出し中…",
  "editor.exportNeedsPandoc": "pandoc が見つかりません。Markdown のみ書き出せます。",
  "editor.editBaseStale": "転写が更新されました。この下書きは以前の転写に基づいています。整理し直す前に内容を確認してください。",

  // ── 生の ASR パネル ──
  "editor.rawAsrPanelTitle":
    "生の ASR テキスト（読み取り専用の基準。整文処理で上書きされることはありません）",

  // ── 操作と通知 ──
  "editor.renameTitlePrompt": "新しいタイトル",
  "editor.exportedTo": "{path} にエクスポートしました",
  "editor.exportedWithWarnings": "{path} にエクスポートしましたが、警告があります：",
  "editor.polish": "推敲",
  "editor.polishQueued": "推敲キューに追加しました。完了後に自動で更新されます",
  "editor.polishFailed": "推敲に失敗しました",
  "editor.source.raw": "元の書き起こし",
  "editor.source.polished": "議事録",
  "editor.source.edit": "編集稿",
};
