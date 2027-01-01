// Backend notices (`UserNotice`) — English
//
// Keys are mapped from backend codes by `src/lib/warnings.svelte.ts`.
// Technical identifiers (pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL, …) stay verbatim.
export const notice: Record<string, string> = {
  // ── Config validation ──
  "notice.config.concurrencyZero": "Task concurrency is 0 — tasks cannot run",
  "notice.config.chunkMaxZero": "Chunk size limit is 0 — chunking will fail",
  "notice.config.asrBaseUrlEmpty": "Remote ASR Base URL is empty",
  "notice.config.llmBaseUrlEmpty": "LLM Base URL is empty",
  "notice.config.kwsNoWakeWords": "Keyword listening is on but no wake word is set",
  "notice.config.kwsThresholdMismatch":
    "Wake words and sensitivity entries differ in count; defaults will fill the gaps",

  // ── Config read/write ──
  "notice.config.readFailed": "Could not read the config file; defaults are in use: {error}",
  "notice.config.parseFailed": "The config file is malformed; defaults are in use: {error}",
  "notice.config.backedUp": "The original file was backed up as {path}",
  "notice.config.backupFailed":
    "Could not back up the original file ({error}); it is still in place and will be overwritten on the next save",
  "notice.config.migrated":
    "Settings upgraded: auto transcribe / auto summarize now default to off. Use “Process” on a recording library for batch runs.",

  // ── Export environment ──
  "notice.export.customPandocMissing":
    "The custom pandoc path does not exist ({path}); using pandoc from PATH",
  "notice.export.pluginPandoc":
    "Using the exporter plugin's bundled pandoc (not system-wide). Installing system pandoc is recommended for better compatibility.",
  "notice.export.pandocMissing":
    "pandoc was not found. Install it to enable docx / pdf / html export (md export still works).",
  "notice.export.pandocOld":
    "pandoc {version} is old; upgrading to 3.0+ is recommended (the Typst engine and CJK font hints need 3.x)",
  "notice.export.noPdfEngine":
    "No usable PDF engine found (typst recommended); PDF export is unavailable",
  "notice.export.pdfEngineConflict":
    "PDF engine {engine} is claimed by multiple plugins ({plugins}); the engine is skipped. Keep only one of them.",
  "notice.export.pdfEngineRuntimeMissing":
    "PDF engine {engine} from plugin {plugin} is unavailable: the executable is missing ({path})",
  "notice.export.noCjkFont":
    "No CJK font detected; Chinese text in PDFs may render blank (not garbled)",

  // ── Export result ──
  "notice.export.cjkFontMissing":
    "No system CJK font detected: Chinese text in the PDF may vanish entirely. Install a Noto CJK font and retry.",
  "notice.export.verifyFailed":
    "Could not verify Chinese text in the PDF (pdftotext failed): {detail}",
  "notice.export.verifyNoPdftotext":
    "Could not verify Chinese text in the PDF: pdftotext (poppler) is not installed. If Chinese is missing when you open it, install a CJK font and export again.",
  "notice.export.verifyError": "Could not verify Chinese text in the PDF: {detail}",

  // ── Command errors (error.*) ──
  "error.library.pathMissing": "Directory does not exist: {path}",
  "error.library.pathInvalid": "Could not resolve the directory path: {path}",
  "error.library.pathNotDir": "Not a directory: {path}",
  "error.library.pathOverlap":
    "This directory overlaps the enabled library “{name}” (same directory or a subdirectory). Remove one of them first, otherwise the same files would be imported and transcribed twice.",
  "error.library.notFound": "Recording library not found: {id}",
  "error.database.locked": "The database is temporarily unavailable. Please try again.",
  "error.database.queryFailed": "Could not read local data. Please try again: {detail}",
  "error.export.transcriptMissing": "The transcript does not exist; it may have been deleted",
  "error.export.pluginMissing": "Export plugin not found: {id}",
  "error.export.pandocMissing":
    "pandoc was not found. Install it and retry (md export still works).",
  "error.task.notCancellable":
    "The task does not exist or has already finished; it cannot be cancelled",
  "error.task.notSuspendable":
    "The task does not exist or is already running; it cannot be suspended",
  "error.task.notResumable":
    "The task does not exist or is not suspended; it cannot be resumed",
  "error.task.notDeletable":
    "The task does not exist or is currently running (cancel it first)",
  "error.task.stillRunning":
    "The task is still running; wait for it to finish before retrying",
  "error.task.notRetryable": "The task does not exist, or is still queued/running",
  "error.recording.archiveDisabled":
    "Archive strategy is set to “do not archive automatically”",
  "error.kb.disabled": "The knowledge base is disabled in Model settings",
  "error.llm.disabled": "The LLM is disabled in Model settings",
  "error.transcript.noText":
    "There is no text to summarize yet. Transcribe or edit it first.",
  "error.transcript.notFound": "The transcript does not exist; it may have been deleted",
  "error.transcript.noRecording":
    "This transcript has no linked recording, so it cannot be summarized",
  "error.transcript.emptyTitle": "The title cannot be empty",
  "error.secret.notFound": "The secret does not exist",
  "error.secret.unavailable": "The system keychain is unavailable: {detail}",
  "error.secret.failed": "Keychain operation failed: {detail}",
  "error.diarization.modelMissing":
    "Speaker diarization model directory not found. Searched: {paths}",
  "error.diarization.noTranscript":
    "This recording has no transcript yet, so diarization cannot run",
  "error.diarization.decodeFailed":
    "This recording cannot be used for diarization (normalize the audio first): {detail}",
  "error.recording.notFound": "Recording not found: {uuid}",
  "error.docs.changedDuringProcess":
    "The document changed while it was being summarized. This result was discarded; please try again.",
  "error.llmTemplate.missingPlaceholder":
    "The prompt template is missing the {placeholder} placeholder. Add it to the user prompt before saving.",
  "notice.kb.syncFailed":
    "Knowledge base background sync failed and was re-queued for an automatic retry later: {error}",
};
