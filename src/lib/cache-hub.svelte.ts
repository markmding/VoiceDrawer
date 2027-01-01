import {
  api,
  type LibraryItem,
  type RecordingItem,
  type TranscriptItem,
  type TaskItem,
  type AsrPluginInfo,
  type EmbeddingPluginInfo,
  type ExporterPluginInfo,
  type OcrPluginInfo,
  type PdfEnginePluginInfo,
  type ExportEnvironment,
  type KbStatus,
  type AppConfig,
  type AppInfo,
  type DeviceInfo,
  type TagItem,
  type TagRelItem,
} from "./tauri";
import { t } from "./i18n.svelte";

// ── 数据域 ─────────────────────────────────────────────────────
//
// 每个域代表一类后端数据，由一个或多个缓存文件消费。
// 写操作成功后调用 touch() 标记 dirty；页面进入时 ensureFresh() 检查
// 是否需要后台静默刷新。旧数据继续渲染，新数据到位后无缝替换。

export type CacheDomain =
  | "recordings"
  | "transcripts"
  | "tasks"
  | "plugins"
  | "config"
  | "kb";

export const ALL_DOMAINS: CacheDomain[] = [
  "recordings",
  "transcripts",
  "tasks",
  "plugins",
  "config",
  "kb",
];

// ── 模块级状态 ─────────────────────────────────────────────────

export const cacheHub = $state({
  dirty: {} as Record<CacheDomain, boolean>,
  loaded: {} as Record<CacheDomain, boolean>,
  /** 每次 touch("tasks") 加一，供 App 的角标立即刷新；不是数据缓存 */
  taskPulse: 0,
});

for (const d of ALL_DOMAINS) {
  cacheHub.dirty[d] = false;
  cacheHub.loaded[d] = false;
}

/**
 * 每个域的失效代次。
 *
 * 只在内存里递增，不参与渲染。意义：拉取是异步的，若拉到一半又有写操作
 * `touch` 了同一域，这一批数据可能已经旧了 —— 完成时对比代次，代次变了就
 * **保留 dirty**，让订阅它的页面再拉一次，而不是把脏标志清掉、界面停在旧数据。
 */
const generation: Record<CacheDomain, number> = {
  recordings: 0,
  transcripts: 0,
  tasks: 0,
  plugins: 0,
  config: 0,
  kb: 0,
};

// ── 数据容器（各缓存文件消费） ─────────────────────────────────

export const libraryCache = $state({
  libraries: [] as LibraryItem[],
  recordings: [] as RecordingItem[],
  /** 录音 uuid → 已挂标签；一次 `tag_relations` 取回后按 uuid 分组 */
  tags: {} as Record<string, TagItem[]>,
  error: null as string | null,
});

export const transcriptsCache = $state({
  items: [] as TranscriptItem[],
  /** 文稿 uuid → 已挂标签 */
  tags: {} as Record<string, TagItem[]>,
  pandocOk: null as boolean | null,
  error: null as string | null,
});

export const tasksCache = $state({
  tasks: [] as TaskItem[],
  counts: [] as [string, number][],
  error: null as string | null,
});

export const pluginsCache = $state({
  asr: [] as AsrPluginInfo[],
  embedding: [] as EmbeddingPluginInfo[],
  exporters: [] as ExporterPluginInfo[],
  ocr: [] as OcrPluginInfo[],
  pdfEngines: [] as PdfEnginePluginInfo[],
  exportEnv: null as ExportEnvironment | null,
  exportEnvLoading: false,
  exportEnvError: null as string | null,
  error: null as string | null,
});

export const settingsCache = $state({
  kwsStatus: null as import("./tauri").KwsStatus | null,
  diarStatus: null as import("./tauri").DiarizationStatus | null,
  exportEnv: null as ExportEnvironment | null,
  exporters: [] as ExporterPluginInfo[],
  appVersion: null as string | null,
  error: null as string | null,
  /**
   * 麦克风自检是否已经跑过。
   *
   * `captureProbe` 会真开一次采集设备，每次切回设置页都跑一遍很拖首帧。
   * 用显式标志而不是 `kwsStatus !== null` 判断：后者在首次挂载时会被
   * `ensureFresh("config")` 填上，会导致「第一次进也不探测」。
   */
  micProbed: false,
});

