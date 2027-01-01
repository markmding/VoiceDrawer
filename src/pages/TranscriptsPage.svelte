<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { t } from "../lib/i18n.svelte";
  import { sourceWithEngineTooltip } from "../lib/asr-engine";
  import { noticeText } from "../lib/warnings.svelte";
  import {
    api,
    formatTime,
    type DocLibraryItem,
    type DocScanSummary,
    type PromptTemplate,
    type SearchHit,
    type TranscriptItem,
  } from "../lib/tauri";
  import {
    cacheHub,
    transcriptsCache,
    ensureFresh,
    refreshDomain,
    forceRefresh,
    touch,
  } from "../lib/cache-hub.svelte";
  import { askConfirm, askText } from "../lib/dialog.svelte";
  import { watchTaskIds } from "../lib/task-watch";
  import { open } from "@tauri-apps/plugin-dialog";
  import LibraryOverviewBar from "../lib/components/LibraryOverviewBar.svelte";
  import FolderManagerModal from "../lib/components/FolderManagerModal.svelte";
  import RecycleBinModal from "../lib/components/RecycleBinModal.svelte";
  import type { FolderEntry, IgnoredEntry } from "../lib/folder-types";
  import type { IgnoredTranscriptItem } from "../lib/tauri";

  /**
   * `raw`     = 文稿库：全部文稿
   * `refined` = 纪要库：只看有纪要稿的（LLM 整理过）
   *
   * 两个库共用同一张表、同一套搜索/删除/标签动作，只是筛行与空态不同，
   * 所以不复制第二份实现。
   */
  let {
    onOpen,
    mode = "raw",
  }: { onOpen: (uuid: string) => void; mode?: "raw" | "refined" } = $props();

  const transcripts = $derived(transcriptsCache.items);
  let query = $state("");
  let hits = $state<SearchHit[]>([]);
  let searching = $state(false);
  /** 是否已经执行过搜索：用于区分「没搜过」和「搜了但 0 条」 */
  let searched = $state(false);
  /** 最后一次**生效**的搜索词：空结果提示要显示它，而不是输入框里更新后的词 */
  let searchedQuery = $state("");
  /** 搜索请求代次：慢响应回来时若已有更新的请求，直接丢弃 */
  let searchSeq = 0;
  let error = $state<string | null>(null);
  /** 每行独立的标签输入草稿（旧实现是全局一个，在 A 行输入会显示到 B 行） */
  let tagDrafts = $state<Record<string, string>>({});
  /** 当前选中的标签筛选（None = 全部） */
  let activeTag = $state<string | null>(null);
  /** 渲染分页：首屏只画 100 行，避免长列表一次性撑爆表格 */
  const PAGE_SIZE = 100;
  let visibleCount = $state(PAGE_SIZE);
  /** 每行导出格式（默认 md） */
  let exportFormats = $state<Record<string, string>>({});
  /** 正在导出的文稿 uuid */
  let exportingUuid = $state<string | null>(null);
  /** LLM 整理模板：本次会话按次选择；不选则用 summarize 的默认模板 */
  let summarizeTemplates = $state<PromptTemplate[]>([]);
  /** 润色模板（scope=polish） */
  let polishTemplates = $state<PromptTemplate[]>([]);
  /** 点「润色」后弹出的模板选择器 */
  let polishPicker = $state<{ uuids: string[] } | null>(null);
  /** 共享任务 watcher 的停止句柄（事件驱动 + 可见时 2 秒兜底，隐藏自动暂停） */
  let stopPolishWatcher: (() => void) | null = null;
  let stopRefineWatcher: (() => void) | null = null;
  /**
   * 代次：停止/重启 watch 后自增。旧的终态回调若还挂着 await refreshDomain，
   * 回来必须凭代次作废，不能改写新任务的提示。
   */
  let polishWatchGen = 0;
  let refineWatchGen = 0;
  let recycleOpen = $state(false);
  /** 点「整理」后弹出的模板选择器（单篇/批量共用） */
  let refinePicker = $state<{
    uuids: string[];
    docUuids: Set<string>;
    /** 该文稿上次使用的模板；null = 当前场景默认模板 */
    preselect: number | null;
  } | null>(null);
  const defaultTemplate = $derived(summarizeTemplates.find((x) => x.is_default) ?? null);
  let notice = $state<string | null>(null);

  // ── 文档文件夹：概览条 + 管理模态（原 DocLibraryPanel 的职责搬进本页） ──

  let docFolders = $state<DocLibraryItem[]>([]);
  /** 文档文件夹是否已完成首载：未完成时概览条显示中性占位，不闪空态主按钮 */
  let docFoldersLoaded = $state(false);
  let managerOpen = $state(false);
  let scanningFolderId = $state<number | null>(null);
  let lastDocScan = $state<DocScanSummary | null>(null);
  /** 被「移除」的文稿（忽略清单，跨来源） */
  let ignoredTranscripts = $state<IgnoredTranscriptItem[]>([]);

  const folderEntries = $derived<FolderEntry[]>(
    docFolders.map((f) => ({
      id: f.id,
      name: f.name,
      path: f.path,
      lastScanAt: f.last_scan_at,
      status: !f.enabled ? "off" : f.last_error ? "error" : "ok",
      count: f.doc_count,
    })),
  );

  /** 忽略清单视图模型 */
  const ignoredEntries = $derived<IgnoredEntry[]>(
    ignoredTranscripts.map((it) => ({
      uuid: it.uuid,
      title: it.title || it.uuid,
      path: it.path,
      kindLabel:
        it.source === "document"
          ? t("transcripts.source.document")
          : t("transcripts.source.recording"),
      fileExists: it.file_exists,
    })),
  );

  /** 当前库要显示的行（先按库类型筛，再按标签筛） */
  const baseRows = $derived(
    mode === "refined" ? transcripts.filter((t) => t.has_polished) : transcripts,
  );

  /** 已出现的标签（按名称去重）—— 供筛选条使用 */
  const tagOptions = $derived(
    [...new Set(baseRows.flatMap((r) => tagsOf(r.uuid).map((x) => x.name)))].sort((a, b) =>
      a.localeCompare(b),
    ),
  );

  const rows = $derived(
    activeTag ? baseRows.filter((r) => tagsOf(r.uuid).some((x) => x.name === activeTag)) : baseRows,
  );

  const visibleRows = $derived(rows.slice(0, visibleCount));

  /** 筛选条件变了就回到第一页；否则会出现「只剩 3 行却还从第 300 行开始」 */
  $effect(() => {
    mode;
    activeTag;
    visibleCount = PAGE_SIZE;
  });

  function tagsOf(uuid: string) {
    return transcriptsCache.tags[uuid] ?? [];
  }

  /**
   * 可导出格式：缺 pandoc 时只留 md。
   *
   * 与其让用户选 docx 再弹「未找到 pandoc」，不如一开始就不给这个选项。
   */
  const formats = $derived(
    transcriptsCache.pandocOk === false
      ? ["md"]
      : ["md", "docx", "pdf", "html"],
  );

  /** 某行实际生效的导出格式（历史选择可能已不在可选集合里） */
  function formatOf(uuid: string): string {
    const chosen = exportFormats[uuid];
    return chosen && formats.includes(chosen) ? chosen : "md";
  }

  /** 任务状态 → 译文 key（未知状态回退为原始标识） */
  const TASK_STATUS_KEY: Record<string, string> = {
    pending: "tasks.status.pending",
    running: "tasks.status.running",
    suspended: "tasks.status.suspended",
    success: "tasks.status.success",
    failed: "tasks.status.failed",
    cancelled: "tasks.status.cancelled",
  };

  function taskStatusLabel(status: string): string {
    const key = TASK_STATUS_KEY[status];
    return key ? t(key) : status;
  }

  /** 整理任务是否还在队列里 / 正在跑 / 被暂停 */
  function refineBusy(item: TranscriptItem): boolean {
    return (
      item.llm_status === "pending" ||
      item.llm_status === "running" ||
      item.llm_status === "suspended"
    );
  }

  /**
   * 状态列只回答「能不能进入下一步」：
   * 原稿库看有没有整理过，纪要库天然都是已整理。
   */
  function statusLabel(item: TranscriptItem): string {
    if (refineBusy(item) && item.llm_status) return taskStatusLabel(item.llm_status);
    if (item.has_polished) return t("transcripts.status.refined");
    if (item.llm_status === "failed") return t("transcripts.status.refineFailed");
    return t("transcripts.status.unrefined");
  }

  function statusBadgeClass(item: TranscriptItem): string {
    if (refineBusy(item)) return item.llm_status ?? "pending";
    if (item.has_polished) return "success";
    if (item.llm_status === "failed") return "failed";
    return "pending";
  }

  onMount(async () => {
    await ensureFresh("transcripts");
    await loadDocFolders();
    try {
      summarizeTemplates = await api.llmTemplateList("summarize");
    } catch {
      summarizeTemplates = [];
    }
    try {
      polishTemplates = await api.llmTemplateList("polish");
    } catch {
      polishTemplates = [];
    }
  });

  onDestroy(() => {
    stopPolishWatch();
    stopRefineWatch();
  });

  /** 其他页面 touch("transcripts") 后，本页自动刷新 */
  $effect(() => {
    if (cacheHub.dirty["transcripts"]) void ensureFresh("transcripts");
  });

  async function refresh() {
    await forceRefresh("transcripts");
    error = transcriptsCache.error;
  }

  // ── 文档文件夹管理 ─────────────────────────────────────────

  async function loadDocFolders() {
    try {
      docFolders = await api.docLibraryList();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      docFoldersLoaded = true;
    }
  }

  async function addDocFolder(path: string, name: string) {
    error = null;
    try {
      await api.docLibraryAdd(path, name || null);
      await refreshDomain("transcripts");
      await loadDocFolders();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function scanDocFolder(id: number) {
    if (scanningFolderId !== null) return;
    scanningFolderId = id;
    error = null;
    lastDocScan = null;
    try {
      lastDocScan = await api.docLibraryScan(id);
      await refreshDomain("transcripts");
      await loadDocFolders();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      scanningFolderId = null;
    }
  }

  async function scanAllDocs() {
    if (scanningFolderId !== null) return;
    // 只扫启用的文档库：已移除（disabled）的库不应被「全部扫描」再次触发。
    for (const f of docFolders.filter((f) => f.enabled)) {
      await scanDocFolder(f.id);
    }
  }

  async function removeDocFolder(id: number) {
    error = null;
    try {
      await api.docLibraryRemove(id);
      await loadDocFolders();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function pickDocFolderPath(): Promise<string | null> {
    error = null;
    try {
      const dir = await open({ directory: true, multiple: false });
      return typeof dir === "string" ? dir : null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return null;
    }
  }

  function docScanSummaryText(): string | null {
    if (!lastDocScan) return null;
    return t("docs.scanSummary", {
      added: lastDocScan.added,
      changed: lastDocScan.changed,
      skipped: lastDocScan.skipped,
      missing: lastDocScan.missing,
      errors: lastDocScan.errors.length,
    });
  }

  async function openManager() {
    error = null;
    managerOpen = true;
    await Promise.all([loadDocFolders(), loadIgnoredTranscripts()]);
  }

  function closeManager() {
    managerOpen = false;
    ignoredTranscripts = [];
  }

  // ── 文稿「移除 / 恢复」（忽略清单） ─────────────────────────

  async function loadIgnoredTranscripts() {
    try {
      ignoredTranscripts = await api.transcriptIgnoredList();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 移除 / 恢复 / 彻底删除之后统一刷新：列表、搜索命中、忽略清单三处 */
  async function refreshAfterIgnoreChange() {
    touch("transcripts");
    await refreshDomain("transcripts");
    syncHits();
    if (managerOpen) await loadIgnoredTranscripts();
  }

  async function ignoreTranscript(uuid: string) {
    notice = null;
    const ok = await askConfirm(t("transcripts.ignore.confirm"), { danger: true });
    if (!ok) return;
    try {
      await api.transcriptIgnore(uuid, true);
      await refreshAfterIgnoreChange();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function restoreTranscript(uuid: string) {
    notice = null;
    try {
      await api.transcriptIgnore(uuid, false);
      await refreshAfterIgnoreChange();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 从忽略清单里彻底删除（确认框由 FolderManagerModal 统一弹出） */
  async function deleteIgnoredTranscript(uuid: string) {
    notice = null;
    try {
      await api.transcriptDelete(uuid);
      await refreshAfterIgnoreChange();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function batchIgnore() {
    const uuids = selectedUuids();
    if (uuids.length === 0) return;
    const ok = await askConfirm(t("transcripts.batch.confirmIgnore", { n: uuids.length }), {
      danger: true,
    });
    if (!ok) return;
    try {
      for (const uuid of uuids) {
        await api.transcriptIgnore(uuid, true);
      }
      clearSelection();
      await refreshAfterIgnoreChange();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function doSearch() {
    const q = query.trim();
    if (!q) {
      searchSeq++; // 清空输入也算一次新请求：让在途的旧响应作废
      // 被作废请求的 finally 会因 seq 不符跳过，不在这里复位的话
      // searching 会一直为 true：按钮永远停在「搜索中」且被禁用。
      searching = false;
      hits = [];
      searched = false;
      return;
    }
    const seq = ++searchSeq;
    searching = true;
    error = null;
    try {
      const found = await api.searchTranscripts(q, 50);
      // 连按回车 / 改词再搜：先发的请求可能后返回，绝不能覆盖新结果
      if (seq !== searchSeq) return;
      // 纪要库是「只看整理过的」视图，搜索也必须遵守同一筛选：
      // 否则会搜出没有纪要稿的文稿，点进去和列表语义不一致。
      hits =
        mode === "refined"
          ? found.filter((h) =>
              transcripts.some((t) => t.uuid === h.transcript_uuid && t.has_polished),
            )
          : found;
      searchedQuery = q;
      searched = true;
    } catch (e) {
      if (seq !== searchSeq) return;
      error = e instanceof Error ? e.message : String(e);
      hits = [];
      searched = false;
    } finally {
      if (seq === searchSeq) searching = false;
    }
  }

  /**
   * 列表数据刷新后，把搜索命中项与新数据对齐。
   *
   * 删除文稿后命中项必须一起消失，否则点开是失效链接；整理 / 挂标签会改
   * `updated_at`，面板里留着旧值会让用户以为操作没生效。
   */
  function syncHits() {
    if (!searched) return;
    const byUuid = new Map(transcripts.map((row) => [row.uuid, row]));
    hits = hits
      .filter((h) => {
        const row = byUuid.get(h.transcript_uuid);
        // 纪要库（refined）只展示仍有纪要稿的文稿：刷新后纪要稿被清空的行
        // 也必须从命中里移除，不能留下与库筛选语义不一致的结果。
        return !!row && (mode !== "refined" || row.has_polished);
      })
      .map((h) => {
        const row = byUuid.get(h.transcript_uuid)!;
        return { ...h, title: row.title, updated_at: row.updated_at };
      });
    if (hits.length === 0) {
      // 结果全被删掉：退回列表空态，而不是留一个 0 条结果的搜索面板
      searched = false;
    }
  }

  async function createTranscript() {
    const title = await askText({
      title: t("transcripts.new.titlePrompt"),
      value: t("transcripts.new.untitledDefault"),
    });
    if (!title) return;
    try {
      const uuid = await api.transcriptCreate(title);
      touch("transcripts");
      // 列表刷新会顺带探测导出环境（pandoc / PDF 引擎 / CJK 字体），
      // 可能耗时数秒。不能让它挡住打开编辑器 —— 后台刷新即可，
      // 用户返回列表时数据已经就绪。
      void refreshDomain("transcripts");
      onOpen(uuid);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function remove(uuid: string) {
    notice = null;
    const isMinutes = mode === "refined";
    const confirmText = isMinutes
      ? t("transcripts.confirm.deleteMinutes")
      : t("transcripts.confirm.delete");
    const ok = await askConfirm(confirmText, {
      confirmLabel: t("common.delete"),
      danger: true,
    });
    if (!ok) return;
    try {
      // 纪要库的删除只清纪要稿（进纪要回收站）；文稿库的删除整篇进文稿回收站
      if (isMinutes) await api.transcriptMinutesDelete(uuid);
      else await api.transcriptDelete(uuid);
      touch("transcripts");
      await refreshDomain("transcripts");
      syncHits();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function attachTag(uuid: string) {
    const name = (tagDrafts[uuid] ?? "").trim();
    if (!name) return;
    error = null;
    notice = null;
    try {
      await api.tagAttach("transcript", uuid, name);
      tagDrafts[uuid] = "";
      touch("transcripts");
      await refreshDomain("transcripts");
      syncHits();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 从某行移除标签：立即刷新，避免 chip 还挂在那里但库里已经没了 */
  async function detachTag(uuid: string, tagId: number) {
    error = null;
    notice = null;
    try {
      await api.tagDetach("transcript", uuid, tagId);
      touch("transcripts");
      await refreshDomain("transcripts");
      syncHits();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  // ── 多选与批量操作 ─────────────────────────────────────────
  // 与录音库同一套交互：勾选列 + 顶部批量条，逐条调用单条接口。
  let selected = $state<Record<string, true>>({});
  const selectedCount = $derived(Object.keys(selected).length);
  const allSelected = $derived(
    visibleRows.length > 0 && visibleRows.every((r) => selected[r.uuid]),
  );
  let batchProgress = $state<{ done: number; total: number } | null>(null);

  function toggleSelect(uuid: string) {
    if (selected[uuid]) delete selected[uuid];
    else selected[uuid] = true;
  }

  function toggleSelectAll() {
    if (allSelected) {
      selected = {};
      return;
    }
    const next: Record<string, true> = {};
    for (const r of visibleRows) next[r.uuid] = true;
    selected = next;
  }

  function clearSelection() {
    selected = {};
  }

  // 筛选（库类型/标签）变了就清空多选：旧选中项可能已被筛掉、行不再可见，
  // 批量删除/打标签/整理若还带着它们，会作用到用户眼前根本看不到的文稿。
  $effect(() => {
    mode;
    activeTag;
    clearSelection();
  });

  function selectedUuids(): string[] {
    return Object.keys(selected);
  }

  /** 逐条执行，失败不中断，返回失败条数（文案由调用方给，见 i18n 字面量限制） */
  async function runBatch(
    uuids: string[],
    action: (uuid: string) => Promise<unknown>,
  ): Promise<number> {
    if (uuids.length === 0 || batchProgress) return uuids.length;
    error = null;
    notice = null;
    batchProgress = { done: 0, total: uuids.length };
    let failed = 0;
    try {
      for (const uuid of uuids) {
        try {
          await action(uuid);
        } catch {
          failed += 1;
        }
        batchProgress = { done: batchProgress.done + 1, total: uuids.length };
      }
    } finally {
      batchProgress = null;
    }
    clearSelection();
    return failed;
  }

  async function batchDelete() {
    const uuids = selectedUuids();
    if (uuids.length === 0) return;
    const isMinutes = mode === "refined";
    const confirmText = isMinutes
      ? t("transcripts.batch.confirmDeleteMinutes", { n: String(uuids.length) })
      : t("transcripts.batch.confirmDelete", { n: String(uuids.length) });
    if (!(await askConfirm(confirmText, { danger: true }))) return;
    const failed = await runBatch(uuids, (uuid) =>
      isMinutes ? api.transcriptMinutesDelete(uuid) : api.transcriptDelete(uuid),
    );
    if (failed > 0) error = t("transcripts.batch.failed", { failed: String(failed), total: String(uuids.length) });
    else notice = t("transcripts.batch.done", { n: String(uuids.length) });
    touch("transcripts");
    await refreshDomain("transcripts");
    syncHits();
  }

  async function batchTag() {
    const uuids = selectedUuids();
    if (uuids.length === 0) return;
    const name = await askText({
      title: t("transcripts.batch.tagPrompt", { n: String(uuids.length) }),
      value: "",
    });
    const tag = (name ?? "").trim();
    if (!tag) return;
    const failed = await runBatch(uuids, (uuid) => api.tagAttach("transcript", uuid, tag));
    if (failed > 0) error = t("transcripts.batch.failed", { failed: String(failed), total: String(uuids.length) });
    else notice = t("transcripts.batch.done", { n: String(uuids.length) });
    touch("transcripts");
    await refreshDomain("transcripts");
  }

  /**
   * 打开模板选择器（单篇/批量整理共用）。
   * 文档（`source = 'document'`）没有关联录音，走 `doc_process`；
   * 录音转写产物走流水线；两条路的提示词模板是同一套。
   */
  function openRefinePicker(uuids: string[]) {
    if (uuids.length === 0) return;
    const docUuids = new Set(
      transcripts.filter((r) => r.source === "document").map((r) => r.uuid),
    );
    let preselect: number | null = null;
    if (uuids.length === 1) {
      preselect = transcripts.find((r) => r.uuid === uuids[0])?.template_id ?? null;
    }
    refinePicker = { uuids: [...uuids], docUuids, preselect };
  }

  /** 该文稿整理时将使用的模板名（按钮 title 提示用） */
  function refineTemplateName(item: TranscriptItem): string {
    if (item.template_id != null) {
      const tpl = summarizeTemplates.find((x) => x.id === item.template_id);
      if (tpl) return tpl.name;
    }
    return defaultTemplate?.name ?? t("prompt.templateDefault");
  }

  /** 选好模板后执行整理；`templateId = null` 表示该场景默认模板 */
  async function runRefine(templateId: number | null) {
    const picker = refinePicker;
    if (!picker) return;
    refinePicker = null;
    error = null;
    notice = null;
    const taskIds: number[] = [];
    const failed = await runBatch(picker.uuids, async (uuid) => {
      if (picker.docUuids.has(uuid)) {
        await api.docProcess(uuid, templateId);
      } else {
        taskIds.push(await api.transcriptSummarize(uuid, templateId));
      }
    });
    if (failed > 0) {
      error = t("transcripts.batch.failed", {
        failed: String(failed),
        total: String(picker.uuids.length),
      });
    } else if (taskIds.length > 0) {
      const text =
        picker.uuids.length === 1
          ? t("transcripts.refine.queued")
          : t("transcripts.batch.refined", { n: String(picker.uuids.length) });
      notice = text;
      watchRefineTasks(taskIds, text);
    } else {
      // 文档来源走同步 docProcess，完成后结果已可见，不显示“已加入整理队列”
      notice = null;
    }
    touch("transcripts", "tasks");
    await refreshDomain("transcripts");
    syncHits();
  }

  /** 单篇「整理」按钮：先选模板再处理 */
  function refine(uuid: string, _source: string = "recording") {
    openRefinePicker([uuid]);
  }

  /** 单篇「润色」：先选润色模板再处理 */
  function polish(uuid: string) {
    polishPicker = { uuids: [uuid] };
  }

  async function runPolish(templateId: number | null) {
    const picker = polishPicker;
    if (!picker) return;
    polishPicker = null;
    error = null;
    notice = null;
    const taskIds: number[] = [];
    const failed = await runBatch(picker.uuids, async (uuid) => {
      taskIds.push(await api.transcriptPolish(uuid, templateId));
    });
    if (failed > 0) {
      error = t("transcripts.batch.failed", {
        failed: String(failed),
        total: String(picker.uuids.length),
      });
    } else {
      notice = t("transcripts.polish.queued");
      watchPolishTasks(taskIds);
    }
    touch("transcripts", "tasks");
    await refreshDomain("transcripts");
    syncHits();
  }

  /** 监听润色任务：全部离开活动状态后清掉「已加入润色队列」提示（内容无变化也不残留） */
  function watchPolishTasks(ids: number[]) {
    if (ids.length === 0) return;
    stopPolishWatch();
    const gen = polishWatchGen;
    stopPolishWatcher = watchTaskIds(ids, async (_tasks, allTerminal) => {
      if (gen !== polishWatchGen || !allTerminal) return;
      clearPolishWatcher();
      if (notice === t("transcripts.polish.queued")) notice = null;
      touch("transcripts", "tasks");
      await refreshDomain("transcripts");
      if (gen !== polishWatchGen) return;
      syncHits();
    });
  }

  function clearPolishWatcher() {
    stopPolishWatcher?.();
    stopPolishWatcher = null;
  }

  function stopPolishWatch() {
    polishWatchGen += 1;
    clearPolishWatcher();
  }

  /** 监听整理任务：进入终态后清掉「已加入整理队列」提示（不依赖下一次操作） */
  function watchRefineTasks(ids: number[], text: string) {
    if (ids.length === 0) return;
    stopRefineWatch();
    const gen = refineWatchGen;
    stopRefineWatcher = watchTaskIds(ids, async (_tasks, allTerminal) => {
      if (gen !== refineWatchGen || !allTerminal) return;
      clearRefineWatcher();
      if (notice === text) notice = null;
      touch("transcripts", "tasks");
      await refreshDomain("transcripts");
      if (gen !== refineWatchGen) return;
      syncHits();
    });
  }

  function clearRefineWatcher() {
    stopRefineWatcher?.();
    stopRefineWatcher = null;
  }

  function stopRefineWatch() {
    refineWatchGen += 1;
    clearRefineWatcher();
  }

  /** 批量整理：先选模板再批量处理 */
  function batchRefine() {
    openRefinePicker(selectedUuids());
  }

  /** 行内导出：按当前行选择的格式导出到数据目录 */
  async function exportOne(uuid: string) {
    exportingUuid = uuid;
    error = null;
    notice = null;    const format = formatOf(uuid);
    try {
      const r = await api.exportFile({
        transcript_uuid: uuid,
        format,
        // 空串 = 明确不用导出插件，走内置/pandoc 默认样式
        plugin_id: "",
        output_path: null,
      });
      // 导出成功但可能不可用的警告不能静默丢掉：行内提示带上内容，
      // 否则用户看到「已导出」却不知道 PDF 里的中文可能缺失（P2-13/P2-15）。
      notice =
        r.warnings.length > 0
          ? `${t("editor.exportedWithWarnings", { path: r.output_path })} ${r.warnings
              .map(noticeText)
              .join(" ")}`
          : t("editor.exportedTo", { path: r.output_path });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      exportingUuid = null;
    }
  }
</script>

<div class="page">
  <!-- 文稿库顶部：文档库（挂载文件夹 → 扫描 → txt/md 入库） -->
  {#if mode === "raw"}
    <LibraryOverviewBar
      folders={folderEntries}
      ignoredCount={ignoredEntries.length}
      loading={!docFoldersLoaded}
      onManage={openManager}
      onScanAll={scanAllDocs}
      onAdd={openManager}
    />

    {#if managerOpen}
      <FolderManagerModal
        libLabel={t("docs.title")}
        unitLabel={t("transcripts.source.document")}
        pathPlaceholder={t("docs.form.pathPlaceholder")}
        namePlaceholder={t("docs.form.namePlaceholder")}
        emptyText={t("docs.empty")}
        folders={folderEntries}
        ignored={ignoredEntries}
        scanningId={scanningFolderId}
        scanSummary={docScanSummaryText()}
        scanErrors={lastDocScan?.errors ?? []}
        onClose={closeManager}
        onScanAll={scanAllDocs}
        onScanFolder={scanDocFolder}
        onRemoveFolder={removeDocFolder}
        onAdd={addDocFolder}
        onPickFolder={pickDocFolderPath}
        onRestoreIgnored={restoreTranscript}
        onDeleteIgnored={(entry) => deleteIgnoredTranscript(entry.uuid)}
      />
    {/if}
  {/if}

  <div class="toolbar">
    <input
      class="search"
      placeholder={t("transcripts.search.placeholder", { hint: t("transcripts.search.cjkHint") })}
      bind:value={query}
      onkeydown={(e) => {
        // 输入法候选框里的回车只是「上屏」，不能当成提交搜索
        if (e.isComposing || e.keyCode === 229) return;
        if (e.key === "Enter") void doSearch();
      }}
    />
    <button class="small-btn" onclick={doSearch} disabled={searching}>
      {searching ? t("transcripts.search.inProgress") : t("transcripts.search.action")}
    </button>
    <div class="spacer"></div>
    {#if mode === "raw"}
      <button class="small-btn primary" onclick={createTranscript}>{t("transcripts.new.action")}</button>
    {/if}
    <button class="small-btn" onclick={() => (recycleOpen = true)}>
      {t("recycle.button")}
    </button>
    <button class="small-btn" onclick={refresh}>{t("transcripts.refresh.action")}</button>
  </div>

  {#if tagOptions.length > 0}
    <div class="tag-filter">
      <span class="filter-label">{t("transcripts.tag.filterLabel")}</span>
      <button
        class="chip-btn"
        class:active={activeTag === null}
        onclick={() => (activeTag = null)}
      >
        {t("transcripts.tag.all")}
      </button>
      {#each tagOptions as tag (tag)}
        <button
          class="chip-btn"
          class:active={activeTag === tag}
          onclick={() => (activeTag = activeTag === tag ? null : tag)}
        >
          {tag}
        </button>
      {/each}
    </div>
  {/if}

  {#if error}
    <div class="error">{error}</div>
  {/if}
  {#if notice}
    <div class="notice">{notice}</div>
  {/if}

  {#if hits.length > 0}
    <div class="panel">
      <h3>{t("transcripts.search.resultCount", { n: hits.length })}</h3>
      <div class="hit-list">
        {#each hits as h (h.transcript_uuid)}
          <button class="hit" onclick={() => onOpen(h.transcript_uuid)}>
            <div class="hit-title">{h.title}</div>
            <div class="hit-snippet">{h.snippet}</div>
            <div class="hit-time">{formatTime(h.updated_at)}</div>
          </button>
        {/each}
      </div>
    </div>
  {:else if searched}
    <div class="panel">
      <p class="empty">{t("transcripts.search.empty", { query: searchedQuery })}</p>
    </div>
  {/if}

  <div class="panel">
    <h3>
      {mode === "refined"
        ? t("transcripts.refined.count", { n: rows.length })
        : t("transcripts.list.count", { n: rows.length })}
    </h3>
    {#if mode === "refined"}
      <p class="hint">{t("transcripts.refined.hint")}</p>
    {/if}
    {#if !cacheHub.loaded["transcripts"]}
      <p class="empty">{t("common.loading")}</p>
    {:else if rows.length === 0}
      <p class="empty">
        {#if activeTag}
          {t("transcripts.tag.emptyFilter", { tag: activeTag })}
        {:else if mode === "refined"}
          {t("transcripts.empty.refined")}
        {:else}
          {t("transcripts.empty.hint", { action: t("transcripts.new.action") })}
        {/if}
      </p>
    {:else}
      <!-- 批量操作条：只在有选中时出现 -->
      {#if selectedCount > 0}
        <div class="batch-bar">
          <span class="batch-count">{t("transcripts.batch.count", { n: String(selectedCount) })}</span>
          {#if batchProgress}
            <span class="batch-progress">
              {t("transcripts.batch.progress", {
                done: String(batchProgress.done),
                total: String(batchProgress.total),
              })}
            </span>
          {:else}
            <button class="tiny-btn" onclick={batchRefine}>{t("transcripts.batch.refine")}</button>
            <button class="tiny-btn" onclick={batchTag}>{t("transcripts.batch.tag")}</button>
            <button class="tiny-btn" onclick={batchIgnore}>
              {t("library.batch.ignore")}
            </button>
            <button class="tiny-btn danger" onclick={batchDelete}>
              {t("transcripts.batch.delete")}
            </button>
          {/if}
          <div class="spacer"></div>
          <button class="tiny-btn" onclick={clearSelection} disabled={!!batchProgress}>
            {t("transcripts.batch.clear")}
          </button>
        </div>
      {/if}

      <div class="table-wrap">
      <table class="data-table">
        <thead>
          <tr>
            <th class="col-sel">
              <input
                type="checkbox"
                checked={allSelected}
                onchange={toggleSelectAll}
                aria-label={t("transcripts.batch.selectAll")}
              />
            </th>
            <th class="col-title">{t("transcripts.column.title")}</th>
            <th class="col-type">{t("transcripts.column.fileType")}</th>
            <th class="col-kind">{t("transcripts.column.source")}</th>
            <th class="col-state">{t("transcripts.column.status")}</th>
            <th class="col-num">{t("transcripts.column.chars")}</th>
            <th class="col-time">{t("transcripts.column.updated")}</th>
            <th class="col-act"></th>
          </tr>
        </thead>
        <tbody>
          {#each visibleRows as item (item.uuid)}
            <tr>
              <td class="col-sel">
                <input
                  type="checkbox"
                  checked={!!selected[item.uuid]}
                  onchange={() => toggleSelect(item.uuid)}
                  aria-label={t("transcripts.batch.selectOne", { title: item.title })}
                />
              </td>
              <td class="col-title">
                <button class="link" onclick={() => onOpen(item.uuid)}>{item.title}</button>
                {#if item.edited}
                  <span class="edited">{t("transcripts.badge.edited")}</span>
                {/if}
                {#if tagsOf(item.uuid).length > 0}
                  <span class="cell-tags">
                    {#each tagsOf(item.uuid) as tag (tag.id)}
                      <span class="cell-tag">
                        {tag.name}
                        <button
                          class="tag-x"
                          title={t("transcripts.tag.remove")}
                          onclick={() => detachTag(item.uuid, tag.id)}
                        >
                          ×
                        </button>
                      </span>
                    {/each}
                  </span>
                {/if}
              </td>
              <td class="col-type muted mono">{item.file_type || "—"}</td>
              <td
                class="col-kind muted"
                title={sourceWithEngineTooltip(
                  item.source === "document"
                    ? t("transcripts.source.document")
                    : item.recording_uuid
                      ? t("transcripts.source.recording")
                      : t("transcripts.source.blank"),
                  item.asr_engine,
                  item.asr_model,
                )}
              >
                {item.source === "document"
                  ? t("transcripts.source.document")
                  : item.recording_uuid
                    ? t("transcripts.source.recording")
                    : t("transcripts.source.blank")}
              </td>
              <td class="col-state">
                <div class="status-cell">
                  <span class="badge {statusBadgeClass(item)}">{statusLabel(item)}</span>
                  {#if mode === "raw" && !refineBusy(item)}
                    <button
                      class="tiny-btn"
                      class:primary={!item.has_polished}
                      disabled={!item.recording_uuid}
                      title={item.recording_uuid
                        ? t("transcripts.refineWithTemplate", { name: refineTemplateName(item) })
                        : t("transcripts.hint.needRecording")}
                      onclick={() => refine(item.uuid, item.source)}
                    >
                      {item.has_polished
                        ? t("transcripts.action.refineAgain")
                        : t("transcripts.action.refine")}
                    </button>
                  {/if}
                  {#if mode === "refined" && !refineBusy(item) && item.recording_uuid}
                    <button
                      class="tiny-btn"
                      title={t("transcripts.polish.templateLabel")}
                      onclick={() => polish(item.uuid)}
                    >
                      {t("transcripts.action.polish")}
                    </button>
                  {/if}
                </div>
              </td>
              <td class="col-num num">
                {(mode === "refined"
                  ? item.refined_char_count
                  : item.char_count
                ).toLocaleString()}
              </td>
              <td class="col-time muted">{formatTime(item.updated_at)}</td>
              <td class="col-act">
                <div class="row-actions">
                  <button class="tiny-btn" onclick={() => onOpen(item.uuid)}>
                    {t("transcripts.action.edit")}
                  </button>
                  <button
                    class="tiny-btn"
                    disabled={exportingUuid === item.uuid}
                    onclick={() => exportOne(item.uuid)}
                  >
                    {exportingUuid === item.uuid
                      ? t("transcripts.action.exporting")
                      : t("transcripts.action.export")}
                  </button>
                  <!-- 打标签 / 导出格式 / 删除 收进 ⋯：原先全铺在行里把操作列撑到 320px -->
                  <details class="row-menu">
                    <summary title={t("common.more")}>⋯</summary>
                    <div class="row-menu-pop">
                      <input
                        class="tag-input"
                        placeholder={t("transcripts.tag.placeholder")}
                        value={tagDrafts[item.uuid] ?? ""}
                        oninput={(e) => (tagDrafts[item.uuid] = e.currentTarget.value)}
                        onkeydown={(e) => {
                          // IME 上屏的回车不能当「挂标签」，否则会挂上拼音
                          if (e.isComposing || e.keyCode === 229) return;
                          if (e.key === "Enter") void attachTag(item.uuid);
                        }}
                      />
                      <button class="row-menu-item" onclick={() => attachTag(item.uuid)}>
                        {t("library.action.add")}
                      </button>
                      <div class="row-menu-sep"></div>
                      <select
                        class="fmt"
                        aria-label={t("transcripts.export.format")}
                        value={formatOf(item.uuid)}
                        onchange={(e) =>
                          (exportFormats[item.uuid] = (e.currentTarget as HTMLSelectElement).value)}
                      >
                        {#each formats as f (f)}
                          <option value={f}>{f.toUpperCase()}</option>
                        {/each}
                      </select>
                      <div class="row-menu-sep"></div>
                      <button class="row-menu-item" onclick={() => ignoreTranscript(item.uuid)}>
                        {t("library.action.remove")}
                      </button>
                      <div class="row-menu-sep"></div>
                      <button class="row-menu-item danger" onclick={() => remove(item.uuid)}>
                        {#if mode === "refined"}{t("transcripts.action.deleteMinutes")}{:else}{t("transcripts.action.delete")}{/if}…
                      </button>
                    </div>
                  </details>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      </div>
      {#if rows.length > visibleRows.length}
        <div class="load-more">
          <button class="small-btn" onclick={() => (visibleCount += PAGE_SIZE)}>
            {t("transcripts.list.loadMore", { n: rows.length - visibleRows.length })}
          </button>
        </div>
      {/if}
      {#if rows.length > PAGE_SIZE}
        <p class="page-info">
          {t("transcripts.list.pageInfo", {
            shown: visibleRows.length,
            total: rows.length,
          })}
        </p>
      {/if}
    {/if}
  </div>
</div>

{#if recycleOpen}
  <RecycleBinModal
    kind={mode === "refined" ? "minutes" : "transcript"}
    onClose={() => (recycleOpen = false)}
    onChanged={async () => {
      touch("transcripts", "tasks");
      await refreshDomain("transcripts");
      syncHits();
    }}
  />
{/if}

{#if refinePicker}
  <div
    class="picker-overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) refinePicker = null;
    }}
    onkeydown={(e) => {
      if (e.key === "Escape") refinePicker = null;
    }}
  >
    <div class="picker-panel" role="dialog" aria-modal="true" aria-label={t("prompt.templateLabel")}>
      <div class="picker-title">{t("prompt.templateLabel")}</div>
      <button
        class="picker-item"
        class:current={refinePicker.preselect === null}
        onclick={() => runRefine(null)}
      >
        <span class="picker-name">
          {t("prompt.templateDefault")}
          {#if defaultTemplate}
            · {t("prompt.defaultTemplateName", { name: defaultTemplate.name })}
          {/if}
        </span>
      </button>
      {#each summarizeTemplates as tpl (tpl.id)}
        <button
          class="picker-item"
          class:current={refinePicker.preselect === tpl.id}
          onclick={() => runRefine(tpl.id)}
        >
          <span class="picker-name">
            {tpl.name}
            {#if refinePicker.preselect === tpl.id}
              <span class="picker-tag">{t("prompt.lastUsed")}</span>
            {/if}
          </span>
          {#if tpl.description?.trim()}
            <span class="picker-desc">{tpl.description}</span>
          {/if}
        </button>
      {/each}
      <button class="tiny-btn picker-cancel" onclick={() => (refinePicker = null)}>
        {t("common.cancel")}
      </button>
    </div>
  </div>
{/if}

{#if polishPicker}
  <div
    class="picker-overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) polishPicker = null;
    }}
    onkeydown={(e) => {
      if (e.key === "Escape") polishPicker = null;
    }}
  >
    <div class="picker-panel" role="dialog" aria-modal="true" aria-label={t("transcripts.polish.templateLabel")}>
      <div class="picker-title">{t("transcripts.polish.templateLabel")}</div>
      <button class="picker-item" onclick={() => runPolish(null)}>
        <span class="picker-name">{t("prompt.templateDefault")}</span>
      </button>
      {#each polishTemplates as tpl (tpl.id)}
        <button class="picker-item" onclick={() => runPolish(tpl.id)}>
          <span class="picker-name">{tpl.name}</span>
          {#if tpl.description?.trim()}
            <span class="picker-desc">{tpl.description}</span>
          {/if}
        </button>
      {/each}
      <button class="tiny-btn picker-cancel" onclick={() => (polishPicker = null)}>
        {t("common.cancel")}
      </button>
    </div>
  </div>
{/if}

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .toolbar {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .spacer {
    flex: 1;
  }

  .search {
    flex: 1;
    max-width: 420px;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
  }

  /* ── 多选与批量操作 ── */

  .col-sel input {
    cursor: pointer;
    accent-color: var(--brand-accent);
    width: 14px;
    height: 14px;
    vertical-align: middle;
  }

  .batch-bar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--brand-accent);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--brand-accent) 8%, transparent);
    font-size: 12px;
  }

  .batch-count {
    font-weight: 600;
    color: var(--brand-accent);
  }

  .batch-progress {
    color: var(--fg-muted);
    font-variant-numeric: tabular-nums;
  }

  .panel {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4) var(--space-6);
  }

  .panel h3 {
    margin: 0 0 var(--space-3);
    font-size: 14px;
    font-weight: 600;
  }

  .empty {
    color: var(--fg-subtle);
    font-size: 13px;
    padding: var(--space-4) 0;
    margin: 0;
  }

  .hint {
    margin: 0 0 var(--space-3);
    font-size: 12px;
    color: var(--fg-subtle);
    line-height: 1.7;
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-left: 3px solid var(--brand-accent);
    border-radius: var(--radius-sm);
    color: var(--fg-muted);
    font-size: 12px;
    word-break: break-all;
  }

  .hit-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .hit {
    text-align: left;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    padding: var(--space-3);
    color: inherit;
  }

  .hit:hover {
    border-color: var(--brand-accent);
  }

  .hit-title {
    font-weight: 500;
    margin-bottom: var(--space-1);
  }

  .hit-snippet {
    font-size: 12px;
    color: var(--fg-muted);
    line-height: 1.7;
  }

  .hit-snippet :global(‹) {
    color: var(--brand-accent);
    font-weight: 600;
  }

  .hit-time {
    font-size: 11px;
    color: var(--fg-subtle);
    margin-top: var(--space-1);
  }

  /*
    表格基础样式、列宽（.data-table / .col-*）已收敛到 app.css，三库共用。
    页面里原来那套 table/th/td 规则会以更高特异性覆盖共用方案，故已删除。
  */

  .link {
    border: none;
    background: none;
    padding: 0;
    color: var(--brand-accent);
    font-size: 13px;
    text-align: left;
  }

  .link:hover {
    text-decoration: underline;
  }

  .edited {
    font-size: 10px;
    color: var(--success);
    margin-left: var(--space-2);
    padding: 0 4px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--success) 15%, transparent);
  }

  .muted {
    color: var(--fg-subtle);
    font-size: 12px;
  }

  /* 字数：右对齐等宽，方便纵向比较稿件大小 */
  .num {
    text-align: right;
    font-family: var(--font-mono, ui-monospace, monospace);
    font-size: 12px;
    color: var(--fg-muted);
    white-space: nowrap;
  }

  /* 状态列（.status-cell）用 app.css 里的共用定义：徽标在上、下一步按钮在下 */

  .badge {
    display: inline-block;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    background: var(--bg-hover);
    color: var(--fg-muted);
  }

  .badge.success {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }

  .badge.failed {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }

  .badge.running,
  .badge.pending {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }

  .badge.suspended {
    background: var(--bg-hover);
    color: var(--fg-subtle);
  }

  .fmt {
    padding: 2px var(--space-1);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    color: var(--fg-muted);
    font-size: 11px;
  }

  .tag-input {
    width: 80px;
    padding: 2px var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    font-size: 11px;
  }

  .tag-filter {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .filter-label {
    font-size: 12px;
    color: var(--fg-subtle);
    margin-right: 4px;
  }

  .tag-x {
    border: none;
    background: none;
    padding: 0 0 0 2px;
    color: var(--fg-subtle);
    font-size: 12px;
    line-height: 1;
  }

  .tag-x:hover {
    color: var(--danger);
  }

  .load-more {
    margin-top: var(--space-3);
    text-align: center;
  }

  .page-info {
    margin: var(--space-2) 0 0;
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .picker-overlay {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.42);
  }

  .picker-panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    width: min(420px, 90vw);
    max-height: 80vh;
    overflow-y: auto;
    padding: var(--space-4);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
  }

  .picker-title {
    font-size: 13px;
    font-weight: 600;
  }

  .picker-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
    text-align: left;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    cursor: pointer;
  }

  .picker-item:hover {
    border-color: var(--brand-accent);
  }

  .picker-item.current {
    border-color: var(--brand-accent);
  }

  .picker-tag {
    margin-left: var(--space-2);
    padding: 0 4px;
    border-radius: var(--radius-sm);
    background: var(--bg-hover);
    color: var(--fg-muted);
    font-size: 10px;
    font-weight: 400;
  }

  .picker-name {
    font-size: 12px;
    font-weight: 600;
  }

  .picker-desc {
    font-size: 11px;
    color: var(--fg-muted);
  }

  .picker-cancel {
    align-self: flex-end;
  }
</style>
