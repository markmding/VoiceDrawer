//! VoiceDrawer · 声屉 —— 本地 embedding 插件（llama.cpp · llama-server 常驻模式）
//!
//! 插件布局（与本地 ASR 插件同一套根目录优先级）：
//! ```text
//! {exe 同级或数据目录}/plugins/embedding/<id>/
//! ├── manifest.json
//! ├── llama-server(.exe)
//! ├── *.dll
//! └── models/*.gguf
//! ```
//!
//! # 运行方式
//!
//! 主程序**托管** `llama-server` 子进程：
//!
//! - 首次需要 embedding 时启动 server（`--embedding` 专用模式 + `--pooling`
//!   + `--sleep-idle-seconds 180` 空闲自动休眠，休眠后内存占用归零）；
//! - embedding 请求走 **OpenAI 兼容的 `POST /v1/embeddings`**；
//! - 成功请求视为健康证明：`embed` 直接走全局句柄里同 `model_id` 的 server 基址，
//!   不再每次先做 `GET /v1/models` 健康探测；
//! - 只有请求连接失败（server 已死/休眠被系统杀掉）才进入恢复路径：持启动锁探测，
//!   死了则重启并重试一次；模型切换（manifest 的 `model_id` 变化）时重启；
//! - HTTP 客户端进程内复用（连接池共享），不随每次 `embed` 重建；
//! - 主程序退出时 `stop_all_servers()`（`lib.rs` 的窗口关闭钩子）。
//!
//! 对比旧的一次性 `llama-embedding` 批处理：模型只加载一次，重建索引
//! 与问答都不再付冷启动代价；代价是多了一个托管的进程。
//!
//! # 安全
//!
//! - server 只监听 `127.0.0.1` 随机端口，不写任何密钥；
//! - 路径含非 ASCII 时直接报可操作错误（llama.cpp 对宽字符路径支持不稳）；
//! - server 的 stdout/stderr 写进临时日志文件（失败时诊断可读）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::kb::chunk::CHUNKER_VERSION;
use crate::plugin::resolve_within;
use crate::plugins::RuntimeMode;

use super::EmbeddingError;
use super::EmbeddingProvider;

/// 进程级全局 server 句柄（插件 id → 运行中的 server）。
///
/// `LocalEmbeddingProvider` 由 `build_embedder` 按需重建（每次 kb_rebuild /
/// kb_ask / kb_test），server 必须跨这些实例共享，否则每次调用都重启
/// 进程、常驻模式失去意义。
static SERVERS: std::sync::LazyLock<Mutex<HashMap<String, ArcServer>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

/// 进程级复用的 HTTP 客户端。
///
/// 旧实现每次 `ensure_server` 都新建 `reqwest::Client`（新连接池/新 TLS 上下文），
/// 高频 embed 下反复分配；单例客户端通过 `embed_batch` 的请求级 `.timeout()`
/// 保留原有超时语义，连接池跨调用复用。
static HTTP_CLIENT: std::sync::LazyLock<Result<reqwest::Client, String>> =
    std::sync::LazyLock::new(|| {
        reqwest::Client::builder()
            .build()
            .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))
    });

fn shared_http_client() -> Result<&'static reqwest::Client, EmbeddingError> {
    HTTP_CLIENT
        .as_ref()
        .map_err(|e| EmbeddingError::Network(e.clone()))
}

/// 全局句柄里存什么（不直接放 provider，provider 由调用方按签名构造）
#[derive(Clone)]
pub struct ArcServer {
    pub inner: std::sync::Arc<std::sync::Mutex<Option<LlamaServer>>>,
}

/// 空闲休眠阈值（秒）。休眠后 server 进程仍在但不再占推理内存。
const SLEEP_IDLE_SECONDS: u64 = 180;
/// 健康检查超时
const HEALTH_TIMEOUT: Duration = Duration::from_secs(10);
/// server 启动后等待端口就绪的最长时间（模型加载可能耗时）
const STARTUP_WAIT: Duration = Duration::from_secs(60);

fn default_any() -> String {
    "any".to_string()
}

fn default_max_tokens() -> usize {
    512
}

/// 本地 embedding 插件的 `manifest.json`。
///
/// 与 ASR 清单平行；`entry` / `model` / `model_id` / `dimension` 必填。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingPluginManifest {
    /// 插件唯一 id（形如 `embedding.bge-m3`）
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// 插件类型：目前只支持 `llama-embedding`
    #[serde(rename = "type", default)]
    pub plugin_type: String,
    #[serde(default = "default_any")]
    pub platform: String,
    #[serde(default = "default_any")]
    pub arch: String,
    /// `llama-server` 可执行文件名：`bundled` 时相对插件目录；`system` 时是 PATH 里的命令名
    pub entry: String,
    /// 运行时来源（PRD §5.10）：`system` = 调用系统环境（默认最小包）；
    /// `bundled` = 随包自带（plus 集成包）。缺省 `bundled`，兼容旧清单。
    #[serde(default)]
    pub runtime_mode: RuntimeMode,
    /// 模型文件路径（相对插件目录）
    pub model: String,
    /// 模型标识，写进索引签名。**换模型文件必须改这个值**。
    pub model_id: String,
    /// 向量维度，必须与实际输出一致（bge-m3 = 1024，bge-small = 512）
    pub dimension: usize,
    /// 模型上下文长度（token），用于推导切块上限
    #[serde(default = "default_max_tokens")]
    pub max_tokens: usize,
    #[serde(default)]
    pub capabilities: Vec<String>,
    /// 插件自定义参数（pooling / threads / gpu_layers / ctx_size / normalize）
    #[serde(default)]
    pub args: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub runtime: Option<serde_json::Value>,
    #[serde(default)]
    pub sha256: Option<HashMap<String, serde_json::Value>>,
}

impl EmbeddingPluginManifest {
    fn arg_u64(&self, key: &str) -> Option<u64> {
        let v = self.args.get(key)?;
        if let Some(n) = v.as_u64() {
            return Some(n);
        }
        v.as_str().and_then(|s| s.trim().parse::<u64>().ok())
    }

