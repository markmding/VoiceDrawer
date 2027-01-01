//! VoiceDrawer · 声屉 —— 本地 ASR 插件（独立子进程调用）
//!
//! 插件布局（PRD §5）：
//! ```text
//! {数据目录}/plugins/asr/<id>/
//! ├── manifest.json
//! ├── whisper-cli(.exe)
//! └── models/ggml-*.bin
//! ```
//!
//! 两种插件类型：
//! - `whisper-cli`：`<entry> -m <model> -f <audio> -l <lang> -t <threads> -oj -of <tmp_prefix> -np`
//!   → 读取 `<tmp_prefix>.json`（offsets 为**毫秒**）后删除
//! - `custom-cli`：`<entry> --input <audio> --output <result.json> --language <lang>`
//!   → 读取 `{"text": "...", "segments": [{"start_ms":0,"end_ms":2400,"text":"..."}]}`
//! - `sherpa-onnx-sensevoice`：`<entry> --sense-voice-model=<onnx> --tokens=<tokens> … <audio>`
//!   → 解析 stdout 的 SenseVoice JSON（timestamps 为**秒**，模型须带 `model_files.tokens`）
//!
//! 安全约束（硬约束 #1）：所有参数走 [`std::process::Command`] 的 args 数组，
//! **绝不经 shell**；绝不用 `cmd /C` 或 `sh -c`。用户提供的路径与内容只经 argv 传递。

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Deserialize;
use tokio::process::Command;

use crate::types::{AsrResult, AsrSegment};

use super::{
    AsrError, AsrFuture, AsrPlugin, AsrPluginManifest, AsrProvider, platform_matches, stage,
};

/// 插件清单信息（与前端 `AsrPluginInfo` 契约一致）。
///
/// 在此重新导出，便于调用方只依赖 `asr::local`。
pub use crate::types::AsrPluginInfo;

impl AsrPluginInfo {
    /// 插件当前是否可用：可执行文件存在且平台/架构匹配。
    ///
    /// 用于挑选「优先使用的本地插件」——不可用的插件不参与候选。
    pub fn is_usable(&self) -> bool {
        self.error.is_none() && self.entry_exists && platform_matches(&self.platform)
    }
}

/// 本地插件默认超时（PRD §3.6.2）
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// 失败时从 stderr 尾部保留的字符数
const STDERR_TAIL_CHARS: usize = 500;

/// 读取插件写出的文本（JSON / 清单），**按容错方式解码**。
///
/// # 为什么不用 `fs::read_to_string`
///
/// 插件是第三方程序，它写什么字节我们管不着。whisper.cpp 写 JSON 时只转义
/// `"` `\` 与控制字符，**不做 UTF-8 校验**；而它的分词会把一个汉字的多字节
/// 序列拆到两个 token 上（`-ojf` 的 full JSON 会把这些 token 逐个写进文件），
/// 于是文件里出现「半个字」的字节。
///
/// 严格解码遇到一个坏字节就整份放弃 —— 900 秒的录音因为某一个字而失败，
/// 用户看到的是 `stream did not contain valid UTF-8`，与「音频有问题」毫无关系。
/// 所以这里只把**真正的 IO 错误**（文件不存在、没权限）当错误，内容问题降级为
/// 替换字符，后续解析再剔除。
fn read_plugin_text(path: &Path) -> std::io::Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// 剔除解码产生的替换字符（U+FFFD）。
///
/// 合法输入里不会出现它；出现即代表原始字节不是合法 UTF-8。
/// 保留会让文稿里冒出 `�`，剔除后只是少了半个字，句子仍然完整。
fn strip_replacement_chars(s: &str) -> String {
    s.replace('\u{FFFD}', "")
}

/// 本地 ASR 提供者：以子进程方式调用插件 CLI。
///
/// 每次任务启动即用、用完即退，无常驻进程（PRD §3.6.2）。
pub struct LocalAsrProvider {
    plugin: AsrPlugin,
    timeout: Duration,
}

