/**
 * VoiceDrawer · 声屉 —— Tauri 调用封装
 *
 * 所有后端 command 的统一入口。集中在此的好处：
 * - 命令名只写一次，改名不会漏改
 * - 错误统一处理
 */

import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { errorText } from "./warnings.svelte";

/** 统一的调用错误 */
export class InvokeError extends Error {
  constructor(
    message: string,
    readonly command: string,
    /** 后端返回的结构化错误分类（仅部分命令提供，如 `recording_start`） */
    readonly kind?: string,
    /** 后端返回的稳定错误码（见 `warnings.svelte.ts` 的 `ERROR_KEYS`） */
    readonly code?: string,
    /** 错误码的插值参数 */
    readonly params?: Record<string, string>,
  ) {
    super(message);
    this.name = "InvokeError";
  }
}

/**
 * 后端用户可见提示。
 *
 * 后端只返回稳定 `code` + 插值 `params`，句子由前端词典翻译
 * （见 `src/lib/warnings.svelte.ts` 的 `noticeText`）。
 */
export interface UserNotice {
  code: string;
  params?: Record<string, string>;
}

/** 后端以 `{ kind?, code?, params?, message }` 结构返回的错误 */
function asStructuredError(
  e: unknown,
): { kind?: string; code?: string; params?: Record<string, string>; message: string } | null {
  if (typeof e !== "object" || e === null) return null;
  const o = e as Record<string, unknown>;
  if (typeof o.message !== "string") return null;
  const kind = typeof o.kind === "string" ? o.kind : undefined;
  const code = typeof o.code === "string" ? o.code : undefined;
  // 既没有分类也没有错误码的对象不是我们的结构，交回普通 String 路径
  if (!kind && !code) return null;
  const params =
    typeof o.params === "object" && o.params !== null
      ? (o.params as Record<string, string>)
      : undefined;
  return { kind, code, params, message: o.message };
}

/** 调用后端 command */
export async function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (e) {
    // 结构化错误（采集失败 / 带 code 的命令错误）先取出分类，
    // 否则会被 String() 拍平成 [object Object]
    const structured = asStructuredError(e);
    if (structured) {
      // 已登记的 code 用词典翻译；没登记就显示后端原文，行为与旧版一致
      const localized = structured.code
        ? errorText(structured.code, structured.params)
        : null;
      throw new InvokeError(
        localized ?? structured.message,
        command,
        structured.kind,
        structured.code,
        structured.params,
      );
    }
    const msg = typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
    throw new InvokeError(msg, command);
  }
}

// ── 类型（与 src-tauri/src/types.rs 对应）──────────────────────

export type RecordMode = "press" | "click" | "keyword";
export type RecordingStatus =
  | "pending"
  | "processing"
  /** 已转写、尚未整理（只跑了 ASR，或关闭了自动整理） */
  | "transcribed"
  | "success"
  | "failed"
  | "needs_review"
  /** 数据库有记录，但音频文件已不在磁盘（扫描发现） */
  | "missing";
export type CaptureState = "idle" | "recording" | "listening";

export interface AppInfo {
  name: string;
  name_zh: string;
  slogan: string;
  version: string;
  author: string;
  watermark: string;
  data_dir: string;
}

export interface HealthInfo {
  app: string;
  status: string;
  version: string;
  watermark: string;
  database: boolean;
  /** sqlite-vec 是否可用 */
  vector: boolean;
}

export interface RecordingConfig {
  mode: string;
  sample_rate: number;
  channels: number;
  bits_per_sample: number;
  max_duration_secs: number;
  input_device: string | null;
  silence_threshold: number;
  silence_warn_secs: number;
}

export interface KwsConfig {
  enabled: boolean;
  wake_words: string[];
  thresholds: number[];
  command_window_ms: number;
  cooldown_ms: number;
  play_sound: boolean;
  show_popup: boolean;
}

export interface RemoteAsrConfig {
  /** 停用后转写不可用（本地与远端都不跑） */
  enabled: boolean;
  /** 转写引擎：远端 API / 本地插件（与向量库的 provider 同构） */
  provider: "remote" | "local";
  /** 本地插件 id；null 表示自动选第一个可用插件 */
  local_plugin_id: string | null;
  base_url: string;
  model: string;
  timeout_secs: number;
  api_key_ref: string;
  language: string | null;
}

export interface LlmConfig {
  /** 停用后自动整理静默跳过、不入队；手动整理才报错 */
  enabled: boolean;
  base_url: string;
  model: string;
  timeout_secs: number;
  temperature: number;
  max_tokens: number;
  api_key_ref: string;
  map_threshold_tokens: number;
  template_id: number | null;
}

export interface TasksConfig {
  concurrency: number;
  max_retry: number;
  retry_interval_secs: number;
  chunk_max_mib: number;
  chunk_overlap_secs: number;
  /** 单任务执行硬超时（秒）；超时中止并标失败 */
  task_timeout_secs: number;
  /** 录音入库（含扫描）后自动排队转写 */
  auto_asr: boolean;
  /** 转写完成后自动排队整理 */
  auto_llm: boolean;
}

export interface ScanConfig {
  /** 是否递归扫描子目录（没有「扫描间隔」——主程序不跑定时扫描） */
  recursive: boolean;
}

export interface ExportConfig {
  default_exporter: string | null;
  pdf_engine: string | null;
  pandoc_path: string | null;
  /** 默认导出文件夹；null/空白 → 数据目录/exports */
  default_dir: string | null;
}

export interface UiConfig {
  tray_enabled: boolean;
  close_to_tray: boolean;
  minimize_to_tray: boolean;
  autostart: boolean;
}

/** 系统级全局快捷键；空串表示不绑定 */
export interface ShortcutsConfig {
  enabled: boolean;
  toggle_record: string;
  toggle_kws: string;
  mark_silence: string;
}

/** 一条快捷键注册失败记录 */
export interface ShortcutFailure {
  /** 动作标识：`record` / `kws` / `silence` */
  action: string;
  shortcut: string;
  /** `duplicate` 表示与另一个动作重复；其余是系统原始错误 */
  reason: string;
}

