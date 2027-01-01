<script lang="ts">
  import { onMount, onDestroy, tick } from "svelte";
  import { EditorView } from "@codemirror/view";
  import {
    api,
    type ExportEnvironment,
    type ExporterPluginInfo,
    type PromptTemplate,
    type TranscriptDetail,
  } from "../lib/tauri";
  import { createEditor, renderMarkdown, applyEditorTheme } from "../lib/editor";
  import { t } from "../lib/i18n.svelte";
  import { noticeText, type UserNotice } from "../lib/warnings.svelte";
  import { touch, ensureExportEnv } from "../lib/cache-hub.svelte";
  import { askText } from "../lib/dialog.svelte";
  import { editorState } from "../lib/editor-state.svelte";
  import { watchTaskIds } from "../lib/task-watch";

  let {
    uuid,
    onNavigate,
    onBack,
  }: {
    uuid: string | null;
    onNavigate: (page: string) => void;
    /** 回到进入编辑器的那一页（文稿库 / 纪要库 / 知识库） */
    onBack: () => void;
  } = $props();

  let detail = $state<TranscriptDetail | null>(null);
  let content = $state("");
  /** 标题输入框草稿：不直接 bind 到 detail.title —— 取消改名时不能留下未写盘的标题。 */
  let titleDraft = $state("");
  /** 润色模板（scope=polish）与本次选择 */
  let polishTemplates = $state<PromptTemplate[]>([]);
  let polishTemplateId = $state<number | null>(null);
  let polishNotice = $state<string | null>(null);
  /** 共享任务 watcher 的停止句柄与 2 小时超时兜底 */
  let stopPolishWatcher: (() => void) | null = null;
  let polishTimeout: number | undefined;
  /** 润色请求进行中（落盘 + 入队）。按钮禁用，避免双击重复入队。 */
  let polishing = $state(false);
  /** 润色轮询代次：新一次润色或销毁后，旧回调回来不得清掉新状态。 */
  let polishPollGen = 0;
  let destroyed = false;
  let preview = $state("");
  /** 主视图：默认预览；点击预览内容或顶部切换按钮在「编辑文本 / 预览」之间切换 */
  let view = $state<"preview" | "edit">("preview");
  let showRaw = $state(false);
  let saving = $state(false);
  let savedAt = $state<number | null>(null);
  /** 最近一次成功落盘的内容；用于判断是否有未保存改动 */
  let savedSnapshot = $state("");
  let dirty = $state(false);
  let error = $state<string | null>(null);
  let exporting = $state(false);
  let exportMsg = $state<string | null>(null);
  /** 导出成功但产物可能存在问题的警告（如缺 pdftotext 无法校验 PDF 中文） */
  let exportWarnings = $state<UserNotice[]>([]);
  let exporters = $state<ExporterPluginInfo[]>([]);
  let exportEnv = $state<ExportEnvironment | null>(null);
  /** 选中的导出插件 id；空串 = 用默认样式（不走插件） */
  let exportPlugin = $state("");
  let exportFormat = $state("md");
  let exportOpen = $state(false);

  const FORMATS = ["md", "docx", "pdf", "html"];

  /** 导出格式统一固定为 4 种：导出插件只决定样式，不再改变格式列表 */
  const formats = FORMATS;

  /** pandoc 缺失时只有 md 能导出（md 走内置快速路径，不经过 pandoc） */
  const pandocOk = $derived(exportEnv?.pandoc_ok ?? true);
  /** 是否有纪要稿：润色是纪要阶段的操作，没有纪要稿时不提供 */
  const hasPolished = $derived((detail?.polished_text ?? "").trim().length > 0);
  /** 当前编辑区显示的是哪一版内容（原始转写 / 纪要稿 / 编辑稿） */
  const contentSourceLabel = $derived.by(() => {
    if (!detail) return "";
    const edit = detail.edit_content ?? "";
    if (edit.length > 0 && content === edit) return t("editor.source.edit");
    if (dirty) return t("editor.source.edit");
    if ((detail.polished_text ?? "") === content) return t("editor.source.polished");
    return t("editor.source.raw");
  });

  /** 原始转写只在有内容且与当前正文不同时才值得对照 */
  const canShowRaw = $derived(
    !!detail?.raw_asr_text && detail.raw_asr_text.trim() !== content.trim(),
  );

  let editorHost: HTMLDivElement | undefined = $state();
  let editor: EditorView | undefined;
  let saveTimer: number | undefined;
  /** 知识库同步的独立防抖：自动保存可能很频繁，不能每次都触发嵌入 */
  let kbSyncTimer: number | undefined;

  /** data-theme 由 App 修改；MutationObserver 驱动该状态更新，编辑器主题才能真正跟着切 */
  let isDark = $state(document.documentElement.getAttribute("data-theme") === "dark");
  let themeObserver: MutationObserver | undefined;

  onMount(async () => {
    themeObserver = new MutationObserver(() => {
      isDark = document.documentElement.getAttribute("data-theme") === "dark";
    });
    themeObserver.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    isDark = document.documentElement.getAttribute("data-theme") === "dark";
    // 把 flush 交给外壳：切页 / 关闭窗口时由 App 在销毁本组件之前调用
    editorState.flush = flush;
    editorState.discard = false;
    void loadExportOptions();
    void api
      .llmTemplateList("polish")
      .then((list) => (polishTemplates = list))
      .catch(() => {});
    if (!uuid) return;
    await load(uuid);
  });

  /** 把「是否有未落盘改动」同步给外壳，供离开守卫判断 */
  $effect(() => {
    editorState.dirty = dirty;
  });

  /** 深浅色切换只重配 CodeMirror 主题槽位，保留内容、光标与撤销栈 */
  $effect(() => {
    if (editor) applyEditorTheme(editor, isDark);
  });

  /** 详情加载/刷新后用服务端标题重置草稿；用户输入只改草稿，不提前改 detail.title。 */
  $effect(() => {
    titleDraft = detail?.title ?? "";
  });

  async function loadExportOptions() {
    try {
      [exportEnv, exporters] = await Promise.all([
        // 体检结果与其它页面共享；后端已在阻塞线程池执行，不冻结编辑器
        ensureExportEnv(),
        api.pluginListExporters(),
      ]);
    } catch {
      exportEnv = null;
      exporters = [];
    }
  }

  onDestroy(() => {
    destroyed = true;
    polishPollGen += 1;
    stopPolishPoll();
    themeObserver?.disconnect();
    themeObserver = undefined;
    // 外壳应已调用 flush；这里清掉句柄，避免指向已销毁的组件
    editorState.flush = null;
    const discard = editorState.discard;
    editorState.dirty = false;
    editorState.discard = false;
    // 1.5s 防抖窗口里点返回 / 切页时，timer 会被清掉 —— 先把字存了。
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = undefined;
    }
    if (kbSyncTimer) {
      clearTimeout(kbSyncTimer);
      kbSyncTimer = undefined;
    }
    if (discard) {
      // 用户已明确放弃修改：不能再偷偷写盘
      editor?.destroy();
      return;
    }
    if (uuid && detail && dirty) {
      // 组件正在销毁，不能等 Promise；失败也无法再提示，只能尽力送达。
      // 必须排在在飞的保存链之后，否则旧快照可能晚于新快照落盘。
      const snapshot = content;
      const pending = saveInFlight ?? Promise.resolve();
      void pending
        .then(() => {
          if (savedSnapshot === snapshot) return;
          return api.transcriptSave(uuid, snapshot).then(() => {
            touch("transcripts");
          });
        })
        .then(() => api.kbSyncTranscript(uuid))
        .catch(() => {});
    } else if (uuid && detail) {
      // 内容已落盘，但可能还欠一次知识库同步（防抖窗口里离开）
      void api.kbSyncTranscript(uuid).catch(() => {});
    }
    editor?.destroy();
  });

  async function load(id: string) {
    error = null;
    try {
      const d = await api.transcriptGet(id);
      detail = d;
      // 优先用编辑内容，其次润色版本，最后原始 ASR
      content = d.edit_content || d.polished_text || d.raw_asr_text || "";
      savedSnapshot = content;
      dirty = false;
      preview = renderMarkdown(content);
      view = "preview";
      // `editorHost` 由 bind:this 绑在 `{#if detail}` 里：此刻 DOM 还没渲染，
      // 直接挂载会因 editorHost 为空而静默 return，左侧只剩一个空边框。
      // 等一帧，让分支渲染、绑定完成之后再建编辑器。
      await tick();
      mountEditor();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function mountEditor() {
    if (!editorHost) return;
    editor?.destroy();
    editor = createEditor(editorHost, content, (value) => {
      content = value;
      dirty = value !== savedSnapshot;
      preview = renderMarkdown(value);
      scheduleSave();
    }, isDark);
  }

  /** 切换 编辑文本 / 预览；切到编辑时重新测量并聚焦（编辑器在预览态只是隐藏，实例保持挂载） */
  function setView(next: "preview" | "edit") {
    view = next;
    if (next === "edit") {
      void tick().then(() => {
        editor?.requestMeasure();
        editor?.focus();
      });
    }
  }

  /** 自动保存（防抖 1.5 秒） */
  function scheduleSave() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => void save(), 1500);
  }

  /**
   * 知识库同步单独防抖：自动保存每 1.5 秒可能触发一次，若每次都嵌入会把
   * embedding 接口打满（本地模型也吃不消）。停手 8 秒后再同步一次，只取最新内容。
   */
  function scheduleKbSync(id: string) {
    if (kbSyncTimer) clearTimeout(kbSyncTimer);
    kbSyncTimer = window.setTimeout(() => {
      kbSyncTimer = undefined;
      void api.kbSyncTranscript(id).catch(() => {});
    }, 8000);
  }

  /** 保存串行队列：同一时刻最多一个 transcriptSave 在飞，后一次必须等前一次落盘。 */
  let saveInFlight: Promise<void> | null = null;
  /** 在飞期间又收到保存请求：合并为落盘后按最新内容再补存一次。 */
  let saveQueued = false;
  /** 等待当前保存链结束的调用方（flush / goBack）。 */
  let saveWaiters: Array<() => void> = [];

  /** 单轮保存：内容与已落盘快照相同时跳过，避免排队请求造成无谓重复写。 */
  async function saveOnce() {
    if (!uuid || !detail) return;
    if (content === savedSnapshot) {
      dirty = false;
      return;
    }
    saving = true;
    try {
      // 记下这次真正送出去的内容：请求在飞的时候用户还可能继续打字，
      // 落盘成功后要按「是否等于送出去的那份」重新判定脏，而不是一律清掉。
      const snapshot = content;
      await api.transcriptSave(uuid, snapshot);
      savedSnapshot = snapshot;
      dirty = content !== savedSnapshot;
      savedAt = Date.now();
      touch("transcripts");
      // 组件若已销毁，不再挂防抖定时器（否则没人清理）；直接同步最新内容。
      if (destroyed) void api.kbSyncTranscript(uuid).catch(() => {});
      else scheduleKbSync(uuid);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 串行排空保存队列：同一轮里的连续请求只保留「再存一次最新内容」。 */
  function drainSaveQueue(): Promise<void> {
    if (saveInFlight) return saveInFlight;
    saveInFlight = (async () => {
      try {
        while (saveQueued) {
          saveQueued = false;
          await saveOnce();
        }
      } finally {
        saving = false;
        saveInFlight = null;
        const waiters = saveWaiters;
        saveWaiters = [];
        for (const resolve of waiters) resolve();
      }
    })();
    return saveInFlight;
  }

  /** 请求保存当前内容；返回的 Promise 覆盖排队中的全部写入（含合并补存）。 */
  function save(): Promise<void> {
    if (!uuid || !detail) return Promise.resolve();
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = undefined;
    }
    return new Promise<void>((resolve) => {
      saveQueued = true;
      saveWaiters.push(resolve);
      void drainSaveQueue();
    });
  }

  /**
   * 离开本页 / 关闭窗口前调用：把防抖窗口里的改动写完。
   *
   * 返回 `false` 表示保存失败（含「保存期间又改了」），由调用方决定是否提示
   * 用户放弃修改。没有打开文稿或本来就没有改动时直接返回 `true`。
   */
  function stopPolishPoll() {
    if (stopPolishWatcher) {
      stopPolishWatcher();
      stopPolishWatcher = null;
    }
    if (polishTimeout !== undefined) {
      clearTimeout(polishTimeout);
      polishTimeout = undefined;
    }
  }

  function onWindowClick(e: MouseEvent) {
    if (exportOpen && !(e.target as HTMLElement | null)?.closest(".export-wrap")) {
      exportOpen = false;
    }
  }

  function onWindowKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") exportOpen = false;
  }

  async function doPolish() {
    if (!detail || polishing) return;
    polishing = true;
    polishNotice = null;
    try {
      // 先落盘当前编辑，让润色作用于最新定稿
      const ok = await flush();
      if (!ok || destroyed) return;
      const taskId = await api.transcriptPolish(detail.uuid, polishTemplateId);
      if (destroyed) return;
      polishNotice = t("editor.polishQueued");
      stopPolishPoll();
      const gen = ++polishPollGen;
      // 后端任务超时兜底（默认 7200s）：原 2 秒轮询 × 3600 次
      polishTimeout = window.setTimeout(() => {
        if (gen !== polishPollGen) return;
        polishNotice = null;
        stopPolishPoll();
      }, 3600 * 2000);
      stopPolishWatcher = watchTaskIds([taskId], (tasks, allTerminal) => {
        if (gen !== polishPollGen || destroyed) return;
        const task = tasks.find((x) => x.id === taskId);
        if (!task) {
          // 任务被清理/删除：不再等待
          polishNotice = null;
          stopPolishPoll();
          return;
        }
        if (!allTerminal) return;
        // 终态：无论内容是否变化都清掉「已加入润色队列」提示
        polishNotice = null;
        stopPolishPoll();
        if (task.status === "failed") {
          error = task.error ?? t("editor.polishFailed");
        }
        if (task.status === "success") {
          void (async () => {
            try {
              const d = await api.transcriptGet(detail!.uuid);
              if (gen !== polishPollGen || destroyed) return;
              if (!dirty) {
                content = d.edit_content || d.polished_text || d.raw_asr_text || "";
                savedSnapshot = content;
                detail = d;
                preview = renderMarkdown(content);
                editor?.dispatch({
                  changes: { from: 0, to: editor.state.doc.length, insert: content },
                });
              } else {
                detail = d;
              }
            } catch {
              /* 内容刷新失败不影响提示清除 */
            }
          })();
        }
      });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      polishing = false;
    }
  }

  async function flush(): Promise<boolean> {
    if (!uuid || !detail) return true;
    if (saveTimer) {
      clearTimeout(saveTimer);
      saveTimer = undefined;
    }
    // 先等在飞的保存链全部结束（含被合并的补存），再按最新状态判断脏；
    // 若期间又改了内容或上一轮失败，dirty 仍为 true，再排一次并等它完成。
    if (saveInFlight) await saveInFlight;
    if (dirty) await save();
    return !dirty;
  }

  /**
   * 返回上一页。
   *
   * 防抖窗口里点返回时先把改动刷盘：成功才走，失败留在本页并显示错误
   * （直接走掉会让用户以为存了，实际丢了）。
   */
  async function goBack() {
    // flush 会先等已排队的保存结束，再判断是否还有未落盘改动
    if (!(await flush())) return;
    onBack();
  }

  async function rename() {
    if (!uuid || !detail) return;
    const original = detail.title;
    const nextTitle = await askText({
      title: t("editor.renameTitlePrompt"),
      value: titleDraft,
    });
    if (!nextTitle || nextTitle === original) {
      // 取消（或空值/没改）：输入框回滚到已保存的标题，不能让未写盘的标题留在界面上。
      titleDraft = original;
      return;
    }
    try {
      await api.transcriptRename(uuid, nextTitle);
      detail = { ...detail, title: nextTitle };
      titleDraft = nextTitle;
      touch("transcripts");
    } catch (e) {
      titleDraft = original;
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * 导出当前文稿。
   *
   * `plugin_id` 传空串表示**明确不用插件**（走「默认样式」）——
   * 传 `null` 后端的含义是「用配置里的默认插件」，两者不是一回事。
   */
  async function doExport() {
    if (!uuid) return;
    exporting = true;
    exportMsg = null;
    exportWarnings = [];
    try {
      const r = await api.exportFile({
        transcript_uuid: uuid,
        format: exportFormat,
        plugin_id: exportPlugin,
        output_path: null,
      });
      exportWarnings = r.warnings ?? [];
      exportMsg =
        exportWarnings.length > 0
          ? t("editor.exportedWithWarnings", { path: r.output_path })
          : t("editor.exportedTo", { path: r.output_path });
    } catch (e) {
      exportMsg = e instanceof Error ? e.message : String(e);
    } finally {
      exporting = false;
    }
  }

</script>

<svelte:window onclick={onWindowClick} onkeydown={onWindowKeydown} />

{#if !uuid}
  <div class="placeholder">
    <p>{t("editor.noTranscriptSelected")}</p>
    <button class="small-btn" onclick={() => onNavigate("transcripts")}>{t("editor.goToLibrary")}</button>
  </div>
{:else if !detail}
  <div class="placeholder">{#if error}<div class="error">{error}</div>{:else}{t("editor.loading")}{/if}</div>
{:else}
  <div class="editor-toolbar">
    <button class="link back" onclick={goBack}>← {t("editor.back")}</button>
    <input class="title" bind:value={titleDraft} onchange={rename} />
    <div class="spacer"></div>
    <span class="save-state">
      {#if saving}
        {t("editor.saving")}
      {:else if savedAt}
        {t("editor.savedAt", { time: new Date(savedAt).toLocaleTimeString() })}
      {:else}
        {detail.edited ? t("editor.edited") : t("editor.notModified")}
      {/if}
    </span>
    <span class="source-tag">{contentSourceLabel}</span>
    <button class="small-btn" onclick={() => setView(view === "preview" ? "edit" : "preview")}>
      {view === "preview" ? t("editor.editMode") : t("editor.previewMode")}
    </button>
    {#if canShowRaw}
      <button class="small-btn" onclick={() => (showRaw = !showRaw)}>{t("editor.rawAsr")}</button>
    {/if}
    {#if hasPolished}
      <select
        class="export-select polish-select"
        bind:value={polishTemplateId}
        aria-label={t("transcripts.polish.templateLabel")}
      >
        <option value={null}>{t("prompt.templateDefault")}</option>
        {#each polishTemplates as tpl (tpl.id)}
          <option value={tpl.id}>{tpl.name}</option>
        {/each}
      </select>
      <button class="small-btn" disabled={polishing} onclick={() => void doPolish()}>
        {t("editor.polish")}
      </button>
    {/if}
    <div class="export-wrap">
      <button
        class="small-btn"
        class:active={exportOpen}
        aria-expanded={exportOpen}
        onclick={() => (exportOpen = !exportOpen)}
      >
        {t("editor.exportAction")}
      </button>
      {#if exportOpen}
        <div class="export-pop" role="dialog" aria-label={t("editor.exportAction")}>
          <label class="export-field">
            <span>{t("editor.exportPlugin")}</span>
            <select class="export-select" bind:value={exportPlugin}>
              <option value="">{t("editor.exportPluginNone")}</option>
              {#each exporters as p (p.id)}
                <option value={p.id}>{p.name}</option>
              {/each}
            </select>
          </label>
          <label class="export-field">
            <span>{t("editor.exportFormat")}</span>
            <select class="export-select" bind:value={exportFormat}>
              {#each formats as f (f)}
                <option value={f} disabled={!pandocOk && f !== "md"}>{f.toUpperCase()}</option>
              {/each}
            </select>
          </label>
          {#if !pandocOk}
            <div class="notice warn">{t("editor.exportNeedsPandoc")}</div>
          {/if}
          <button class="small-btn primary" onclick={() => void doExport()} disabled={exporting}>
            {exporting ? t("editor.exporting") : t("editor.exportAction")}
          </button>
        </div>
      {/if}
    </div>
  </div>

  {#if detail.edit_base_stale}
    <div class="notice warn">{t("editor.editBaseStale")}</div>
  {/if}

  {#if exportMsg}
    <div class="notice">
      {exportMsg}
      {#if exportWarnings.length > 0}
        <ul class="export-warnings">
          {#each exportWarnings as w, i (w.code + i)}
            <li>{noticeText(w)}</li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
  {#if polishNotice}
    <div class="notice">{polishNotice}</div>
  {/if}
  {#if error}
    <div class="error">{error}</div>
  {/if}

  {#if canShowRaw && showRaw && detail.raw_asr_text}
    <div class="raw-panel">
      <div class="raw-head">{t("editor.rawAsrPanelTitle")}</div>
      <pre>{detail.raw_asr_text}</pre>
    </div>
  {/if}

  <div class="editor-body">
    <div class="editor-pane" class:is-hidden={view === "preview"} bind:this={editorHost}></div>
    {#if view === "preview"}
      <div
        class="preview-pane"
        role="button"
        tabindex="0"
        title={t("editor.editMode")}
        onclick={() => setView("edit")}
        onkeydown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            setView("edit");
          }
        }}
      >
        <!-- eslint-disable-next-line svelte/no-at-html-tags -->
        {@html preview}
      </div>
    {/if}
  </div>
{/if}

<style>
  .placeholder {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-6);
    text-align: center;
    color: var(--fg-muted);
  }

  .editor-toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
    flex-wrap: wrap;
  }

  .spacer {
    flex: 1;
  }

  .back {
    border: none;
    background: none;
    color: var(--fg-muted);
    font-size: 13px;
    padding: 0;
  }

  .back:hover {
    color: var(--brand-accent);
  }

  .title {
    font-size: 15px;
    font-weight: 600;
    border: 1px solid transparent;
    background: transparent;
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-sm);
    min-width: 160px;
    flex: 1;
    max-width: 360px;
  }

  .title:hover,
  .title:focus {
    border-color: var(--border-base);
    background: var(--bg-surface);
    outline: none;
  }

  .save-state {
    font-size: 11px;
    color: var(--fg-subtle);
    white-space: nowrap;
  }

  .source-tag {
    font-size: 11px;
    color: var(--fg-subtle);
    white-space: nowrap;
  }

  .export-select {
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
    color: var(--fg-muted);
    font-size: 12px;
    max-width: 200px;
  }

  .export-wrap {
    position: relative;
  }

  .export-pop {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    min-width: 230px;
    padding: var(--space-3);
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
  }

  .export-field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 12px;
    color: var(--fg-muted);
  }

  .export-pop .export-select {
    max-width: none;
    width: 100%;
  }

  .polish-select {
    max-width: 160px;
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-left: 3px solid var(--brand-accent);
    border-radius: var(--radius-sm);
    font-size: 12px;
    color: var(--fg-muted);
    margin-bottom: var(--space-3);
    word-break: break-all;
  }

  .notice.warn {
    border-left-color: var(--warning);
    color: var(--warning);
  }

  .export-warnings {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-5);
    color: var(--warning);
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

  .editor-body {
    display: grid;
    grid-template-columns: 1fr;
    gap: var(--space-3);
    height: 460px;
  }

  .editor-pane {
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    overflow: hidden;
    background: var(--bg-surface);
  }

  .editor-pane.is-hidden {
    display: none;
  }

  .preview-pane {
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4);
    overflow-y: auto;
    background: var(--bg-surface);
    line-height: 1.8;
    font-size: 13px;
    cursor: pointer;
  }

  .preview-pane :global(h1) { font-size: 20px; margin: 0 0 var(--space-3); }
  .preview-pane :global(h2) {
    font-size: 16px;
    margin: var(--space-5) 0 var(--space-2);
    padding-bottom: var(--space-1);
    border-bottom: 1px solid var(--border-base);
  }
  .preview-pane :global(h3) { font-size: 14px; margin: var(--space-4) 0 var(--space-2); }
  .preview-pane :global(p) { margin: var(--space-2) 0; }
  .preview-pane :global(ul) { padding-left: var(--space-6); }
  .preview-pane :global(li) { margin: var(--space-1) 0; }
  .preview-pane :global(code) {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--bg-hover);
    padding: 1px 4px;
    border-radius: 3px;
  }
  .preview-pane :global(pre) {
    background: var(--bg-hover);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    overflow-x: auto;
  }
  .preview-pane :global(pre code) { background: none; padding: 0; }
  .preview-pane :global(blockquote) {
    margin: var(--space-2) 0;
    padding-left: var(--space-3);
    border-left: 3px solid var(--border-strong);
    color: var(--fg-muted);
  }
  .preview-pane :global(table) {
    border-collapse: collapse;
    width: 100%;
    margin: var(--space-3) 0;
    font-size: 12px;
  }
  .preview-pane :global(th),
  .preview-pane :global(td) {
    border: 1px solid var(--border-base);
    padding: var(--space-1) var(--space-2);
    text-align: left;
  }
  .preview-pane :global(th) { background: var(--bg-hover); }
  .preview-pane :global(hr) {
    border: none;
    border-top: 1px solid var(--border-base);
    margin: var(--space-4) 0;
  }

  .raw-panel {
    margin-bottom: var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    background: var(--bg-surface);
    overflow: hidden;
  }

  .raw-head {
    padding: var(--space-2) var(--space-4);
    font-size: 12px;
    color: var(--fg-subtle);
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border-base);
  }

  .raw-panel pre {
    margin: 0;
    padding: var(--space-4);
    max-height: 220px;
    overflow-y: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.7;
    white-space: pre-wrap;
    color: var(--fg-muted);
  }
</style>