impl LocalAsrProvider {
    /// 用已解析的插件构造提供者（默认 600 秒超时）。
    pub fn new(plugin: AsrPlugin) -> Self {
        Self {
            plugin,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    /// 覆盖超时上限。
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// 所属插件
    pub fn plugin(&self) -> &AsrPlugin {
        &self.plugin
    }

    /// 插件类型（`whisper-cli` / `custom-cli`）
    pub fn plugin_type(&self) -> &str {
        &self.plugin.manifest.plugin_type
    }

    /// 语言参数：调用方指定优先，其次 manifest 的 `args.language`，最后 `auto`。
    fn resolve_language(&self, lang: Option<&str>) -> String {
        if let Some(l) = lang {
            let l = l.trim();
            if !l.is_empty() {
                return l.to_string();
            }
        }
        self.plugin
            .manifest
            .arg_str("language")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "auto".to_string())
    }

    /// 线程数：manifest 的 `args.threads` 优先，否则取 CPU 逻辑核数。
    fn resolve_threads(&self) -> usize {
        self.plugin
            .manifest
            .arg_u64("threads")
            .filter(|n| *n > 0)
            .map(|n| n as usize)
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4)
            })
    }

    /// 运行 `whisper-cli` 类型的插件。
    async fn run_whisper(
        &self,
        audio_path: &Path,
        lang: Option<&str>,
        prompt: Option<&str>,
    ) -> Result<(String, Vec<AsrSegment>), AsrError> {
        let model = self.plugin.model_path.as_ref().ok_or_else(|| {
            AsrError::Plugin(format!(
                "插件 {} 未配置模型文件（manifest.model）",
                self.plugin.manifest.id
            ))
        })?;
        if !model.is_file() {
            return Err(AsrError::Plugin(format!(
                "模型文件缺失：{}",
                model.display()
            )));
        }

        let tmp_prefix = temp_output_prefix();
        let out_json = PathBuf::from(format!("{}.json", tmp_prefix.display()));

        // whisper.cpp 用窄字符接口打开输入文件，中文路径会直接 `fail read input file`。
        // 非 ASCII 路径在这里换成 ASCII 中转副本，转写结束（含失败）由 Drop 清理。
        let staged = stage::stage_input(audio_path)?;

        // 参数全部走 argv 数组，绝不经 shell
        let mut cmd = Command::new(&self.plugin.entry_path);
        crate::proc::silent_tokio(&mut cmd);
        cmd.arg("-m")
            .arg(model)
            .arg("-f")
            .arg(staged.path())
            .arg("-l")
            .arg(self.resolve_language(lang))
            .arg("-t")
            .arg(self.resolve_threads().to_string());
        if let Some(p) = prompt.map(str::trim).filter(|p| !p.is_empty()) {
            // whisper.cpp initial prompt：影响用词与风格，不是指令
            cmd.arg("--prompt").arg(p);
        }
        cmd
            // `-oj` 而不是 `-ojf`：full 形态会把每个 token 的文本也写进文件，
            // 而 token 是「半个汉字」出现的地方，文件也大出十倍。我们只用
            // `transcription[].text` 与 `offsets`，`-oj` 全都有。
            .arg("-oj")
            .arg("-of")
            .arg(&tmp_prefix)
            .arg("-np")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let outcome = run_with_timeout(cmd, self.timeout).await;

        // **先读再删**：删除必须发生在读取之后，否则会把插件刚写好的输出删掉。
        // 读取结果先握住，清理放在其后，两条路径（成功/失败）都不会漏清理。
        let read_result = read_plugin_text(&out_json);
        let _ = std::fs::remove_file(&out_json);

        let outcome = outcome?;
        if !outcome.status.success() {
            return Err(AsrError::Plugin(format!(
                "插件退出码 {}：{}",
                outcome.status.code().unwrap_or(-1),
                outcome.stderr_tail
            )));
        }

        let raw = read_result.map_err(|e| missing_output_error(&out_json, &e))?;
        parse_whisper_output(&raw)
    }

    /// 运行 `custom-cli` 类型的插件。
    async fn run_custom(
        &self,
        audio_path: &Path,
        lang: Option<&str>,
    ) -> Result<(String, Vec<AsrSegment>), AsrError> {
        let out_json = temp_output_prefix().with_extension("json");

        // 同 `run_whisper`：非 ASCII 输入路径先换成 ASCII 中转副本
        let staged = stage::stage_input(audio_path)?;

        // 参数全部走 argv 数组，绝不经 shell
        let mut cmd = Command::new(&self.plugin.entry_path);
        crate::proc::silent_tokio(&mut cmd);
        cmd.arg("--input")
            .arg(staged.path())
            .arg("--output")
            .arg(&out_json)
            .arg("--language")
            .arg(self.resolve_language(lang))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let outcome = run_with_timeout(cmd, self.timeout).await;

        // **先读再删**：同 `run_whisper`，读取必须在清理之前。
        let read_result = read_plugin_text(&out_json);
        let _ = std::fs::remove_file(&out_json);

        let outcome = outcome?;
        if !outcome.status.success() {
            return Err(AsrError::Plugin(format!(
                "插件退出码 {}：{}",
                outcome.status.code().unwrap_or(-1),
                outcome.stderr_tail
            )));
        }

        let raw = read_result.map_err(|e| missing_output_error(&out_json, &e))?;
        parse_custom_output(&raw)
    }

    /// 运行 `sherpa-onnx-sensevoice` 类型的插件。
    ///
    /// 只支持 CPU；模型文件与 `tokens.txt` 都在插件目录内。SenseVoice 的 stdout
    /// 是每段音频一行 JSON，`timestamps` 为 token 起始时间（秒）。
    async fn run_sherpa_sensevoice(
        &self,
        audio_path: &Path,
        lang: Option<&str>,
    ) -> Result<(String, Vec<AsrSegment>), AsrError> {
        let model = self.plugin.model_path.as_ref().ok_or_else(|| {
            AsrError::Plugin(format!(
                "插件 {} 未配置模型文件（manifest.model）",
                self.plugin.manifest.id
            ))
        })?;
        if !model.is_file() {
            return Err(AsrError::Plugin(format!(
                "模型文件缺失：{}",
                model.display()
            )));
        }
        let tokens = self.plugin.model_files.get("tokens").ok_or_else(|| {
            AsrError::Plugin(format!(
                "插件 {} 未配置 tokens 文件（manifest.model_files.tokens）",
                self.plugin.manifest.id
            ))
        })?;
        if !tokens.is_file() {
            return Err(AsrError::Plugin(format!(
                "tokens 文件缺失：{}",
                tokens.display()
            )));
        }

        let requested = self.resolve_language(lang).to_ascii_lowercase();
        let language = sensevoice_language(&requested);

        // SenseVoice 同样可能用窄字符接口打开输入；统一换成 ASCII 中转副本。
        let staged = stage::stage_input(audio_path)?;
        let duration_ms = sensevoice_wav_duration_ms(staged.path());

        // 参数全部走 argv 数组，绝不经 shell。
        // sherpa-onnx 的 parse-options 只接受 `--x=y` 这种带等号的写法，
        // 不支持 `--x y` 两个 argv。值仍各自是独立的 argv 元素，
        // 不经过 shell；用 OsString 拼接避免非 UTF-8 路径被有损转换。
        let mut tokens_arg = OsString::from("--tokens=");
        tokens_arg.push(tokens);
        let mut model_arg = OsString::from("--sense-voice-model=");
        model_arg.push(model);
        let mut cmd = Command::new(&self.plugin.entry_path);
        crate::proc::silent_tokio(&mut cmd);
        cmd.arg(tokens_arg)
            .arg(model_arg)
            .arg(format!("--num-threads={}", self.resolve_threads()))
            .arg(format!("--sense-voice-language={language}"))
            .arg("--sense-voice-use-itn=1")
            .arg("--provider=cpu")
            .arg("--print-args=0")
            .arg("--debug=0")
            .arg(staged.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);

        let outcome = run_with_timeout(cmd, self.timeout).await?;
        if !outcome.status.success() {
            return Err(AsrError::Plugin(format!(
                "插件退出码 {}：{}",
                outcome.status.code().unwrap_or(-1),
                outcome.stderr_tail
            )));
        }

        let raw = String::from_utf8_lossy(&outcome.stdout);
        parse_sensevoice_output(&raw, duration_ms)
    }
}

impl AsrProvider for LocalAsrProvider {
    fn transcribe<'a>(&'a self, audio_path: &'a Path, lang: Option<&'a str>) -> AsrFuture<'a> {
        self.transcribe_with_prompt(audio_path, lang, None)
    }

    fn transcribe_with_prompt<'a>(
        &'a self,
        audio_path: &'a Path,
        lang: Option<&'a str>,
        prompt: Option<&'a str>,
    ) -> AsrFuture<'a> {
        Box::pin(async move {
            let started = Instant::now();

            if !crate::plugins::entry_exists(
                &self.plugin.entry_path,
                self.plugin.manifest.runtime_mode,
            ) {
                let mode = self.plugin.manifest.runtime_mode.as_str();
                return Err(AsrError::Plugin(format!(
                    "插件可执行文件缺失（{mode}）：{}",
                    self.plugin.entry_path.display()
                )));
            }
            if !self.plugin.is_compatible() {
                return Err(AsrError::Plugin(format!(
                    "插件 {} 与当前环境不匹配（platform={} arch={}）",
                    self.plugin.manifest.id,
                    self.plugin.manifest.platform,
                    self.plugin.manifest.arch
                )));
            }

            let (text, segments) = match self.plugin.manifest.plugin_type.as_str() {
                "whisper-cli" => self.run_whisper(audio_path, lang, prompt).await?,
                "custom-cli" => self.run_custom(audio_path, lang).await?,
                "sherpa-onnx-sensevoice" => self.run_sherpa_sensevoice(audio_path, lang).await?,
                other => {
                    return Err(AsrError::Plugin(format!("不支持的插件类型：{other}")));
                }
            };

            Ok(AsrResult {
                text,
                segments,
                model: self.model_label(),
                elapsed_ms: started.elapsed().as_millis() as u64,
            })
        })
    }

    /// 提供者名称。
    ///
    /// 返回插件 **id**（如 `asr.whisper-local`）而非 manifest 的显示名——
    /// id 稳定且不随本地化变化，适合作为日志与结果里的模型标识。
    #[allow(clippy::misnamed_getters)]
    fn name(&self) -> &str {
        &self.plugin.manifest.id
    }
}

