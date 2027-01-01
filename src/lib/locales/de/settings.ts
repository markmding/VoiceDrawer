// Settings page (SettingsPage.svelte) UI strings —— German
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
  "settings.loading": "Wird geladen…",
  "settings.configSaved": "Einstellungen gespeichert",
  "settings.unsavedLeave": "Diese Seite enthält ungespeicherte Einstellungen. Wenn Sie sie verlassen, gehen sie verloren. Trotzdem verlassen?",
  "settings.savedWithWarnings": "Gespeichert, {n} Warnungen",
  "settings.savedWarningsTitle": "Warnungsdetails anzeigen",
  "settings.confirmDeleteKey":
    "Diesen API Key aus dem Systemschlüsselbund löschen? Zugehörige Aufgaben werden sofort mit Authentifizierungsfehlern fehlschlagen, und der Schlüssel kann nicht wiederhergestellt werden.",
  "settings.keyStored": "Schlüssel im Systemschlüsselbund gespeichert",
  "settings.keyDeleted": "Schlüssel gelöscht",
  "settings.defaultWakeWord": "Neues Aktivierungswort",
  "settings.wakeWordItem": "Aktivierungswort {n}",
  "settings.thresholdItem": "Empfindlichkeit {n}",

  // ── Switch vs. parameter grouping hints ──
  // Switches take effect and are written immediately; parameters wait for the
  // unified "Save" button at the bottom.
  "settings.tagInstant": "Sofort wirksam",
  "settings.tagPending": "Nicht gespeichert",
  "settings.applied": "Übernommen",
  "settings.pendingHint": "Einige Parameter sind noch nicht gespeichert – klicken Sie auf „Speichern“, um sie zu übernehmen.",
  "settings.noPendingHint": "Alle Parameter sind gespeichert. Änderungen an Schaltern werden sofort übernommen.",

  // ── Processing flow (kept at the top: the switches users look for first) ──
  "settings.flow": "Verarbeitungsablauf",
  "settings.autoAsr": "Automatisch transkribieren (nach dem Import einreihen)",
  "settings.autoLlm": "Automatisch zusammenfassen (nach der Transkription einreihen)",
  "settings.chineseSimplified": "Chinesisch vereinfachen",
  "settings.simplifyAll": "Bestehende Transkripte",
  "settings.simplifyAllAction": "Vereinfachen",
  "settings.simplifyAllRunning": "Wird umgewandelt…",
  "settings.simplifyAllConfirm": "Bestehende Transkripte und aufbereitete Entwürfe in vereinfachtes Chinesisch umwandeln? Eigene Bearbeitungen bleiben unverändert.",
  "settings.simplifyAllDone": "{n} Transkripte umgewandelt",
  "settings.hintSimplifyAll": "Nur Transkript und aufbereiteter Text",
  "settings.hintFlow":
    "Beide Automatisierungen sind standardmäßig deaktiviert: Aufnahmen und gescannte Dateien werden nur registriert. Klicken Sie in der Aufnahmebibliothek auf „Verarbeiten“, um alles auf einmal zu erledigen – nicht transkribierte Aufnahmen werden zur Transkription eingereiht, transkribierte ohne aufbereiteten Entwurf werden zum Zusammenfassen eingereiht. Aktivieren Sie „Automatisch transkribieren“, um direkt nach dem Import einzureihen; „Automatisch zusammenfassen“ entscheidet, ob nach der Transkription zusammengefasst wird.",

  // ── General ──
  "settings.general": "Allgemein",
  "settings.uiLanguage": "Oberflächensprache",
  "settings.languageSystem": "Systemsprache verwenden",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "Design",
  "settings.themeSystem": "Systemdesign verwenden",
  "settings.themeLight": "Hell",
  "settings.themeDark": "Dunkel",
  "settings.recursiveScan": "Unterordner rekursiv einbeziehen",

  // ── Recording ──
  "settings.recording": "Aufnahme",
  "settings.maxDurationSecs": "Maximale Dauer pro Aufnahme (Sekunden)",
  "settings.silenceThreshold": "Stille-Schwelle (RMS)",
  "settings.silenceWarnSecs": "Verzögerung der Stillewarnung (Sekunden)",

  // ── Archive ──
  "settings.archive": "Archivierung",
  "settings.archiveStrategy": "Archivierungsstrategie",
  "settings.archiveNone": "Nicht automatisch archivieren",
  "settings.archiveCopy": "Nur kopieren",
  "settings.archiveMove": "Originaldatei verschieben (Importe werden weiterhin kopiert)",
  "settings.archiveDir": "Archivordner",
  "settings.openArchiveDir": "Archivordner öffnen",
  "settings.hintArchive":
    "Läuft nach erfolgreicher Aufbereitung. Kopieren hinterlässt ein Duplikat unter assets/archive im Datenverzeichnis. Verschieben gilt nur für in der App erstellte Aufnahmen; importierte Dateien werden nie aus ihren eigenen Ordnern entfernt. Eine fehlgeschlagene Archivierung beeinträchtigt die Notizen nicht – wiederholen Sie sie in der erweiterten Zeile der Aufnahmebibliothek.",

  // ── Wake word ──
  "settings.wakeWord": "Aktivierungswort",
  "settings.enable": "Aktivieren",
  "settings.sensitivity": "Empfindlichkeit",
  // Microphone check: required before wake word can be enabled
  "settings.kwsMicCheck": "Mikrofonprüfung",
  "settings.kwsMicCheckAction": "Mikrofon prüfen",
  "settings.kwsMicChecking": "Wird geprüft…",
  "settings.kwsMicOk": "Mikrofon verfügbar",
  "settings.kwsMicFail": "Mikrofon nicht verfügbar",
  "settings.kwsNeedMic":
    "Das Mikrofon muss die Prüfung bestehen, bevor das Aktivierungswort aktiviert werden kann – Befehle werden über das Mikrofon empfangen und würden nie ankommen, wenn das Gerät nicht verwendbar ist.",
  "settings.commandWindowMs": "Befehlsfenster (ms)",
  "settings.hintCommandWindow":
    "Nach dem Aufwecken werden „Start“/„Stopp“-Befehle innerhalb dieses Fensters akzeptiert",
  "settings.cooldownMs": "Abklingzeit (ms)",
  "settings.playSound": "Hinweiston abspielen",
  "settings.showPopup": "Hauptfenster beim Aktivierungswort anzeigen",
  "settings.addWakeWord": "Aktivierungswort hinzufügen",
  "settings.noteWakeWordUsage":
    "Aktivierungswörter sollten kein häufiges Vokabular aus Besprechungen sein. „Start“ und „Stopp“ fallen in Besprechungen viel zu oft, um als Aktivierungswörter zu taugen; hier werden sie nur als <strong>Befehlswörter</strong> verwendet, daher müssen Sie die App zuerst aktivieren und dann den Befehl geben.",
  "settings.noteWakeWordEngine":
    "Aktivierungswörter sollten kein häufiges Vokabular aus Besprechungen sein. „Start“ und „Stopp“ fallen in Besprechungen viel zu oft, daher werden sie nur als <strong>Befehlswörter</strong> verwendet – sagen Sie zuerst das Aktivierungswort und geben Sie dann innerhalb des Befehlsfensters den Befehl.",

  // ── Remote ASR / LLM / vector store: shared field labels ──
  "settings.baseUrl": "Base URL",
  "settings.model": "Modell",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "Gesetzt (zum Ersetzen tippen)",
  "settings.keyPlaceholderUnset": "Nicht gesetzt",

  // ── ASR model ──
  "settings.remoteAsr": "ASR-Modell",
  "settings.timeoutSecs": "Zeitüberschreitung (Sekunden)",

  // ── LLM ──
  "settings.temperature": "Temperatur",
  "settings.maxOutputTokens": "Max. Ausgabe-Tokens",
  "settings.mapThresholdTokens": "Map-Reduce-Schwelle (Tokens)",
  "settings.hintMapReduce": "Ab diesem Wert wird längerer Text auf Map-Reduce umgestellt",

  // ── Tasks ──
  "settings.tasks": "Aufgaben",
  "settings.concurrency": "Max. Parallelität",
  "settings.hintConcurrency": "Wird nach einem Neustart der App wirksam",
  "settings.maxRetry": "Max. Wiederholungen",
  "settings.chunkMaxMib": "Größenlimit für Abschnitte (MiB)",
  "settings.hintChunkMaxMib": "Remote-Limit ist 25 MiB – lassen Sie etwas Puffer",
  "settings.chunkOverlapSecs": "Überlappung der Abschnitte (Sekunden)",
  "settings.taskTimeoutSecs": "Zeitlimit für Aufgaben (Sek.)",
  "settings.hintTaskTimeout": "Hartes Zeitlimit für einen einzelnen Aufgabenversuch; bei Überschreitung wird er abgebrochen und als fehlgeschlagen markiert, damit ein hängender Auftrag nicht die gesamte Parallelität blockiert.",

  // ── Window and tray ──
  "settings.windowAndTray": "Fenster und Infobereich",
  "settings.trayEnabled": "System-Infobereich aktivieren",
  "settings.trayOn": "Infobereich aktiviert",
  "settings.trayOff": "Infobereich deaktiviert",
  "settings.hintTray": "Wenn deaktiviert, wird kein Symbol im Infobereich registriert; beim Schließen oder Minimieren wird das Fenster nicht in den Infobereich ausgeblendet.",
  "settings.closeToTray": "Beim Schließen in den Infobereich",
  "settings.hintKeepRunning": "Beim Schließen in den Infobereich bleibt die App im Hintergrund aktiv; Aktivierungswort und globale Tastenkürzel erfordern, dass die App weiterläuft",
  "settings.minimizeToTray": "In den Infobereich minimieren",
  "settings.hintMinimizeToTray": "Beim Klicken auf Minimieren wird das Fenster in den Infobereich statt in die Taskleiste ausgeblendet; aktivieren Sie zuerst den System-Infobereich",
  "settings.autostart": "Beim Anmelden im Infobereich starten",
  "settings.hintAutostart": "Startet im Hintergrund, nachdem Sie sich bei Windows angemeldet haben; aktivieren Sie zuerst den System-Infobereich. Wenn Sie den Hauptschalter für den Infobereich ausschalten, wird auch dies deaktiviert.",

  // ── Global shortcuts ──
  "settings.shortcuts": "Globale Tastenkürzel",
  "settings.shortcutsEnabled": "Globale Tastenkürzel aktivieren",
  "settings.shortcutsHint": "Funktionieren auch, wenn das Fenster nicht fokussiert ist, z. B. CommandOrControl+Shift+R",
  "settings.shortcutRecord": "Aufnahme starten / stoppen",
  "settings.shortcutKws": "Aktivierungswort-Überwachung umschalten",
  "settings.shortcutSilence": "Stillemarke einfügen",
  "settings.shortcutPlaceholder": "Leer lassen, um die Belegung aufzuheben",
  "settings.shortcutsFailed": "Diese Tastenkürzel konnten nicht registriert werden:",
  "settings.shortcutDuplicate": "Duplikat eines anderen Tastenkürzels",
  "settings.shortcutRejected": "Vom System abgelehnt: {reason}",

  // ── Wake word engine ──
  "settings.wakeEngine": "Aktivierungswort-Engine",
  "settings.kwsModelMissingTitle": "KWS-Modellverzeichnis nicht gefunden: ",
  "settings.kwsModelMissingHint":
    "Laden Sie das chinesische KWS-Modell für sherpa-onnx (encoder/decoder/joiner/tokens) herunter und legen Sie es in diesem Verzeichnis ab.",

  // ── Speaker diarization ──
  "settings.diarization": "Sprecherdiarisierung",
  "settings.diarizationModelMissingTitle": "Diarisierungsmodell nicht gefunden: ",
  "settings.diarizationModelMissingHint":
    "Erfordert ein Pyannote-Segmentierungsmodell und ein 3D-Speaker-Embedding-Modell (beide .onnx).",
  "settings.noteDiarization":
    "Diarisierungsergebnisse werden anhand zeitlicher Überschneidung den Transkriptsegmenten zugeordnet (Segmente mit weniger als 30 % Überschneidung bleiben unmarkiert, um Fehlzuordnungen durch Übersprechen zu vermeiden). Sie können die Diarisierung für eine einzelne Aufnahme auf der Seite „Bibliothek“ ausführen.",

  // ── Embedding model ──
  "settings.vectorKb": "Embedding-Modell",
  "settings.vectorDimension": "Vektordimension",
  "settings.hintRebuildIndex": "Ein Modellwechsel erfordert einen Neuaufbau des Index",
  "settings.topK": "Abzurufende Ergebnisse",
  "settings.kbProvider": "Embedding-Quelle",
  "settings.kbProviderRemote": "Remote-API",
  "settings.kbProviderLocal": "Lokales Plugin",
  "settings.kbLocalPlugin": "Lokales Embedding-Modell",
  "settings.kbLocalPluginAuto": "Automatisch (erstes nutzbares Plugin)",
  "settings.kbLocalNoPlugin":
    "Noch kein nutzbares lokales Embedding-Plugin. Folgen Sie den Schritten auf der Seite „Plugins“, um llama-embedding und ein GGUF-Modell zu installieren.",
  "settings.hintKbLocal":
    "Vollständig offline: llama.cpp läuft als Unterprozess und lädt ein lokales GGUF-Modell. Lokale und Remote-Vektoren sind nicht austauschbar; nach einem Wechsel müssen Sie den Index neu aufbauen.",
  "settings.hintKbRemote":
    "Ruft einen OpenAI-kompatiblen /v1/embeddings-Endpunkt auf. Remote- und lokale Vektoren sind nicht austauschbar; nach einem Wechsel müssen Sie den Index neu aufbauen.",

  // ── Transcription engine (provider selection, mirrors the vector KB) ──
  "settings.asrProvider": "Transkriptions-Engine",
  "settings.asrProviderRemote": "Remote-API",
  "settings.asrProviderLocal": "Lokales Plugin-ASR",
  "settings.asrLocalPlugin": "Lokales ASR-Plugin",
  "settings.asrLocalPluginAuto": "Automatisch (erstes nutzbares Plugin)",
  "settings.asrLocalNoPlugin":
    "Noch kein nutzbares lokales ASR-Plugin. Folgen Sie den Schritten auf der Seite „Plugins“, um whisper-local und die zugehörige Modelldatei zu installieren.",
  "settings.hintAsrLocal":
    "Vollständig offline: Ruft das lokale whisper-cli-Plugin für die Audiodaten auf. Sobald „Lokal“ ausgewählt ist, nimmt die Remote-API nicht mehr an der Transkription teil.",
  "settings.hintAsrRemote":
    "Ruft einen OpenAI-kompatiblen /v1/audio/transcriptions-Endpunkt auf. Bei Remote-Fehlern erfolgt KEIN Fallback auf lokal; wechseln Sie bei Bedarf manuell zurück auf „Lokal“.",

  // ── Models page ──
  "models.lead":
    "Cloud-Modelle und API-Zugangsdaten befinden sich hier. Speichern Sie nach Änderungen unten; API Keys werden separat im Systemschlüsselbund abgelegt und nie in der Konfigurationsdatei gespeichert.",

  // ── Export ──
  "settings.export": "Export",
  "settings.pandocPath": "pandoc-Pfad",
  "settings.exportDefaultDir": "Standard-Exportordner",
  "settings.exportDefaultDirPlaceholder": "Leer = Exporte-Ordner im Datenverzeichnis",
  "settings.exportDefaultDirChoose": "Ordner auswählen…",
  "settings.exportDefaultDirClear": "Standard verwenden",
  "settings.placeholderPandocPath": "Wird verwendet, wenn pandoc nicht in PATH gefunden wird",
  "settings.pdfEngine": "PDF-Engine",
  "settings.pdfEngineAuto": "Automatisch (typst bevorzugen)",
  "settings.pdfEngineFromPlugin": "Plugin: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "Keine PDF-Engine erkannt – PDF-Export nicht verfügbar",
  "settings.defaultExporter": "Standard-Export-Plugin",
  "settings.defaultExporterNone": "Kein Plugin (pandoc-Standardstil)",
  "settings.exporterBundled": "mitgeliefert",
  "settings.pandocFound": "pandoc {version} – {path}",
  "settings.pandocMissing": "pandoc nicht gefunden: Nur Markdown kann exportiert werden, andere Formate sind nicht verfügbar.",

  // ── Status badges ──
  "settings.enabled": "Aktiviert",
  "settings.disabled": "Deaktiviert",
  "settings.modelReady": "Modell bereit",
  "settings.modelMissing": "Modell fehlt",

  // ── Action buttons ──
  "settings.save": "Speichern",
  "settings.delete": "Löschen",
  "settings.saveConfig": "Einstellungen speichern",

  // ── Notes ──
  "settings.noteKeychain":
    "Schlüssel werden im Systemschlüsselbund gespeichert (Windows Credential Manager / macOS Keychain / Linux Secret Service); in der Konfigurationsdatei oder Datenbank werden nie Klartextdaten aufbewahrt.",

  // ---- 环境体检（0.9.0 从插件页移到设置页底部；0.12.0 加入 ffmpeg） ----
  "settings.environmentTitle": "Umgebungsprüfung",
  "settings.environmentRecheck": "Erneut prüfen",

  // ---- 清理存储空间（临时 / 缓存产物）----
  "settings.storageCleanup": "Speicher bereinigen",
  "settings.storageBusyLabel": "Wird bereinigt…",
  "settings.storageBusy": "{n} Aufgabe(n) in Ausführung. Warten Sie auf den Abschluss, bevor Sie bereinigen.",
  "settings.storageNothing": "Keine temporären Dateien zu bereinigen.",
  "settings.storageConfirm": "Etwa {size} temporäre Dateien freigeben (Aufnahmen und Transkripte bleiben unangetastet). Fortfahren?",
  "settings.storageDone": "Bereinigt, {size} freigegeben.",
  "settings.storageDonePartial": "{size} freigegeben; {n} Eintrag/Einträge konnten nicht bereinigt werden.",
  "settings.storageCat.serverLogs": "Protokolle des lokalen Embedding-Servers",
  "settings.storageCat.asrProbe": "Test-Audio für die Transkription",
  "settings.storageCat.exportTmp": "Temporäre Exportordner",
  "settings.storageCat.asrStage": "Bereitstellungsordner für die Transkription",
  "settings.storageCat.chunks": "Verbliebene Audioabschnitte",
  "settings.environmentPdfEngine": "PDF-Engine",
  "settings.environmentCjkFont": "CJK-Schrift",
  "settings.environmentMic": "Mikrofon",
  "settings.environmentMicUnavailable": "Aufnahme nicht verfügbar",
  "settings.micNoSignal": "Öffnet, aber kein Tonsignal",
  "settings.environmentMicOpenSettings": "Mikrofoneinstellungen öffnen",
  "settings.environmentNotInstalled": "Nicht installiert",
  "settings.environmentNotDetected": "Nicht erkannt",
  "settings.environmentFfmpegOptional": " (optional – Audiodaten werden vom integrierten Decoder dekodiert, ohne ffmpeg funktioniert alles weiterhin)",
  "settings.environmentFfmpegBroken": "Gefunden, kann aber nicht ausgeführt werden",
  "settings.environmentPdfEngineRecommended": " (typst empfohlen)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc steht unter GPL v2+; ein Bündeln im Installer würde die Pflicht zur Bereitstellung des Quellcodes auslösen. Benutzer installieren pandoc daher selbst, die App erkennt und startet es nur. Ohne CJK-Schrift wird chinesischer Text im PDF **vollständig verschwinden** (nicht zu Kauderwelsch werden); der Export prüft deshalb vorher, ob eine Schrift vorhanden ist.",
  "settings.pandocSourcePath": "(aus PATH)",
  "settings.pandocSourceConfigured": "(aus benutzerdefiniertem Pfad)",
  "settings.pandocSourcePlugin": "(aus mitgeliefertem Plugin)",

  // ---- 模型设置页：连通性自检与停用语义 ----
  "models.testAction": "Verbindung testen",
  "models.testing": "Wird getestet…",
  "models.testOk": "Verbindung OK",
  "models.testFail": "Verbindung fehlgeschlagen",
  "models.asrDisabledHint": "Wenn deaktiviert, ist die Transkription nicht verfügbar (weder lokal noch remote).",
  "models.llmDisabledHint": "Wenn deaktiviert, werden automatische Zusammenfassungen übersprungen, ohne eingereiht zu werden; ein manueller Klick auf „Zusammenfassen“ meldet, dass das LLM in den Modelleinstellungen deaktiviert ist.",
  "models.kbDisabledHint": "Wenn deaktiviert, ist der Bereich Fragen & Antworten der Wissensdatenbank nicht verfügbar; vorhandene Indexdaten bleiben erhalten.",
  "settings.recycleRetention": "Aufbewahrung im Papierkorb",
  "settings.hintRecycleRetention": "Gelöschte Aufnahmen/Transkripte/Protokolle gelangen zuerst in den Papierkorb der App; nach Ablauf oder manuellem Leeren werden sie in den Systempapierkorb verschoben und nie endgültig gelöscht.",
  "settings.recycleDays7": "7 Tage (eine Woche)",
  "settings.recycleDays30": "30 Tage (ein Monat)",
  "settings.recycleDays90": "90 Tage (ein Quartal)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "Die Oberflächensprache wird auch für Zusammenfassungen, die Überarbeitung und Fragen & Antworten verwendet. Das lokale SenseVoice unterstützt nur Chinesisch, Englisch, Japanisch, Koreanisch und Kantonesisch; bei anderen Sprachen wird auf die automatische Erkennung zurückgegriffen. Lokale Embedding-Modelle sind auf Chinesisch optimiert, daher kann der Abruf aus der Wissensdatenbank in anderen Sprachen eingeschränkt sein.",
};