export const knowledgeCache = $state({
  status: null as KbStatus | null,
  error: null as string | null,
});

export const recordCache = $state({
  devices: [] as DeviceInfo[],
  error: null as string | null,
});

/**
 * 导出环境体检的单飞 + 共享缓存。
 *
 * 体检会跑 `pandoc --version` 子进程（后端已挪到阻塞线程池），但原稿库、
 * 编辑器、插件页都会用到同一份结果，重复调用只是让用户多等。这里保证
 * 「同一时刻最多一次探测」，结果写入两个缓存对象供所有页面读取。
 *
 * `force = true` 用于设置页保存后 / 显式重新体检：忽略已有结果重新探测。
 */
/**
 * 导出环境是否需要重新探测（跑 `pandoc --version` + 扫 PDF 引擎 + 查 CJK 字体）。
 *
 * `exportEnvironment` 是这一层最贵的一次调用，可能几百毫秒到几秒。旧实现
 * 在 `fetchConfig` 里写死 `ensureExportEnv(true)`，而 `config` 域每次保存都会
 * 标脏、每次进设置页/模型页/插件页/关于页都会 `ensureFresh("config")` ——
 * 等于每进一次页面就重跑一次子进程探测。
 *
 * 现在只在两种时机真正强制探测：首次加载（此标志初值为 true）、以及用户
 * 明确要求（点「重新检测」或保存配置后走 `forceRefresh("config")`）。
 */
let exportEnvNeedsProbe = true;

let exportEnvProbe: Promise<ExportEnvironment | null> | null = null;

/** 单个插件列表 IPC 的最长等待：慢探测或命令卡死不能拖垮整页。 */
const PLUGIN_LIST_TIMEOUT_MS = 8_000;
/** 导出环境体检含 pandoc/PDF 引擎/字体多处探测，给足余量但必须有界。 */
const EXPORT_ENV_TIMEOUT_MS = 20_000;

/** 给 Promise 加有界等待；超时只拒绝本次等待，不终止后端正在做的事。 */
function withWaitLimit<T>(task: Promise<T>, timeoutMs: number, message: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    let settled = false;
    const timer = window.setTimeout(() => {
      if (settled) return;
      settled = true;
      reject(new Error(message));
    }, timeoutMs);
    task.then(
      (value) => {
        if (settled) return;
        settled = true;
        window.clearTimeout(timer);
        resolve(value);
      },
      (error) => {
        if (settled) return;
        settled = true;
        window.clearTimeout(timer);
        reject(error);
      },
    );
  });
}

type LoadResult<T> = { ok: true; value: T } | { ok: false; error: string };

async function settleLoad<T>(load: Promise<T>): Promise<LoadResult<T>> {
  try {
    return { ok: true, value: await load };
  } catch (error) {
    return { ok: false, error: error instanceof Error ? error.message : String(error) };
  }
}

/** 成功拿到体检结果后同步所有消费者；失败/超时不覆盖上一次有效结果。 */
function applyExportEnv(env: ExportEnvironment): void {
  pluginsCache.exportEnv = env;
  settingsCache.exportEnv = env;
  transcriptsCache.pandocOk = env.pandoc_ok;
}

export function ensureExportEnv(force = false): Promise<ExportEnvironment | null> {
  const cached = pluginsCache.exportEnv ?? settingsCache.exportEnv;
  if (!force && cached) return Promise.resolve(cached);
  if (!exportEnvProbe) {
    pluginsCache.exportEnvLoading = true;
    pluginsCache.exportEnvError = null;
    const probe = withWaitLimit(
      api.exportEnvironment(null, force),
      EXPORT_ENV_TIMEOUT_MS,
      t("plugins.envProbeTimeout"),
    )
      .then((env) => {
        applyExportEnv(env);
        pluginsCache.exportEnvError = null;
        return env;
      })
      .catch((error) => {
        pluginsCache.exportEnvError = error instanceof Error ? error.message : String(error);
        return null;
      })
      .finally(() => {
        exportEnvProbe = null;
        pluginsCache.exportEnvLoading = false;
      });
    exportEnvProbe = probe;
  }
  return exportEnvProbe;
}

export const appInfoCache = $state({
  info: null as AppInfo | null,
  error: null as string | null,
});

