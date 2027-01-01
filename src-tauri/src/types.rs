//! VoiceDrawer · 声屉 —— 跨模块共享类型
//!
//! 这些类型在 command 边界上流转，serde 属性即为前端契约。
//! 改动前请对照 docs/PRD.md §3 与 §4。

use serde::{Deserialize, Serialize};

/// 录音模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordMode {
    /// 按住录音
    Press,
    /// 点按启停
    Click,
    /// 口令唤醒
    Keyword,
}

impl RecordMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecordMode::Press => "press",
            RecordMode::Click => "click",
            RecordMode::Keyword => "keyword",
        }
    }
}

/// 录音处理状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordingStatus {
    Pending,
    Processing,
    /// 已转写、尚未整理（`auto_llm` 关闭或只跑了 ASR）
    Transcribed,
    Success,
    Failed,
    NeedsReview,
}

impl RecordingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            RecordingStatus::Pending => "pending",
            RecordingStatus::Processing => "processing",
            RecordingStatus::Transcribed => "transcribed",
            RecordingStatus::Success => "success",
            RecordingStatus::Failed => "failed",
            RecordingStatus::NeedsReview => "needs_review",
        }
    }
}

/// ASR 段落（含时间戳与说话人）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrSegment {
    /// 起始毫秒
    pub start_ms: i64,
    /// 结束毫秒
    pub end_ms: i64,
    pub text: String,
    /// 说话人标识 S1/S2，无则为 None
    pub speaker: Option<String>,
}

/// ASR 转写结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrResult {
    /// 完整文本
    pub text: String,
    /// 段落（带时间戳）
    pub segments: Vec<AsrSegment>,
    /// 使用的模型标识
    pub model: String,
    /// 实际耗时（毫秒）
    pub elapsed_ms: u64,
}

/// LLM 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmMessage {
    pub role: String,
    pub content: String,
}

impl LlmMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }
}

/// LLM 调用结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmResult {
    pub content: String,
    pub model: String,
    pub elapsed_ms: u64,
    /// 输入 token 估算
    pub prompt_tokens: usize,
    /// 输出 token 估算
    pub completion_tokens: usize,
}

/// 任务类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskType {
    Asr,
    Llm,
    /// 纪要润色（LLM 润色模板；与「整理」任务分开计数/去重）
    Polish,
}

impl TaskType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskType::Asr => "asr",
            TaskType::Llm => "llm",
            TaskType::Polish => "polish",
        }
    }

    /// 从数据库里的字符串还原（未知值返回 None，不 panic）
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "asr" => Some(TaskType::Asr),
            "llm" => Some(TaskType::Llm),
            "polish" => Some(TaskType::Polish),
            _ => None,
        }
    }
}

/// 任务状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Pending,
    Running,
    /// 已被用户暂停：暂不派发，等用户点「继续」再回队列
    Suspended,
    Success,
    Failed,
    Cancelled,
}

impl TaskStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::Running => "running",
            TaskStatus::Suspended => "suspended",
            TaskStatus::Success => "success",
            TaskStatus::Failed => "failed",
            TaskStatus::Cancelled => "cancelled",
        }
    }
}

/// 录音记录（列表项）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingItem {
    pub uuid: String,
    pub title: Option<String>,
    pub raw_file_path: String,
    /// 列表展示用的具体文件类型：源路径的小写扩展名（不含点）；无扩展名为空串
    pub file_type: String,
    pub archive_file_path: Option<String>,
    /// 归档失败原因。归档失败不影响转写 / 整理状态，单独展示与重试。
    pub archive_error: Option<String>,
    pub source_type: String,
    /// 本次转写使用的引擎标识：`remote:<model>` / `local:<plugin>:<model>`；
    /// 旧记录为 None，界面回退到 `asr_model`
    pub asr_engine: Option<String>,
    /// 最近一次转写的模型标识（保留 AsrResult.model 原值）
    pub asr_model: Option<String>,
    pub duration: Option<f64>,
    pub record_mode: Option<String>,
    /// 整条录音的处理状态（转写 + 整理的汇总）
    pub status: String,
    pub error_msg: Option<String>,
    /// 最近一次 ASR 任务状态（无任务为 None）—— 转写与整理是独立环节，
    /// 只用一个 `status` 会让「已转写待整理」看起来像没跑过
    pub asr_status: Option<String>,
    /// 最近一次 LLM 任务状态（无任务为 None）
    pub llm_status: Option<String>,
    /// 是否已有转写文本（决定「整理」按钮能否点击）
    pub has_transcript: bool,
    /// 关联文稿 uuid（没有文稿为 None）—— 播放器用它取逐句时间轴
    pub transcript_uuid: Option<String>,
    pub location: Option<String>,
    pub topic: Option<String>,
    pub speakers: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 「忽略文件清单」条目 —— 被「移除」的录音（磁盘文件仍在）。
