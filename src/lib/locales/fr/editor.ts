// Editor page (EditorPage.svelte) UI strings —— French
//
// Technical identifiers (Markdown / ASR / PDF / DOCX, …) are kept verbatim.
export const editor: Record<string, string> = {
  // ── Empty state and loading ──
  "editor.noTranscriptSelected": "Sélectionnez une transcription dans « Documents ».",
  "editor.goToLibrary": "Aller aux transcriptions",
  "editor.loading": "Chargement…",

  // ── Toolbar ──
  "editor.back": "Retour",
  "editor.unsavedLeave":
    "Cette transcription n'a pas encore été enregistrée. Quitter quand même et perdre les modifications non enregistrées ?",
  "editor.leaveAnyway": "Abandonner et quitter",
  "editor.saving": "Enregistrement…",
  "editor.savedAt": "Enregistré {time}",
  "editor.edited": "Modifié",
  "editor.notModified": "Non modifié",
  "editor.editMode": "Modifier",
  "editor.previewMode": "Aperçu",
  "editor.rawAsr": "Transcription originale",
  "editor.exportPlugin": "Plugin d'export",
  "editor.exportPluginNone": "Style par défaut",
  "editor.exportFormat": "Format d'export",
  "editor.exportAction": "Exporter",
  "editor.exporting": "Export en cours…",
  "editor.exportNeedsPandoc": "pandoc introuvable : seul le format Markdown peut être exporté.",
  "editor.editBaseStale": "La transcription a changé depuis l'enregistrement de ce brouillon. Relisez-la avant de la peaufiner à nouveau.",

  // ── Raw ASR panel ──
  "editor.rawAsrPanelTitle": "Texte de transcription original (référence en lecture seule, jamais écrasé par le peaufinage)",

  // ── Actions and hints ──
  "editor.renameTitlePrompt": "Nouveau titre",
  "editor.exportedTo": "Exporté vers {path}",
  "editor.exportedWithWarnings": "Exporté vers {path}, avec ces avertissements :",
  "editor.polish": "Peaufiner",
  "editor.polishQueued": "Ajouté à la file de peaufinage — l'éditeur s'actualisera une fois terminé",
  "editor.polishFailed": "Échec du peaufinage",
  "editor.source.raw": "Transcription originale",
  "editor.source.polished": "Compte rendu",
  "editor.source.edit": "Brouillon modifié",
};