/** 插入静默标记的结果 */
export interface SilenceMarked {
  ok: boolean;
  seconds: number;
  reason: string | null;
}

export interface KbConfig {
  enabled: boolean;
  /** embedding 来源：远端 API / 本地 llama.cpp 插件 */
  provider: "remote" | "local";
  /** 本地插件 id；null 表示自动选第一个可用插件 */
  local_plugin_id: string | null;
  base_url: string;
  model: string;
  api_key_ref: string;
  /** 仅远端模式使用；本地模式由插件 manifest 决定 */
  dimension: number;
  timeout_secs: number;
  top_k: number;
}

export interface TextConfig {
  /** 把识别结果与提炼稿统一转成简体中文 */
  chinese_simplified: boolean;
}

export interface AppConfig {
  /** 配置格式版本（后端迁移用，前端只透传） */
  config_version: number;
  /**
   * 界面语言。`system` 时由后端按系统区域解析（同时用作 ASR 语言提示），
   * 前端拿 `api.uiLocale()` 的结果去切换词典。
   */
  language: "system" | "zh" | "en" | "ja" | "ko" | "es" | "fr" | "de" | "ru" | "pt";
  theme: "light" | "dark" | "system";
  ui: UiConfig;
  shortcuts: ShortcutsConfig;
  kb: KbConfig;
  recording: RecordingConfig;
  kws: KwsConfig;
  text: TextConfig;
  asr: RemoteAsrConfig;
  llm: LlmConfig;
  tasks: TasksConfig;
  scan: ScanConfig;
  export: ExportConfig;
  archive: ArchiveConfig;
  recycle: { retention_days: number };
}

/** 归档策略：不自动归档 / 仅复制 / 移动（外部导入退化为复制） */
export type ArchiveStrategy = "none" | "copy" | "move";

export interface ArchiveConfig {
  strategy: ArchiveStrategy;
}

export interface DeviceInfo {
  name: string;
  is_default: boolean;
  /** 设备默认采样率（读不到为 0） */
  sample_rate: number;
  /** 设备默认声道数（读不到为 0） */
  channels: number;
}

/** 采集错误分类：决定界面给出的处置建议 */
export type CaptureErrorKind =
  | "access_denied"
  | "device_busy"
  | "device_missing"
  | "config_unsupported"
  | "stream_error"
  | "write_error"
  | "silent_input"
  | "other";

export interface CaptureError {
  kind: CaptureErrorKind;
  /** 原始错误文本（语言中立，含平台错误码） */
  message: string;
}

export interface CaptureSnapshot {
  state: CaptureState;
  elapsed_secs: number;
  level: number;
  peaks: number[];
  device_sample_rate: number;
  target_sample_rate: number;
  /** 实际打开的设备名（未启动为 null） */
  device_name: string | null;
  /** 配置里指定的设备名；与实际不同说明发生了回退 */
  requested_device: string | null;
  /** 最近一次运行期错误 */
  last_error: CaptureError | null;
}

/** 采集自检结果 */
export interface CaptureProbe {
  ok: boolean;
  device_name: string | null;
  requested_device: string | null;
  sample_rate: number;
  channels: number;
  /** 自检期间收到的样本数 */
  frames: number;
  /** 自检窗口内的峰值幅度（0.0 - 1.0）；恒为 0 说明设备没有输出声音 */
  peak_level: number;
  /** 窗口内是否检测到声音信号（与 `ok` 独立：流健康但可能没有声音） */
  signal_ok: boolean;
  available_devices: string[];
  error: CaptureError | null;
}

export interface RecordingItem {
  uuid: string;
  title: string | null;
  raw_file_path: string;
  /** 源路径的小写扩展名（不含点）；无扩展名为空串 */
  file_type: string;
  archive_file_path: string | null;
  /** 归档失败原因（不影响转写 / 整理状态） */
  archive_error: string | null;
  source_type: string;
  /** 本次转写使用的引擎标识：`remote:<model>` / `local:<plugin>:<model>`；旧记录为 null */
  asr_engine: string | null;
  /** 最近一次转写的模型标识；旧记录回退显示用 */
  asr_model: string | null;
  duration: number | null;
  record_mode: string | null;
  status: RecordingStatus;
  error_msg: string | null;
  /** 最近一次 ASR 任务状态（无任务为 null） */
  asr_status: string | null;
  /** 最近一次 LLM 任务状态（无任务为 null） */
  llm_status: string | null;
  /** 是否已有转写文本 —— 「整理」按钮的启用条件 */
  has_transcript: boolean;
  /** 关联文稿 uuid（没有文稿为 null）—— 播放器用它取逐句时间轴 */
  transcript_uuid: string | null;
  location: string | null;
  topic: string | null;
  speakers: string | null;
  created_at: number;
  updated_at: number;
}

/** 「忽略文件清单」条目：被移除的录音（磁盘文件仍在） */
export interface IgnoredRecordingItem {
  uuid: string;
  title: string | null;
  raw_file_path: string;
  duration: number | null;
  created_at: number;
  /** 磁盘文件当前是否还在（用户可能已在资源管理器里删掉） */
  file_exists: boolean;
  /** 自动忽略的原因（如「视频中没有音轨」「音轨是静音的」）；手动移除为空 */
  error_msg: string | null;
}

/** 文稿库「忽略清单」条目：被移除的文稿（扫描文档或录音转写产物） */
export interface IgnoredTranscriptItem {
  uuid: string;
  title: string;
  /** recording = 录音转写产物；document = 扫描入库的文档 */
  source: string;
  /** 文件路径（文档取 doc_path，录音取关联录音的 raw_file_path） */
  path: string;
  created_at: number;
  file_exists: boolean;
}

