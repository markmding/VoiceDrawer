//! VoiceDrawer · 声屉 —— 本地 OCR 插件（PaddleOCR-json，独立子进程）
//!
//! 插件目录（PRD §5.12）：
//! ```text
//! plugins/ocr/paddle-json/
//! ├── manifest.json
//! ├── PaddleOCR-json.exe        （plus 包；system 包由 PATH 提供）
//! └── models/                   （配置、字典与模型）
//! ```
//!
//! 宿主只负责发现、参数编排、超时与 JSON 解析。每次调用启动一个独立子进程，
//! 全部参数走 argv 数组、绝不经 shell；输入图复制到 ASCII 临时路径后经
//! `-image_path=` 传入，绝不把图片内容放进命令行。首版只支持 Windows x64。

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::process::Command;
use tokio::sync::Semaphore;

use crate::plugins::{PluginKind, RuntimeMode, entry_exists};

/// 单次识别上限（秒）。引擎每次都会重新加载模型，大图可能比识别本身更慢。
pub const OCR_TIMEOUT: Duration = Duration::from_secs(120);
/// 单张待识别图片的大小上限（字节）。
pub const OCR_MAX_IMAGE_BYTES: u64 = 64 * 1024 * 1024;

/// PaddleOCR-json 每次识别都会新起进程并加载模型（默认 4 线程、1 GiB 内存），
/// 同一时刻只允许一个识别任务运行，其余异步排队，避免并发启动多个重进程。
static OCR_CONCURRENCY: Semaphore = Semaphore::const_new(1);

/// PaddleOCR-json 的插件类型标识。
pub const PLUGIN_TYPE: &str = "paddleocr-json";

/// 列表展示用信息（与前端 `OcrPluginInfo` 契约一致）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrPluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub plugin_type: String,
    pub platform: String,
    pub capabilities: Vec<String>,
    pub entry_path: String,
    pub entry_exists: bool,
    /// 运行时来源：`system` 默认最小包 / `bundled` plus 集成包。
    pub runtime_mode: String,
    /// 来源：`bundled` 程序目录 / `user` 数据目录。
    pub source: String,
    /// 已解析出的语言 key（稳定排序，供前端下拉框）。
    pub languages: Vec<String>,
    /// 语言配置及其引用的模型文件都齐全、实际可用于识别的语言 key。
    pub available_languages: Vec<String>,
    pub default_language: String,
    pub cls: bool,
    pub limit_side_len: u32,
    /// 是否至少有一个可用语言（配置 + 引用的模型文件 + 字典齐全）。
    pub model_exists: bool,
    pub error: Option<String>,
}

/// 单个文字行。`bbox` 保留引擎返回的顺序与点数（通常 4 点）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OcrLine {
    pub text: String,
    #[serde(rename = "box")]
    pub bbox: Vec<[f64; 2]>,
    pub score: f64,
    #[serde(default)]
    pub cls_label: Option<String>,
    #[serde(default)]
    pub cls_score: Option<f64>,
}

/// 一次单图识别结果（不回写任何用户数据）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OcrResult {
    /// 各行文字按 `\n` 连接（保留引擎返回顺序）。
    pub text: String,
    pub lines: Vec<OcrLine>,
    pub plugin_id: String,
    /// 归一后的语言 key（`chinese` / `en` / `japan` …）。
    pub language: String,
    pub elapsed_ms: u64,
}

/// manifest 里的可选默认参数。
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
struct OcrArgs {
    language: String,
    threads: u32,
    cls: bool,
    limit_side_len: u32,
}