// 配置与密钥：`configCache.config` 是「磁盘配置快照」，由 App 启动加载与
// 所有 setConfig 写入点（Settings / Models / Record）成功后同步；
// fetchConfig 不再重复调 getConfig()，避免每次刷新多一次无谓 IPC。
export const configCache = $state({
  config: null as AppConfig | null,
  keyFlags: { asr: false, llm: false, kb: false } as {
    asr: boolean;
    llm: boolean;
    kb: boolean;
  },
  error: null as string | null,
});

// ── 各域 fetch 函数 ────────────────────────────────────────────

const inflight: Record<CacheDomain, Promise<void> | null> = {
  recordings: null,
  transcripts: null,
  tasks: null,
  plugins: null,
  config: null,
  kb: null,
};

/** 把一次取回的标签关联按对象 uuid 分组 */
function groupTags(rows: TagRelItem[]): Record<string, TagItem[]> {
  const out: Record<string, TagItem[]> = {};
  for (const r of rows) {
    (out[r.target_uuid] ??= []).push({ id: r.id, name: r.name, color: r.color });
  }
  return out;
}

async function fetchRecordings(): Promise<void> {
  try {
    // 输入设备枚举很贵（可能打开音频子系统），且只有录音页用到：不再放在
    // 录音库列表刷新里，由 RecordPage 按需刷新（见 refreshDevices）。
    const [libraries, recordings, tagRows] = await Promise.all([
      api.libraryList(),
      api.recordingList(),
      api.tagRelations("recording"),
    ]);
    libraryCache.libraries = libraries;
    libraryCache.recordings = recordings;
    libraryCache.tags = groupTags(tagRows);
    libraryCache.error = null;
    recordCache.error = null;
  } catch (e) {
    libraryCache.error = e instanceof Error ? e.message : String(e);
  }
}

async function fetchTranscripts(): Promise<void> {
  try {
    // 列表只等自己的数据；导出环境体检不参与完成条件，慢/挂起也不能卡住文稿库。
    void ensureExportEnv();
    const [items, tagRows] = await Promise.all([
      api.transcriptList(),
      api.tagRelations("transcript"),
    ]);
    transcriptsCache.items = items;
    transcriptsCache.tags = groupTags(tagRows);
    transcriptsCache.error = null;
  } catch (e) {
    transcriptsCache.error = e instanceof Error ? e.message : String(e);
  }
}

async function fetchTasks(): Promise<void> {
  try {
    const [tasks, counts] = await Promise.all([api.taskList(200), api.taskCounts()]);
    tasksCache.tasks = tasks;
    tasksCache.counts = counts;
    tasksCache.error = null;
  } catch (e) {
    tasksCache.error = e instanceof Error ? e.message : String(e);
  }
}

async function fetchPlugins(): Promise<void> {
  // 导出环境是独立探测，不属于五张插件表的完成条件。
  void ensureExportEnv();
  // 五个列表各自限时、各自落地；一个失败不阻止其余成功结果展示。
  const [asr, embedding, exporters, ocr, pdfEngines] = await Promise.all([
    settleLoad(
      withWaitLimit(api.pluginListAsr(), PLUGIN_LIST_TIMEOUT_MS, t("plugins.pluginListTimeout")),
    ),
    settleLoad(
      withWaitLimit(
        api.pluginListEmbedding(),
        PLUGIN_LIST_TIMEOUT_MS,
        t("plugins.pluginListTimeout"),
      ),
    ),
    settleLoad(
      withWaitLimit(
        api.pluginListExporters(),
        PLUGIN_LIST_TIMEOUT_MS,
        t("plugins.pluginListTimeout"),
      ),
    ),
    settleLoad(
      withWaitLimit(api.pluginListOcr(), PLUGIN_LIST_TIMEOUT_MS, t("plugins.pluginListTimeout")),
    ),
    settleLoad(
      withWaitLimit(
        api.pluginListPdfEngines(),
        PLUGIN_LIST_TIMEOUT_MS,
        t("plugins.pluginListTimeout"),
      ),
    ),
  ]);
  const failures: string[] = [];
  if (asr.ok) pluginsCache.asr = asr.value;
  else failures.push(`${t("plugins.localAsrTitle")}: ${asr.error}`);
  if (embedding.ok) pluginsCache.embedding = embedding.value;
  else failures.push(`${t("plugins.localEmbeddingTitle")}: ${embedding.error}`);
  if (exporters.ok) pluginsCache.exporters = exporters.value;
  else failures.push(`${t("plugins.exporterTitle")}: ${exporters.error}`);
  if (ocr.ok) pluginsCache.ocr = ocr.value;
  else failures.push(`${t("plugins.localOcrTitle")}: ${ocr.error}`);
  if (pdfEngines.ok) pluginsCache.pdfEngines = pdfEngines.value;
  else failures.push(`${t("plugins.localPdfEngineTitle")}: ${pdfEngines.error}`);
  pluginsCache.error = failures.length > 0 ? failures.join("\n") : null;
}