export interface TranscriptItem {
  uuid: string;
  recording_uuid: string | null;
  /** `recording`（录音转写产物）/ `document`（扫描入库的文档） */
  source: string;
  /** 本次转写使用的引擎标识（文档/空白文稿为 null） */
  asr_engine: string | null;
  /** 最近一次转写的模型标识（文档/空白文稿为 null） */
  asr_model: string | null;
  title: string;
  /** 源路径的小写扩展名（不含点）；无扩展名为空串 */
  file_type: string;
  edited: boolean;
  /** 是否已有提炼稿 —— 「提炼库」按此筛行 */
  has_polished: boolean;
  /** 关联录音最近一次 ASR 任务状态（无录音 / 无任务为 null） */
  asr_status: string | null;
  /** 关联录音最近一次 LLM 任务状态（无录音 / 无任务为 null） */
  llm_status: string | null;
  /** 原稿库字数：编辑器实际打开内容的非空白字符数 */
  char_count: number;
  /** 纪要库字数：提炼稿的非空白字符数 */
  refined_char_count: number;
  /** 上一次整理使用的提示词模板 id（null = 默认模板） */
  template_id: number | null;
  created_at: number;
  updated_at: number;
}

export interface TranscriptSegment {
  idx: number;
  start_ms: number;
  end_ms: number;
  speaker: string | null;
  speaker_name: string | null;
  text: string;
}

export interface TranscriptDetail {
  uuid: string;
  recording_uuid: string | null;
  title: string;
  /** 源路径的小写扩展名（不含点）；无扩展名为空串 */
  file_type: string;
  edited: boolean;
  has_polished: boolean;
  created_at: number;
  updated_at: number;
  raw_asr_text: string | null;
  polished_text: string | null;
  edit_content: string;
  /** 编辑稿是否基于旧转写（只提示，不自动覆盖手稿） */
  edit_base_stale: boolean;
  segments: TranscriptSegment[];
}

export interface RecycleItem {
  id: number;
  kind: string;
  ref_uuid: string;
  title: string;
  deleted_at: number;
  expires_at: number;
  audio_moved: boolean;
}

export interface TaskItem {
  id: number;
  recording_uuid: string;
  /** 录音标题（未转写时为 null） */
  recording_title: string | null;
  /** 录音文件路径 —— 没有标题时用它显示文件名 */
  recording_path: string | null;
  task_type: string;
  stage: string | null;
  status: string;
  retry_count: number;
  max_retry: number;
  error: string | null;
  created_at: number;
  updated_at: number;
  /** 本次执行开始时间（Unix 秒）；排队中为 null */
  started_at: number | null;
  /** 执行结束时间（Unix 秒）；未结束为 null */
  finished_at: number | null;
}

/** 录音库「处理」的汇总（扫描 + 入队） */
export interface ProcessSummary {
  libraries: number;
  scanned: number;
  added: number;
  changed: number;
  /** 本次排进 ASR 队列的录音数 */
  enqueued: number;
  already_queued: number;
  errors: string[];
}

export interface ScanSummary {
  library_id: number;
  scanned: number;
  added: number;
  changed: number;
  skipped: number;
  /** 本轮发现「记录还在、文件已不在磁盘」的录音数 */
  missing: number;
  /** 跳过的符号链接数（不跟随链接） */
  skipped_links: number;
  /** 非致命警告（如「未检测到 ffmpeg」） */
  warnings: string[];
  errors: string[];
}

export interface LibraryItem {
  id: number;
  name: string;
  path: string;
  kind: string;
  enabled: boolean;
  last_scan_at: number | null;
  last_error: string | null;
  /** 该库下未忽略的录音数 */
  recording_count: number;
}

export interface TagItem {
  id: number;
  name: string;
  color: string | null;
}

/** 某个对象上已挂的标签（一次取回某类对象的全部关联） */
export interface TagRelItem {
  target_uuid: string;
  id: number;
  name: string;
  color: string | null;
}

export interface Waveform {
  peaks: number[];
  duration_secs: number;
  sample_rate: number;
  bucket_count: number;
}

export interface KbStatus {
  /** 是否在模型设置中启用 */
  enabled: boolean;
  /** 当前配置的来源 */
  provider: "remote" | "local";
  dimension: number | null;
  model: string | null;
  chunk_count: number;
  /** 最近一次索引更新时间（秒） */
  indexed_at: number | null;
  /** 建立索引时的签名 */
  indexed_signature: string | null;
  /** 当前 provider 的签名（provider 不可用时为 null） */
  current_signature: string | null;
  /** 索引签名与当前 provider 不一致，必须重建 */
  stale: boolean;
  /** 本地模式下的插件 id */
  plugin_id: string | null;
  /** 本地插件是否可用 */
  plugin_ready: boolean;
  /** provider 构造失败的原因 */
  error: string | null;
}

export interface KbSource {
  transcript_uuid: string;
  title: string;
  snippet: string;
  score: number;
  /** `raw`（ASR 原文）/ `final`（定稿） */
  source_kind: string;
  /** `vector`（向量相似度）或 `keyword`（全文关键词补召回，score 为 0） */
  retrieval: string;
}

export type RagStatus =
  | "answered"
  | "weak_evidence"
  | "no_evidence"
  | "empty_answer";

export type RagEvidence = "strong" | "weak" | "none";

export interface RagAnswer {
  answer: string;
  sources: KbSource[];
  /** 检索无命中：界面显示 `knowledge.answerEmpty`，不使用后端句子 */
  empty: boolean;
  /** 结构化结果：正常回答 / 只有弱证据 / 无证据 / 模型空答复 */
  status: RagStatus;
  /** 本次检索证据级别：强 / 弱 / 无 */
  evidence: RagEvidence;
}

export interface KwsStatus {
  loaded: boolean;
  state: "disabled" | "waiting" | "command_window" | "cooldown";
  model_dir: string;
  model_present: boolean;
  /** 依次搜索过的模型目录（缺失时原样展示） */
  searched_paths: string[];
  wake_words: string[];
  command_words: string[];
  threshold: number;
  recent_hits: { keyword: string; kind: string; state: string }[];
}

export interface DiarizationStatus {
  model_dir: string;
  model_present: boolean;
  /** 依次搜索过的模型目录（缺失时原样展示） */
  searched_paths: string[];
  has_segmentation: boolean;
  has_embedding: boolean;
}

export interface SearchHit {
  transcript_uuid: string;
  title: string;
  snippet: string;
  updated_at: number;
}

