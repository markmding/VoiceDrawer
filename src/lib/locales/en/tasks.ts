// Tasks page (TasksPage.svelte) UI strings —— English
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
  "tasks.stat.pending": "{n} queued",
  "tasks.stat.running": "{n} running",
  "tasks.stat.suspended": "{n} suspended",
  "tasks.stat.success": "{n} succeeded",
  "tasks.stat.failed": "{n} failed",

  // ── Action buttons ──
  "tasks.action.refresh": "Refresh",
  "tasks.action.clear": "Clear records",
  "tasks.action.cancel": "Cancel",
  "tasks.action.suspend": "Pause",
  "tasks.action.resume": "Resume",
  "tasks.action.delete": "Delete",
  "tasks.action.retry": "Retry",
  "tasks.clearConfirm":
    "Clear all finished task records (succeeded / failed / cancelled)? Queued and running tasks will be kept.",
  "tasks.deleteConfirm": "Delete this task record?",

  // ── Inline hints ──
  "tasks.hint.queued": "Waiting to run",

  // ── Empty state ──
  "tasks.empty":
    "No tasks yet. An ASR task is created automatically when a recording ends or a library is scanned.",
  "tasks.list.truncated":
    "Showing the latest {shown} of {total}. Clear finished tasks to reduce the total.",

  // ── Table columns ──
  "tasks.column.type": "Type",
  "tasks.column.recording": "Recording",
  "tasks.column.status": "Status",
  "tasks.column.duration": "Duration",
  "tasks.column.retry": "Retry",
  "tasks.column.updatedAt": "Updated",
  "tasks.column.error": "Error",

  // ── Task status ──
  "tasks.status.pending": "Queued",
  "tasks.status.running": "Running",
  "tasks.status.suspended": "Paused",
  "tasks.status.success": "Succeeded",
  "tasks.status.failed": "Failed",
  "tasks.status.cancelled": "Cancelled",

  // ── Task type ──
  "tasks.type.asr": "Speech recognition",
  "tasks.type.llm": "AI structuring",
  "tasks.type.polish": "Minute polishing",

  // ── Flow explanation ──
  "tasks.flow.title": "Task flow",
  "tasks.flow.stepAsrPrefix": "Recording saved or library scanned → create",
  "tasks.flow.stepAsrSuffix": "task (chunking → remote/local ASR → merge and dedupe)",
  "tasks.flow.stepLlmPrefix": "ASR succeeds (and auto-summarize is on) → create",
  "tasks.flow.stepLlmSuffix": "task (one call for short text, Map-Reduce for long text)",
  "tasks.flow.stepWrite": "LLM done → write to the transcript library and build the search index",
  "tasks.flow.note":
    "Authentication errors (401/403) are not retried automatically; network timeouts are retried with exponential backoff. Unfinished tasks are kept in SQLite after the app exits and resume automatically on restart. Auto transcribe / auto summarize can be switched off in settings, so import only, transcribe only, or summarize only all work standalone; the library page and Queue Pool also allow manual triggers and retries.",
};
