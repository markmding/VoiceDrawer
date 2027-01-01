// Settings page (SettingsPage.svelte) UI strings —— Spanish
//
// Notes:
// - Technical identifiers (`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` /
//   `RMS` / `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM`, …) are kept
//   verbatim across all languages; there is nothing to translate.
// - `settings.savedWithWarnings` carries a `{n}` placeholder filled in at runtime.
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine` contain inline
//   `<strong>` markup rendered with `{@html}`; keep those two tags as they are.
export const settings: Record<string, string> = {
  // ── Loading and notices ──
  "settings.loading": "Cargando…",
  "settings.configSaved": "Ajustes guardados",
  "settings.unsavedLeave": "Esta página tiene ajustes sin guardar. Si sales, se descartarán. ¿Salir de todos modos?",
  "settings.savedWithWarnings": "Guardado, {n} advertencias",
  "settings.savedWarningsTitle": "Mostrar detalles de las advertencias",
  "settings.confirmDeleteKey":
    "¿Eliminar esta API Key del llavero del sistema? Las tareas relacionadas empezarán a fallar en la autenticación de inmediato y no se podrá recuperar.",
  "settings.keyStored": "Clave guardada en el llavero del sistema",
  "settings.keyDeleted": "Clave eliminada",
  "settings.defaultWakeWord": "Nueva palabra de activación",
  "settings.wakeWordItem": "Palabra de activación {n}",
  "settings.thresholdItem": "Sensibilidad {n}",

  // ── Switch vs. parameter grouping hints ──
  // Switches take effect and are written immediately; parameters wait for the
  // unified "Save" button at the bottom.
  "settings.tagInstant": "Se aplica ya",
  "settings.tagPending": "Sin guardar",
  "settings.applied": "Aplicado",
  "settings.pendingHint": "Algunos parámetros aún no están guardados; haz clic en Guardar para escribirlos.",
  "settings.noPendingHint": "Todos los parámetros están guardados. Los cambios en los interruptores se aplican de inmediato.",

  // ── Processing flow (kept at the top: the switches users look for first) ──
  "settings.flow": "Flujo de procesamiento",
  "settings.autoAsr": "Transcripción automática (en cola justo después de importar)",
  "settings.autoLlm": "Resumen automático (en cola justo después de transcribir)",
  "settings.chineseSimplified": "Convertir el chino a simplificado",
  "settings.simplifyAll": "Transcripciones existentes",
  "settings.simplifyAllAction": "Convertir a simplificado",
  "settings.simplifyAllRunning": "Convirtiendo…",
  "settings.simplifyAllConfirm": "¿Convertir las transcripciones existentes y los borradores refinados a chino simplificado? Las ediciones que hayas escrito tú no se tocan.",
  "settings.simplifyAllDone": "Se convirtieron {n} transcripciones",
  "settings.hintSimplifyAll": "Solo el texto de transcripción y refinado",
  "settings.hintFlow":
    "Ambas automatizaciones están desactivadas de forma predeterminada: las grabaciones y los archivos escaneados solo se registran. Haz clic en Procesar en la Biblioteca de grabaciones para completarlo todo de una vez: las grabaciones sin transcribir se ponen en cola para transcribir y las transcritas sin borrador refinado se ponen en cola para resumir. Activa Transcripción automática para ponerlas en cola justo después de importar; Resumen automático decide si se resume después de transcribir.",

  // ── General ──
  "settings.general": "General",
  "settings.uiLanguage": "Idioma de la interfaz",
  "settings.languageSystem": "Según el sistema",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Tema",
  "settings.themeSystem": "Según el sistema",
  "settings.themeLight": "Claro",
  "settings.themeDark": "Oscuro",
  "settings.recursiveScan": "Explorar subdirectorios de forma recursiva",

  // ── Recording ──
  "settings.recording": "Grabación",
  "settings.maxDurationSecs": "Duración máxima por grabación (segundos)",
  "settings.silenceThreshold": "Umbral de silencio (RMS)",
  "settings.silenceWarnSecs": "Retardo de aviso de silencio (segundos)",

  // ── Archive ──
  "settings.archive": "Archivo",
  "settings.archiveStrategy": "Estrategia de archivo",
  "settings.archiveNone": "No archivar automáticamente",
  "settings.archiveCopy": "Solo copiar",
  "settings.archiveMove": "Mover el archivo original (las importaciones se siguen copiando)",
  "settings.archiveDir": "Carpeta de archivo",
  "settings.openArchiveDir": "Abrir carpeta de archivo",
  "settings.hintArchive":
    "Se ejecuta cuando el refinado se completa con éxito. Copiar deja un duplicado en assets/archive dentro de la carpeta de datos. Mover solo se aplica a las grabaciones hechas en la aplicación; los archivos importados nunca se eliminan de sus propias carpetas. Si el archivo falla, las notas no se ven afectadas; reinténtalo desde la fila desplegada en la biblioteca de grabaciones.",

  // ── Wake word ──
  "settings.wakeWord": "Palabra de activación",
  "settings.enable": "Activar",
  "settings.sensitivity": "Sensibilidad",
  // Microphone check: required before wake word can be enabled
  "settings.kwsMicCheck": "Comprobación del micrófono",
  "settings.kwsMicCheckAction": "Comprobar micrófono",
  "settings.kwsMicChecking": "Comprobando…",
  "settings.kwsMicOk": "micrófono disponible",
  "settings.kwsMicFail": "micrófono no disponible",
  "settings.kwsNeedMic":
    "El micrófono debe superar la comprobación para poder activar la palabra de activación: los comandos se escuchan a través del micrófono, así que nunca llegarían si el dispositivo no sirve.",
  "settings.commandWindowMs": "Ventana de comandos (ms)",
  "settings.hintCommandWindow":
    "Tras la activación, se aceptan los comandos «Iniciar»/«Detener» dentro de esta ventana",
  "settings.cooldownMs": "Enfriamiento (ms)",
  "settings.playSound": "Reproducir un sonido de aviso",
  "settings.showPopup": "Mostrar la ventana principal al activar la palabra",
  "settings.addWakeWord": "Añadir palabra de activación",
  "settings.noteWakeWordUsage":
    "Las palabras de activación deben evitar el vocabulario común de reuniones. «Iniciar» y «Detener» aparecen con demasiada frecuencia en las reuniones para servir como palabras de activación; aquí solo se usan como <strong>palabras de comando</strong>, así que primero debes activar la aplicación y luego dar el comando.",
  "settings.noteWakeWordEngine":
    "Las palabras de activación deben evitar el vocabulario común de reuniones. «Iniciar» y «Detener» aparecen con demasiada frecuencia en las reuniones, así que solo se usan como <strong>palabras de comando</strong>: di primero la palabra de activación y luego da el comando dentro de la ventana de comandos.",

  // ── Remote ASR / LLM / vector store: shared field labels ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Modelo",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Establecida (escribe para reemplazarla)",
  "settings.keyPlaceholderUnset": "Sin establecer",

  // ── ASR model ──
  "settings.remoteAsr": "Modelo de ASR",
  "settings.timeoutSecs": "Tiempo de espera (segundos)",

  // ── LLM ──
  "settings.temperature": "Temperatura",
  "settings.maxOutputTokens": "Máximo de tokens de salida",
  "settings.mapThresholdTokens": "Umbral de Map-Reduce (tokens)",
  "settings.hintMapReduce": "Los textos más largos pasan a Map-Reduce por encima de este valor",

  // ── Tasks ──
  "settings.tasks": "Tareas",
  "settings.concurrency": "Concurrencia máxima",
  "settings.hintConcurrency": "Se aplica tras reiniciar la aplicación",
  "settings.maxRetry": "Reintentos máximos",
  "settings.chunkMaxMib": "Límite de tamaño por fragmento (MiB)",
  "settings.hintChunkMaxMib": "El límite remoto es 25 MiB; deja algo de margen",
  "settings.chunkOverlapSecs": "Solapamiento de fragmentos (segundos)",
  "settings.taskTimeoutSecs": "Tiempo de espera de la tarea (s)",
  "settings.hintTaskTimeout": "Tiempo límite estricto para cada intento de una tarea; si se agota, se aborta y se marca como fallida para que un trabajo atascado no bloquee toda la concurrencia.",

  // ── Window and tray ──
  "settings.windowAndTray": "Ventana y bandeja del sistema",
  "settings.trayEnabled": "Activar la bandeja del sistema",
  "settings.trayOn": "Bandeja activada",
  "settings.trayOff": "Bandeja desactivada",
  "settings.hintTray": "Cuando está desactivada, no se registra ningún icono en la bandeja; cerrar o minimizar la ventana no la ocultará en la bandeja.",
  "settings.closeToTray": "Al cerrar, minimizar a la bandeja",
  "settings.hintKeepRunning": "Al minimizar a la bandeja al cerrar, la aplicación sigue ejecutándose en segundo plano; la palabra de activación y los atajos globales necesitan que la aplicación siga abierta",
  "settings.minimizeToTray": "Minimizar a la bandeja",
  "settings.hintMinimizeToTray": "Al hacer clic en minimizar, la ventana se oculta en la bandeja en lugar de la barra de tareas; activa primero la bandeja del sistema",
  "settings.autostart": "Iniciar en la bandeja al iniciar sesión",
  "settings.hintAutostart": "Se inicia en segundo plano tras iniciar sesión en Windows; activa primero la bandeja del sistema. Desactivar el interruptor principal de la bandeja también desactiva esto",

  // ── Global shortcuts ──
  "settings.shortcuts": "Atajos globales",
  "settings.shortcutsEnabled": "Activar atajos globales",
  "settings.shortcutsHint": "Funcionan aunque la ventana no tenga el foco, p. ej. CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Iniciar / detener grabación",
  "settings.shortcutKws": "Activar o desactivar la escucha de la palabra de activación",
  "settings.shortcutSilence": "Insertar marca de silencio",
  "settings.shortcutPlaceholder": "Déjalo vacío para desvincular",
  "settings.shortcutsFailed": "No se pudieron registrar estos atajos:",
  "settings.shortcutDuplicate": "Duplicado de otro atajo",
  "settings.shortcutRejected": "Rechazado por el sistema: {reason}",

  // ── Wake word engine ──
  "settings.wakeEngine": "Motor de palabras de activación",
  "settings.kwsModelMissingTitle": "No se encontró el directorio del modelo KWS: ",
  "settings.kwsModelMissingHint":
    "Descarga el modelo KWS de chino para sherpa-onnx (encoder/decoder/joiner/tokens) y colócalo en ese directorio.",

  // ── Speaker diarization ──
  "settings.diarization": "Diarización de hablantes",
  "settings.diarizationModelMissingTitle": "No se encontró el modelo de diarización: ",
  "settings.diarizationModelMissingHint":
    "Requiere un modelo de segmentación de pyannote y un modelo de embeddings 3D-Speaker (ambos .onnx).",
  "settings.noteDiarization":
    "Los resultados de la diarización se anotan en los segmentos de la transcripción según su solapamiento temporal (los segmentos con menos del 30 % de solapamiento quedan sin anotar para evitar falsos positivos por solapamiento de voces). Puedes ejecutar la diarización en una sola grabación desde la página Biblioteca.",

  // ── Embedding model ──
  "settings.vectorKb": "Modelo de embeddings",
  "settings.vectorDimension": "Dimensión del vector",
  "settings.hintRebuildIndex": "Cambiar el modelo requiere reconstruir el índice",
  "settings.topK": "Resultados a recuperar",
  "settings.kbProvider": "Origen de los embeddings",
  "settings.kbProviderRemote": "API remota",
  "settings.kbProviderLocal": "Complemento local",
  "settings.kbLocalPlugin": "Modelo de embeddings local",
  "settings.kbLocalPluginAuto": "Automático (primer complemento utilizable)",
  "settings.kbLocalNoPlugin":
    "Aún no hay ningún complemento local de embeddings utilizable. Sigue los pasos de la página Complementos para instalar llama-embedding y un modelo GGUF.",
  "settings.hintKbLocal":
    "Totalmente sin conexión: llama.cpp se ejecuta como subproceso y carga un modelo GGUF local. Los vectores locales y remotos no son intercambiables, así que debes reconstruir el índice tras cambiar de opción.",
  "settings.hintKbRemote":
    "Llama a un endpoint /v1/embeddings compatible con OpenAI. Los vectores remotos y locales no son intercambiables, así que debes reconstruir el índice tras cambiar de opción.",

  // ── Transcription engine (provider selection, mirrors the vector KB) ──
  "settings.asrProvider": "Motor de transcripción",
  "settings.asrProviderRemote": "API remota",
  "settings.asrProviderLocal": "ASR con complemento local",
  "settings.asrLocalPlugin": "Complemento local de ASR",
  "settings.asrLocalPluginAuto": "Automático (primer complemento utilizable)",
  "settings.asrLocalNoPlugin":
    "Aún no hay ningún complemento local de ASR utilizable. Sigue los pasos de la página Complementos para instalar whisper-local y su archivo de modelo.",
  "settings.hintAsrLocal":
    "Totalmente sin conexión: invoca el complemento local whisper-cli sobre el audio. Una vez seleccionado Local, la API remota deja de participar en la transcripción.",
  "settings.hintAsrRemote":
    "Llama a un endpoint /v1/audio/transcriptions compatible con OpenAI. Los fallos remotos NO se recurren al modo local; si hace falta, vuelve a Local manualmente.",

  // ── Models page ──
  "models.lead":
    "Los modelos en la nube y las credenciales de API están aquí. Guarda abajo tras editar; las claves API se escriben por separado en el llavero del sistema y nunca se guardan en el archivo de configuración.",

  // ── Export ──
  "settings.export": "Exportación",
  "settings.pandocPath": "Ruta de pandoc",
  "settings.exportDefaultDir": "Carpeta de exportación predeterminada",
  "settings.exportDefaultDirPlaceholder": "Vacío = carpeta exports dentro del directorio de datos",
  "settings.exportDefaultDirChoose": "Elegir carpeta…",
  "settings.exportDefaultDirClear": "Usar predeterminada",
  "settings.placeholderPandocPath": "Se usa cuando pandoc no está en el PATH",
  "settings.pdfEngine": "Motor de PDF",
  "settings.pdfEngineAuto": "Automático (preferir typst)",
  "settings.pdfEngineFromPlugin": "complemento: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "No se detectó ningún motor de PDF; la exportación a PDF no está disponible",
  "settings.defaultExporter": "Complemento de exportación predeterminado",
  "settings.defaultExporterNone": "Sin complemento (estilo predeterminado de pandoc)",
  "settings.exporterBundled": "incluido",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "No se encontró pandoc: solo se puede exportar en Markdown; los demás formatos no están disponibles.",

  // ── Status badges ──
  "settings.enabled": "Activado",
  "settings.disabled": "Desactivado",
  "settings.modelReady": "Modelo listo",
  "settings.modelMissing": "Falta el modelo",

  // ── Action buttons ──
  "settings.save": "Guardar",
  "settings.delete": "Eliminar",
  "settings.saveConfig": "Guardar ajustes",

  // ── Notes ──
  "settings.noteKeychain":
    "Las claves se escriben en el llavero del sistema (Administrador de credenciales de Windows / Llavero de macOS / Secret Service de Linux); nunca se guarda texto plano en el archivo de configuración ni en la base de datos.",

  // ---- Comprobación del entorno (en 0.9.0 se trasladó de la página Complementos al final de la página Ajustes; en 0.12.0 se añadió ffmpeg) ----
  "settings.environmentTitle": "Comprobación del entorno",
  "settings.environmentRecheck": "Comprobar de nuevo",

  // ---- Limpieza del almacenamiento (archivos temporales / de caché) ----
  "settings.storageCleanup": "Limpiar almacenamiento",
  "settings.storageBusyLabel": "Limpiando…",
  "settings.storageBusy": "{n} tarea(s) en ejecución. Espera a que terminen antes de limpiar.",
  "settings.storageNothing": "No hay archivos temporales que limpiar.",
  "settings.storageConfirm": "¿Liberar unos {size} de archivos temporales (las grabaciones y transcripciones no se tocan)? ¿Continuar?",
  "settings.storageDone": "Limpieza completada; se liberaron {size}.",
  "settings.storageDonePartial": "Se liberaron {size}; no se pudieron limpiar {n} elemento(s).",
  "settings.storageCat.serverLogs": "Registros del servidor local de embeddings",
  "settings.storageCat.asrProbe": "Audio de prueba de transcripción",
  "settings.storageCat.exportTmp": "Carpetas temporales de exportación",
  "settings.storageCat.asrStage": "Carpeta de preparación de transcripción",
  "settings.storageCat.chunks": "Fragmentos de audio sobrantes",
  "settings.environmentPdfEngine": "Motor de PDF",
  "settings.environmentCjkFont": "Fuente CJK",
  "settings.environmentMic": "Micrófono",
  "settings.environmentMicUnavailable": "Captura no disponible",
  "settings.micNoSignal": "Se abre, pero no hay señal de sonido",
  "settings.environmentMicOpenSettings": "Abrir ajustes del micrófono",
  "settings.environmentNotInstalled": "No instalado",
  "settings.environmentNotDetected": "No detectado",
  "settings.environmentFfmpegOptional": " (opcional: el audio se decodifica con el decodificador integrado, así que nada deja de funcionar sin él)",
  "settings.environmentFfmpegBroken": "Encontrado, pero no se puede ejecutar",
  "settings.environmentPdfEngineRecommended": " (se recomienda typst)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc tiene licencia GPL v2+, así que incluirlo en el instalador conllevaría la obligación de ofrecer el código fuente; los usuarios lo instalan por su cuenta y la aplicación solo lo detecta e invoca. Sin una fuente CJK, el texto chino del PDF **desaparecerá por completo** (no se convertirá en caracteres corruptos), así que la exportación comprueba de antemano que haya una.",
  "settings.pandocSourcePath": "(desde el PATH)",
  "settings.pandocSourceConfigured": "(desde ruta personalizada)",
  "settings.pandocSourcePlugin": "(desde complemento incluido)",

  // ---- Página de ajustes de modelos: autocomprobación de conectividad y semántica de la desactivación ----
  "models.testAction": "Probar conexión",
  "models.testing": "Probando…",
  "models.testOk": "Conexión correcta",
  "models.testFail": "Error de conexión",
  "models.asrDisabledHint": "Cuando está desactivado, la transcripción no está disponible (no se ejecuta ni local ni remoto).",
  "models.llmDisabledHint": "Cuando está desactivado, los resúmenes automáticos se omiten sin ponerse en cola; al hacer clic manualmente en Resumir se avisa de que el LLM está desactivado en los ajustes de Modelos.",
  "models.kbDisabledHint": "Cuando está desactivado, la entrada de Q&A de la base de conocimiento no está disponible; los datos del índice existente se conservan.",
  "settings.recycleRetention": "Retención de la papelera de reciclaje",
  "settings.hintRecycleRetention": "Las grabaciones, transcripciones y actas eliminadas van primero a la papelera de reciclaje de la aplicación; al caducar o al vaciarla manualmente se mueven a la papelera de reciclaje del sistema operativo, nunca se eliminan de forma permanente.",
  "settings.recycleDays7": "7 días (una semana)",
  "settings.recycleDays30": "30 días (un mes)",
  "settings.recycleDays90": "90 días (un trimestre)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "El idioma de la interfaz también se usa para la salida de resúmenes, pulido y preguntas y respuestas. SenseVoice local solo admite chino, inglés, japonés, coreano y cantonés; los demás idiomas recurren a la detección automática. Los modelos de embeddings locales están optimizados para chino, así que la recuperación en la base de conocimiento en otros idiomas puede ser limitada.",
};