export interface ExportEnvironment {
  pandoc_path: string | null;
  /** pandoc 命中来源：`path` = PATH 环境变量，`configured` = 自定义路径 */
  pandoc_source: "path" | "configured" | "plugin" | null;
  pandoc_version: string | null;
  pandoc_ok: boolean;
  pdf_engines: string[];
  /** 与 pdf_engines 同序的引擎来源（插件或 PATH）。 */
  pdf_engine_details: PdfEngineDetail[];
  cjk_font: boolean;
  cjk_font_name: string | null;
  /** ffmpeg 路径。仅体检展示，当前没有功能依赖它 */
  ffmpeg_path: string | null;
  ffmpeg_version: string | null;
  /** 是否找到**可运行**的 ffmpeg；false 时不禁用任何操作 */
  ffmpeg_ok: boolean;
  /** 诊断信息（后端 code，由 `noticeText` 本地化） */
  notes: UserNotice[];
}

/** 一个可用 PDF 引擎的实际运行时来源 */
export interface PdfEngineDetail {
  /** 规范引擎键，如 typst */
  key: string;
  source: "plugin" | "path";
  /** 实际交给 Pandoc 的可执行文件 */
  path: string;
  plugin_id: string | null;
  plugin_name: string | null;
}

/** 模型连通性自检结果 */
export interface ConnectivityTestResult {
  ok: boolean;
  detail: string;
  elapsed_ms: number;
}

/** 可清理的一类临时 / 缓存产物 */
export interface StorageCategory {
  /** 稳定标识：`serverLogs` / `asrProbe` / `exportTmp` / `asrStage` / `chunks` */
  id: string;
  path: string;
  count: number;
  bytes: number;
}

/** 存储占用总览 */
export interface StorageUsage {
  categories: StorageCategory[];
  total_bytes: number;
  /** 排队 / 运行中的任务数；> 0 时清理会被后端拒绝 */
  active_tasks: number;
}

/** 单类清理结果 */
export interface CleanupOutcome {
  id: string;
  freed_bytes: number;
  removed: number;
  errors: string[];
}

/** 提示词模板（一个场景的完整配方） */
/** 知识库索引里的一篇文档（浏览列表用） */
export interface KbDocRow {
  transcript_uuid: string;
  title: string;
  /** `raw`（ASR 原文）/ `final`（定稿） */
  source_kind: string;
  chunk_count: number;
  indexed_at: number | null;
  /** 摘要素材：首个块的开头（界面截断到 120 字展示） */
  excerpt: string;
}

/** 知识库索引里的一个块（详情页用） */
export interface KbChunkRow {
  chunk_idx: number;
  text: string;
  source_kind: string;
}

export interface PromptTemplate {
  id: number;
  name: string;
  /** meeting / chat / custom */
  template_type: string;
  /** 适用场景与特点（列表名称下方的小字） */
  description: string | null;
  /** 用户提示词，含 {{transcript}} / {{context}} 占位符 */
  prompt: string;
  system_prompt: string | null;
  map_system_prompt: string | null;
  reduce_system_prompt: string | null;
  /** summarize / kb_ask */
  applies_to: string;
  is_default: boolean;
  /** 内置预设：只读，只能克隆后再改 */
  is_builtin: boolean;
  created_at: number;
  updated_at: number | null;
}

/** 新建 / 保存提示词模板的入参 */
export interface PromptTemplateInput {
  id?: number | null;
  name: string;
  template_type?: string | null;
  description?: string | null;
  prompt: string;
  system_prompt?: string | null;
  map_system_prompt?: string | null;
  reduce_system_prompt?: string | null;
  applies_to?: string | null;
  is_default?: boolean | null;
}

/** 已挂载的文档库 */
export interface DocLibraryItem {
  id: number;
  name: string;
  path: string;
  media_kind: string;
  last_scan_at: number | null;
  last_error: string | null;
  /** 该库已入库的文档数 */
  doc_count: number;
  /** 是否仍挂载（移除 = false） */
  enabled: boolean;
}

/** 文档库扫描摘要 */
export interface DocScanSummary {
  library_id: number;
  scanned: number;
  added: number;
  changed: number;
  skipped: number;
  missing: number;
  skipped_links: number;
  errors: string[];
}

export interface AsrPluginInfo {
  id: string;
  name: string;
  version: string;
  plugin_type: string;
  platform: string;
  capabilities: string[];
  entry_path: string;
  entry_exists: boolean;
  model_path: string | null;
  model_exists: boolean;
  enabled: boolean;
  /** `bundled`（exe 同级 plugins/asr）或 `user`（数据目录） */
  source: string;
  /** 运行时来源：`system`（系统环境，默认最小包）或 `bundled`（集成包自带） */
  runtime_mode: string;
  error: string | null;
}

/** 本地向量模型插件（plugins/embedding） */
export interface EmbeddingPluginInfo {
  id: string;
  name: string;
  version: string;
  plugin_type: string;
  platform: string;
  capabilities: string[];
  entry_path: string;
  entry_exists: boolean;
  model_path: string | null;
  model_exists: boolean;
  /** 写进索引签名的模型标识 */
  model_id: string;
  /** 向量维度 */
  dimension: number;
  /** 模型上下文长度（token） */
  max_tokens: number;
  /** `bundled`（exe 同级 plugins/embedding）或 `user`（数据目录） */
  source: string;
  /** 运行时来源：`system`（系统环境，默认最小包）或 `bundled`（集成包自带） */
  runtime_mode: string;
  error: string | null;
}

export interface ExporterPluginInfo {  id: string;
  name: string;
  version: string;
  description: string | null;
  entry_path: string;
  entry_exists: boolean;
  supported_formats: string[];
  /** 来源：`user`（数据目录，用户自装）或 `bundled`（随程序发行） */
  source: string;
  /** 运行时来源：`bundled`（插件自带 pandoc）或 `system`（依赖系统 pandoc） */
  runtime_mode: string;
  error: string | null;
  /** 插件目录里是否集成了 pandoc（相对路径，如 `bin/pandoc.exe`） */
  bundled_pandoc: string | null;
}