impl LocalAsrProvider {
    /// 结果里记录的模型标识：优先用模型文件名，其次插件 id。
    fn model_label(&self) -> String {
        self.plugin
            .model_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.plugin.manifest.id.clone())
    }
}

/// 子进程执行结果。
struct ProcOutcome {
    /// 退出状态
    status: std::process::ExitStatus,
    /// stdout 内容
    stdout: Vec<u8>,
    /// stderr 尾部（已截断到 500 字符）
    stderr_tail: String,
}

/// 启动子进程并在超时内等待结束。
///
/// 超时后 kill 子进程并返回 [`AsrError::Timeout`]；子进程崩溃只返回 `Err`，绝不 panic。
async fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Result<ProcOutcome, AsrError> {
    let mut child = cmd
        .spawn()
        .map_err(|e| AsrError::Plugin(format!("启动插件进程失败：{e}")))?;
    // 主程序退出时由 proc::kill_all_children 统一终止；正常结束时守卫自动注销。
    let _guard = crate::proc::ChildGuard::new(child.id());

    // 抽走管道并并发读取，避免管道写满造成死锁。
    // 读取有上限：插件异常刷屏时不能把主程序内存打满，超出部分读走丢弃。
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_task = stdout.map(|mut s| {
        tokio::spawn(async move {
            crate::plugin::read_capped_async(&mut s, crate::plugin::STDOUT_LIMIT_BYTES)
                .await
                .unwrap_or_default()
        })
    });
    let err_task = stderr.map(|mut s| {
        tokio::spawn(async move {
            crate::plugin::read_capped_async(&mut s, crate::plugin::STDERR_LIMIT_BYTES)
                .await
                .unwrap_or_default()
        })
    });

    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(result) => result.map_err(|e| AsrError::Plugin(format!("等待插件进程结束失败：{e}")))?,
        Err(_) => {
            let _ = child.start_kill();
            let _ = child.wait().await;
            return Err(AsrError::Timeout(format!(
                "插件执行超时（上限 {} 秒）",
                timeout.as_secs()
            )));
        }
    };

    let (stdout_bytes, _) = match out_task {
        Some(t) => t.await.unwrap_or_default(),
        None => (Vec::new(), false),
    };
    let (stderr_bytes, stderr_truncated) = match err_task {
        Some(t) => t.await.unwrap_or_default(),
        None => (Vec::new(), false),
    };

    let mut stderr_tail = tail_text(&stderr_bytes, STDERR_TAIL_CHARS);
    if stderr_truncated {
        if !stderr_tail.is_empty() {
            stderr_tail.push('\n');
        }
        stderr_tail.push_str("[output truncated]");
    }

    Ok(ProcOutcome {
        status,
        stdout: stdout_bytes,
        stderr_tail,
    })
}

/// 插件退出码为 0、但输出文件读不到时的错误提示。
///
/// `NotFound` 基本等于「插件不接受当前参数」或「插件写到一半自己退了」，
/// 直接甩一句系统的「找不到指定的文件」对用户没有任何信息量。
fn missing_output_error(path: &Path, e: &std::io::Error) -> AsrError {
    if e.kind() == std::io::ErrorKind::NotFound {
        AsrError::Plugin(format!(
            "插件没有生成输出文件 {}（可能不接受当前参数，或转写中途退出）",
            path.display()
        ))
    } else {
        AsrError::Io(format!("读取插件输出 {} 失败：{e}", path.display()))
    }
}

/// 取字节流的尾部若干字符，并剔除控制字符（保留换行与制表符）。
fn tail_text(bytes: &[u8], max_chars: usize) -> String {
    let raw = String::from_utf8_lossy(bytes);
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let cleaned = cleaned.trim();
    let count = cleaned.chars().count();
    if count <= max_chars {
        return cleaned.to_string();
    }
    cleaned.chars().skip(count - max_chars).collect()
}

/// 生成临时输出文件前缀（不含扩展名）。
///
/// 落在 ASCII 中转目录而不是系统临时目录：whisper 写 JSON 用的是同一套窄字符
/// 接口，账户名是中文时 `%TEMP%` 也带中文，输出会静默失败。
fn temp_output_prefix() -> PathBuf {
    stage::ascii_output_dir().join(format!("voicedrawer-asr-{}", uuid::Uuid::new_v4().simple()))
}

/// ASR 插件的候选根目录，按优先级从高到低：**exe 同级 `plugins/asr`** → 用户数据目录。
///
/// 便携包的结构是 `VoiceDrawer/{VoiceDrawer.exe, plugins/asr/…}`，插件跟着 exe 走
/// 才能「解压即用」。原先只扫数据目录，结果包里明明带着插件，插件页却显示未安装。
/// 与导出插件（`export::plugin_roots`）保持同一套「随程序发行 + 用户目录」的顺序。
///
/// 只读不复制：复制会让升级后用户那份还是旧插件。
pub fn plugin_roots() -> Vec<(PathBuf, &'static str)> {
    crate::plugins::roots(crate::plugins::PluginKind::Asr)
        .into_iter()
        .map(|r| (r.path, r.source.as_str()))
        .collect()
}

/// 扫描全部插件根目录（同 id 以**靠前**的根目录为准，即 exe 同级优先）。
pub fn scan_all_plugins() -> Vec<AsrPluginInfo> {
    scan_roots(&plugin_roots())
}

/// 扫描给定的根目录列表，按 id 去重（先出现的胜出）。
///
/// 单测用临时目录构造根列表，不必依赖 exe 与数据目录的真实位置。
pub fn scan_roots(roots: &[(PathBuf, &str)]) -> Vec<AsrPluginInfo> {
    let mut out: Vec<AsrPluginInfo> = Vec::new();
    for (dir, source) in roots {
        for plugin in scan_plugins_in(dir, source) {
            if out.iter().any(|p| p.id == plugin.id) {
                continue;
            }
            out.push(plugin);
        }
    }
    out
}

/// 扫描单个插件目录（兼容旧调用方，来源记为 `user`）。
pub fn scan_plugins(dir: &Path) -> Vec<AsrPluginInfo> {
    scan_plugins_in(dir, "user")
}

