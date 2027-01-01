<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import type { Component } from "svelte";
  import { BRAND, APP_TITLE } from "./lib/brand";
  import { api, events, type AppConfig } from "./lib/tauri";
  import { configCache, cacheHub, touch } from "./lib/cache-hub.svelte";
  import { getLocale, setLocale, isLocale, ensureLocale, t } from "./lib/i18n.svelte";
  import RecordPage from "./pages/RecordPage.svelte";
  import LibraryPage from "./pages/LibraryPage.svelte";
  import TranscriptsPage from "./pages/TranscriptsPage.svelte";
  import TasksPage from "./pages/TasksPage.svelte";
  import PluginsPage from "./pages/PluginsPage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import ModelsPage from "./pages/ModelsPage.svelte";
  import KnowledgePage from "./pages/KnowledgePage.svelte";
  import PromptPage from "./pages/PromptPage.svelte";
  import AboutPage from "./pages/AboutPage.svelte";
  import DialogHost from "./lib/components/DialogHost.svelte";
  import { askConfirm } from "./lib/dialog.svelte";
  import { settingsState, discardSettingsDraft } from "./lib/settings-state.svelte";
  import { editorState } from "./lib/editor-state.svelte";
  import { warningsState, setWarnings, noticeText } from "./lib/warnings.svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  type PageId =
    | "home"
    | "library"
    | "transcripts"
    | "refined"
    | "editor"
    | "tasks"
    | "knowledge"
    | "plugins"
    | "settings"
    | "models"
    | "prompt"
    | "about";

  interface PageDef {
    id: PageId;
    /** 侧边栏与页头的文案 key */
    labelKey: string;
  }

  /** 侧边栏条目的唯一来源。编辑器不是独立功能页（从文稿打开），所以不在其中。 */
  const PAGES: PageDef[] = [
    { id: "knowledge", labelKey: "nav.knowledge" },
    { id: "home", labelKey: "nav.record" },
    { id: "library", labelKey: "nav.library" },
    { id: "transcripts", labelKey: "nav.transcripts" },
    { id: "refined", labelKey: "nav.refined" },
    { id: "tasks", labelKey: "nav.tasks" },
    { id: "prompt", labelKey: "nav.prompt" },
    { id: "models", labelKey: "nav.models" },
    { id: "plugins", labelKey: "nav.plugins" },
    { id: "settings", labelKey: "nav.settings" },
    { id: "about", labelKey: "nav.about" },
  ];

  /** 录音器已从侧栏移到录音库右上角，侧栏不再重复入口。 */
  const SIDEBAR_PAGES = PAGES.filter((p) => p.id !== "home");

  /** 页头标题：编辑器不在侧边栏里，但仍要有自己的标题 */
  const PAGE_LABELS: Record<PageId, string> = {
    home: "nav.record",
    library: "nav.library",
    transcripts: "nav.transcripts",
    refined: "nav.refined",
    editor: "nav.editor",
    tasks: "nav.tasks",
    knowledge: "nav.knowledge",
    plugins: "nav.plugins",
    settings: "nav.settings",
    models: "nav.models",
    prompt: "nav.prompt",
    about: "nav.about",
  };

  let current = $state<PageId>("knowledge");
  let theme = $state<"light" | "dark">("light");

  /**
   * 编辑器页**按需加载**。
   *
   * `EditorPage` 会连带静态引入 CodeMirror + `@codemirror/language-data`
   * （数十种语言的注册表），把首屏 chunk 抬到六百多 KB。而编辑器只有
   * 用户点开某篇文稿时才用得到 —— 改成动态 import 后，启动只付真正
   * 首屏需要的代码；代价是第一次打开编辑器多等约几十毫秒。
   */
  let EditorPageLazy = $state<Component<{
    uuid: string | null;
    onNavigate: (page: string) => void;
    onBack: () => void;
  }> | null>(null);

  /** 确保编辑器模块已加载（幂等；并发调用共享同一次 import） */
  let editorImport: Promise<void> | null = null;
  async function ensureEditorLoaded() {
    if (EditorPageLazy) return;
    editorImport ??= import("./pages/EditorPage.svelte").then((m) => {
      EditorPageLazy = m.default;
    });
    await editorImport;
  }
  let config = $state<AppConfig | null>(null);
  let backendReady = $state(false);
  let backendError = $state<string | null>(null);
  /** 当前编辑的文稿 uuid */
  let editingUuid = $state<string | null>(null);
  /** 编辑器是从哪一页进来的 —— 返回时回到那一页，而不是一律回文稿库 */
  let editorOrigin = $state<PageId>("transcripts");
  /** 侧栏时钟：日期与时间两行，每秒刷新 */
  let now = $state(new Date());
  let clockTimer: number | undefined;
  /** 任务池角标：排队中 + 执行中的任务合计，为 0 时不显示 */
  let activeTasks = $state(0);
  let taskTimer: number | undefined;
  let taskPollInFlight: Promise<void> | null = null;
  let taskPollQueued = false;
  let taskPollStopped = false;
  const TASK_ACTIVE_POLL_MS = 5_000;
  const TASK_IDLE_POLL_MS = 30_000;
  let unlistenTask: (() => void) | undefined;
  let unlistenKb: (() => void) | undefined;
  let unlistenKbFailed: (() => void) | undefined;
  let unlistenCapture: (() => void) | undefined;
  /** onMount 里的异步监听注册可能在销毁后才 resolve：届时必须立即退订 */
  let unmounted = false;
  /** 「跟随系统」主题的媒体查询引用，销毁时要移除 change 监听 */
  let colorSchemeQuery: MediaQueryList | undefined;
  /** 窗口关闭请求的监听（退出前把编辑器未落盘内容写完） */
  let unlistenClose: (() => void) | undefined;
  /** 已经在「刷盘 → 再关闭」流程里，避免 close() 重入时反复拦截 */
  let closingAfterFlush = false;

  function scheduleTaskPoll() {
    if (taskPollStopped) return;
    if (taskTimer !== undefined) clearTimeout(taskTimer);
    taskTimer = window.setTimeout(
      () => {
        taskTimer = undefined;
        refreshTaskCount();
      },
      activeTasks > 0 ? TASK_ACTIVE_POLL_MS : TASK_IDLE_POLL_MS,
    );
  }

  /**
   * 刷新任务角标（只数 pending + running）。
   *
   * 队列可能被后台自己推进（重试、自动续跑），单靠事件会漏：有活跃任务时
   * 5 秒轮询，空闲时降到 30 秒兜底；页面隐藏时不发请求，重新可见立即补一次。
   * 同一时刻只允许一个请求在飞，期间的触发合并为「结束后再补一次」。
   */
  function refreshTaskCount() {
    if (taskPollStopped || document.hidden) return;
    if (taskPollInFlight) {
      taskPollQueued = true;
      return;
    }
    if (taskTimer !== undefined) {
      clearTimeout(taskTimer);
      taskTimer = undefined;
    }
    taskPollInFlight = (async () => {
      try {
        do {
          taskPollQueued = false;
          try {
            activeTasks = await api.taskActiveCount();
          } catch (e) {
            console.warn("刷新任务角标失败", e);
            activeTasks = 0; // 角标刷新失败不打扰用户，错误原因留在控制台
          }
        } while (taskPollQueued && !taskPollStopped && !document.hidden);
      } finally {
        taskPollInFlight = null;
        if (!taskPollStopped && !document.hidden) scheduleTaskPoll();
      }
    })();
  }

  function onVisibilityChange() {
    if (document.hidden) {
      if (taskTimer !== undefined) {
        clearTimeout(taskTimer);
        taskTimer = undefined;
      }
      return;
    }
    refreshTaskCount();
  }

  // touch("tasks")（扫描/转写/整理或任务终态事件）立即唤醒，不等轮询间隔
  $effect(() => {
    if (backendReady && cacheHub.taskPulse > 0) refreshTaskCount();
  });

  const locale = $derived(getLocale());
  // Intl.DateTimeFormat 构造较贵：只在 locale 变化时重建，now 每秒变化只做 format。
  const dateFormat = $derived(
    new Intl.DateTimeFormat(locale, {
      year: "numeric",
      month: "short",
      day: "numeric",
      weekday: "short",
    }),
  );
  const timeFormat = $derived(
    new Intl.DateTimeFormat(locale, {
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
    }),
  );
  const dateText = $derived(dateFormat.format(now));
  const timeText = $derived(timeFormat.format(now));

  onMount(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    colorSchemeQuery = mq;
    theme = mq.matches ? "dark" : "light";
    applyTheme();

    // 「跟随系统」时，系统主题变化要**实时**跟随 —— 否则用户改系统主题后
    // 程序里还是旧的，得重启才变。
    mq.addEventListener("change", onSystemThemeChange);

    void bootstrap();
    void events
      .onCaptureState(() => {
        /* 录音页自己轮询状态，这里留作扩展 */
      })
      .then((un) => {
        if (unmounted) un();
        else unlistenCapture = un;
      })
      .catch(() => {});
    void events
      .onTaskProgress((p) => {
        void refreshTaskCount();
        // 任务终态 → 相关数据域该过期了：
        // - transcripts：llm_status / asr_status / has_polished / polished_text
        // - recordings：recording.status / asr_status / llm_status
        // - tasks：任务列表本身
        // 任务页只在存在活跃任务时轮询，所以这里置脏后由页面订阅的
        // ensureFresh 兜底刷新；其他页切过来时 onMount 也会发现 dirty 并静默刷新。
        if (
          p.status === "success" ||
          p.status === "failed" ||
          p.status === "cancelled"
        ) {
          touch("transcripts", "recordings", "tasks");
        }
      })
      .then((un) => {
        if (unmounted) un();
        else unlistenTask = un;
      })
      .catch(() => {
        // 脱离 Tauri 运行时（如纯 `pnpm dev`）没有事件通道，轮询兜底就够了
      });
    void refreshTaskCount();
    document.addEventListener("visibilitychange", onVisibilityChange);

    // 后台把某篇文稿同步进知识库后，知识库页的计数 / 索引状态就过期了
    void events
      .onKbSynced(() => {
        touch("kb");
      })
      .then((un) => {
        if (unmounted) un();
        else unlistenKb = un;
      })
      .catch(() => {});

    // 后台知识库同步最终失败：后端已把失败 uuid 重新排队，这里把错误放进全局警告
    // 横幅（warningsState），不打断当前操作。
    void events
      .onKbSyncFailed((p) => {
        // i18n-check 会把带冒号的对象字面量误当词典 key，故用变量传 notice code。
        const noticeCode = "kb.syncFailed";
        warningsState.items = [
          ...warningsState.items,
          { code: noticeCode, params: { error: p.error } },
        ];
      })
      .then((un) => {
        if (unmounted) un();
        else unlistenKbFailed = un;
      })
      .catch(() => {});

    clockTimer = window.setInterval(() => {
      now = new Date();
    }, 1000);

    // 关闭窗口前把编辑器里 1.5 秒防抖窗口内的改动写完。
    //
    // 注意 @tauri-apps/api 的 onCloseRequested 封装：回调返回时若没有
    // preventDefault，它会自行调用 destroy() 强制销毁窗口。所以「关闭到
    // 托盘」只是隐藏窗口（由后端 on_window_event 处理）也必须显式拦截；
    // 否则隐藏后仍会被前端销毁。真正退出时若不拦截，`onDestroy` 里的
    // Promise 可能还没送到主进程，进程就结束了 —— 最多丢 1.5 秒编辑。
    void getCurrentWindow()
      .onCloseRequested(async (event) => {
        if (config?.ui.close_to_tray) {
          event.preventDefault();
          return;
        }
        if (closingAfterFlush || !editorState.dirty) return;
        event.preventDefault();
        const ok = (await editorState.flush?.()) ?? true;
        if (!ok) {
          const discard = await askConfirm(t("editor.unsavedLeave"), {
            confirmLabel: t("editor.leaveAnyway"),
            danger: true,
          });
          if (!discard) return; // 留在编辑器，用户可以继续处理
          editorState.discard = true;
        }
        closingAfterFlush = true;
        try {
          // 第二次 close 时 `closingAfterFlush` 短路，直接交给后端退出
          await getCurrentWindow().close();
        } catch {
          closingAfterFlush = false;
        }
      })
      .then((un) => {
        if (unmounted) un();
        else unlistenClose = un;
      })
      .catch(() => {
        // 非 Tauri 运行时（纯浏览器预览）没有窗口 API，忽略
      });
  });

  onDestroy(() => {
    unmounted = true;
    if (clockTimer) clearInterval(clockTimer);
    if (taskTimer !== undefined) clearTimeout(taskTimer);
    taskPollStopped = true;
    document.removeEventListener("visibilitychange", onVisibilityChange);
    colorSchemeQuery?.removeEventListener("change", onSystemThemeChange);
    colorSchemeQuery = undefined;
    unlistenCapture?.();
    unlistenTask?.();
    unlistenKb?.();
    unlistenKbFailed?.();
    unlistenClose?.();
  });

  /** 系统主题变化（仅当配置为「跟随系统」时生效） */
  function onSystemThemeChange(e: MediaQueryListEvent) {
    if (config?.theme !== "system") return;
    theme = e.matches ? "dark" : "light";
    applyTheme();
  }

  async function bootstrap() {
    try {
      const info = await api.appInfo();
      backendReady = true;
      config = await api.getConfig();
      configCache.config = config;
      setWarnings(await api.getWarnings());
      applyConfigTheme();
      await applyConfigLocale();
      void info;
    } catch (e) {
      backendError = e instanceof Error ? e.message : String(e);
    }
  }

  function applyTheme() {
    document.documentElement.setAttribute("data-theme", theme);
  }

  function applyConfigTheme() {
    if (!config) return;
    if (config.theme === "light") theme = "light";
    else if (config.theme === "dark") theme = "dark";
    else
      theme = window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light";
    applyTheme();
  }

  /**
   * 应用配置里的界面语言。
   *
   * `system` 时语言由**后端**用系统区域解析（它同时要喂 ASR 语言提示），
   * 前端不重复实现一套系统语言探测，直接问后端要结果。
   */
  async function applyConfigLocale() {
    if (!config) return;
    try {
      const raw = String(config.language);
      const code = raw === "system" ? String(await api.uiLocale()) : raw;
      const locale = isLocale(code) ? code : "zh";
      await ensureLocale(locale);
      setLocale(locale);
    } catch {
      setLocale("zh");
    }
  }

  /** 打开文稿编辑器 */
  async function openEditor(uuid: string) {
    if (!(await canLeave())) return;
    // 编辑器是按需加载的：先把模块取下来再切页，避免出现空白帧
    await ensureEditorLoaded();
    editingUuid = uuid;
    editorOrigin = current;
    current = "editor";
  }

  /** 从编辑器返回来源页 */
  function backFromEditor() {
    current = editorOrigin;
  }

  /**
   * 离开当前页前的守卫。
   *
   * - 设置页：参数类改动没有即时保存，离开会丢草稿，需要确认。
   * - 编辑器：先把 1.5 秒防抖窗口里的改动写完；保存失败才询问是否放弃。
   *   这一步必须在**销毁组件之前**做 —— `onDestroy` 里的保存没有等待，
   *   切页后失败也没人提示。
   */
  async function canLeave(): Promise<boolean> {
    if ((current === "settings" || current === "models") && settingsState.dirty) {
      const ok = await askConfirm(t("settings.unsavedLeave"), { danger: true });
      if (ok) discardSettingsDraft();
      return ok;
    }
    if (current === "editor" && editorState.dirty) {
      const saved = (await editorState.flush?.()) ?? true;
      if (saved) return true;
      const discard = await askConfirm(t("editor.unsavedLeave"), {
        confirmLabel: t("editor.leaveAnyway"),
        danger: true,
      });
      if (discard) editorState.discard = true;
      return discard;
    }
    return true;
  }

  /** 页面导航（供子页面调用） */
  async function navigate(page: string) {
    if (!PAGES.some((p) => p.id === page)) return;
    if (!(await canLeave())) return;
    current = page as PageId;
  }

  /** 侧边栏导航：与 navigate 共用离开守卫 */
  async function go(page: PageId) {
    if (!(await canLeave())) return;
    current = page;
  }
