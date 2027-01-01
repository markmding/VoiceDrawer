//! VoiceDrawer · 声屉 —— 关键词唤醒（KWS）
//!
//! PRD §3.1.3：两段式口令唤醒。
//!
//! ```text
//! ① 唤醒阶段：持续低功耗拾音 → KWS 检测【唤醒词】
//!    命中 → 播放提示音 + 开启 N 秒命令窗口
//! ② 命令阶段：命令窗口内检测【开始】/【结束】/【暂停】/【继续】
//!    命中「开始」→ 进入正式录音
//!    命中「结束」→ 停止录音并归档
//!    窗口超时 → 回到唤醒阶段
//! ```
//!
//! # 为什么用 sherpa-onnx
//!
//! - **开放词汇**：运行时用 `keywords_buf` 指定关键词，**无需为每个词训练模型**
//! - **中文原生**：中文模型基于拼音建模，把中文词转成拼音 token 即可
//! - **可调阈值**：`keywords_threshold` / `keywords_score` 直接对应 PRD 要求的
//!   「口令检测灵敏度调节」
//! - **Apache-2.0**：可安全内置于商业应用
//!
//! Porcupine 不采用：中文需额外 `.pv` 模型 + 逐词 `.ppn` 训练 + 运行时
//! AccessKey（无 Key 直接 403），与「不依赖网络」冲突。

pub mod pinyin_token;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sherpa_onnx::{KeywordSpotter, KeywordSpotterConfig, OnlineStream};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::audio::CaptureState;
use crate::config::AppConfig;
use crate::state::AppState;

/// 唤醒引擎状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KwsState {
    /// 未启用
    Disabled,
    /// 等待唤醒词
    Waiting,
    /// 命令窗口开启中
    CommandWindow,
    /// 冷却中（触发后短暂忽略）
    Cooldown,
}

/// 命中事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KwsHit {
    /// 命中的关键词
    pub keyword: String,
    /// 命中的类别
    pub kind: KwsHitKind,
    /// 触发时的状态
    pub state: KwsState,
}

/// 命中类别
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KwsHitKind {
    /// 唤醒词
    Wake,
    /// 命令词
    Command,
}

/// 命令动作
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KwsAction {
    /// 开始录音
    Start,
    /// 停止录音
    Stop,
    /// 暂停
    Pause,
    /// 继续
    Resume,
}

/// 口令动作的执行结果（发给前端做反馈）
///
/// `reason` 是**语言中立的原因码**（如 `not_recording`），由前端映射成
/// 各语言的文案 —— 后端不产出用户可见文案。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KwsActionEvent {
    /// 动作名：start / stop / pause / resume
    pub action: String,
    /// 是否真正生效
    pub applied: bool,
    /// 未生效的原因码（生效时为 None）
    pub reason: Option<String>,
}

impl KwsAction {
    /// 从命令词解析动作
    ///
    /// sherpa-onnx 返回的 keyword 带 `@` 前缀，需先剥离。
    pub fn from_command(word: &str) -> Option<Self> {
        let word = word.trim().trim_start_matches('@').trim();
        match word {
            "开始" | "kai shi" | "start" => Some(KwsAction::Start),
            "结束" | "jie shu" | "stop" => Some(KwsAction::Stop),
            "暂停" | "zhan ting" | "pause" => Some(KwsAction::Pause),
            "继续" | "ji xu" | "resume" => Some(KwsAction::Resume),
            _ => None,
        }
    }
}

/// KWS 配置
#[derive(Debug, Clone)]
pub struct KwsOptions {
    /// 唤醒词（中文或英文）
    pub wake_words: Vec<String>,
    /// 命令词
    pub command_words: Vec<String>,
    /// 命令窗口时长（毫秒）
    pub command_window_ms: u64,
    /// 冷却时长（毫秒）
    pub cooldown_ms: u64,
    /// 触发阈值（越大越难触发）
    pub threshold: f32,
    /// 关键词加权分（越大越易触发）
    pub score: f32,
    /// 模型目录
    pub model_dir: PathBuf,
}