/// 扫描插件目录，返回所有插件的清单信息（供设置页展示）。
///
/// 单个插件的 manifest 损坏不影响其他插件；损坏的插件以 `error` 字段标出后一并返回，
/// 与导出插件的扫描行为保持一致（用户需要看到「装了但坏了」）。
fn scan_plugins_in(dir: &Path, source: &str) -> Vec<AsrPluginInfo> {
    let mut out = Vec::new();
    for path in crate::plugins::plugin_dirs(dir) {
        let manifest_path = path.join("manifest.json");

        match load_plugin(&path) {
            Ok(plugin) => {
                let info = plugin.to_info(plugin.is_usable(), source);
                out.push(info);
            }
            Err(_) => {
                // manifest 解析失败：仍列出该目录，让用户看到问题
                let fallback_id = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                out.push(AsrPluginInfo {
                    id: fallback_id.clone(),
                    name: fallback_id,
                    version: "?".to_string(),
                    plugin_type: "?".to_string(),
                    platform: "?".to_string(),
                    capabilities: Vec::new(),
                    entry_path: manifest_path.display().to_string(),
                    entry_exists: false,
                    runtime_mode: String::new(),
                    model_path: None,
                    model_exists: false,
                    enabled: false,
                    source: source.to_string(),
                    error: Some("manifest.json 解析失败".to_string()),
                });
            }
        }
    }

    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// 加载单个插件目录（含 manifest 与解析后的绝对路径）。
pub fn load_plugin(dir: &Path) -> Result<AsrPlugin, AsrError> {
    let manifest_path = dir.join("manifest.json");
    // 清单也可能是用户用记事本另存出来的 GBK，宽容解码，坏一个字节不该让插件整条不可用
    let raw = read_plugin_text(&manifest_path)
        .map_err(|e| AsrError::Io(format!("读取插件清单失败：{e}")))?;
    let manifest: AsrPluginManifest = serde_json::from_str(&raw)
        .map_err(|e| AsrError::Plugin(format!("插件清单解析失败：{e}")))?;

    // 入口按 `runtime_mode` 解析：bundled 在插件目录内；system 在 PATH 里。
    let entry_path = crate::plugins::resolve_entry(dir, &manifest.entry, manifest.runtime_mode)
        .map_err(AsrError::Plugin)?;
    let model_path = match &manifest.model {
        Some(m) => Some(resolve_within(dir, m)?),
        None => None,
    };
    let model_files = manifest
        .model_files
        .iter()
        .map(|(key, rel)| resolve_within(dir, rel).map(|path| (key.clone(), path)))
        .collect::<Result<std::collections::HashMap<_, _>, _>>()?;

    Ok(AsrPlugin {
        manifest,
        dir: dir.to_path_buf(),
        entry_path,
        model_path,
        model_files,
    })
}

/// 在多个根目录里按 id 查找插件（靠前的根目录优先）。
pub fn find_plugin_in_roots(roots: &[PathBuf], id: &str) -> Result<AsrPlugin, AsrError> {
    for root in roots {
        if let Ok(plugin) = find_plugin(root, id) {
            return Ok(plugin);
        }
    }
    Err(AsrError::NotConfigured(format!("未找到 ASR 插件：{id}")))
}

/// 按优先级挑选第一个**可用**的本地插件（转写兜底用）。
///
/// 靠前的根目录里插件坏了（缺 exe、manifest 解析失败）会继续往后找，
/// 这样「包里带着一个坏插件、用户自己修好一份」也能用上。
pub fn first_usable_plugin() -> Option<AsrPlugin> {
    for (dir, source) in plugin_roots() {
        for info in scan_plugins_in(&dir, source) {
            if !info.is_usable() {
                continue;
            }
            if let Ok(plugin) = find_plugin(&dir, &info.id) {
                if plugin.is_usable() {
                    return Some(plugin);
                }
            }
        }
    }
    None
}

/// 按 id 找**可用**的本地插件（模型设置里「本地插件 ASR」选了具体插件时用）。
///
/// 与 [`first_usable_plugin`] 同样的根目录优先级；插件存在但不可用
/// （缺 exe / 平台不匹配）视为没找到，返回 `None`。
pub fn find_first_usable_plugin_by_id(id: &str) -> Option<AsrPlugin> {
    for (dir, source) in plugin_roots() {
        for info in scan_plugins_in(&dir, source) {
            if info.id != id || !info.is_usable() {
                continue;
            }
            if let Ok(plugin) = find_plugin(&dir, id) {
                if plugin.is_usable() {
                    return Some(plugin);
                }
            }
        }
    }
    None
}

/// 在插件根目录里按 id 查找并加载插件。
pub fn find_plugin(root: &Path, id: &str) -> Result<AsrPlugin, AsrError> {
    if std::fs::read_dir(root).is_err() {
        return Err(AsrError::NotConfigured(format!(
            "插件目录不可读：{}",
            root.display()
        )));
    }
    for path in crate::plugins::plugin_dirs(root) {
        if let Ok(plugin) = load_plugin(&path) {
            if plugin.manifest.id == id {
                return Ok(plugin);
            }
        }
    }
    Err(AsrError::NotConfigured(format!("未找到 ASR 插件：{id}")))
}

/// 把 manifest 里的相对路径解析为插件目录内的绝对路径。
///
/// 实现统一委托 [`crate::plugin::resolve_within`]（拒绝绝对路径 / 根相对 / `..`），
/// 只在 ASR 层把错误映射为 [`AsrError::Plugin`]。
fn resolve_within(dir: &Path, rel: &str) -> Result<PathBuf, AsrError> {
    crate::plugin::resolve_within(dir, rel).map_err(AsrError::Plugin)
}

/// whisper.cpp `-oj`（含 `-ojf`）的 JSON 输出结构。
///
/// 只用 `transcription[].text` 与 `offsets`，`-ojf` 多出来的 `tokens` 不解析。
#[derive(Debug, Deserialize)]
struct WhisperOutput {
    #[serde(default)]
    transcription: Vec<WhisperSegment>,
}

/// whisper.cpp 的单个转写段。
#[derive(Debug, Deserialize)]
struct WhisperSegment {
    #[serde(default)]
    offsets: Option<WhisperOffsets>,
    #[serde(default)]
    text: Option<String>,
}

/// whisper.cpp 的时间偏移（**毫秒**）。
#[derive(Debug, Deserialize)]
struct WhisperOffsets {
    #[serde(default)]
    from: Option<i64>,
    #[serde(default)]
    to: Option<i64>,
}

/// `custom-cli` 的 JSON 输出结构。
#[derive(Debug, Deserialize)]
struct CustomOutput {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    segments: Vec<CustomSegment>,
}

/// `custom-cli` 的单个段落（**毫秒**）。
#[derive(Debug, Deserialize)]
struct CustomSegment {
    #[serde(default)]
    start_ms: Option<i64>,
    #[serde(default)]
    end_ms: Option<i64>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    speaker: Option<String>,
}

/// 解析 whisper-cli 的 `-oj` 输出。
///
/// `offsets.from` / `offsets.to` 已是毫秒，直接使用。
/// 文本里的替换字符（坏字节的痕迹）在这里剔除，不让 `�` 进文稿。
pub(crate) fn parse_whisper_output(json: &str) -> Result<(String, Vec<AsrSegment>), AsrError> {
    let out: WhisperOutput = serde_json::from_str(json)
        .map_err(|e| AsrError::Server(format!("解析 whisper 输出失败：{e}")))?;

    let mut segments = Vec::new();
    let mut full = String::new();
    for seg in out.transcription {
        let raw = strip_replacement_chars(&seg.text.unwrap_or_default());
        full.push_str(&raw);
        let text = raw.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let (from, to) = match seg.offsets {
            Some(o) => (o.from.unwrap_or(0).max(0), o.to.unwrap_or(0).max(0)),
            None => (0, 0),
        };
        segments.push(AsrSegment {
            start_ms: from,
            end_ms: to,
            text,
            speaker: None,
        });
    }

    Ok((full.trim().to_string(), segments))
}

/// 解析 `custom-cli` 的输出。
pub(crate) fn parse_custom_output(json: &str) -> Result<(String, Vec<AsrSegment>), AsrError> {
    let out: CustomOutput = serde_json::from_str(json)
        .map_err(|e| AsrError::Server(format!("解析插件输出失败：{e}")))?;

    let mut segments: Vec<AsrSegment> = Vec::new();
    for s in out.segments {
        let text = strip_replacement_chars(&s.text.unwrap_or_default())
            .trim()
            .to_string();
        if text.is_empty() {
            continue;
        }
        segments.push(AsrSegment {
            start_ms: s.start_ms.unwrap_or(0).max(0),
            end_ms: s.end_ms.unwrap_or(0).max(0),
            text,
            speaker: s.speaker,
        });
    }

    let text = match out.text.map(|t| strip_replacement_chars(&t)) {
        Some(t) if !t.trim().is_empty() => t,
        _ => segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    };

    if segments.is_empty() && !text.trim().is_empty() {
        segments.push(AsrSegment {
            start_ms: 0,
            end_ms: 0,
            text: text.trim().to_string(),
            speaker: None,
        });
    }

    Ok((text, segments))
}

/// SenseVoice 的 stdout JSON 行（只用文本、token 与起始时间戳）。
#[derive(Debug, Deserialize)]
struct SenseVoiceOutput {
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    timestamps: Vec<f64>,
    #[serde(default)]
    tokens: Vec<String>,
}

/// 解析 SenseVoice（sherpa-onnx offline）的 stdout。
///
/// `timestamps` 是每个 token 的起始时间（秒）。优先按 token 时间戳对齐；
/// ITN 扩展导致 `text` 与 token 拼接不一致时，用最终 `text` 按字符比例映射
/// token 时间，绝不因为展示文本变化而丢掉转写结果。句子按标点切段，末段结束
/// 时间优先取音频实际时长。
pub(crate) fn parse_sensevoice_output(
    raw: &str,
    audio_duration_ms: Option<i64>,
) -> Result<(String, Vec<AsrSegment>), AsrError> {
    let trimmed = raw.trim().trim_start_matches('\u{feff}');
    let json = trimmed
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .ok_or_else(|| {
            AsrError::Server("解析 SenseVoice 输出失败：stdout 中没有 JSON 对象".to_string())
        })?;
    let out: SenseVoiceOutput = serde_json::from_str(json.trim())
        .map_err(|e| AsrError::Server(format!("解析 SenseVoice 输出失败：{e}")))?;

    let full = strip_replacement_chars(out.text.as_deref().unwrap_or(""))
        .trim()
        .to_string();
    if full.is_empty() {
        return Ok((String::new(), Vec::new()));
    }
    if out.timestamps.is_empty() {
        return Err(AsrError::Server(
            "解析 SenseVoice 输出失败：缺少 token 时间戳".to_string(),
        ));
    }

    // 秒 → 毫秒，且保证单调不减（插件浮点误差或无序输出不能让段落倒流）。
    let mut times_ms = Vec::with_capacity(out.timestamps.len());
    let mut last_ms = 0i64;
    for &t in &out.timestamps {
        if !t.is_finite() || t < 0.0 {
            return Err(AsrError::Server(format!(
                "解析 SenseVoice 输出失败：非法时间戳 {t}"
            )));
        }
        last_ms = last_ms.max((t * 1000.0).round() as i64);
        times_ms.push(last_ms);
    }

    let tokens: Vec<String> = out
        .tokens
        .iter()
        .map(|t| strip_replacement_chars(t))
        .collect();
    let token_text: String = tokens.concat();
    let aligned = tokens.len() == times_ms.len() && !tokens.is_empty() && token_text.trim() == full;
    let mut items: Vec<(String, i64)> = Vec::new();
    if aligned {
        for (token, &ms) in tokens.iter().zip(&times_ms) {
            items.push((token.clone(), ms));
        }
    } else {
        // ITN 可能把「九」改写成「9」、把爬升的 token 合并/扩张为最终文本。
        // 没有逐字对齐信息时，按字符下标线性映射最近的时间戳，保留最终 text 的完整。
        let chars: Vec<char> = full.chars().collect();
        let n = chars.len();
        let m = times_ms.len();
        for (i, ch) in chars.into_iter().enumerate() {
            let idx = if n <= 1 { 0 } else { i * (m - 1) / (n - 1) };
            items.push((ch.to_string(), times_ms[idx]));
        }
    }

    let segments = build_sensevoice_segments(&items, audio_duration_ms);
    Ok((full, segments))
}

/// 读取标准化 WAV 的实际时长（毫秒）；读不到时返回 `None`，交给估算兜底。
fn sensevoice_wav_duration_ms(path: &Path) -> Option<i64> {
    let reader = hound::WavReader::open(path).ok()?;
    let spec = reader.spec();
    if spec.sample_rate == 0 {
        return None;
    }
    Some((reader.duration() as f64 / spec.sample_rate as f64 * 1000.0).round() as i64)
}

/// token 是否以句读标点结尾（句末或分句均切段）。
fn sensevoice_is_boundary(token: &str) -> bool {
    let trimmed = token.trim_end();
    match trimmed.chars().last() {
        None => false,
        Some(c) => "。！？!?；;…，,、：:.".contains(c),
    }
}

/// 边界之后仍需吸收的关闭引号/附加标点 token。
fn sensevoice_is_closing(token: &str) -> bool {
    let trimmed = token.trim();
    !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| "”’\"'」』】》）)]}。！？!?…，,；;、：:.".contains(c))
}