///
/// 列表里只显示 `ignored = 1` 的录音；恢复后重新回到录音列表。
/// 只需展示与恢复所需的字段，不复用 [`RecordingItem`]（那是完整行，
/// 会带上转写状态等无关信息，也为避免误把忽略行当成正常行渲染）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoredRecordingItem {
    pub uuid: String,
    /// 录音标题（无文稿时为空）
    pub title: Option<String>,
    pub raw_file_path: String,
    pub duration: Option<f64>,
    pub created_at: i64,
    /// 磁盘文件当前是否还在（用户可能已在资源管理器里删掉）
    pub file_exists: bool,
    /// 自动忽略的原因（如「视频中没有音轨」「音轨是静音的」）；手动移除为空
    pub error_msg: Option<String>,
}

/// 文稿库「忽略清单」条目：被「移除」的文稿（源文档或录音转写产物）。
///
/// 与 [`IgnoredRecordingItem`] 同级：录音库忽略的是录音文件，文稿库忽略的是
/// `transcript` 行本身（`source = document` 的扫描文档与 `source = recording`
/// 的转写产物都在文稿库里混排，所以两张清单互不相干）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoredTranscriptItem {
    pub uuid: String,
    pub title: String,
    /// recording = 录音转写产物；document = 扫描入库的文档
    pub source: String,
    /// 文件路径：文档取 `doc_path`，录音取关联录音的 `raw_file_path`
    pub path: String,
    pub created_at: i64,
    /// 磁盘文件当前是否还在
    pub file_exists: bool,
}

/// 文稿记录（列表项）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptItem {
    pub uuid: String,
    pub recording_uuid: Option<String>,
    /// `recording`（录音转写产物）/ `document`（扫描入库的文档）
    pub source: String,
    /// 本次转写使用的引擎标识（仅录音转写产物有值；文档/空白文稿为 None）
    pub asr_engine: Option<String>,
    /// 最近一次转写的模型标识（仅录音转写产物有值）
    pub asr_model: Option<String>,
    pub title: String,
    /// 列表展示用的具体文件类型：源路径的小写扩展名（不含点）；无扩展名为空串
    pub file_type: String,
    /// 是否已被编辑过（edit_content 非空且与 polished 不同）
    pub edited: bool,
    /// 是否已有提炼稿（「提炼库」按此筛行，也决定「整理」是否还有活可干）
    pub has_polished: bool,
    /// 关联录音最近一次 ASR 任务状态（无录音 / 无任务为 None）
    pub asr_status: Option<String>,
    /// 关联录音最近一次 LLM 任务状态（无录音 / 无任务为 None）
    pub llm_status: Option<String>,
    /// 原稿库显示的字数：编辑器实际打开内容的非空白字符数
    /// （编辑稿 → 提炼稿 → 原始 ASR，与 `EditorPage` 的加载优先级一致）
    pub char_count: i64,
    /// 纪要库显示的字数：提炼稿的非空白字符数
    pub refined_char_count: i64,
    /// 上一次整理使用的提示词模板 id（None = 该场景默认模板）
    pub template_id: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 文稿详情
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptDetail {
    #[serde(flatten)]
    pub item: TranscriptItem,
    pub raw_asr_text: Option<String>,
    pub polished_text: Option<String>,
    pub edit_content: String,
    /// 编辑稿是否基于旧转写（转写后来变了）。只用于提示，不自动覆盖手稿。
    pub edit_base_stale: bool,
    pub segments: Vec<TranscriptSegment>,
}