impl KwsOptions {
    /// 全部关键词（唤醒词 + 命令词）
    pub fn all_words(&self) -> Vec<String> {
        self.wake_words
            .iter()
            .chain(self.command_words.iter())
            .cloned()
            .collect()
    }
}

impl Default for KwsOptions {
    fn default() -> Self {
        Self {
            wake_words: vec!["声屉同学".into(), "小安同学".into()],
            command_words: vec!["开始".into(), "结束".into(), "暂停".into(), "继续".into()],
            command_window_ms: 4000,
            cooldown_ms: 3000,
            threshold: 0.25,
            score: 1.0,
            model_dir: PathBuf::new(),
        }
    }
}

/// 关键词唤醒引擎
pub struct KwsEngine {
    spotter: KeywordSpotter,
    stream: OnlineStream,
    options: KwsOptions,
    /// 当前状态
    state: AtomicU32,
    /// 命令窗口截止时间（采样点计数）
    window_end_sample: AtomicU32,
    /// 冷却截止时间
    cooldown_end_sample: AtomicU32,
    /// 已处理采样点
    samples: AtomicU32,
    /// 唤醒词集合（用于判定命中类型）
    wake_words: Vec<String>,
    /// 命令词集合
    command_words: Vec<String>,
    /// 收到的命中事件队列
    hits: Mutex<Vec<KwsHit>>,
    /// 上一次看到的解码结果 `(keyword, start_time)`
    ///
    /// sherpa-onnx 的 `get_result` 是**快照语义**（不消费结果），连着调用会
    /// 拿到同一个值。用它比对，判断解码器是否产出了**新**的命中。
    last_result: Mutex<Option<(String, f32)>>,
}

// 引擎一旦加载成功就处于工作状态；`KwsState::Disabled` 仅作为
// `state()` 读到未知状态码时的兜底。
const STATE_WAITING: u32 = 1;
const STATE_COMMAND: u32 = 2;
const STATE_COOLDOWN: u32 = 3;

impl KwsEngine {
    /// 创建引擎。
    ///
    /// `model_dir` 应包含 sherpa-onnx KWS 模型的 encoder/decoder/joiner/tokens。
    pub fn new(options: KwsOptions) -> Result<Arc<Self>, String> {
        let model_dir = &options.model_dir;
        if !model_dir.exists() {
            return Err(format!("KWS 模型目录不存在: {}", model_dir.display()));
        }

        let encoder = find_model(model_dir, "encoder", &[".onnx"])
            .ok_or_else(|| format!("模型目录缺少 encoder: {}", model_dir.display()))?;
        let decoder = find_model(model_dir, "decoder", &[".onnx"])
            .ok_or_else(|| format!("模型目录缺少 decoder: {}", model_dir.display()))?;
        let joiner = find_model(model_dir, "joiner", &[".onnx"])
            .ok_or_else(|| format!("模型目录缺少 joiner: {}", model_dir.display()))?;
        // 词表是纯文本 `tokens.txt`，不是 onnx —— 扩展名必须分开匹配。
        let tokens = find_model(model_dir, "tokens", &[".txt"])
            .ok_or_else(|| format!("模型目录缺少 tokens: {}", model_dir.display()))?;

        // 关键词缓冲区：sherpa-onnx 期望「声母 + 带声调韵母」token 序列 + @原词。
        // 韵母集合从 tokens.txt 动态读取，保证与模型词表完全一致。
        let vocab = pinyin_token::Vocab::load(&tokens)?;
        let keywords = build_keywords_buf(&options.all_words(), &vocab)
            .map_err(|e| format!("生成关键词失败: {e}"))?;

        let mut config = KeywordSpotterConfig::default();
        config.feat_config.sample_rate = 16_000;
        config.feat_config.feature_dim = 80;
        config.model_config.transducer.encoder = Some(encoder.to_string_lossy().to_string());
        config.model_config.transducer.decoder = Some(decoder.to_string_lossy().to_string());
        config.model_config.transducer.joiner = Some(joiner.to_string_lossy().to_string());
        config.model_config.tokens = Some(tokens.to_string_lossy().to_string());
        config.keywords_buf = Some(keywords);
        config.keywords_threshold = options.threshold;
        config.keywords_score = options.score;
        config.num_trailing_blanks = 1;

        let spotter = KeywordSpotter::create(&config)
            .ok_or_else(|| "创建 KWS 引擎失败（模型可能不匹配）".to_string())?;
        let stream = spotter.create_stream();

        Ok(Arc::new(Self {
            spotter,
            stream,
            wake_words: options.wake_words.clone(),
            command_words: options.command_words.clone(),
            options,
            state: AtomicU32::new(STATE_WAITING),
            window_end_sample: AtomicU32::new(0),
            cooldown_end_sample: AtomicU32::new(0),
            samples: AtomicU32::new(0),
            hits: Mutex::new(Vec::new()),
            last_result: Mutex::new(None),
        }))
    }