/** 本地 OCR 插件（plugins/ocr，PaddleOCR-json 单图试用） */
export interface OcrPluginInfo {
  id: string;
  name: string;
  version: string;
  plugin_type: string;
  platform: string;
  capabilities: string[];
  entry_path: string;
  entry_exists: boolean;
  runtime_mode: string;
  source: string;
  languages: string[];
  available_languages: string[];
  default_language: string;
  cls: boolean;
  limit_side_len: number;
  model_exists: boolean;
  error: string | null;
}

/** PDF 引擎插件（plugins/pdf-engines，manifest type = pandoc-pdf-engine） */
export interface PdfEnginePluginInfo {
  id: string;
  name: string;
  version: string;
  plugin_type: string;
  platform: string;
  arch: string;
  /** 交给 Pandoc 的规范引擎键，如 typst */
  pandoc_engine: string;
  runtime_mode: string;
  entry_path: string;
  entry_exists: boolean;
  source: string;
  description: string | null;
  error: string | null;
}

/** PaddleOCR-json 的单行结果；box 为引擎返回的多边形点，顺序原样保留 */
export interface OcrLine {
  text: string;
  box: [number, number][];
  score: number;
  cls_label?: string | null;
  cls_score?: number | null;
}

export interface OcrResult {
  text: string;
  lines: OcrLine[];
  plugin_id: string;
  language: string;
  elapsed_ms: number;
}

// ── 配置清洗 ──────────────────────────────────────────────────
//
// 数字输入框被清空时 Svelte 给出的是 `null`，而 Rust 端那些字段是 `u64/usize/f32`，
// 收到 `null` 会整份配置反序列化失败 —— 用户只是清了个框，却看到「保存失败」。
// 空白字符串同理：`""` 会被当成一个合法的路径 / 插件 id / 唤醒词。
// 这里在 IPC 边界统一收敛，保存按钮与即时开关都走同一套规则。

function numOr(v: unknown, fallback: number): number {
  const n = typeof v === "number" ? v : Number(v);
  return Number.isFinite(n) ? n : fallback;
}

function optionalText(v: unknown): string | null {
  const s = typeof v === "string" ? v.trim() : "";
  return s === "" ? null : s;
}

function textOr(v: unknown, fallback: string): string {
  const s = typeof v === "string" ? v.trim() : "";
  return s === "" ? fallback : s;
}

/** 保存前的配置清洗（不改动传入对象） */
export function normalizeConfigForSave(c: AppConfig): AppConfig {
  const p: AppConfig = JSON.parse(JSON.stringify(c));

  p.recording.mode = textOr(p.recording.mode, "click");
  p.recording.max_duration_secs = Math.max(0, numOr(p.recording.max_duration_secs, 4 * 3600));
  p.recording.silence_threshold = Math.max(0, numOr(p.recording.silence_threshold, 0.001));
  p.recording.silence_warn_secs = Math.max(0, numOr(p.recording.silence_warn_secs, 10));
  p.recording.input_device = optionalText(p.recording.input_device);

  const words: string[] = [];
  const thresholds: number[] = [];
  (Array.isArray(p.kws.wake_words) ? p.kws.wake_words : []).forEach((w, i) => {
    const name = typeof w === "string" ? w.trim() : "";
    if (!name) return;
    const raw = Array.isArray(p.kws.thresholds) ? p.kws.thresholds[i] : undefined;
    words.push(name);
    thresholds.push(Math.min(1, Math.max(0, numOr(raw, 0.25))));
  });
  p.kws.wake_words = words;
  p.kws.thresholds = thresholds;
  p.kws.command_window_ms = Math.max(500, numOr(p.kws.command_window_ms, 4000));
  p.kws.cooldown_ms = Math.max(0, numOr(p.kws.cooldown_ms, 3000));

  p.asr.local_plugin_id = optionalText(p.asr.local_plugin_id);
  p.asr.language = optionalText(p.asr.language);
  p.asr.base_url = textOr(p.asr.base_url, "https://api.openai.com");
  p.asr.model = textOr(p.asr.model, "whisper-1");
  p.asr.api_key_ref = textOr(p.asr.api_key_ref, "asr.default");
  p.asr.timeout_secs = Math.max(1, numOr(p.asr.timeout_secs, 600));

  p.llm.base_url = textOr(p.llm.base_url, "https://api.openai.com");
  p.llm.model = textOr(p.llm.model, "gpt-4o-mini");
  p.llm.api_key_ref = textOr(p.llm.api_key_ref, "llm.default");
  p.llm.timeout_secs = Math.max(1, numOr(p.llm.timeout_secs, 300));
  p.llm.temperature = Math.min(2, Math.max(0, numOr(p.llm.temperature, 0.3)));
  p.llm.max_tokens = Math.max(1, numOr(p.llm.max_tokens, 4096));
  p.llm.map_threshold_tokens = Math.max(1, numOr(p.llm.map_threshold_tokens, 24000));

  p.kb.local_plugin_id = optionalText(p.kb.local_plugin_id);
  p.kb.base_url = textOr(p.kb.base_url, "https://api.openai.com");
  p.kb.model = textOr(p.kb.model, "text-embedding-3-small");
  p.kb.api_key_ref = textOr(p.kb.api_key_ref, "kb.default");
  p.kb.dimension = Math.max(1, numOr(p.kb.dimension, 1536));
  p.kb.timeout_secs = Math.max(1, numOr(p.kb.timeout_secs, 120));
  p.kb.top_k = Math.max(1, numOr(p.kb.top_k, 8));

  p.tasks.concurrency = Math.max(1, numOr(p.tasks.concurrency, 2));
  p.tasks.max_retry = Math.max(0, numOr(p.tasks.max_retry, 3));
  p.tasks.retry_interval_secs = Math.max(1, numOr(p.tasks.retry_interval_secs, 30));
  p.tasks.chunk_max_mib = Math.max(1, numOr(p.tasks.chunk_max_mib, 18));
  p.tasks.chunk_overlap_secs = Math.max(0, numOr(p.tasks.chunk_overlap_secs, 6));

  p.export.default_exporter = optionalText(p.export.default_exporter);
  p.export.pdf_engine = optionalText(p.export.pdf_engine);
  p.export.pandoc_path = optionalText(p.export.pandoc_path);

  // 空串在这里是合法含义（不绑定），只去首尾空白
  p.shortcuts.toggle_record = (p.shortcuts.toggle_record ?? "").trim();
  p.shortcuts.toggle_kws = (p.shortcuts.toggle_kws ?? "").trim();
  p.shortcuts.mark_silence = (p.shortcuts.mark_silence ?? "").trim();

  return p;
}

