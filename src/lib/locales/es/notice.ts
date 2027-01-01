// Backend notices (`UserNotice`) — Spanish
//
// Keys are mapped from backend codes by `src/lib/warnings.svelte.ts`.
// Technical identifiers (pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL, …) stay verbatim.
export const notice: Record<string, string> = {
  // ── Config validation ──
  "notice.config.concurrencyZero": "La concurrencia de tareas es 0; las tareas no pueden ejecutarse",
  "notice.config.chunkMaxZero": "El límite de tamaño de fragmento es 0; la fragmentación fallará",
  "notice.config.asrBaseUrlEmpty": "La Base URL del ASR remoto está vacía",
  "notice.config.llmBaseUrlEmpty": "La Base URL del LLM está vacía",
  "notice.config.kwsNoWakeWords": "La escucha por palabra clave está activada, pero no hay ninguna palabra de activación definida",
  "notice.config.kwsThresholdMismatch":
    "Las palabras de activación y los valores de sensibilidad no coinciden en cantidad; se rellenarán los huecos con los valores predeterminados",

  // ── Config read/write ──
  "notice.config.readFailed": "No se pudo leer el archivo de configuración; se usan los valores predeterminados: {error}",
  "notice.config.parseFailed": "El archivo de configuración está mal formado; se usan los valores predeterminados: {error}",
  "notice.config.backedUp": "El archivo original se guardó como copia de seguridad en {path}",
  "notice.config.backupFailed":
    "No se pudo hacer copia de seguridad del archivo original ({error}); sigue en su sitio y se sobrescribirá al guardar de nuevo",
  "notice.config.migrated":
    "Ajustes actualizados: la transcripción y el resumen automáticos ahora están desactivados de forma predeterminada. Usa «Procesar» en una biblioteca de grabaciones para ejecutarlos por lotes.",

  // ── Export environment ──
  "notice.export.customPandocMissing":
    "La ruta personalizada de pandoc no existe ({path}); se usará el pandoc del PATH",
  "notice.export.pluginPandoc":
    "Se usa el pandoc incluido en el complemento exportador (no el del sistema). Se recomienda instalar pandoc en el sistema para una mejor compatibilidad.",
  "notice.export.pandocMissing":
    "No se encontró pandoc. Instálalo para habilitar la exportación a docx / pdf / html (la exportación a md sigue funcionando).",
  "notice.export.pandocOld":
    "La versión de pandoc {version} es antigua; se recomienda actualizar a 3.0+ (el motor Typst y las sugerencias de fuentes CJK requieren 3.x)",
  "notice.export.noPdfEngine":
    "No se encontró un motor de PDF utilizable (se recomienda typst); la exportación a PDF no está disponible",
  "notice.export.pdfEngineConflict":
    "El motor de PDF {engine} está declarado por varios complementos ({plugins}); se omite el motor. Conserva solo uno de ellos.",
  "notice.export.pdfEngineRuntimeMissing":
    "El motor de PDF {engine} del complemento {plugin} no está disponible: falta el ejecutable ({path})",
  "notice.export.noCjkFont":
    "No se detectó ninguna fuente CJK; el texto chino en los PDF puede aparecer en blanco (no como caracteres corruptos)",

  // ── Export result ──
  "notice.export.cjkFontMissing":
    "No se detectó ninguna fuente CJK del sistema: el texto chino del PDF podría desaparecer por completo. Instala una fuente Noto CJK y vuelve a intentarlo.",
  "notice.export.verifyFailed":
    "No se pudo verificar el texto chino del PDF (falló pdftotext): {detail}",
  "notice.export.verifyNoPdftotext":
    "No se pudo verificar el texto chino del PDF: pdftotext (poppler) no está instalado. Si al abrirlo falta el chino, instala una fuente CJK y vuelve a exportar.",
  "notice.export.verifyError": "No se pudo verificar el texto chino del PDF: {detail}",

  // ── Command errors (error.*) ──
  "error.library.pathMissing": "El directorio no existe: {path}",
  "error.library.pathInvalid": "No se pudo resolver la ruta del directorio: {path}",
  "error.library.pathNotDir": "No es un directorio: {path}",
  "error.library.pathOverlap":
    "Este directorio se solapa con la biblioteca activada «{name}» (mismo directorio o un subdirectorio). Quita uno de los dos primero; de lo contrario, los mismos archivos se importarían y transcribirían dos veces.",
  "error.library.notFound": "No se encontró la biblioteca de grabaciones: {id}",
  "error.database.locked": "La base de datos no está disponible temporalmente. Inténtalo de nuevo.",
  "error.database.queryFailed": "No se pudieron leer los datos locales. Inténtalo de nuevo: {detail}",
  "error.export.transcriptMissing": "La transcripción no existe; puede que se haya eliminado",
  "error.export.pluginMissing": "No se encontró el complemento de exportación: {id}",
  "error.export.pandocMissing":
    "No se encontró pandoc. Instálalo y vuelve a intentarlo (la exportación a md sigue funcionando).",
  "error.task.notCancellable":
    "La tarea no existe o ya ha terminado; no se puede cancelar",
  "error.task.notSuspendable":
    "La tarea no existe o ya está en ejecución; no se puede suspender",
  "error.task.notResumable":
    "La tarea no existe o no está suspendida; no se puede reanudar",
  "error.task.notDeletable":
    "La tarea no existe o se está ejecutando ahora mismo (cancélala primero)",
  "error.task.stillRunning":
    "La tarea sigue en ejecución; espera a que termine antes de reintentarla",
  "error.task.notRetryable": "La tarea no existe o sigue en cola/en ejecución",
  "error.recording.archiveDisabled":
    "La estrategia de archivo está configurada como «no archivar automáticamente»",
  "error.kb.disabled": "La base de conocimiento está desactivada en los ajustes de Modelos",
  "error.llm.disabled": "El LLM está desactivado en los ajustes de Modelos",
  "error.transcript.noText":
    "Aún no hay texto que resumir. Transcríbelo o edítalo primero.",
  "error.transcript.notFound": "La transcripción no existe; puede que se haya eliminado",
  "error.transcript.noRecording":
    "Esta transcripción no tiene una grabación vinculada, así que no se puede resumir",
  "error.transcript.emptyTitle": "El título no puede estar vacío",
  "error.secret.notFound": "El secreto no existe",
  "error.secret.unavailable": "El llavero del sistema no está disponible: {detail}",
  "error.secret.failed": "Error en la operación del llavero: {detail}",
  "error.diarization.modelMissing":
    "No se encontró el directorio del modelo de diarización de hablantes. Rutas buscadas: {paths}",
  "error.diarization.noTranscript":
    "Esta grabación aún no tiene transcripción, así que no se puede ejecutar la diarización",
  "error.diarization.decodeFailed":
    "Esta grabación no se puede usar para la diarización (normaliza el audio primero): {detail}",
  "error.recording.notFound": "No se encontró la grabación: {uuid}",
  "error.docs.changedDuringProcess":
    "El documento cambió durante la síntesis. El resultado se ha descartado; vuelve a intentarlo.",
  "error.llmTemplate.missingPlaceholder":
    "A la plantilla de prompt le falta el marcador {placeholder}. Añádelo al prompt de usuario antes de guardar.",
  "notice.kb.syncFailed":
    "Falló la sincronización en segundo plano de la base de conocimiento; se volvió a poner en cola para un reintento automático más tarde: {error}",
};