    /// 当前状态
    pub fn state(&self) -> KwsState {
        match self.state.load(Ordering::Relaxed) {
            STATE_WAITING => KwsState::Waiting,
            STATE_COMMAND => KwsState::CommandWindow,
            STATE_COOLDOWN => KwsState::Cooldown,
            _ => KwsState::Disabled,
        }
    }

    /// 送入音频样本（16kHz mono f32）。
    ///
    /// 返回本次产生的命中事件。
    pub fn accept_waveform(&self, samples: &[f32]) -> Vec<KwsHit> {
        if samples.is_empty() {
            return Vec::new();
        }

        let mut out = Vec::new();

        // 状态超时检查
        let now = self.samples.load(Ordering::Relaxed);
        if self.state() == KwsState::CommandWindow
            && now >= self.window_end_sample.load(Ordering::Relaxed)
        {
            self.state.store(STATE_WAITING, Ordering::Relaxed);
        }
        if self.state() == KwsState::Cooldown
            && now >= self.cooldown_end_sample.load(Ordering::Relaxed)
        {
            self.state.store(STATE_WAITING, Ordering::Relaxed);
        }

        // 送入 KWS
        self.stream.accept_waveform(16_000, samples);

        // **必须把待解码的帧全部消化掉**：`decode` 每次只前进一个解码步
        // （本模型 chunk=16，约 640ms 音频/步），不循环就会漏掉大部分音频，
        // 唤醒词永远等不出来。
        while self.spotter.is_ready(&self.stream) {
            self.spotter.decode(&self.stream);
        }

        // **结果是快照语义**：`get_result` 取的是当前待处理结果的首个，**不消费**，
        // 连着调用会拿到同一个结果 —— 用 `while let` 包裹会死循环。
        // 因此这里只取一次，靠 `(keyword, start_time)` 是否变化来判定「新命中」。
        if let Some(result) = self.spotter.get_result(&self.stream) {
            let keyword = result.keyword.clone();
            let start_time = result.start_time;

            // 空关键词 = 当前无命中（解码器仍在累积上下文）
            let has_keyword = !keyword.trim().is_empty();
            let changed = self
                .last_result
                .lock()
                .map(|last| last.as_ref() != Some(&(keyword.clone(), start_time)))
                .unwrap_or(true);

            if has_keyword && changed {
                // 只认唤醒词与命令词。模型把别的词误识别出来时（例如「开始」被
                // 听成「开会」），不应被当成命令触发录音/停止。
                let kind = if self.is_wake_word(&keyword) {
                    Some(KwsHitKind::Wake)
                } else if self.is_command_word(&keyword) {
                    Some(KwsHitKind::Command)
                } else {
                    None
                };

                if let Some(kind) = kind {
                    if let Ok(mut last) = self.last_result.lock() {
                        *last = Some((keyword.clone(), start_time));
                    }

                    match self.state() {
                        KwsState::Waiting => {
                            if kind == KwsHitKind::Wake {
                                // 唤醒 → 开命令窗口
                                self.state.store(STATE_COMMAND, Ordering::Relaxed);
                                let window_samples =
                                    (self.options.command_window_ms as f64 * 16_000.0 / 1000.0)
                                        as u32;
                                self.window_end_sample
                                    .store(now.saturating_add(window_samples), Ordering::Relaxed);
                                out.push(KwsHit {
                                    keyword,
                                    kind,
                                    state: self.state(),
                                });
                            }
                        }
                        KwsState::CommandWindow if kind == KwsHitKind::Command => {
                            // 命令 → 触发动作 + 进入冷却
                            self.state.store(STATE_COOLDOWN, Ordering::Relaxed);
                            let cooldown_samples =
                                (self.options.cooldown_ms as f64 * 16_000.0 / 1000.0) as u32;
                            self.cooldown_end_sample
                                .store(now.saturating_add(cooldown_samples), Ordering::Relaxed);
                            out.push(KwsHit {
                                keyword,
                                kind,
                                state: self.state(),
                            });
                        }
                        _ => {}
                    }
                }
            }
        }

        self.samples
            .fetch_add(samples.len() as u32, Ordering::Relaxed);

        if !out.is_empty() {
            if let Ok(mut h) = self.hits.lock() {
                h.extend(out.iter().cloned());
                // 只保留最近 50 条
                if h.len() > 50 {
                    let excess = h.len() - 50;
                    h.drain(0..excess);
                }
            }
        }

        out
    }

