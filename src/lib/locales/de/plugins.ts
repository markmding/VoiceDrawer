// Plugins page (PluginsPage.svelte) UI strings —— German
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
  "plugins.localAsrTitle": "Lokales ASR-Plugin",
  "plugins.localEmbeddingTitle": "Lokales Embedding-Plugin",
  "plugins.exporterTitle": "Export-Plugins (pandoc)",

  // ── Buttons ──
  "plugins.refresh": "Aktualisieren",

  // ── Local ASR plugin: empty state ──
  "plugins.localAsrEmpty": "Noch kein lokales ASR-Plugin installiert.",
  // Step 1: prefix / link text / suffix
  "plugins.localAsrStepDownloadPrefix": "Laden Sie das Archiv für Ihre Plattform herunter:",
  "plugins.localAsrStepDownloadLink": "whisper.cpp-Releases",
  "plugins.localAsrStepDownloadSuffix":
    "(etwa 8 MB unter Windows x64, etwa 10 MB unter Linux x64)",
  // Step 2: {path} = plugin install directory, e.g. plugins/asr/<id>/
  "plugins.localAsrStepExtract": "Entpacken Sie es nach {path} (Programm- oder Datenverzeichnis; beide werden gescannt, das Programmverzeichnis hat Vorrang)",
  // Step 3: {model} = model file name, {modelsDir} = model directory name
  "plugins.localAsrStepModel":
    "Laden Sie das Modell herunter (z. B. {model}, etwa 148 MB) und legen Sie es unter {modelsDir} im Plugin-Verzeichnis ab",
  // Step 4: {manifest} = manifest file name, {exampleDir} = reference implementation dir
  "plugins.localAsrStepManifest":
    "Legen Sie {manifest} im selben Verzeichnis ab; eine Referenzimplementierung finden Sie unter {exampleDir}",
  "plugins.localAsrNote":
    "Die App bündelt weder whisper-Binärdateien noch Modelle: Modelle sind groß, und obwohl whisper.cpp unter der MIT-Lizenz steht, müssen vorgefertigte Binärdateien separat bezogen werden. Das Plugin läuft als eigener Prozess; ein Absturz beeinträchtigt daher niemals die App.",

  // ── Local embedding plugin: empty state ──
  "plugins.localEmbeddingEmpty": "Noch kein lokales Embedding-Plugin installiert.",
  "plugins.localEmbeddingStepDownloadPrefix": "Laden Sie das Archiv für Ihre Plattform herunter:",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp-Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "(Wählen Sie unter Windows das win-x64-Paket mit den DLLs; nach dem Entpacken müssen die DLLs neben der ausführbaren Datei liegen)",
  "plugins.localEmbeddingStepExtract": "Entpacken Sie es nach {path} (Programm- oder Datenverzeichnis; beide werden gescannt, das Programmverzeichnis hat Vorrang)",
  "plugins.localEmbeddingStepModel": "Legen Sie das GGUF-Modell unter {modelsDir} im Plugin-Verzeichnis ab",
  "plugins.localEmbeddingStepManifest":
    "Legen Sie {manifest} im selben Verzeichnis ab; eine Referenzimplementierung finden Sie unter {exampleDir}",
  "plugins.localEmbeddingNote":
    "Die App bündelt weder llama.cpp noch GGUF-Modelle (Modelle umfassen Hunderte MB). Das Plugin läuft als eigener Prozess; ein Absturz beeinträchtigt daher niemals die App. Unter Windows halten Sie den Plugin-Pfad bitte rein ASCII: llama.cpp kann weiterhin beim Öffnen von Pfaden mit Nicht-ASCII-Zeichen scheitern.",

  // ── Exporter plugins: pandoc is a hard dependency ──
  "plugins.pandocMissingBadge": "nicht installiert",
  "plugins.envChecking": "Exportumgebung wird geprüft…",
  "plugins.envProbeFailed": "Umgebungsprüfung fehlgeschlagen",
  "plugins.envRetry": "Erneut prüfen",
  "plugins.envProbeTimeout": "Zeitüberschreitung bei der Prüfung der Exportumgebung. Bitte versuchen Sie es erneut.",
  "plugins.pluginListTimeout": "Zeitüberschreitung beim Laden der Plugin-Liste. Bitte versuchen Sie es erneut.",
  "plugins.pandocMissingHint":
    "Export-Plugins sind nur Lua-Stilfilter für pandoc; ohne pandoc kann nichts exportiert werden.",
  "plugins.pandocInstallLink": "pandoc-Installationsanleitung",
  "plugins.exporterEmpty": "Noch keine Export-Plugins verfügbar.",
  "plugins.exporterStepPandocPrefix": "Installieren Sie",
  "plugins.exporterStepPandocLink": "pandoc (≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    " zuerst: Unter Windows verwenden Sie winget install JohnMacFarlane.Pandoc oder den offiziellen Installer; unter macOS brew install pandoc; unter Linux apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "Legen Sie das Exporteurverzeichnis unter {path} ab (Programm- und Datenverzeichnis werden gescannt)",
  "plugins.exporterStepReference":
    "Das Verzeichnis benötigt manifest.json und filter.lua; eine Vorlage finden Sie unter {exampleDir}",
  "plugins.exporterStepPdf":
    "Für den PDF-Export werden zusätzlich eine pandoc-PDF-Engine (typst empfohlen) und CJK-Schriften benötigt – ohne Schriften verschwindet chinesischer Text stillschweigend aus dem PDF",
  "plugins.exporterNote":
    "Die App bündelt pandoc nicht: pandoc steht unter GPL v2+; ein Bündeln würde Pflichten zur Bereitstellung des Quellcodes auslösen. Das Plugin ist nur ein Stilfilter; nach der Installation von pandoc klicken Sie auf „Aktualisieren“ – ein Neustart ist nicht nötig.",

  // ── Table columns ──
  "plugins.columnName": "Name",
  "plugins.columnSource": "Quelle",
  "plugins.columnVersion": "Version",
  "plugins.columnType": "Typ",
  "plugins.columnCapabilities": "Fähigkeiten",
  "plugins.columnModelId": "Modell-ID",
  "plugins.columnDimension": "Dimension",
  "plugins.columnSupportedFormats": "Unterstützte Formate",
  "plugins.columnDescription": "Beschreibung",
  "plugins.columnStatus": "Status",
  "plugins.columnRuntime": "Laufzeitumgebung",
  "plugins.columnLanguages": "Sprachgruppen",

  // ── Local OCR plugin: list, empty state and single-image trial ──
  "plugins.localOcrTitle": "Lokale OCR-Plugins",
  "plugins.localOcrEmpty": "Noch kein lokales OCR-Plugin installiert.",
  "plugins.localOcrStepExtract":
    "Entpacken Sie das OCR-Plugin-Paket nach {path} (Programm- oder Datenverzeichnis; beide werden gescannt, das Programmverzeichnis hat Vorrang)",
  "plugins.localOcrStepManifest":
    "Das Plugin-Verzeichnis benötigt {manifest}, Sprachkonfigurationen und Modelle; eine Referenz finden Sie unter {exampleDir}",
  "plugins.localOcrNote":
    "Die App bündelt keine OCR-Engine: PaddleOCR-json läuft als eigener Prozess; ein Absturz beeinträchtigt daher niemals die App. Die erste Version unterstützt nur Windows x64 und erfordert eine CPU der AVX-Klasse (ältere Pentium-/Celeron-/Atom-CPUs werden nicht garantiert unterstützt). Das Scannen von PDFs in der Dokumentbibliothek ist noch nicht angebunden, und Testergebnisse werden nicht in die Bibliothek geschrieben.",
  "plugins.ocrTrialTitle": "Erkennung testen",
  "plugins.ocrTrialHint": "Wählen Sie ein lokales Bild zum Testen; das Ergebnis wird nicht in die Bibliothek geschrieben.",
  "plugins.ocrPluginLabel": "Plugin",
  "plugins.ocrLanguageLabel": "Erkennungssprache",
  "plugins.ocrPickImage": "Bild auswählen",
  "plugins.ocrNoImage": "Kein Bild ausgewählt",
  "plugins.ocrRecognize": "Erkennen",
  "plugins.ocrRecognizing": "Wird erkannt…",
  "plugins.ocrSelectImageFirst": "Bitte wählen Sie zuerst ein Bild aus.",
  "plugins.ocrNoUsablePlugin":
    "Kein nutzbares OCR-Plugin: Prüfen Sie ausführbare Datei, Modellkonfigurationen und Laufzeitumgebung.",
  "plugins.ocrImageFilterName": "Bilder",
  "plugins.ocrResultTitle": "Erkennungsergebnis",
  "plugins.ocrEmptyResult": "Es wurde kein Text erkannt.",
  "plugins.ocrElapsed": "Dauer: {ms} ms",
  "plugins.ocrLineMeta": "Zeile {index} · Score {score}",
  "plugins.ocrLineBox": "Box {box}",
  "plugins.ocrLanguageChinese": "Vereinfachtes Chinesisch",
  "plugins.ocrLanguageChineseCht": "Traditionelles Chinesisch",
  "plugins.ocrLanguageEnglish": "Englisch",
  "plugins.ocrLanguageJapanese": "Japanisch",
  "plugins.ocrLanguageKorean": "Koreanisch",
  "plugins.ocrLanguageCyrillic": "Kyrillisch",

  // ── PDF engine plugins (the runtime for Pandoc's --pdf-engine) ──
  "plugins.localPdfEngineTitle": "PDF-Engine-Plugins",
  "plugins.localPdfEngineEmpty": "Noch kein PDF-Engine-Plugin installiert.",
  "plugins.localPdfEngineStepExtract":
    "Entpacken Sie das PDF-Engine-Plugin-Paket nach {path} (Programm- oder Datenverzeichnis; beide werden gescannt, das Programmverzeichnis hat Vorrang)",
  "plugins.localPdfEngineStepManifest":
    "Legen Sie {manifest} im Plugin-Verzeichnis ab: type muss pandoc-pdf-engine sein, pandoc_engine ist der kanonische Engine-Schlüssel (typst wird zuerst unterstützt), und entry verweist auf die ausführbare Datei; eine Referenz finden Sie unter {exampleDir}",
  "plugins.localPdfEngineNote":
    "Die App bündelt keine PDF-Engine: Typst wird zuerst unterstützt (installieren Sie es auf dem System oder verwenden Sie das integrierte Paket, das es mitliefert). Plugins haben Vorrang vor einer gleichnamigen Engine in PATH; wenn mehrere Plugins dieselbe Engine deklarieren, meldet die App einen Konflikt, statt stillschweigend eine nach Scanreihenfolge auszuwählen. Das integrierte Paket verwendet weiterhin Systemschriften für CJK.",

  // ── Plugin source ──
  "plugins.sourceBundled": "Mit der App geliefert",
  "plugins.sourceUser": "Benutzer",

  // ── Runtime source (plugin package vs runtime) ──
  "plugins.runtimeSystem": "System",
  "plugins.runtimeBundled": "Integriert",
  "plugins.runtimeSystemHint":
    "Ruft ein auf dem System installiertes Programm auf (whisper-cli / pandoc in PATH); das Standard-Minimalpaket",
  "plugins.runtimeBundledHint":
    "Enthält die Laufzeitumgebung im Plugin-Paket; keine Systeminstallation erforderlich (Plus-Paket)",

  // ── Status badges ──
  "plugins.statusReady": "Bereit",
  "plugins.statusExecutableMissing": "Ausführbare Datei fehlt",
  "plugins.statusModelMissing": "Modell fehlt",
  "plugins.statusPandocMissing": "pandoc fehlt",
  "plugins.columnPdfEngineKey": "Engine-Schlüssel",
  "plugins.columnEntry": "Eintrag",

  // ── Export environment check ──
  // The **disappears entirely** part is a pre-existing Markdown bold marker (the
  // Svelte template renders it as plain text); keep it verbatim to preserve the
  // current rendering.
};
