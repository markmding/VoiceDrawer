// Avisos do backend (`UserNotice`) — português
//
// As chaves são mapeadas a partir dos códigos do backend por `src/lib/warnings.svelte.ts`.
// Identificadores técnicos (pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL, …) são mantidos como estão.
export const notice: Record<string, string> = {
  // ── Validação da configuração ──
  "notice.config.concurrencyZero": "A concorrência de tarefas é 0 — as tarefas não podem ser executadas",
  "notice.config.chunkMaxZero": "O limite de tamanho do chunk é 0 — o particionamento vai falhar",
  "notice.config.asrBaseUrlEmpty": "A Base URL do ASR remoto está vazia",
  "notice.config.llmBaseUrlEmpty": "A Base URL do LLM está vazia",
  "notice.config.kwsNoWakeWords": "A escuta por palavra de ativação está ativada, mas nenhuma palavra de ativação foi definida",
  "notice.config.kwsThresholdMismatch":
    "As palavras de ativação e as entradas de sensibilidade têm quantidades diferentes; os padrões preencherão as lacunas",

  // ── Leitura/gravação da configuração ──
  "notice.config.readFailed": "Não foi possível ler o arquivo de configuração; os padrões estão em uso: {error}",
  "notice.config.parseFailed": "O arquivo de configuração está malformado; os padrões estão em uso: {error}",
  "notice.config.backedUp": "O arquivo original foi copiado como backup em {path}",
  "notice.config.backupFailed":
    "Não foi possível fazer backup do arquivo original ({error}); ele ainda está no lugar e será sobrescrito no próximo salvamento",
  "notice.config.migrated":
    "Configurações atualizadas: transcrever automaticamente / resumir automaticamente agora ficam desativados por padrão. Use “Processar” em uma biblioteca de gravações para execuções em lote.",

  // ── Ambiente de exportação ──
  "notice.export.customPandocMissing":
    "O caminho personalizado do pandoc não existe ({path}); usando o pandoc do PATH",
  "notice.export.pluginPandoc":
    "Usando o pandoc incluído no plugin exportador (não o do sistema). Recomenda-se instalar o pandoc do sistema para melhor compatibilidade.",
  "notice.export.pandocMissing":
    "pandoc não foi encontrado. Instale-o para habilitar a exportação para docx / pdf / html (a exportação md ainda funciona).",
  "notice.export.pandocOld":
    "pandoc {version} é antigo; recomenda-se atualizar para 3.0+ (o mecanismo Typst e as dicas de fonte CJK precisam da versão 3.x)",
  "notice.export.noPdfEngine":
    "Nenhum mecanismo de PDF utilizável encontrado (recomenda-se typst); exportação para PDF indisponível",
  "notice.export.pdfEngineConflict":
    "O mecanismo de PDF {engine} é declarado por vários plugins ({plugins}); o mecanismo foi ignorado. Mantenha apenas um deles.",
  "notice.export.pdfEngineRuntimeMissing":
    "O mecanismo de PDF {engine} do plugin {plugin} está indisponível: o executável está ausente ({path})",
  "notice.export.noCjkFont":
    "Nenhuma fonte CJK detectada; o texto em chinês nos PDFs pode ficar em branco (não ilegível)",

  // ── Resultado da exportação ──
  "notice.export.cjkFontMissing":
    "Nenhuma fonte CJK do sistema detectada: o texto em chinês no PDF pode desaparecer completamente. Instale uma fonte Noto CJK e tente novamente.",
  "notice.export.verifyFailed":
    "Não foi possível verificar o texto em chinês no PDF (falha no pdftotext): {detail}",
  "notice.export.verifyNoPdftotext":
    "Não foi possível verificar o texto em chinês no PDF: o pdftotext (poppler) não está instalado. Se o chinês estiver ausente ao abrir, instale uma fonte CJK e exporte novamente.",
  "notice.export.verifyError": "Não foi possível verificar o texto em chinês no PDF: {detail}",

  // ── Erros de comando (error.*) ──
  "error.library.pathMissing": "O diretório não existe: {path}",
  "error.library.pathInvalid": "Não foi possível resolver o caminho do diretório: {path}",
  "error.library.pathNotDir": "Não é um diretório: {path}",
  "error.library.pathOverlap":
    "Este diretório se sobrepõe à biblioteca ativada “{name}” (mesmo diretório ou um subdiretório). Remova uma delas primeiro, senão os mesmos arquivos seriam importados e transcritos duas vezes.",
  "error.library.notFound": "Biblioteca de gravações não encontrada: {id}",
  "error.database.locked": "O banco de dados está temporariamente indisponível. Tente novamente.",
  "error.database.queryFailed": "Não foi possível ler os dados locais. Tente novamente: {detail}",
  "error.export.transcriptMissing": "A transcrição não existe; ela pode ter sido excluída",
  "error.export.pluginMissing": "Plugin de exportação não encontrado: {id}",
  "error.export.pandocMissing":
    "pandoc não foi encontrado. Instale-o e tente novamente (a exportação md ainda funciona).",
  "error.task.notCancellable":
    "A tarefa não existe ou já terminou; não pode ser cancelada",
  "error.task.notSuspendable":
    "A tarefa não existe ou já está em execução; não pode ser pausada",
  "error.task.notResumable":
    "A tarefa não existe ou não está pausada; não pode ser retomada",
  "error.task.notDeletable":
    "A tarefa não existe ou está em execução no momento (cancele-a primeiro)",
  "error.task.stillRunning":
    "A tarefa ainda está em execução; aguarde terminar antes de tentar novamente",
  "error.task.notRetryable": "A tarefa não existe ou ainda está na fila/em execução",
  "error.recording.archiveDisabled":
    "A estratégia de arquivamento está definida como “não arquivar automaticamente”",
  "error.kb.disabled": "A base de conhecimento está desativada nas configurações de Modelos",
  "error.llm.disabled": "O LLM está desativado nas configurações de Modelos",
  "error.transcript.noText":
    "Ainda não há texto para resumir. Transcreva ou edite primeiro.",
  "error.transcript.notFound": "A transcrição não existe; ela pode ter sido excluída",
  "error.transcript.noRecording":
    "Esta transcrição não tem gravação vinculada, então não pode ser resumida",
  "error.transcript.emptyTitle": "O título não pode ficar vazio",
  "error.secret.notFound": "O segredo não existe",
  "error.secret.unavailable": "O keychain do sistema está indisponível: {detail}",
  "error.secret.failed": "Falha na operação do keychain: {detail}",
  "error.diarization.modelMissing":
    "Diretório do modelo de diarização de locutores não encontrado. Pesquisado em: {paths}",
  "error.diarization.noTranscript":
    "Esta gravação ainda não tem transcrição, então a diarização não pode ser executada",
  "error.diarization.decodeFailed":
    "Esta gravação não pode ser usada para diarização (normalize o áudio primeiro): {detail}",
  "error.recording.notFound": "Gravação não encontrada: {uuid}",
  "error.docs.changedDuringProcess":
    "O documento mudou durante a síntese. O resultado foi descartado; tente novamente.",
  "error.llmTemplate.missingPlaceholder":
    "O modelo de prompt não contém o marcador {placeholder}. Adicione-o ao prompt do usuário antes de salvar.",
  "notice.kb.syncFailed":
    "A sincronização em segundo plano da base de conhecimento falhou e foi recolocada na fila para uma nova tentativa automática mais tarde: {error}",
};