    /// 判断是否为唤醒词
    ///
    /// sherpa-onnx 返回的 keyword 是 `@` 后的原词（如 `@小爱同学`），
    /// 需要去掉前缀再比对。
    fn is_wake_word(&self, keyword: &str) -> bool {
        let k = keyword.trim().trim_start_matches('@').trim();
        self.wake_words.iter().any(|w| {
            let w = w.trim();
            w == k || w.replace(' ', "") == k.replace(' ', "")
        })
    }

    /// 判断是否为命令词
    ///
    /// 只有确实登记在命令词表里的词才算命令——模型把相近词误识别出来时
    /// （「开始」听成「开会」），不应触发录音/停止这类动作。
    fn is_command_word(&self, keyword: &str) -> bool {
        let k = keyword.trim().trim_start_matches('@').trim();
        self.command_words.iter().any(|w| {
            let w = w.trim();
            w == k || w.replace(' ', "") == k.replace(' ', "")
        })
    }

    /// 取最近的命中记录
    pub fn recent_hits(&self, limit: usize) -> Vec<KwsHit> {
        self.hits
            .lock()
            .map(|h| h.iter().rev().take(limit).rev().cloned().collect())
            .unwrap_or_default()
    }

    /// 重置引擎状态
    pub fn reset(&self) {
        self.state.store(STATE_WAITING, Ordering::Relaxed);
        self.spotter.reset(&self.stream);
        self.samples.store(0, Ordering::Relaxed);
        if let Ok(mut last) = self.last_result.lock() {
            *last = None;
        }
    }
}

/// 在模型目录里找模型文件。
///
/// 匹配规则：`.onnx` 文件且文件名**包含**关键字。
/// 优先选非 int8 版本（精度更高），其次按文件名排序保证确定性。
fn find_model(dir: &Path, keyword: &str, exts: &[&str]) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(bool, PathBuf)> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let lower = n.to_lowercase();
                        lower.contains(keyword) && exts.iter().any(|e| lower.ends_with(e))
                    })
                    .unwrap_or(false)
        })
        .map(|p| {
            let is_quant = p
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.to_lowercase().contains("int8"))
                .unwrap_or(false);
            (is_quant, p)
        })
        .collect();

    candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    candidates.into_iter().map(|(_, p)| p).next()
}

/// 拼音转换（转发到子模块，便于外部复用）
pub use pinyin_token::{build_keywords_buf, char_to_tokens, is_cjk, word_to_keyword_line};

// ─────────────────────────── 命令层 ───────────────────────────

// 把 KWS 引擎接到采集管线上：
//
// 采集回调 → KWS::accept_waveform → 命中事件
//                              ├─ 唤醒词 → 开命令窗口
//                              └─ 命令词 → 触发录音动作（开始/停止）
//
// 命中事件通过 Tauri Event 推送给前端（kws:hit）。

