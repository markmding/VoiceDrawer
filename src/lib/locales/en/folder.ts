// Folder management (shared by recording library and document library) — English
//
// The overview bar and the folder-manager modal are shared by both libraries, so
// their strings live in their own shard. Library names and per-library wording
// ("recordings" / "documents") are passed in as parameters by the page.
export const folder: Record<string, string> = {
  // ── Overview bar ──
  "folder.bar.count": "{n} folders",
  "folder.bar.andMore": " +{n} more",
  "folder.bar.lastScan": "Last scan {time}",
  "folder.bar.attention": "{n} need attention",
  "folder.bar.ignored": "Exclusion list {n}",
  "folder.bar.manage": "Manage",
  "folder.bar.empty":
    "No scan folders mounted yet — only local recordings and newly created documents appear here",

  // ── Manager modal ──
  "folder.scanAll": "Scan all",
  "folder.neverScanned": "Never scanned",
  "folder.title": "Manage {lib}",
  "folder.tabFolders": "Folders ({n})",
  "folder.tabIgnored": "Exclusion list ({n})",
  "folder.countColumn": "{unit}",
  "folder.adding": "Adding…",

  // ── Modal footnotes ──
  "folder.footFolders":
    "Removing a folder only unmounts it and hides its entries — no files are deleted from disk.",
  "folder.footIgnored": "Excluded items stay on disk; undoing exclusion brings them back. \"Move to recycle bin\" moves them into the app recycle bin, not a permanent delete.",

  // ── Ignored list ──
  "folder.ignoredEmpty": "The exclusion list is empty. Items you exclude via \"⋯\" → \"Exclude\" appear here.",
  "folder.delete": "Move to recycle bin",
  "folder.deleteConfirm": "Move \"{title}\" to the recycle bin? You can restore it from the app recycle bin; not a permanent delete.",
};
