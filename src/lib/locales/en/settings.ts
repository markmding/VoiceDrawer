// Settings page (SettingsPage.svelte) UI strings —— English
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
  "settings.loading": "Loading…",
  "settings.configSaved": "Settings saved",
  "settings.unsavedLeave": "This page has unsaved settings. Leaving will discard them. Leave anyway?",
  "settings.savedWithWarnings": "Saved, {n} warnings",
  "settings.savedWarningsTitle": "Show warning details",
  "settings.confirmDeleteKey":
    "Delete this API Key from the system keychain? Related tasks will start failing authentication immediately, and it cannot be recovered.",
  "settings.keyStored": "Key stored in the system keychain",
  "settings.keyDeleted": "Key deleted",
  "settings.defaultWakeWord": "New wake word",
  "settings.wakeWordItem": "Wake word {n}",
  "settings.thresholdItem": "Sensitivity {n}",

  // ── Switch vs. parameter grouping hints ──
  // Switches take effect and are written immediately; parameters wait for the
  // unified "Save" button at the bottom.
  "settings.tagInstant": "Applies now",
  "settings.tagPending": "Not saved",
  "settings.applied": "Applied",
  "settings.pendingHint": "Some parameters are not saved yet — click Save to write them.",
  "settings.noPendingHint": "All parameters are saved. Switch changes apply immediately.",

  // ── Processing flow (kept at the top: the switches users look for first) ──
  "settings.flow": "Processing flow",
  "settings.autoAsr": "Auto transcribe (queue right after import)",
  "settings.autoLlm": "Auto summarize (queue right after transcription)",
  "settings.chineseSimplified": "Convert Chinese to Simplified",
  "settings.simplifyAll": "Existing transcripts",
  "settings.simplifyAllAction": "Convert to Simplified",
  "settings.simplifyAllRunning": "Converting…",
  "settings.simplifyAllConfirm": "Convert existing transcripts and refined drafts to Simplified Chinese? Edits you wrote yourself are left untouched.",
  "settings.simplifyAllDone": "Converted {n} transcripts",
  "settings.hintSimplifyAll": "Transcript and refined text only",
  "settings.hintFlow":
    "Both automations are off by default: recordings and scanned files are only registered. Click Process in the Recording Library to fill in everything at once — untranscribed recordings are queued for transcription, transcribed ones without a refined draft are queued for summarizing. Turn on Auto transcribe to queue right after import; Auto summarize decides whether summarizing follows transcription.",

  // ── General ──
  "settings.general": "General",
  "settings.uiLanguage": "Interface language",
  "settings.languageSystem": "Follow system",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Theme",
  "settings.themeSystem": "Follow system",
  "settings.themeLight": "Light",
  "settings.themeDark": "Dark",
  "settings.recursiveScan": "Recurse into subdirectories",

  // ── Recording ──
  "settings.recording": "Recording",
  "settings.maxDurationSecs": "Max duration per recording (seconds)",
  "settings.silenceThreshold": "Silence threshold (RMS)",
  "settings.silenceWarnSecs": "Silence warning delay (seconds)",

  // ── Archive ──
  "settings.archive": "Archive",
  "settings.archiveStrategy": "Archive strategy",
  "settings.archiveNone": "Do not archive automatically",
  "settings.archiveCopy": "Copy only",
  "settings.archiveMove": "Move original file (imports are still copied)",
  "settings.archiveDir": "Archive folder",
  "settings.openArchiveDir": "Open archive folder",
  "settings.hintArchive":
    "Runs after refinement succeeds. Copy leaves a duplicate in assets/archive under the data folder. Move only applies to recordings made in the app; imported files are never removed from their own folders. A failed archive does not affect the notes — retry from the expanded row in the recording library.",

  // ── Wake word ──
  "settings.wakeWord": "Wake word",
  "settings.enable": "Enable",
  "settings.sensitivity": "Sensitivity",
  // Microphone check: required before wake word can be enabled
  "settings.kwsMicCheck": "Microphone check",
  "settings.kwsMicCheckAction": "Check microphone",
  "settings.kwsMicChecking": "Checking…",
  "settings.kwsMicOk": "microphone available",
  "settings.kwsMicFail": "microphone unavailable",
  "settings.kwsNeedMic":
    "The microphone must pass the check before wake word can be enabled — commands are heard through the microphone, so they would never arrive if the device is unusable.",
  "settings.commandWindowMs": "Command window (ms)",
  "settings.hintCommandWindow":
    "After waking up, \"Start\"/\"Stop\" commands are accepted within this window",
  "settings.cooldownMs": "Cooldown (ms)",
  "settings.playSound": "Play a cue sound",
  "settings.showPopup": "Show the main window on wake word",
  "settings.addWakeWord": "Add wake word",
  "settings.noteWakeWordUsage":
    "Wake words should avoid common meeting vocabulary. \"Start\" and \"Stop\" come up far too often in meetings to work as wake words; here they are only used as <strong>command words</strong>, so you must wake the app up first and then give the command.",
  "settings.noteWakeWordEngine":
    "Wake words should avoid common meeting vocabulary. \"Start\" and \"Stop\" come up far too often in meetings, so they are only used as <strong>command words</strong> — say the wake word first, then give the command within the command window.",

  // ── Remote ASR / LLM / vector store: shared field labels ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Model",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Set (type to replace)",
  "settings.keyPlaceholderUnset": "Not set",

  // ── ASR model ──
  "settings.remoteAsr": "ASR model",
  "settings.timeoutSecs": "Timeout (seconds)",

  // ── LLM ──
  "settings.temperature": "Temperature",
  "settings.maxOutputTokens": "Max output tokens",
  "settings.mapThresholdTokens": "Map-Reduce threshold (tokens)",
  "settings.hintMapReduce": "Longer text switches to Map-Reduce above this value",

  // ── Tasks ──
  "settings.tasks": "Tasks",
  "settings.concurrency": "Max concurrency",
  "settings.hintConcurrency": "Takes effect after restarting the app",
  "settings.maxRetry": "Max retries",
  "settings.chunkMaxMib": "Chunk size limit (MiB)",
  "settings.hintChunkMaxMib": "Remote limit is 25MiB — leave some headroom",
  "settings.chunkOverlapSecs": "Chunk overlap (seconds)",
  "settings.taskTimeoutSecs": "Task timeout (sec)",
  "settings.hintTaskTimeout": "Hard timeout for a single task attempt; on timeout it is aborted and marked failed so a stuck job cannot hold all concurrency.",

  // ── Window and tray ──
  "settings.windowAndTray": "Window and tray",
  "settings.trayEnabled": "Enable system tray",
  "settings.trayOn": "Tray enabled",
  "settings.trayOff": "Tray disabled",
  "settings.hintTray": "When off, no tray icon is registered; closing or minimizing the window will not hide it to the tray.",
  "settings.closeToTray": "To tray on close",
  "settings.hintKeepRunning": "Going to the tray on close keeps the app running in the background; wake word and global hotkeys need the app to stay running",
  "settings.minimizeToTray": "Minimize to tray",
  "settings.hintMinimizeToTray": "Clicking minimize hides the window to the tray instead of the taskbar; enable the system tray first",
  "settings.autostart": "Start in tray at login",
  "settings.hintAutostart": "Starts in the background after you sign in to Windows; enable the system tray first. Turning off the tray master switch also turns this off",

  // ── Global shortcuts ──
  "settings.shortcuts": "Global shortcuts",
  "settings.shortcutsEnabled": "Enable global shortcuts",
  "settings.shortcutsHint": "Work even when the window is unfocused, e.g. CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Start / stop recording",
  "settings.shortcutKws": "Toggle wake-word listening",
  "settings.shortcutSilence": "Insert silence marker",
  "settings.shortcutPlaceholder": "Leave empty to unbind",
  "settings.shortcutsFailed": "These shortcuts could not be registered:",
  "settings.shortcutDuplicate": "Duplicate of another shortcut",
  "settings.shortcutRejected": "Rejected by the system: {reason}",

  // ── Wake word engine ──
  "settings.wakeEngine": "Wake word engine",
  "settings.kwsModelMissingTitle": "KWS model directory not found: ",
  "settings.kwsModelMissingHint":
    "Download the Chinese KWS model for sherpa-onnx (encoder/decoder/joiner/tokens) and place it in that directory.",

  // ── Speaker diarization ──
  "settings.diarization": "Speaker diarization",
  "settings.diarizationModelMissingTitle": "Diarization model not found: ",
  "settings.diarizationModelMissingHint":
    "Requires a pyannote segmentation model and a 3D-Speaker embedding model (both .onnx).",
  "settings.noteDiarization":
    "Diarization results are annotated onto the transcript segments by time overlap (segments overlapping less than 30% are left unannotated to avoid crosstalk false positives). You can run diarization on a single recording from the Library page.",

  // ── Embedding model ──
  "settings.vectorKb": "Embedding model",
  "settings.vectorDimension": "Vector dimension",
  "settings.hintRebuildIndex": "Switching the model requires an index rebuild",
  "settings.topK": "Results to retrieve",
  "settings.kbProvider": "Embedding source",
  "settings.kbProviderRemote": "Remote API",
  "settings.kbProviderLocal": "Local plugin",
  "settings.kbLocalPlugin": "Local embedding model",
  "settings.kbLocalPluginAuto": "Automatic (first usable plugin)",
  "settings.kbLocalNoPlugin":
    "No usable local embedding plugin yet. Follow the steps on the Plugins page to install llama-embedding and a GGUF model.",
  "settings.hintKbLocal":
    "Fully offline: llama.cpp runs as a subprocess and loads a local GGUF model. Local and remote vectors are not interchangeable, so you must rebuild the index after switching.",
  "settings.hintKbRemote":
    "Calls an OpenAI-compatible /v1/embeddings endpoint. Remote and local vectors are not interchangeable, so you must rebuild the index after switching.",

  // ── Transcription engine (provider selection, mirrors the vector KB) ──
  "settings.asrProvider": "Transcription engine",
  "settings.asrProviderRemote": "Remote API",
  "settings.asrProviderLocal": "Local plugin ASR",
  "settings.asrLocalPlugin": "Local ASR plugin",
  "settings.asrLocalPluginAuto": "Automatic (first usable plugin)",
  "settings.asrLocalNoPlugin":
    "No usable local ASR plugin yet. Follow the steps on the Plugins page to install whisper-local and its model file.",
  "settings.hintAsrLocal":
    "Fully offline: invokes the local whisper-cli plugin on the audio. Once Local is selected, the remote API no longer participates in transcription.",
  "settings.hintAsrRemote":
    "Calls an OpenAI-compatible /v1/audio/transcriptions endpoint. Remote failures do NOT fall back to local; switch back to Local manually if needed.",

  // ── Models page ──
  "models.lead":
    "Cloud models and API credentials live here. Save at the bottom after editing; API keys are written to the system keychain separately and never saved into the config file.",

  // ── Export ──
  "settings.export": "Export",
  "settings.pandocPath": "pandoc path",
  "settings.exportDefaultDir": "Default export folder",
  "settings.exportDefaultDirPlaceholder": "Empty = exports folder inside the data directory",
  "settings.exportDefaultDirChoose": "Choose folder…",
  "settings.exportDefaultDirClear": "Use default",
  "settings.placeholderPandocPath": "Used when pandoc is not found in PATH",
  "settings.pdfEngine": "PDF engine",
  "settings.pdfEngineAuto": "Auto (prefer typst)",
  "settings.pdfEngineFromPlugin": "plugin: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "No PDF engine detected — PDF export unavailable",
  "settings.defaultExporter": "Default export plugin",
  "settings.defaultExporterNone": "No plugin (pandoc default style)",
  "settings.exporterBundled": "bundled",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc not found: only Markdown can be exported, other formats are unavailable.",

  // ── Status badges ──
  "settings.enabled": "Enabled",
  "settings.disabled": "Disabled",
  "settings.modelReady": "Model ready",
  "settings.modelMissing": "Model missing",

  // ── Action buttons ──
  "settings.save": "Save",
  "settings.delete": "Delete",
  "settings.saveConfig": "Save settings",

  // ── Notes ──
  "settings.noteKeychain":
    "Keys are written to the system keychain (Windows Credential Manager / macOS Keychain / Linux Secret Service); no plaintext is ever kept in the config file or the database.",

  // ---- 环境体检（0.9.0 从插件页移到设置页底部；0.12.0 加入 ffmpeg） ----
  "settings.environmentTitle": "Environment check",
  "settings.environmentRecheck": "Check again",

  // ---- 清理存储空间（临时 / 缓存产物）----
  "settings.storageCleanup": "Clean up storage",
  "settings.storageBusyLabel": "Cleaning…",
  "settings.storageBusy": "{n} task(s) are running. Wait for them to finish before cleaning.",
  "settings.storageNothing": "No temporary files to clean up.",
  "settings.storageConfirm": "Free about {size} of temporary files (recordings and transcripts are untouched). Continue?",
  "settings.storageDone": "Cleaned up, freed {size}.",
  "settings.storageDonePartial": "Freed {size}; {n} item(s) could not be cleaned.",
  "settings.storageCat.serverLogs": "Local embedding server logs",
  "settings.storageCat.asrProbe": "Transcription test audio",
  "settings.storageCat.exportTmp": "Export temp folders",
  "settings.storageCat.asrStage": "Transcription staging folder",
  "settings.storageCat.chunks": "Leftover audio chunks",
  "settings.environmentPdfEngine": "PDF engine",
  "settings.environmentCjkFont": "CJK font",
  "settings.environmentMic": "Microphone",
  "settings.environmentMicUnavailable": "Capture unavailable",
  "settings.micNoSignal": "Opens, but no sound signal",
  "settings.environmentMicOpenSettings": "Open microphone settings",
  "settings.environmentNotInstalled": "Not installed",
  "settings.environmentNotDetected": "Not detected",
  "settings.environmentFfmpegOptional": " (optional — audio is decoded by the built-in decoder, so nothing breaks without it)",
  "settings.environmentFfmpegBroken": "Found but cannot run",
  "settings.environmentPdfEngineRecommended": " (typst recommended)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc is licensed under GPL v2+, so bundling it in the installer would trigger the source-availability obligation; users install it themselves and the app only detects and invokes it. Without a CJK font, the Chinese text in the PDF will **disappear entirely** (not turn into mojibake), so the export checks for one beforehand.",
  "settings.pandocSourcePath": "(from PATH)",
  "settings.pandocSourceConfigured": "(from custom path)",
  "settings.pandocSourcePlugin": "(from bundled plugin)",

  // ---- 模型设置页：连通性自检与停用语义 ----
  "models.testAction": "Test connection",
  "models.testing": "Testing…",
  "models.testOk": "Connection OK",
  "models.testFail": "Connection failed",
  "models.asrDisabledHint": "When disabled, transcription is unavailable (neither local nor remote runs).",
  "models.llmDisabledHint": "When disabled, automatic summaries are skipped without queuing; clicking Summarize manually reports that LLM is disabled in model settings.",
  "models.kbDisabledHint": "When disabled, the knowledge base Q&A entry is unavailable; existing index data is kept.",
  "settings.recycleRetention": "Recycle bin retention",
  "settings.hintRecycleRetention": "Deleted recordings/transcripts/minutes go to the app recycle bin first; on expiry or manual emptying they are moved to the OS recycle bin, never permanently deleted.",
  "settings.recycleDays7": "7 days (one week)",
  "settings.recycleDays30": "30 days (one month)",
  "settings.recycleDays90": "90 days (one quarter)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "The interface language is also used for summary, polish, and Q&A output. Local SenseVoice supports only Chinese, English, Japanese, Korean, and Cantonese; other languages fall back to auto-detection. Local embedding models are optimized for Chinese, so knowledge-base retrieval in other languages may be limited.",
};