    fn arg_str(&self, key: &str) -> Option<&str> {
        self.args.get(key).and_then(|v| v.as_str())
    }

    fn arg_i64(&self, key: &str) -> Option<i64> {
        let v = self.args.get(key)?;
        if let Some(n) = v.as_i64() {
            return Some(n);
        }
        v.as_str().and_then(|s| s.trim().parse::<i64>().ok())
    }

    /// 校验必填字段，返回可读错误。
    fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("manifest.id 为空".into());
        }
        if self.plugin_type != "llama-embedding" {
            return Err(format!(
                "不支持的插件类型：{}（仅支持 llama-embedding）",
                self.plugin_type
            ));
        }
        if self.entry.trim().is_empty() {
            return Err("manifest.entry（llama-server 可执行文件名）为空".into());
        }
        if self.model.trim().is_empty() {
            return Err("manifest.model（GGUF 模型路径）为空".into());
        }
        if self.model_id.trim().is_empty() {
            return Err("manifest.model_id 为空（它决定索引签名，不能省略）".into());
        }
        if self.dimension == 0 {
            return Err("manifest.dimension 必须大于 0".into());
        }
        Ok(())
    }
}

/// 已解析的本地 embedding 插件（manifest + 绝对路径）。
#[derive(Debug, Clone)]
pub struct EmbeddingPlugin {
    pub manifest: EmbeddingPluginManifest,
    pub dir: PathBuf,
    pub entry_path: PathBuf,
    pub model_path: Option<PathBuf>,
    /// 来自哪个根目录：`bundled` / `user`
    pub source: String,
}

impl EmbeddingPlugin {
    /// 平台 / 架构是否匹配
    pub fn is_compatible(&self) -> bool {
        crate::asr::platform_matches(&self.manifest.platform)
            && crate::asr::arch_matches(&self.manifest.arch)
    }

    /// 插件是否可用：平台匹配 + 可执行文件存在 + 声明的模型存在
    pub fn is_usable(&self) -> bool {
        self.is_compatible()
            && crate::plugins::entry_exists(&self.entry_path, self.manifest.runtime_mode)
            && self
                .model_path
                .as_ref()
                .map(|p| p.is_file())
                .unwrap_or(true)
    }

    /// 单块最大字符数：由上下文窗口推导，保守取 75%。
    ///
    /// 中文约 1 字 ≈ 1 token，英文约 1 token ≈ 4 字符；按中文保守估算，
    /// 英文只会切得更碎（更安全），不会超限。
    pub fn max_input_chars(&self) -> usize {
        let tokens = self.manifest.max_tokens.max(64);
        (tokens * 3 / 4).clamp(80, 500)
    }

    /// 转换为前端展示用的信息。
    pub fn to_info(&self) -> crate::types::EmbeddingPluginInfo {
        let error = self
            .manifest
            .validate()
            .err()
            .or_else(|| (!self.is_compatible()).then(|| "与当前平台不匹配".to_string()));
        crate::types::EmbeddingPluginInfo {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            version: self.manifest.version.clone(),
            plugin_type: self.manifest.plugin_type.clone(),
            platform: self.manifest.platform.clone(),
            capabilities: self.manifest.capabilities.clone(),
            entry_path: self.entry_path.to_string_lossy().to_string(),
            entry_exists: crate::plugins::entry_exists(
                &self.entry_path,
                self.manifest.runtime_mode,
            ),
            runtime_mode: self.manifest.runtime_mode.as_str().to_string(),
            model_path: self
                .model_path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string()),
            model_exists: self.model_path.as_ref().is_some_and(|p| p.is_file()),
            model_id: self.manifest.model_id.clone(),
            dimension: self.manifest.dimension,
            max_tokens: self.manifest.max_tokens,
            source: self.source.clone(),
            error,
        }
    }
}

/// 插件候选根目录，按优先级从高到低：**exe 同级 `plugins/embedding`** → 数据目录。
pub fn plugin_roots() -> Vec<(PathBuf, &'static str)> {
    crate::plugins::roots(crate::plugins::PluginKind::Embedding)
        .into_iter()
        .map(|r| (r.path, r.source.as_str()))
        .collect()
}

/// 加载单个插件目录。
pub fn load_plugin(dir: &Path, source: &str) -> Result<EmbeddingPlugin, String> {
    let manifest_path = dir.join("manifest.json");
    let raw = crate::plugin::read_text_lossy(&manifest_path)
        .map_err(|e| format!("读取插件清单失败：{e}"))?;
    let manifest: EmbeddingPluginManifest =
        serde_json::from_str(&raw).map_err(|e| format!("插件清单解析失败：{e}"))?;
    manifest.validate()?;

    // 入口按 `runtime_mode` 解析：bundled 在插件目录内；system 在 PATH 里。
    let entry_path = crate::plugins::resolve_entry(dir, &manifest.entry, manifest.runtime_mode)?;
    let model_path = Some(resolve_within(dir, &manifest.model)?);

    Ok(EmbeddingPlugin {
        manifest,
        dir: dir.to_path_buf(),
        entry_path,
        model_path,
        source: source.to_string(),
    })
}

