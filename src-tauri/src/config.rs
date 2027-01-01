//! VoiceDrawer · 声屉 —— 配置存储
//!
//! 配置存 JSON 文件（`{数据目录}/config.json`），**不含任何密钥**。
//! 密钥一律走系统密钥链，见 [`crate::secrets`]。
//!
//! 读取时对缺失字段做默认值填充，因此新增配置项不会破坏旧配置文件。

use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::warn::UserNotice;

/// 当前配置格式版本。
///
/// 旧版本靠「配置里有没有某个已删除字段」猜是不是升级上来的，一旦某个迁移
/// 顺手写了配置，后面的迁移就再也触发不了。改成显式版本号后，每个迁移
/// 只需要关心「文件记录的版本 < 当前版本」。
pub const CONFIG_VERSION: u32 = 4;

/// 界面语言
///
/// 同时用作 ASR 语言提示和 LLM 输出语言（见 [`Language::code`]）。
/// `System` 按系统区域解析；其余值都是 BCP-47 两字母代码。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// 跟随系统语言（首次安装的默认值）
    #[default]
    System,
    Zh,
    En,
    Ja,
    Ko,
    Es,
    Fr,
    De,
    Ru,
    Pt,
}

/// 把系统 locale 标签映射成支持的界面语言。未知语言回退简体中文。
fn language_from_tag(raw: &str) -> Language {
    let tag = raw
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match tag.as_str() {
        "en" => Language::En,
        "ja" => Language::Ja,
        "ko" => Language::Ko,
        "es" => Language::Es,
        "fr" => Language::Fr,
        "de" => Language::De,
        "ru" => Language::Ru,
        "pt" => Language::Pt,
        _ => Language::Zh,
    }
}

/// 系统语言探测（结果缓存，进程内只查一次）
fn detect_system_language() -> Language {
    static CACHE: OnceLock<Language> = OnceLock::new();
    *CACHE.get_or_init(|| {
        // `sys_locale` 返回形如 `zh-CN` / `zh-Hans-CN` / `en-US`
        language_from_tag(&sys_locale::get_locale().unwrap_or_default())
    })
}

impl Language {
    /// 解析成具体语言：`System` 换成探测到的系统语言，其余原样返回
    pub fn resolved(&self) -> Language {
        match self {
            Language::System => detect_system_language(),
            other => *other,
        }
    }

    /// 语言代码（供界面 locale、ASR 的 `language` 参数、LLM 提示语言使用）
    pub fn code(&self) -> &'static str {
        match self.resolved() {
            Language::Zh => "zh",
            Language::En => "en",
            Language::Ja => "ja",
            Language::Ko => "ko",
            Language::Es => "es",
            Language::Fr => "fr",
            Language::De => "de",
            Language::Ru => "ru",
            Language::Pt => "pt",
            // `resolved()` 不会再返回 System，这里只是让 match 完整
            Language::System => "zh",
        }
    }
}

/// 主题
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// 归档策略
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum ArchiveStrategy {
    /// 仅复制副本归档，原文件保留
    Copy,
    /// 移动原文件到归档目录（仅对内录音；外部导入退化为复制）
    Move,
    /// 不自动归档（默认：升级后不静默复制历史音频）
    #[default]
    None,
}

/// 归档配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchiveConfig {
    /// 归档策略
    pub strategy: ArchiveStrategy,
}

impl Default for ArchiveConfig {
    fn default() -> Self {
        Self {
            strategy: ArchiveStrategy::None,
        }
    }
}

/// 录音参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingConfig {
    /// 默认录音模式
    pub mode: String,
    /// 采样率（固定 16kHz，适配 ASR）
    pub sample_rate: u32,
    /// 声道数（固定单声道）
    pub channels: u16,
    /// 位深（固定 16bit）
    pub bits_per_sample: u16,
    /// 单次录音最大时长（秒）
    pub max_duration_secs: u64,
    /// 输入设备名，空表示系统默认
    pub input_device: Option<String>,
    /// 静音检测阈值（RMS），低于此值视为静音
    pub silence_threshold: f32,
    /// 静音持续多久后提示（秒）
    pub silence_warn_secs: u64,
}

impl Default for RecordingConfig {
    fn default() -> Self {
        Self {
            mode: "click".into(),
            sample_rate: 16_000,
            channels: 1,
            bits_per_sample: 16,
            max_duration_secs: 4 * 3600,
            input_device: None,
            silence_threshold: 0.001,
            silence_warn_secs: 10,
        }
    }
}

/// 口令（关键词唤醒）参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KwsConfig {
    /// 总开关
    pub enabled: bool,
    /// 唤醒词列表（用户可自定义）
    pub wake_words: Vec<String>,
    /// 命令窗口时长（毫秒）
    pub command_window_ms: u64,
    /// 每个词的触发阈值（越大越难触发），下标与 wake_words 对应
    pub thresholds: Vec<f32>,
    /// 触发后冷却时长（毫秒）
    pub cooldown_ms: u64,
    /// 是否播放提示音
    pub play_sound: bool,
    /// 是否弹窗提示
    pub show_popup: bool,
}

impl Default for KwsConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            // 默认唤醒词与产品名呼应。可在设置页里增删改，或直接编辑
            // `{数据目录}/config.json` 的 `kws.wake_words`。
            wake_words: vec!["声屉同学".into(), "小安同学".into()],
            command_window_ms: 4000,
            thresholds: vec![0.25, 0.25],
            cooldown_ms: 3000,
            play_sound: true,
            show_popup: true,
        }
    }
}