/// KWS 模型在模型根目录下的子目录名
///
/// 根目录本身按优先级查找（exe 同级 → 仓库根 → 数据目录），
/// 见 [`crate::paths::find_model_dir`]。
pub const KWS_MODEL_SUBDIR: &str = "kws";

/// KWS 引擎状态（供前端显示）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct KwsStatus {
    /// 是否已加载引擎
    pub loaded: bool,
    /// 当前状态
    pub state: KwsState,
    /// 实际生效的模型目录（未找到时为空串）
    pub model_dir: String,
    /// 模型是否就位
    pub model_present: bool,
    /// 依次搜索过的绝对路径（缺失时前端原样列出）
    pub searched_paths: Vec<String>,
    /// 唤醒词
    pub wake_words: Vec<String>,
    /// 命令词
    pub command_words: Vec<String>,
    /// 灵敏度阈值
    pub threshold: f32,
    /// 最近的命中记录
    pub recent_hits: Vec<KwsHit>,
}

/// 查找 KWS 模型目录（exe 同级 → 仓库根 → 用户数据目录）
pub fn lookup_model_dir() -> crate::paths::ModelDirLookup {
    crate::paths::find_model_dir(KWS_MODEL_SUBDIR)
}

/// 取 KWS 模型目录；三个候选都不存在时报错，错误里列出全部搜索路径
pub fn model_dir() -> Result<std::path::PathBuf, String> {
    let lookup = lookup_model_dir();
    lookup.resolved.ok_or_else(|| {
        format!(
            "未找到 KWS 模型目录，已搜索：{}",
            join_paths(&lookup.searched)
        )
    })
}

fn join_paths(paths: &[std::path::PathBuf]) -> String {
    paths
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join("；")
}

/// 取 KWS 状态
pub fn status(state: &State<'_, AppState>) -> KwsStatus {
    let cfg = state.config();
    let lookup = lookup_model_dir();
    let dir = lookup.resolved.clone().unwrap_or_default();
    let engine = state.kws.lock().ok().and_then(|g| g.clone());

    let engine_state = engine
        .as_ref()
        .map(|e| e.state())
        .unwrap_or(KwsState::Disabled);
    KwsStatus {
        loaded: engine.is_some(),
        state: engine_state,
        model_dir: dir.display().to_string(),
        model_present: lookup.resolved.is_some(),
        searched_paths: lookup
            .searched
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
        wake_words: cfg.kws.wake_words.clone(),
        command_words: crate::kws::COMMAND_WORDS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        threshold: cfg.kws.thresholds.first().copied().unwrap_or(0.25),
        recent_hits: engine
            .as_ref()
            .map(|e| e.recent_hits(20))
            .unwrap_or_default(),
    }
}

/// 固定命令词集合
pub const COMMAND_WORDS: [&str; 4] = ["开始", "结束", "暂停", "继续"];