fn scan_dir(dir: &Path, source: &str) -> Vec<EmbeddingPlugin> {
    let mut out = Vec::new();
    for path in crate::plugins::plugin_dirs(dir) {
        if let Ok(plugin) = load_plugin(&path, source) {
            out.push(plugin);
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

/// 扫描全部根目录，同 id 以靠前的根目录为准。
pub fn scan_all_plugins() -> Vec<crate::types::EmbeddingPluginInfo> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for (dir, source) in plugin_roots() {
        for plugin in scan_dir(&dir, source) {
            if seen.contains(&plugin.manifest.id) {
                continue;
            }
            seen.push(plugin.manifest.id.clone());
            out.push(plugin.to_info());
        }
    }
    out
}

/// 按配置解析要用的插件。
///
/// - `preferred` 非空：必须能找到该 id 且可用，否则报错（用户明确选了就不能悄悄换）
/// - `preferred` 为空：取第一个可用插件
pub fn resolve_plugin(preferred: Option<&str>) -> Result<EmbeddingPlugin, String> {
    let preferred = preferred.map(str::trim).filter(|s| !s.is_empty());

    let mut available: Vec<EmbeddingPlugin> = Vec::new();
    for (dir, source) in plugin_roots() {
        for plugin in scan_dir(&dir, source) {
            if available
                .iter()
                .any(|p| p.manifest.id == plugin.manifest.id)
            {
                continue;
            }
            available.push(plugin);
        }
    }

    if available.is_empty() {
        let searched: Vec<String> = plugin_roots()
            .iter()
            .map(|(d, _)| d.display().to_string())
            .collect();
        return Err(format!(
            "没有找到本地向量插件。请把 llama.cpp 的 llama-server 与 GGUF 模型放进 \
             plugins/embedding/<id>/，搜索路径：{}",
            searched.join("；")
        ));
    }

    if let Some(id) = preferred {
        let plugin = available
            .into_iter()
            .find(|p| p.manifest.id == id)
            .ok_or_else(|| format!("未找到向量插件：{id}"))?;
        if !plugin.is_usable() {
            return Err(format!(
                "向量插件 {id} 不可用：可执行文件{}，模型{}",
                if crate::plugins::entry_exists(&plugin.entry_path, plugin.manifest.runtime_mode) {
                    "存在"
                } else {
                    "缺失"
                },
                match &plugin.model_path {
                    Some(p) if p.is_file() => "存在",
                    Some(_) => "缺失",
                    None => "未声明",
                }
            ));
        }
        return Ok(plugin);
    }

    available
        .into_iter()
        .find(|p| p.is_usable())
        .ok_or_else(|| "找到向量插件，但没有一个可用（缺可执行文件或模型）".to_string())
}

// ─────────────────────────── llama-server 生命周期 ───────────────────────────

/// 一个运行中的（或刚启动的）`llama-server` 子进程。
#[derive(Clone)]
pub struct LlamaServer {
    /// 监听地址 `127.0.0.1:<port>`
    pub host: String,
    /// 该 server 服务的模型标识（manifest.model_id）
    pub model_id: String,
    pub pid: Option<u32>,
}

/// 分配一个未被占用的本地端口（10000–60000 区间内找 50 个连续可用端口中的一个）。
fn pick_free_port() -> Result<u16, String> {
    use std::net::{Ipv4Addr, SocketAddr, TcpListener};
    for base in 10_000..60_000u16 {
        let port = base % 50_000;
        let candidate: u16 = 10_000 + port;
        let addr: SocketAddr = (Ipv4Addr::LOCALHOST, candidate).into();
        if TcpListener::bind(addr).is_ok() {
            return Ok(candidate);
        }
    }
    Err("没有可用的本地端口".into())
}

/// 启动一个 `llama-server` 子进程并等待端口就绪。
///
/// 返回运行中的 server 信息；启动失败时报出可操作错误（含 stderr 尾部）。
pub fn start_server(plugin: &EmbeddingPlugin) -> Result<LlamaServer, String> {
    let entry = &plugin.entry_path;
    let model = plugin.model_path.as_ref().ok_or_else(|| {
        format!(
            "插件 {} 未配置模型文件（manifest.model）",
            plugin.manifest.id
        )
    })?;

    // llama.cpp 在 Windows 上对非 ASCII 路径支持不稳，直接报可操作错误
    for (label, path) in [("可执行文件", entry), ("模型", model)] {
        if !path.to_string_lossy().is_ascii() {
            return Err(format!(
                "{}路径含非 ASCII 字符，llama.cpp 可能无法打开：{}\n\
                 请把插件放到 exe 同级 plugins/embedding（纯英文路径），\
                 或把数据目录换到纯英文路径（环境变量 VOICEDRAWER_DATA_DIR）",
                label,
                path.display()
            ));
        }
    }

    let port = pick_free_port()?;
    let host = format!("127.0.0.1:{port}");

    // server 的 stdout/stderr 写进**临时日志文件**（而不是管道）：
    // 一是失败时诊断信息不会丢，二是管道写满会卡死子进程（llama-server
    // 启动期输出较多），文件没有这个问题。
    let log_dir = std::env::temp_dir().join("voicedrawer");
    let _ = std::fs::create_dir_all(&log_dir);
    let log_path = log_dir.join(format!("llama-server-{}.log", std::process::id()));
    let log_file = std::fs::File::create(&log_path)
        .map_err(|e| format!("创建 server 日志失败（{}）：{e}", log_path.display()))?;

    let pooling = plugin
        .manifest
        .arg_str("pooling")
        .unwrap_or("mean")
        .to_string();
    let threads = plugin
        .manifest
        .arg_u64("threads")
        .filter(|n| *n > 0)
        .map(|n| n.to_string())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get().to_string())
                .unwrap_or_else(|_| "4".into())
        });
    let gpu_layers = plugin.manifest.arg_u64("gpu_layers").unwrap_or(0);
    let ctx_size = plugin.manifest.arg_u64("ctx_size").unwrap_or(4096);
    // `--embd-normalize` 默认 2（欧氏归一化）；-1 表示关闭
    let normalize = plugin.manifest.arg_i64("normalize").unwrap_or(2);

    let mut cmd = std::process::Command::new(entry);
    crate::proc::silent(&mut cmd);
    cmd.arg("--host")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("-m")
        .arg(model)
        .arg("--embedding")
        .arg("--pooling")
        .arg(&pooling)
        .arg("-t")
        .arg(&threads)
        .arg("-ngl")
        .arg(gpu_layers.to_string())
        .arg("-c")
        .arg(ctx_size.to_string())
        .arg("--embd-normalize")
        .arg(normalize.to_string())
        .arg("--sleep-idle-seconds")
        .arg(SLEEP_IDLE_SECONDS.to_string())
        .stdout(std::process::Stdio::from(
            log_file.try_clone().map_err(|e| e.to_string())?,
        ))
        .stderr(std::process::Stdio::from(log_file));
    let child = cmd
        .spawn()
        .map_err(|e| format!("启动 llama-server 失败（{entry:?}）：{e}"))?;
    let pid = child.id();
    // 登记 PID：主程序退出时统一终止，避免 llama-server 残留。
    crate::proc::register_child(pid);
    // drop child 句柄：子进程继续运行，需要时按 pid 终止
    drop(child);

    // 轮询等待端口就绪（模型加载期间 /v1/models 返回 503 或连不上）。
    // 用**阻塞** HTTP 探测：本函数运行在后台线程里（ensure_server 的 oneshot
    // spawn），阻塞是安全的。
    fn probe(host: &str) -> bool {
        blocking_probe(&format!("http://{host}/v1/models"))
    }

    let deadline = std::time::Instant::now() + STARTUP_WAIT;
    let mut ready = false;
    while std::time::Instant::now() < deadline {
        // 端口没起来前，server 可能还在加载模型（正常）；
        // 但也要能读到日志文件判断是否已经退出。
        if probe(&host) {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if !ready {
        // 停掉（可能没起来，也可能卡住）
        stop_server(&LlamaServer {
            host: host.clone(),
            model_id: String::new(),
            pid: Some(pid),
        });
        let log = std::fs::read_to_string(&log_path).unwrap_or_default();
        let tail: String = log
            .chars()
            .rev()
            .take(2000)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        return Err(format!(
            "llama-server 在 {} 秒内未就绪（模型加载过慢或启动失败）。日志尾部（{}）：{}",
            STARTUP_WAIT.as_secs(),
            log_path.display(),
            tail
        ));
    }

    Ok(LlamaServer {
        host,
        model_id: plugin.manifest.model_id.clone(),
        pid: Some(pid),
    })
}

/// 阻塞式 HTTP GET 探测（后台线程用，不走 reqwest 的 async 客户端）。
///
/// 发一个最小的 `GET` 请求读状态行，`200` 即视为 server 活着。
/// 连接、写入、读取共用同一个 `timeout` 截止时间：本地 server 卡死/半开连接时
/// 不会把探测线程或调用方无限拖住。不依赖 curl / PowerShell，三平台通用。
fn blocking_probe(url: &str) -> bool {
    blocking_probe_with_timeout(url, HEALTH_TIMEOUT)
}

fn blocking_probe_with_timeout(url: &str, timeout: Duration) -> bool {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::Instant;

    let rest = match url.strip_prefix("http://") {
        Some(r) => r,
        None => return false,
    };
    let idx = rest.find('/').unwrap_or(rest.len());
    let host_port = &rest[..idx];
    let path = if idx < rest.len() { &rest[idx..] } else { "/" };

    let port: u16 = host_port
        .rsplit(':')
        .next()
        .and_then(|p| p.parse().ok())
        .unwrap_or(80);

    let host_only = host_port.rsplit(':').last().unwrap_or(host_port);
    let deadline = Instant::now() + timeout;

    // TcpStream::connect 没有默认超时，连接不可达地址可能阻塞很久：用
    // connect_timeout 并让多个解析地址共享同一个截止时间。
    let mut stream = None;
    if let Ok(addrs) = (host_only, port).to_socket_addrs() {
        for addr in addrs {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            if let Ok(s) = TcpStream::connect_timeout(&addr, remaining) {
                stream = Some(s);
                break;
            }
        }
    }
    let Some(mut stream) = stream else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(timeout));

    let req = format!("GET {path} HTTP/1.1\r\nHost: {host_port}\r\nConnection: close\r\n\r\n");
    if stream.write_all(req.as_bytes()).is_err() {
        return false;
    }

    let mut buf = [0u8; 512];
    let mut got = 0usize;
    // 读满 512 或读到足够判断状态行即可：状态行通常在前 100 字节内。
    // 每轮按剩余截止时间重设 read_timeout，防慢速滴流把探测无限拖长。
    let head = loop {
        if got >= 512 {
            break String::from_utf8_lossy(&buf[..512]).to_string();
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break String::new();
        }
        let _ = stream.set_read_timeout(Some(remaining.max(Duration::from_millis(1))));
        match stream.read(&mut buf[got..]) {
            Ok(0) => break String::from_utf8_lossy(&buf[..got]).to_string(),
            Ok(n) => {
                got += n;
                if got >= 100 {
                    break String::from_utf8_lossy(&buf[..got]).to_string();
                }
            }
            Err(_) => break String::new(),
        }
    };
    // 状态行形如 "HTTP/1.1 200 OK"
    head.lines()
        .next()
        .map(|l| l.contains(" 200 "))
        .unwrap_or(false)
}

