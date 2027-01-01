// Página do editor (EditorPage.svelte) —— português
//
// Identificadores técnicos (Markdown / ASR / PDF / DOCX, …) são mantidos como estão.
export const editor: Record<string, string> = {
  // ── Estado vazio e carregamento ──
  "editor.noTranscriptSelected": "Selecione uma transcrição em \"Transcrições\".",
  "editor.goToLibrary": "Ir para transcrições",
  "editor.loading": "Carregando…",

  // ── Barra de ferramentas ──
  "editor.back": "Voltar",
  "editor.unsavedLeave":
    "Esta transcrição ainda não foi salva. Sair mesmo assim e perder as alterações não salvas?",
  "editor.leaveAnyway": "Descartar e sair",
  "editor.saving": "Salvando…",
  "editor.savedAt": "Salvo em {time}",
  "editor.edited": "Editado",
  "editor.notModified": "Não modificado",
  "editor.editMode": "Editar",
  "editor.previewMode": "Visualizar",
  "editor.rawAsr": "Transcrição original",
  "editor.exportPlugin": "Plugin de exportação",
  "editor.exportPluginNone": "Estilo padrão",
  "editor.exportFormat": "Formato de exportação",
  "editor.exportAction": "Exportar",
  "editor.exporting": "Exportando…",
  "editor.exportNeedsPandoc": "pandoc não encontrado: apenas Markdown pode ser exportado.",
  "editor.editBaseStale": "A transcrição mudou desde que este rascunho foi salvo. Revise antes de polir novamente.",

  // ── Painel do ASR original ──
  "editor.rawAsrPanelTitle": "Texto original da transcrição (base somente leitura, nunca sobrescrita pelo polimento)",

  // ── Ações e dicas ──
  "editor.renameTitlePrompt": "Novo título",
  "editor.exportedTo": "Exportado para {path}",
  "editor.exportedWithWarnings": "Exportado para {path}, com estes avisos:",
  "editor.polish": "Polir",
  "editor.polishQueued": "Na fila para polimento — o editor será atualizado quando concluir",
  "editor.polishFailed": "Falha ao polir",
  "editor.source.raw": "Transcrição original",
  "editor.source.polished": "Atas",
  "editor.source.edit": "Rascunho editado",
};