// ── Command 封装───────────────────────────────────────────────

export const api = {
  // 应用
  appInfo: () => invoke<AppInfo>("app_info"),
  appHealth: () => invoke<HealthInfo>("app_health"),
  getWarnings: () => invoke<UserNotice[]>("get_warnings"),
  /** 解析后的界面语言代码（`language: "system"` 时由后端按系统区域解析） */
  uiLocale: () => invoke<string>("ui_locale"),

  // 配置
  getConfig: () => invoke<AppConfig>("get_config"),
  setConfig: (config: AppConfig) =>
    invoke<UserNotice[]>("set_config", { config: normalizeConfigForSave(config) }),
  /** 全局快捷键注册失败项（启动 / 保存设置后） */
  shortcutsStatus: () => invoke<ShortcutFailure[]>("shortcuts_status"),

  // 密钥
  secretSet: (account: string, value: string) =>
    invoke<void>("secret_set", { account, value }),
  secretDelete: (account: string) => invoke<void>("secret_delete", { account }),
  secretHas: (account: string) => invoke<boolean>("secret_has", { account }),

  // 录音
  listInputDevices: () => invoke<DeviceInfo[]>("list_input_devices"),
  /** 采集自检：打开设备跑一小段再释放。device 为 null 时用配置里的设备 */
  captureProbe: (device: string | null) =>
    invoke<CaptureProbe>("capture_probe", { device }),
  /** 打开系统麦克风权限设置页 */
  openMicSettings: () => invoke<void>("open_mic_settings"),
  recordingStart: () => invoke<void>("recording_start"),
  recordingStop: () => invoke<void>("recording_stop"),
  recordingBegin: () => invoke<string>("recording_begin"),
  recordingEnd: () => invoke<string>("recording_end"),
  recordingStatus: () => invoke<CaptureSnapshot>("recording_status"),
  kwsSetListening: (enabled: boolean) =>
    invoke<void>("kws_set_listening", { enabled }),

  // 录音库
  libraryList: () => invoke<LibraryItem[]>("library_list"),
  libraryAdd: (name: string, path: string) =>
    invoke<number>("library_add", { name, path }),
  libraryRemove: (id: number) => invoke<void>("library_remove", { id }),
  libraryScan: (id: number) => invoke<ScanSummary>("library_scan", { id }),
  /** 扫描全部录音库，把尚未转写的录音排进 ASR 队列并恢复被暂停的任务 */
  recordingsProcess: () => invoke<ProcessSummary>("recordings_process"),
  /** 暂停所有排队中的转写任务（运行中的当前条跑完再停） */
  recordingsStop: () => invoke<number>("recordings_stop"),
  recordingList: () => invoke<RecordingItem[]>("recording_list"),
  recordingDelete: (uuid: string, deleteFile: boolean) =>
    invoke<string[]>("recording_delete", { uuid, deleteFile }),
  /** 移除 / 恢复录音（软隐藏，不动磁盘文件） */
  recordingIgnore: (uuid: string, ignored: boolean) =>
    invoke<void>("recording_ignore", { uuid, ignored }),
  /** 文稿「移除 / 恢复」：软隐藏，不动磁盘文件 */
  transcriptIgnore: (uuid: string, ignored: boolean) =>
    invoke<void>("transcript_ignore", { uuid, ignored }),
  /** 被移除的文稿清单（全量，跨来源） */
  transcriptIgnoredList: () =>
    invoke<IgnoredTranscriptItem[]>("transcript_ignored_list"),
  /** 某个录音库里被移除的录音清单 */
  libraryIgnoredList: (libraryId: number) =>
    invoke<IgnoredRecordingItem[]>("library_ignored_list", { libraryId }),
  recordingReprocess: (
    uuid: string,
    templateId?: number | null,
    asrTemplateId?: number | null,
  ) =>
    invoke<number>("recording_reprocess", {
      uuid,
      templateId: templateId ?? null,
      asrTemplateId: asrTemplateId ?? null,
    }),
  /** 只转写，不整理 */
  recordingTranscribe: (
    uuid: string,
    templateId?: number | null,
    asrTemplateId?: number | null,
  ) =>
    invoke<number>("recording_transcribe", {
      uuid,
      templateId: templateId ?? null,
      asrTemplateId: asrTemplateId ?? null,
    }),
  /** 只整理，要求已有转写文本 */
  recordingSummarize: (uuid: string, templateId?: number | null) =>
    invoke<number>("recording_summarize", { uuid, templateId: templateId ?? null }),
  recordingWaveform: (uuid: string, buckets?: number) =>
    invoke<Waveform>("recording_waveform", { uuid, buckets }),
  recordingOpenFolder: (uuid: string) =>
    invoke<void>("recording_open_folder", { uuid }),
  /** 手动重试归档；已归档 / 策略为不自动归档时后端会拒绝或返回 null */
  recordingArchive: (uuid: string) =>
    invoke<string | null>("recording_archive", { uuid }),
  recordingOpenArchive: (uuid: string) =>
    invoke<void>("recording_open_archive", { uuid }),
  archiveOpenDir: () => invoke<void>("archive_open_dir"),

  // 文稿
  transcriptList: () => invoke<TranscriptItem[]>("transcript_list"),
  transcriptGet: (uuid: string) =>
    invoke<TranscriptDetail>("transcript_get", { uuid }),
  transcriptSave: (uuid: string, content: string) =>
    invoke<void>("transcript_save", { uuid, content }),
  transcriptRename: (uuid: string, title: string) =>
    invoke<void>("transcript_rename", { uuid, title }),
  transcriptDelete: (uuid: string) =>
    invoke<void>("transcript_delete", { uuid }),
  transcriptCreate: (title: string) =>
    invoke<string>("transcript_create", { title }),
  /** 按文稿 uuid 触发 LLM 整理（需要关联录音） */
  transcriptSummarize: (uuid: string, templateId?: number | null) =>
    invoke<number>("transcript_summarize", { uuid, templateId: templateId ?? null }),
  /** 按文稿 uuid 触发「纪要润色」（scope=polish） */
  transcriptPolish: (uuid: string, templateId?: number | null) =>
    invoke<number>("transcript_polish", { uuid, templateId: templateId ?? null }),
  /** 纪要库删除纪要稿：只清纪要稿（进纪要回收站），文稿保留 */
  transcriptMinutesDelete: (uuid: string) => invoke<void>("transcript_minutes_delete", { uuid }),
  /** 回收站 */
  recycleList: (kind?: string | null) =>
    invoke<RecycleItem[]>("recycle_list", { kind: kind ?? null }),
  recycleRestore: (id: number) => invoke<void>("recycle_restore", { id }),
  recyclePurge: (id: number) => invoke<void>("recycle_purge", { id }),
  recycleEmpty: (kind?: string | null) =>
    invoke<number>("recycle_empty", { kind: kind ?? null }),
  /** 把已有转写稿与提炼稿批量转成简体（不动用户手写的编辑稿） */
  transcriptsSimplifyAll: () =>
    invoke<number>("transcripts_simplify_all"),

  // 检索
  searchTranscripts: (query: string, limit?: number) =>
    invoke<SearchHit[]>("search_transcripts", { query, limit }),

  // 任务
  taskList: (limit?: number) => invoke<TaskItem[]>("task_list", { limit }),
  taskListByIds: (ids: number[]) => invoke<TaskItem[]>("task_list_by_ids", { ids }),
  taskCancel: (id: number) => invoke<void>("task_cancel", { id }),
  /** 暂停排队中的任务 */
  taskSuspend: (id: number) => invoke<void>("task_suspend", { id }),
  /** 继续被暂停的任务 */
  taskResume: (id: number) => invoke<void>("task_resume", { id }),
  /** 删除一条已结束的任务记录 */
  taskDelete: (id: number) => invoke<void>("task_delete", { id }),
  taskRetry: (id: number) => invoke<void>("task_retry", { id }),
  taskCounts: () => invoke<[string, number][]>("task_counts"),
  /** 侧栏角标只需要 pending + running 的合计，不拉全状态统计 */
  taskActiveCount: () => invoke<number>("task_active_count"),
  /** 清空已结束（成功/失败/取消）的任务记录，返回删除条数 */
  taskClear: () => invoke<number>("task_clear"),

  // 标签
  tagList: () => invoke<TagItem[]>("tag_list"),
  tagRelations: (targetType: "recording" | "transcript") =>
    invoke<TagRelItem[]>("tag_relations", { targetType }),
  tagAttach: (targetType: string, targetUuid: string, tagName: string) =>
    invoke<void>("tag_attach", { targetType, targetUuid, tagName }),
  tagDetach: (targetType: string, targetUuid: string, tagId: number) =>
    invoke<void>("tag_detach", { targetType, targetUuid, tagId }),

  // 知识库
  kbStatus: () => invoke<KbStatus>("kb_status"),
  kbRebuild: () => invoke<number>("kb_rebuild"),
  /** 已建立索引的文档列表（知识库浏览） */
  kbDocuments: () => invoke<KbDocRow[]>("kb_documents"),
  /** 某篇文档在索引里的全部块 */
  kbDocumentChunks: (transcriptUuid: string) =>
    invoke<KbChunkRow[]>("kb_document_chunks", { transcriptUuid }),
  /** 单篇文稿增量同步（保存后自动调用；KB 停用或签名不符时返回 0） */
  kbSyncTranscript: (transcriptUuid: string) =>
    invoke<number>("kb_sync_transcript", { transcriptUuid }),
  kbAsk: (question: string, templateId?: number | null) =>
    invoke<RagAnswer>("kb_ask", { question, templateId: templateId ?? null }),

  // 模型连通性自检（模型设置页的「测试有效性」）
  // 传的是**当前表单里的**配置，不是已保存的配置 —— 改完不保存也能测到新参数
  asrTest: (cfg: RemoteAsrConfig, apiKey: string | null = null) =>
    invoke<ConnectivityTestResult>("asr_test", { cfg, apiKey }),
  llmTest: (cfg: LlmConfig, apiKey: string | null = null) =>
    invoke<ConnectivityTestResult>("llm_test", { cfg, apiKey }),
  kbTest: (cfg: KbConfig, apiKey: string | null = null) =>
    invoke<ConnectivityTestResult>("kb_test", { cfg, apiKey }),
  /** 测试有效后拉取模型列表（失败不影响测试结论） */
  asrListModels: (cfg: RemoteAsrConfig) => invoke<string[]>("asr_list_models", { cfg }),
  llmListModels: (cfg: LlmConfig) => invoke<string[]>("llm_list_models", { cfg }),
  kbListModels: (cfg: KbConfig) => invoke<string[]>("kb_list_models", { cfg }),

  // 关键词唤醒
  kwsStatus: () => invoke<KwsStatus>("kws_status"),
  kwsLoad: () => invoke<void>("kws_load"),
  kwsUnload: () => invoke<void>("kws_unload"),

  // 说话人分离
  diarizationStatus: () => invoke<DiarizationStatus>("diarization_status"),
  diarizationApply: (recordingUuid: string) =>
    invoke<number>("diarization_apply", { recordingUuid }),

  // 插件与导出
  pluginListAsr: () => invoke<AsrPluginInfo[]>("plugin_list_asr"),
  pluginListEmbedding: () => invoke<EmbeddingPluginInfo[]>("plugin_list_embedding"),
  pluginListExporters: () => invoke<ExporterPluginInfo[]>("plugin_list_exporters"),
  pluginListOcr: () => invoke<OcrPluginInfo[]>("plugin_list_ocr"),
  pluginListPdfEngines: () => invoke<PdfEnginePluginInfo[]>("plugin_list_pdf_engines"),
  /** 单图试用识别：不改原文稿库、不触发 PDF 扫描，显式指定插件 id 与语言。 */
  ocrRecognize: (imagePath: string, language: string | null, pluginId: string | null) =>
    invoke<OcrResult>("ocr_recognize", { imagePath, language, pluginId }),
  /**
   * 导出环境体检。
   *
   * `pandocPath` 传了就用它（输入框里还没保存的值），不传用已保存配置。
   * `force` 用于「重新体检」：绕过后端 30 秒结果缓存，否则刚装好的 pandoc
   * 仍会被判成「未安装」。
   */
  exportEnvironment: (pandocPath?: string | null, force?: boolean) =>
    invoke<ExportEnvironment>("export_environment", {
      pandocPath: pandocPath ?? null,
      force: force ?? false,
    }),
  /** 统计可清理的临时 / 缓存占用 */
  storageUsage: () => invoke<StorageUsage>("storage_usage"),
  /** 执行清理（有任务在跑时后端会拒绝） */
  storageCleanup: () => invoke<CleanupOutcome[]>("storage_cleanup"),
  /** 列出提示词模板；不传场景则返回全部 */
  llmTemplateList: (appliesTo?: string | null) =>
    invoke<PromptTemplate[]>("llm_template_list", { appliesTo: appliesTo ?? null }),
  /** 新建或更新提示词模板，返回 id */
  llmTemplateSave: (input: PromptTemplateInput) =>
    invoke<number>("llm_template_save", { input }),
  /** 删除提示词模板（默认模板不允许删） */
  llmTemplateDelete: (id: number) => invoke<void>("llm_template_delete", { id }),
  /** 把某模板设为它所属场景的默认 */
  llmTemplateSetDefault: (id: number) =>
    invoke<void>("llm_template_set_default", { id }),
  /** 克隆模板为可编辑副本，返回新模板 id */
  llmTemplateClone: (id: number, name?: string | null) =>
    invoke<number>("llm_template_clone", { id, name: name ?? null }),
  /** 列出已挂载的文档库 */
  docLibraryList: () => invoke<DocLibraryItem[]>("doc_library_list"),
  /** 把一个目录挂成文档库（同路径幂等） */
  docLibraryAdd: (path: string, name?: string | null) =>
    invoke<number>("doc_library_add", { path, name: name ?? null }),
  /** 扫描文档库，把 txt/md 读入文稿库 */
  docLibraryScan: (id: number) => invoke<DocScanSummary>("doc_library_scan", { id }),
  /** 移除一个文档库（只解挂，不清文稿） */
  docLibraryRemove: (id: number) => invoke<void>("doc_library_remove", { id }),
  /** 对一篇文档跑 LLM 整理（结果写入 polished_text） */
  docProcess: (uuid: string, templateId?: number | null) =>
    invoke<void>("doc_process", { uuid, templateId: templateId ?? null }),
  exportFile: (request: {
    transcript_uuid: string;
    format: string;
    plugin_id?: string | null;
    output_path?: string | null;
  }) =>
    invoke<{ output_path: string; elapsed_ms: number; warnings: UserNotice[] }>(
      "export_file",
      { request },
    ),
};