/// 健康检查：`GET /v1/models` 成功即 server 活着（含刚启动 / 已休眠唤醒）。
pub fn is_alive(server: &LlamaServer) -> bool {
    blocking_probe(&format!("http://{}/v1/models", server.host))
}

/// 终止一个 server（Windows 用 taskkill，其它平台用 kill）。
pub fn stop_server(server: &LlamaServer) {
    if let Some(pid) = server.pid {
        #[cfg(windows)]
        {
            let mut cmd = std::process::Command::new("taskkill");
            crate::proc::silent(&mut cmd);
            let _ = cmd.args(["/F", "/PID", &pid.to_string()]).output();
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::process::CommandExt;
            let mut cmd = std::process::Command::new("kill");
            cmd.arg(pid.to_string());
            let _ = cmd.output();
        }
        crate::proc::unregister_child(pid);
    }
}

/// 终止全部已注册的 server（主程序退出 / 数据目录切换时调用）。
pub fn stop_all_servers() {
    let servers: Vec<ArcServer> = {
        let guard = match SERVERS.lock() {
            Ok(g) => g,
            Err(_) => return,
        };
        guard.values().cloned().collect()
    };
    for s in servers {
        if let Ok(mut inner) = s.inner.lock() {
            if let Some(srv) = inner.take() {
                stop_server(&srv);
            }
        }
    }
}