</script>

<div class="shell">
  <aside class="sidebar">
    <header class="brand">
      <div class="brand-row">
        <img class="brand-icon" src="/icon.png" alt="" aria-hidden="true" />
        <!-- 侧栏只显示产品英文名；中文名保留在关于页与窗口标题里 -->
        <div class="brand-name">{BRAND.name}</div>
      </div>
      <div class="brand-slogan">{t("about.slogan")}</div>
    </header>

    <nav>
      {#each SIDEBAR_PAGES as p (p.id)}
        <button
          class="nav-item"
          class:active={current === p.id || (current === "editor" && editorOrigin === p.id)}
          onclick={() => void go(p.id)}
        >
          <span class="nav-label">{t(p.labelKey)}</span>
          {#if p.id === "tasks" && activeTasks > 0}
            <span class="nav-count" title={t("nav.tasksActive", { n: activeTasks })}>
              {activeTasks}
            </span>
          {/if}
        </button>
      {/each}
    </nav>

    <footer class="sidebar-foot">
      {#if warningsState.items.length > 0}
        <div class="warn-badge" title={warningsState.items.map(noticeText).join("\n")}>
          ⚠ {t("sidebar.warnings", { n: warningsState.items.length })}
        </div>
      {/if}
      <!-- 主题只有设置 → 通用一个入口，侧栏底部只留日期时间 -->
      <div class="clock">
        <span class="clock-date">{dateText}</span>
        <span class="clock-time">{timeText}</span>
      </div>
    </footer>
  </aside>

  <main class="content">
    <div class="page-head">
      <h1>{t(PAGE_LABELS[current])}</h1>
      <span class="doc-title">{APP_TITLE}</span>
    </div>

    {#if backendReady}
      {#if warningsState.items.length > 0}
        <div class="notice warn">
          <strong>{t("shell.configWarning")}</strong>
          <ul>
            {#each warningsState.items as w, i (w.code + i)}
              <li>{noticeText(w)}</li>
            {/each}
          </ul>
        </div>
      {/if}
    {:else if backendError}
      <div class="notice">
        {t("shell.backendDown", { msg: "" })}<code>{backendError}</code>
      </div>
    {/if}

    {#if current === "home"}
      <RecordPage />
    {:else if current === "library"}
      <LibraryPage onNavigate={navigate} />
    {:else if current === "transcripts"}
      <TranscriptsPage onOpen={openEditor} />
    {:else if current === "refined"}
      <TranscriptsPage onOpen={openEditor} mode="refined" />
    {:else if current === "editor"}
      {#if EditorPageLazy}
        <EditorPageLazy
          uuid={editingUuid}
          onNavigate={navigate}
          onBack={backFromEditor}
        />
      {:else}
        <p class="empty">{t("settings.loading")}</p>
      {/if}
    {:else if current === "tasks"}
      <TasksPage />
    {:else if current === "knowledge"}
      <KnowledgePage onOpen={openEditor} />
    {:else if current === "plugins"}
      <PluginsPage />
    {:else if current === "settings"}
      <SettingsPage bind:config />
    {:else if current === "prompt"}
      <PromptPage />
    {:else if current === "models"}
      <ModelsPage bind:config />
    {:else if current === "about"}
      <AboutPage />
    {/if}
  </main>
</div>

<DialogHost />

<style>
  .shell {
    display: flex;
    height: 100%;
  }

  .sidebar {
    width: 190px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    background: var(--bg-surface);
    border-right: 1px solid var(--border-base);
    padding: var(--space-4) var(--space-3);
  }

  .brand {
    padding: var(--space-2) var(--space-2) var(--space-6);
  }

  .brand-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .brand-icon {
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    object-fit: contain;
  }

  .brand-name {
    font-weight: 600;
    font-size: 15px;
    color: var(--fg-base);
  }

  .brand-slogan {
    font-size: 12px;
    color: var(--fg-subtle);
    margin-top: 2px;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
    overflow-y: auto;
  }

  .nav-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    text-align: left;
    padding: var(--space-2) var(--space-3);
    border: none;
    border-radius: var(--radius-md);
    background: transparent;
    color: var(--fg-muted);
    transition: background 0.12s, color 0.12s;
  }

  /* 角标靠右，不挤压文字 —— 文字列会先收缩 */
  .nav-label {
    flex: 1 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .nav-count {
    flex: 0 0 auto;
    min-width: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: var(--brand-accent);
    color: var(--fg-on-accent);
    font-size: 11px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
  }

  .nav-item.active .nav-count {
    background: var(--fg-on-accent);
    color: var(--brand-accent);
  }

  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--fg-base);
  }

  .nav-item.active {
    background: var(--brand-accent);
    color: var(--fg-on-accent);
    font-weight: 500;
  }

  .sidebar-foot {
    border-top: 1px solid var(--border-base);
    padding-top: var(--space-3);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .warn-badge {
    font-size: 11px;
    color: var(--warning);
    padding: var(--space-1) var(--space-2);
    background: var(--bg-hover);
    border-radius: var(--radius-sm);
    cursor: help;
  }

  .clock {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
    padding-top: var(--space-1);
    color: var(--fg-subtle);
    font-variant-numeric: tabular-nums;
  }

  .clock-date {
    font-size: 11px;
    white-space: nowrap;
  }

  .clock-time {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--fg-muted);
  }

  .content {
    flex: 1;
    overflow-y: auto;
    padding: var(--space-6) var(--space-8);
  }

  .page-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: var(--space-4);
  }

  .page-head h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 600;
  }

  .doc-title {
    font-size: 12px;
    color: var(--fg-subtle);
  }

  .notice {
    background: var(--bg-elevated);
    border: 1px solid var(--border-base);
    border-left: 3px solid var(--warning);
    border-radius: var(--radius-md);
    padding: var(--space-3) var(--space-4);
    margin-bottom: var(--space-4);
    font-size: 13px;
    color: var(--fg-muted);
  }

  .notice.warn ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-6);
  }

  .notice code {
    font-family: var(--font-mono);
    font-size: 12px;
  }
</style>
