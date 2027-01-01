// Library page UI strings —— English
export const library: Record<string, string> = {
  // ── Section titles ──
  "library.section.libraries": "Libraries",
  "library.section.recordings": "Recordings ({n})",

  // ── Table columns ──
  "library.column.name": "Name",
  "library.column.path": "Path",
  "library.column.status": "Status",
  "library.column.lastScan": "Last scan",
  "library.column.title": "Title",
  "library.column.fileType": "Type",
  "library.column.duration": "Duration",
  "library.column.created": "Added",

  // ── Actions ──
  "library.action.add": "Add",
  "library.action.addFolder": "Add folder",
  "library.action.remove": "Exclude",
  "library.action.scan": "Scan",
  "library.action.scanning": "Scanning…",
  "library.action.start": "One-click transcribe",
  "library.action.stop": "Stop",
  "library.action.transcribe": "Transcribe",
  "library.action.retranscribe": "Transcribe again",
  "library.action.transcribing": "Transcription in progress, please wait",
  "library.action.chooseFolder": "Choose folder",
  "library.action.openFolder": "Open containing folder",
  "library.action.collapse": "Collapse",

  // ── Stages (the library only handles transcription) ──
  "library.stage.none": "Not started",

  // ── Forms ──
  "library.form.pathPlaceholder": "Absolute path to the recording directory",
  "library.form.namePlaceholder": "Display name (leave empty to use the directory name)",

  // ── Tags ──
  "library.tag.filterLabel": "Filter by tag",
  "library.tag.all": "All",
  "library.tag.remove": "Remove tag",
  "library.delete.confirm": "Move this recording to the recycle bin? The audio file stays where it is; you can restore it from the app's recycle bin.",
  "library.delete.confirmFile": "Move this recording and its audio file to the recycle bin together? Restore from the app's recycle bin; on expiry or emptying it goes to the system recycle bin.",
  "library.delete.partial": "Moved to the recycle bin, but {n} file(s) could not be moved.",
  "library.archive.path": "Archived file",
  "library.archive.failed": "Archive failed",
  "library.archive.retrying": "Archiving…",
  "library.action.openArchive": "Open archive location",
  "library.action.retryArchive": "Retry archive",

  "library.tag.placeholder": "Tag",
  "library.tag.button": "Tags",
  "library.tag.manage": "Manage tags",
  "library.tag.panelTitle": "Manage tags",
  "library.tag.empty": "No tags yet.",
  "library.tag.add": "Add",
  "library.batch.count": "{n} selected",
  "library.batch.selectAll": "Select all",
  "library.batch.selectOne": "Select {title}",
  "library.batch.transcribe": "Transcribe",
  "library.batch.tag": "Add tag",
  "library.batch.ignore": "Exclude selected",
  "library.batch.delete": "Delete",
  "library.batch.clear": "Clear selection",
  "library.batch.progress": "Working {done}/{total}",
  "library.batch.done": "Done: {n} item(s)",
  "library.batch.queued": "Queued {n} transcription task(s)",
  "library.batch.failed": "{failed} of {total} failed",
  "library.batch.confirmDelete": "Delete the {n} selected recording(s) and their files on disk? This cannot be undone.",
  "library.batch.confirmIgnore": "Exclude the selected {n} recording(s) from the list? Disk files are not moved or deleted; you can undo from the Exclusion list.",
  "library.batch.tagPrompt": "Add a tag to the {n} selected recording(s) — enter the tag name",

  // ---- 预览与忽略文件清单 ----
  "library.preview.play": "Preview",
  "library.preview.stop": "Stop",
  "library.preview.hint": "Play this recording in the player below",
  "library.ignore.hint": "Excluded items stay on disk untouched; you can undo from the Exclusion list.",
  "library.ignore.fileMissing": "File missing",
  "library.ignore.restore": "Restore",
  "library.ignore.moved": "Restored",
  "library.search.placeholder": "Search title or file name",
  "library.search.format": "Format",
  "library.search.formatAll": "All formats",
  "library.search.time": "Added date",
  "library.search.from": "From date",
  "library.search.to": "To date",
  "library.search.clear": "Clear filters",
  "library.search.empty": "No recordings match these filters.",
  "library.search.resultCount": "{n} of {total} recordings match",

  // ── Pagination ──
  "library.list.loadMore": "Load more ({n} remaining)",
  "library.list.pageInfo": "Showing {shown} of {total}",

  // ── Status badges ──
  "library.badge.normal": "Normal",
  "library.badge.abnormal": "Abnormal",
  "library.badge.unmounted": "Unmounted",

  // ── Empty states ──
  "library.empty.libraries":
    "No libraries yet. Click \"{action}\" to mount a directory that holds recordings.",
  "library.empty.recordings":
    "No recordings yet. Record on the \"Recording\" page, or mount an external directory and scan it.",

  // ── Scan result ──
  "library.scan.summary":
    "Scan complete: {added} added, {changed} changed, {skipped} skipped, {missing} missing, {errors} errors",
  "library.scan.skippedLinks": "Symlinks skipped: {n} (not followed)",

  "library.process.summary":
    "Started: {added} new, {transcribe} queued for transcription, {already} already queued, {errors} errors",
  "library.process.nothing": "Nothing to transcribe",

  // ── Recording status (only serves the next step: transcribe / transcribe again) ──
  "library.status.untranscribed": "Not transcribed",
  "library.status.transcribed": "Transcribed",
  "library.status.failed": "Failed",
  "library.status.missing": "File missing",
  "library.hint.fileMissing":
    "The audio file is no longer on disk. Scan again to restore it, or delete this record.",

  // ── Source ──
  "library.source.internal": "Local recording",
  "library.source.external": "External import",

  // ── Other ──
  "library.transcribeTemplateTitle": "Choose templates",
  "library.asrTemplateLabel": "Transcription template (ASR prompt)",
  "library.summarizeTemplateLabel": "Summarize template (auto after transcription)",
};