/// 全局「启动 server」串行锁（跨线程单飞；见 [`ensure_server_single_flight`]）。
static SERVER_START_LOCK: Mutex<()> = Mutex::new(());

/// 串行化「检查已有 server → 不存在/已死则启动 → 登记全局句柄」全过程。
///
/// 之前两个并发 `ensure_server` 会同时看到「没有可用 server」并各自启动一个
/// llama-server；后登记的句柄直接覆盖先登记的，先启动的进程没有句柄可停，
/// 成为孤儿继续吃内存。这里用进程级启动锁让后来者等待；先到者登记完成后，
/// 后来者重新检查时直接命中已存活的 server。返回 `http://host/v1`。
fn ensure_server_single_flight<F>(plugin: &EmbeddingPlugin, start: F) -> Result<String, String>
where
    F: FnOnce(&EmbeddingPlugin) -> Result<LlamaServer, String>,
{
    let _starting = SERVER_START_LOCK
        .lock()
        .map_err(|_| "server 启动锁已中毒".to_string())?;

    let model_id = plugin.manifest.model_id.clone();
    let plugin_id = plugin.manifest.id.clone();

    // 1. 只在全局锁内做内存快照：不能在持 SERVERS 全局锁时做 HTTP 健康探测
    //    （最长 10 秒），否则所有 embedding 调用与 stop_all_servers 都会被堵住。
    let candidate: Option<LlamaServer> = {
        let guard = SERVERS.lock().map_err(|_| "server 锁已中毒".to_string())?;
        match guard.get(&plugin_id).cloned() {
            Some(arc) => {
                let inner = arc
                    .inner
                    .lock()
                    .map_err(|_| "server 锁已中毒".to_string())?;
                inner.as_ref().cloned()
            }
            None => None,
        }
    };

    // 2. 锁外探测：同一 model 且健康 → 直接复用（不占任何锁）。
    if let Some(srv) = &candidate {
        if srv.model_id == model_id && is_alive(srv) {
            return Ok(format!("http://{}/v1", srv.host));
        }
    }

    // 3. 模型变了 / server 死了 / 句柄空：锁内拿走旧句柄并清掉（有单飞启动锁，
    //    期间不会有别的 ensure 换掉它；stop_all_servers 可能已 take，则为 None），
    //    锁外停旧进程（taskkill 也是阻塞 IO，不占全局锁）。
    if candidate.is_some() {
        let old = {
            let mut guard = SERVERS.lock().map_err(|_| "server 锁已中毒".to_string())?;
            match guard.get(&plugin_id).cloned() {
                Some(arc) => {
                    let mut inner = arc
                        .inner
                        .lock()
                        .map_err(|_| "server 锁已中毒".to_string())?;
                    let old = inner.take();
                    guard.remove(&plugin_id);
                    old
                }
                None => None,
            }
        };
        if let Some(old) = old {
            stop_server(&old);
        }
    }

    // 启动在后台线程里做（但不释放启动锁）：其它 ensure 调用会等这里完成，
    // 然后重新检查并复用刚登记的 server，而不是再起一个进程。
    let srv = start(plugin)?;
    let base_url = format!("http://{}/v1", srv.host);
    let mut guard = SERVERS.lock().map_err(|_| "server 锁已中毒".to_string())?;
    let arc = ArcServer {
        inner: std::sync::Arc::new(Mutex::new(Some(srv))),
    };
    // 覆盖前先停旧句柄：不能只把新句柄放进 map 让旧进程变孤儿。
    if let Some(old_arc) = guard.insert(plugin_id, arc) {
        if let Ok(mut old) = old_arc.inner.lock() {
            if let Some(old_srv) = old.take() {
                stop_server(&old_srv);
            }
        }
    }
    Ok(base_url)
}

// ─────────────────────── embedding 提供者 ───────────────────────

/// 本地 llama.cpp embedding 提供者（server 常驻 + HTTP 调用）。
pub struct LocalEmbeddingProvider {
    plugin: EmbeddingPlugin,
    timeout: Duration,
    dimension: usize,
    max_input_chars: usize,
    model_id: String,
}

impl LocalEmbeddingProvider {
    /// 用已解析的插件构造提供者。
    ///
    /// server 的实际启动是惰性的（第一次 `embed` 时）：构造时只做
    /// 参数校验，不 spawn 进程。
    pub fn new(plugin: EmbeddingPlugin, timeout: Duration) -> Self {
        let dimension = plugin.manifest.dimension;
        let max_input_chars = plugin.max_input_chars();
        let model_id = plugin.manifest.model_id.clone();
        Self {
            plugin,
            timeout,
            dimension,
            max_input_chars,
            model_id,
        }
    }

    /// 所属插件
    pub fn plugin(&self) -> &EmbeddingPlugin {
        &self.plugin
    }

    /// 快速路径：取全局句柄里**同 model_id** 的 server 基址，不做任何健康探测。
    ///
    /// 正常 `embed` 走这里：只短暂持 `SERVERS` 与句柄内锁（内存操作），不碰网络、
    /// 不持启动锁。server 是否仍存活由真正的 embedding 请求验证——成功即健康证明。
    fn cached_server_base(&self) -> Option<String> {
        let guard = SERVERS.lock().ok()?;
        let arc = guard.get(&self.plugin.manifest.id)?;
        let inner = arc.inner.lock().ok()?;
        let srv = inner.as_ref()?;
        if srv.model_id == self.model_id {
            Some(format!("http://{}/v1", srv.host))
        } else {
            None
        }
    }

    /// 启动/恢复路径：首次使用、模型切换或请求连接失败后才调用。
    ///
    /// 持启动锁的单飞探测与启动在阻塞线程池执行（不占 async 运行时线程）；
    /// 正常热路径不经过这里。
    async fn ensure_server_recover(&self) -> Result<String, EmbeddingError> {
        let plugin = self.plugin.clone();
        tokio::task::spawn_blocking(move || ensure_server_single_flight(&plugin, start_server))
            .await
            .map_err(|e| EmbeddingError::Plugin(format!("启动线程意外退出: {e}")))?
            .map_err(EmbeddingError::Plugin)
    }

