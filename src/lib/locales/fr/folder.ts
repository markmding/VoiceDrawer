// Folder management (shared by recording library and document library) — French
//
// The overview bar and the folder-manager modal are shared by both libraries, so
// their strings live in their own shard. Library names and per-library wording
// ("recordings" / "documents") are passed in as parameters by the page.
export const folder: Record<string, string> = {
  // ── Overview bar ──
  "folder.bar.count": "{n} dossiers",
  "folder.bar.andMore": " +{n} de plus",
  "folder.bar.lastScan": "Dernière analyse {time}",
  "folder.bar.attention": "{n} à vérifier",
  "folder.bar.ignored": "Liste d'exclusion {n}",
  "folder.bar.manage": "Gérer",
  "folder.bar.empty":
    "Aucun dossier d'analyse monté pour le moment — seuls les enregistrements locaux et les documents nouvellement créés apparaissent ici",

  // ── Manager modal ──
  "folder.scanAll": "Tout analyser",
  "folder.neverScanned": "Jamais analysé",
  "folder.title": "Gérer {lib}",
  "folder.tabFolders": "Dossiers ({n})",
  "folder.tabIgnored": "Liste d'exclusion ({n})",
  "folder.countColumn": "{unit}",
  "folder.adding": "Ajout…",

  // ── Modal footnotes ──
  "folder.footFolders":
    "Retirer un dossier ne fait que le démonter et masquer ses entrées — aucun fichier n'est supprimé du disque.",
  "folder.footIgnored": "Les éléments exclus restent sur le disque ; annuler l'exclusion les fait réapparaître. « Déplacer vers la corbeille » les place dans la corbeille de l'application, pas une suppression définitive.",

  // ── Ignored list ──
  "folder.ignoredEmpty": "La liste d'exclusion est vide. Les éléments que vous excluez via « ⋯ » → « Exclure » apparaissent ici.",
  "folder.delete": "Déplacer vers la corbeille",
  "folder.deleteConfirm": "Déplacer « {title} » vers la corbeille ? Vous pourrez le restaurer depuis la corbeille de l'application ; pas de suppression définitive.",
};
