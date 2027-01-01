// Editor page (EditorPage.svelte) UI strings —— Spanish
//
// Technical identifiers (Markdown / ASR / PDF / DOCX, …) are kept verbatim.
export const editor: Record<string, string> = {
  // ── Empty state and loading ──
  "editor.noTranscriptSelected": "Selecciona una transcripción en «Documentos».",
  "editor.goToLibrary": "Ir a transcripciones",
  "editor.loading": "Cargando…",

  // ── Toolbar ──
  "editor.back": "Atrás",
  "editor.unsavedLeave":
    "Esta transcripción aún no se ha guardado. ¿Salir de todos modos y perder los cambios sin guardar?",
  "editor.leaveAnyway": "Descartar y salir",
  "editor.saving": "Guardando…",
  "editor.savedAt": "Guardado a las {time}",
  "editor.edited": "Editado",
  "editor.notModified": "Sin modificar",
  "editor.editMode": "Editar",
  "editor.previewMode": "Vista previa",
  "editor.rawAsr": "Transcripción original",
  "editor.exportPlugin": "Complemento de exportación",
  "editor.exportPluginNone": "Estilo predeterminado",
  "editor.exportFormat": "Formato de exportación",
  "editor.exportAction": "Exportar",
  "editor.exporting": "Exportando…",
  "editor.exportNeedsPandoc": "No se encontró pandoc: solo se puede exportar en Markdown.",
  "editor.editBaseStale": "La transcripción ha cambiado desde que se guardó este borrador. Revísala antes de volver a pulirla.",

  // ── Raw ASR panel ──
  "editor.rawAsrPanelTitle": "Texto original de la transcripción (base de solo lectura; el pulido nunca lo sobrescribe)",

  // ── Actions and hints ──
  "editor.renameTitlePrompt": "Nuevo título",
  "editor.exportedTo": "Exportado a {path}",
  "editor.exportedWithWarnings": "Exportado a {path}, con estas advertencias:",
  "editor.polish": "Pulir",
  "editor.polishQueued": "En cola para pulir; el editor se actualizará al terminar",
  "editor.polishFailed": "Error al pulir",
  "editor.source.raw": "Transcripción original",
  "editor.source.polished": "Acta",
  "editor.source.edit": "Borrador editado",
};