/// 加载 KWS 引擎并接到采集流。
pub fn load_engine<R: Runtime>(app: &AppHandle<R>, state: &AppState) -> Result<(), String> {
    let cfg = state.config();
    if !cfg.kws.enabled {
        return Err("口令唤醒未启用".into());
    }

    let dir = model_dir().map_err(|e| format!("获取模型目录失败: {e}"))?;
    if !dir.exists() {
        return Err(format!(
            "未找到 KWS 模型目录: {}。请下载 KWS 模型放入该目录。",
            dir.display()
        ));
    }

    let options = KwsOptions {
        wake_words: cfg.kws.wake_words.clone(),
        command_words: COMMAND_WORDS.iter().map(|s| s.to_string()).collect(),
        command_window_ms: cfg.kws.command_window_ms,
        cooldown_ms: cfg.kws.cooldown_ms,
        threshold: cfg.kws.thresholds.first().copied().unwrap_or(0.25),
        score: 1.0,
        model_dir: dir,
    };

    let engine = KwsEngine::new(options)?;

    // 接到采集流。
    //
    // **推理不能跑在音频回调线程里**：回调预算只有 10ms 量级，单次模型推理
    // 一旦超时就会爆音/丢帧，录音与识别同时受损。回调只把样本拷进有界通道
    // （队列满时丢弃，绝不阻塞），由独立的 `kws-infer` 线程消费并推理。
    {
        let mut guard = state
            .recorder
            .lock()
            .map_err(|_| "录音器锁已中毒".to_string())?;
        if let Some(rec) = guard.as_mut() {
            let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(64);
            let infer_engine = engine.clone();
            let infer_app = app.clone();
            std::thread::Builder::new()
                .name("kws-infer".to_string())
                .spawn(move || {
                    // 通道关闭 = 引擎被卸载/替换，线程自然退出
                    while let Ok(samples) = rx.recv() {
                        let hits = infer_engine.accept_waveform(&samples);
                        for hit in hits {
                            // 推送给前端
                            let _ = infer_app.emit("kws:hit", &hit);
                            // 命令动作里有文件与数据库 I/O，仍单独开线程：
                            // 卡住推理线程会让后续口令听不见。
                            if let Some(action) = KwsAction::from_command(&hit.keyword) {
                                let action_app = infer_app.clone();
                                std::thread::spawn(move || apply_action(&action_app, action));
                            }
                        }
                    }
                })
                .map_err(|e| format!("启动 KWS 推理线程失败: {e}"))?;

            rec.set_kws_sink(Box::new(move |samples: &[f32]| {
                // 16kHz 下一个回调块约 160 样本，64 块约 0.6 秒缓冲。
                // 推理远快于实时，正常不会积压；真积压时丢弃这一批，
                // 宁可漏一小段也绝不能阻塞音频回调。
                let _ = tx.try_send(samples.to_vec());
            }));
        }
    }

    *state.kws.lock().map_err(|_| "KWS 锁已中毒".to_string())? = Some(engine);
    Ok(())
}

/// 执行 KWS 命令对应的动作
///
/// **每个分支都给出明确结果**：原先遇到状态不对就 `return`，用户喊「结束」
/// 而当前不是录音态时，动作凭空蒸发 —— 既没有日志也没有界面反馈，
/// 看起来就像口令坏了。现在成功与否都发 `kws:action` 事件给前端。
///
/// 动作里有文件与数据库 I/O，**不能**在音频回调线程里做（阻塞回调会让
/// 录音出现破音），所以由调用方丢到独立线程执行。
fn apply_action<R: Runtime>(app: &AppHandle<R>, action: KwsAction) {
    let state = app.state::<AppState>();

    let (applied, reason) = match action {
        KwsAction::Start => {
            if state.capture_state.state() == CaptureState::Recording {
                (false, Some("already_recording".to_string()))
            } else {
                match crate::commands::recording_start_impl(&state)
                    .map_err(|e| e.to_string())
                    .and_then(|_| crate::commands::recording_begin_impl(&state).map(|_| ()))
                {
                    Ok(()) => (true, None),
                    Err(e) => {
                        eprintln!("[VoiceDrawer] KWS action start failed: {e}");
                        (false, Some("start_failed".to_string()))
                    }
                }
            }
        }
        KwsAction::Stop => {
            if state.capture_state.state() != CaptureState::Recording {
                (false, Some("not_recording".to_string()))
            } else {
                match crate::commands::recording_end_impl(&state) {
                    Ok(_) => (true, None),
                    Err(e) => {
                        eprintln!("[VoiceDrawer] KWS action stop failed: {e}");
                        (false, Some("stop_failed".to_string()))
                    }
                }
            }
        }
        KwsAction::Pause | KwsAction::Resume => {
            if state.capture_state.state() != CaptureState::Recording {
                (false, Some("not_recording".to_string()))
            } else {
                let guard = state.recorder.lock();
                match guard {
                    Ok(g) => match g.as_ref() {
                        Some(rec) => {
                            let already_paused = rec.is_paused();
                            match action {
                                KwsAction::Pause => {
                                    if already_paused {
                                        (false, Some("already_paused".to_string()))
                                    } else {
                                        rec.pause();
                                        (true, None)
                                    }
                                }
                                KwsAction::Resume => {
                                    if !already_paused {
                                        (false, Some("not_paused".to_string()))
                                    } else {
                                        rec.resume();
                                        (true, None)
                                    }
                                }
                                _ => (false, None),
                            }
                        }
                        None => (false, Some("not_recording".to_string())),
                    },
                    Err(_) => {
                        eprintln!(
                            "[VoiceDrawer] KWS action pause/resume failed: recorder lock poisoned"
                        );
                        (false, Some("internal_error".to_string()))
                    }
                }
            }
        }
    };

    if !applied {
        if let Some(r) = &reason {
            eprintln!(
                "[VoiceDrawer] KWS action {} ignored: {r}",
                action_name(action)
            );
        }
    }

    let _ = app.emit(
        "kws:action",
        KwsActionEvent {
            action: action_name(action).to_string(),
            applied,
            reason,
        },
    );
    crate::tray::refresh_tray(app);
}

