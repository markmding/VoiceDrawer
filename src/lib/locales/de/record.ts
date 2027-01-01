// Recording page (RecordPage.svelte) UI strings —— German
//
// Notes:
// - Technical identifiers such as `WAV` / `16bit` / `Hz` / `ASR` / `LLM` are kept
//   verbatim across all languages; there is nothing to translate.
// - `record.formatValue` / `record.sampleRateValue` carry a `{rate}` placeholder
//   that is filled in at runtime.
export const record: Record<string, string> = {
  // ── Recording mode ──
  "record.modeClick": "Klicken zum Starten/Stoppen",
  "record.modePress": "Gedrückt halten zum Aufnehmen",

  // ── Status ──
  "record.statusRecording": "Aufnahme läuft",
  "record.statusListening": "Warten auf Aktivierungswort",
  "record.statusIdle": "Bereit",

  // ── Wake word hit ──
  "record.keywordHit": "Aktivierungswort „{keyword}“ erkannt",

  // ── Feedback when a command word did not take effect ──
  // The backend only sends language-neutral reason codes; the wording lives here.
  "record.kwsNotApplied": "Befehl wurde nicht ausgeführt: {reason}",
  "record.silenceMarked": "Stillemarke von {n} Sekunden eingefügt",
  "record.silenceNeedsRecording": "Stillemarken sind nur während einer Aufnahme verfügbar",
  "record.silenceDetected": "Seit {n} Sekunden kein Ton erkannt – prüfen Sie das Eingabegerät",
  "record.maxDurationReached": "Maximale Aufnahmedauer ({n} s) erreicht – automatisch gestoppt",
  "record.kwsReasonNotRecording": "momentan wird nicht aufgenommen",
  "record.kwsReasonAlreadyRecording": "Aufnahme läuft bereits",
  "record.kwsReasonAlreadyPaused": "die Aufnahme ist bereits pausiert",
  "record.kwsReasonNotPaused": "die Aufnahme ist nicht pausiert",
  "record.kwsReasonStartFailed": "Aufnahme konnte nicht gestartet werden – prüfen Sie das Mikrofon",
  "record.kwsReasonStopFailed": "Aufnahme konnte nicht gestoppt werden – siehe Fehler auf dieser Seite",
  "record.kwsReasonUnknown": "unbekannter Grund",

  // ── Keyword wake-up (KWS) state ──
  "record.kwsState": "Status: {state}",
  "record.kwsStateWaiting": "Warten auf Aktivierungswort",
  "record.kwsStateCommandWindow": "Befehlsfenster",
  "record.kwsStateCooldown": "Abklingzeit",
  "record.kwsWakeWords": "Aktivierungswörter: {words}",
  "record.listSeparator": ", ",

  // ── Level meter ──
  "record.levelLabel": "Pegel",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "Zeigt den Spitzenwert des letzten Selbsttests; nur während einer Aufnahme live",
  "record.levelNoProbeHint": "Noch kein Selbsttest, daher keine Pegeldaten. Führen Sie den Selbsttest aus, um hier einen Spitzenwert zu sehen.",

  // ── Action buttons ──
  "record.holdToRecord": "Gedrückt halten zum Aufnehmen",
  "record.releaseToStop": "Loslassen zum Stoppen",
  "record.startRecording": "Aufnahme starten",
  "record.stopRecording": "Aufnahme stoppen",
  "record.startKeywordListening": "Aktivierungswort-Überwachung starten",
  "record.stopKeywordListening": "Aktivierungswort-Überwachung stoppen",

  // ── Sidebar: input device ──
  "record.inputDeviceTitle": "Eingabegerät",
  "record.systemDefaultDevice": "Systemstandard",
  "record.defaultDeviceSuffix": " (Standard)",

  // ── Sidebar: capture parameters ──
  "record.activeDevice": "Aktives Gerät",
  "record.diagnosticsTitle": "Mikrofon-Selbsttest",
  "record.captureParamsTitle": "Aufnahmeparameter",
  "record.channels": "Kanäle",
  "record.nativeSampleRate": "Native Abtastrate des Geräts",
  "record.targetSampleRate": "Ziel-Abtastrate",
  "record.format": "Format",
  "record.formatValue": "16bit · Mono · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── Sidebar: library hint ──
  "record.libraryTitle": "Bibliothek",
  "record.hintSavedAs": "Automatisch gespeichert als",
  "record.timestampPlaceholder": "Zeitstempel",
  "record.hintQueued":
    "und der Bibliothek hinzugefügt. Zum Transkribieren verwenden Sie Bibliothek → Verarbeiten; oder aktivieren Sie unter Einstellungen → Verarbeitungsablauf die automatische Transkription.",

  // ── Sidebar: device refresh and fallback ──
  "record.refreshDevices": "Aktualisieren",
  "record.refreshDevicesTitle": "Eingabegeräte erneut suchen",
  "record.deviceRefreshFailed": "Geräteliste konnte nicht gelesen werden: {error}",
  "record.noDevices": "Kein Eingabegerät gefunden",
  "record.deviceListHint":
    "Die Liste stammt vom System. Wenn Ihr Mikrofon fehlt, aktivieren Sie es zuerst in den System-Soundeinstellungen und klicken Sie dann auf „Aktualisieren“.",
  "record.deviceUnavailable": " (nicht verfügbar)",
  "record.deviceFallback":
    "Systemstandard „{actual}“ wird verwendet, da „{requested}“ nicht verfügbar ist.",

  // ── Capture self-test ──
  "record.selfTest": "Test",
  "record.selfTesting": "Test läuft… bitte sprechen Sie ins Mikrofon",
  "record.selfTestOk": "Aufnahme funktioniert: {device} ({rate} Hz · {channels} Kanäle)",
  "record.selfTestPeak": "Spitzenpegel {peak}",
  "record.selfTestNoSignal":
    "Das Gerät öffnet, aber es wurde kein Tonsignal erkannt (Spitze {peak}). Das Mikrofon ist möglicherweise abgezogen, hardwaremäßig stummgeschaltet oder von einem anderen Programm belegt.",
  "record.selfTestFailed": "Selbsttest fehlgeschlagen",
  "record.openMicSettings": "Mikrofoneinstellungen öffnen",

  // ── Capture errors: advice by category ──
  "record.captureErrorAccessDenied":
    "Das System hat den Mikrofonzugriff verweigert. Klicken Sie auf „Mikrofoneinstellungen öffnen“, erlauben Sie den Zugriff für diese App und versuchen Sie es erneut.",
  "record.captureErrorDeviceBusy":
    "Das Mikrofon wird von einem anderen Programm verwendet. Schließen Sie Programme, die aufnehmen oder gerade telefonieren, und versuchen Sie es erneut.",
  "record.captureErrorDeviceMissing":
    "Kein Mikrofon verfügbar. Stellen Sie sicher, dass das Gerät angeschlossen und in den System-Soundeinstellungen aktiviert ist, und klicken Sie dann auf „Aktualisieren“.",
  "record.captureErrorConfigUnsupported":
    "Das Audioformat dieses Geräts kann nicht zur Aufnahme verwendet werden. Versuchen Sie ein anderes Eingabegerät oder ziehen Sie das Gerät ab und stecken Sie es wieder ein.",
  "record.captureErrorStreamError":
    "Der Audiostream wurde beendet: Das Gerät wurde möglicherweise abgezogen oder die Berechtigung entzogen.",
  "record.captureErrorWriteError":
    "Das Schreiben der Aufnahmedatei ist fehlgeschlagen: Der Datenträger ist möglicherweise voll, nicht beschreibbar oder die Schreibwarteschlange ist überlastet. Stoppen Sie die Aufnahme, prüfen Sie den Datenträger und versuchen Sie es erneut.",
  "record.captureErrorSilentInput":
    "Das Gerät öffnet, aber es wird kein Tonsignal empfangen. Das Mikrofon ist möglicherweise abgezogen, hardwaremäßig stummgeschaltet oder von einem anderen Programm belegt. Prüfen Sie, ob es angeschlossen und nicht stummgeschaltet ist, und versuchen Sie es erneut.",
  "record.captureErrorOther": "Mikrofonaufnahme fehlgeschlagen.",
  "record.captureErrorDetail": "Details: {message}",
};
