<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { api, formatDuration, formatTime, type TaskItem } from "../lib/tauri";
  import {
    cacheHub,
    tasksCache,
    ensureFresh,
    refreshDomain,
    forceRefresh,
    touch,
  } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";
  import { askConfirm } from "../lib/dialog.svelte";

  const tasks = $derived(tasksCache.tasks);
  const counts = $derived(tasksCache.counts);
  /** 是否有还在队列里的任务 —— 决定 2 秒轮询要不要真的发请求 */
  const hasActive = $derived(
    tasks.some(
      (x) => x.status === "pending" || x.status === "running" || x.status === "suspended",
    ),
  );
  let error = $state<string | null>(null);
  let timer: number | undefined;
  /** 组件已销毁：异步续体与定时器回调据此短路 */
  let destroyed = false;

  /** 全部任务数（按状态计数求和）。表格只取最近 200 条，超出时要说明 */
  const totalTasks = $derived(counts.reduce((n, [, c]) => n + c, 0));

  /** 任务状态 → 译文 key（未知状态回退为原始标识） */
  const STATUS_KEY: Record<string, string> = {
    pending: "tasks.status.pending",
    running: "tasks.status.running",
    suspended: "tasks.status.suspended",
    success: "tasks.status.success",
    failed: "tasks.status.failed",
    cancelled: "tasks.status.cancelled",
  };

  /** 任务类型 → 译文 key（未知类型回退为原始标识） */
  const TYPE_KEY: Record<string, string> = {
    asr: "tasks.type.asr",
    llm: "tasks.type.llm",
    polish: "tasks.type.polish",
  };

  function statusLabel(status: string): string {
    const key = STATUS_KEY[status];
    return key ? t(key) : status;
  }

  function typeLabel(type: string): string {
    const key = TYPE_KEY[type];
    return key ? t(key) : type;
  }

  onMount(() => {
    // 定时器**同步创建**：若先 `await ensureFresh` 再建，用户在首屏加载完成前
    // 离开时 `onDestroy` 拿到的还是 undefined，这个 2 秒轮询就永远不会被清理
    // （每提前离开一次泄漏一个）。回调里用 `destroyed` 短路，首屏加载期间
    // `hasActive` 也还是 false，不会发多余请求。
    timer = window.setInterval(() => {
      if (!destroyed && !document.hidden && hasActive) void refresh();
    }, 2000);
    document.addEventListener("visibilitychange", onVisibilityChange);
    void ensureFresh("tasks");
  });

  /** 隐藏期间不发轮询；恢复可见且有活跃任务时立刻补一次，漏掉的事件/终态及时追平 */
  function onVisibilityChange() {
    if (destroyed || document.hidden || !hasActive) return;
    void refresh();
  }

  /**
   * 任务终态事件 / 其他页面的任务操作 touch("tasks") 后立即刷新，
   * 2 秒轮询继续作为漏事件时的兜底。
   */
  $effect(() => {
    if (cacheHub.dirty["tasks"]) void ensureFresh("tasks");
  });

  onDestroy(() => {
    destroyed = true;
    if (timer) clearInterval(timer);
    document.removeEventListener("visibilitychange", onVisibilityChange);
  });

  async function refresh() {
    await forceRefresh("tasks");
    error = tasksCache.error;
  }

  async function cancel(id: number) {
    error = null;
    try {
      await api.taskCancel(id);
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 暂停：暂缓派发这条排队中的任务 */
  async function suspend(id: number) {
    error = null;
    try {
      await api.taskSuspend(id);
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 继续：把暂停中的任务放回队列 */
  async function resume(id: number) {
    error = null;
    try {
      await api.taskResume(id);
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 删除一条任务记录 */
  async function remove(id: number) {
    error = null;
    const ok = await askConfirm(t("tasks.deleteConfirm"), {
      confirmLabel: t("common.delete"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.taskDelete(id);
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function retry(id: number) {
    error = null;
    try {
      await api.taskRetry(id);
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 清空已结束的任务记录；排队/执行中的任务保留 */
  async function clearFinished() {
    error = null;
    const ok = await askConfirm(t("tasks.clearConfirm"), {
      confirmLabel: t("tasks.action.clear"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.taskClear();
      touch("tasks");
      await refreshDomain("tasks");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * 任务耗时：
   * - 未开始（排队中）→ —
   * - 执行中 → 当前时间 - 开始时间（随 2s 轮询刷新）
   * - 已结束 → 结束时间 - 开始时间
   */
  function durationLabel(task: TaskItem): string {
    if (task.started_at == null) return "—";
    const end = task.finished_at ?? Math.floor(Date.now() / 1000);
    return formatDuration(Math.max(0, end - task.started_at));
  }

  /** 录音的显示名：优先标题，其次文件名（路径可能是 Windows 反斜杠） */
  function recordingLabel(task: TaskItem): string {
    if (task.recording_title) return task.recording_title;
    const path = task.recording_path;
    if (!path) return task.recording_uuid.slice(0, 8);
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  function countOf(status: string): number {
    return counts.find(([s]) => s === status)?.[1] ?? 0;
  }
</script>

<div class="page">
  <div class="toolbar">
    {#if cacheHub.loaded["tasks"]}
      <div class="stat">
        <span class="dot pending"></span> {t("tasks.stat.pending", { n: countOf("pending") })}
      </div>
      <div class="stat">
        <span class="dot running"></span> {t("tasks.stat.running", { n: countOf("running") })}
      </div>
      <div class="stat">
        <span class="dot suspended"></span> {t("tasks.stat.suspended", { n: countOf("suspended") })}
      </div>
      <div class="stat">
        <span class="dot success"></span> {t("tasks.stat.success", { n: countOf("success") })}
      </div>
      <div class="stat">
        <span class="dot failed"></span> {t("tasks.stat.failed", { n: countOf("failed") })}
      </div>
    {:else}
      <span class="muted">{t("common.loading")}</span>
    {/if}
    <div class="spacer"></div>
    <div class="toolbar-actions">
      <button class="small-btn" onclick={clearFinished}>{t("tasks.action.clear")}</button>
      <button class="small-btn" onclick={refresh}>{t("tasks.action.refresh")}</button>
    </div>
  </div>

  {#if error}
    <div class="error">{error}</div>
  {/if}

  <div class="panel">
    {#if !cacheHub.loaded["tasks"]}
      <p class="empty">{t("common.loading")}</p>
    {:else if tasks.length === 0}
      <p class="empty">{t("tasks.empty")}</p>
    {:else}
      {#if totalTasks > tasks.length}
        <p class="sub truncated">
          {t("tasks.list.truncated", { shown: tasks.length, total: totalTasks })}
        </p>
      {/if}
      <table>
        <thead>
          <tr>
            <th>ID</th>
            <th>{t("tasks.column.type")}</th>
            <th>{t("tasks.column.recording")}</th>
            <th>{t("tasks.column.status")}</th>
            <th>{t("tasks.column.duration")}</th>
            <th>{t("tasks.column.retry")}</th>
            <th>{t("tasks.column.updatedAt")}</th>
            <th>{t("tasks.column.error")}</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {#each tasks as task (task.id)}
            <tr>
              <td class="mono">{task.id}</td>
              <td>{typeLabel(task.task_type)}</td>
              <td>
                <div class="rec-name" title={task.recording_path ?? task.recording_uuid}>
                  {recordingLabel(task)}
                </div>
                <div class="sub mono">{task.recording_uuid.slice(0, 8)}</div>
              </td>
              <td>
                <span class="badge {task.status}">{statusLabel(task.status)}</span>
              </td>
              <td class="mono muted">{durationLabel(task)}</td>
              <td class="mono">
                {task.retry_count}/{task.max_retry}
              </td>
              <td class="muted">{formatTime(task.updated_at)}</td>
              <td class="err-cell" title={task.error ?? ""}>
                {task.error ? task.error.slice(0, 48) : "—"}
              </td>
              <td class="actions">
                <!--
                  每行操作按状态给：
                  - pending   暂停 / 取消
                  - suspended 继续 / 取消
                  - running   取消（不能暂停：已经在跑了）
                  - 终态      重试（失败/取消时）/ 删除
                  执行中的任务不给删除 —— 删了记录后台照样在跑。
                -->
                {#if task.status === "pending"}
                  <span class="queued">{t("tasks.hint.queued")}</span>
                  <button class="tiny-btn" onclick={() => suspend(task.id)}
                    >{t("tasks.action.suspend")}</button
                  >
                  <button class="tiny-btn danger" onclick={() => cancel(task.id)}>{t("tasks.action.cancel")}</button>
                {:else if task.status === "suspended"}
                  <button class="tiny-btn resume" onclick={() => resume(task.id)}
                    >{t("tasks.action.resume")}</button
                  >
                  <button class="tiny-btn danger" onclick={() => cancel(task.id)}>{t("tasks.action.cancel")}</button>
                {:else if task.status === "running"}
                  <button class="tiny-btn danger" onclick={() => cancel(task.id)}>{t("tasks.action.cancel")}</button>
                {:else if task.status === "failed" || task.status === "cancelled"}
                  <button class="tiny-btn retry" onclick={() => retry(task.id)}
                    >{t("tasks.action.retry")}</button
                  >
                {/if}
                {#if task.status !== "running"}
                  <button class="tiny-btn danger" onclick={() => remove(task.id)}
                    >{t("tasks.action.delete")}</button
                  >
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <div class="panel hint-panel">
    <h3>{t("tasks.flow.title")}</h3>
    <ol>
      <li>{t("tasks.flow.stepAsrPrefix")} <code>asr</code> {t("tasks.flow.stepAsrSuffix")}</li>
      <li>{t("tasks.flow.stepLlmPrefix")} <code>llm</code> {t("tasks.flow.stepLlmSuffix")}</li>
      <li>{t("tasks.flow.stepWrite")}</li>
    </ol>
    <p class="note">{t("tasks.flow.note")}</p>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .spacer {
    flex: 1;
  }

  /* 与其他页面右上角操作组一致：按钮间距 --space-2，刷新始终最右 */
  .toolbar-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .stat {
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    display: inline-block;
  }

  .dot.pending { background: var(--fg-subtle); }
  .dot.running { background: var(--warning); }
  .dot.suspended { background: var(--brand-accent); }
  .dot.success { background: var(--success); }
  .dot.failed { background: var(--danger); }

  .panel {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4) var(--space-6);
  }

  .panel h3 {
    margin: 0 0 var(--space-2);
    font-size: 13px;
    font-weight: 600;
  }

  .hint-panel ol {
    margin: 0;
    padding-left: var(--space-6);
    font-size: 12px;
    color: var(--fg-muted);
    line-height: 2;
  }

  .hint-panel code {
    font-family: var(--font-mono);
    background: var(--bg-hover);
    padding: 1px 4px;
    border-radius: 3px;
  }

  .note {
    margin: var(--space-3) 0 0;
    font-size: 11px;
    color: var(--fg-subtle);
    line-height: 1.8;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--fg-subtle);
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-base);
  }

  td {
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-base);
    vertical-align: top;
  }

  .mono {
    font-family: var(--font-mono);
  }

  .rec-name {
    max-width: 260px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .sub {
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .truncated {
    margin: 0 0 var(--space-2);
  }

  .queued {
    font-size: 11px;
    color: var(--fg-subtle);
    margin-right: var(--space-2);
  }

  .muted {
    color: var(--fg-subtle);
  }

  .err-cell {
    color: var(--danger);
    max-width: 220px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .badge {
    display: inline-block;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    background: var(--bg-hover);
    color: var(--fg-muted);
  }

  .badge.running {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }

  .badge.suspended {
    background: color-mix(in srgb, var(--brand-accent) 18%, transparent);
    color: var(--brand-accent);
  }

  .badge.success {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }

  .badge.failed {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }

  .actions {
    text-align: right;
  }

  .empty {
    color: var(--fg-subtle);
    font-size: 13px;
    padding: var(--space-4) 0;
    margin: 0;
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }
</style>