/// 转写引擎来源
///
/// 与 [`KbProvider`] 同构：本地 ASR 插件（whisper-cli）与远端 API 两种，
/// **必须显式选择**，不做「远端失败自动回落本地」的隐式行为 —— 回落会掩盖
/// 配置问题，用户只会看到「时好时坏」。
///
/// 默认 `Local`：本地插件（如 whisper-local）是开箱即用的一方能力；
/// 旧配置文件没有这个字段时按本地处理，与升级前「本地插件兜底」的最终
/// 行为一致（远端没配/没密钥时本来就只会走本地）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AsrProvider {
    /// `plugins/asr/<id>/` 下的 whisper-cli 插件
    #[default]
    Local,
    /// OpenAI 兼容 `/v1/audio/transcriptions`
    Remote,
}

/// 远端 ASR 参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteAsrConfig {
    /// 是否启用远端 ASR。
    ///
    /// 停用只是**不走远端**：转写会回落到本地 ASR 插件；本地插件也没有时才失败，
    /// 并在错误里说清两个原因。默认开启，保持旧配置的行为。
    pub enabled: bool,
    /// 转写引擎：远端 API / 本地插件（与向量库的 provider 同构）
    pub provider: AsrProvider,
    /// 本地插件 id；`None` 表示自动选第一个可用插件
    pub local_plugin_id: Option<String>,
    pub base_url: String,
    pub model: String,
    /// 超时（秒）
    pub timeout_secs: u64,
    /// 密钥在密钥链中的引用标识
    pub api_key_ref: String,
    /// 语言提示，None 表示自动检测
    pub language: Option<String>,
}

impl Default for RemoteAsrConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            provider: AsrProvider::Local,
            local_plugin_id: None,
            base_url: "https://api.openai.com".into(),
            model: "whisper-1".into(),
            timeout_secs: 600,
            api_key_ref: "asr.default".into(),
            language: None,
        }
    }
}

/// LLM 参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LlmConfig {
    /// 是否启用 LLM 整理。
    ///
    /// 停用后**自动整理静默跳过、不入队**（避免队列池被「已停用」刷满失败任务）；
    /// 用户手动点「整理」时才报错提示「已在模型设置中停用」。默认开启。
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub timeout_secs: u64,
    pub temperature: f32,
    /// 最大输出 token
    pub max_tokens: usize,
    /// 密钥在密钥链中的引用标识
    pub api_key_ref: String,
    /// Map-Reduce 的切分阈值（token 估算）
    pub map_threshold_tokens: usize,
    /// 使用的模板 id
    pub template_id: Option<i64>,
}

impl Default for LlmConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: "https://api.openai.com".into(),
            model: "gpt-4o-mini".into(),
            timeout_secs: 300,
            temperature: 0.3,
            max_tokens: 4096,
            api_key_ref: "llm.default".into(),
            map_threshold_tokens: 24_000,
            template_id: None,
        }
    }
}

/// 任务参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TasksConfig {
    /// 并发上限
    pub concurrency: usize,
    /// 最大重试次数
    pub max_retry: i32,
    /// 重试基础间隔（秒）
    pub retry_interval_secs: u64,
    /// 分片上传体上限（MiB）
    pub chunk_max_mib: usize,
    /// 分片重叠时长（秒）
    pub chunk_overlap_secs: u64,
    /// 单个任务单次执行的硬超时（秒）；超时会被中止并标为失败，避免卡死占住并发许可
    pub task_timeout_secs: u64,
    /// 新录音 / 扫描入库后自动创建 ASR 任务。
    ///
    /// **默认关闭**：入库只是「登记文件」，要不要转写、什么时候转写由用户决定 ——
    /// 录音库里点「处理」一次性把所有新文件排进任务中心。
    /// 打开它则会退回到「入库即排队」的行为。
    pub auto_asr: bool,
    /// ASR 成功后自动创建 LLM 整理任务。
    ///
    /// **默认关闭**：转写与整理是两个独立环节，要不要提炼由用户决定 ——
    /// 录音库点「处理」会把所有未完成的环节（转写、提炼）一次性补齐。
    /// 打开它则退回到「转写完立刻整理」的行为。
    pub auto_llm: bool,
}

impl Default for TasksConfig {
    fn default() -> Self {
        Self {
            concurrency: 2,
            max_retry: 3,
            retry_interval_secs: 30,
            chunk_max_mib: 18,
            chunk_overlap_secs: 6,
            task_timeout_secs: 7200,
            // 入库只登记，不自动转写（见 `auto_asr` 的说明）。
            // 转写完成也不自动整理 —— 两个自动化都默认关闭，
            // 需要批量处理时到录音库点「处理」。
            auto_asr: false,
            auto_llm: false,
        }
    }
}

/// 文本后处理参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TextConfig {
    /// 把识别结果统一转成简体中文。
    ///
    /// whisper 对中文常常输出繁体（训练语料所致），而界面与用户预期都是简体。
    /// 转换对英文 / 日文 / 韩文是恒等变换，因此不需要先判断语言。
    pub chinese_simplified: bool,
}

impl Default for TextConfig {
    fn default() -> Self {
        Self {
            chinese_simplified: true,
        }
    }
}