/** fetch 函数自己会记录错误；这里只兜底程序性异常，避免整个域永远停在加载中。 */
function recordDomainFailure(domain: CacheDomain, error: unknown): void {
  const message = error instanceof Error ? error.message : String(error);
  switch (domain) {
    case "recordings":
      libraryCache.error = message;
      break;
    case "transcripts":
      transcriptsCache.error = message;
      break;
    case "tasks":
      tasksCache.error = message;
      break;
    case "plugins":
      pluginsCache.error = message;
      break;
    case "config":
      configCache.error = message;
      break;
    case "kb":
      knowledgeCache.error = message;
      break;
  }
}

async function fetchConfig(): Promise<void> {
  // 后台探测结果只允许写回「发起它的那一代」配置：期间 forceRefresh / touch
  // 会让 generation 自增，旧探测回来必须丢弃，不能拿旧结果覆盖新值。
  // （不能用 dirty 当代理：forceRefresh 在后台探测结束前就已把 dirty 清掉。）
  const configGen = generation["config"];
  try {
    // 轻量部分：状态查询 + 版本号，几个 DB 读，毫秒级
    const [kwsStatus, diarStatus, info] = await Promise.all([
      api.kwsStatus().catch(() => null),
      api.diarizationStatus().catch(() => null),
      api.appInfo().catch(() => null),
    ]);
    // 轻量阶段也可能跨过 forceRefresh：旧代次的响应连状态都不该写回，
    // 更不能替新代次消费 exportEnvNeedsProbe（否则新探测会退化成吃缓存）。
    if (generation["config"] !== configGen) return;
    settingsCache.kwsStatus = kwsStatus;
    settingsCache.diarStatus = diarStatus;
    settingsCache.appVersion = info?.version ?? null;
    appInfoCache.info = info;
    settingsCache.error = null;
    appInfoCache.error = null;

    if (configCache.config) {
      try {
        const [a, l, k] = await Promise.all([
          api.secretHas(configCache.config.asr.api_key_ref),
          api.secretHas(configCache.config.llm.api_key_ref),
          api.secretHas(configCache.config.kb.api_key_ref),
        ]);
        if (generation["config"] !== configGen) return;
        configCache.keyFlags = { asr: a, llm: l, kb: k };
      } catch {
        configCache.keyFlags = { asr: false, llm: false, kb: false };
      }
    }
    configCache.error = null;

    // 重量部分：exportEnvironment 会跑 pandoc --version 子进程 + 扫 PDF 引擎
    // + 检测 CJK 字体，可能几百毫秒到几秒。后台拉，不阻塞首帧渲染。
    // 拉到后自动写入 settingsCache / pluginsCache，Svelte 响应式更新。
    const forceProbe = exportEnvNeedsProbe;
    exportEnvNeedsProbe = false;
    void (async () => {
      try {
        const [exportEnv, exporters] = await Promise.all([
          // 只有首次加载 / 用户刚改过 pandoc 路径时才真正重跑探测，
          // 其余时候直接吃缓存（见 `exportEnvNeedsProbe` 的注释）
          ensureExportEnv(forceProbe),
          withWaitLimit(
            api.pluginListExporters(),
            PLUGIN_LIST_TIMEOUT_MS,
            t("plugins.pluginListTimeout"),
          ).catch(() => null),
        ]);
        // 如果用户在等待期间切走又切回来（forceRefresh），不要覆盖新数据：
        // 以发起时的 generation 为准，而不是已经被清掉的 dirty。
        if (cacheHub.loaded["config"] && generation["config"] === configGen) {
          if (exportEnv) applyExportEnv(exportEnv);
          if (exporters) {
            settingsCache.exporters = exporters;
            pluginsCache.exporters = exporters;
          }
        }
      } catch {
        // 静默：重量探测失败不影响首帧
      }
    })();
  } catch (e) {
    configCache.error = e instanceof Error ? e.message : String(e);
  }
}

