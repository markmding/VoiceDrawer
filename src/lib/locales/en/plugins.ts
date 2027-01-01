// Plugins page (PluginsPage.svelte) UI strings —— English
//
// Notes:
// - Technical identifiers and proper nouns such as `pandoc` / `whisper.cpp` /
//   `MIT` / `GPL` / `Lua` / `typst` / `ASR` are kept verbatim; there is nothing
//   to translate.
// - The `{path}` / `{model}` / `{manifest}` / `{filter}` / `{dir}` / `{modelsDir}` /
//   `{exampleDir}` / `{example}` placeholders are filled with **paths, directory
//   names and file names** that must not be translated — the page template passes
//   them in, do not rewrite their values.
// - The three `localAsrStepDownload*` keys work with an external `<a>` link:
//   prefix → link text → suffix. Concatenate them in that order and do not
//   repeat the link text.
export const plugins: Record<string, string> = {
  // ── Panel titles ──
  "plugins.localAsrTitle": "Local ASR plugin",
  "plugins.localEmbeddingTitle": "Local embedding plugin",
  "plugins.exporterTitle": "Exporter plugins (pandoc)",

  // ── Buttons ──
  "plugins.refresh": "Refresh",

  // ── Local ASR plugin: empty state ──
  "plugins.localAsrEmpty": "No local ASR plugin installed yet.",
  // Step 1: prefix / link text / suffix
  "plugins.localAsrStepDownloadPrefix": "Download the archive for your platform from",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "(about 8MB on Windows x64, about 10MB on Linux x64)",
  // Step 2: {path} = plugin install directory, e.g. plugins/asr/<id>/
  "plugins.localAsrStepExtract": "Extract it into {path} (either the program directory or the data directory; both are scanned, the program directory wins)",
  // Step 3: {model} = model file name, {modelsDir} = model directory name
  "plugins.localAsrStepModel":
    "Download the model (e.g. {model}, about 148MB) and put it in {modelsDir} under the plugin directory",
  // Step 4: {manifest} = manifest file name, {exampleDir} = reference implementation dir
  "plugins.localAsrStepManifest":
    "Place {manifest} in the same directory; see {exampleDir} for a reference implementation",
  "plugins.localAsrNote":
    "The app does not bundle whisper binaries or models: models are large, and although whisper.cpp uses the MIT license, the prebuilt binaries have to be obtained separately. The plugin runs as a separate process, so a crash never affects the app.",

  // ── Local embedding plugin: empty state ──
  "plugins.localEmbeddingEmpty": "No local embedding plugin installed yet.",
  "plugins.localEmbeddingStepDownloadPrefix": "Download the archive for your platform from",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(on Windows pick the win-x64 package that includes the DLLs; after extracting, the DLLs must sit next to the executable)",
  "plugins.localEmbeddingStepExtract": "Extract it into {path} (either the program directory or the data directory; both are scanned, the program directory wins)",
  "plugins.localEmbeddingStepModel": "Put the GGUF model into {modelsDir} under the plugin directory",
  "plugins.localEmbeddingStepManifest":
    "Place {manifest} in the same directory; see {exampleDir} for a reference implementation",
  "plugins.localEmbeddingNote":
    "The app does not bundle llama.cpp or GGUF models (models are hundreds of MB). The plugin runs as a separate process, so a crash never affects the app. On Windows keep the plugin path pure ASCII: llama.cpp may still fail to open paths containing non-ASCII characters.",

  // ── Exporter plugins: pandoc is a hard dependency ──
  "plugins.pandocMissingBadge": "not installed",
  "plugins.envChecking": "Checking export environment…",
  "plugins.envProbeFailed": "Environment check failed",
  "plugins.envRetry": "Check again",
  "plugins.envProbeTimeout": "Export environment check timed out. Please try again.",
  "plugins.pluginListTimeout": "Loading the plugin list timed out. Please try again.",
  "plugins.pandocMissingHint":
    "Export plugins are just Lua style filters for pandoc; without pandoc nothing can be exported.",
  "plugins.pandocInstallLink": "pandoc installation guide",
  "plugins.exporterEmpty": "No export plugins available yet.",
  "plugins.exporterStepPandocPrefix": "Install",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    " first: on Windows use winget install JohnMacFarlane.Pandoc or the official installer; on macOS use brew install pandoc; on Linux use apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Place the exporter directory under {path} (either the program directory or the data directory is scanned)",
  "plugins.exporterStepReference":
    "The directory needs manifest.json and filter.lua; see {exampleDir} for a template",
  "plugins.exporterStepPdf":
    "PDF export additionally needs a pandoc PDF engine (typst recommended) and CJK fonts — without fonts the Chinese text silently disappears from the PDF",
  "plugins.exporterNote":
    "The app does not bundle pandoc: pandoc is GPL v2+, and bundling it would trigger source-provision obligations. The plugin is only a style filter; after installing pandoc, click Refresh — no restart needed.",

  // ── Table columns ──
  "plugins.columnName": "Name",
  "plugins.columnSource": "Source",
  "plugins.columnVersion": "Version",
  "plugins.columnType": "Type",
  "plugins.columnCapabilities": "Capabilities",
  "plugins.columnModelId": "Model ID",
  "plugins.columnDimension": "Dimension",
  "plugins.columnSupportedFormats": "Supported formats",
  "plugins.columnDescription": "Description",
  "plugins.columnStatus": "Status",
  "plugins.columnRuntime": "Runtime",
  "plugins.columnLanguages": "Language groups",

  // ── Local OCR plugin: list, empty state and single-image trial ──
  "plugins.localOcrTitle": "Local OCR plugins",
  "plugins.localOcrEmpty": "No local OCR plugin installed yet.",
  "plugins.localOcrStepExtract":
    "Extract the OCR plugin package into {path} (either the program directory or the data directory; both are scanned, the program directory wins)",
  "plugins.localOcrStepManifest":
    "The plugin directory needs {manifest}, language configs and models; see {exampleDir} for a reference",
  "plugins.localOcrNote":
    "The app does not bundle an OCR engine: PaddleOCR-json runs as a separate process, so a crash never affects the app. The first release supports Windows x64 only and requires an AVX-class CPU (older Pentium / Celeron / Atom CPUs are not guaranteed to work). Document-library PDF scanning is not connected yet, and trial results are not written to the library.",
  "plugins.ocrTrialTitle": "Try recognition",
  "plugins.ocrTrialHint": "Choose a local image to try; the result is not written to the library.",
  "plugins.ocrPluginLabel": "Plugin",
  "plugins.ocrLanguageLabel": "Recognition language",
  "plugins.ocrPickImage": "Choose image",
  "plugins.ocrNoImage": "No image chosen",
  "plugins.ocrRecognize": "Recognize",
  "plugins.ocrRecognizing": "Recognizing…",
  "plugins.ocrSelectImageFirst": "Please choose an image first.",
  "plugins.ocrNoUsablePlugin":
    "No usable OCR plugin: check the executable, model configs and runtime.",
  "plugins.ocrImageFilterName": "Images",
  "plugins.ocrResultTitle": "Recognition result",
  "plugins.ocrEmptyResult": "No text was recognized.",
  "plugins.ocrElapsed": "Elapsed {ms} ms",
  "plugins.ocrLineMeta": "Line {index} · score {score}",
  "plugins.ocrLineBox": "Box {box}",
  "plugins.ocrLanguageChinese": "Simplified Chinese",
  "plugins.ocrLanguageChineseCht": "Traditional Chinese",
  "plugins.ocrLanguageEnglish": "English",
  "plugins.ocrLanguageJapanese": "Japanese",
  "plugins.ocrLanguageKorean": "Korean",
  "plugins.ocrLanguageCyrillic": "Cyrillic",

  // ── PDF engine plugins (the runtime for Pandoc's --pdf-engine) ──
  "plugins.localPdfEngineTitle": "PDF engine plugins",
  "plugins.localPdfEngineEmpty": "No PDF engine plugin installed yet.",
  "plugins.localPdfEngineStepExtract":
    "Extract the PDF engine plugin package into {path} (either the program directory or the data directory; both are scanned, the program directory wins)",
  "plugins.localPdfEngineStepManifest":
    "Place {manifest} in the plugin directory: type must be pandoc-pdf-engine, pandoc_engine is the canonical engine key (typst is supported first), and entry points to the executable; see {exampleDir} for a reference",
  "plugins.localPdfEngineNote":
    "The app does not bundle a PDF engine: Typst is supported first (install it on the system or use the integrated package that ships it). Plugins take precedence over an engine with the same name on PATH; if multiple plugins declare the same engine, the app reports a conflict instead of silently picking one by scan order. The integrated package still uses system CJK fonts.",

  // ── Plugin source ──
  "plugins.sourceBundled": "Shipped with app",
  "plugins.sourceUser": "User",

  // ── Runtime source (plugin package vs runtime) ──
  "plugins.runtimeSystem": "System",
  "plugins.runtimeBundled": "Integrated",
  "plugins.runtimeSystemHint":
    "Calls a program installed on the system (whisper-cli / pandoc on PATH); the default minimal package",
  "plugins.runtimeBundledHint":
    "Ships the runtime inside the plugin package; no system installation needed (plus package)",

  // ── Status badges ──
  "plugins.statusReady": "Ready",
  "plugins.statusExecutableMissing": "Executable missing",
  "plugins.statusModelMissing": "Model missing",
  "plugins.statusPandocMissing": "pandoc missing",
  "plugins.columnPdfEngineKey": "Engine key",
  "plugins.columnEntry": "Entry",

  // ── Export environment check ──
  // The **disappears entirely** part is a pre-existing Markdown bold marker (the
  // Svelte template renders it as plain text); keep it verbatim to preserve the
  // current rendering.
};