/// 文稿段落
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub idx: i32,
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: Option<String>,
    pub speaker_name: Option<String>,
    pub text: String,
}

/// 任务项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskItem {
    pub id: i64,
    pub recording_uuid: String,
    /// 录音的标题（文稿标题），没有转写结果时为 None
    pub recording_title: Option<String>,
    /// 录音文件路径 —— 任务中心用它显示文件名，免得只有一串 uuid
    pub recording_path: Option<String>,
    pub task_type: String,
    pub stage: Option<String>,
    pub status: String,
    pub retry_count: i32,
    pub max_retry: i32,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    /// 本次执行开始时间（Unix 秒）；排队中为 None
    pub started_at: Option<i64>,
    /// 执行结束时间（Unix 秒）；未结束为 None
    pub finished_at: Option<i64>,
}

/// 扫描结果摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSummary {
    pub library_id: i64,
    pub scanned: usize,
    pub added: usize,
    pub changed: usize,
    pub skipped: usize,
    /// 本轮发现「记录还在、文件已不在磁盘」的录音数
    #[serde(default)]
    pub missing: usize,
    /// 跳过的符号链接数（不跟随链接，避免环与指向库外的文件）
    #[serde(default)]
    pub skipped_links: usize,
    /// 非致命警告（如「未检测到 ffmpeg，视频识别已禁用」）——
    /// 与 errors 分开，前端能显示为提示而不是错误
    #[serde(default)]
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

/// 「处理」录音库的汇总：扫描全部已启用目录，并把尚未转写的录音排进 ASR 队列。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessSummary {
    /// 处理的录音库数量
    pub libraries: usize,
    /// 看到的音频文件数
    pub scanned: usize,
    /// 新入库数
    pub added: usize,
    /// 内容变更数
    pub changed: usize,
    /// 本次排进 ASR 队列的录音数
    pub enqueued: usize,
    /// 已在队列中（或正在转写）而跳过的数量
    pub already_queued: usize,
    /// 单个目录/文件层的错误（不中断整轮处理）
    pub errors: Vec<String>,
}

/// 录音库
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub kind: String,
    pub enabled: bool,
    pub last_scan_at: Option<i64>,
    pub last_error: Option<String>,
    /// 该库下未忽略的录音数（文件夹管理模态的「录音数」列）
    pub recording_count: i64,
}

/// 标签
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagItem {
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
}

/// 某个对象上已挂的标签（`tag_relations` 的返回项）。
///
/// 列表页需要「每行显示自己的标签」，逐行调 `tag_list` 会变成 N+1 次查询，
/// 所以一次取回某类对象的全部关联，前端按 `target_uuid` 分组。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagRelItem {
    pub target_uuid: String,
    pub id: i64,
    pub name: String,
    pub color: Option<String>,
}

/// 检索结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub transcript_uuid: String,
    pub title: String,
    /// 高亮片段（含 ‹› 标记）
    pub snippet: String,
    pub updated_at: i64,
}

/// 录音实时状态（推送给前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordingState {
    pub recording: bool,
    /// 已录制秒数
    pub elapsed_secs: f64,
    /// 当前 RMS 电平（0.0 - 1.0）
    pub level: f32,
    /// 峰值包络（用于波形绘制），每个元素 0.0 - 1.0
    pub peaks: Vec<f32>,
    /// 采样率
    pub sample_rate: u32,
}

/// 任务进度事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskProgress {
    pub task_id: i64,
    pub recording_uuid: String,
    pub status: String,
    /// 0.0 - 1.0，无进度时为 -1
    pub progress: f32,
    pub message: Option<String>,
}

/// 导出请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRequest {
    pub transcript_uuid: String,
    /// md / docx / pdf / html / epub / odt / rtf / tex
    pub format: String,
    /// 导出插件 id，为空则用 pandoc 默认样式
    pub plugin_id: Option<String>,
    /// 输出路径，为空则弹出保存对话框
    pub output_path: Option<String>,
}