async function fetchKb(): Promise<void> {
  try {
    knowledgeCache.status = await api.kbStatus();
    knowledgeCache.error = null;
  } catch (e) {
    knowledgeCache.error = e instanceof Error ? e.message : String(e);
  }
}

const FETCHERS: Record<CacheDomain, () => Promise<void>> = {
  recordings: fetchRecordings,
  transcripts: fetchTranscripts,
  tasks: fetchTasks,
  plugins: fetchPlugins,
  config: fetchConfig,
  kb: fetchKb,
};

// ── 公共 API ───────────────────────────────────────────────────

/**
 * 写操作成功后调用：标记一个或多个域为 dirty。
 *
 * 不立即请求——只是把「需要重新拉取」这个事实记下来。
 * 当前页如果正在显示相关数据，应紧跟着调 ensureFresh() 做后台刷新；
 * 其他页保持旧数据，直到用户进入时 ensureFresh 触发。
 */
export function touch(...domains: CacheDomain[]): void {
  for (const d of domains) {
    cacheHub.dirty[d] = true;
    generation[d] += 1;
    if (d === "tasks") cacheHub.taskPulse += 1;
  }
}

/** 重置某域的 dirty 标志（拉取成功后调用） */
export function clean(domain: CacheDomain): void {
  cacheHub.dirty[domain] = false;
}

/**
 * 页面 onMount 时调用：确保某域的数据是新鲜的。
 *
 * - 域尚未 loaded → 立即拉取并等待（首次进入必须拿到数据）
 * - 域已 loaded 但 dirty → 后台静默刷新（旧数据继续渲染，不闪空态）
 * - 域已 loaded 且 clean → 立即返回（零 IPC）
 *
 * 同一时刻每个域只有一个请求在飞。
 */
export async function ensureFresh(domain: CacheDomain): Promise<void> {
  if (cacheHub.loaded[domain] && !cacheHub.dirty[domain]) return;

  // 有请求在飞就等它落地。落地后如果再没有 dirty 就结束；dirty 还在
  // （等它的这段时间里又有人 touch 了）就自己再拉一轮 —— 否则订阅方
  // 只看到 dirty 从 true 到 true，不会触发第二次 effect，界面会停在旧数据。
  for (;;) {
    if (inflight[domain]) {
      await inflight[domain];
    }
    if (cacheHub.loaded[domain] && !cacheHub.dirty[domain]) return;
    if (inflight[domain]) continue;

    const startGeneration = generation[domain];
    const request = (async () => {
      try {
        await FETCHERS[domain]();
      } catch (error) {
        recordDomainFailure(domain, error);
      } finally {
        // 无论成败都要退出「加载中」；失败的结果已写入对应缓存错误，用户可刷新重试。
        cacheHub.loaded[domain] = true;
        // 拉取期间没有新的写入才清脏；否则保留 dirty，下一轮继续拉。
        if (generation[domain] === startGeneration) {
          cacheHub.dirty[domain] = false;
        }
        inflight[domain] = null;
      }
    })();
    inflight[domain] = request;
    await request;

    if (cacheHub.loaded[domain] && !cacheHub.dirty[domain]) return;
  }
}

/**
 * 写操作完成后调用：标记 dirty + 立即后台刷新当前页正在看的域。
 * 旧数据继续渲染，新数据到位后无缝替换。
 */
export async function refreshDomain(domain: CacheDomain): Promise<void> {
  touch(domain);
  await ensureFresh(domain);
}

/** 强制全量刷新某域（手动「刷新」按钮） */
export async function forceRefresh(domain: CacheDomain): Promise<void> {
  // 用户主动刷新 = 认为环境可能变了（刚解压了 pandoc、刚改了路径），
  // 这里才让导出环境探测重跑一次；页面切换不会走到这条分支。
  if (domain === "config") exportEnvNeedsProbe = true;
  cacheHub.loaded[domain] = false;
  touch(domain);
  await ensureFresh(domain);
}
