// Recording page (RecordPage.svelte) UI strings —— Spanish
//
// Notes:
// - Technical identifiers such as `WAV` / `16bit` / `Hz` / `ASR` / `LLM` are kept
//   verbatim across all languages; there is nothing to translate.
// - `record.formatValue` / `record.sampleRateValue` carry a `{rate}` placeholder
//   that is filled in at runtime.
export const record: Record<string, string> = {
  // ── Recording mode ──
  "record.modeClick": "Pulsa para iniciar/detener",
  "record.modePress": "Mantén pulsado para grabar",

  // ── Status ──
  "record.statusRecording": "Grabando",
  "record.statusListening": "Esperando palabra de activación",
  "record.statusIdle": "Inactivo",

  // ── Wake word hit ──
  "record.keywordHit": "Palabra de activación «{keyword}» detectada",

  // ── Feedback when a command word did not take effect ──
  // The backend only sends language-neutral reason codes; the wording lives here.
  "record.kwsNotApplied": "La orden no surtió efecto: {reason}",
  "record.silenceMarked": "Se insertó una marca de silencio de {n} segundos",
  "record.silenceNeedsRecording": "Las marcas de silencio solo están disponibles mientras se graba",
  "record.silenceDetected": "No se detectó sonido durante {n} segundos; comprueba el dispositivo de entrada",
  "record.maxDurationReached": "Se alcanzó la duración máxima de grabación ({n} s); detenida automáticamente",
  "record.kwsReasonNotRecording": "no se está grabando en este momento",
  "record.kwsReasonAlreadyRecording": "ya se está grabando",
  "record.kwsReasonAlreadyPaused": "la grabación ya está en pausa",
  "record.kwsReasonNotPaused": "la grabación no está en pausa",
  "record.kwsReasonStartFailed": "no se pudo iniciar la grabación; comprueba el micrófono",
  "record.kwsReasonStopFailed": "no se pudo detener la grabación; consulta el error en esta página",
  "record.kwsReasonUnknown": "motivo desconocido",

  // ── Keyword wake-up (KWS) state ──
  "record.kwsState": "Estado: {state}",
  "record.kwsStateWaiting": "Esperando palabra de activación",
  "record.kwsStateCommandWindow": "Ventana de comandos",
  "record.kwsStateCooldown": "En enfriamiento",
  "record.kwsWakeWords": "Palabras de activación: {words}",
  "record.listSeparator": ", ",

  // ── Level meter ──
  "record.levelLabel": "Nivel",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Muestra el pico de la última autoprueba; en vivo solo mientras se graba",
  "record.levelNoProbeHint": "Aún no hay autoprueba, así que no hay datos de nivel. Ejecuta la autoprueba para ver un pico aquí.",

  // ── Action buttons ──
  "record.holdToRecord": "Mantén pulsado para grabar",
  "record.releaseToStop": "Suelta para detener",
  "record.startRecording": "Iniciar grabación",
  "record.stopRecording": "Detener grabación",
  "record.startKeywordListening": "Iniciar escucha de palabra de activación",
  "record.stopKeywordListening": "Detener escucha de palabra de activación",

  // ── Sidebar: input device ──
  "record.inputDeviceTitle": "Dispositivo de entrada",
  "record.systemDefaultDevice": "Predeterminado del sistema",
  "record.defaultDeviceSuffix": " (predeterminado)",

  // ── Sidebar: capture parameters ──
  "record.activeDevice": "Dispositivo activo",
  "record.diagnosticsTitle": "Autoprueba del micrófono",
  "record.captureParamsTitle": "Ajustes de captura",
  "record.channels": "Canales",
  "record.nativeSampleRate": "Frecuencia de muestreo nativa del dispositivo",
  "record.targetSampleRate": "Frecuencia de muestreo de destino",
  "record.format": "Formato",
  "record.formatValue": "16bit · mono · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── Sidebar: library hint ──
  "record.libraryTitle": "Biblioteca",
  "record.hintSavedAs": "Se guarda automáticamente como",
  "record.timestampPlaceholder": "marca de tiempo",
  "record.hintQueued":
    "y se añade a la Biblioteca. Para transcribir, usa Biblioteca → Procesar; o activa Transcripción automática en Ajustes → Flujo de procesamiento.",

  // ── Sidebar: device refresh and fallback ──
  "record.refreshDevices": "Actualizar",
  "record.refreshDevicesTitle": "Volver a escanear dispositivos de entrada",
  "record.deviceRefreshFailed": "No se pudo leer la lista de dispositivos: {error}",
  "record.noDevices": "No se encontró ningún dispositivo de entrada",
  "record.deviceListHint":
    "La lista procede del sistema. Si falta tu micrófono, actívalo primero en los ajustes de sonido del sistema y luego haz clic en Actualizar.",
  "record.deviceUnavailable": " (no disponible)",
  "record.deviceFallback":
    "Se usa el predeterminado del sistema «{actual}» porque «{requested}» no está disponible.",

  // ── Capture self-test ──
  "record.selfTest": "Probar",
  "record.selfTesting": "Probando… habla al micrófono",
  "record.selfTestOk": "La captura funciona: {device} ({rate} Hz · {channels} canales)",
  "record.selfTestPeak": "Nivel máximo {peak}",
  "record.selfTestNoSignal":
    "El dispositivo se abre, pero no se detectó señal de sonido (pico {peak}). Puede que el micrófono esté desconectado, silenciado por hardware o en uso por otro programa.",
  "record.selfTestFailed": "Error en la autoprueba",
  "record.openMicSettings": "Abrir ajustes del micrófono",

  // ── Capture errors: advice by category ──
  "record.captureErrorAccessDenied":
    "El sistema denegó el acceso al micrófono. Haz clic en «Abrir ajustes del micrófono» para permitir esta aplicación y vuelve a intentarlo.",
  "record.captureErrorDeviceBusy":
    "El micrófono está en uso por otro programa. Cierra las aplicaciones que estén grabando o en llamada y vuelve a intentarlo.",
  "record.captureErrorDeviceMissing":
    "No hay micrófono disponible. Asegúrate de que el dispositivo esté conectado y activado en los ajustes de sonido del sistema y haz clic en Actualizar.",
  "record.captureErrorConfigUnsupported":
    "El formato de audio de este dispositivo no se puede usar para capturar. Prueba con otro dispositivo de entrada o desconéctalo y vuelve a conectarlo.",
  "record.captureErrorStreamError":
    "El flujo de audio se detuvo: puede que se haya desconectado el dispositivo o revocado el permiso.",
  "record.captureErrorWriteError":
    "No se pudo escribir el archivo de grabación: puede que el disco esté lleno, no sea escribible o que la cola de escritura esté saturada. Detén la grabación, revisa el disco y vuelve a intentarlo.",
  "record.captureErrorSilentInput":
    "El dispositivo se abre, pero no se recibe señal de sonido. Puede que el micrófono esté desconectado, silenciado por hardware o en uso por otro programa. Comprueba que esté conectado y no silenciado y vuelve a intentarlo.",
  "record.captureErrorOther": "Error al capturar el micrófono.",
  "record.captureErrorDetail": "Detalles: {message}",
};