impl Default for OcrArgs {
    fn default() -> Self {
        Self {
            language: "chinese".to_string(),
            threads: 4,
            cls: false,
            limit_side_len: 960,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct OcrPluginManifest {
    id: String,
    name: String,
    version: String,
    #[serde(rename = "type")]
    plugin_type: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    runtime_mode: RuntimeMode,
    entry: String,
    #[serde(default)]
    capabilities: Vec<String>,
    #[serde(default)]
    languages: HashMap<String, String>,
    #[serde(default)]
    args: OcrArgs,
}

/// 已解析并经过沙箱校验的语言配置。
#[derive(Debug, Clone)]
struct OcrLanguage {
    /// 传给 `-config_path=` 的清单相对路径（纯 ASCII 相对路径）。
    relative: String,
    path: PathBuf,
}

/// 已加载的 OCR 插件（manifest 与解析后的路径）。
#[derive(Debug, Clone)]
pub struct OcrPlugin {
    manifest: OcrPluginManifest,
    dir: PathBuf,
    entry_path: PathBuf,
    languages: HashMap<String, OcrLanguage>,
}

/// 常见的语言别名归一到上游配置 key；未知值原样返回，由调用方报可用列表。
pub fn canonical_language(language: &str) -> String {
    let lang = language.trim().to_ascii_lowercase();
    match lang.as_str() {
        "zh" | "zh-cn" | "zh-hans" | "zh-sg" | "chinese" | "chs" | "ch" => "chinese".to_string(),
        "zh-tw" | "zh-hant" | "zh-hk" | "chinese_cht" | "cht" => "chinese_cht".to_string(),
        "en" | "en-us" | "en-gb" | "english" => "en".to_string(),
        "ja" | "ja-jp" | "japanese" => "japan".to_string(),
        "ko" | "ko-kr" | "korean" => "korean".to_string(),
        "ru" | "ru-ru" | "russian" | "cyrillic" => "cyrillic".to_string(),
        _ => lang,
    }
}

fn read_manifest_text(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 加载单个 OCR 插件目录：清单校验 + 入口解析 + 语言配置路径沙箱校验。
pub fn load_plugin(dir: &Path) -> Result<OcrPlugin, String> {
    let raw = read_manifest_text(&dir.join("manifest.json"))
        .map_err(|e| format!("读取 OCR 插件清单失败：{e}"))?;
    let manifest: OcrPluginManifest =
        serde_json::from_str(&raw).map_err(|e| format!("OCR 插件清单解析失败：{e}"))?;

    if manifest.plugin_type != PLUGIN_TYPE {
        return Err(format!("不支持的 OCR 插件类型：{}", manifest.plugin_type));
    }
    if manifest.id.trim().is_empty() {
        return Err("manifest.id 不能为空".to_string());
    }
    if !(1..=64).contains(&manifest.args.threads) {
        return Err(format!(
            "manifest.args.threads 必须在 1..=64 范围内（当前 {}）",
            manifest.args.threads
        ));
    }
    if !(64..=8192).contains(&manifest.args.limit_side_len) {
        return Err(format!(
            "manifest.args.limit_side_len 必须在 64..=8192 范围内（当前 {}）",
            manifest.args.limit_side_len
        ));
    }

    let entry_path = crate::plugins::resolve_entry(dir, &manifest.entry, manifest.runtime_mode)?;
    let mut languages: HashMap<String, OcrLanguage> = HashMap::new();
    for (key, rel) in &manifest.languages {
        let path = crate::plugin::resolve_within(dir, rel)
            .map_err(|e| format!("OCR 语言配置路径非法（{key}）：{e}"))?;
        languages.insert(
            canonical_language(key),
            OcrLanguage {
                relative: rel.clone(),
                path,
            },
        );
    }
    if languages.is_empty() {
        return Err("manifest.languages 未声明任何语言配置".to_string());
    }
    let default_language = canonical_language(&manifest.args.language);
    if !languages.contains_key(&default_language) {
        return Err(format!(
            "manifest.args.language = {} 未在 manifest.languages 中声明",
            manifest.args.language
        ));
    }

    Ok(OcrPlugin {
        manifest,
        dir: dir.to_path_buf(),
        entry_path,
        languages,
    })
}

impl OcrPlugin {
    pub fn plugin_type(&self) -> &str {
        &self.manifest.plugin_type
    }

    pub fn is_compatible(&self) -> bool {
        crate::asr::platform_matches(&self.manifest.platform)
            && crate::asr::arch_matches(&self.manifest.arch)
    }

    /// 检查单个语言：配置文件、配置里引用的模型目录与字典。
    ///
    /// PaddleOCR-json 的配置把 `det_model_dir` / `rec_model_dir` 等相对路径写在
    /// 配置文本里。只看配置文件存在会把「只解压了一半」的插件报成可用，直到
    /// 真正识别才失败。这里沿用它要求的标准 Paddle Inference 文件名
    /// `inference.pdmodel` + `inference.pdiparams`；`cls_model_dir` 仅在
    /// manifest 开启方向分类时才是必需的。
    fn language_unready_reasons(&self, language: &OcrLanguage) -> Vec<String> {
        let mut missing = Vec::new();
        if !language.path.is_file() {
            missing.push(format!("语言配置缺失：{}", language.relative));
            return missing;
        }
        let config = match std::fs::read_to_string(&language.path) {
            Ok(text) => text,
            Err(e) => {
                missing.push(format!("语言配置无法读取（{}）：{e}", language.relative));
                return missing;
            }
        };
        let mut has_det = false;
        let mut has_rec = false;
        let mut has_dict = false;
        let mut has_cls = false;
        let file_ready = |path: &Path| {
            std::fs::metadata(path)
                .map(|meta| meta.is_file() && meta.len() > 0)
                .unwrap_or(false)
        };
        for raw in config.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once(char::is_whitespace) else {
                continue;
            };
            let value = value.trim();
            let is_dict = key == "rec_char_dict_path";
            let required = match key {
                "det_model_dir" => {
                    has_det = true;
                    true
                }
                "rec_model_dir" => {
                    has_rec = true;
                    true
                }
                "rec_char_dict_path" => {
                    has_dict = true;
                    true
                }
                "cls_model_dir" => {
                    has_cls = true;
                    self.manifest.args.cls
                }
                _ => false,
            };
            if !required {
                continue;
            }
            let resolved = match crate::plugin::resolve_within(&self.dir, value) {
                Ok(path) => path,
                Err(e) => {
                    missing.push(format!("{key} 路径非法：{e}"));
                    continue;
                }
            };
            let ready = if is_dict {
                file_ready(&resolved)
            } else {
                resolved.is_dir()
                    && file_ready(&resolved.join("inference.pdmodel"))
                    && file_ready(&resolved.join("inference.pdiparams"))
            };
            if !ready {
                missing.push(if is_dict {
                    format!("{key} 指向的字典文件缺失：{value}")
                } else {
                    format!("{key} 指向的模型目录缺失或不完整：{value}")
                });
            }
        }
        if !has_det {
            missing.push("模型配置未声明 det_model_dir".to_string());
        }
        if !has_rec {
            missing.push("模型配置未声明 rec_model_dir".to_string());
        }
        if !has_dict {
            missing.push("模型配置未声明 rec_char_dict_path".to_string());
        }
        if self.manifest.args.cls && !has_cls {
            missing.push("模型配置未声明 cls_model_dir".to_string());
        }
        missing
    }

    /// 配置及引用的模型文件都齐全的语言（稳定排序）。
    pub fn available_languages(&self) -> Vec<String> {
        let mut languages: Vec<String> = self
            .languages
            .iter()
            .filter(|(_, language)| self.language_unready_reasons(language).is_empty())
            .map(|(key, _)| key.clone())
            .collect();
        languages.sort();
        languages
    }

    /// 是否至少有一个可用语言。清单里声明但模型不完整的语言不算可用。
    pub fn model_exists(&self) -> bool {
        !self.available_languages().is_empty()
    }

    pub fn is_usable(&self) -> bool {
        self.is_compatible()
            && entry_exists(&self.entry_path, self.manifest.runtime_mode)
            && self.model_exists()
    }

    pub fn to_info(&self, source: &str) -> OcrPluginInfo {
        let compatible = self.is_compatible();
        let mut languages: Vec<String> = self.languages.keys().cloned().collect();
        languages.sort();
        let available_languages = self.available_languages();
        OcrPluginInfo {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            version: self.manifest.version.clone(),
            plugin_type: self.manifest.plugin_type.clone(),
            platform: self.manifest.platform.clone(),
            capabilities: self.manifest.capabilities.clone(),
            entry_path: self.entry_path.to_string_lossy().to_string(),
            entry_exists: entry_exists(&self.entry_path, self.manifest.runtime_mode),
            runtime_mode: self.manifest.runtime_mode.as_str().to_string(),
            source: source.to_string(),
            languages,
            model_exists: !available_languages.is_empty(),
            available_languages,
            default_language: canonical_language(&self.manifest.args.language),
            cls: self.manifest.args.cls,
            limit_side_len: self.manifest.args.limit_side_len,
            error: (!compatible).then(|| {
                format!(
                    "与当前环境不匹配（platform={} arch={}）",
                    self.manifest.platform, self.manifest.arch
                )
            }),
        }
    }

    /// 可用性失败的明确原因。
    fn unusable_reason(&self) -> String {
        if !self.is_compatible() {
            format!(
                "插件 {} 与当前环境不匹配（platform={} arch={}）",
                self.manifest.id, self.manifest.platform, self.manifest.arch
            )
        } else if !entry_exists(&self.entry_path, self.manifest.runtime_mode) {
            format!(
                "OCR 插件可执行文件缺失（{}）：{}",
                self.manifest.runtime_mode.as_str(),
                self.entry_path.display()
            )
        } else {
            let mut reasons: Vec<String> = self
                .languages
                .iter()
                .filter_map(|(key, language)| {
                    let missing = self.language_unready_reasons(language);
                    (!missing.is_empty()).then(|| format!("{key}：{}", missing.join("；")))
                })
                .collect();
            reasons.sort();
            format!("OCR 模型不完整：{}", reasons.join("；"))
        }
    }

    /// 单图识别：复制到 ASCII 中转路径 → 独立子进程 → 解析 stdout JSON。
    pub async fn recognize(
        &self,
        image_path: &Path,
        language: Option<&str>,
    ) -> Result<OcrResult, String> {
        if !self.is_compatible() {
            return Err(self.unusable_reason());
        }
        if !entry_exists(&self.entry_path, self.manifest.runtime_mode) {
            return Err(self.unusable_reason());
        }
        let requested = language.unwrap_or(&self.manifest.args.language);
        let language_key = canonical_language(requested);
        let selected = self.languages.get(&language_key).ok_or_else(|| {
            let mut available: Vec<&str> = self.languages.keys().map(String::as_str).collect();
            available.sort();
            format!(
                "OCR 插件 {} 不支持的语言：{requested}（可用：{}）",
                self.manifest.id,
                available.join(" / ")
            )
        })?;
        let missing = self.language_unready_reasons(selected);
        if !missing.is_empty() {
            return Err(format!(
                "OCR 语言 {language_key} 模型不完整：{}",
                missing.join("；")
            ));
        }

        // 每次识别都会新起进程加载整套模型：串行执行，后续请求在异步队列等待。
        let _slot = OCR_CONCURRENCY
            .acquire()
            .await
            .map_err(|_| "OCR 识别队列已关闭".to_string())?;
        let started = Instant::now();
        // 元数据检查 + 复制可能落在慢盘/网络盘，移出 Tokio 工作线程。
        let image_for_stage = image_path.to_path_buf();
        let staged = tokio::task::spawn_blocking(move || StagedImage::stage(&image_for_stage))
            .await
            .map_err(|e| format!("OCR 临时图片准备任务失败：{e}"))??;

        // 参数全部走 argv 数组，绝不经 shell；上游 help 与实测均使用单横线 flag。
        let mut image_arg = OsString::from("-image_path=");
        image_arg.push(staged.path());
        let mut config_arg = OsString::from("-config_path=");
        config_arg.push(&selected.relative);

        let mut cmd = Command::new(&self.entry_path);
        crate::proc::silent_tokio(&mut cmd);
        cmd.current_dir(&self.dir)
            .arg(image_arg)
            .arg(config_arg)
            .arg(format!("-cpu_threads={}", self.manifest.args.threads))
            .arg(format!(
                "-limit_side_len={}",
                self.manifest.args.limit_side_len
            ))
            .arg(format!("-cls={}", self.manifest.args.cls))
            .arg(format!("-use_angle_cls={}", self.manifest.args.cls))
            .arg("-enable_mkldnn=true")
            .arg("-use_gpu=false")
            .arg("-ensure_ascii=true")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let outcome = run_with_timeout(cmd, OCR_TIMEOUT).await?;
        if !outcome.status.success() {
            return Err(format!(
                "OCR 插件退出码 {}：{}",
                outcome.status.code().unwrap_or(-1),
                outcome.stderr_tail
            ));
        }
        if outcome.stdout_truncated {
            return Err(format!(
                "OCR 插件输出超过 {} MiB 上限，已拒绝解析",
                crate::plugin::STDOUT_LIMIT_BYTES / (1024 * 1024)
            ));
        }

        let stdout = String::from_utf8_lossy(&outcome.stdout);
        let lines = parse_paddleocr_output(&stdout)?;
        let text = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(OcrResult {
            text,
            lines,
            plugin_id: self.manifest.id.clone(),
            language: language_key,
            elapsed_ms: started.elapsed().as_millis() as u64,
        })
    }
}

/// 扫描两个根目录（程序目录优先），同 id 先命中的胜出；坏清单也会列出来。
pub fn scan_all_plugins() -> Vec<OcrPluginInfo> {
    let mut out: Vec<OcrPluginInfo> = Vec::new();
    for root in crate::plugins::roots(PluginKind::Ocr) {
        for dir in crate::plugins::plugin_dirs(&root.path) {
            match load_plugin(&dir) {
                Ok(plugin) => {
                    if out.iter().any(|p| p.id == plugin.manifest.id) {
                        continue;
                    }
                    out.push(plugin.to_info(root.source.as_str()));
                }
                Err(error) => {
                    let fallback_id = dir
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    if out.iter().any(|p| p.id == fallback_id) {
                        continue;
                    }
                    out.push(OcrPluginInfo {
                        id: fallback_id.clone(),
                        name: fallback_id,
                        version: "?".to_string(),
                        plugin_type: PLUGIN_TYPE.to_string(),
                        platform: "?".to_string(),
                        capabilities: Vec::new(),
                        entry_path: dir.join("manifest.json").to_string_lossy().to_string(),
                        entry_exists: false,
                        runtime_mode: String::new(),
                        source: root.source.as_str().to_string(),
                        languages: Vec::new(),
                        available_languages: Vec::new(),
                        default_language: String::new(),
                        cls: false,
                        limit_side_len: 0,
                        model_exists: false,
                        error: Some(error),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// 找一个可用插件；传 `plugin_id` 时必须命中该 id，否则报不可用的具体原因。
pub fn find_usable_plugin(plugin_id: Option<&str>) -> Result<OcrPlugin, String> {
    let mut blocked: Option<String> = None;
    for root in crate::plugins::roots(PluginKind::Ocr) {
        for dir in crate::plugins::plugin_dirs(&root.path) {
            match load_plugin(&dir) {
                Ok(plugin) => {
                    if let Some(id) = plugin_id {
                        if plugin.manifest.id != id {
                            continue;
                        }
                    }
                    if plugin.is_usable() {
                        return Ok(plugin);
                    }
                    let reason = plugin.unusable_reason();
                    if plugin_id.is_some() {
                        return Err(reason);
                    }
                    if blocked.is_none() {
                        blocked = Some(reason);
                    }
                }
                Err(error) => {
                    if let Some(id) = plugin_id {
                        if dir.file_name().and_then(|n| n.to_str()) == Some(id) {
                            blocked = Some(error);
                        }
                    } else if blocked.is_none() {
                        blocked = Some(format!("{}：{error}", dir.display()));
                    }
                }
            }
        }
    }
    match (plugin_id, blocked) {
        (Some(id), Some(reason)) => Err(format!("OCR 插件 {id} 不可用：{reason}")),
        (Some(id), None) => Err(format!("未找到 OCR 插件：{id}")),
        (None, Some(reason)) => Err(format!("未找到可用的 OCR 插件：{reason}")),
        (None, None) => Err(
            "未找到可用的 OCR 插件，请先将 OCR 插件包解压到 VoiceDrawer.exe 所在目录".to_string(),
        ),
    }
}

/// Tauri 命令入口：可指定插件与语言；未指定语言用清单默认值。
pub async fn recognize_image(
    image_path: &str,
    language: Option<&str>,
    plugin_id: Option<&str>,
) -> Result<OcrResult, String> {
    let plugin = find_usable_plugin(plugin_id)?;
    plugin.recognize(Path::new(image_path), language).await
}

/// 一次识别用的 ASCII 中转副本，`Drop` 时删除。
#[derive(Debug)]
struct StagedImage {
    path: PathBuf,
}

impl StagedImage {
    fn stage(src: &Path) -> Result<Self, String> {
        let meta = std::fs::metadata(src)
            .map_err(|e| format!("无法读取待识别图片 {}：{e}", src.display()))?;
        if !meta.is_file() {
            return Err(format!("待识别图片不是文件：{}", src.display()));
        }
        if meta.len() > OCR_MAX_IMAGE_BYTES {
            return Err(format!(
                "待识别图片超过 {} MiB 上限，已拒绝：{}",
                OCR_MAX_IMAGE_BYTES / (1024 * 1024),
                src.display()
            ));
        }
        let dir = crate::asr::stage::ascii_working_dir().map_err(|e| e.to_string())?;
        let ext = src
            .extension()
            .map(|e| e.to_string_lossy().to_string())
            .filter(|e| e.is_ascii() && !e.is_empty())
            .unwrap_or_else(|| "img".to_string());
        let dest = dir.join(format!("ocr-in-{}.{ext}", uuid::Uuid::new_v4().simple()));
        std::fs::copy(src, &dest).map_err(|e| {
            format!(
                "复制待识别图片到 ASCII 临时目录失败（{} → {}）：{e}",
                src.display(),
                dest.display()
            )
        })?;
        Ok(Self { path: dest })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for StagedImage {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

struct ProcOutcome {
    status: std::process::ExitStatus,
    stdout: Vec<u8>,
    stdout_truncated: bool,
    stderr_tail: String,
}

type CappedReaderTask = tokio::task::JoinHandle<std::io::Result<(Vec<u8>, bool)>>;

async fn join_reader(
    task: Option<CappedReaderTask>,
    stream: &str,
) -> Result<(Vec<u8>, bool), String> {
    match task {
        None => Ok((Vec::new(), false)),
        Some(task) => match task.await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(e)) => Err(format!("读取 OCR 插件 {stream} 失败：{e}")),
            Err(e) => Err(format!("读取 OCR 插件 {stream} 的任务异常：{e}")),
        },
    }
}

async fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Result<ProcOutcome, String> {
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 OCR 插件进程失败：{e}"))?;
    let _guard = crate::proc::ChildGuard::new(child.id());

    let out_task = child.stdout.take().map(|mut s| {
        tokio::spawn(async move {
            crate::plugin::read_capped_async(&mut s, crate::plugin::STDOUT_LIMIT_BYTES).await
        })
    });
    let err_task = child.stderr.take().map(|mut s| {
        tokio::spawn(async move {
            crate::plugin::read_capped_async(&mut s, crate::plugin::STDERR_LIMIT_BYTES).await
        })
    });

    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(result) => result.map_err(|e| format!("等待 OCR 插件进程结束失败：{e}"))?,
        Err(_) => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            if let Some(task) = out_task.as_ref() {
                task.abort();
            }
            if let Some(task) = err_task.as_ref() {
                task.abort();
            }
            return Err(format!("OCR 插件执行超时（上限 {} 秒）", timeout.as_secs()));
        }
    };

    let (stdout, stdout_truncated) = join_reader(out_task, "stdout").await?;
    let (stderr_bytes, stderr_truncated) = join_reader(err_task, "stderr").await?;
    let mut stderr_tail = crate::plugin::tail_text(&stderr_bytes, 600);
    if stderr_truncated && !stderr_tail.is_empty() {
        stderr_tail.push_str("\n[output truncated]");
    }
    Ok(ProcOutcome {
        status,
        stdout,
        stdout_truncated,
        stderr_tail,
    })
}

#[derive(Deserialize)]
struct OcrEngineResponse {
    code: i64,
    #[serde(default)]
    data: serde_json::Value,
}

fn engine_data_message(data: &serde_json::Value) -> String {
    let text = match data {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    };
    let count = text.chars().count();
    if count > 500 {
        format!("{}…", text.chars().take(500).collect::<String>())
    } else {
        text
    }
}

/// 解析 PaddleOCR-json 的 stdout：取最后一条含 `code` 的 JSON 行。
///
/// 引擎在图片缺失（200）、解码失败（203）等错误上仍可能以退出码 0 退出，
/// 因此结果是否成功只看 JSON 的 `code`；本函数不读进程状态。
fn parse_paddleocr_output(stdout: &str) -> Result<Vec<OcrLine>, String> {
    let response = stdout
        .lines()
        .rev()
        .map(|line| line.trim().trim_start_matches('\u{feff}'))
        .filter(|line| line.starts_with('{'))
        .find_map(|line| serde_json::from_str::<OcrEngineResponse>(line).ok())
        .ok_or_else(|| {
            "无法解析 PaddleOCR-json 输出：stdout 中缺少含 code 的 JSON 行".to_string()
        })?;

    match response.code {
        100 => {
            let mut lines: Vec<OcrLine> = serde_json::from_value(response.data)
                .map_err(|e| format!("PaddleOCR-json 成功结果结构不符：{e}"))?;
            for line in &mut lines {
                line.text = line.text.trim().to_string();
            }
            lines.retain(|line| !line.text.is_empty());
            Ok(lines)
        }
        101 => Ok(Vec::new()),
        code => Err(format!(
            "PaddleOCR-json 返回错误码 {code}：{}",
            engine_data_message(&response.data)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_success_lines_in_engine_order() {
        let raw = "some banner\n{\"code\":100,\"data\":[{\"box\":[[47,90],[304,90],[304,143],[47,143]],\"score\":0.8565,\"text\":\"声屉测试\"},{\"box\":[[1.5,2.5],[3,4],[5,6],[7,8]],\"score\":0.9,\"text\":\"  OCR 2026  \"},{\"box\":[[0,0],[1,0],[1,1]],\"score\":0.1,\"text\":\"   \"}]}\ntrailing log";
        let lines = parse_paddleocr_output(raw).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "声屉测试");
        assert_eq!(lines[1].text, "OCR 2026");
        assert_eq!(
            lines[1].bbox,
            vec![[1.5, 2.5], [3.0, 4.0], [5.0, 6.0], [7.0, 8.0]]
        );
        assert_eq!(lines[0].score, 0.8565);
    }

    #[test]
    fn no_text_code_is_a_clean_empty_result() {
        let raw = "banner\n{\"code\":101,\"data\":\"No text found in image.\"}\n";
        let lines = parse_paddleocr_output(raw).unwrap();
        assert!(lines.is_empty());
    }

    #[test]
    fn error_code_reports_code_and_message() {
        let raw = "banner\n{\"code\":203,\"data\":\"Image decode failed. Path: \\\"x\\\"\"}\n";
        let err = parse_paddleocr_output(raw).unwrap_err();
        assert!(err.contains("203"), "{err}");
        assert!(err.contains("Image decode failed"), "{err}");
    }

    #[test]
    fn missing_json_is_an_explicit_error() {
        let err = parse_paddleocr_output("banner\nno json here\n").unwrap_err();
        assert!(err.contains("缺少含 code 的 JSON"), "{err}");
    }

    #[test]
    fn malformed_success_data_is_an_explicit_error() {
        let err = parse_paddleocr_output("{\"code\":100,\"data\":\"oops\"}").unwrap_err();
        assert!(err.contains("结果结构不符"), "{err}");
    }

    #[test]
    fn picks_the_last_parseable_json_line() {
        let raw = "{\"code\":101,\"data\":\"old\"}\nnoise\n{\"code\":100,\"data\":[{\"box\":[[0,0],[1,0],[1,1],[0,1]],\"score\":0.5,\"text\":\"new\"}]}";
        let lines = parse_paddleocr_output(raw).unwrap();
        assert_eq!(lines[0].text, "new");
    }

    #[test]
    fn language_aliases_map_to_upstream_keys() {
        assert_eq!(canonical_language("zh-CN"), "chinese");
        assert_eq!(canonical_language("zh-Hant"), "chinese_cht");
        assert_eq!(canonical_language("en"), "en");
        assert_eq!(canonical_language("ja"), "japan");
        assert_eq!(canonical_language("ko"), "korean");
        assert_eq!(canonical_language("ru"), "cyrillic");
        assert_eq!(canonical_language("auto"), "auto");
    }

    fn write_manifest(dir: &Path, languages: serde_json::Value, args: serde_json::Value) {
        let manifest = serde_json::json!({
            "schema_version": 1,
            "id": "ocr.test",
            "name": "OCR Test",
            "version": "1.0.0",
            "type": "paddleocr-json",
            "platform": "any",
            "arch": "any",
            "runtime_mode": "bundled",
            "entry": "PaddleOCR-json.exe",
            "capabilities": ["ocr", "ocr.boxes"],
            "languages": languages,
            "args": args
        });
        std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
    }

    fn write_model_dir(root: &Path, rel: &str) {
        let dir = root.join(rel);
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["inference.pdmodel", "inference.pdiparams"] {
            std::fs::write(dir.join(file), "x").unwrap();
        }
    }

    fn write_ready_config(root: &Path, rel: &str, rec_dir: &str, with_cls: bool) {
        write_model_dir(root, "models/det");
        write_model_dir(root, rec_dir);
        if with_cls {
            write_model_dir(root, "models/cls");
        }
        std::fs::write(root.join("models/dict.txt"), "dict").unwrap();
        let body = format!(
            "det_model_dir models/det\nrec_model_dir {rec_dir}\ncls_model_dir models/cls\nrec_char_dict_path models/dict.txt\n"
        );
        std::fs::write(root.join(rel), body).unwrap();
    }

    #[test]
    fn load_plugin_checks_languages_and_defaults() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_ready_config(
            dir.path(),
            "models/config_chinese.txt",
            "models/ch_rec",
            true,
        );
        write_manifest(
            dir.path(),
            serde_json::json!({"zh-cn": "models/config_chinese.txt"}),
            serde_json::json!({"language": "zh", "threads": 2, "cls": true, "limit_side_len": 800}),
        );
        let plugin = load_plugin(dir.path()).unwrap();
        assert_eq!(plugin.plugin_type(), "paddleocr-json");
        assert!(plugin.model_exists());
        assert!(plugin.is_compatible());
        let info = plugin.to_info("user");
        assert_eq!(info.languages, vec!["chinese".to_string()]);
        assert_eq!(info.available_languages, vec!["chinese".to_string()]);
        assert_eq!(info.default_language, "chinese");
        assert!(info.cls);
        assert_eq!(info.limit_side_len, 800);
        assert!(info.entry_exists);
        assert!(info.error.is_none());
    }

    #[test]
    fn only_languages_with_complete_models_are_available() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_ready_config(
            dir.path(),
            "models/config_chinese.txt",
            "models/ch_rec",
            false,
        );
        std::fs::write(
            dir.path().join("models/config_en.txt"),
            "det_model_dir models/det\nrec_model_dir models/missing_en_rec\nrec_char_dict_path models/dict.txt\n",
        )
        .unwrap();
        write_manifest(
            dir.path(),
            serde_json::json!({
                "chinese": "models/config_chinese.txt",
                "en": "models/config_en.txt",
            }),
            serde_json::json!({"language": "chinese", "cls": false}),
        );
        let plugin = load_plugin(dir.path()).unwrap();
        assert!(plugin.model_exists(), "至少一个语言完整即可用");
        let info = plugin.to_info("user");
        assert_eq!(info.languages, vec!["chinese", "en"], "清单声明仍完整列出");
        assert_eq!(info.available_languages, vec!["chinese"]);
        assert!(info.model_exists);
        let en = plugin.languages.get("en").unwrap();
        let reasons = plugin.language_unready_reasons(en);
        assert!(
            reasons
                .iter()
                .any(|r| r.contains("rec_model_dir") && r.contains("不完整")),
            "{reasons:?}"
        );
    }

    #[test]
    fn incomplete_model_files_are_not_reported_as_ready() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_model_dir(dir.path(), "models/det");
        write_model_dir(dir.path(), "models/rec");
        // 模拟解压不完整：目录与 pdmodel 还在，pdiparams 缺失。
        std::fs::remove_file(dir.path().join("models/rec/inference.pdiparams")).unwrap();
        std::fs::write(dir.path().join("models/dict.txt"), "dict").unwrap();
        std::fs::write(
            dir.path().join("models/config_chinese.txt"),
            "det_model_dir models/det\nrec_model_dir models/rec\nrec_char_dict_path models/dict.txt\n",
        )
        .unwrap();
        write_manifest(
            dir.path(),
            serde_json::json!({"chinese": "models/config_chinese.txt"}),
            serde_json::json!({"language": "chinese", "cls": false}),
        );
        let plugin = load_plugin(dir.path()).unwrap();
        assert!(!plugin.model_exists());
        assert!(!plugin.is_usable());
        let info = plugin.to_info("user");
        assert!(info.available_languages.is_empty());
        assert!(info.error.is_none());
        let reason = plugin.unusable_reason();
        assert!(reason.contains("OCR 模型不完整"), "{reason}");
        assert!(reason.contains("rec_model_dir"), "{reason}");
        assert!(reason.contains("不完整"), "{reason}");
    }

    #[test]
    fn cls_model_is_required_only_when_direction_cls_is_enabled() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_ready_config(dir.path(), "models/config_chinese.txt", "models/rec", true);
        std::fs::remove_dir_all(dir.path().join("models/cls")).unwrap();
        let languages = serde_json::json!({"chinese": "models/config_chinese.txt"});
        write_manifest(
            dir.path(),
            languages.clone(),
            serde_json::json!({"language": "chinese", "cls": false}),
        );
        assert!(
            load_plugin(dir.path()).unwrap().model_exists(),
            "不启用方向分类时不要求 cls 模型"
        );
        write_manifest(
            dir.path(),
            languages,
            serde_json::json!({"language": "chinese", "cls": true}),
        );
        assert!(
            !load_plugin(dir.path()).unwrap().model_exists(),
            "启用方向分类时缺 cls 模型不可用"
        );
    }

    #[test]
    fn empty_model_files_are_not_reported_as_ready() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_ready_config(dir.path(), "models/config_chinese.txt", "models/rec", false);
        std::fs::write(dir.path().join("models/rec/inference.pdiparams"), b"").unwrap();
        write_manifest(
            dir.path(),
            serde_json::json!({"chinese": "models/config_chinese.txt"}),
            serde_json::json!({"language": "chinese", "cls": false}),
        );
        let plugin = load_plugin(dir.path()).unwrap();
        assert!(!plugin.model_exists(), "空权重文件不等于模型完整");
        assert!(plugin.unusable_reason().contains("不完整"));
    }

    #[test]
    fn language_config_paths_must_stay_inside_plugin() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        write_manifest(
            dir.path(),
            serde_json::json!({"chinese": "../../evil.txt"}),
            serde_json::json!({}),
        );
        let err = load_plugin(dir.path()).err().unwrap();
        assert!(err.contains("越出插件目录"), "{err}");
    }

    #[test]
    fn invalid_thread_count_and_undeclared_default_language_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("PaddleOCR-json.exe"), "x").unwrap();
        std::fs::write(dir.path().join("config.txt"), "x").unwrap();
        write_manifest(
            dir.path(),
            serde_json::json!({"chinese": "config.txt"}),
            serde_json::json!({"threads": 0}),
        );
        assert!(load_plugin(dir.path()).err().unwrap().contains("threads"));
        write_manifest(
            dir.path(),
            serde_json::json!({"en": "config.txt"}),
            serde_json::json!({"language": "chinese"}),
        );
        assert!(
            load_plugin(dir.path())
                .err()
                .unwrap()
                .contains("未在 manifest.languages 中声明")
        );
    }

    #[test]
    fn staged_image_is_copied_and_removed_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("样本 图片.png");
        std::fs::write(&src, b"fake-image-bytes").unwrap();
        let staged_path;
        {
            let staged = StagedImage::stage(&src).unwrap();
            assert!(staged.path().to_string_lossy().is_ascii());
            assert_ne!(staged.path(), src.as_path());
            assert_eq!(std::fs::read(staged.path()).unwrap(), b"fake-image-bytes");
            staged_path = staged.path().to_path_buf();
        }
        assert!(!staged_path.exists());
        assert!(src.exists());
    }

    #[test]
    fn staging_a_missing_image_is_explicit_error() {
        let dir = tempfile::tempdir().unwrap();
        let err = StagedImage::stage(&dir.path().join("nope.png"))
            .err()
            .unwrap();
        assert!(err.contains("无法读取待识别图片"), "{err}");
    }

    #[test]
    fn staging_rejects_oversized_image_before_copy() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("huge.png");
        let file = std::fs::File::create(&src).unwrap();
        file.set_len(OCR_MAX_IMAGE_BYTES + 1).unwrap();
        let err = StagedImage::stage(&src).unwrap_err();
        assert!(err.contains("64 MiB"), "{err}");
    }
}
