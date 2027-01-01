// Textos da interface da página de configurações (SettingsPage.svelte) —— português
//
// Notas:
// - Identificadores técnicos (`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` /
//   `RMS` / `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM`, …) são mantidos
//   como estão em todos os idiomas; não há nada a traduzir.
// - `settings.savedWithWarnings` contém o placeholder `{n}`, preenchido em tempo de execução.
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine` contêm marcação
//   `<strong>` inline renderizada com `{@html}`; mantenha essas duas tags como estão.
export const settings: Record<string, string> = {
  // ── Carregamento e avisos ──
  "settings.loading": "Carregando…",
  "settings.configSaved": "Configurações salvas",
  "settings.unsavedLeave": "Esta página tem configurações não salvas. Sair vai descartá-las. Sair mesmo assim?",
  "settings.savedWithWarnings": "Salvo, {n} avisos",
  "settings.savedWarningsTitle": "Mostrar detalhes dos avisos",
  "settings.confirmDeleteKey":
    "Excluir esta API Key do keychain do sistema? As tarefas relacionadas vão falhar na autenticação imediatamente, e ela não pode ser recuperada.",
  "settings.keyStored": "Chave armazenada no keychain do sistema",
  "settings.keyDeleted": "Chave excluída",
  "settings.defaultWakeWord": "Nova palavra de ativação",
  "settings.wakeWordItem": "Palavra de ativação {n}",
  "settings.thresholdItem": "Sensibilidade {n}",

  // ── Dicas de agrupamento: interruptores vs. parâmetros ──
  // Os interruptores têm efeito e são gravados imediatamente; os parâmetros
  // aguardam o botão "Salvar" unificado no rodapé.
  "settings.tagInstant": "Aplicado agora",
  "settings.tagPending": "Não salvo",
  "settings.applied": "Aplicado",
  "settings.pendingHint": "Alguns parâmetros ainda não foram salvos — clique em Salvar para gravá-los.",
  "settings.noPendingHint": "Todos os parâmetros estão salvos. As mudanças nos interruptores são aplicadas imediatamente.",

  // ── Fluxo de processamento (no topo: os interruptores que os usuários procuram primeiro) ──
  "settings.flow": "Fluxo de processamento",
  "settings.autoAsr": "Transcrever automaticamente (enfileirar logo após a importação)",
  "settings.autoLlm": "Resumir automaticamente (enfileirar logo após a transcrição)",
  "settings.chineseSimplified": "Converter chinês para simplificado",
  "settings.simplifyAll": "Transcrições existentes",
  "settings.simplifyAllAction": "Converter para simplificado",
  "settings.simplifyAllRunning": "Convertendo…",
  "settings.simplifyAllConfirm": "Converter as transcrições e os rascunhos refinados existentes para chinês simplificado? As edições que você escreveu não são alteradas.",
  "settings.simplifyAllDone": "{n} transcrições convertidas",
  "settings.hintSimplifyAll": "Somente texto da transcrição e texto refinado",
  "settings.hintFlow":
    "Ambas as automações vêm desativadas por padrão: gravações e arquivos verificados são apenas registrados. Clique em Processar na Biblioteca de gravações para preencher tudo de uma vez — gravações não transcritas entram na fila para transcrição, e transcritas sem rascunho refinado entram na fila para resumo. Ative Transcrever automaticamente para enfileirar logo após a importação; Resumir automaticamente decide se o resumo vem depois da transcrição.",

  // ── Geral ──
  "settings.general": "Geral",
  "settings.uiLanguage": "Idioma da interface",
  "settings.languageSystem": "Seguir o sistema",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Tema",
  "settings.themeSystem": "Seguir o sistema",
  "settings.themeLight": "Claro",
  "settings.themeDark": "Escuro",
  "settings.recursiveScan": "Incluir subdiretórios",

  // ── Gravação ──
  "settings.recording": "Gravação",
  "settings.maxDurationSecs": "Duração máxima por gravação (segundos)",
  "settings.silenceThreshold": "Limiar de silêncio (RMS)",
  "settings.silenceWarnSecs": "Atraso do aviso de silêncio (segundos)",

  // ── Arquivamento ──
  "settings.archive": "Arquivamento",
  "settings.archiveStrategy": "Estratégia de arquivamento",
  "settings.archiveNone": "Não arquivar automaticamente",
  "settings.archiveCopy": "Somente copiar",
  "settings.archiveMove": "Mover arquivo original (importações ainda são copiadas)",
  "settings.archiveDir": "Pasta de arquivamento",
  "settings.openArchiveDir": "Abrir pasta de arquivamento",
  "settings.hintArchive":
    "Executa após o refinamento ser bem-sucedido. Copiar deixa uma duplicata em assets/archive na pasta de dados. Mover só se aplica a gravações feitas no app; arquivos importados nunca são removidos de suas próprias pastas. Um arquivamento com falha não afeta as notas — tente novamente na linha expandida da biblioteca de gravações.",

  // ── Palavra de ativação ──
  "settings.wakeWord": "Palavra de ativação",
  "settings.enable": "Ativar",
  "settings.sensitivity": "Sensibilidade",
  // Verificação do microfone: obrigatória antes de ativar a palavra de ativação
  "settings.kwsMicCheck": "Verificação do microfone",
  "settings.kwsMicCheckAction": "Verificar microfone",
  "settings.kwsMicChecking": "Verificando…",
  "settings.kwsMicOk": "microfone disponível",
  "settings.kwsMicFail": "microfone indisponível",
  "settings.kwsNeedMic":
    "O microfone precisa passar na verificação antes de ativar a palavra de ativação — os comandos são ouvidos pelo microfone, então nunca chegariam se o dispositivo não funcionasse.",
  "settings.commandWindowMs": "Janela de comando (ms)",
  "settings.hintCommandWindow":
    "Após a ativação, comandos \"Iniciar\"/\"Parar\" são aceitos dentro desta janela",
  "settings.cooldownMs": "Tempo de espera (ms)",
  "settings.playSound": "Reproduzir som de aviso",
  "settings.showPopup": "Mostrar a janela principal ao detectar a palavra de ativação",
  "settings.addWakeWord": "Adicionar palavra de ativação",
  "settings.noteWakeWordUsage":
    "As palavras de ativação devem evitar vocabulário comum de reuniões. \"Iniciar\" e \"Parar\" aparecem com muita frequência em reuniões para funcionar como palavras de ativação; aqui elas são usadas apenas como <strong>palavras de comando</strong>, então você precisa ativar o app primeiro e depois dar o comando.",
  "settings.noteWakeWordEngine":
    "As palavras de ativação devem evitar vocabulário comum de reuniões. \"Iniciar\" e \"Parar\" aparecem com muita frequência em reuniões, então servem apenas como <strong>palavras de comando</strong> — diga primeiro a palavra de ativação e depois o comando dentro da janela de comando.",

  // ── ASR remoto / LLM / banco vetorial: rótulos de campo compartilhados ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Modelo",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Definida (digite para substituir)",
  "settings.keyPlaceholderUnset": "Não definida",

  // ── Modelo de ASR ──
  "settings.remoteAsr": "Modelo de ASR",
  "settings.timeoutSecs": "Tempo limite (segundos)",

  // ── LLM ──
  "settings.temperature": "Temperatura",
  "settings.maxOutputTokens": "Máximo de tokens de saída",
  "settings.mapThresholdTokens": "Limite do Map-Reduce (tokens)",
  "settings.hintMapReduce": "Textos mais longos passam a usar Map-Reduce acima deste valor",

  // ── Tarefas ──
  "settings.tasks": "Tarefas",
  "settings.concurrency": "Concorrência máxima",
  "settings.hintConcurrency": "Tem efeito após reiniciar o app",
  "settings.maxRetry": "Máximo de tentativas",
  "settings.chunkMaxMib": "Limite de tamanho do chunk (MiB)",
  "settings.hintChunkMaxMib": "O limite remoto é 25MiB — deixe uma margem",
  "settings.chunkOverlapSecs": "Sobreposição de chunks (segundos)",
  "settings.taskTimeoutSecs": "Tempo limite da tarefa (s)",
  "settings.hintTaskTimeout": "Tempo limite rígido para uma tentativa de tarefa; ao expirar, é abortada e marcada como falha, para que um trabalho travado não ocupe toda a concorrência.",

  // ── Janela e bandeja ──
  "settings.windowAndTray": "Janela e bandeja",
  "settings.trayEnabled": "Ativar bandeja do sistema",
  "settings.trayOn": "Bandeja ativada",
  "settings.trayOff": "Bandeja desativada",
  "settings.hintTray": "Quando desativada, nenhum ícone de bandeja é registrado; fechar ou minimizar a janela não a oculta na bandeja.",
  "settings.closeToTray": "Ir para a bandeja ao fechar",
  "settings.hintKeepRunning": "Ir para a bandeja ao fechar mantém o app em execução em segundo plano; palavras de ativação e atalhos globais precisam do app em execução",
  "settings.minimizeToTray": "Minimizar para a bandeja",
  "settings.hintMinimizeToTray": "Clicar em minimizar oculta a janela na bandeja em vez da barra de tarefas; ative a bandeja do sistema primeiro",
  "settings.autostart": "Iniciar na bandeja ao entrar",
  "settings.hintAutostart": "Inicia em segundo plano após você entrar no Windows; ative a bandeja do sistema primeiro. Desativar o interruptor principal da bandeja também desativa isto",

  // ── Atalhos globais ──
  "settings.shortcuts": "Atalhos globais",
  "settings.shortcutsEnabled": "Ativar atalhos globais",
  "settings.shortcutsHint": "Funcionam mesmo quando a janela não está em foco, ex.: CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Iniciar / parar gravação",
  "settings.shortcutKws": "Alternar escuta da palavra de ativação",
  "settings.shortcutSilence": "Inserir marcador de silêncio",
  "settings.shortcutPlaceholder": "Deixe vazio para desvincular",
  "settings.shortcutsFailed": "Estes atalhos não puderam ser registrados:",
  "settings.shortcutDuplicate": "Duplicado de outro atalho",
  "settings.shortcutRejected": "Rejeitado pelo sistema: {reason}",

  // ── Mecanismo de palavra de ativação ──
  "settings.wakeEngine": "Mecanismo de palavra de ativação",
  "settings.kwsModelMissingTitle": "Diretório do modelo KWS não encontrado: ",
  "settings.kwsModelMissingHint":
    "Baixe o modelo KWS chinês para sherpa-onnx (encoder/decoder/joiner/tokens) e coloque-o nesse diretório.",

  // ── Diarização de locutores ──
  "settings.diarization": "Diarização de locutores",
  "settings.diarizationModelMissingTitle": "Modelo de diarização não encontrado: ",
  "settings.diarizationModelMissingHint":
    "Requer um modelo de segmentação pyannote e um modelo de embedding 3D-Speaker (ambos .onnx).",
  "settings.noteDiarization":
    "Os resultados da diarização são anotados nos segmentos da transcrição por sobreposição temporal (segmentos com sobreposição inferior a 30% ficam sem anotação para evitar falsos positivos de falas sobrepostas). Você pode executar a diarização em uma gravação individual na página Biblioteca.",

  // ── Modelo de embedding ──
  "settings.vectorKb": "Modelo de embedding",
  "settings.vectorDimension": "Dimensão do vetor",
  "settings.hintRebuildIndex": "Trocar o modelo exige reconstruir o índice",
  "settings.topK": "Resultados a recuperar",
  "settings.kbProvider": "Origem do embedding",
  "settings.kbProviderRemote": "API remota",
  "settings.kbProviderLocal": "Plugin local",
  "settings.kbLocalPlugin": "Modelo de embedding local",
  "settings.kbLocalPluginAuto": "Automático (primeiro plugin utilizável)",
  "settings.kbLocalNoPlugin":
    "Nenhum plugin de embedding local utilizável ainda. Siga os passos na página Plugins para instalar o llama-embedding e um modelo GGUF.",
  "settings.hintKbLocal":
    "Totalmente offline: o llama.cpp roda como subprocesso e carrega um modelo GGUF local. Vetores locais e remotos não são intercambiáveis, então você deve reconstruir o índice após trocar.",
  "settings.hintKbRemote":
    "Chama um endpoint /v1/embeddings compatível com OpenAI. Vetores remotos e locais não são intercambiáveis, então você deve reconstruir o índice após trocar.",

  // ── Mecanismo de transcrição (seleção de provedor, espelha o KB vetorial) ──
  "settings.asrProvider": "Mecanismo de transcrição",
  "settings.asrProviderRemote": "API remota",
  "settings.asrProviderLocal": "ASR por plugin local",
  "settings.asrLocalPlugin": "Plugin de ASR local",
  "settings.asrLocalPluginAuto": "Automático (primeiro plugin utilizável)",
  "settings.asrLocalNoPlugin":
    "Nenhum plugin de ASR local utilizável ainda. Siga os passos na página Plugins para instalar o whisper-local e seu arquivo de modelo.",
  "settings.hintAsrLocal":
    "Totalmente offline: invoca o plugin local whisper-cli no áudio. Depois de selecionar Local, a API remota não participa mais da transcrição.",
  "settings.hintAsrRemote":
    "Chama um endpoint /v1/audio/transcriptions compatível com OpenAI. Falhas remotas NÃO fazem fallback para o local; mude manualmente para Local se necessário.",

  // ── Página de modelos ──
  "models.lead":
    "Modelos na nuvem e credenciais de API ficam aqui. Salve no final após editar; as API keys são gravadas separadamente no keychain do sistema e nunca são salvas no arquivo de configuração.",

  // ── Exportação ──
  "settings.export": "Exportação",
  "settings.pandocPath": "caminho do pandoc",
  "settings.exportDefaultDir": "Pasta de exportação padrão",
  "settings.exportDefaultDirPlaceholder": "Vazio = pasta exports dentro do diretório de dados",
  "settings.exportDefaultDirChoose": "Escolher pasta…",
  "settings.exportDefaultDirClear": "Usar padrão",
  "settings.placeholderPandocPath": "Usado quando o pandoc não é encontrado no PATH",
  "settings.pdfEngine": "Mecanismo de PDF",
  "settings.pdfEngineAuto": "Automático (preferir typst)",
  "settings.pdfEngineFromPlugin": "plugin: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "Nenhum mecanismo de PDF detectado — exportação para PDF indisponível",
  "settings.defaultExporter": "Plugin de exportação padrão",
  "settings.defaultExporterNone": "Nenhum plugin (estilo padrão do pandoc)",
  "settings.exporterBundled": "incluído",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc não encontrado: apenas Markdown pode ser exportado, outros formatos estão indisponíveis.",

  // ── Selos de status ──
  "settings.enabled": "Ativado",
  "settings.disabled": "Desativado",
  "settings.modelReady": "Modelo pronto",
  "settings.modelMissing": "Modelo ausente",

  // ── Botões de ação ──
  "settings.save": "Salvar",
  "settings.delete": "Excluir",
  "settings.saveConfig": "Salvar configurações",

  // ── Notas ──
  "settings.noteKeychain":
    "As chaves são gravadas no keychain do sistema (Windows Credential Manager / macOS Keychain / Linux Secret Service); nenhum texto simples é mantido no arquivo de configuração ou no banco de dados.",

  // ---- Verificação do ambiente (movida da página de plugins para o rodapé das configurações na 0.9.0; ffmpeg adicionado na 0.12.0) ----
  "settings.environmentTitle": "Verificação do ambiente",
  "settings.environmentRecheck": "Verificar novamente",

  // ---- Limpeza de armazenamento (arquivos temporários / cache) ----
  "settings.storageCleanup": "Limpar armazenamento",
  "settings.storageBusyLabel": "Limpando…",
  "settings.storageBusy": "{n} tarefa(s) em execução. Aguarde terminarem antes de limpar.",
  "settings.storageNothing": "Nenhum arquivo temporário para limpar.",
  "settings.storageConfirm": "Liberar cerca de {size} de arquivos temporários (gravações e transcrições não são afetadas). Continuar?",
  "settings.storageDone": "Limpeza concluída, {size} liberados.",
  "settings.storageDonePartial": "{size} liberados; {n} item(ns) não puderam ser limpos.",
  "settings.storageCat.serverLogs": "Logs do servidor de embedding local",
  "settings.storageCat.asrProbe": "Áudio de teste de transcrição",
  "settings.storageCat.exportTmp": "Pastas temporárias de exportação",
  "settings.storageCat.asrStage": "Pasta de preparação da transcrição",
  "settings.storageCat.chunks": "Chunks de áudio restantes",
  "settings.environmentPdfEngine": "Mecanismo de PDF",
  "settings.environmentCjkFont": "Fonte CJK",
  "settings.environmentMic": "Microfone",
  "settings.environmentMicUnavailable": "Captura indisponível",
  "settings.micNoSignal": "Abre, mas sem sinal sonoro",
  "settings.environmentMicOpenSettings": "Abrir configurações do microfone",
  "settings.environmentNotInstalled": "Não instalado",
  "settings.environmentNotDetected": "Não detectado",
  "settings.environmentFfmpegOptional": " (opcional — o áudio é decodificado pelo decodificador integrado, então nada quebra sem ele)",
  "settings.environmentFfmpegBroken": "Encontrado, mas não pode ser executado",
  "settings.environmentPdfEngineRecommended": " (typst recomendado)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc é licenciado sob GPL v2+, então incluí-lo no instalador acionaria a obrigação de disponibilizar o código-fonte; os usuários o instalam por conta própria e o app apenas o detecta e invoca. Sem uma fonte CJK, o texto em chinês no PDF vai **desaparecer completamente** (não vira caracteres ilegíveis), então a exportação verifica a presença de uma antes.",
  "settings.pandocSourcePath": "(do PATH)",
  "settings.pandocSourceConfigured": "(do caminho personalizado)",
  "settings.pandocSourcePlugin": "(do plugin incluído)",

  // ---- Página de modelos: autoteste de conectividade e semântica de desativação ----
  "models.testAction": "Testar conexão",
  "models.testing": "Testando…",
  "models.testOk": "Conexão OK",
  "models.testFail": "Falha na conexão",
  "models.asrDisabledHint": "Quando desativado, a transcrição fica indisponível (nem local nem remota é executada).",
  "models.llmDisabledHint": "Quando desativado, resumos automáticos são ignorados sem entrar na fila; clicar em Resumir manualmente informa que o LLM está desativado nas configurações de modelos.",
  "models.kbDisabledHint": "Quando desativada, a entrada de perguntas e respostas da base de conhecimento fica indisponível; os dados de índice existentes são mantidos.",
  "settings.recycleRetention": "Retenção da lixeira",
  "settings.hintRecycleRetention": "Gravações/transcrições/atas excluídas vão primeiro para a lixeira do app; ao expirar ou ao esvaziar manualmente, são movidas para a lixeira do sistema operacional, nunca excluídas permanentemente.",
  "settings.recycleDays7": "7 dias (uma semana)",
  "settings.recycleDays30": "30 dias (um mês)",
  "settings.recycleDays90": "90 dias (um trimestre)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "O idioma da interface também é usado na saída de resumos, polimento e perguntas e respostas. O SenseVoice local suporta apenas chinês, inglês, japonês, coreano e cantonês; outros idiomas usam detecção automática como fallback. Os modelos de embedding locais são otimizados para chinês, então a recuperação da base de conhecimento em outros idiomas pode ser limitada.",
};
