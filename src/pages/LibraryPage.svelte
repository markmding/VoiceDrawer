<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    formatDuration,
    formatTime,
    type IgnoredRecordingItem,
    type ProcessSummary,
    type PromptTemplate,
    type RecordingItem,
    type ScanSummary,
    type TranscriptSegment,
  } from "../lib/tauri";
  import {
    cacheHub,
    libraryCache,
    ensureFresh,
    refreshDomain,
    forceRefresh,
    touch,
  } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";
  import { sourceWithEngineTooltip } from "../lib/asr-engine";
  import { askConfirm, askText } from "../lib/dialog.svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import Player from "../lib/components/Player.svelte";
  import LibraryOverviewBar from "../lib/components/LibraryOverviewBar.svelte";
  import FolderManagerModal from "../lib/components/FolderManagerModal.svelte";
  import RecycleBinModal from "../lib/components/RecycleBinModal.svelte";
  import type { FolderEntry, IgnoredEntry } from "../lib/folder-types";
  import { filterRecordings, fileNameFromPath, NO_FORMAT } from "../lib/library-search";

  let { onNavigate }: { onNavigate: (page: string) => void } = $props();

  const libraries = $derived(libraryCache.libraries);
  const recordings = $derived(libraryCache.recordings);
  let lastScan = $state<ScanSummary | null>(null);
  /** 上一次「开始」的结果（扫描 + 入队） */
  let lastProcess = $state<ProcessSummary | null>(null);
  let processing = $state(false);
  /** 正在扫描的库 id（扫描可能是长操作，按钮要给出明确进行中状态） */
  let scanningId = $state<number | null>(null);
  let error = $state<string | null>(null);
  /** 非致命提示（如「记录已删、文件残留」） */
  let notice = $state<string | null>(null);
  /** 展开详情的录音 uuid */
  let expanded = $state<string | null>(null);
  /** 录音库转写/重新转写时的模板选择：ASR 完成后的自动整理沿用它 */
  let summarizeTemplates = $state<PromptTemplate[]>([]);
  let transcribeTemplates = $state<PromptTemplate[]>([]);
  let transcribePicker = $state<{ uuids: string[] } | null>(null);
  let recycleOpen = $state(false);
  let pickAsrTemplateId = $state<number | null>(null);
  let pickSummarizeTemplateId = $state<number | null>(null);
  /** 展开行对应的段落（有转写稿才有，用于逐句跳转） */
  let detailSegments = $state<TranscriptSegment[]>([]);
  /** 每行独立的标签输入草稿 */
  let tagDrafts = $state<Record<string, string>>({});
  /** 当前选中的标签筛选（空串 = 全部） */
  let activeTag = $state("");
  /** 名称检索（标题或文件名） */
  let searchQuery = $state("");
  /** 格式筛选（空串 = 全部；NO_FORMAT = 无扩展名） */
  let formatFilter = $state("");
  /** 录入日期范围（YYYY-MM-DD，空串 = 不限） */
  let dateFrom = $state("");
  let dateTo = $state("");
  /** 渲染分页：首屏只画 100 行 */
  const PAGE_SIZE = 100;
  let visibleCount = $state(PAGE_SIZE);
  /** 正在手动重试归档的录音 uuid */
  let archiveBusy = $state<string | null>(null);

  // ── 预览 / 移除 / 删除 / 文件夹管理 ──

  /** 正在「预览播放」的录音 uuid（非 null 时该行展开播放器并自动播放） */
  let previewUuid = $state<string | null>(null);
  /** 「文件夹管理」模态是否打开（模态里含「忽略清单」tab） */
  let managerOpen = $state(false);
  /** 被移除的录音列表（跨所有录音库合并） */
  let ignoredItems = $state<IgnoredRecordingItem[]>([]);
  /** 「标签」面板对应的录音 uuid（null = 关闭） */
  let tagPanelUuid = $state<string | null>(null);

  function openTagPanel(uuid: string) {
    error = null;
    tagPanelUuid = uuid;
  }

  function closeTagPanel() {
    tagPanelUuid = null;
  }

  function tagsOf(uuid: string) {
    return libraryCache.tags[uuid] ?? [];
  }

  /** 已出现的标签（供筛选条使用） */
  const tagOptions = $derived(
    [...new Set(recordings.flatMap((r) => tagsOf(r.uuid).map((x) => x.name)))].sort((a, b) =>
      a.localeCompare(b),
    ),
  );

  /** 当前列表里出现过的格式（供格式筛选下拉使用） */
  const formatOptions = $derived(
    [...new Set(recordings.map((r) => r.file_type || NO_FORMAT))].sort((a, b) => {
      if (a === NO_FORMAT) return 1;
      if (b === NO_FORMAT) return -1;
      return a.localeCompare(b);
    }),
  );

  const filteredRecordings = $derived(
    filterRecordings(
      recordings,
      { query: searchQuery, format: formatFilter, fromDate: dateFrom, toDate: dateTo, tag: activeTag },
      tagsOf,
    ),
  );

  const hasFilters = $derived(
    searchQuery.trim() !== "" ||
      formatFilter !== "" ||
      dateFrom !== "" ||
      dateTo !== "" ||
      activeTag !== "",
  );

  function clearFilters() {
    searchQuery = "";
    formatFilter = "";
    dateFrom = "";
    dateTo = "";
    activeTag = "";
  }

  const visibleRecordings = $derived(filteredRecordings.slice(0, visibleCount));

  /** 概览条 / 管理模态用的文件夹视图模型（录音库 → 通用形状） */
  const folderEntries = $derived<FolderEntry[]>(
    libraries.map((l) => ({
      id: l.id,
      name: l.name,
      path: l.path,
      lastScanAt: l.last_scan_at,
      status: !l.enabled ? "off" : l.last_error ? "error" : "ok",
      count: l.recording_count,
    })),
  );

  /** 忽略清单视图模型 */
  const ignoredEntries = $derived<IgnoredEntry[]>(
    ignoredItems.map((it) => ({
      uuid: it.uuid,
      title: it.title || fileName(it.raw_file_path),
      path: it.raw_file_path,
      kindLabel: t("transcripts.source.recording"),
      fileExists: it.file_exists,
      reason: it.error_msg ?? null,
    })),
  );

  $effect(() => {
    searchQuery;
    formatFilter;
    dateFrom;
    dateTo;
    activeTag;
    visibleCount = PAGE_SIZE;
  });

  /** 转写任务池是否还有排队/执行中的任务 —— 决定顶部按钮显示「开始」还是「停止」 */
  const asrActive = $derived(
    recordings.some((r) => r.asr_status === "pending" || r.asr_status === "running"),
  );

  /** 任务状态 → i18n key（转写小字用） */
  const TASK_STATUS_KEY: Record<string, string> = {
    pending: "tasks.status.pending",
    running: "tasks.status.running",
    suspended: "tasks.status.suspended",
    success: "tasks.status.success",
    failed: "tasks.status.failed",
    cancelled: "tasks.status.cancelled",
  };

  function taskStatusLabel(status: string | null): string {
    if (!status) return t("library.stage.none");
    const key = TASK_STATUS_KEY[status];
    return key ? t(key) : status;
  }

  /** 转写任务是否还在队列里 / 正在跑 / 被暂停 */
  function asrBusy(r: RecordingItem): boolean {
    return (
      r.asr_status === "pending" ||
      r.asr_status === "running" ||
      r.asr_status === "suspended"
    );
  }

  /**
   * 录音库的状态只服务「下一步」：还没转写就提示可以转写，
   * 转完了就提示可以重转。整理状态属于原稿库，这里不再重复。
   */
  function recordingStatusLabel(r: RecordingItem): string {
    if (r.status === "missing") return t("library.status.missing");
    if (asrBusy(r)) return taskStatusLabel(r.asr_status);
    if (r.asr_status === "failed") return t("library.status.failed");
    if (r.has_transcript) return t("library.status.transcribed");
    return t("library.status.untranscribed");
  }

  function recordingBadgeClass(r: RecordingItem): string {
    if (r.status === "missing") return "missing";
    if (asrBusy(r)) return "processing";
    if (r.asr_status === "failed") return "failed";
    if (r.has_transcript) return "success";
    return "off";
  }

  /**
   * 取路径里的文件名（同时兼容 Windows 反斜杠与 POSIX 斜杠）。
   *
   * 扫描进来的外部录音在转写出标题之前没有名字，只有这一串路径能用来对照，
   * 所以必须显示出来 —— 否则一整列「待处理」根本分不清是哪一段录音。
   */
  const fileName = fileNameFromPath;

  onMount(async () => {
    await ensureFresh("recordings");
    try {
      [summarizeTemplates, transcribeTemplates] = await Promise.all([
        api.llmTemplateList("summarize"),
        api.llmTemplateList("transcribe"),
      ]);
    } catch {
      summarizeTemplates = [];
      transcribeTemplates = [];
    }
  });

  /** 其他页面 / 任务终态 touch("recordings") 后，本页自动刷新 */
  $effect(() => {
    if (cacheHub.dirty["recordings"]) void ensureFresh("recordings");
  });

  async function refresh() {
    await forceRefresh("recordings");
    error = libraryCache.error;
  }

  /** 供「文件夹管理」模态调用：路径与名称由模态表单传入 */
  async function addLibrary(path: string, name: string) {
    if (!path.trim()) return;
    error = null;
    try {
      await api.libraryAdd(name.trim() || path.trim(), path.trim());
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 归档失败后手动重试：整理结果没变，只重跑文件归档 */
  async function retryArchive(uuid: string) {
    if (archiveBusy) return;
    archiveBusy = uuid;
    error = null;
    try {
      await api.recordingArchive(uuid);
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      archiveBusy = null;
    }
  }

  async function scan(id: number) {
    if (scanningId !== null) return;
    scanningId = id;
    error = null;
    lastScan = null; // 旧结果先清掉：失败的这一轮不该继续显示上次「新增 3」
    try {
      lastScan = await api.libraryScan(id);
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      scanningId = null;
    }
  }

  /** 上一次扫描结果拼成的文字（「文件夹管理」模态里展示） */
  function scanSummaryText(): string | null {
    if (!lastScan) return null;
    let text = t("library.scan.summary", {
      added: lastScan.added,
      changed: lastScan.changed,
      skipped: lastScan.skipped,
      missing: lastScan.missing,
      errors: lastScan.errors.length,
    });
    // 跳过的符号链接与逐条错误原先在面板里单独成块，搬迁时不能丢
    if (lastScan.skipped_links > 0) {
      text += ` ${t("library.scan.skippedLinks", { n: lastScan.skipped_links })}`;
    }
    if (lastScan.errors.length > 0) {
      text += ` ${lastScan.errors.slice(0, 3).join("；")}`;
    }
    // 非致命警告（如未安装 ffmpeg）单独提示
    if (lastScan.warnings.length > 0) {
      text += ` ${lastScan.warnings.join("；")}`;
    }
    return text;
  }

  /** 扫描全部已挂载的录音库（逐个串行，避免同时读盘） */
  async function scanAll() {
    if (scanningId !== null) return;
    for (const lib of libraries) {
      if (!lib.enabled) continue;
      await scan(lib.id);
    }
  }

  /**
   * 开始：扫描全部已启用目录，把还没转写的录音排进转写任务池，
   * 并恢复上次「停止」时挂起的任务。
   */
  async function processAll() {
    if (processing) return;
    processing = true;
    error = null;
    lastScan = null;
    try {
      lastProcess = await api.recordingsProcess();
      touch("recordings", "tasks", "transcripts");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      processing = false;
    }
  }

  /** 停止：暂停所有排队中的转写任务（正在跑的那条会跑完） */
  async function stopAll() {
    if (processing) return;
    processing = true;
    error = null;
    try {
      await api.recordingsStop();
      touch("recordings", "tasks");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      processing = false;
    }
  }

  async function remove(id: number) {
    error = null;
    try {
      await api.libraryRemove(id);
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 原生目录选择：手动敲绝对路径太容易出错。返回所选路径，由调用方填回自己的表单。 */
  async function pickFolderPath(): Promise<string | null> {
    error = null;
    try {
      const dir = await open({ directory: true, multiple: false });
      return typeof dir === "string" ? dir : null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return null;
    }
  }

  /** 转写 / 重新转写（录音库只负责转写，整理归原稿库） */
  // ── 多选与批量操作 ─────────────────────────────────────────
  //
  // 用「uuid → true」的普通对象而不是 Set：`$state` 对普通对象做细粒度代理，
  // 增删键都能触发更新；Set 需要 `SvelteSet` 才同样响应式。
  let selected = $state<Record<string, true>>({});
  const selectedCount = $derived(Object.keys(selected).length);
  const allSelected = $derived(
    visibleRecordings.length > 0 && visibleRecordings.every((r) => selected[r.uuid]),
  );
  /** 批量操作进行中的进度（null 表示空闲） */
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
    for (const r of visibleRecordings) next[r.uuid] = true;
    selected = next;
  }

  function clearSelection() {
    selected = {};
  }

  // 任一筛选条件变化（含清空筛选）后清空多选：旧选中项可能已被筛掉、不在
  // 当前列表里，批量删除/忽略/转写若还带着它们会作用到用户看不到的记录。
  $effect(() => {
    searchQuery;
    formatFilter;
    dateFrom;
    dateTo;
    activeTag;
    clearSelection();
  });

  /** 选中的 uuid 列表（批量操作按它遍历） */
  function selectedUuids(): string[] {
    return Object.keys(selected);
  }

  /**
   * 通用批量执行器：逐条调用单条接口，失败不中断，返回失败条数。
   *
   * 不做成一个后端批量命令是有意的：单条接口已经处理好解密、归档、忽略清单
   * 等副作用，批量命令要么复制一遍这些逻辑，要么变成重入调用；这里串行
   * 循环更慢但行为与「一条一条点」完全一致，失败也不会让整批停在半路。
   *
   * 成功文案由调用方给（各场景措辞不同）—— 所以这里不接收 key 参数，
   * i18n 校验脚本只认 `t("字面量")`，动态拼 key 会被判成孤儿。
   */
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
    const ok = await askConfirm(t("library.batch.confirmDelete", { n: String(uuids.length) }), {
      danger: true,
    });
    if (!ok) return;
    const failed = await runBatch(uuids, (uuid) => api.recordingDelete(uuid, true));
    if (failed > 0) error = t("library.batch.failed", { failed: String(failed), total: String(uuids.length) });
    else notice = t("library.batch.done", { n: String(uuids.length) });
    touch("recordings", "tasks", "transcripts");
    await refreshDomain("recordings");
  }

  async function batchIgnore() {
    const uuids = selectedUuids();
    if (uuids.length === 0) return;
    const ok = await askConfirm(t("library.batch.confirmIgnore", { n: String(uuids.length) }));
    if (!ok) return;
    const failed = await runBatch(uuids, (uuid) => api.recordingIgnore(uuid, true));
    if (failed > 0) error = t("library.batch.failed", { failed: String(failed), total: String(uuids.length) });
    else notice = t("library.batch.done", { n: String(uuids.length) });
    previewUuid = null;
    expanded = null;
    touch("recordings");
    await refreshDomain("recordings");
  }

  /**
   * 打开转写模板选择器（单条/批量共用）：选中后带 template_id 转写，
   * ASR 完成后自动整理用它；不做自动整理时选择也保存在录音上，之后手动整理沿用。
   */
  function openTranscribePicker(uuids: string[]) {
    if (uuids.length === 0) return;
    pickAsrTemplateId = null;
    pickSummarizeTemplateId = null;
    transcribePicker = { uuids: [...uuids] };
  }

  async function runTranscribe() {
    const picker = transcribePicker;
    if (!picker) return;
    const summarizeTemplateId = pickSummarizeTemplateId;
    const asrTemplateId = pickAsrTemplateId;
    transcribePicker = null;
    error = null;
    notice = null;
    const failed = await runBatch(picker.uuids, (uuid) =>
      api.recordingReprocess(uuid, summarizeTemplateId, asrTemplateId),
    );
    if (failed > 0)
      error = t("library.batch.failed", {
        failed: String(failed),
        total: String(picker.uuids.length),
      });
    else notice = t("library.batch.queued", { n: String(picker.uuids.length) });
    touch("recordings", "tasks", "transcripts");
    await refreshDomain("recordings");
  }

  function batchTranscribe() {
    openTranscribePicker(selectedUuids());
  }

  async function batchTag() {
    const uuids = selectedUuids();
    if (uuids.length === 0) return;
    const name = await askText({
      title: t("library.batch.tagPrompt", { n: String(uuids.length) }),
      value: "",
    });
    const tag = (name ?? "").trim();
    if (!tag) return;
    const failed = await runBatch(uuids, (uuid) => api.tagAttach("recording", uuid, tag));
    if (failed > 0) error = t("library.batch.failed", { failed: String(failed), total: String(uuids.length) });
    else notice = t("library.batch.done", { n: String(uuids.length) });
    touch("recordings");
    await refreshDomain("recordings");
  }

  function transcribe(uuid: string) {
    openTranscribePicker([uuid]);
  }

  /** 打开所在文件夹：失败必须落在界面上，不能只让 Promise 静默 reject */
  async function openFolder(uuid: string) {
    error = null;
    try {
      await api.recordingOpenFolder(uuid);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function openArchive(uuid: string) {
    error = null;
    try {
      await api.recordingOpenArchive(uuid);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * 删除确认文案：删库 vs 删库 + 删盘，用户要看到不同的后果说明。
   * 写成映射表而不是内联三元表达式 —— i18n 检查脚本按 `key: "文案"` 识别动态 key。
   */
  const DELETE_CONFIRM_KEY = {
    record: "library.delete.confirm",
    file: "library.delete.confirmFile",
  };

  async function removeRecording(uuid: string, deleteFile: boolean) {
    error = null;
    notice = null;
    const ok = await askConfirm(
      t(deleteFile ? DELETE_CONFIRM_KEY.file : DELETE_CONFIRM_KEY.record),
      { danger: true },
    );
    if (!ok) return;
    try {
      const warnings = await api.recordingDelete(uuid, deleteFile);
      touch("recordings", "tasks", "transcripts");
      if (warnings.length > 0) notice = t("library.delete.partial", { n: warnings.length });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      // 无论成败都从磁盘重读：后端可能已删库只是文件删除失败
      await refreshDomain("recordings");
    }
  }

  /**
   * 预览播放：点开即播，再点停止。
   *
   * 复用展开行里的 [`Player`]（波形 + 逐句跳转都在里面），只是多传
   * `autoplay`。停止 = 收起（卸载播放器会 pause）。
   */
  async function togglePreview(r: RecordingItem) {
    if (previewUuid === r.uuid) {
      previewUuid = null;
      expanded = null;
      detailSegments = [];
      return;
    }
    previewUuid = r.uuid;
    // 复用展开逻辑取段落（有转写稿才能逐句跳转，没有也不影响播放）
    if (expanded !== r.uuid) await toggleExpanded(r);
  }

  /** 移除：软隐藏，不删磁盘文件，进「忽略文件清单」 */
  async function ignoreRecording(uuid: string) {
    error = null;
    notice = null;
    try {
      await api.recordingIgnore(uuid, true);
      if (previewUuid === uuid) {
        previewUuid = null;
        expanded = null;
      }
      touch("recordings");
      await refreshDomain("recordings");
      notice = t("library.ignore.moved");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 把所有录音库的忽略清单合并成一份（模态的「忽略清单」tab 跨库展示） */
  async function loadIgnored() {
    try {
      const lists = await Promise.all(libraries.map((l) => api.libraryIgnoredList(l.id)));
      ignoredItems = lists.flat();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 打开「文件夹管理」模态 */
  async function openManager() {
    error = null;
    managerOpen = true;
    ignoredItems = [];
    await loadIgnored();
  }

  function closeManager() {
    managerOpen = false;
    ignoredItems = [];
  }

  /** 恢复：取消忽略，重新出现在录音文件列表 */
  async function restoreIgnored(uuid: string) {
    error = null;
    try {
      await api.recordingIgnore(uuid, false);
      touch("recordings");
      await refreshDomain("recordings");
      await loadIgnored();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 从清单里彻底删除（删库 + 删磁盘文件），不可恢复 */
  async function deleteIgnored(uuid: string) {
    error = null;
    notice = null;
    // 确认框由 FolderManagerModal 统一弹出（folder.deleteConfirm）
    try {
      const warnings = await api.recordingDelete(uuid, true);
      touch("recordings", "tasks", "transcripts");
      if (warnings.length > 0) notice = t("library.delete.partial", { n: warnings.length });
      await refreshDomain("recordings");
      await loadIgnored();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 给录音挂标签（与文稿共用 tag 表，只是 target_type 不同） */
  async function attachTag(uuid: string) {
    const name = (tagDrafts[uuid] ?? "").trim();
    if (!name) return;
    error = null;
    try {
      await api.tagAttach("recording", uuid, name);
      tagDrafts[uuid] = "";
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function detachTag(uuid: string, tagId: number) {
    error = null;
    try {
      await api.tagDetach("recording", uuid, tagId);
      touch("recordings");
      await refreshDomain("recordings");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * 展开 / 收起播放器。
   *
   * 段落是增强信息：取不到（没有转写稿、刚删过）时播放器仍可用，
   * 只是不显示逐句时间轴，所以这里不让它冒泡成整页错误。
   */
  async function toggleExpanded(r: RecordingItem) {
    if (expanded === r.uuid) {
      expanded = null;
      detailSegments = [];
      // 点标题收起时同时结束「预览」状态，否则按钮还停在「停止」
      if (previewUuid === r.uuid) previewUuid = null;
      return;
    }
    expanded = r.uuid;
    // 切到另一行：上一行的预览状态作废
    if (previewUuid && previewUuid !== r.uuid) previewUuid = null;
    detailSegments = [];
    if (!r.transcript_uuid) return;
    try {
      const detail = await api.transcriptGet(r.transcript_uuid);
      if (expanded === r.uuid) detailSegments = detail.segments;
    } catch {
      // 段落加载失败不影响播放与波形
    }
  }
</script>

<div class="library-page">
  <LibraryOverviewBar
    folders={folderEntries}
    ignoredCount={ignoredItems.length}
    loading={!cacheHub.loaded["recordings"]}
    onManage={openManager}
    onScanAll={scanAll}
    onAdd={openManager}
  />

  {#if managerOpen}
    <FolderManagerModal
      libLabel={t("library.section.libraries")}
      unitLabel={t("transcripts.source.recording")}
      pathPlaceholder={t("library.form.pathPlaceholder")}
      namePlaceholder={t("library.form.namePlaceholder")}
      emptyText={t("library.empty.libraries", { action: t("library.action.addFolder") })}
      folders={folderEntries}
      ignored={ignoredEntries}
      {scanningId}
      scanSummary={scanSummaryText()}
      onClose={closeManager}
      onScanAll={scanAll}
      onScanFolder={scan}
      onRemoveFolder={remove}
      onAdd={addLibrary}
      onPickFolder={pickFolderPath}
      onRestoreIgnored={restoreIgnored}
      onDeleteIgnored={(entry) => deleteIgnored(entry.uuid)}
    />
  {/if}

  <div class="panel">
    <div class="panel-head">
      <h3>{t("library.section.recordings", { n: recordings.length })}</h3>
      <div class="head-actions">
        <button class="small-btn recorder-btn" onclick={() => onNavigate("home")}>
          {t("nav.record")}
        </button>
        {#if asrActive}
          <button class="small-btn danger" onclick={stopAll} disabled={processing}>
            {t("library.action.stop")}
          </button>
        {:else}
          <button class="small-btn primary" onclick={processAll} disabled={processing}>
            {t("library.action.start")}
          </button>
        {/if}
        <button class="small-btn" onclick={() => (recycleOpen = true)}>
          {t("recycle.button")}
        </button>
        <button class="small-btn" onclick={refresh}>{t("common.refresh")}</button>
      </div>
    </div>

    {#if error}
      <div class="error">{error}</div>
    {/if}

    {#if notice}
      <div class="notice">{notice}</div>
    {/if}

    {#if lastProcess}
      <div class="scan-summary">
        {#if lastProcess.enqueued === 0 && lastProcess.already_queued === 0}
          {t("library.process.nothing")}
        {:else}
          {t("library.process.summary", {
            added: lastProcess.added,
            transcribe: lastProcess.enqueued,
            already: lastProcess.already_queued,
            errors: lastProcess.errors.length,
          })}
        {/if}
        {#if lastProcess.errors.length > 0}
          <ul>
            {#each lastProcess.errors.slice(0, 5) as e (e)}
              <li>{e}</li>
            {/each}
          </ul>
        {/if}
      </div>
    {/if}

    {#if recordings.length > 0}
      <div class="filter-bar">
        <input
          class="search-input"
          type="search"
          placeholder={t("library.search.placeholder")}
          aria-label={t("library.search.placeholder")}
          bind:value={searchQuery}
        />
        <label class="filter-field">
          <span>{t("library.search.format")}</span>
          <select bind:value={formatFilter}>
            <option value="">{t("library.search.formatAll")}</option>
            {#each formatOptions as format (format)}
              <option value={format}>{format === NO_FORMAT ? "—" : format}</option>
            {/each}
          </select>
        </label>
        <label class="filter-field filter-time">
          <span>{t("library.search.time")}</span>
          <input type="date" aria-label={t("library.search.from")} bind:value={dateFrom} />
          <span aria-hidden="true">–</span>
          <input type="date" aria-label={t("library.search.to")} bind:value={dateTo} />
        </label>
        <label class="filter-field">
          <span>{t("library.tag.filterLabel")}</span>
          <select bind:value={activeTag}>
            <option value="">{t("library.tag.all")}</option>
            {#each tagOptions as tag (tag)}
              <option value={tag}>{tag}</option>
            {/each}
          </select>
        </label>
        {#if hasFilters}
          <button class="small-btn" onclick={clearFilters}>{t("library.search.clear")}</button>
        {/if}
      </div>
    {/if}

    {#if !cacheHub.loaded["recordings"]}
      <p class="empty">{t("common.loading")}</p>
    {:else if recordings.length === 0}
      <p class="empty">{t("library.empty.recordings")}</p>
    {:else if hasFilters && filteredRecordings.length === 0}
      <p class="empty">{t("library.search.empty")}</p>
    {:else}
      {#if hasFilters}
        <p class="filter-count">
          {t("library.search.resultCount", {
            n: filteredRecordings.length,
            total: recordings.length,
          })}
        </p>
      {/if}
      <!-- 批量操作条：只在有选中时出现，避免常态占位 -->
      {#if selectedCount > 0}
        <div class="batch-bar">
          <span class="batch-count">{t("library.batch.count", { n: String(selectedCount) })}</span>
          {#if batchProgress}
            <span class="batch-progress">
              {t("library.batch.progress", {
                done: String(batchProgress.done),
                total: String(batchProgress.total),
              })}
            </span>
          {:else}
            <button class="tiny-btn" onclick={batchTranscribe}>
              {t("library.batch.transcribe")}
            </button>
            <button class="tiny-btn" onclick={batchTag}>{t("library.batch.tag")}</button>
            <button class="tiny-btn" onclick={batchIgnore}>{t("library.batch.ignore")}</button>
            <button class="tiny-btn danger" onclick={batchDelete}>
              {t("library.batch.delete")}
            </button>
          {/if}
          <div class="spacer"></div>
          <button class="tiny-btn" onclick={clearSelection} disabled={!!batchProgress}>
            {t("library.batch.clear")}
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
                aria-label={t("library.batch.selectAll")}
              />
            </th>
            <th class="col-title">{t("library.column.title")}</th>
            <th class="col-type">{t("library.column.fileType")}</th>
            <th class="col-kind">{t("transcripts.column.source")}</th>
            <th class="col-state">{t("library.column.status")}</th>
            <th class="col-num">{t("library.column.duration")}</th>
            <th class="col-time">{t("library.column.created")}</th>
            <th class="col-act"></th>
          </tr>
        </thead>
        <tbody>
          {#each visibleRecordings as r (r.uuid)}
            <tr class:expanded-row={expanded === r.uuid}>
              <td class="col-sel">
                <input
                  type="checkbox"
                  checked={!!selected[r.uuid]}
                  onchange={() => toggleSelect(r.uuid)}
                  aria-label={t("library.batch.selectOne", { title: r.title || fileName(r.raw_file_path) })}
                />
              </td>
              <td class="col-title">
                <button class="link" onclick={() => toggleExpanded(r)}>
                  {#if r.title}
                    {r.title}
                  {:else}
                    {fileName(r.raw_file_path)}
                  {/if}
                </button>
                <!-- 标签紧跟在标题后面（带框小字）；增删统一到「标签」面板里做 -->
                {#if tagsOf(r.uuid).length > 0}
                  <span class="cell-tags">
                    {#each tagsOf(r.uuid) as tag (tag.id)}
                      <span class="cell-tag">{tag.name}</span>
                    {/each}
                  </span>
                {/if}
                {#if r.title}
                  <div class="cell-sub" title={r.raw_file_path}>{fileName(r.raw_file_path)}</div>
                {:else if r.topic}
                  <div class="cell-sub">{r.topic}</div>
                {/if}
              </td>
              <td class="col-type muted mono">{r.file_type || "—"}</td>
              <td
                class="col-kind"
                title={sourceWithEngineTooltip(
                  r.source_type === "internal"
                    ? t("library.source.internal")
                    : t("library.source.external"),
                  r.asr_engine,
                  r.asr_model,
                )}
              >
                {r.source_type === "internal"
                  ? t("library.source.internal")
                  : t("library.source.external")}
              </td>
              <td class="col-state">
                <div class="status-cell">
                  <span class="badge {recordingBadgeClass(r)}">{recordingStatusLabel(r)}</span>
                  <button
                    class="tiny-btn"
                    class:primary={!r.has_transcript}
                    disabled={r.asr_status === "running" || r.status === "missing"}
                    title={r.status === "missing"
                      ? t("library.hint.fileMissing")
                      : r.asr_status === "running"
                        ? t("library.action.transcribing")
                        : ""}
                    onclick={() => transcribe(r.uuid)}
                  >
                    {r.has_transcript
                      ? t("library.action.retranscribe")
                      : t("library.action.transcribe")}
                  </button>
                </div>
                {#if r.error_msg}
                  <div class="sub err-text" title={r.error_msg}>{r.error_msg.slice(0, 40)}</div>
                {/if}
              </td>
              <td class="col-num mono">{formatDuration(r.duration)}</td>
              <td class="col-time muted mono">{formatTime(r.created_at)}</td>
              <td class="col-act">
                <div class="row-actions">
                  <button
                    class="tiny-btn"
                    class:primary={previewUuid === r.uuid}
                    disabled={r.status === "missing"}
                    title={r.status === "missing"
                      ? t("library.hint.fileMissing")
                      : t("library.preview.hint")}
                    onclick={() => togglePreview(r)}
                  >
                    {previewUuid === r.uuid
                      ? t("library.preview.stop")
                      : t("library.preview.play")}
                  </button>
                  <button
                    class="tiny-btn"
                    title={t("library.tag.manage")}
                    onclick={() => openTagPanel(r.uuid)}
                  >
                    {t("library.tag.button")}
                  </button>
                  <!-- 移除与删除是破坏性操作，收进 ⋯ 菜单，避免和常用操作并排误点 -->
                  <details class="row-menu">
                    <summary title={t("common.more")}>⋯</summary>
                    <div class="row-menu-pop">
                      <button class="row-menu-item" onclick={() => openFolder(r.uuid)}>
                        {t("library.action.openFolder")}
                      </button>
                      <button
                        class="row-menu-item"
                        title={t("library.ignore.hint")}
                        onclick={() => ignoreRecording(r.uuid)}
                      >
                        {t("library.action.remove")}
                      </button>
                      <div class="row-menu-sep"></div>
                      <button
                        class="row-menu-item danger"
                        onclick={() => removeRecording(r.uuid, true)}
                      >
                        {t("common.delete")}…
                      </button>
                    </div>
                  </details>
                </div>
              </td>
            </tr>
            {#if expanded === r.uuid}
              <tr class="detail-row">
                <td colspan="8">
                  <Player
                    recordingUuid={r.uuid}
                    audioPath={r.raw_file_path}
                    segments={detailSegments}
                    autoplay={previewUuid === r.uuid}
                  />
                  {#if r.archive_file_path || r.archive_error}
                    <div class="archive-info">
                      {#if r.archive_file_path}
                        <span class="sub mono" title={r.archive_file_path}>
                          {t("library.archive.path")}: {fileName(r.archive_file_path)}
                        </span>
                        <button
                          class="tiny-btn"
                          onclick={() => openArchive(r.uuid)}
                        >
                          {t("library.action.openArchive")}
                        </button>
                      {/if}
                      {#if r.archive_error}
                        <span class="sub err-text" title={r.archive_error}>
                          {t("library.archive.failed")}: {r.archive_error}
                        </span>
                        <button
                          class="tiny-btn"
                          disabled={archiveBusy === r.uuid}
                          onclick={() => retryArchive(r.uuid)}
                        >
                          {archiveBusy === r.uuid
                            ? t("library.archive.retrying")
                            : t("library.action.retryArchive")}
                        </button>
                      {/if}
                    </div>
                  {/if}
                  <div class="detail-actions">
                    <button class="tiny-btn" onclick={() => openFolder(r.uuid)}>
                      {t("library.action.openFolder")}
                    </button>
                    <button class="tiny-btn" onclick={() => (expanded = null)}
                      >{t("library.action.collapse")}</button
                    >
                    <!--
                      删除在行内 ⋯ 菜单里；这里保留「移除」：展开后用户视线就在内容上，
                      顺手隐藏更自然。
                    -->
                    <button
                      class="tiny-btn"
                      onclick={() => ignoreRecording(r.uuid)}
                    >
                      {t("library.action.remove")}
                    </button>
                  </div>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
      </div>
      {#if filteredRecordings.length > visibleRecordings.length}
        <div class="load-more">
          <button class="small-btn" onclick={() => (visibleCount += PAGE_SIZE)}>
            {t("library.list.loadMore", {
              n: filteredRecordings.length - visibleRecordings.length,
            })}
          </button>
        </div>
      {/if}
      {#if filteredRecordings.length > PAGE_SIZE}
        <p class="page-info">
          {t("library.list.pageInfo", {
            shown: visibleRecordings.length,
            total: filteredRecordings.length,
          })}
        </p>
      {/if}
    {/if}
  </div>

  <!--
    忽略文件清单已并入「文件夹管理」模态的第二个 tab（FolderManagerModal）。
  -->

  <!--
    标签面板：行内不再塞输入框 —— 那会把操作列挤扁。
    列表里的 chips 只读展示，增删都在这个面板里做。
  -->
  {#if tagPanelUuid !== null}
    {@const tagUuid = tagPanelUuid}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="modal-backdrop" role="presentation" onclick={closeTagPanel}>
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <div
        class="modal modal-sm"
        role="dialog"
        aria-modal="true"
        aria-label={t("library.tag.panelTitle")}
        tabindex="-1"
        onclick={(e) => e.stopPropagation()}
        onkeydown={(e) => {
          if (e.key === "Escape") closeTagPanel();
        }}
      >
        <div class="modal-head">
          <h3>{t("library.tag.panelTitle")}</h3>
          <button class="tiny-btn" onclick={closeTagPanel}>{t("common.close")}</button>
        </div>
        {#if tagsOf(tagUuid).length === 0}
          <p class="sub">{t("library.tag.empty")}</p>
        {:else}
          <div class="tag-chips">
            {#each tagsOf(tagUuid) as tag (tag.id)}
              <span class="tag-chip">
                {tag.name}
                <button
                  class="tag-x"
                  title={t("library.tag.remove")}
                  onclick={() => detachTag(tagUuid, tag.id)}
                >
                  ×
                </button>
              </span>
            {/each}
          </div>
        {/if}
        <div class="tag-add-row">
          <input
            class="tag-input"
            placeholder={t("library.tag.placeholder")}
            value={tagDrafts[tagUuid] ?? ""}
            oninput={(e) => (tagDrafts[tagUuid] = e.currentTarget.value)}
            onkeydown={(e) => {
              // IME 上屏的回车不能当「挂标签」，否则会挂上拼音
              if (e.isComposing || e.keyCode === 229) return;
              if (e.key === "Enter") void attachTag(tagUuid);
            }}
          />
          <button class="tiny-btn" onclick={() => void attachTag(tagUuid)}>
            {t("library.tag.add")}
          </button>
        </div>
      </div>
    </div>
  {/if}
</div>

{#if recycleOpen}
  <RecycleBinModal
    kind="recording"
    onClose={() => (recycleOpen = false)}
    onChanged={async () => {
      touch("recordings", "tasks", "transcripts");
      await refreshDomain("recordings");
    }}
  />
{/if}

{#if transcribePicker}
  <div
    class="picker-overlay"
    role="presentation"
    onclick={(e) => {
      if (e.target === e.currentTarget) transcribePicker = null;
    }}
    onkeydown={(e) => {
      if (e.key === "Escape") transcribePicker = null;
    }}
  >
    <div class="picker-panel" role="dialog" aria-modal="true" aria-label={t("library.transcribeTemplateTitle")}>
      <div class="picker-title">{t("library.transcribeTemplateTitle")}</div>
      <label class="picker-field">
        <span>{t("library.asrTemplateLabel")}</span>
        <select bind:value={pickAsrTemplateId}>
          <option value={null}>{t("prompt.templateDefault")}</option>
          {#each transcribeTemplates as tpl (tpl.id)}
            <option value={tpl.id}>{tpl.name}</option>
          {/each}
        </select>
      </label>
      <label class="picker-field">
        <span>{t("library.summarizeTemplateLabel")}</span>
        <select bind:value={pickSummarizeTemplateId}>
          <option value={null}>{t("prompt.templateDefault")}</option>
          {#each summarizeTemplates as tpl (tpl.id)}
            <option value={tpl.id}>{tpl.name}</option>
          {/each}
        </select>
      </label>
      <button class="small-btn primary" onclick={() => void runTranscribe()}>
        {t("common.confirm")}
      </button>
      <button class="tiny-btn picker-cancel" onclick={() => (transcribePicker = null)}>
        {t("common.cancel")}
      </button>
    </div>
  </div>
{/if}

<style>
  .library-page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .panel {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4) var(--space-6);
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--space-3);
  }

  .panel-head h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  /* 录音器入口：深红实心按钮，位于「一键转写」左侧 */
  .recorder-btn {
    border-color: var(--recorder-bg);
    background: var(--recorder-bg);
    color: #fff;
  }

  .recorder-btn:hover:not(:disabled) {
    border-color: var(--recorder-bg-hover);
    background: var(--recorder-bg-hover);
    color: #fff;
  }

  /* 状态列：徽标 + 下一步按钮，替代右侧单独的转写按钮 */
  .status-cell {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    white-space: nowrap;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--fg-subtle);
    font-size: 12px;
    padding: var(--space-2) var(--space-2);
    border-bottom: 1px solid var(--border-base);
  }

  td {
    padding: var(--space-2) var(--space-2);
    border-bottom: 1px solid var(--border-base);
    vertical-align: top;
  }

  .path {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--fg-subtle);
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mono {
    font-family: var(--font-mono);
    color: var(--fg-muted);
  }

  .muted {
    color: var(--fg-subtle);
    font-size: 12px;
  }

  .sub {
    font-size: 11px;
    color: var(--fg-subtle);
    margin-top: 2px;
  }

  .err-text {
    color: var(--danger);
  }

  .badge {
    display: inline-block;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    background: var(--bg-hover);
    color: var(--fg-muted);
  }

  .badge.ok,
  .badge.success {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }

  .badge.err,
  .badge.failed {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }

  .badge.missing {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }

  .badge.processing {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }

  .badge.transcribed {
    background: color-mix(in srgb, var(--brand-accent) 16%, transparent);
    color: var(--brand-accent);
  }

  .badge.off {
    background: var(--bg-hover);
    color: var(--fg-subtle);
  }

  .actions {
    text-align: right;
    white-space: nowrap;
  }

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

  .detail-row td {
    background: var(--bg-elevated);
    padding: var(--space-4);
  }

  /* 归档信息：路径 / 失败原因 / 重试，放在展开区，不挤占列表行 */
  .archive-info {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin-top: var(--space-3);
    padding-top: var(--space-2);
    border-top: 1px dashed var(--border-base);
  }

  .detail-actions {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  /* 删除与「打开 / 收起」拉开距离，避免顺手点到破坏性操作 */
  .delete-recording {
    margin-left: auto;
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
    margin-bottom: var(--space-3);
  }

  .scan-summary {
    margin-top: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-radius: var(--radius-md);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-left: 3px solid var(--brand-accent);
    border-radius: var(--radius-sm);
    font-size: 12px;
    color: var(--fg-muted);
    margin-bottom: var(--space-3);
  }

  .scan-summary ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-6);
    color: var(--danger);
  }

  .filter-bar {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    margin-bottom: var(--space-3);
  }

  .search-input {
    flex: 1 1 200px;
    min-width: 180px;
    height: var(--control-height-md);
    padding: 0 var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    font-size: 13px;
    font-family: inherit;
  }

  .search-input:focus {
    outline: 2px solid var(--brand-accent);
    outline-offset: 1px;
  }

  .filter-field {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    color: var(--fg-subtle);
    font-size: 12px;
    white-space: nowrap;
  }

  .filter-field select,
  .filter-field input[type="date"] {
    height: var(--control-height-md);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    font-size: 12px;
    font-family: inherit;
  }

  .filter-count {
    margin: 0 0 var(--space-2);
    color: var(--fg-muted);
    font-size: 12px;
  }

  .tag-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 4px;
  }

  .tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--bg-hover);
    color: var(--fg-muted);
    font-size: 11px;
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

  .tag-input {
    width: 70px;
    padding: 2px var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    font-size: 11px;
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

  /* 行内操作区：预览 / 标签 / 移除 / 删除（最右侧） */
  .row-actions {
    display: flex;
    gap: var(--space-1);
    flex-wrap: nowrap;
    justify-content: flex-end;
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

  /*
    列宽已收敛到 app.css 的 .data-table / .col-*（三库共用）。
    这里原先的 nth-child 列宽规则已删除 —— 每加一列就要整段重排的写法
    正是「样式不统一」的根源。
  */

  /* 标签面板专用的紧凑弹层与添加行 */
  .modal-sm {
    max-width: 420px;
  }

  .tag-add-row {
    display: flex;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  .tag-add-row .tag-input {
    flex: 1;
  }

  /* 「忽略文件清单」弹层 */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-6);
    background: color-mix(in srgb, #000 45%, transparent);
  }

  .modal {
    width: min(760px, 100%);
    max-height: 80vh;
    overflow: auto;
    padding: var(--space-4) var(--space-6);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
    box-shadow: 0 18px 48px color-mix(in srgb, #000 30%, transparent);
  }

  .modal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin-bottom: var(--space-2);
  }

  .modal-head h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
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

  .picker-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 8px 0;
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