/// 导出结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub output_path: String,
    pub elapsed_ms: u64,
    /// 导出成功但产物可能不可用的警告（如系统缺 pdftotext，无法校验 PDF 中文）。
    /// 调用方必须展示给用户：警告不是错误，但也不能静默丢掉。
    /// 只带稳定 code，文案由前端按界面语言翻译。
    #[serde(default)]
    pub warnings: Vec<crate::warn::UserNotice>,
}

/// 外部依赖体检
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportEnvironment {
    pub pandoc_path: Option<String>,
    /// pandoc 的命中来源：`"path"`（PATH 环境变量）或 `"configured"`（自定义路径）。
    /// 机器码，由前端翻译成界面语言。
    pub pandoc_source: Option<String>,
    pub pandoc_version: Option<String>,
    pub pandoc_ok: bool,
    /// 可用的 PDF 引擎，按优先级排列
    pub pdf_engines: Vec<String>,
    /// 与 `pdf_engines` 同序的来源明细（插件或 PATH）。
    #[serde(default)]
    pub pdf_engine_details: Vec<crate::pdf_engine::PdfEngineDetail>,
    /// 是否检测到中文字体
    pub cjk_font: bool,
    /// CJK 字体名
    pub cjk_font_name: Option<String>,
    /// ffmpeg 可执行文件路径（exe 同级优先，其次 PATH）
    pub ffmpeg_path: Option<String>,
    /// ffmpeg 版本号
    pub ffmpeg_version: Option<String>,
    /// 是否检测到**可运行**的 ffmpeg。
    /// 与 `pandoc_ok` 不同：当前没有功能依赖 ffmpeg，为 false 也不禁用任何操作。
    pub ffmpeg_ok: bool,
    /// 诊断信息（带稳定 code，前端按界面语言翻译）
    pub notes: Vec<crate::warn::UserNotice>,
}

/// 模型连通性自检结果（模型设置页的「测试有效性」）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectivityTestResult {
    pub ok: bool,
    /// 成功时的技术摘要（模型名 / 维度 / 字符数），失败时为错误原因
    pub detail: String,
    /// 总耗时（毫秒）
    pub elapsed_ms: u64,
}

/// 本地 ASR 插件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AsrPluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub plugin_type: String,
    pub platform: String,
    pub capabilities: Vec<String>,
    pub entry_path: String,
    pub entry_exists: bool,
    /// 运行时来源：`system`（调用系统环境，默认最小包）或 `bundled`（随包自带，plus 集成包）
    #[serde(default)]
    pub runtime_mode: String,
    pub model_path: Option<String>,
    pub model_exists: bool,
    pub enabled: bool,
    /// 来源：`bundled`（exe 同级 `plugins/asr`，随程序发行）或 `user`（数据目录，用户自装）
    pub source: String,
    pub error: Option<String>,
}

/// 本地向量模型插件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingPluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub plugin_type: String,
    pub platform: String,
    pub capabilities: Vec<String>,
    pub entry_path: String,
    pub entry_exists: bool,
    /// 运行时来源：`system`（调用系统环境，默认最小包）或 `bundled`（随包自带，plus 集成包）
    #[serde(default)]
    pub runtime_mode: String,
    pub model_path: Option<String>,
    pub model_exists: bool,
    /// 写进索引签名的模型标识
    pub model_id: String,
    /// 向量维度
    pub dimension: usize,
    /// 模型上下文长度（token）
    pub max_tokens: usize,
    /// 来源：`bundled`（exe 同级 `plugins/embedding`）或 `user`（数据目录）
    pub source: String,
    pub error: Option<String>,
}

/// 导出插件信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExporterPluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub entry_path: String,
    pub entry_exists: bool,
    /// 运行时来源：`system`（依赖系统 pandoc）或 `bundled`（插件自带 pandoc，plus 包）
    #[serde(default)]
    pub runtime_mode: String,
    pub supported_formats: Vec<String>,
    /// 来源：`user`（数据目录，用户自装）或 `bundled`（随程序发行）
    pub source: String,
    pub error: Option<String>,
    /// 插件目录里是否集成了 pandoc 可执行文件（路径相对插件根目录）
    pub bundled_pandoc: Option<String>,
}

/// 通用错误响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
    /// 是否可重试
    pub retryable: bool,
}

impl ErrorInfo {
    pub fn new(code: &str, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
        }
    }
}