/// 扫描参数
///
/// 没有「扫描间隔」：主程序**不跑定时扫描**。扫描只由用户在录音库点「扫描」/「处理」
/// 触发 —— 自动扫描会让人以为有后台定时任务，实际根本没有，反而掩盖了
/// 「入库」和「转写」是两个动作这件事。旧配置里的 `interval_secs` 读到也会被忽略。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ScanConfig {
    /// 是否递归子目录
    pub recursive: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self { recursive: true }
    }
}

/// 导出参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct ExportConfig {
    /// 默认导出插件 id
    pub default_exporter: Option<String>,
    /// 优先使用的 PDF 引擎
    pub pdf_engine: Option<String>,
    /// pandoc 可执行文件路径，空表示从 PATH 查找
    pub pandoc_path: Option<String>,
    /// 默认导出文件夹；None/空白 → 数据目录/exports
    pub default_dir: Option<String>,
}

/// 界面与窗口行为
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// 是否启用系统托盘。默认关闭：关闭时不注册托盘，也不允许关闭/最小化到托盘。
    pub tray_enabled: bool,
    /// 关闭窗口时最小化到托盘（true）还是真正退出（false）
    /// 仅在 `tray_enabled` 为 true 时生效。
    pub close_to_tray: bool,
    /// 点击窗口最小化按钮时隐藏到托盘（仅在 `tray_enabled` 为 true 时生效）
    pub minimize_to_tray: bool,
    /// 开机自动启动并最小化到托盘（仅在 `tray_enabled` 为 true 时生效）
    pub autostart: bool,
}

/// 全局快捷键（PRD §3.13）
///
/// 窗口失焦时也要能起停录音 / 开关口令监听 / 打静默标记，所以注册的是
/// **系统级**热键，不是网页内的 keydown。语法采用 `global-hotkey` 的字符串
/// 格式（如 `CommandOrControl+Shift+R`），大小写不敏感；空串表示不绑定。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutsConfig {
    /// 总开关。Wayland / 无辅助功能权限的 macOS 上注册必然失败，用户可在此关掉
    pub enabled: bool,
    /// 开始 / 停止录音
    pub toggle_record: String,
    /// 开关口令监听
    pub toggle_kws: String,
    /// 在当前录音中插入 5 秒静默标记
    pub mark_silence: String,
}

impl Default for ShortcutsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            // 用 CommandOrControl 而不是 Ctrl：macOS 上自动映射为 ⌘，
            // 与系统习惯一致，也避免写死平台判断。
            toggle_record: "CommandOrControl+Shift+R".into(),
            toggle_kws: "CommandOrControl+Shift+K".into(),
            mark_silence: "CommandOrControl+Shift+S".into(),
        }
    }
}

/// 向量知识库的 embedding 来源
///
/// **只有这两种，且必须显式选择**：远端 API 与本地插件产出的向量空间不同，
/// 混用会让检索静默出错，所以不做「远端失败回落本地」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KbProvider {
    /// `plugins/embedding/<id>/` 下的 llama.cpp 插件（0.47.0 起新装默认）
    #[default]
    Local,
    /// OpenAI 兼容 `/v1/embeddings`
    Remote,
}

/// 向量知识库参数
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct KbConfig {
    /// 是否启用向量知识库
    pub enabled: bool,
    /// embedding 来源：远端 / 本地插件
    ///
    /// 新装默认 `Local`；旧配置文件缺少此字段时由 `migrate` 按旧默认 `Remote`
    /// 显式写回，已保存的 provider 永远不会被改写。
    pub provider: KbProvider,
    /// 本地插件 id；`None` / 空表示自动选第一个可用插件
    pub local_plugin_id: Option<String>,
    /// embedding 服务地址（OpenAI 兼容 `/v1/embeddings`）
    pub base_url: String,
    /// embedding 模型
    pub model: String,
    /// 密钥在密钥链中的引用标识
    pub api_key_ref: String,
    /// 向量维度（仅远端模式使用；本地模式由插件 manifest 决定）
    pub dimension: usize,
    /// 超时（秒）
    pub timeout_secs: u64,
    /// 检索返回的块数
    pub top_k: usize,
}

impl Default for KbConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: KbProvider::Local,
            local_plugin_id: None,
            base_url: "https://api.openai.com".into(),
            model: "text-embedding-3-small".into(),
            api_key_ref: "kb.default".into(),
            dimension: 1536,
            timeout_secs: 120,
            top_k: 8,
        }
    }
}

/// 回收站配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecycleConfig {
    /// 应用回收站保留天数（7 / 30 / 90 三档预设）；到期后交给系统回收站
    pub retention_days: u64,
}

impl Default for RecycleConfig {
    fn default() -> Self {
        Self { retention_days: 30 }
    }
}

/// 应用总配置
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 配置格式版本（迁移用，见 [`CONFIG_VERSION`]）
    pub config_version: u32,
    pub language: Language,
    pub theme: Theme,
    pub ui: UiConfig,
    pub shortcuts: ShortcutsConfig,
    pub recording: RecordingConfig,
    pub kws: KwsConfig,
    pub text: TextConfig,
    pub asr: RemoteAsrConfig,
    pub llm: LlmConfig,
    pub kb: KbConfig,
    pub tasks: TasksConfig,
    pub scan: ScanConfig,
    pub export: ExportConfig,
    pub archive: ArchiveConfig,
    pub recycle: RecycleConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            config_version: CONFIG_VERSION,
            language: Language::default(),
            theme: Theme::default(),
            ui: UiConfig::default(),
            shortcuts: ShortcutsConfig::default(),
            recording: RecordingConfig::default(),
            kws: KwsConfig::default(),
            text: TextConfig::default(),
            asr: RemoteAsrConfig::default(),
            llm: LlmConfig::default(),
            kb: KbConfig::default(),
            tasks: TasksConfig::default(),
            scan: ScanConfig::default(),
            export: ExportConfig::default(),
            archive: ArchiveConfig::default(),
            recycle: RecycleConfig::default(),
        }
    }
}