    /// 把一批文本送给本地 server 的 `/v1/embeddings`。
    async fn embed_batch(
        &self,
        client: &reqwest::Client,
        base: &str,
        texts: &[String],
    ) -> Result<Vec<Vec<f32>>, EmbeddingError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }

        // 空文本换成单个空格：避免 llama.cpp 对空 prompt 的不保证行为，
        // 且必须保持「输出条数 == 输入条数」的对应关系。
        let normalized: Vec<String> = texts
            .iter()
            .map(|t| {
                if t.trim().is_empty() {
                    " ".to_string()
                } else {
                    t.clone()
                }
            })
            .collect();

        #[derive(Serialize)]
        struct Req<'a> {
            model: &'a str,
            input: &'a [String],
        }
        let req = Req {
            model: "local",
            input: &normalized,
        };
        let resp = client
            .post(format!("{base}/embeddings"))
            .timeout(self.timeout)
            .json(&req)
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    EmbeddingError::Timeout(e.to_string())
                } else {
                    EmbeddingError::Network(format!(
                        "本地 server 请求失败（server 可能已休眠或被系统杀掉，将自动重启）：{e}"
                    ))
                }
            })?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let body: String = body.chars().take(300).collect();
            return Err(EmbeddingError::Plugin(format!(
                "本地 server 返回 {}：{body}",
                status.as_u16()
            )));
        }

        #[derive(Deserialize)]
        struct Resp {
            data: Vec<super::IndexedEmbedding>,
        }
        let data: Resp = resp
            .json()
            .await
            .map_err(|e| EmbeddingError::InvalidResponse(e.to_string()))?;

        super::align_indexed_embeddings(
            data.data,
            normalized.len(),
            self.dimension,
            "manifest 声明",
        )
    }
}

/// 按估算 token 把一批输入切成若干批：每批总预算 `budget_tokens`（另加每输入 4 的
/// 固定开销，模拟 BOS/EOS 等特殊 token）。单个输入本身超预算时仍单独成批，
/// 保证循环总能推进（单块长度另有 manifest.max_tokens 约束）。
fn embedding_batches(texts: &[String], budget_tokens: usize) -> Vec<&[String]> {
    let mut batches = Vec::new();
    let mut start = 0usize;
    while start < texts.len() {
        let mut end = start;
        let mut used = 0usize;
        while end < texts.len() {
            let cost = crate::llm::estimate_tokens(&texts[end]).max(1) + 4;
            if end > start && used + cost > budget_tokens {
                break;
            }
            used += cost;
            end += 1;
        }
        batches.push(&texts[start..end]);
        start = end;
    }
    batches
}

impl EmbeddingProvider for LocalEmbeddingProvider {
    fn embed<'a>(
        &'a self,
        texts: &'a [String],
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Vec<Vec<f32>>, EmbeddingError>> + Send + 'a>,
    > {
        Box::pin(async move {
            let client = shared_http_client()?;
            // 正常情况下只读缓存句柄（无网络探测、不持启动锁）；首次/模型切换
            // 才进入启动路径。
            let mut base = match self.cached_server_base() {
                Some(base) => base,
                None => self.ensure_server_recover().await?,
            };
            // llama-server 的 `-c ctx_size` 是整个 /v1/embeddings 请求所有输入共享的
            // 上下文窗口：长文稿几十上百个块一次塞进去会超窗（server 报错）。
            // 按估算 token 切批，每批用 ctx_size 的一半，留 BOS/EOS 与估算误差余量。
            let ctx_size = self.plugin.manifest.arg_u64("ctx_size").unwrap_or(4096) as usize;
            let budget_tokens = (ctx_size / 2).max(64);
            let mut recovered = false;
            loop {
                let mut out: Vec<Vec<f32>> = Vec::with_capacity(texts.len());
                let mut failure: Option<EmbeddingError> = None;
                for batch in embedding_batches(texts, budget_tokens) {
                    match self.embed_batch(client, &base, batch).await {
                        Ok(embeddings) => out.extend(embeddings),
                        Err(err) => {
                            failure = Some(err);
                            break;
                        }
                    }
                }
                match failure {
                    None => return Ok(out),
                    Some(EmbeddingError::Network(_)) if !recovered => {
                        // 仅连接类失败才按「恢复路径」持锁探测/重启并整批重试一次；
                        // HTTP 错误、超时、响应格式错误直接返回，不反复重启 server。
                        recovered = true;
                        base = self.ensure_server_recover().await?;
                    }
                    Some(err) => return Err(err),
                }
            }
        })
    }

    fn model(&self) -> &str {
        &self.model_id
    }

    fn dimension(&self) -> usize {
        self.dimension
    }

    fn signature(&self) -> String {
        format!(
            "local|{}|{}|{}|{}",
            self.plugin.manifest.id, self.model_id, self.dimension, CHUNKER_VERSION
        )
    }

    fn max_input_chars(&self) -> usize {
        self.max_input_chars
    }
}

