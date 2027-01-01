// Backend notices (`UserNotice`) — German
//
// Keys are mapped from backend codes by `src/lib/warnings.svelte.ts`.
// Technical identifiers (pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL, …) stay verbatim.
export const notice: Record<string, string> = {
  // ── Config validation ──
  "notice.config.concurrencyZero": "Aufgabenparallelität ist 0 – Aufgaben können nicht ausgeführt werden",
  "notice.config.chunkMaxZero": "Größenlimit für Abschnitte ist 0 – die Aufteilung wird fehlschlagen",
  "notice.config.asrBaseUrlEmpty": "Remote-ASR-Base-URL ist leer",
  "notice.config.llmBaseUrlEmpty": "LLM-Base-URL ist leer",
  "notice.config.kwsNoWakeWords": "Aktivierungswort-Überwachung ist aktiv, aber kein Aktivierungswort festgelegt",
  "notice.config.kwsThresholdMismatch":
    "Aktivierungswörter und Empfindlichkeitseinträge haben unterschiedliche Anzahl; Lücken werden mit Standardwerten gefüllt",

  // ── Config read/write ──
  "notice.config.readFailed": "Konfigurationsdatei konnte nicht gelesen werden; es werden Standardwerte verwendet: {error}",
  "notice.config.parseFailed": "Die Konfigurationsdatei ist fehlerhaft; es werden Standardwerte verwendet: {error}",
  "notice.config.backedUp": "Die Originaldatei wurde als {path} gesichert",
  "notice.config.backupFailed":
    "Die Originaldatei konnte nicht gesichert werden ({error}); sie bleibt bestehen und wird beim nächsten Speichern überschrieben",
  "notice.config.migrated":
    "Einstellungen aktualisiert: Automatisch transkribieren / automatisch zusammenfassen sind jetzt standardmäßig deaktiviert. Verwenden Sie „Verarbeiten“ in einer Aufnahmebibliothek für Stapelläufe.",

  // ── Export environment ──
  "notice.export.customPandocMissing":
    "Der benutzerdefinierte pandoc-Pfad existiert nicht ({path}); pandoc aus PATH wird verwendet",
  "notice.export.pluginPandoc":
    "Es wird das mitgelieferte pandoc des Export-Plugins verwendet (nicht systemweit). Für bessere Kompatibilität wird die Installation von pandoc empfohlen.",
  "notice.export.pandocMissing":
    "pandoc wurde nicht gefunden. Installieren Sie es, um den Export nach docx / pdf / html zu aktivieren (md-Export funktioniert weiterhin).",
  "notice.export.pandocOld":
    "pandoc {version} ist veraltet; ein Upgrade auf 3.0+ wird empfohlen (die Typst-Engine und CJK-Schrift-Hinweise benötigen 3.x)",
  "notice.export.noPdfEngine":
    "Keine nutzbare PDF-Engine gefunden (typst empfohlen); PDF-Export ist nicht verfügbar",
  "notice.export.pdfEngineConflict":
    "Die PDF-Engine {engine} wird von mehreren Plugins beansprucht ({plugins}); die Engine wird übersprungen. Behalten Sie nur eines davon.",
  "notice.export.pdfEngineRuntimeMissing":
    "Die PDF-Engine {engine} aus Plugin {plugin} ist nicht verfügbar: Die ausführbare Datei fehlt ({path})",
  "notice.export.noCjkFont":
    "Keine CJK-Schrift erkannt; chinesischer Text in PDFs könnte leer erscheinen (nicht als Kauderwelsch)",

  // ── Export result ──
  "notice.export.cjkFontMissing":
    "Keine Systemschrift für CJK erkannt: Chinesischer Text im PDF könnte vollständig verschwinden. Installieren Sie eine Noto-CJK-Schrift und versuchen Sie es erneut.",
  "notice.export.verifyFailed":
    "Chinesischer Text im PDF konnte nicht überprüft werden (pdftotext fehlgeschlagen): {detail}",
  "notice.export.verifyNoPdftotext":
    "Chinesischer Text im PDF konnte nicht überprüft werden: pdftotext (poppler) ist nicht installiert. Falls chinesischer Text beim Öffnen fehlt, installieren Sie eine CJK-Schrift und exportieren Sie erneut.",
  "notice.export.verifyError": "Chinesischer Text im PDF konnte nicht überprüft werden: {detail}",

  // ── Command errors (error.*) ──
  "error.library.pathMissing": "Verzeichnis existiert nicht: {path}",
  "error.library.pathInvalid": "Der Verzeichnispfad konnte nicht aufgelöst werden: {path}",
  "error.library.pathNotDir": "Kein Verzeichnis: {path}",
  "error.library.pathOverlap":
    "Dieses Verzeichnis überschneidet sich mit der aktivierten Bibliothek „{name}“ (gleiches Verzeichnis oder Unterverzeichnis). Entfernen Sie zuerst eine der beiden, sonst würden dieselben Dateien doppelt importiert und transkribiert.",
  "error.library.notFound": "Aufnahmebibliothek nicht gefunden: {id}",
  "error.database.locked": "Die Datenbank ist vorübergehend nicht verfügbar. Bitte versuchen Sie es erneut.",
  "error.database.queryFailed": "Lokale Daten konnten nicht gelesen werden. Bitte versuchen Sie es erneut: {detail}",
  "error.export.transcriptMissing": "Das Transkript existiert nicht; es wurde möglicherweise gelöscht",
  "error.export.pluginMissing": "Export-Plugin nicht gefunden: {id}",
  "error.export.pandocMissing":
    "pandoc wurde nicht gefunden. Installieren Sie es und versuchen Sie es erneut (md-Export funktioniert weiterhin).",
  "error.task.notCancellable":
    "Die Aufgabe existiert nicht oder ist bereits abgeschlossen; sie kann nicht abgebrochen werden",
  "error.task.notSuspendable":
    "Die Aufgabe existiert nicht oder läuft bereits; sie kann nicht pausiert werden",
  "error.task.notResumable":
    "Die Aufgabe existiert nicht oder ist nicht pausiert; sie kann nicht fortgesetzt werden",
  "error.task.notDeletable":
    "Die Aufgabe existiert nicht oder läuft gerade (brechen Sie sie zuerst ab)",
  "error.task.stillRunning":
    "Die Aufgabe läuft noch; warten Sie auf ihren Abschluss, bevor Sie es erneut versuchen",
  "error.task.notRetryable": "Die Aufgabe existiert nicht oder wartet noch bzw. läuft bereits",
  "error.recording.archiveDisabled":
    "Die Archivierungsstrategie ist auf „Nicht automatisch archivieren“ gesetzt",
  "error.kb.disabled": "Die Wissensdatenbank ist in den Modelleinstellungen deaktiviert",
  "error.llm.disabled": "Das LLM ist in den Modelleinstellungen deaktiviert",
  "error.transcript.noText":
    "Es gibt noch keinen Text zum Zusammenfassen. Transkribieren oder bearbeiten Sie ihn zuerst.",
  "error.transcript.notFound": "Das Transkript existiert nicht; es wurde möglicherweise gelöscht",
  "error.transcript.noRecording":
    "Dieses Transkript ist mit keiner Aufnahme verknüpft und kann daher nicht zusammengefasst werden",
  "error.transcript.emptyTitle": "Der Titel darf nicht leer sein",
  "error.secret.notFound": "Der Schlüssel existiert nicht",
  "error.secret.unavailable": "Der Systemschlüsselbund ist nicht verfügbar: {detail}",
  "error.secret.failed": "Vorgang im Schlüsselbund fehlgeschlagen: {detail}",
  "error.diarization.modelMissing":
    "Verzeichnis für das Sprecherdiarisierungsmodell nicht gefunden. Gesucht in: {paths}",
  "error.diarization.noTranscript":
    "Für diese Aufnahme gibt es noch kein Transkript; daher kann keine Sprecherdiarisierung ausgeführt werden",
  "error.diarization.decodeFailed":
    "Diese Aufnahme kann nicht für die Sprecherdiarisierung verwendet werden (normalisieren Sie zuerst die Audiodaten): {detail}",
  "error.recording.notFound": "Aufnahme nicht gefunden: {uuid}",
  "error.docs.changedDuringProcess":
    "Das Dokument wurde während der Zusammenfassung geändert. Das Ergebnis wurde verworfen; bitte erneut versuchen.",
  "error.llmTemplate.missingPlaceholder":
    "Der Prompt-Vorlage fehlt der Platzhalter {placeholder}. Fügen Sie ihn vor dem Speichern zum Benutzer-Prompt hinzu.",
  "notice.kb.syncFailed":
    "Die Hintergrundsynchronisierung der Wissensdatenbank ist fehlgeschlagen und wurde für einen späteren automatischen Wiederholungsversuch erneut eingereiht: {error}",
};