/// 把无法解析的配置文件改名备份，返回给用户看的提示。
///
/// 备份失败时也说明原因 —— 至少让用户知道原文件还在原处，
/// 别急着保存新配置把它覆盖掉。
fn backup_notices(path: &Path) -> Vec<UserNotice> {
    match backup_corrupt(path) {
        Ok(backup) => {
            vec![UserNotice::new("config.backedUp").param("path", backup.display().to_string())]
        }
        Err(e) => vec![UserNotice::new("config.backupFailed").param("error", e)],
    }
}

/// 把损坏的配置文件改名为 `config.json.corrupt-<时间戳>`。
fn backup_corrupt(path: &Path) -> Result<std::path::PathBuf, String> {
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S_%3f");
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| std::ffi::OsString::from("config.json"));
    name.push(format!(".corrupt-{stamp}"));
    let backup = path.with_file_name(name);
    std::fs::rename(path, &backup).map_err(|e| e.to_string())?;
    Ok(backup)
}

impl AppConfig {
    /// 从 JSON 文件读取配置；文件不存在或损坏时返回默认配置。
    ///
    /// **损坏不致命，但必须留证据**：解析失败时把原文件改名备份，
    /// 警告里给出备份路径。旧实现只回落默认值，用户随手改一个开关落盘，
    /// 原来的 Base URL / 模型 / 唤醒词就永久没了。
    pub fn load(path: &Path) -> (Self, Vec<UserNotice>) {
        if !path.exists() {
            return (Self::default(), Vec::new());
        }
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => {
                // 非 UTF-8（GBK / 编码混存）走这里：先备份再回落，
                // 否则用户下次保存会把原配置永久覆盖掉。
                let mut notices =
                    vec![UserNotice::new("config.readFailed").param("error", e.to_string())];
                notices.extend(backup_notices(path));
                return (Self::default(), notices);
            }
        };
        // Windows 记事本会在 UTF-8 前加 BOM；serde_json 不认它。
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        match serde_json::from_str::<AppConfig>(text) {
            Ok(mut cfg) => {
                // 容器级 `#[serde(default)]` 是用 `AppConfig::default()` 补缺失字段的，
                // 会把「文件里没有 config_version」悄悄补成当前版本 —— 迁移永远不触发。
                // 所以版本号单独从原始 JSON 里读：没有就是 0（迁移前的旧配置）。
                let raw_json = serde_json::from_str::<serde_json::Value>(text).ok();
                cfg.config_version = raw_json
                    .as_ref()
                    .and_then(|v| v.get("config_version").and_then(|n| n.as_u64()))
                    .unwrap_or(0) as u32;
                // 记录是否显式写过 kb.provider：缺字段的旧配置必须沿用旧默认 Remote，
                // 不能因为 KbProvider 的 Default 改成 Local 就把存量远端向量空间翻掉。
                let had_kb_provider = raw_json
                    .as_ref()
                    .and_then(|v| v.get("kb"))
                    .and_then(|kb| kb.get("provider"))
                    .is_some();
                let warn = Self::migrate(&mut cfg, path, had_kb_provider);
                // 迁移之后再收敛：旧文件里可能留着空串 / 越界数值
                cfg.normalize();
                (cfg, warn.into_iter().collect())
            }
            Err(e) => {
                let mut notices =
                    vec![UserNotice::new("config.parseFailed").param("error", e.to_string())];
                notices.extend(backup_notices(path));
                (Self::default(), notices)
            }
        }
    }

    /// 按 `config_version` 逐级迁移，返回需要提示给用户的说明。
    ///
    /// **只有真的改了东西才提示**：老配置里两个自动化本来就关着的用户
    /// 不该看到「已升级」的横幅。
    fn migrate(cfg: &mut AppConfig, path: &Path, had_kb_provider: bool) -> Option<UserNotice> {
        if cfg.config_version >= CONFIG_VERSION {
            return None;
        }

        let mut changed = false;
        // v1 → v2：两个自动化默认关闭。
        // 旧版本默认「自动转写 + 自动整理」全开，升级后若原样保留，
        // 用户仍会在录音入库时被自动排队 —— 与新语义相反。
        if cfg.tasks.auto_asr {
            cfg.tasks.auto_asr = false;
            changed = true;
        }
        if cfg.tasks.auto_llm {
            cfg.tasks.auto_llm = false;
            changed = true;
        }
        // v2 → v3：KbProvider 默认改为 Local。旧配置缺 provider 的按旧默认 Remote
        // 写回；这是保持原有行为，不算需要提示用户的改动。
        if cfg.config_version < 3 && !had_kb_provider {
            cfg.kb.provider = KbProvider::Remote;
        }
        // v3 → v4：托盘改为总开关且默认关闭。旧配置没有 tray_enabled 时按关闭处理，
        // 依赖托盘的开关一并收敛，避免出现「没托盘却关闭/最小化到托盘」的死路。
        if cfg.config_version < 4 && !cfg.ui.tray_enabled {
            cfg.ui.close_to_tray = false;
            cfg.ui.minimize_to_tray = false;
            cfg.ui.autostart = false;
        }

        cfg.config_version = CONFIG_VERSION;
        // 立刻写回：不写回的话每次启动都会重新迁移一遍。
        // 写失败不影响启动 —— 内存里的配置已经是对的。
        let _ = cfg.save(path);

        changed.then(|| UserNotice::new("config.migrated"))
    }

    /// 写入 JSON 文件（原子替换，避免写入中断导致文件损坏）。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建配置目录失败: {e}"))?;
        }
        let text =
            serde_json::to_string_pretty(self).map_err(|e| format!("序列化配置失败: {e}"))?;

        // 原子写：先写临时文件、**落盘**再替换。
        //
        // 不 `sync_all` 时掉电可能留下 0 字节或半写 JSON，下次启动回落默认
        // 配置 —— 用户的自定义 Base URL / 模型 / 唤醒词就全没了。
        let tmp = path.with_extension("json.tmp");
        {
            use std::io::Write;
            let mut f =
                std::fs::File::create(&tmp).map_err(|e| format!("写入配置文件失败: {e}"))?;
            f.write_all(text.as_bytes())
                .map_err(|e| format!("写入配置文件失败: {e}"))?;
            f.sync_all().map_err(|e| format!("配置文件落盘失败: {e}"))?;
        }
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("替换配置文件失败: {e}")
        })?;
        Ok(())
    }

    /// 统一「空串 / 空白串 / 越界数值」的语义。
    ///
    /// 手工编辑 JSON、旧版本配置、前端清空输入框都可能留下这些值。
    /// 不收敛的话会在很远的地方炸：空 `api_key_ref` 查不到密钥、`chunk_max_mib = 0`
    /// 让分片永远失败、空的唤醒词在列表里占一行且阈值错位。
    pub fn normalize(&mut self) {
        fn opt(v: &mut Option<String>) {
            let trimmed = v.as_deref().map(str::trim).unwrap_or("");
            *v = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        fn non_empty(v: &mut String, fallback: &str) {
            let trimmed = v.trim();
            *v = if trimmed.is_empty() {
                fallback.to_string()
            } else {
                trimmed.to_string()
            };
        }

        // 录音
        non_empty(&mut self.recording.mode, "click");
        opt(&mut self.recording.input_device);
        if !self.recording.silence_threshold.is_finite() || self.recording.silence_threshold < 0.0 {
            self.recording.silence_threshold = 0.001;
        }

        // 口令：唤醒词与阈值必须等长，空词直接丢弃
        let defaults = KwsConfig::default();
        let mut words = Vec::with_capacity(self.kws.wake_words.len());
        let mut thresholds = Vec::with_capacity(self.kws.thresholds.len());
        for (i, w) in self.kws.wake_words.iter().enumerate() {
            let name = w.trim();
            if name.is_empty() {
                continue;
            }
            let t = self.kws.thresholds.get(i).copied().unwrap_or(0.25);
            words.push(name.to_string());
            thresholds.push(if t.is_finite() {
                t.clamp(0.0, 1.0)
            } else {
                0.25
            });
        }
        self.kws.wake_words = words;
        self.kws.thresholds = thresholds;
        if self.kws.command_window_ms < 500 {
            self.kws.command_window_ms = defaults.command_window_ms;
        }

        // ASR / LLM / 知识库：必填的引用标识与默认地址不能是空串
        opt(&mut self.asr.local_plugin_id);
        opt(&mut self.asr.language);
        non_empty(&mut self.asr.base_url, "https://api.openai.com");
        non_empty(&mut self.asr.model, "whisper-1");
        non_empty(&mut self.asr.api_key_ref, "asr.default");
        if self.asr.timeout_secs == 0 {
            self.asr.timeout_secs = 600;
        }

        non_empty(&mut self.llm.base_url, "https://api.openai.com");
        non_empty(&mut self.llm.model, "gpt-4o-mini");
        non_empty(&mut self.llm.api_key_ref, "llm.default");
        if self.llm.timeout_secs == 0 {
            self.llm.timeout_secs = 300;
        }
        if !self.llm.temperature.is_finite() {
            self.llm.temperature = 0.3;
        }
        self.llm.temperature = self.llm.temperature.clamp(0.0, 2.0);
        if self.llm.max_tokens == 0 {
            self.llm.max_tokens = 4096;
        }
        if self.llm.map_threshold_tokens == 0 {
            self.llm.map_threshold_tokens = 24_000;
        }

        opt(&mut self.kb.local_plugin_id);
        non_empty(&mut self.kb.base_url, "https://api.openai.com");
        non_empty(&mut self.kb.model, "text-embedding-3-small");
        non_empty(&mut self.kb.api_key_ref, "kb.default");
        if self.kb.dimension == 0 {
            self.kb.dimension = 1536;
        }
        if self.kb.timeout_secs == 0 {
            self.kb.timeout_secs = 120;
        }
        if self.kb.top_k == 0 {
            self.kb.top_k = 8;
        }

        // 任务：并发为 0 会让队列永久堵死
        let task_defaults = TasksConfig::default();
        if self.tasks.concurrency == 0 {
            self.tasks.concurrency = task_defaults.concurrency;
        }
        if self.tasks.max_retry < 0 {
            self.tasks.max_retry = 0;
        }
        if self.tasks.retry_interval_secs == 0 {
            self.tasks.retry_interval_secs = task_defaults.retry_interval_secs;
        }
        if self.tasks.chunk_max_mib == 0 {
            self.tasks.chunk_max_mib = task_defaults.chunk_max_mib;
        }
        if !matches!(self.recycle.retention_days, 7 | 30 | 90) {
            self.recycle.retention_days = RecycleConfig::default().retention_days;
        }
        if self.tasks.task_timeout_secs == 0 {
            self.tasks.task_timeout_secs = task_defaults.task_timeout_secs;
        }

        // 导出：空串表示「从 PATH 找」而不是一个叫 "" 的路径
        opt(&mut self.export.default_exporter);
        opt(&mut self.export.pdf_engine);
        opt(&mut self.export.pandoc_path);
        opt(&mut self.export.default_dir);

        // 快捷键：空串是合法含义（不绑定），但首尾空白没有意义
        self.shortcuts.toggle_record = self.shortcuts.toggle_record.trim().to_string();
        self.shortcuts.toggle_kws = self.shortcuts.toggle_kws.trim().to_string();
        self.shortcuts.mark_silence = self.shortcuts.mark_silence.trim().to_string();

        // 托盘总开关关闭时，依赖托盘的选项必须一致地关闭。
        // 这样无论旧配置、手改 JSON 还是前端漏传字段，都不会出现无法从托盘找回窗口的状态。
        if !self.ui.tray_enabled {
            self.ui.close_to_tray = false;
            self.ui.minimize_to_tray = false;
            self.ui.autostart = false;
        }
    }

    /// 校验配置的合法性，返回警告列表（不阻止保存）。
    pub fn validate(&self) -> Vec<UserNotice> {
        let mut warns = Vec::new();
        if self.tasks.concurrency == 0 {
            warns.push(UserNotice::new("config.concurrencyZero"));
        }
        if self.tasks.chunk_max_mib == 0 {
            warns.push(UserNotice::new("config.chunkMaxZero"));
        }
        if self.asr.base_url.trim().is_empty() {
            warns.push(UserNotice::new("config.asrBaseUrlEmpty"));
        }
        if self.llm.base_url.trim().is_empty() {
            warns.push(UserNotice::new("config.llmBaseUrlEmpty"));
        }
        if self.kws.wake_words.is_empty() && self.kws.enabled {
            warns.push(UserNotice::new("config.kwsNoWakeWords"));
        }
        if self.kws.thresholds.len() != self.kws.wake_words.len() {
            warns.push(UserNotice::new("config.kwsThresholdMismatch"));
        }
        warns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_collapses_blank_values_and_fixes_bounds() {
        let mut cfg = AppConfig::default();
        cfg.asr.base_url = "   ".into();
        cfg.asr.api_key_ref = "".into();
        cfg.llm.model = "  ".into();
        cfg.kb.top_k = 0;
        cfg.recording.input_device = Some("  ".into());
        cfg.export.pandoc_path = Some("   ".into());
        cfg.tasks.concurrency = 0;
        cfg.tasks.chunk_max_mib = 0;
        cfg.kws.wake_words = vec![" 声屉 ".into(), "   ".into()];
        cfg.kws.thresholds = vec![0.9];
        cfg.shortcuts.toggle_record = "  CommandOrControl+Shift+R  ".into();

        cfg.normalize();

        assert_eq!(cfg.asr.base_url, "https://api.openai.com");
        assert_eq!(cfg.asr.api_key_ref, "asr.default");
        assert_eq!(cfg.llm.model, "gpt-4o-mini");
        assert_eq!(cfg.kb.top_k, 8);
        assert_eq!(cfg.recording.input_device, None);
        assert_eq!(cfg.export.pandoc_path, None);
        assert_eq!(cfg.tasks.concurrency, 2);
        assert_eq!(cfg.tasks.chunk_max_mib, 18);
        assert_eq!(cfg.kws.wake_words, vec!["声屉"]);
        assert_eq!(
            cfg.kws.thresholds,
            vec![0.9],
            "阈值必须跟着非空唤醒词一起收敛，不能错位"
        );
        assert_eq!(cfg.shortcuts.toggle_record, "CommandOrControl+Shift+R");
        // 归一化后的配置必须仍能通过校验
        assert!(
            cfg.validate().is_empty(),
            "归一化后不应再有告警: {:?}",
            cfg.validate()
        );
    }

    #[test]
    fn default_config_is_valid() {
        let cfg = AppConfig::default();
        assert!(cfg.validate().is_empty(), "默认配置不应有警告");
    }

    #[test]
    fn roundtrip_survives_save_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut cfg = AppConfig::default();
        cfg.language = Language::En;
        cfg.theme = Theme::Dark;
        cfg.tasks.concurrency = 5;
        cfg.asr.model = "custom-model".into();
        cfg.save(&path).unwrap();

        let (loaded, warn) = AppConfig::load(&path);
        assert!(warn.is_empty());
        assert_eq!(loaded.language, Language::En);
        assert_eq!(loaded.theme, Theme::Dark);
        assert_eq!(loaded.tasks.concurrency, 5);
        assert_eq!(loaded.asr.model, "custom-model");
    }

    #[test]
    fn corrupt_config_is_backed_up_and_defaults_are_used() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        // 手工编辑留下一处语法错误
        std::fs::write(&path, "{ \"language\": \"zh\", ").unwrap();

        let (cfg, warn) = AppConfig::load(&path);
        assert_eq!(cfg.language, AppConfig::default().language);
        let codes: Vec<&str> = warn.iter().map(|w| w.code.as_str()).collect();
        assert_eq!(
            codes,
            ["config.parseFailed", "config.backedUp"],
            "损坏配置要提示解析失败，并给出备份路径"
        );
        assert!(!path.exists(), "坏文件必须被移走，避免下次保存覆盖");

        let backups: Vec<String> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(".corrupt-"))
            .collect();
        assert_eq!(backups.len(), 1, "应恰好留下一个备份: {backups:?}");
    }

    #[test]
    fn config_with_utf8_bom_loads_without_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut cfg = AppConfig::default();
        cfg.tasks.concurrency = 4;
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(serde_json::to_string_pretty(&cfg).unwrap().as_bytes());
        std::fs::write(&path, bytes).unwrap();

        let (loaded, warn) = AppConfig::load(&path);
        assert!(warn.is_empty(), "BOM 不应触发损坏警告: {warn:?}");
        assert_eq!(loaded.tasks.concurrency, 4);
        assert!(path.exists(), "能正常解析的 BOM 文件不该被移走");
    }

    #[test]
    fn default_archive_strategy_is_none() {
        // 默认不自动归档：升级后不能静默复制历史音频，否则磁盘会翻倍
        assert_eq!(AppConfig::default().archive.strategy, ArchiveStrategy::None);

        // 老配置文件没有 archive 段，也必须落到默认值
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, br#"{"language":"zh"}"#).unwrap();
        let (loaded, warn) = AppConfig::load(&path);
        assert!(warn.is_empty());
        assert_eq!(loaded.archive.strategy, ArchiveStrategy::None);
    }

    #[test]
    fn all_ui_languages_roundtrip() {
        // 所有界面语言都要能存进配置文件再读回来 —— 少了任何一个，
        // 用户选了那个语言就会回退到默认值（且不会报错，很难察觉）。
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        for (lang, code) in [
            (Language::Zh, "zh"),
            (Language::En, "en"),
            (Language::Ja, "ja"),
            (Language::Ko, "ko"),
            (Language::Es, "es"),
            (Language::Fr, "fr"),
            (Language::De, "de"),
            (Language::Ru, "ru"),
            (Language::Pt, "pt"),
            (Language::System, "zh"), // System 解析结果取决于本机，至少要是合法代码
        ] {
            let mut cfg = AppConfig::default();
            cfg.language = lang;
            cfg.save(&path).unwrap();

            let (loaded, warn) = AppConfig::load(&path);
            assert!(warn.is_empty(), "{code} 应无警告");
            assert_eq!(loaded.language, lang, "{code} 往返失败");
            if lang == Language::System {
                // 跟随系统的解析结果取决于本机 locale，只要求落在支持的语言之一
                assert!(matches!(
                    loaded.language.resolved(),
                    Language::Zh
                        | Language::En
                        | Language::Ja
                        | Language::Ko
                        | Language::Es
                        | Language::Fr
                        | Language::De
                        | Language::Ru
                        | Language::Pt
                ));
                assert_eq!(loaded.language.code(), loaded.language.resolved().code());
            } else {
                assert_eq!(loaded.language.code(), code);
            }
        }
    }

    #[test]
    fn system_language_tags_map_to_supported_locales() {
        assert_eq!(language_from_tag("zh-CN"), Language::Zh);
        assert_eq!(language_from_tag("en_US"), Language::En);
        assert_eq!(language_from_tag("ja-JP"), Language::Ja);
        assert_eq!(language_from_tag("ko-KR"), Language::Ko);
        assert_eq!(language_from_tag("es-ES"), Language::Es);
        assert_eq!(language_from_tag("fr-CA"), Language::Fr);
        assert_eq!(language_from_tag("de-DE"), Language::De);
        assert_eq!(language_from_tag("ru-RU"), Language::Ru);
        assert_eq!(language_from_tag("pt-BR"), Language::Pt);
        assert_eq!(language_from_tag("vi-VN"), Language::Zh);
        assert_eq!(language_from_tag(""), Language::Zh);
    }

    #[test]
    fn legacy_config_turns_both_automations_off() {
        // 旧配置：没有 config_version（默认 0），两个自动化都开着
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(
            &path,
            br#"{"language":"zh","tasks":{"auto_asr":true,"auto_llm":true},
                 "scan":{"recursive":true}}"#,
        )
        .unwrap();

        let (cfg, warn) = AppConfig::load(&path);
        assert!(!cfg.tasks.auto_asr, "旧配置升级后应关闭自动转写");
        assert!(!cfg.tasks.auto_llm, "旧配置升级后应关闭自动整理");
        assert_eq!(cfg.config_version, CONFIG_VERSION);
        assert!(!warn.is_empty(), "升级应给出提示");

        // 迁移当场写回：版本号落到文件里，重启不会再迁移一次
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(
            after.contains(&format!("\"config_version\": {CONFIG_VERSION}")),
            "迁移应立刻写回版本号，实际内容：{after}"
        );
        let (again, warn2) = AppConfig::load(&path);
        assert!(warn2.is_empty(), "迁移只发生一次");
        assert!(!again.tasks.auto_asr);
        assert!(!again.tasks.auto_llm);
    }

    #[test]
    fn legacy_config_already_off_does_not_warn() {
        // 老文件（无版本号）但两个自动化本来就关着：迁移要写版本号，但不必吓人
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, br#"{"language":"en"}"#).unwrap();

        let (_cfg, warn) = AppConfig::load(&path);
        assert!(warn.is_empty(), "没有实际改动就不该提示，实际：{warn:?}");
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("\"config_version\""));
    }

    #[test]
    fn missing_file_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let (cfg, warn) = AppConfig::load(&dir.path().join("nope.json"));
        assert!(warn.is_empty());
        // 全新安装跟随系统语言，简体中文作为回退
        assert_eq!(cfg.language, Language::System);
        assert_eq!(cfg.config_version, CONFIG_VERSION);
        assert_eq!(
            cfg.kb.provider,
            KbProvider::Local,
            "新装默认使用本地向量插件"
        );
        assert!(cfg.text.chinese_simplified);
        assert!(!cfg.ui.tray_enabled, "托盘总开关默认关闭");
        assert!(!cfg.ui.close_to_tray);
        assert!(!cfg.ui.minimize_to_tray);
        assert!(!cfg.ui.autostart);
    }

    #[test]
    fn legacy_kb_without_provider_keeps_remote_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(
            &path,
            br#"{"config_version":2,"kb":{"enabled":true,"model":"legacy-embedding"}}"#,
        )
        .unwrap();

        let (cfg, _warn) = AppConfig::load(&path);
        assert_eq!(cfg.kb.provider, KbProvider::Remote);
        assert!(cfg.kb.enabled);
        assert_eq!(cfg.kb.model, "legacy-embedding");
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains("\"provider\": \"remote\""),
            "旧配置应写回旧默认：{saved}"
        );
        let (again, _) = AppConfig::load(&path);
        assert_eq!(again.kb.provider, KbProvider::Remote);
    }

    #[test]
    fn saved_kb_provider_is_never_flipped_by_migration() {
        for (provider, expected) in [("remote", KbProvider::Remote), ("local", KbProvider::Local)] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("config.json");
            std::fs::write(
                &path,
                format!(r#"{{"config_version":2,"kb":{{"provider":"{provider}"}}}}"#),
            )
            .unwrap();

            let (cfg, _warn) = AppConfig::load(&path);
            assert_eq!(cfg.kb.provider, expected);
            assert_eq!(cfg.config_version, CONFIG_VERSION);
        }
    }

    #[test]
    fn corrupt_file_returns_default_with_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, b"{ this is not json").unwrap();
        let (cfg, warn) = AppConfig::load(&path);
        assert!(!warn.is_empty(), "损坏配置应给出警告");
        assert_eq!(cfg.language, Language::System);
    }

    #[test]
    fn partial_config_fills_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, br#"{"language":"en"}"#).unwrap();
        let (cfg, warn) = AppConfig::load(&path);
        assert!(warn.is_empty());
        assert_eq!(cfg.language, Language::En);
        // 未提供的字段应有默认值
        assert_eq!(cfg.tasks.concurrency, 2);
        assert_eq!(cfg.recording.sample_rate, 16_000);
        assert!(!cfg.tasks.auto_asr);
        assert!(!cfg.tasks.auto_llm);
    }

    #[test]
    fn system_language_roundtrips_as_tag() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let cfg = AppConfig::default();
        cfg.save(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"language\": \"system\""), "实际：{text}");
        let (loaded, warn) = AppConfig::load(&path);
        assert!(warn.is_empty());
        assert_eq!(loaded.language, Language::System);
    }

    #[test]
    fn validate_flags_bad_values() {
        let mut cfg = AppConfig::default();
        cfg.tasks.concurrency = 0;
        cfg.asr.base_url = String::new();
        let warns = cfg.validate();
        assert!(warns.len() >= 2);
    }

    #[test]
    fn config_contains_no_secret_fields() {
        // 配置里只能有 api_key_ref（引用标识），不能有明文 key 字段
        let json = serde_json::to_string(&AppConfig::default()).unwrap();
        assert!(!json.contains("api_key\""));
        assert!(json.contains("api_key_ref"));
    }

    #[test]
    fn tray_master_switch_clears_dependent_options_when_off() {
        let mut cfg = AppConfig::default();
        cfg.ui.tray_enabled = false;
        cfg.ui.close_to_tray = true;
        cfg.ui.minimize_to_tray = true;
        cfg.ui.autostart = true;
        cfg.normalize();
        assert!(!cfg.ui.close_to_tray);
        assert!(!cfg.ui.minimize_to_tray);
        assert!(!cfg.ui.autostart);

        cfg.ui.tray_enabled = true;
        cfg.ui.close_to_tray = true;
        cfg.ui.minimize_to_tray = true;
        cfg.ui.autostart = true;
        cfg.normalize();
        assert!(cfg.ui.close_to_tray);
        assert!(cfg.ui.minimize_to_tray);
        assert!(cfg.ui.autostart);
    }

    #[test]
    fn legacy_tray_config_defaults_to_off_and_clears_dependents() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(
            &path,
            br#"{"config_version":3,"ui":{"close_to_tray":true,"start_minimized":true}}"#,
        )
        .unwrap();

        let (cfg, warn) = AppConfig::load(&path);
        assert!(!cfg.ui.tray_enabled, "旧配置升级后托盘总开关默认关闭");
        assert!(!cfg.ui.close_to_tray, "没有托盘时关闭到托盘必须关闭");
        assert!(!cfg.ui.minimize_to_tray);
        assert!(!cfg.ui.autostart);
        assert!(warn.is_empty(), "托盘联动收敛不应复用自动转写迁移提示");
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("\"tray_enabled\": false"));
        assert!(!saved.contains("start_minimized"));
    }
}