// ─────────────────────────── 单测 ───────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(json: &str) -> Result<EmbeddingPluginManifest, String> {
        let m: EmbeddingPluginManifest = serde_json::from_str(json).map_err(|e| e.to_string())?;
        m.validate()?;
        Ok(m)
    }

    #[test]
    fn manifest_requires_dimension_model_id_entry_model() {
        assert!(manifest(r#"{"id":"x","type":"llama-embedding","entry":"a","model":"","model_id":"m","dimension":512}"#).is_err());
        assert!(manifest(r#"{"id":"x","type":"llama-embedding","entry":"","model":"m.gguf","model_id":"m","dimension":512}"#).is_err());
        assert!(manifest(r#"{"id":"x","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"","dimension":512}"#).is_err());
        assert!(manifest(r#"{"id":"x","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":0}"#).is_err());
    }

    #[test]
    fn manifest_rejects_unknown_type() {
        let err = manifest(r#"{"id":"x","type":"embedding-cli","entry":"a","model":"m.gguf","model_id":"m","dimension":512}"#).unwrap_err();
        assert!(err.contains("不支持"));
    }

    #[test]
    fn manifest_defaults_max_tokens() {
        let m = manifest(r#"{"id":"x","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":512}"#).unwrap();
        assert_eq!(m.max_tokens, 512);
    }

    #[test]
    fn manifest_bge_m3_shape() {
        // bge-m3：1024 维、mean pooling
        let m = manifest(
            r#"{
              "id":"embedding.bge-m3","type":"llama-embedding","entry":"llama-server.exe",
              "model":"models/bge-m3.gguf","model_id":"bge-m3-q4","dimension":1024,
              "args":{"pooling":"mean","threads":4,"gpu_layers":0}
            }"#,
        )
        .unwrap();
        assert_eq!(m.dimension, 1024);
        assert_eq!(m.arg_str("pooling"), Some("mean"));
    }

    #[test]
    fn system_runtime_loads_entry_from_path_and_defaults_to_bundled() {
        let tmp = tempfile::tempdir().unwrap();
        let plug = tmp.path().join("p");
        std::fs::create_dir_all(&plug).unwrap();
        std::fs::write(
            plug.join("manifest.json"),
            r#"{"id":"embedding.system","type":"llama-embedding","runtime_mode":"system",
                "entry":"voicedrawer-no-such-tool","model":"models/m.gguf","model_id":"m","dimension":512}"#,
        )
        .unwrap();
        let plugin = load_plugin(&plug, "user").unwrap();
        assert_eq!(plugin.manifest.runtime_mode, RuntimeMode::System);
        assert_eq!(plugin.entry_path, PathBuf::from("voicedrawer-no-such-tool"));
        let info = plugin.to_info();
        assert_eq!(info.runtime_mode, "system");
        assert!(!info.entry_exists);
        assert!(!plugin.is_usable());

        // 未声明 runtime_mode 的旧清单仍按 bundled（入口在插件目录内）
        let legacy: EmbeddingPluginManifest = serde_json::from_str(
            r#"{"id":"x","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":512}"#,
        )
        .unwrap();
        assert_eq!(legacy.runtime_mode, RuntimeMode::Bundled);
    }

    #[test]
    fn pick_free_port_returns_unused() {
        let port = pick_free_port().unwrap();
        assert!(port >= 10_000 && port < 60_000);
    }

    #[test]
    fn max_input_chars_narrows_with_context() {
        let plugin = EmbeddingPlugin {
            manifest: manifest(
                r#"{"id":"x","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":1024,"max_tokens":512}"#,
            )
            .unwrap(),
            dir: PathBuf::from("."),
            entry_path: PathBuf::from("a"),
            model_path: Some(PathBuf::from("m.gguf")),
            source: "user".into(),
        };
        assert_eq!(plugin.max_input_chars(), 384);
    }

    #[test]
    fn ensure_server_starts_once_under_concurrency() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        let plugin = EmbeddingPlugin {
            manifest: manifest(
                r#"{"id":"test.singleflight","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":512}"#,
            )
            .unwrap(),
            dir: PathBuf::from("."),
            entry_path: PathBuf::from("a"),
            model_path: None,
            source: "test".into(),
        };
        let plugin_id = plugin.manifest.id.clone();
        SERVERS.lock().unwrap().remove(&plugin_id);

        // 一个只回答 /v1/models 200 的假 server：让 `is_alive` 判定已启动的 server 存活。
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_accept = stop.clone();
        let acceptor = std::thread::spawn(move || {
            use std::io::Write;
            while !stop_accept.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // listener 设了 nonblocking；Windows 上 accept 出来的连接可能
                        // 继承该模式，导致 read 在客户端请求到达前就返回，假 server
                        // 抢先写响应并关闭，健康探测偶发失败（单飞测试因此误报 2 次启动）。
                        let _ = stream.set_nonblocking(false);
                        let mut req = [0u8; 1024];
                        let _ = {
                            use std::io::Read;
                            stream.read(&mut req)
                        };
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                        );
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });

        let server = LlamaServer {
            host: addr.to_string(),
            model_id: "m".to_string(),
            pid: None,
        };
        let starts = Arc::new(AtomicUsize::new(0));
        let mut threads = Vec::new();
        for _ in 0..4 {
            let plugin = plugin.clone();
            let starts = starts.clone();
            let server = server.clone();
            threads.push(std::thread::spawn(move || {
                ensure_server_single_flight(&plugin, |_| {
                    starts.fetch_add(1, Ordering::SeqCst);
                    // 模拟模型加载耗时：如果没有单飞，其他线程也会各自 start。
                    std::thread::sleep(Duration::from_millis(150));
                    Ok(server.clone())
                })
            }));
        }
        for t in threads {
            let base = t.join().unwrap().expect("并发 ensure 应成功");
            assert_eq!(base, format!("http://{addr}/v1"));
        }
        assert_eq!(
            starts.load(Ordering::SeqCst),
            1,
            "并发 ensure_server 只能启动一个 llama-server 进程"
        );
        {
            let guard = SERVERS.lock().unwrap();
            let arc = guard.get(&plugin_id).expect("server 应登记到全局句柄");
            let inner = arc.inner.lock().unwrap();
            assert_eq!(inner.as_ref().unwrap().host, addr.to_string());
        }

        SERVERS.lock().unwrap().remove(&plugin_id);
        stop.store(true, Ordering::SeqCst);
        acceptor.join().unwrap();
    }

    #[test]
    fn blocking_probe_accepts_200_from_local_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            use std::io::{Read, Write};
            if let Ok((mut s, _)) = listener.accept() {
                let mut req = [0u8; 1024];
                let _ = s.read(&mut req);
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK",
                );
            }
        });
        assert!(
            blocking_probe(&format!("http://{addr}/v1/models")),
            "127.0.0.1:port 的 200 探测必须判活"
        );
        t.join().unwrap();
    }

    #[test]
    fn blocking_probe_with_timeout_gives_up_on_silent_server() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            // 接受连接但从不应答：模拟卡死的 server
            let conn = listener.accept();
            std::thread::sleep(std::time::Duration::from_millis(500));
            drop(conn);
        });
        let started = std::time::Instant::now();
        let alive = blocking_probe_with_timeout(
            &format!("http://{addr}/v1/models"),
            std::time::Duration::from_millis(80),
        );
        assert!(!alive);
        assert!(
            started.elapsed() < std::time::Duration::from_millis(400),
            "探测必须在超时内返回，实际 {:?}",
            started.elapsed()
        );
        t.join().unwrap();
    }

    #[test]
    fn embedding_batches_split_within_context_budget() {
        let texts: Vec<String> = (0..9)
            .map(|i| format!("第{i}段的会议记录内容，包含若干句子。"))
            .collect();
        // 每条 estimate + 4 的固定开销，小预算必须分成多批
        let batches = embedding_batches(&texts, 40);
        assert!(batches.len() > 1, "预算不足时必须切批");
        let mut flat: Vec<&String> = Vec::new();
        for b in &batches {
            assert!(!b.is_empty());
            let used: usize = b
                .iter()
                .map(|t| crate::llm::estimate_tokens(t).max(1) + 4)
                .sum();
            assert!(used <= 40, "每批估算 token {used} 不得超过预算");
            flat.extend(b.iter());
        }
        assert_eq!(
            flat,
            texts.iter().collect::<Vec<_>>(),
            "切批不丢、不重、保持顺序"
        );

        // 单个输入自身超预算时也必须单独成批且能推进（不能死循环）
        let big = vec!["很长的文本".repeat(30), "短".to_string()];
        let b = embedding_batches(&big, 10);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0], &big[..1]);
        assert_eq!(b[1], &big[1..]);
    }

    #[test]
    fn shared_http_client_is_reused() {
        let a = shared_http_client().unwrap();
        let b = shared_http_client().unwrap();
        assert!(std::ptr::eq(a, b), "HTTP 客户端必须进程内复用");
    }

    #[test]
    fn cached_server_base_fast_path_skips_health_probe() {
        let plugin = EmbeddingPlugin {
            manifest: manifest(
                r#"{"id":"test.local.cached.base","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":2}"#,
            )
            .unwrap(),
            dir: PathBuf::from("."),
            entry_path: PathBuf::from("a"),
            model_path: None,
            source: "test".into(),
        };
        let plugin_id = plugin.manifest.id.clone();
        let provider = LocalEmbeddingProvider::new(plugin.clone(), Duration::from_secs(5));
        SERVERS.lock().unwrap().remove(&plugin_id);
        assert!(provider.cached_server_base().is_none());

        // 只登记句柄、不监听端口：若快速路径偷偷做健康探测，这里会失败/卡住。
        SERVERS.lock().unwrap().insert(
            plugin_id.clone(),
            ArcServer {
                inner: std::sync::Arc::new(Mutex::new(Some(LlamaServer {
                    host: "127.0.0.1:9".to_string(),
                    model_id: "m".to_string(),
                    pid: None,
                }))),
            },
        );
        assert_eq!(
            provider.cached_server_base().as_deref(),
            Some("http://127.0.0.1:9/v1")
        );

        // 模型不匹配时不得复用旧 server。
        let mut other_plugin = plugin;
        other_plugin.manifest.model_id = "m2".to_string();
        let other = LocalEmbeddingProvider::new(other_plugin, Duration::from_secs(5));
        assert!(other.cached_server_base().is_none());

        SERVERS.lock().unwrap().remove(&plugin_id);
    }

    #[test]
    fn embed_fast_path_uses_cached_server_without_models_probe() {
        let plugin = EmbeddingPlugin {
            manifest: manifest(
                r#"{"id":"test.local.embed.fastpath","type":"llama-embedding","entry":"a","model":"m.gguf","model_id":"m","dimension":2}"#,
            )
            .unwrap(),
            dir: PathBuf::from("."),
            entry_path: PathBuf::from("a"),
            model_path: None,
            source: "test".into(),
        };
        let plugin_id = plugin.manifest.id.clone();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server_thread = std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().unwrap();
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data);
                if let Some(pos) = text.find("\r\n\r\n") {
                    let content_len = text[..pos]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .and_then(|v| v.trim().parse::<usize>().ok())
                        })
                        .unwrap_or(0);
                    if data.len() >= pos + 4 + content_len {
                        break;
                    }
                }
            }
            let body = r#"{"data":[{"index":0,"embedding":[0.25,0.5]}]}"#;
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(resp.as_bytes()).unwrap();
            String::from_utf8_lossy(&data).into_owned()
        });

        SERVERS.lock().unwrap().remove(&plugin_id);
        SERVERS.lock().unwrap().insert(
            plugin_id.clone(),
            ArcServer {
                inner: std::sync::Arc::new(Mutex::new(Some(LlamaServer {
                    host: addr.to_string(),
                    model_id: "m".to_string(),
                    pid: None,
                }))),
            },
        );
        let provider = LocalEmbeddingProvider::new(plugin.clone(), Duration::from_secs(5));
        let rt = tokio::runtime::Runtime::new().unwrap();
        let out = rt
            .block_on(provider.embed(&["hello".to_string()]))
            .expect("命中缓存句柄时直接走 /v1/embeddings");
        assert_eq!(out, vec![vec![0.25, 0.5]]);
        let raw_request = server_thread.join().unwrap();
        assert!(raw_request.starts_with("POST /v1/embeddings "));
        assert!(
            !raw_request.contains("/v1/models"),
            "成功请求即健康证明，热路径不得先做 /v1/models 探测"
        );

        SERVERS.lock().unwrap().remove(&plugin_id);
    }
}
