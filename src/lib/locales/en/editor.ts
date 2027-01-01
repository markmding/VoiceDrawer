// Editor page (EditorPage.svelte) UI strings —— English
//
// Technical identifiers (Markdown / ASR / PDF / DOCX, …) are kept verbatim.
export const editor: Record<string, string> = {
  // ── Empty state and loading ──
  "editor.noTranscriptSelected": "Select a transcript from \"Transcripts\".",
  "editor.goToLibrary": "Go to transcripts",
  "editor.loading": "Loading…",

  // ── Toolbar ──
  "editor.back": "Back",
  "editor.unsavedLeave":
    "This transcript has not been saved yet. Leave anyway and lose the unsaved changes?",
  "editor.leaveAnyway": "Discard and leave",
  "editor.saving": "Saving…",
  "editor.savedAt": "Saved {time}",
  "editor.edited": "Edited",
  "editor.notModified": "Not modified",
  "editor.editMode": "Edit",
  "editor.previewMode": "Preview",
  "editor.rawAsr": "Original transcript",
  "editor.exportPlugin": "Export plugin",
  "editor.exportPluginNone": "Default style",
  "editor.exportFormat": "Export format",
  "editor.exportAction": "Export",
  "editor.exporting": "Exporting…",
  "editor.exportNeedsPandoc": "pandoc not found: only Markdown can be exported.",
  "editor.editBaseStale": "The transcript has changed since this draft was saved. Review it before re-polishing.",

  // ── Raw ASR panel ──
  "editor.rawAsrPanelTitle": "Original transcript text (read-only baseline, never overwritten by polishing)",

  // ── Actions and hints ──
  "editor.renameTitlePrompt": "New title",
  "editor.exportedTo": "Exported to {path}",
  "editor.exportedWithWarnings": "Exported to {path}, with these warnings:",
  "editor.polish": "Polish",
  "editor.polishQueued": "Queued for polishing — the editor will refresh when done",
  "editor.polishFailed": "Polishing failed",
  "editor.source.raw": "Original transcript",
  "editor.source.polished": "Minutes",
  "editor.source.edit": "Edited draft",
};