/// 动作名（事件与日志共用，语言中立）
fn action_name(action: KwsAction) -> &'static str {
    match action {
        KwsAction::Start => "start",
        KwsAction::Stop => "stop",
        KwsAction::Pause => "pause",
        KwsAction::Resume => "resume",
    }
}

/// 卸载 KWS 引擎
pub fn unload_engine(state: &AppState) {
    {
        if let Ok(mut guard) = state.recorder.lock() {
            if let Some(rec) = guard.as_mut() {
                // 丢弃 sink 即关闭推理通道，`kws-infer` 线程随后自行退出
                rec.clear_kws_sink();
            }
        }
    }
    if let Ok(mut g) = state.kws.lock() {
        *g = None;
    }
}

/// 开关口令监听：启用时加载引擎并切到监听态，禁用时卸载并回到空闲态。
///
/// **会加载模型（数秒），只能在阻塞线程池里调用**，不要直接放在同步命令或
/// 主线程里。前端命令入口见 `kws_load` / `kws_set_listening`。
pub fn set_listening_impl<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<(), String> {
    let state = app.state::<AppState>();
    if enabled {
        // 确保采集已启动（KWS 需要麦克风流）
        crate::commands::recording_start_impl(&state).map_err(|e| e.to_string())?;
        load_engine(app, state.inner())?;
        crate::commands::kws_set_listening_impl(&state, true)?;
    } else {
        unload_engine(state.inner());
        crate::commands::kws_set_listening_impl(&state, false)?;
    }
    crate::tray::refresh_tray(app);
    Ok(())
}

/// 便捷函数：从配置构造 KWS 选项（供测试与 UI 预览用）
pub fn options_from_config(cfg: &AppConfig, dir: std::path::PathBuf) -> KwsOptions {
    KwsOptions {
        wake_words: cfg.kws.wake_words.clone(),
        command_words: COMMAND_WORDS.iter().map(|s| s.to_string()).collect(),
        command_window_ms: cfg.kws.command_window_ms,
        cooldown_ms: cfg.kws.cooldown_ms,
        threshold: cfg.kws.thresholds.first().copied().unwrap_or(0.25),
        score: 1.0,
        model_dir: dir,
    }
}

/// 让类型不报警
#[allow(dead_code)]
fn _unused(_: Arc<()>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_from_command() {
        assert_eq!(KwsAction::from_command("开始"), Some(KwsAction::Start));
        assert_eq!(KwsAction::from_command("结束"), Some(KwsAction::Stop));
        assert_eq!(KwsAction::from_command("暂停"), Some(KwsAction::Pause));
        assert_eq!(KwsAction::from_command("继续"), Some(KwsAction::Resume));
        assert_eq!(KwsAction::from_command("乱说"), None);
    }

    #[test]
    fn missing_model_dir_returns_error() {
        let opts = KwsOptions {
            model_dir: PathBuf::from("/nonexistent/kws-model"),
            ..Default::default()
        };
        assert!(KwsEngine::new(opts).is_err());
    }
}
