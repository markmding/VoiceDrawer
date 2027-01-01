// Library page UI strings —— German
export const library: Record<string, string> = {
  // ── Section titles ──
  "library.section.libraries": "Bibliotheken",
  "library.section.recordings": "Aufnahmen ({n})",

  // ── Table columns ──
  "library.column.name": "Name",
  "library.column.path": "Pfad",
  "library.column.status": "Status",
  "library.column.lastScan": "Letzter Scan",
  "library.column.title": "Titel",
  "library.column.fileType": "Typ",
  "library.column.duration": "Dauer",
  "library.column.created": "Hinzugefügt",

  // ── Actions ──
  "library.action.add": "Hinzufügen",
  "library.action.addFolder": "Ordner hinzufügen",
  "library.action.remove": "Ausschließen",
  "library.action.scan": "Scannen",
  "library.action.scanning": "Wird gescannt…",
  "library.action.start": "Mit einem Klick transkribieren",
  "library.action.stop": "Stoppen",
  "library.action.transcribe": "Transkribieren",
  "library.action.retranscribe": "Erneut transkribieren",
  "library.action.transcribing": "Transkription läuft, bitte warten",
  "library.action.chooseFolder": "Ordner auswählen",
  "library.action.openFolder": "Übergeordneten Ordner öffnen",
  "library.action.collapse": "Einklappen",

  // ── Stages (the library only handles transcription) ──
  "library.stage.none": "Nicht gestartet",

  // ── Forms ──
  "library.form.pathPlaceholder": "Absoluter Pfad zum Aufnahmeordner",
  "library.form.namePlaceholder": "Anzeigename (leer lassen, um den Ordnernamen zu verwenden)",

  // ── Tags ──
  "library.tag.filterLabel": "Nach Tag filtern",
  "library.tag.all": "Alle",
  "library.tag.remove": "Tag entfernen",
  "library.delete.confirm": "Diese Aufnahme in den Papierkorb verschieben? Die Audiodatei bleibt, wo sie ist; Sie können die Aufnahme aus dem Papierkorb der App wiederherstellen.",
  "library.delete.confirmFile": "Diese Aufnahme samt Audiodatei in den Papierkorb verschieben? Wiederherstellung über den Papierkorb der App; nach Ablauf oder Leeren geht sie in den Systempapierkorb.",
  "library.delete.partial": "In den Papierkorb verschoben, aber {n} Datei(en) konnten nicht verschoben werden.",
  "library.archive.path": "Archivierte Datei",
  "library.archive.failed": "Archivierung fehlgeschlagen",
  "library.archive.retrying": "Wird archiviert…",
  "library.action.openArchive": "Archivspeicherort öffnen",
  "library.action.retryArchive": "Archivierung wiederholen",

  "library.tag.placeholder": "Tag",
  "library.tag.button": "Tags",
  "library.tag.manage": "Tags verwalten",
  "library.tag.panelTitle": "Tags verwalten",
  "library.tag.empty": "Noch keine Tags.",
  "library.tag.add": "Hinzufügen",
  "library.batch.count": "{n} ausgewählt",
  "library.batch.selectAll": "Alle auswählen",
  "library.batch.selectOne": "{title} auswählen",
  "library.batch.transcribe": "Transkribieren",
  "library.batch.tag": "Tag hinzufügen",
  "library.batch.ignore": "Ausgewählte ausschließen",
  "library.batch.delete": "Löschen",
  "library.batch.clear": "Auswahl aufheben",
  "library.batch.progress": "In Bearbeitung {done}/{total}",
  "library.batch.done": "Fertig: {n} Eintrag/Einträge",
  "library.batch.queued": "{n} Transkriptionsaufgabe(n) eingereiht",
  "library.batch.failed": "{failed} von {total} fehlgeschlagen",
  "library.batch.confirmDelete": "Die {n} ausgewählten Aufnahme(n) und ihre Dateien auf dem Datenträger löschen? Dies kann nicht rückgängig gemacht werden.",
  "library.batch.confirmIgnore": "Die {n} ausgewählten Aufnahme(n) aus der Liste ausschließen? Dateien auf dem Datenträger werden weder verschoben noch gelöscht; Sie können dies in der Ausschlussliste rückgängig machen.",
  "library.batch.tagPrompt": "Tag für {n} ausgewählte Aufnahme(n) hinzufügen – geben Sie den Tag-Namen ein",

  // ---- 预览与忽略文件清单 ----
  "library.preview.play": "Anhören",
  "library.preview.stop": "Stopp",
  "library.preview.hint": "Diese Aufnahme im Player unten abspielen",
  "library.ignore.hint": "Ausgeschlossene Einträge bleiben unverändert auf dem Datenträger; Sie können dies in der Ausschlussliste rückgängig machen.",
  "library.ignore.fileMissing": "Datei fehlt",
  "library.ignore.restore": "Wiederherstellen",
  "library.ignore.moved": "Wiederhergestellt",
  "library.search.placeholder": "Titel oder Dateinamen suchen",
  "library.search.format": "Format",
  "library.search.formatAll": "Alle Formate",
  "library.search.time": "Hinzugefügt am",
  "library.search.from": "Von",
  "library.search.to": "Bis",
  "library.search.clear": "Filter zurücksetzen",
  "library.search.empty": "Keine Aufnahmen entsprechen diesen Filtern.",
  "library.search.resultCount": "{n} von {total} Aufnahmen passen",

  // ── Pagination ──
  "library.list.loadMore": "Mehr laden ({n} verbleibend)",
  "library.list.pageInfo": "Zeige {shown} von {total}",

  // ── Status badges ──
  "library.badge.normal": "Normal",
  "library.badge.abnormal": "Auffällig",
  "library.badge.unmounted": "Nicht eingebunden",

  // ── Empty states ──
  "library.empty.libraries":
    "Noch keine Bibliotheken. Klicken Sie auf „{action}“, um einen Ordner mit Aufnahmen einzubinden.",
  "library.empty.recordings":
    "Noch keine Aufnahmen. Nehmen Sie auf der Seite „Aufnahme“ auf oder binden Sie einen externen Ordner ein und scannen Sie ihn.",

  // ── Scan result ──
  "library.scan.summary":
    "Scan abgeschlossen: {added} hinzugefügt, {changed} geändert, {skipped} übersprungen, {missing} fehlend, {errors} Fehler",
  "library.scan.skippedLinks": "Symlinks übersprungen: {n} (nicht gefolgt)",

  "library.process.summary":
    "Gestartet: {added} neu, {transcribe} zur Transkription eingereiht, {already} bereits eingereiht, {errors} Fehler",
  "library.process.nothing": "Nichts zu transkribieren",

  // ── Recording status (only serves the next step: transcribe / transcribe again) ──
  "library.status.untranscribed": "Nicht transkribiert",
  "library.status.transcribed": "Transkribiert",
  "library.status.failed": "Fehlgeschlagen",
  "library.status.missing": "Datei fehlt",
  "library.hint.fileMissing":
    "Die Audiodatei ist nicht mehr auf dem Datenträger. Scannen Sie erneut, um sie wiederzufinden, oder löschen Sie diesen Eintrag.",

  // ── Source ──
  "library.source.internal": "Lokale Aufnahme",
  "library.source.external": "Externer Import",

  // ── Other ──
  "library.transcribeTemplateTitle": "Vorlagen auswählen",
  "library.asrTemplateLabel": "Transkriptionsvorlage (ASR-Prompt)",
  "library.summarizeTemplateLabel": "Vorlage zum Zusammenfassen (automatisch nach der Transkription)",
};