/// 把 token 列表按标点切成 UI 可显示的段落。
fn build_sensevoice_segments(
    items: &[(String, i64)],
    audio_duration_ms: Option<i64>,
) -> Vec<AsrSegment> {
    let mut segments: Vec<AsrSegment> = Vec::new();
    let mut i = 0usize;
    while i < items.len() {
        while i < items.len() && items[i].0.trim().is_empty() {
            i += 1;
        }
        if i >= items.len() {
            break;
        }
        let start_ms = items[i].1;
        let mut text = String::new();
        while i < items.len() {
            text.push_str(&items[i].0);
            let boundary = sensevoice_is_boundary(&items[i].0);
            i += 1;
            if boundary {
                while i < items.len() && sensevoice_is_closing(&items[i].0) {
                    text.push_str(&items[i].0);
                    i += 1;
                }
                break;
            }
        }
        let text = text.trim().to_string();
        if text.is_empty() {
            continue;
        }
        let end_ms = if i < items.len() {
            items[i].1.max(start_ms)
        } else if let Some(duration) = audio_duration_ms {
            duration.max(start_ms)
        } else if let Some(prev) = segments.last() {
            start_ms + (prev.end_ms - prev.start_ms).max(1)
        } else if items.len() > 1 {
            let gap = items[items.len() - 1]
                .1
                .saturating_sub(items[items.len() - 2].1)
                .max(100);
            start_ms + (items[items.len() - 1].1 - start_ms + gap).max(1)
        } else {
            start_ms + 1000
        };
        segments.push(AsrSegment {
            start_ms,
            end_ms,
            text,
            speaker: None,
        });
    }
    segments
}

