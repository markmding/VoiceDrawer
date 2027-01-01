// Textos da interface da página de gravação (RecordPage.svelte) —— português
//
// Notas:
// - Identificadores técnicos como `WAV` / `16bit` / `Hz` / `ASR` / `LLM` são
//   mantidos como estão em todos os idiomas; não há nada a traduzir.
// - `record.formatValue` / `record.sampleRateValue` contêm o placeholder `{rate}`,
//   preenchido em tempo de execução.
export const record: Record<string, string> = {
  // ── Modo de gravação ──
  "record.modeClick": "Toque para iniciar/parar",
  "record.modePress": "Segure para gravar",

  // ── Status ──
  "record.statusRecording": "Gravando",
  "record.statusListening": "Aguardando palavra de ativação",
  "record.statusIdle": "Ocioso",

  // ── Palavra de ativação detectada ──
  "record.keywordHit": "Palavra de ativação \"{keyword}\" detectada",

  // ── Feedback quando uma palavra de comando não entrou em vigor ──
  // O backend só envia códigos de motivo neutros; o texto fica aqui.
  "record.kwsNotApplied": "O comando não entrou em vigor: {reason}",
  "record.silenceMarked": "Marcador de silêncio de {n} segundos inserido",
  "record.silenceNeedsRecording": "Marcadores de silêncio só estão disponíveis durante a gravação",
  "record.silenceDetected": "Nenhum som detectado por {n} segundos — verifique o dispositivo de entrada",
  "record.maxDurationReached": "Duração máxima de gravação ({n} s) atingida — parada automaticamente",
  "record.kwsReasonNotRecording": "não está gravando no momento",
  "record.kwsReasonAlreadyRecording": "já está gravando",
  "record.kwsReasonAlreadyPaused": "a gravação já está pausada",
  "record.kwsReasonNotPaused": "a gravação não está pausada",
  "record.kwsReasonStartFailed": "não foi possível iniciar a gravação — verifique o microfone",
  "record.kwsReasonStopFailed": "não foi possível parar a gravação — veja o erro nesta página",
  "record.kwsReasonUnknown": "motivo desconhecido",

  // ── Estado da ativação por palavra-chave (KWS) ──
  "record.kwsState": "Estado: {state}",
  "record.kwsStateWaiting": "Aguardando palavra de ativação",
  "record.kwsStateCommandWindow": "Janela de comando",
  "record.kwsStateCooldown": "Em espera",
  "record.kwsWakeWords": "Palavras de ativação: {words}",
  "record.listSeparator": ", ",

  // ── Medidor de nível ──
  "record.levelLabel": "Nível",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Mostra o pico do último autoteste; ao vivo apenas durante a gravação",
  "record.levelNoProbeHint": "Nenhum autoteste ainda, então não há dados de nível. Execute o autoteste para ver um pico aqui.",

  // ── Botões de ação ──
  "record.holdToRecord": "Segure para gravar",
  "record.releaseToStop": "Solte para parar",
  "record.startRecording": "Iniciar gravação",
  "record.stopRecording": "Parar gravação",
  "record.startKeywordListening": "Iniciar escuta da palavra de ativação",
  "record.stopKeywordListening": "Parar escuta da palavra de ativação",

  // ── Barra lateral: dispositivo de entrada ──
  "record.inputDeviceTitle": "Dispositivo de entrada",
  "record.systemDefaultDevice": "Padrão do sistema",
  "record.defaultDeviceSuffix": " (padrão)",

  // ── Barra lateral: parâmetros de captura ──
  "record.activeDevice": "Dispositivo ativo",
  "record.diagnosticsTitle": "Autoteste do microfone",
  "record.captureParamsTitle": "Configurações de captura",
  "record.channels": "Canais",
  "record.nativeSampleRate": "Taxa de amostragem nativa do dispositivo",
  "record.targetSampleRate": "Taxa de amostragem alvo",
  "record.format": "Formato",
  "record.formatValue": "16bit · mono · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── Barra lateral: dica da biblioteca ──
  "record.libraryTitle": "Biblioteca",
  "record.hintSavedAs": "Salvo automaticamente como",
  "record.timestampPlaceholder": "timestamp",
  "record.hintQueued":
    "e adicionado à Biblioteca. Para transcrever, use Biblioteca → Processar; ou ative Transcrever automaticamente em Configurações → Fluxo de processamento.",

  // ── Barra lateral: atualização de dispositivos e fallback ──
  "record.refreshDevices": "Atualizar",
  "record.refreshDevicesTitle": "Reexaminar dispositivos de entrada",
  "record.deviceRefreshFailed": "Falha ao ler a lista de dispositivos: {error}",
  "record.noDevices": "Nenhum dispositivo de entrada encontrado",
  "record.deviceListHint":
    "A lista vem do sistema. Se o microfone estiver faltando, ative-o primeiro nas configurações de som do sistema e depois clique em Atualizar.",
  "record.deviceUnavailable": " (indisponível)",
  "record.deviceFallback":
    "Usando o padrão do sistema \"{actual}\" porque \"{requested}\" está indisponível.",

  // ── Autoteste de captura ──
  "record.selfTest": "Testar",
  "record.selfTesting": "Testando… fale ao microfone",
  "record.selfTestOk": "Captura funcionando: {device} ({rate} Hz · {channels} canais)",
  "record.selfTestPeak": "Nível de pico {peak}",
  "record.selfTestNoSignal":
    "O dispositivo abre, mas nenhum sinal sonoro foi detectado (pico {peak}). O microfone pode estar desconectado, sem som no hardware ou em uso por outro programa.",
  "record.selfTestFailed": "Falha no autoteste",
  "record.openMicSettings": "Abrir configurações do microfone",

  // ── Erros de captura: orientação por categoria ──
  "record.captureErrorAccessDenied":
    "O sistema negou o acesso ao microfone. Clique em \"Abrir configurações do microfone\" para permitir este app e tente novamente.",
  "record.captureErrorDeviceBusy":
    "O microfone está em uso por outro programa. Feche apps que estejam gravando ou em chamada e tente novamente.",
  "record.captureErrorDeviceMissing":
    "Nenhum microfone disponível. Verifique se o dispositivo está conectado e ativado nas configurações de som do sistema e clique em Atualizar.",
  "record.captureErrorConfigUnsupported":
    "O formato de áudio deste dispositivo não pode ser usado para captura. Tente outro dispositivo de entrada ou desconecte e reconecte-o.",
  "record.captureErrorStreamError":
    "O fluxo de áudio parou: o dispositivo pode ter sido desconectado ou a permissão revogada.",
  "record.captureErrorWriteError":
    "Falha ao gravar o arquivo da gravação: o disco pode estar cheio, sem permissão de escrita ou a fila de gravação pode estar sobrecarregada. Pare a gravação, verifique o disco e tente novamente.",
  "record.captureErrorSilentInput":
    "O dispositivo abre, mas nenhum sinal sonoro é recebido. O microfone pode estar desconectado, sem som no hardware ou em uso por outro programa. Verifique se está conectado e não silenciado e tente novamente.",
  "record.captureErrorOther": "Falha na captura do microfone.",
  "record.captureErrorDetail": "Detalhes: {message}",
};
