// Editor page (EditorPage.svelte) UI strings —— German
//
// Technical identifiers (Markdown / ASR / PDF / DOCX, …) are kept verbatim.
export const editor: Record<string, string> = {
  // ── Empty state and loading ──
  "editor.noTranscriptSelected": "Wählen Sie ein Transkript unter „Dokumente“ aus.",
  "editor.goToLibrary": "Zu den Transkripten",
  "editor.loading": "Wird geladen…",

  // ── Toolbar ──
  "editor.back": "Zurück",
  "editor.unsavedLeave":
    "Dieses Transkript wurde noch nicht gespeichert. Trotzdem verlassen und die ungespeicherten Änderungen verwerfen?",
  "editor.leaveAnyway": "Verwerfen und verlassen",
  "editor.saving": "Wird gespeichert…",
  "editor.savedAt": "Gespeichert: {time}",
  "editor.edited": "Bearbeitet",
  "editor.notModified": "Nicht geändert",
  "editor.editMode": "Bearbeiten",
  "editor.previewMode": "Vorschau",
  "editor.rawAsr": "Originaltranskript",
  "editor.exportPlugin": "Export-Plugin",
  "editor.exportPluginNone": "Standardstil",
  "editor.exportFormat": "Exportformat",
  "editor.exportAction": "Exportieren",
  "editor.exporting": "Wird exportiert…",
  "editor.exportNeedsPandoc": "pandoc nicht gefunden: Nur Markdown kann exportiert werden.",
  "editor.editBaseStale": "Das Transkript wurde seit dem Speichern dieses Entwurfs geändert. Prüfen Sie es, bevor Sie es erneut überarbeiten.",

  // ── Raw ASR panel ──
  "editor.rawAsrPanelTitle": "Originaltext des Transkripts (schreibgeschützte Referenz, wird beim Überarbeiten nie überschrieben)",

  // ── Actions and hints ──
  "editor.renameTitlePrompt": "Neuer Titel",
  "editor.exportedTo": "Exportiert nach {path}",
  "editor.exportedWithWarnings": "Exportiert nach {path}, mit folgenden Warnungen:",
  "editor.polish": "Überarbeiten",
  "editor.polishQueued": "Zur Überarbeitung eingereiht – der Editor wird danach aktualisiert",
  "editor.polishFailed": "Überarbeiten fehlgeschlagen",
  "editor.source.raw": "Originaltranskript",
  "editor.source.polished": "Protokolle",
  "editor.source.edit": "Bearbeiteter Entwurf",
};