// ── 事件监听───────────────────────────────────────────────────

export const events = {
  /** 录音状态变化 */
  onCaptureState: (cb: (s: CaptureSnapshot) => void): Promise<UnlistenFn> =>
    listen<CaptureSnapshot>("capture:state", (e) => cb(e.payload)),

  /** 任务进度 */
  onTaskProgress: (
    cb: (p: {
      task_id: number;
      recording_uuid: string;
      status: string;
      progress: number;
      message: string | null;
    }) => void,
  ): Promise<UnlistenFn> =>
    listen<{
      task_id: number;
      recording_uuid: string;
      status: string;
      progress: number;
      message: string | null;
    }>("task:progress", (e) => cb(e.payload)),

  /** 口令命中（后端 KwsHit：keyword / kind / state） */
  onKeywordHit: (
    cb: (p: { keyword: string; kind: string; state: string }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ keyword: string; kind: string; state: string }>("kws:hit", (e) => cb(e.payload)),

  /**
   * 口令动作执行结果。
   *
   * `applied` 为 false 时 `reason` 是语言中立的原因码（not_recording /
   * already_recording / already_paused / not_paused / start_failed /
   * stop_failed / internal_error），由界面映射成各语言的文案。
   */
  onKwsAction: (
    cb: (p: { action: string; applied: boolean; reason: string | null }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ action: string; applied: boolean; reason: string | null }>("kws:action", (e) =>
      cb(e.payload),
    ),

  /** 全局快捷键插入静默标记的结果（成功 / 不在录音中） */
  onSilenceMarked: (cb: (p: SilenceMarked) => void): Promise<UnlistenFn> =>
    listen<SilenceMarked>("recording:silence", (e) => cb(e.payload)),

  /** 后台单篇文稿已同步进知识库 —— 知识库页据此标记过期 */
  onKbSynced: (cb: () => void): Promise<UnlistenFn> =>
    listen<null>("kb:synced", () => cb()),

  /** 后台知识库同步最终失败（已重新排队稍后自动重试；error 为原始错误） */
  onKbSyncFailed: (
    cb: (p: { uuids: string[]; error: string }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ uuids: string[]; error: string }>("kb:sync-failed", (e) => cb(e.payload)),
};

// ── 工具───────────────────────────────────────────────────────

/** 格式化时长（秒 → mm:ss 或 hh:mm:ss） */
export function formatDuration(secs: number | null | undefined): string {
  if (secs == null || !isFinite(secs)) return "--:--";
  const s = Math.floor(secs % 60);
  const m = Math.floor((secs / 60) % 60);
  const h = Math.floor(secs / 3600);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** 格式化时间戳（秒 → 本地时间字符串） */
export function formatTime(ts: number | null | undefined): string {
  if (!ts) return "—";
  return new Date(ts * 1000).toLocaleString();
}

/** 格式化文件大小 */
export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  return `${(bytes / 1024 / 1024 / 1024).toFixed(2)} GB`;
}