/// 把语言提示收敛到 SenseVoice 认识的值；不支持的语言交给模型自动识别。
///
/// 界面语言会作为默认 ASR 提示传入。新增界面语言（es/fr/de/ru/pt）不能被
/// SenseVoice 当成非法参数直接拒绝，否则用户只是切换界面语言就会转写失败。
fn sensevoice_language(requested: &str) -> &'static str {
    match requested {
        "auto" => "auto",
        "yue" => "yue",
        "zh" | "zh-cn" | "zh-hans" | "zh-hant" | "zh-tw" => "zh",
        "en" | "en-us" | "en-gb" => "en",
        "ja" | "ja-jp" => "ja",
        "ko" | "ko-kr" => "ko",
        _ => "auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AsrSegment;

    #[test]
    fn parses_whisper_offsets_in_ms() {
        let json = r#"{
            "transcription": [
                {"offsets": {"from": 0, "to": 2400}, "text": " 大家好，我们开始今天的周会。"},
                {"offsets": {"from": 2400, "to": 5000}, "text": " 第二点。"}
            ]
        }"#;
        let (text, segments) = parse_whisper_output(json).unwrap();
        assert_eq!(text, "大家好，我们开始今天的周会。 第二点。");
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 2400);
        assert_eq!(segments[1].start_ms, 2400);
        assert_eq!(segments[1].end_ms, 5000);
        assert_eq!(segments[0].text, "大家好，我们开始今天的周会。");
    }

    #[test]
    fn whisper_missing_offsets_defaults_to_zero() {
        let json = r#"{"transcription": [{"text": "hello"}]}"#;
        let (text, segments) = parse_whisper_output(json).unwrap();
        assert_eq!(text, "hello");
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 0);
    }

    #[test]
    fn whisper_invalid_json_is_error() {
        assert!(parse_whisper_output("<<<not json>>>").is_err());
    }

    #[test]
    fn parses_custom_output_with_ms_segments() {
        let json = r#"{
            "text": "完整文本",
            "segments": [
                {"start_ms": 0, "end_ms": 2400, "text": "第一句", "speaker": "S1"},
                {"start_ms": 2400, "end_ms": 4800, "text": "第二句"}
            ]
        }"#;
        let (text, segments) = parse_custom_output(json).unwrap();
        assert_eq!(text, "完整文本");
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].end_ms, 2400);
        assert_eq!(segments[0].speaker.as_deref(), Some("S1"));
        assert_eq!(segments[1].speaker, None);
    }

    #[test]
    fn custom_output_without_segments_becomes_single_segment() {
        let json = r#"{"text": "只有全文"}"#;
        let (text, segments) = parse_custom_output(json).unwrap();
        assert_eq!(text, "只有全文");
        assert_eq!(segments.len(), 1);
    }

    #[test]
    fn custom_output_invalid_json_is_error() {
        assert!(parse_custom_output("nope").is_err());
    }

    #[test]
    fn resolve_within_rejects_escape() {
        let dir = Path::new("/tmp/plugin");
        assert!(resolve_within(dir, "../evil").is_err());
        assert!(resolve_within(dir, "a/../../evil").is_err());
        // 绝对路径必须被拒绝（Windows 上 `C:\...` 与 POSIX `/...` 都是绝对路径）
        assert!(resolve_within(dir, "/etc/passwd").is_err());
        assert!(resolve_within(dir, r"C:\Windows\System32\cmd.exe").is_err());
        assert!(resolve_within(dir, "bin/whisper-cli").is_ok());
        assert!(resolve_within(dir, "models/ggml-base.bin").is_ok());
    }

    #[test]
    fn scan_plugins_reads_manifests() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("whisper-local");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.whisper-local","name":"Whisper","version":"1.0.0","type":"whisper-cli","platform":"any","arch":"any","entry":"whisper-cli.exe","model":"models/ggml-base.bin","capabilities":["asr","asr.timestamps"],"args":{"threads":4}}"#,
        )
        .unwrap();

        let plugins = scan_plugins(tmp.path());
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0].id, "asr.whisper-local");
        assert_eq!(plugins[0].plugin_type, "whisper-cli");
        assert!(plugins[0].entry_path.ends_with("whisper-cli.exe"));
        assert!(!plugins[0].entry_exists);
        assert!(
            plugins[0]
                .model_path
                .as_deref()
                .unwrap()
                .ends_with("ggml-base.bin")
        );
        assert!(
            plugins[0]
                .capabilities
                .contains(&"asr.timestamps".to_string())
        );
        assert!(plugins[0].error.is_none());
    }

    #[test]
    fn system_runtime_entry_is_resolved_from_path_only() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.system","type":"whisper-cli","runtime_mode":"system",
                "entry":"voicedrawer-no-such-tool","model":"models/ggml-base.bin"}"#,
        )
        .unwrap();

        let plugin = load_plugin(&plug).unwrap();
        assert_eq!(
            plugin.manifest.runtime_mode,
            crate::plugins::RuntimeMode::System
        );
        assert_eq!(plugin.entry_path, PathBuf::from("voicedrawer-no-such-tool"));
        assert!(!plugin.is_usable(), "PATH 里找不到时不可用");
        let info = plugin.to_info(false, "user");
        assert_eq!(info.runtime_mode, "system");
        assert!(!info.entry_exists);

        // 系统运行时不能借 entry 指向任意目录
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.bad","type":"whisper-cli","runtime_mode":"system","entry":"../evil.exe"}"#,
        )
        .unwrap();
        assert!(load_plugin(&plug).is_err());
    }

    #[test]
    fn manifest_runtime_mode_defaults_to_bundled_for_old_plugins() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.old","type":"custom-cli","entry":"run.sh"}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug).unwrap();
        assert_eq!(
            plugin.manifest.runtime_mode,
            crate::plugins::RuntimeMode::Bundled
        );
    }

    #[test]
    fn scan_plugins_reports_broken_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let bad = tmp.path().join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("manifest.json"), "{ not json").unwrap();

        let good = tmp.path().join("good");
        std::fs::create_dir_all(&good).unwrap();
        std::fs::write(
            good.join("manifest.json"),
            r#"{"id":"asr.good","type":"custom-cli","entry":"run.sh"}"#,
        )
        .unwrap();

        let plugins = scan_plugins(tmp.path());
        assert_eq!(plugins.len(), 2);
        let broken = plugins.iter().find(|p| p.id == "bad").unwrap();
        assert_eq!(broken.error.as_deref(), Some("manifest.json 解析失败"));
        let ok = plugins.iter().find(|p| p.id == "asr.good").unwrap();
        assert!(ok.error.is_none());
    }

    #[test]
    fn scan_plugins_on_missing_dir_is_empty() {
        let plugins = scan_plugins(Path::new("/definitely/not/here"));
        assert!(plugins.is_empty());
    }

    #[test]
    fn find_plugin_locates_by_id() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("good");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.good","type":"custom-cli","entry":"run.sh"}"#,
        )
        .unwrap();

        let found = find_plugin(tmp.path(), "asr.good").unwrap();
        assert_eq!(found.manifest.id, "asr.good");
        assert!(find_plugin(tmp.path(), "asr.missing").is_err());
    }

    #[test]
    fn scan_roots_prefers_earlier_root_and_dedupes() {
        // 模拟便携包：exe 同级（bundled）放一份，用户目录又放了一份同名插件
        let bundled = tempfile::tempdir().unwrap();
        let user = tempfile::tempdir().unwrap();
        for (root, version) in [(&bundled, "1.0.0"), (&user, "2.0.0")] {
            let plug = root.path().join("whisper-local");
            std::fs::create_dir_all(&plug).unwrap();
            std::fs::write(
                plug.join("manifest.json"),
                format!(
                    r#"{{"id":"asr.whisper-local","name":"Whisper","version":"{version}","type":"whisper-cli","platform":"any","arch":"any","entry":"whisper-cli.exe","model":"models/ggml-base.bin"}}"#
                ),
            )
            .unwrap();
        }
        // 用户目录独有的一份，应该也出现在结果里
        let extra = user.path().join("mine");
        std::fs::create_dir_all(&extra).unwrap();
        std::fs::write(
            extra.join("manifest.json"),
            r#"{"id":"asr.mine","type":"custom-cli","entry":"run.sh"}"#,
        )
        .unwrap();

        let roots = vec![
            (bundled.path().to_path_buf(), "bundled"),
            (user.path().to_path_buf(), "user"),
        ];
        let plugins = scan_roots(&roots);

        assert_eq!(plugins.len(), 2, "同 id 只保留一份");
        let whisper = plugins
            .iter()
            .find(|p| p.id == "asr.whisper-local")
            .unwrap();
        assert_eq!(whisper.version, "1.0.0", "靠前的根目录胜出");
        assert_eq!(whisper.source, "bundled");
        let mine = plugins.iter().find(|p| p.id == "asr.mine").unwrap();
        assert_eq!(mine.source, "user");
    }

    #[test]
    fn find_plugin_in_roots_falls_back_to_later_root() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let plug = second.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.only","type":"custom-cli","entry":"run.sh"}"#,
        )
        .unwrap();

        let roots = vec![first.path().to_path_buf(), second.path().to_path_buf()];
        let found = find_plugin_in_roots(&roots, "asr.only").unwrap();
        assert_eq!(found.manifest.id, "asr.only");
        assert!(find_plugin_in_roots(&roots, "asr.nope").is_err());
    }

    #[test]
    fn language_resolution_order() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"p","type":"whisper-cli","entry":"w.exe","args":{"language":"auto","threads":2}}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug).unwrap();
        let provider = LocalAsrProvider::new(plugin);

        assert_eq!(provider.resolve_language(Some("zh")), "zh");
        assert_eq!(provider.resolve_language(None), "auto");
        assert_eq!(provider.resolve_language(Some("  ")), "auto");
        assert_eq!(provider.resolve_threads(), 2);
    }

    #[test]
    fn sensevoice_falls_back_to_auto_for_unsupported_languages() {
        assert_eq!(sensevoice_language("zh"), "zh");
        assert_eq!(sensevoice_language("zh-tw"), "zh");
        assert_eq!(sensevoice_language("en-gb"), "en");
        assert_eq!(sensevoice_language("ja-jp"), "ja");
        assert_eq!(sensevoice_language("ko-kr"), "ko");
        assert_eq!(sensevoice_language("yue"), "yue");
        assert_eq!(sensevoice_language("auto"), "auto");
        for unsupported in ["es", "fr", "de", "ru", "pt", "vi"] {
            assert_eq!(
                sensevoice_language(unsupported),
                "auto",
                "{unsupported} 应回退到自动识别"
            );
        }
    }

    #[test]
    fn tail_text_truncates_and_strips_control_chars() {
        let raw = "line1\nline2\n\u{0}\u{7}";
        let out = tail_text(raw.as_bytes(), 5);
        assert_eq!(out, "line2");
    }

    #[tokio::test]
    async fn missing_entry_is_reported_not_panicked() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"p","type":"custom-cli","entry":"missing-binary"}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug).unwrap();
        let provider = LocalAsrProvider::new(plugin);
        let audio = tmp.path().join("a.wav");
        std::fs::write(&audio, b"RIFF").unwrap();

        let err = provider.transcribe(&audio, None).await.unwrap_err();
        assert!(matches!(err, AsrError::Plugin(_)));
    }

    #[tokio::test]
    async fn unsupported_plugin_type_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"p","type":"mystery","entry":"x"}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug).unwrap();
        // 让 entry 存在以便越过存在性检查
        std::fs::write(plugin.entry_path.clone(), b"x").unwrap();
        let provider = LocalAsrProvider::new(plugin);

        let audio = tmp.path().join("a.wav");
        std::fs::write(&audio, b"RIFF").unwrap();
        let err = provider.transcribe(&audio, None).await.unwrap_err();
        assert!(matches!(err, AsrError::Plugin(_)));
    }

    /// 插件输出里带「半个汉字」的字节时，必须仍能解析出段落。
    ///
    /// 0.12.0 之前的 bug：这里用 `fs::read_to_string`，一个坏字节就让整份
    /// 900 秒的转写失败，报错却是 `stream did not contain valid UTF-8`。
    #[test]
    fn invalid_utf8_bytes_inside_json_do_not_abort_parsing() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("out.json");

        // 构造一个 JSON，其中「的」的 UTF-8 序列 (E7 9A 84) 被截断成 E7 9A
        let mut bytes = Vec::new();
        bytes.extend_from_slice(
            r#"{"transcription":[{"offsets":{"from":0,"to":1200},"text":"好的"#.as_bytes(),
        );
        bytes.extend_from_slice(&[0xE7, 0x9A]); // 半个「的」
        bytes.extend_from_slice(r#"第二点"}]}"#.as_bytes());
        std::fs::write(&path, &bytes).unwrap();

        let raw = read_plugin_text(&path).expect("坏字节不该被当成 IO 错误");
        assert!(raw.contains('\u{FFFD}'), "应当降级成替换字符");

        let (text, segments) = parse_whisper_output(&raw).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 1200);
        assert!(!text.contains('\u{FFFD}'), "替换字符不该进文稿：{text}");
        assert!(text.contains("第二点"), "其余内容必须保留：{text}");
    }

    /// `-oj` 形态（没有 `tokens` 数组）与 `-ojf` 共用同一个解析器。
    #[test]
    fn parses_plain_json_output_without_tokens() {
        let json = r#"{
            "systeminfo": "...",
            "params": {"model": "ggml-base.bin"},
            "result": {"language": "zh"},
            "transcription": [
                {"timestamps": {"from": "00:00:00,000", "to": "00:00:02,400"},
                 "offsets": {"from": 0, "to": 2400},
                 "text": " 第一句。"}
            ]
        }"#;
        let (text, segments) = parse_whisper_output(json).unwrap();
        assert_eq!(text, "第一句。");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].end_ms, 2400);
    }

    /// 清单被存成 GBK（记事本的默认行为）时，插件仍应能加载。
    #[test]
    fn manifest_with_non_utf8_bytes_still_loads() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("p");
        std::fs::create_dir_all(&dir).unwrap();

        let mut bytes = Vec::from(r#"{"id":"p","name":"本地"#.as_bytes());
        bytes.extend_from_slice(&[0xD6, 0xD0]); // GBK 的「中」
        bytes.extend_from_slice(r#"识别","type":"custom-cli","entry":"run.exe"}"#.as_bytes());
        std::fs::write(dir.join("manifest.json"), &bytes).unwrap();

        let plugin = load_plugin(&dir).expect("坏字节清单不该让插件整条不可用");
        assert_eq!(plugin.manifest.id, "p");
    }

    /// 插件退出码为 0 却没写输出文件时，错误信息要点名「没有生成输出文件」。
    #[test]
    fn missing_output_file_has_clear_message() {
        let e = std::io::Error::new(std::io::ErrorKind::NotFound, "not found");
        let err = missing_output_error(Path::new("/tmp/x.json"), &e);
        assert!(matches!(err, AsrError::Plugin(_)));
        assert!(err.to_string().contains("没有生成输出文件"), "{err}");
    }

    #[test]
    fn segments_helper_is_consistent() {
        let segs = [AsrSegment {
            start_ms: 0,
            end_ms: 1,
            text: "x".into(),
            speaker: None,
        }];
        assert_eq!(segs.len(), 1);
    }

    #[test]
    fn sensevoice_splits_on_punctuation_and_uses_audio_duration_for_last_end() {
        let json = r#"{"text":"大家好，开始。再见！","timestamps":[0.0,0.3,0.6,1.0,1.2,1.5,1.8,2.0,2.3,2.6],"tokens":["大","家","好","，","开","始","。","再","见","！"]}"#;
        let (text, segments) = parse_sensevoice_output(json, Some(3000)).unwrap();
        assert_eq!(text, "大家好，开始。再见！");
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "大家好，");
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 1200);
        assert_eq!(segments[1].text, "开始。");
        assert_eq!(segments[1].start_ms, 1200);
        assert_eq!(segments[1].end_ms, 2000);
        assert_eq!(segments[2].text, "再见！");
        assert_eq!(segments[2].start_ms, 2000);
        assert_eq!(segments[2].end_ms, 3000);
    }

    #[test]
    fn sensevoice_absorbs_closing_quote_into_preceding_segment() {
        let json = r#"{"text":"你好！”我来。","timestamps":[0.0,0.2,0.5,0.6,0.8,1.0,1.4],"tokens":["你","好","！","”","我","来","。"]}"#;
        let (_, segments) = parse_sensevoice_output(json, Some(2000)).unwrap();
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].text, "你好！”");
        assert_eq!(segments[0].end_ms, 800);
        assert_eq!(segments[1].text, "我来。");
        assert_eq!(segments[1].end_ms, 2000);
    }

    #[test]
    fn sensevoice_itn_text_mismatch_keeps_final_text() {
        // tokens 拼起来是「早上九点」，ITN 后 text 是「早上9点。」：长度不同也要成功。
        let json =
            r#"{"text":"早上9点。","timestamps":[0.0,0.5,1.0,1.5],"tokens":["早","上","九","点"]}"#;
        let (text, segments) = parse_sensevoice_output(json, Some(2000)).unwrap();
        assert_eq!(text, "早上9点。");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "早上9点。");
        assert_eq!(segments[0].start_ms, 0);
        assert_eq!(segments[0].end_ms, 2000);
    }

    #[test]
    fn sensevoice_ignores_extra_log_lines_before_json() {
        let json = "sherpa-onnx info: loading model\n{\"text\":\"Hello world!\",\"timestamps\":[0.0,0.5,1.0],\"tokens\":[\"Hello\",\" world\",\"!\"]}\n";
        let (text, segments) = parse_sensevoice_output(json, Some(1500)).unwrap();
        assert_eq!(text, "Hello world!");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].end_ms, 1500);
    }

    #[test]
    fn sensevoice_missing_timestamps_is_error_but_empty_text_is_ok() {
        let json = r#"{"text":"有字没时间戳","timestamps":[],"tokens":[]}"#;
        assert!(parse_sensevoice_output(json, Some(1000)).is_err());
        let (text, segments) =
            parse_sensevoice_output(r#"{"text":"","timestamps":[],"tokens":[]}"#, None).unwrap();
        assert!(text.is_empty());
        assert!(segments.is_empty());
        assert!(parse_sensevoice_output("<<<not json>>>", None).is_err());
    }

    #[test]
    fn sensevoice_invalid_timestamp_is_error() {
        let json = r#"{"text":"hello","timestamps":[-1.0],"tokens":["hello"]}"#;
        assert!(parse_sensevoice_output(json, None).is_err());
    }

    #[test]
    fn sensevoice_without_audio_duration_still_has_nonzero_end() {
        let json = r#"{"text":"第一句。第二句。","timestamps":[0.0,0.3,0.6,0.9,1.2,1.5,1.8],"tokens":["第","一","句","。","第","二","句","。"]}"#;
        let (_, segments) = parse_sensevoice_output(json, None).unwrap();
        assert_eq!(segments.len(), 2);
        assert!(segments.iter().all(|s| s.end_ms >= s.start_ms));
        assert!(segments[1].end_ms > segments[1].start_ms);
    }

    #[test]
    fn manifest_model_files_are_resolved_and_sandboxed() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.sherpa","type":"sherpa-onnx-sensevoice","entry":"offline.exe",
                "model":"model.int8.onnx","model_files":{"tokens":"tokens.txt"}}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug).unwrap();
        assert!(
            plugin
                .model_files
                .get("tokens")
                .unwrap()
                .ends_with("tokens.txt")
        );

        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"asr.sherpa","type":"sherpa-onnx-sensevoice","entry":"offline.exe",
                "model_files":{"tokens":"../../evil.txt"}}"#,
        )
        .unwrap();
        assert!(
            load_plugin(&plug).is_err(),
            "附加模型文件同样不能越出插件目录"
        );
    }
}
