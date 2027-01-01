<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    api,
    formatSize,
    type AppConfig,
    type CaptureProbe,
    type ShortcutFailure,
  } from "../lib/tauri";
  import {
    cacheHub,
    configCache,
    settingsCache,
    pluginsCache,
    ensureFresh,
    forceRefresh,
    ensureExportEnv,
    touch,
  } from "../lib/cache-hub.svelte";
  import { t, setLocale, isLocale, ensureLocale } from "../lib/i18n.svelte";
  import { captureErrorAdvice, errorText } from "../lib/capture-error";
  import { askConfirm } from "../lib/dialog.svelte";
  import { configFingerprint, settingsState } from "../lib/settings-state.svelte";
  import {
    setWarnings,
    noticeText,
    type UserNotice,
  } from "../lib/warnings.svelte";
  import Toggle from "../lib/components/Toggle.svelte";

  let { config = $bindable() }: { config: AppConfig | null } = $props();

  let message = $state<string | null>(null);
  /** 最近一次保存返回的提示（带 code，渲染时本地化） */
  let savedWarnings = $state<UserNotice[]>([]);

  /**
   * 清理分类 id → 词典 key 的静态映射。
   *
   * 不能写成 `t(\`settings.storageCat.${id}\`)`：i18n 校验脚本按字面量
   * 识别 key，动态拼接出来的 key 会被判成「孤儿」。写成映射表即可。
   */
  const STORAGE_CAT_KEY: Record<string, string> = {
    serverLogs: "settings.storageCat.serverLogs",
    asrProbe: "settings.storageCat.asrProbe",
    exportTmp: "settings.storageCat.exportTmp",
    asrStage: "settings.storageCat.asrStage",
    chunks: "settings.storageCat.chunks",
  };
  // 环境探测结果来自模块级缓存：再次进入直接渲染上次结果，不会先闪空态。
  // 麦克风自检不缓存 —— 它真的会打开设备，结果与当下硬件相关。
  const kwsStatus = $derived(settingsCache.kwsStatus);
  const diarStatus = $derived(settingsCache.diarStatus);
  const exportEnv = $derived(settingsCache.exportEnv);
  /** 麦克风自检结果（和环境体检一起刷新） */
  let micProbe = $state<CaptureProbe | null>(null);
  /** 口令唤醒面板自己的麦克风检测结果（开启口令的前置校验） */
  let kwsMicProbe = $state<CaptureProbe | null>(null);
  let kwsMicChecking = $state(false);
  const exporters = $derived(settingsCache.exporters);
  let simplifying = $state(false);
  /** 全局快捷键注册失败项（被占用 / 平台不支持 / 键位重复） */
  let shortcutFailures = $state<ShortcutFailure[]>([]);
  let error = $state<string | null>(null);
  /** 「清理存储空间」进行中 */
  let storageBusy = $state(false);
  /** 应用版本号（来自后端 `app_info`） */
  const appVersion = $derived(settingsCache.appVersion);

  /**
   * 磁盘上的配置快照（模块级，跨页面挂载保留）。
   *
   * 即时保存时用它当底：只把**开关类**字段换成当前值写回去，参数区里还没
   * 保存的改动原样留着。否则用户敲了一半并发数，顺手拨了个开关，半成品就
   * 被写进磁盘了 —— 那比「不保存」更让人困惑。
   */
  const savedConfig = $derived(settingsState.savedConfig);

  /** 某字段相对已保存基线是否有改动（行内「待保存」标签只在真有改动时显示） */
  function unsaved<T>(sel: (c: AppConfig) => T): boolean {
    if (!config || !savedConfig) return false;
    return JSON.stringify(sel(config)) !== JSON.stringify(sel(savedConfig));
  }

  /**
   * 取一份**普通对象**的配置副本。
   *
   * 不能用 `structuredClone`：Svelte 5 的 `$state` 是 Proxy，
   * `structuredClone` 克隆不了 Proxy，运行期直接抛
   * 「Failed to execute 'structuredClone' … could not be cloned」。
   * `$state.snapshot` 才是 Svelte 5 取深快照的正解。
   */
  function plainCopy(c: AppConfig): AppConfig {
    return $state.snapshot(c);
  }

  onMount(async () => {
    try {
      /*
       * 基线必须是磁盘上的那份：页面里的 `config` 可能含上次未保存的改动，
       * 拿它当「已保存」会让保存按钮变灰、参数静默丢失。
       *
       * `configCache.config` 本身就是磁盘回读值（整份保存后重新读盘），
       * 缓存命中时直接用它，省掉每次进页面一次 `getConfig()` 的 IPC。
       */
      const disk = configCache.config ?? (await api.getConfig());
      configCache.config = disk;
      const prev = settingsState.savedConfig;
      const hadUnsaved =
        prev !== null &&
        config !== null &&
        configFingerprint(config) !== configFingerprint(prev);
      // 没有未保存参数 → 用磁盘值覆盖内存，让界面显示真实生效值
      if (!config || !hadUnsaved) config = disk;
      // 基线永远是磁盘值：即使保留草稿，保存按钮也保持可用
      settingsState.savedConfig = plainCopy(disk);
      await ensureFresh("config");
      await refreshShortcutFailures();
      // 麦克风只在首次进入时探测：`captureProbe` 会真开一次采集设备，
      // 每次切页都跑一遍在「设置页来回切换」时明显拖慢首帧。
      if (!settingsCache.micProbed) {
        settingsCache.micProbed = true;
        await Promise.all([autoFillPandocPath(), checkMic()]);
      } else {
        await autoFillPandocPath();
      }
    } catch (e) {
      // 拉不到配置时不能停在「加载中」——否则页面看起来像一直在等
      error = e instanceof Error ? e.message : String(e);
    }
  });

  /** 把「是否有未保存参数」同步给 App：离开设置页时据此确认 */
  $effect(() => {
    settingsState.dirty = paramsDirty;
  });

  /** 其他页面 touch("config") 后（如模型页保存密钥），本页自动刷新环境信息 */
  $effect(() => {
    if (cacheHub.dirty["config"]) void ensureFresh("config");
  });

  // ── 保存策略 ────────────────────────────────────────────────
  //
  // 开关类：立即应用并保存，弹「已生效」；用户不必再点一次保存。
  // 参数类（数字、路径、唤醒词等）：攒着，统一由底部「保存更改」提交。
  //
  // 脏检查只看参数类字段 —— 开关本来就即时保存，不该显示成「未保存」。

  /** 有参数还没保存（整份配置指纹；即时保存的字段会同步基线，不会误报） */
  const paramsDirty = $derived(
    config && savedConfig
      ? configFingerprint(config) !== configFingerprint(savedConfig)
      : false,
  );

  /**
   * 构造「只含开关类改动」的写入载荷。
   *
   * 显式列出开关字段而不是泛泛地「把 config 存一下」—— 这样参数区的未保存
   * 改动不会被顺手写进磁盘。分类在这里一目了然，也便于日后加开关。
   */
  function buildInstantPayload(): AppConfig {
    if (!config) throw new Error("配置尚未加载");
    const p = plainCopy(savedConfig ?? config);
    p.theme = config.theme;
    p.language = config.language;
    p.scan.recursive = config.scan.recursive;
    p.tasks.auto_asr = config.tasks.auto_asr;
    p.tasks.auto_llm = config.tasks.auto_llm;
    p.text.chinese_simplified = config.text.chinese_simplified;
    p.kws.enabled = config.kws.enabled;
    p.kws.play_sound = config.kws.play_sound;
    p.kws.show_popup = config.kws.show_popup;
    p.ui.tray_enabled = config.ui.tray_enabled;
    p.ui.close_to_tray = config.ui.close_to_tray;
    p.ui.minimize_to_tray = config.ui.minimize_to_tray;
    p.ui.autostart = config.ui.autostart;
    p.shortcuts.enabled = config.shortcuts.enabled;
    p.export.pdf_engine = config.export.pdf_engine;
    p.export.default_exporter = config.export.default_exporter;
    p.archive.strategy = config.archive.strategy;
    p.recycle.retention_days = config.recycle.retention_days;
    return p;
  }

  /**
   * 即时保存失败时把开关字段回滚到磁盘基线。
   *
   * `setConfig` 失败可能已被后端整体回滚，也可能压根没写盘；无论哪种，
   * 界面都不能停留在「显示已开启、实际仍是旧值」。参数区草稿不在回滚范围内。
   */
  function restoreInstantFieldsFromSaved() {
    if (!config || !savedConfig) return;
    config.theme = savedConfig.theme;
    config.language = savedConfig.language;
    config.scan.recursive = savedConfig.scan.recursive;
    config.tasks.auto_asr = savedConfig.tasks.auto_asr;
    config.tasks.auto_llm = savedConfig.tasks.auto_llm;
    config.text.chinese_simplified = savedConfig.text.chinese_simplified;
    config.kws.enabled = savedConfig.kws.enabled;
    config.kws.play_sound = savedConfig.kws.play_sound;
    config.kws.show_popup = savedConfig.kws.show_popup;
    config.ui.tray_enabled = savedConfig.ui.tray_enabled;
    config.ui.close_to_tray = savedConfig.ui.close_to_tray;
    config.ui.minimize_to_tray = savedConfig.ui.minimize_to_tray;
    config.ui.autostart = savedConfig.ui.autostart;
    config.shortcuts.enabled = savedConfig.shortcuts.enabled;
    config.export.pdf_engine = savedConfig.export.pdf_engine;
    config.export.default_exporter = savedConfig.export.default_exporter;
    config.archive.strategy = savedConfig.archive.strategy;
    config.recycle.retention_days = savedConfig.recycle.retention_days;
  }

  // ── 配置写入串行化 ────────────────────────────────────────────
  //
  // 即时保存、pandoc 路径回填、整份保存都会调用 `api.setConfig`。
  // 并发调用时后返回的请求可能拿旧快照覆盖先落盘的字段，因此所有写入
  // 排进同一条 promise 链；即时保存的连续变更合并成一个待执行任务，
  // 真正执行时才基于最新 `savedConfig` + 当前 `config` 组装载荷。

  /** 配置写入串行链尾：同一时刻最多一个 setConfig 在飞。 */
  let configWriteChain: Promise<void> = Promise.resolve();

  function enqueueConfigWrite(job: () => Promise<void>): Promise<void> {
    const run = configWriteChain.then(job);
    configWriteChain = run.catch(() => {});
    return run;
  }

  /** 已有待执行的即时保存任务（连续变更合并进同一个任务）。 */
  let instantJobScheduled = false;
  /** 等待下一个即时保存任务完成的调用方。 */
  let instantWaiters: Array<() => void> = [];

  /** 保存：参数区统一提交（连同开关一起写盘） */
  async function save() {
    if (!config) return;
    await enqueueConfigWrite(async () => {
      if (!config) return;
      error = null;
      message = null;
      try {
        const warns = await api.setConfig(config);
        // 后端会归一化（空串回默认、数值夹到合法区间）；回读磁盘，
        // 让界面显示的值与真正生效的值一致，基线也用它。
        const disk = await api.getConfig();
        config = disk;
        configCache.config = disk;
        settingsState.savedConfig = plainCopy(disk);
        touch("config");
        await refreshShortcutFailures();
        // 警告内容就地展示（可折叠），同时刷新外壳横幅 —— 否则用户只看到
        // 「已保存，3 项提示」却永远读不到那 3 句是什么（P2-15）。
        setWarnings(warns);
        savedWarnings = warns;
        message =
          warns.length > 0
            ? t("settings.savedWithWarnings", { n: warns.length })
            : t("settings.configSaved");
      } catch (e) {
        // 后端可能因托盘创建/开机启动项写入失败而回滚了配置：把开关恢复到已保存状态，
        // 不留下「界面显示开启、实际没生效」的假象。
        restoreInstantFieldsFromSaved();
        error = e instanceof Error ? e.message : String(e);
      }
    });
  }

  /** 托盘总开关：关闭时同时清空所有联动开关，并立即写盘。 */
  function onTrayEnabledChange(enabled: boolean) {
    if (!config) return;
    if (!enabled) {
      config.ui.close_to_tray = false;
      config.ui.minimize_to_tray = false;
      config.ui.autostart = false;
    }
    void saveInstant();
  }

  /** 读回快捷键注册状态：保存设置后旧失败项可能已消失，别一直挂着 */
  /** 打开归档目录：目录不存在时后端会先创建 */
  async function openArchiveDir() {
    error = null;
    try {
      await api.archiveOpenDir();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 选择默认导出文件夹（空 = 使用数据目录里的 exports） */
  async function chooseExportDir() {
    if (!config) return;
    error = null;
    try {
      const dir = await open({ directory: true, multiple: false });
      // 只填入值，统一走底部「保存配置」—— 与同面板的 pandoc 路径一致
      if (typeof dir === "string" && dir.trim()) {
        config.export.default_dir = dir;
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 恢复默认导出文件夹 */
  function clearExportDir() {
    if (!config) return;
    config.export.default_dir = null;
  }

  async function refreshShortcutFailures() {
    try {
      shortcutFailures = await api.shortcutsStatus();
    } catch {
      shortcutFailures = [];
    }
  }

  /** 失败项里的动作标识 → 本地化名称 */
  function shortcutActionLabel(action: string): string {
    if (action === "record") return t("settings.shortcutRecord");
    if (action === "kws") return t("settings.shortcutKws");
    if (action === "silence") return t("settings.shortcutSilence");
    return action;
  }

  /** `duplicate` 是后端约定的固定码，其余是系统原始错误 */
  function shortcutReasonText(reason: string): string {
    return reason === "duplicate"
      ? t("settings.shortcutDuplicate")
      : t("settings.shortcutRejected", { reason });
  }

  /**
   * 开关类设置的即时保存。
   *
   * 改完立刻写盘并提示「已生效」—— 用户最怕的就是「改了不知道有没有生效」。
   * 只写开关类字段，参数区的未保存改动原样保留（见 `buildInstantPayload`）。
   *
   * 快速连续切换会合并：一次任务执行期间新来的请求只排下一个任务，
   * 真正执行时基于最新 `savedConfig` 与当前 `config` 组装载荷，避免并发
   * `setConfig` 后返回者用旧字段覆盖新值。
   */
  function saveInstant(): Promise<void> {
    if (!config) return Promise.resolve();
    return new Promise<void>((resolve) => {
      instantWaiters.push(resolve);
      if (instantJobScheduled) return;
      instantJobScheduled = true;
      void enqueueConfigWrite(async () => {
        instantJobScheduled = false;
        // 取走本任务覆盖的等待者；执行期间新来的请求会排下一个任务。
        const waiters = instantWaiters;
        instantWaiters = [];
        try {
          await commitInstant();
        } finally {
          for (const done of waiters) done();
        }
      });
    });
  }

  /** 真正执行一次即时保存：在任务开始时才组装最新载荷。 */
  async function commitInstant() {
    if (!config) return;
    error = null;
    message = null;
    try {
      const payload = buildInstantPayload();
      const warns = await api.setConfig(payload);
      // 基线只更新开关部分对应的磁盘状态；参数区的草稿仍然保留
      settingsState.savedConfig = plainCopy(payload);
      configCache.config = plainCopy(payload);
      touch("config");
      await refreshShortcutFailures();
      setWarnings(warns);
      savedWarnings = warns;
      message =
        warns.length > 0
          ? t("settings.savedWithWarnings", { n: warns.length })
          : t("settings.applied");
    } catch (e) {
      // 即时保存失败：把本次提交的开关字段全部退回磁盘基线，避免界面长期显示假状态。
      restoreInstantFieldsFromSaved();
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 环境体检：重新探测导出环境与插件，并重跑一次麦克风自检 */
  async function checkExport() {
    await forceRefresh("config");
    // `fetchConfig` 的重活部分是后台跑的，函数本身会提前返回；
    // 这里必须显式等体检结果，否则路径回填读到的是上一次的值（P3-11）。
    await ensureExportEnv(true);
    await Promise.all([autoFillPandocPath(), checkMic()]);
  }

  /** 麦克风自检：真正打开一次设备，权限、占用、设备缺失都能测出来 */
  async function checkMic() {
    try {
      micProbe = await api.captureProbe(null);
    } catch (e) {
      micProbe = {
        ok: false,
        device_name: null,
        requested_device: null,
        sample_rate: 0,
        channels: 0,
        frames: 0,
        peak_level: 0,
        signal_ok: false,
        available_devices: [],
        error: { kind: "other", message: errorText(e) },
      };
    }
  }

  async function openMicSettings() {
    try {
      await api.openMicSettings();
    } catch (e) {
      error = errorText(e);
    }
  }

  /**
   * 口令唤醒的麦克风检测。
   *
   * 口令必须靠麦克风听声音 —— 设备坏了、权限被拒、被别的程序独占，
   * 开了口令也永远听不见，用户只会以为「模型坏了」。所以开启口令前
   * 先真正打开一次设备：测得过才让开。
   */
  async function checkKwsMic() {
    if (kwsMicChecking) return;
    kwsMicChecking = true;
    try {
      kwsMicProbe = await api.captureProbe(null);
    } catch (e) {
      kwsMicProbe = {
        ok: false,
        device_name: null,
        requested_device: null,
        sample_rate: 0,
        channels: 0,
        frames: 0,
        peak_level: 0,
        signal_ok: false,
        available_devices: [],
        error: { kind: "other", message: errorText(e) },
      };
    } finally {
      kwsMicChecking = false;
    }
  }

  /**
   * 口令唤醒开关：必须先通过麦克风检测才能打开。
   *
   * 已经开着的时候允许关掉 —— 检测失败不该把用户锁死在开着的状态里。
   */
  async function onKwsEnabledChange(enabled: boolean) {
    if (!config) return;
    if (enabled && !kwsMicProbe?.ok) {
      // 没测过或测不过：先测一次，测过了再开
      await checkKwsMic();
      if (!kwsMicProbe?.ok) {
        config.kws.enabled = false;
        error = t("settings.kwsNeedMic");
        return;
      }
    }
    config.kws.enabled = enabled;
    await saveInstant();
  }

  /**
   * 输入框空着而 PATH 里能找到 pandoc 时，把路径填进配置并保存。
   *
   * 用户看到的「环境体检里有路径、输入框却是空的」就是这里没做：
   * 检测只显示，不回填。查找顺序仍是 PATH 优先，所以存下的旧路径
   * 不会盖过系统里更新的一份。
   */
  async function autoFillPandocPath() {
    if (!config || !savedConfig || !exportEnv?.pandoc_path) return;
    if (config.export.pandoc_path?.trim()) return;
    const path = exportEnv.pandoc_path;
    config.export.pandoc_path = path;
    await enqueueConfigWrite(async () => {
      if (!config || !savedConfig) return;
      if (settingsState.savedConfig?.export.pandoc_path?.trim()) return;
      try {
        // 只写这一个路径，不把参数区里其他未保存的改动一并写进去
        const payload = buildInstantPayload();
        payload.export.pandoc_path = path;
        const warns = await api.setConfig(payload);
        settingsState.savedConfig = plainCopy(payload);
        // 与其他写入点一致：同步共享缓存，避免别的页面按陈旧磁盘快照回写
        configCache.config = plainCopy(payload);
        setWarnings(warns);
        touch("config");
      } catch {
        // 存不上也不影响界面 —— 用户按「保存配置」时还会再存一次
      }
    });
  }

  /**
   * 把已有文稿批量转成简体。
   *
   * 只处理转写稿与提炼稿，用户手写的编辑稿不动 —— 所以要有明确的确认框，
   * 让用户知道这一步会改历史数据。
   */
  async function simplifyAll() {
    const ok = await askConfirm(t("settings.simplifyAllConfirm"));
    if (!ok) return;
    simplifying = true;
    error = null;
    message = null;
    try {
      const n = await api.transcriptsSimplifyAll();
      touch("transcripts");
      message = t("settings.simplifyAllDone", { n });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      simplifying = false;
    }
  }

  /**
   * 立即应用主题（不等保存）。
   *
   * 主题是纯前端表现（`data-theme` 属性驱动 CSS 变量），选中即生效，
   * 没必要等到保存配置 —— 否则用户会以为「主题切换要重启才生效」。
   */
  function applyThemeNow() {
    if (!config) return;
    const pref = config.theme;
    const resolved =
      pref === "light" || pref === "dark"
        ? pref
        : window.matchMedia("(prefers-color-scheme: dark)").matches
          ? "dark"
          : "light";
    document.documentElement.setAttribute("data-theme", resolved);
  }

  /**
   * 主题下拉变更：立即生效 + 保存。
   *
   * 从事件目标直接取值，而不是读 `config.theme` —— 不依赖
   * `bind:value` 与 `onchange` 的执行顺序。
   */
  function onThemeChange(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    if (config) config.theme = value as AppConfig["theme"];
    applyThemeNow();
    void saveInstant();
  }

  /**
   * 语言下拉变更：立即切换 + 保存。
   *
   * `system` 的实际语言由后端按系统区域解析（它同时要喂 ASR 语言提示），
   * 前端去问一个结果就好，不重复实现一套探测。
   */
  async function onLanguageChange(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    try {
      const code = value === "system" ? String(await api.uiLocale()) : value;
      const locale = isLocale(code) ? code : "zh";
      await ensureLocale(locale);
      setLocale(locale);
    } catch {
      setLocale("zh");
    }
    await saveInstant();
  }

  /**
   * PDF 引擎 / 默认导出插件下拉。
   *
   * 空串一律存 `null`：后端的 `pdf_engine` 是 `Option<String>`，存个空串会被
   * 当成「用户指定了引擎，名字叫空字符串」，拼出 `--pdf-engine=` 直接失败。
   */
  function onPdfEngineChange(e: Event) {
    if (!config) return;
    const v = (e.currentTarget as HTMLSelectElement).value;
    config.export.pdf_engine = v || null;
    void saveInstant();
  }

  /** 引擎键 + 来源，让「自动」到底用了谁、是否来自插件一目了然。 */
  function pdfEngineLabel(engine: string): string {
    const detail = exportEnv?.pdf_engine_details?.find((d) => d.key === engine);
    if (!detail) return engine;
    if (detail.source !== "plugin") return `${engine} · ${t("settings.pdfEngineFromPath")}`;
    return `${engine} · ${t("settings.pdfEngineFromPlugin", {
      name: detail.plugin_name ?? detail.plugin_id ?? "?",
    })}`;
  }

  function onDefaultExporterChange(e: Event) {
    if (!config) return;
    const v = (e.currentTarget as HTMLSelectElement).value;
    config.export.default_exporter = v || null;
    void saveInstant();
  }

  /**
   * 「清理存储空间」：先统计再确认，最后逐类报告。
   *
   * 后端有任务在跑时会**拒绝**清理（正在写的分片被删会让任务失败），
   * 这里把拒绝原因直接展示出来，而不是让 Promise 静默 reject。
   */
  async function cleanupStorage() {    if (storageBusy) return;
    error = null;
    message = null;
    storageBusy = true;
    try {
      const usage = await api.storageUsage();
      if (usage.active_tasks > 0) {
        message = t("settings.storageBusy", { n: String(usage.active_tasks) });
        return;
      }
      if (usage.total_bytes === 0 || usage.categories.length === 0) {
        message = t("settings.storageNothing");
        return;
      }
      // 逐类列出「名称 + 条数 + 大小」，让用户在按下确认前就知道会删什么
      const lines = usage.categories.map((c) => {
        const name = t(STORAGE_CAT_KEY[c.id] ?? c.id);
        return `· ${name}　${c.count}　${formatSize(c.bytes)}`;
      });
      const ok = await askConfirm(
        `${t("settings.storageConfirm", { size: formatSize(usage.total_bytes) })}\n\n${lines.join("\n")}`,
        { danger: true },
      );
      if (!ok) return;

      const outcomes = await api.storageCleanup();
      const freed = outcomes.reduce((n, o) => n + o.freed_bytes, 0);
      const failed = outcomes.filter((o) => o.errors.length > 0).length;
      message =
        failed > 0
          ? t("settings.storageDonePartial", { size: formatSize(freed), n: String(failed) })
          : t("settings.storageDone", { size: formatSize(freed) });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      storageBusy = false;
    }
  }

  function addWakeWord() {
    if (!config) return;
    config.kws.wake_words.push(t("settings.defaultWakeWord"));
    config.kws.thresholds.push(0.25);
  }
  function removeWakeWord(i: number) {
    if (!config) return;
    config.kws.wake_words.splice(i, 1);
    config.kws.thresholds.splice(i, 1);
  }
</script>

{#if !config}
  {#if error}
    <div class="error">{error}</div>
  {:else}
    <p class="empty">{t("settings.loading")}</p>
  {/if}
{:else}
  <div class="settings">
    {#if message}
      <div class="notice">{message}</div>
    {/if}
    {#if savedWarnings.length > 0}
      <details class="save-warnings">
        <summary>{t("settings.savedWarningsTitle")}</summary>
        <ul>
          {#each savedWarnings as w, i (w.code + i)}
            <li>{noticeText(w)}</li>
          {/each}
        </ul>
      </details>
    {/if}
    {#if error}
      <div class="error">{error}</div>
    {/if}

    <!--
      通用置顶：语言与主题是用户最常切换的两项，藏在页面中间要往下滚才找得到。
      「跟随系统 / 浅色 / 深色」是主题的唯一入口 —— 侧栏底部的主题滑块已移除。

      归类说明（全页通用）：
      - **开关 / 下拉**（绿色小标「即时生效」）：改完立刻应用并保存，弹「已生效」。
      - **数字 / 路径 / 词表**（橙色小标「待保存」）：改完点底部「保存更改」才写盘。
    -->
    <div class="panel">
      <h3>{t("settings.general")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.uiLanguage")}</span>
        <select
          bind:value={config.language}
          onchange={onLanguageChange}
          aria-label={t("settings.uiLanguage")}
        >
          <option value="system">{t("settings.languageSystem")}</option>
          <option value="zh">{t("settings.languageChinese")}</option>
          <option value="en">{t("settings.languageEnglish")}</option>
          <option value="ja">{t("settings.languageJapanese")}</option>
          <option value="ko">{t("settings.languageKorean")}</option>
          <option value="es">{t("settings.languageSpanish")}</option>
          <option value="fr">{t("settings.languageFrench")}</option>
          <option value="de">{t("settings.languageGerman")}</option>
          <option value="ru">{t("settings.languageRussian")}</option>
          <option value="pt">{t("settings.languagePortuguese")}</option>
        </select>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <p class="hint block">{t("settings.hintLanguageModels")}</p>
      <div class="row">
        <span class="row-label">{t("settings.theme")}</span>
        <select
          bind:value={config.theme}
          onchange={onThemeChange}
          aria-label={t("settings.theme")}
        >
          <option value="system">{t("settings.themeSystem")}</option>
          <option value="light">{t("settings.themeLight")}</option>
          <option value="dark">{t("settings.themeDark")}</option>
        </select>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.recursiveScan")}</span>
        <Toggle
          bind:checked={config.scan.recursive}
          label={t("settings.recursiveScan")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.recycleRetention")}</span>
        <select
          bind:value={config.recycle.retention_days}
          onchange={() => void saveInstant()}
          aria-label={t("settings.recycleRetention")}
        >
          <option value={7}>{t("settings.recycleDays7")}</option>
          <option value={30}>{t("settings.recycleDays30")}</option>
          <option value={90}>{t("settings.recycleDays90")}</option>
        </select>
        <span class="hint">{t("settings.hintRecycleRetention")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
    </div>

    <!-- 窗口与托盘：紧跟通用设置（用户要求的自上而下顺序：通用 → 窗口与托盘 → 导出） -->
    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.windowAndTray")}</h3>
        <span class="badge" class:on={config.ui.tray_enabled}>
          {config.ui.tray_enabled ? t("settings.trayOn") : t("settings.trayOff")}
        </span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.trayEnabled")}</span>
        <Toggle
          bind:checked={config.ui.tray_enabled}
          label={t("settings.trayEnabled")}
          onchange={onTrayEnabledChange}
        />
        <span class="hint">{t("settings.hintTray")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.closeToTray")}</span>
        <Toggle
          bind:checked={config.ui.close_to_tray}
          disabled={!config.ui.tray_enabled}
          label={t("settings.closeToTray")}
          onchange={() => void saveInstant()}
        />
        <span class="hint">{t("settings.hintKeepRunning")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.minimizeToTray")}</span>
        <Toggle
          bind:checked={config.ui.minimize_to_tray}
          disabled={!config.ui.tray_enabled}
          label={t("settings.minimizeToTray")}
          onchange={() => void saveInstant()}
        />
        <span class="hint">{t("settings.hintMinimizeToTray")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.autostart")}</span>
        <Toggle
          bind:checked={config.ui.autostart}
          disabled={!config.ui.tray_enabled}
          label={t("settings.autostart")}
          onchange={() => void saveInstant()}
        />
        <span class="hint">{t("settings.hintAutostart")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
    </div>

    <!-- 全局快捷键：窗口失焦时也能起停录音 / 开关口令 / 打静默标记（PRD §3.13） -->
    <div class="panel">
      <h3>{t("settings.shortcuts")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.shortcutsEnabled")}</span>
        <Toggle
          bind:checked={config.shortcuts.enabled}
          label={t("settings.shortcutsEnabled")}
          onchange={() => void saveInstant()}
        />
        <span class="hint">{t("settings.shortcutsHint")}</span>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.shortcutRecord")}</span>
        <input
          bind:value={config.shortcuts.toggle_record}
          placeholder={t("settings.shortcutPlaceholder")}
          aria-label={t("settings.shortcutRecord")}
        />
        {#if unsaved((c) => c.shortcuts.toggle_record)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.shortcutKws")}</span>
        <input
          bind:value={config.shortcuts.toggle_kws}
          placeholder={t("settings.shortcutPlaceholder")}
          aria-label={t("settings.shortcutKws")}
        />
        {#if unsaved((c) => c.shortcuts.toggle_kws)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.shortcutSilence")}</span>
        <input
          bind:value={config.shortcuts.mark_silence}
          placeholder={t("settings.shortcutPlaceholder")}
          aria-label={t("settings.shortcutSilence")}
        />
        {#if unsaved((c) => c.shortcuts.mark_silence)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      {#if shortcutFailures.length > 0}
        <!-- 注册失败不能只写日志：用户改的键位没生效，必须当场说清楚 -->
        <div class="error">
          {t("settings.shortcutsFailed")}
          <ul>
            {#each shortcutFailures as f (f.action + f.shortcut)}
              <li>
                {shortcutActionLabel(f.action)} · <code>{f.shortcut}</code> —
                {shortcutReasonText(f.reason)}
              </li>
            {/each}
          </ul>
        </div>
      {/if}
    </div>

    <!--
      处理流程紧随其后：自动转写 / 自动整理 / 简繁转换也是一组高频开关。
      放在「任务」面板最底下时，它排在第十个面板里，一屏根本看不到 ——
      用户会以为「根本没有这个开关」。
    -->
    <div class="panel">
      <h3>{t("settings.flow")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.autoAsr")}</span>
        <Toggle
          bind:checked={config.tasks.auto_asr}
          label={t("settings.autoAsr")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.autoLlm")}</span>
        <Toggle
          bind:checked={config.tasks.auto_llm}
          label={t("settings.autoLlm")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.chineseSimplified")}</span>
        <Toggle
          bind:checked={config.text.chinese_simplified}
          label={t("settings.chineseSimplified")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.simplifyAll")}</span>
        <button class="small-btn" onclick={simplifyAll} disabled={simplifying}>
          {simplifying ? t("settings.simplifyAllRunning") : t("settings.simplifyAllAction")}
        </button>
        <span class="hint">{t("settings.hintSimplifyAll")}</span>
      </div>
      <p class="hint block">{t("settings.hintFlow")}</p>
    </div>

    <div class="panel">
      <h3>{t("settings.recording")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.maxDurationSecs")}</span>
        <input
          type="number"
          min="60"
          bind:value={config.recording.max_duration_secs}
          aria-label={t("settings.maxDurationSecs")}
        />
        {#if unsaved((c) => c.recording.max_duration_secs)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.silenceThreshold")}</span>
        <input
          type="number"
          min="0"
          step="0.0005"
          bind:value={config.recording.silence_threshold}
          aria-label={t("settings.silenceThreshold")}
        />
        {#if unsaved((c) => c.recording.silence_threshold)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.silenceWarnSecs")}</span>
        <input
          type="number"
          min="1"
          bind:value={config.recording.silence_warn_secs}
          aria-label={t("settings.silenceWarnSecs")}
        />
        {#if unsaved((c) => c.recording.silence_warn_secs)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
    </div>

    <div class="panel">
      <h3>{t("settings.archive")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.archiveStrategy")}</span>
        <select
          bind:value={config.archive.strategy}
          onchange={() => void saveInstant()}
          aria-label={t("settings.archiveStrategy")}
        >
          <option value="none">{t("settings.archiveNone")}</option>
          <option value="copy">{t("settings.archiveCopy")}</option>
          <option value="move">{t("settings.archiveMove")}</option>
        </select>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.archiveDir")}</span>
        <button class="small-btn" onclick={openArchiveDir}>
          {t("settings.openArchiveDir")}
        </button>
      </div>
      <p class="hint block">{t("settings.hintArchive")}</p>
    </div>

    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.wakeWord")}</h3>
        <span class="badge" class:on={config.kws.enabled}>
          {config.kws.enabled ? t("settings.enabled") : t("settings.disabled")}
        </span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.enable")}</span>
        <Toggle
          bind:checked={config.kws.enabled}
          label={t("settings.enable")}
          onchange={(v) => void onKwsEnabledChange(v)}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>

      <!--
        麦克风检测：口令必须靠麦克风听声音。设备坏了、权限被拒、
        被别的程序独占 —— 这三种情况开了口令也永远听不见，用户只会
        以为「模型坏了」。所以开启口令前先真正打开一次设备。
      -->
      <div class="row">
        <span class="row-label">{t("settings.kwsMicCheck")}</span>
        <button class="small-btn" onclick={checkKwsMic} disabled={kwsMicChecking}>
          {kwsMicChecking ? t("settings.kwsMicChecking") : t("settings.kwsMicCheckAction")}
        </button>
        {#if kwsMicProbe?.ok && kwsMicProbe.signal_ok}
          <span class="tag ok">
            ✓ {kwsMicProbe.device_name ?? t("settings.kwsMicOk")}
          </span>
        {:else if kwsMicProbe?.ok}
          <span class="tag warn">
            ⚠ {t("settings.micNoSignal")}
            <span class="env-advice">{captureErrorAdvice("silent_input")}</span>
          </span>
        {:else if kwsMicProbe}
          <span class="tag bad">
            ✗ {t("settings.kwsMicFail")}
            <span class="env-advice">{captureErrorAdvice(kwsMicProbe.error?.kind)}</span>
          </span>
          {#if kwsMicProbe.error?.kind === "access_denied"}
            <button class="small-btn" onclick={openMicSettings}>
              {t("settings.environmentMicOpenSettings")}
            </button>
          {/if}
        {/if}
      </div>

      <div class="wake-list">
        {#each config.kws.wake_words as _w, i (i)}
          <div class="wake-row">
            <input
              class="wake-name"
              bind:value={config.kws.wake_words[i]}
              aria-label={t("settings.wakeWordItem", { n: i + 1 })}
            />
            <input
              class="wake-th"
              type="number"
              min="0"
              max="1"
              step="0.05"
              bind:value={config.kws.thresholds[i]}
              aria-label={t("settings.thresholdItem", { n: i + 1 })}
            />
            <span class="hint">{t("settings.sensitivity")}</span>
            <button class="tiny-btn danger" onclick={() => removeWakeWord(i)}>{t("settings.delete")}</button>
          </div>
        {/each}
        <button class="small-btn" onclick={addWakeWord}>{t("settings.addWakeWord")}</button>
        {#if unsaved((c) => c.kws.wake_words) || unsaved((c) => c.kws.thresholds)}
          <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <p class="note">
        {@html t("settings.noteWakeWordUsage")}
      </p>
    </div>

    <div class="panel">
      <h3>{t("settings.tasks")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.concurrency")}</span>
        <input
          type="number"
          min="1"
          max="8"
          bind:value={config.tasks.concurrency}
          aria-label={t("settings.concurrency")}
        />
        {#if unsaved((c) => c.tasks.concurrency)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
        <span class="hint">{t("settings.hintConcurrency")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.maxRetry")}</span>
        <input
          type="number"
          min="0"
          max="10"
          bind:value={config.tasks.max_retry}
          aria-label={t("settings.maxRetry")}
        />
        {#if unsaved((c) => c.tasks.max_retry)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.chunkMaxMib")}</span>
        <input
          type="number"
          min="1"
          max="24"
          bind:value={config.tasks.chunk_max_mib}
          aria-label={t("settings.chunkMaxMib")}
        />
        <span class="hint">{t("settings.hintChunkMaxMib")}</span>
        {#if unsaved((c) => c.tasks.chunk_max_mib)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.chunkOverlapSecs")}</span>
        <input
          type="number"
          min="0"
          max="15"
          bind:value={config.tasks.chunk_overlap_secs}
          aria-label={t("settings.chunkOverlapSecs")}
        />
        {#if unsaved((c) => c.tasks.chunk_overlap_secs)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.taskTimeoutSecs")}</span>
        <input
          type="number"
          min="60"
          step="60"
          bind:value={config.tasks.task_timeout_secs}
          aria-label={t("settings.taskTimeoutSecs")}
        />
        <span class="hint">{t("settings.hintTaskTimeout")}</span>
        {#if unsaved((c) => c.tasks.task_timeout_secs)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
    </div>

    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.wakeEngine")}</h3>
        {#if kwsStatus}
          <span class="badge" class:on={kwsStatus.model_present}>
            {kwsStatus.model_present ? t("settings.modelReady") : t("settings.modelMissing")}
          </span>
        {/if}
      </div>
      {#if kwsStatus && !kwsStatus.model_present}
        <div class="notice">
          <strong>{t("settings.kwsModelMissingTitle")}</strong>
          <!-- 列出全部搜索路径：用户最常见的求助是「到底该放到哪个目录」 -->
          <ul class="path-list">
            {#each kwsStatus.searched_paths as p (p)}
              <li><code>{p}</code></li>
            {/each}
          </ul>
          {t("settings.kwsModelMissingHint")}
        </div>
      {/if}
      <!--
        启用开关只在「唤醒词」面板里放一个：两个面板各放一个会让用户以为
        有两个独立开关，实际是同一个字段。
        命令窗口 / 冷却时长原先在两个面板里各出现一次（改一处另一处不动，
        用户根本不知道该改哪个），现在只留在这里 —— 它们是引擎参数。
      -->
      <div class="row">
        <span class="row-label">{t("settings.commandWindowMs")}</span>
        <input
          type="number"
          min="1000"
          step="500"
          bind:value={config.kws.command_window_ms}
          aria-label={t("settings.commandWindowMs")}
        />
        <span class="hint">{t("settings.hintCommandWindow")}</span>
        {#if unsaved((c) => c.kws.command_window_ms)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.cooldownMs")}</span>
        <input
          type="number"
          min="0"
          step="500"
          bind:value={config.kws.cooldown_ms}
          aria-label={t("settings.cooldownMs")}
        />
        {#if unsaved((c) => c.kws.cooldown_ms)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.playSound")}</span>
        <Toggle
          bind:checked={config.kws.play_sound}
          label={t("settings.playSound")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.showPopup")}</span>
        <Toggle
          bind:checked={config.kws.show_popup}
          label={t("settings.showPopup")}
          onchange={() => void saveInstant()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <p class="note">
        {@html t("settings.noteWakeWordEngine")}
      </p>
    </div>

    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.diarization")}</h3>
        {#if diarStatus}
          <span class="badge" class:on={diarStatus.has_segmentation && diarStatus.has_embedding}>
            {diarStatus.has_segmentation && diarStatus.has_embedding
              ? t("settings.modelReady")
              : t("settings.modelMissing")}
          </span>
        {/if}
      </div>
      {#if diarStatus && !(diarStatus.has_segmentation && diarStatus.has_embedding)}
        <div class="notice">
          <strong>{t("settings.diarizationModelMissingTitle")}</strong>
          <ul class="path-list">
            {#each diarStatus.searched_paths as p (p)}
              <li><code>{p}</code></li>
            {/each}
          </ul>
          {t("settings.diarizationModelMissingHint")}
        </div>
      {/if}
      <p class="note">
        {@html t("settings.noteDiarization")}
      </p>
    </div>

    <div class="panel">
      <h3>{t("settings.export")}</h3>
      <div class="row">
        <span class="row-label">{t("settings.pandocPath")}</span>
        <input
          bind:value={config.export.pandoc_path}
          placeholder={t("settings.placeholderPandocPath")}
          aria-label={t("settings.pandocPath")}
        />
        {#if unsaved((c) => c.export.pandoc_path)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.exportDefaultDir")}</span>
        <input
          bind:value={config.export.default_dir}
          placeholder={t("settings.exportDefaultDirPlaceholder")}
          aria-label={t("settings.exportDefaultDir")}
        />
        <button class="small-btn" onclick={chooseExportDir}>
          {t("settings.exportDefaultDirChoose")}
        </button>
        <button class="small-btn" onclick={clearExportDir}>
          {t("settings.exportDefaultDirClear")}
        </button>
        {#if unsaved((c) => c.export.default_dir)}
        <span class="tag pending">{t("settings.tagPending")}</span>
        {/if}
      </div>
      <div class="row">
        <span class="row-label">{t("settings.pdfEngine")}</span>
        <!--
          只能从**实测存在**的引擎里选：手填一个没装的引擎名不会报错，
          只会在导 PDF 时失败。没有可选引擎就说明当前环境导不了 PDF。
        -->
        <select
          value={config.export.pdf_engine ?? ""}
          onchange={onPdfEngineChange}
          aria-label={t("settings.pdfEngine")}
        >
          <option value="">{t("settings.pdfEngineAuto")}</option>
          {#each exportEnv?.pdf_engines ?? [] as engine (engine)}
            <option value={engine}>{pdfEngineLabel(engine)}</option>
          {/each}
        </select>
        {#if exportEnv && exportEnv.pdf_engines.length === 0}
          <span class="hint">{t("settings.hintNoPdfEngine")}</span>
        {/if}
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.defaultExporter")}</span>
        <select
          value={config.export.default_exporter ?? ""}
          onchange={onDefaultExporterChange}
          aria-label={t("settings.defaultExporter")}
        >
          <option value="">{t("settings.defaultExporterNone")}</option>
          {#each exporters as p (p.id)}
            <option value={p.id}>
              {p.name}{p.source === "bundled" ? ` (${t("settings.exporterBundled")})` : ""}
            </option>
          {/each}
        </select>
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      {#if exportEnv}
        <p class="note">
          {exportEnv.pandoc_ok
            ? t("settings.pandocFound", {
                version: exportEnv.pandoc_version ?? "?",
                path: exportEnv.pandoc_path ?? "?",
              })
            : t("settings.pandocMissing")}
          {#if exportEnv.pandoc_source === "path"}
            {t("settings.pandocSourcePath")}
          {:else if exportEnv.pandoc_source === "configured"}
            {t("settings.pandocSourceConfigured")}
          {:else if exportEnv.pandoc_source === "plugin"}
            {t("settings.pandocSourcePlugin")}
          {/if}
        </p>
      {:else if pluginsCache.exportEnvLoading}
        <p class="note">{t("plugins.envChecking")}</p>
      {:else if pluginsCache.exportEnvError}
        <p class="note">{t("plugins.envProbeFailed")} — {pluginsCache.exportEnvError}</p>
      {/if}
    </div>

    <!--
      环境体检原先叫「导出环境体检」、放在插件页。它描述的是「这台机器上
      有哪些外部工具」，放在设置页比插件页有意义 —— 用户改完 pandoc 路径
      往下看一眼就知道了。ffmpeg 只体检不限制：当前音频解码走内置解码器。
    -->
    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.environmentTitle")}</h3>
        <div class="head-actions">
          <button class="small-btn" onclick={cleanupStorage} disabled={storageBusy}>
            {storageBusy ? t("settings.storageBusyLabel") : t("settings.storageCleanup")}
          </button>
          <button class="small-btn" onclick={checkExport}>
            {t("settings.environmentRecheck")}
          </button>
        </div>
      </div>

      {#if pluginsCache.exportEnvLoading}
        <p class="note">{t("plugins.envChecking")}</p>
      {:else if pluginsCache.exportEnvError}
        <p class="note">
          {t("plugins.envProbeFailed")} — {pluginsCache.exportEnvError}
          <button class="small-btn" onclick={checkExport}>{t("plugins.envRetry")}</button>
        </p>
      {/if}

      {#if exportEnv}
        <dl class="specs">
          <div>
            <dt>pandoc</dt>
            <dd>
              {#if exportEnv.pandoc_ok}
                <span class="ok">✓</span>
                {exportEnv.pandoc_version} — <code>{exportEnv.pandoc_path}</code>
              {:else}
                <span class="bad">✗ {t("settings.environmentNotInstalled")}</span>
              {/if}
            </dd>
          </div>
          <div>
            <dt>{t("settings.environmentPdfEngine")}</dt>
            <dd>
              {#if exportEnv.pdf_engines.length > 0}
                <span class="ok">✓</span>
                {exportEnv.pdf_engines
                  .map(pdfEngineLabel)
                  .join(t("settings.environmentListSeparator"))}
              {:else}
                <span class="bad">✗ {t("settings.environmentNotDetected")}</span>{t(
                  "settings.environmentPdfEngineRecommended",
                )}
              {/if}
            </dd>
          </div>
          <div>
            <dt>{t("settings.environmentCjkFont")}</dt>
            <dd>
              {#if exportEnv.cjk_font}
                <span class="ok">✓</span> {exportEnv.cjk_font_name}
              {:else}
                <span class="bad">✗ {t("settings.environmentNotDetected")}</span>
              {/if}
            </dd>
          </div>
          <div>
            <dt>ffmpeg</dt>
            <dd>
              {#if exportEnv.ffmpeg_ok}
                <span class="ok">✓</span>
                {#if exportEnv.ffmpeg_version}{exportEnv.ffmpeg_version} —{/if}
                <code>{exportEnv.ffmpeg_path}</code>
              {:else if exportEnv.ffmpeg_path}
                <!-- 找到了文件但 -version 失败：路径可疑（占位文件、架构不符、权限） -->
                <span class="bad">✗ {t("settings.environmentFfmpegBroken")}</span>
                <code>{exportEnv.ffmpeg_path}</code>
              {:else}
                <span class="bad">✗ {t("settings.environmentNotDetected")}</span>{t(
                  "settings.environmentFfmpegOptional",
                )}
              {/if}
            </dd>
          </div>
          <!--
            麦克风：真正打开一次设备再释放。权限没开、被别的程序独占、
            设备没插，三种情况在这里就能看出来，不必等用户点了录音才报错。
          -->
          <div>
            <dt>{t("settings.environmentMic")}</dt>
            <dd>
              {#if !micProbe}
                —
              {:else if micProbe.ok && micProbe.signal_ok}
                <span class="ok">✓</span>
                {micProbe.device_name}
                {#if micProbe.sample_rate}
                  <code>{micProbe.sample_rate} Hz</code>
                {/if}
              {:else if micProbe.ok}
                <span class="warnmark">⚠ {t("settings.micNoSignal")}</span>
                <span class="env-advice">{captureErrorAdvice("silent_input")}</span>
              {:else}
                <span class="bad">✗ {t("settings.environmentMicUnavailable")}</span>
                <span class="env-advice">{captureErrorAdvice(micProbe.error?.kind)}</span>
                {#if micProbe.error?.kind === "access_denied"}
                  <button class="small-btn" onclick={openMicSettings}>
                    {t("settings.environmentMicOpenSettings")}
                  </button>
                {/if}
              {/if}
            </dd>
          </div>
        </dl>

        {#if exportEnv.notes.length > 0}
          <ul class="env-notes">
            {#each exportEnv.notes as n, i (n.code + i)}
              <li>{noticeText(n)}</li>
            {/each}
          </ul>
        {/if}

        <p class="note">{t("settings.environmentNote")}</p>
      {/if}
    </div>

    <div class="about">
      <img class="about-icon" src="/icon.png" alt="" aria-hidden="true" />
      <span class="about-name">{t("about.productNameFull")}</span>
      {#if appVersion}
        <span class="about-version mono">v{appVersion}</span>
      {/if}
      <span class="about-slogan">{t("about.slogan")}</span>
    </div>

    <!--
      参数区的统一保存入口。
      开关类不经过这里 —— 它们改完就生效并写盘了。
    -->
    {#if paramsDirty}
      <!-- 干净时不显示底栏（避免“待保存”噪音）；有改动才出现 -->
      <div class="save-bar dirty">
        <span class="save-hint">{t("settings.pendingHint")}</span>
        <button class="save-btn" onclick={save}>{t("settings.saveConfig")}</button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .settings {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 100%;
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

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--space-3);
  }

  .panel-head h3 {
    margin: 0;
  }

  /* 面板头部右侧的操作按钮组（如「清理存储空间」+「重新检测」） */
  .head-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border-base);
  }

  .row:last-child {
    border-bottom: none;
  }

  .row .row-label {
    width: 160px;
    flex-shrink: 0;
    font-size: 13px;
    color: var(--fg-muted);
  }

  .row input[type="number"],
  .row input:not([type]),
  .row select {
    flex: 1;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
  }

  .row input[type="number"] {
    max-width: 130px;
  }

  .hint {
    font-size: 11px;
    color: var(--fg-subtle);
    white-space: nowrap;
  }

  /* 需要换行的说明段落（流程类提示，不是行内补充） */
  .hint.block {
    display: block;
    margin: var(--space-2) 0 0;
    line-height: 1.7;
    white-space: normal;
    max-width: 68ch;
  }

  .note {
    margin: var(--space-3) 0 0;
    font-size: 11px;
    color: var(--fg-subtle);
    line-height: 1.9;
  }

  .wake-list {
    margin: var(--space-2) 0 var(--space-3);
    padding: var(--space-3);
    background: var(--bg-elevated);
    border-radius: var(--radius-md);
  }

  .wake-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }

  .wake-name {
    flex: 1;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }

  .wake-th {
    width: 80px;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
  }

  .badge {
    font-size: 11px;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--bg-hover);
    color: var(--fg-subtle);
  }

  .badge.on {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }

  /* 版本信息：让用户能确认自己跑的是哪一版 */
  .about {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    padding: var(--space-4) 0 var(--space-2);
    border-top: 1px solid var(--border-base);
    font-size: 12px;
    color: var(--fg-subtle);
  }

  .about-icon {
    width: 16px;
    height: 16px;
    align-self: center;
    object-fit: contain;
  }

  .about-name {
    color: var(--fg-muted);
    font-weight: 500;
  }

  .about-version {
    color: var(--brand-accent);
  }

  .about-slogan {
    margin-left: auto;
    font-style: italic;
  }

  .save-bar {
    position: sticky;
    bottom: 0;
    padding: var(--space-3) 0;
    background: linear-gradient(transparent, var(--bg-base) 40%);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .save-hint {
    font-size: 12px;
    color: var(--fg-subtle);
    text-align: center;
  }

  .save-bar.dirty .save-hint {
    color: var(--warning);
  }

  /*
    控件归类小标签：让用户一眼看出「这个改完要不要点保存」。
    - instant 绿：开关类，改完立刻生效
    - pending 橙：参数类，要点底部「保存更改」
  */
  .tag {
    margin-left: auto;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    white-space: nowrap;
  }

  .tag.instant {
    background: color-mix(in srgb, var(--success) 16%, transparent);
    color: var(--success);
  }

  .tag.pending {
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    color: var(--warning);
  }

  .tag.warn {
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    color: var(--warning);
  }

  .tag.ok {
    background: color-mix(in srgb, var(--success) 16%, transparent);
    color: var(--success);
  }

  .tag.bad {
    background: color-mix(in srgb, var(--danger) 16%, transparent);
    color: var(--danger);
  }

  /* 缺失模型时列出的搜索路径 */
  .path-list {
    margin: var(--space-2) 0;
    padding-left: var(--space-5);
    list-style: disc;
    line-height: 1.9;
  }

  code {
    font-family: var(--font-mono);
    font-size: 11px;
    background: var(--bg-hover);
    padding: 1px 4px;
    border-radius: 3px;
  }

  /* 导出环境体检 */
  .specs {
    margin: 0;
    font-size: 13px;
  }

  .specs div {
    display: flex;
    justify-content: space-between;
    gap: var(--space-4);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border-base);
  }

  .specs dt {
    color: var(--fg-subtle);
    flex-shrink: 0;
  }

  .specs dd {
    margin: 0;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--fg-muted);
    text-align: right;
    word-break: break-all;
  }

  .ok {
    color: var(--success);
  }

  .warnmark {
    color: var(--warning);
  }

  /* 体检行里的长句：等宽 + 右对齐很难读，给出条目单独放宽 */
  .env-advice {
    display: block;
    margin-top: var(--space-1);
    font-size: 11px;
    line-height: 1.6;
    color: var(--fg-subtle);
  }

  .bad {
    color: var(--danger);
  }

  .env-notes {
    margin: var(--space-3) 0 0;
    padding-left: var(--space-6);
    font-size: 12px;
    color: var(--warning);
    line-height: 1.9;
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border-left: 3px solid var(--success);
    border-radius: var(--radius-sm);
    color: var(--success);
    font-size: 12px;
  }

  .save-warnings {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    border-left: 3px solid var(--warning);
    border-radius: var(--radius-sm);
    color: var(--warning);
    font-size: 12px;
  }

  .save-warnings summary {
    cursor: pointer;
    user-select: none;
  }

  .save-warnings ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-6);
    line-height: 1.9;
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }

  .empty {
    color: var(--fg-subtle);
  }
</style>
