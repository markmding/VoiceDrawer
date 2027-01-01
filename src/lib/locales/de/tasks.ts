// Tasks page (TasksPage.svelte) UI strings —— German
//
// Notes:
// - `tasks.stat.*` / `tasks.flow.*` use placeholders such as `{n}`.
// - `tasks.flow.step*Prefix` and `tasks.flow.step*Suffix` are a pair: the
//   `<code>asr</code>` / `<code>llm</code>` in between are technical identifiers
//   rendered as-is by the template, so the two parts must be concatenated in
//   order into one complete sentence.
// - `tasks.status.*` / `tasks.type.*` are display names for states and types;
//   unknown values are shown as the raw technical identifier (not translated).
export const tasks: Record<string, string> = {
  // ── Top statistics bar ──
  "tasks.stat.pending": "{n} eingereiht",
  "tasks.stat.running": "{n} laufend",
  "tasks.stat.suspended": "{n} pausiert",
  "tasks.stat.success": "{n} erfolgreich",
  "tasks.stat.failed": "{n} fehlgeschlagen",

  // ── Action buttons ──
  "tasks.action.refresh": "Aktualisieren",
  "tasks.action.clear": "Einträge löschen",
  "tasks.action.cancel": "Abbrechen",
  "tasks.action.suspend": "Pausieren",
  "tasks.action.resume": "Fortsetzen",
  "tasks.action.delete": "Löschen",
  "tasks.action.retry": "Erneut versuchen",
  "tasks.clearConfirm":
    "Alle abgeschlossenen Aufgabeneinträge (erfolgreich / fehlgeschlagen / abgebrochen) löschen? Eingereihte und laufende Aufgaben bleiben erhalten.",
  "tasks.deleteConfirm": "Diesen Aufgabeneintrag löschen?",

  // ── Inline hints ──
  "tasks.hint.queued": "Wartet auf Ausführung",

  // ── Empty state ──
  "tasks.empty":
    "Noch keine Aufgaben. Eine ASR-Aufgabe wird automatisch erstellt, wenn eine Aufnahme endet oder eine Bibliothek gescannt wird.",
  "tasks.list.truncated":
    "Zeige die letzten {shown} von {total}. Löschen Sie abgeschlossene Aufgaben, um die Gesamtzahl zu verringern.",

  // ── Table columns ──
  "tasks.column.type": "Typ",
  "tasks.column.recording": "Aufnahme",
  "tasks.column.status": "Status",
  "tasks.column.duration": "Dauer",
  "tasks.column.retry": "Wiederholung",
  "tasks.column.updatedAt": "Aktualisiert",
  "tasks.column.error": "Fehler",

  // ── Task status ──
  "tasks.status.pending": "Eingereiht",
  "tasks.status.running": "Läuft",
  "tasks.status.suspended": "Pausiert",
  "tasks.status.success": "Erfolgreich",
  "tasks.status.failed": "Fehlgeschlagen",
  "tasks.status.cancelled": "Abgebrochen",

  // ── Task type ──
  "tasks.type.asr": "Spracherkennung",
  "tasks.type.llm": "KI-Strukturierung",
  "tasks.type.polish": "Protokoll-Überarbeitung",

  // ── Flow explanation ──
  "tasks.flow.title": "Aufgabenablauf",
  "tasks.flow.stepAsrPrefix": "Aufnahme gespeichert oder Bibliothek gescannt → Aufgabe vom Typ",
  "tasks.flow.stepAsrSuffix": "erstellen (Aufteilung → Remote-/lokales ASR → Zusammenführen und Duplikate entfernen)",
  "tasks.flow.stepLlmPrefix": "ASR erfolgreich (und automatisches Zusammenfassen ist aktiv) → Aufgabe vom Typ",
  "tasks.flow.stepLlmSuffix": "erstellen (ein Aufruf bei kurzem Text, Map-Reduce bei langem Text)",
  "tasks.flow.stepWrite": "LLM fertig → in die Transkriptbibliothek schreiben und den Suchindex aufbauen",
  "tasks.flow.note":
    "Authentifizierungsfehler (401/403) werden nicht automatisch wiederholt; Netzwerk-Zeitüberschreitungen werden mit exponentiellem Backoff wiederholt. Unerledigte Aufgaben bleiben nach dem Beenden der App in SQLite erhalten und werden beim Neustart automatisch fortgesetzt. Automatisches Transkribieren / automatisches Zusammenfassen können in den Einstellungen deaktiviert werden; daher sind reiner Import, reine Transkription oder reines Zusammenfassen jeweils eigenständig möglich. Die Bibliotheksseite und der Aufgabenpool ermöglichen außerdem manuelle Starts und Wiederholungen.",
};
