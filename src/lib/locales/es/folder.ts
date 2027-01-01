// Folder management (shared by recording library and document library) — Spanish
//
// The overview bar and the folder-manager modal are shared by both libraries, so
// their strings live in their own shard. Library names and per-library wording
// ("recordings" / "documents") are passed in as parameters by the page.
export const folder: Record<string, string> = {
  // ── Overview bar ──
  "folder.bar.count": "{n} carpetas",
  "folder.bar.andMore": " +{n} más",
  "folder.bar.lastScan": "Último escaneo: {time}",
  "folder.bar.attention": "{n} requieren atención",
  "folder.bar.ignored": "Lista de exclusiones ({n})",
  "folder.bar.manage": "Gestionar",
  "folder.bar.empty":
    "Aún no hay carpetas de escaneo montadas; aquí solo aparecen las grabaciones locales y los documentos recién creados",

  // ── Manager modal ──
  "folder.scanAll": "Escanear todo",
  "folder.neverScanned": "Nunca escaneada",
  "folder.title": "Gestionar {lib}",
  "folder.tabFolders": "Carpetas ({n})",
  "folder.tabIgnored": "Lista de exclusiones ({n})",
  "folder.countColumn": "{unit}",
  "folder.adding": "Añadiendo…",

  // ── Modal footnotes ──
  "folder.footFolders":
    "Quitar una carpeta solo la desmonta y oculta sus entradas; no se elimina ningún archivo del disco.",
  "folder.footIgnored": "Los elementos excluidos siguen en el disco; al deshacer la exclusión vuelven a aparecer. «Mover a la papelera de reciclaje» los traslada a la papelera de la aplicación, no los elimina de forma permanente.",

  // ── Ignored list ──
  "folder.ignoredEmpty": "La lista de exclusiones está vacía. Los elementos que excluyas con «⋯» → «Excluir» aparecerán aquí.",
  "folder.delete": "Mover a la papelera de reciclaje",
  "folder.deleteConfirm": "¿Mover «{title}» a la papelera de reciclaje? Puedes restaurarlo desde la papelera de la aplicación; no es un borrado permanente.",
};
