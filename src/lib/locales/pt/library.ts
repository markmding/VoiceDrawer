// Textos da interface da página da biblioteca —— português
export const library: Record<string, string> = {
  // ── Títulos de seção ──
  "library.section.libraries": "Bibliotecas",
  "library.section.recordings": "Gravações ({n})",

  // ── Colunas da tabela ──
  "library.column.name": "Nome",
  "library.column.path": "Caminho",
  "library.column.status": "Status",
  "library.column.lastScan": "Última verificação",
  "library.column.title": "Título",
  "library.column.fileType": "Tipo",
  "library.column.duration": "Duração",
  "library.column.created": "Adicionado",

  // ── Ações ──
  "library.action.add": "Adicionar",
  "library.action.addFolder": "Adicionar pasta",
  "library.action.remove": "Excluir",
  "library.action.scan": "Verificar",
  "library.action.scanning": "Verificando…",
  "library.action.start": "Transcrever com um clique",
  "library.action.stop": "Parar",
  "library.action.transcribe": "Transcrever",
  "library.action.retranscribe": "Transcrever novamente",
  "library.action.transcribing": "Transcrição em andamento, aguarde",
  "library.action.chooseFolder": "Escolher pasta",
  "library.action.openFolder": "Abrir pasta do arquivo",
  "library.action.collapse": "Recolher",

  // ── Estágios (a biblioteca só cuida da transcrição) ──
  "library.stage.none": "Não iniciado",

  // ── Formulários ──
  "library.form.pathPlaceholder": "Caminho absoluto do diretório de gravações",
  "library.form.namePlaceholder": "Nome de exibição (deixe vazio para usar o nome do diretório)",

  // ── Tags ──
  "library.tag.filterLabel": "Filtrar por tag",
  "library.tag.all": "Todas",
  "library.tag.remove": "Remover tag",
  "library.delete.confirm": "Mover esta gravação para a lixeira? O arquivo de áudio permanece onde está; você pode restaurá-la a partir da lixeira do app.",
  "library.delete.confirmFile": "Mover esta gravação e seu arquivo de áudio juntos para a lixeira? Restaure a partir da lixeira do app; ao expirar ou esvaziar, vai para a lixeira do sistema.",
  "library.delete.partial": "Movido para a lixeira, mas {n} arquivo(s) não puderam ser movidos.",
  "library.archive.path": "Arquivo arquivado",
  "library.archive.failed": "Falha no arquivamento",
  "library.archive.retrying": "Arquivando…",
  "library.action.openArchive": "Abrir local do arquivamento",
  "library.action.retryArchive": "Tentar arquivar novamente",

  "library.tag.placeholder": "Tag",
  "library.tag.button": "Tags",
  "library.tag.manage": "Gerenciar tags",
  "library.tag.panelTitle": "Gerenciar tags",
  "library.tag.empty": "Nenhuma tag ainda.",
  "library.tag.add": "Adicionar",
  "library.batch.count": "{n} selecionado(s)",
  "library.batch.selectAll": "Selecionar tudo",
  "library.batch.selectOne": "Selecionar {title}",
  "library.batch.transcribe": "Transcrever",
  "library.batch.tag": "Adicionar tag",
  "library.batch.ignore": "Excluir selecionados",
  "library.batch.delete": "Excluir",
  "library.batch.clear": "Limpar seleção",
  "library.batch.progress": "Processando {done}/{total}",
  "library.batch.done": "Concluído: {n} item(ns)",
  "library.batch.queued": "{n} tarefa(s) de transcrição na fila",
  "library.batch.failed": "{failed} de {total} falharam",
  "library.batch.confirmDelete": "Excluir a(s) {n} gravação(ões) selecionada(s) e seus arquivos do disco? Isso não pode ser desfeito.",
  "library.batch.confirmIgnore": "Excluir as {n} gravação(ões) selecionada(s) da lista? Os arquivos no disco não são movidos nem excluídos; você pode desfazer na Lista de exclusão.",
  "library.batch.tagPrompt": "Adicione uma tag às {n} gravação(ões) selecionada(s) — digite o nome da tag",

  // ---- Pré-visualização e lista de arquivos ignorados ----
  "library.preview.play": "Pré-visualizar",
  "library.preview.stop": "Parar",
  "library.preview.hint": "Reproduzir esta gravação no player abaixo",
  "library.ignore.hint": "Itens excluídos permanecem intactos no disco; você pode desfazer na Lista de exclusão.",
  "library.ignore.fileMissing": "Arquivo ausente",
  "library.ignore.restore": "Restaurar",
  "library.ignore.moved": "Restaurado",
  "library.search.placeholder": "Pesquisar título ou nome do arquivo",
  "library.search.format": "Formato",
  "library.search.formatAll": "Todos os formatos",
  "library.search.time": "Data de adição",
  "library.search.from": "De",
  "library.search.to": "Até",
  "library.search.clear": "Limpar filtros",
  "library.search.empty": "Nenhuma gravação corresponde a estes filtros.",
  "library.search.resultCount": "{n} de {total} gravações correspondem",

  // ── Paginação ──
  "library.list.loadMore": "Carregar mais ({n} restantes)",
  "library.list.pageInfo": "Mostrando {shown} de {total}",

  // ── Selos de status ──
  "library.badge.normal": "Normal",
  "library.badge.abnormal": "Anormal",
  "library.badge.unmounted": "Desmontado",

  // ── Estados vazios ──
  "library.empty.libraries":
    "Nenhuma biblioteca ainda. Clique em \"{action}\" para montar um diretório com gravações.",
  "library.empty.recordings":
    "Nenhuma gravação ainda. Grave na página \"Gravação\" ou monte um diretório externo e verifique-o.",

  // ── Resultado da verificação ──
  "library.scan.summary":
    "Verificação concluída: {added} adicionados, {changed} alterados, {skipped} ignorados, {missing} ausentes, {errors} erros",
  "library.scan.skippedLinks": "Links simbólicos ignorados: {n} (não seguidos)",

  "library.process.summary":
    "Iniciado: {added} novos, {transcribe} na fila para transcrição, {already} já na fila, {errors} erros",
  "library.process.nothing": "Nada para transcrever",

  // ── Status da gravação (serve apenas ao próximo passo: transcrever / transcrever novamente) ──
  "library.status.untranscribed": "Não transcrito",
  "library.status.transcribed": "Transcrito",
  "library.status.failed": "Falhou",
  "library.status.missing": "Arquivo ausente",
  "library.hint.fileMissing":
    "O arquivo de áudio não está mais no disco. Verifique novamente para restaurá-lo ou exclua este registro.",

  // ── Origem ──
  "library.source.internal": "Gravação local",
  "library.source.external": "Importação externa",

  // ── Outros ──
  "library.transcribeTemplateTitle": "Escolher templates",
  "library.asrTemplateLabel": "Template de transcrição (prompt do ASR)",
  "library.summarizeTemplateLabel": "Template de resumo (automático após a transcrição)",
};
