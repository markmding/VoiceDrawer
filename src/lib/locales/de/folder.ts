// Folder management (shared by recording library and document library) — German
//
// The overview bar and the folder-manager modal are shared by both libraries, so
// their strings live in their own shard. Library names and per-library wording
// ("recordings" / "documents") are passed in as parameters by the page.
export const folder: Record<string, string> = {
  // ── Overview bar ──
  "folder.bar.count": "{n} Ordner",
  "folder.bar.andMore": " +{n} weitere",
  "folder.bar.lastScan": "Letzter Scan: {time}",
  "folder.bar.attention": "{n} mit Handlungsbedarf",
  "folder.bar.ignored": "Ausschlussliste {n}",
  "folder.bar.manage": "Verwalten",
  "folder.bar.empty":
    "Noch keine Suchordner eingebunden – hier erscheinen nur lokale Aufnahmen und neu erstellte Dokumente",

  // ── Manager modal ──
  "folder.scanAll": "Alle scannen",
  "folder.neverScanned": "Noch nie gescannt",
  "folder.title": "{lib} verwalten",
  "folder.tabFolders": "Ordner ({n})",
  "folder.tabIgnored": "Ausschlussliste ({n})",
  "folder.countColumn": "{unit}",
  "folder.adding": "Wird hinzugefügt…",

  // ── Modal footnotes ──
  "folder.footFolders":
    "Das Entfernen eines Ordners hebt nur die Einbindung auf und blendet seine Einträge aus – es werden keine Dateien von der Festplatte gelöscht.",
  "folder.footIgnored": "Ausgeschlossene Einträge bleiben auf dem Datenträger; das Aufheben des Ausschlusses macht sie wieder sichtbar. „In den Papierkorb verschieben“ verschiebt sie in den Papierkorb der App, nicht endgültig gelöscht.",

  // ── Ignored list ──
  "folder.ignoredEmpty": "Die Ausschlussliste ist leer. Einträge, die Sie über „⋯“ → „Ausschließen“ ausschließen, erscheinen hier.",
  "folder.delete": "In den Papierkorb verschieben",
  "folder.deleteConfirm": "„{title}“ in den Papierkorb verschieben? Sie können den Eintrag aus dem Papierkorb der App wiederherstellen; es handelt sich nicht um ein endgültiges Löschen.",
};
