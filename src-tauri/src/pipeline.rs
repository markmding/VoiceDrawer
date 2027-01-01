//! VoiceDrawer · 声屉 —— 处理流水线
//!
//! 把「录音 → ASR → LLM 整理 → 文稿落库」串成一条完整链路：
//!
//! ```text
//! asr 任务：音频 → 分片 → ASR（远端/本地插件）→ 合并去重
//!                    ↓ 写入 transcript + transcript_segment
//!            自动创建 llm 任务
//!
//! llm 任务：ASR 文本 → Map-Reduce 整理 → 写入 transcript.polished_text
//!                    ↓ 更新检索索引
//!            录音状态置为 success
//! ```
//!
//! 关键约束：
//! - ASR 与 LLM 是**两个独立任务**，而非一个大任务。中间状态落库，
//!   这样崩溃后可以从任意一步恢复，不必重跑 ASR。
//! - 分片按**字节预算**切分（远端 25MiB 硬限），重叠 6s，
//!   合并时按时间轴裁剪去重。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::asr::local::LocalAsrProvider;
use crate::asr::{AsrProvider, RemoteAsrProvider};
use crate::config::{AppConfig, ArchiveStrategy};
use crate::llm::LlmProvider;
use crate::llm::openai::OpenAiLlmProvider;
use crate::llm::summarize::{ChunkCache, Summarizer};
use crate::secrets;
use crate::tasks::chunk::{ChunkParams, merge_segments};
use crate::tasks::queue::TaskError;
use crate::types::{AsrResult, AsrSegment, TaskType};

/// 临时分片目录的清理守卫：ASR 失败、取消、提前返回时也会删除目录，
/// 避免长录音留下的归一化音频与分片长期占用磁盘。
struct ChunkDirGuard(PathBuf);

impl Drop for ChunkDirGuard {
    fn drop(&mut self) {
        // `remove_dir_all` 可能删除大量分片文件；运行时只有 2 个工作线程，
        // 直接同步删会阻塞其他任务（包括心跳/取消处理），放到阻塞线程池。
        let dir = self.0.clone();
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn_blocking(move || {
                let _ = std::fs::remove_dir_all(&dir);
            });
        } else {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

/// 异步清理某录音的 ASR 分片断点（删除移出 runtime 线程）。
pub async fn cleanup_asr_checkpoints(recording_uuid: &str) {
    let Ok(root) = crate::paths::chunks_dir() else {
        return;
    };
    let dir = root.join("asr_checkpoints").join(recording_uuid);
    if !dir.exists() {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}

/// 同步清理某录音的 ASR 分片断点（调用方须已处于阻塞线程，如回收站命令）。
pub fn cleanup_asr_checkpoints_sync(recording_uuid: &str) {
    if let Ok(root) = crate::paths::chunks_dir() {
        let _ = std::fs::remove_dir_all(root.join("asr_checkpoints").join(recording_uuid));
    }
}

/// 启动时清理「没有任何活跃 ASR 任务」的断点目录：覆盖旧版本永久失败、
/// 取消或崩溃在删除之后留下的孤儿目录。`keep_uuids` 是仍有 pending /
/// running / suspended ASR 任务的录音，这些断点将来还会被复用。
pub fn cleanup_orphan_asr_checkpoints(keep_uuids: &std::collections::HashSet<String>) -> usize {
    let Ok(root) = crate::paths::chunks_dir() else {
        return 0;
    };
    cleanup_orphan_asr_checkpoints_in(&root.join("asr_checkpoints"), keep_uuids)
}

fn cleanup_orphan_asr_checkpoints_in(
    dir: &Path,
    keep_uuids: &std::collections::HashSet<String>,
) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if keep_uuids.contains(&name) {
            continue;
        }
        if std::fs::remove_dir_all(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// 乐观并发写入 polish/整理结果：仅当 DB 中的 `polished_text` 与读取输入时的
/// 快照一致才更新。否则说明润色/整理期间已有并发写回（重新整理、编辑保存等），
/// 放弃写入过期结果，避免旧输入的结果覆盖新内容。
fn write_polished_if_unchanged(
    conn: &Connection,
    transcript_uuid: &str,
    expected_polished: Option<&str>,
    polished: &str,
    llm_model: &str,
) -> Result<(), String> {
    let current: Option<Option<String>> = conn
        .query_row(
            "SELECT polished_text FROM transcript WHERE uuid = ?1",
            rusqlite::params![transcript_uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("查询当前文稿状态失败: {e}"))?;
    let Some(current) = current else {
        return Err(format!(
            "文稿已被删除，已放弃写入过期结果: {transcript_uuid}"
        ));
    };
    if current.as_deref() != expected_polished {
        return Err("文稿在整理/润色期间已被更新，已放弃写入过期结果".to_string());
    }
    let changed = conn
        .execute(
            "UPDATE transcript SET polished_text = ?1, llm_model = ?2, updated_at = ?3
             WHERE uuid = ?4",
            rusqlite::params![
                polished,
                llm_model,
                chrono::Utc::now().timestamp(),
                transcript_uuid
            ],
        )
        .map_err(|e| format!("写入整理/润色结果失败: {e}"))?;
    if changed != 1 {
        return Err(format!("写入过期结果失败：影响行数为 {changed}"));
    }
    Ok(())
}

/// ASR 分片断点目录里的清单：输入/参数/提供者变了，旧断点整体作废。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct AsrCheckpointManifest {
    version: u32,
    content_hash: String,
    language: Option<String>,
    prompt: Option<String>,
    max_bytes: usize,
    overlap_secs: u64,
    sample_rate: u32,
    provider: String,
}

const ASR_CHECKPOINT_VERSION: u32 = 2;
const ASR_CHECKPOINT_MANIFEST: &str = "manifest.json";

/// 提供者标识的一部分：远端要区分 base_url/model，本地要区分插件选择。
fn asr_provider_cache_key(cfg: &AppConfig, provider: &dyn AsrProvider) -> String {
    let selected = match cfg.asr.provider {
        crate::config::AsrProvider::Remote => format!(
            "remote|{}|{}",
            cfg.asr.base_url.trim().trim_end_matches('/'),
            cfg.asr.model
        ),
        crate::config::AsrProvider::Local => format!(
            "local|{}",
            cfg.asr.local_plugin_id.as_deref().unwrap_or("auto")
        ),
    };
    format!("{}|{selected}", provider.name())
}

/// 写入数据库的转写引擎标识：`remote:<model>` / `local:<plugin>:<model>`。
///
/// 与 `asr_model`（AsrResult.model 原值）分开存，是因为模型文件名本身区分不了
/// 远端与本地；前端「来源」列悬停时按此前缀渲染本地化文案。
fn asr_engine_id(cfg: &AppConfig, provider: &dyn AsrProvider, model: Option<&str>) -> String {
    match cfg.asr.provider {
        crate::config::AsrProvider::Remote => {
            let m = cfg.asr.model.trim();
            format!("remote:{}", if m.is_empty() { "unknown" } else { m })
        }
        crate::config::AsrProvider::Local => {
            let plugin = provider.name();
            match model.map(str::trim).filter(|m| !m.is_empty()) {
                Some(m) => format!("local:{plugin}:{m}"),
                None => format!("local:{plugin}"),
            }
        }
    }
}

/// 清掉过期断点并写回本次 manifest；输入/模型/参数不变时保留已完成的分片。
fn begin_asr_checkpoints(dir: &Path, manifest: &AsrCheckpointManifest) -> Result<(), String> {
    let path = dir.join(ASR_CHECKPOINT_MANIFEST);
    let same = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<AsrCheckpointManifest>(&b).ok())
        .as_ref()
        == Some(manifest);
    if same {
        return Ok(());
    }
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("清掉过期分片断点失败: {e}"))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("创建分片断点目录失败: {e}"))?;
    let json = serde_json::to_vec(manifest).map_err(|e| format!("序列化分片断点清单失败: {e}"))?;
    std::fs::write(&path, &json).map_err(|e| format!("写入分片断点清单失败: {e}"))?;
    Ok(())
}

/// 分片断点指纹 = manifest（内容版本/语言/提示词/参数/模型）+ 分片序号与范围。
///
/// 旧实现命中断点时仍把整片音频读进内存算 BLAKE3：长录音重试时还没跳过
/// 任何分片就先读了一遍几个 GB 的音频。归一化音频的内容已由 manifest 的
/// `content_hash` 绑定，切分计划又只取决于参数与总时长，因此这里不再读音频。
fn asr_chunk_scope(
    manifest: &AsrCheckpointManifest,
    index: usize,
    start_secs: f64,
    duration_secs: f64,
) -> Result<String, String> {
    let manifest_json = serde_json::to_vec(manifest).map_err(|e| e.to_string())?;
    let mut h = blake3::Hasher::new();
    h.update(b"voicedrawer-asr-chunk-v2\0");
    h.update(&manifest_json);
    h.update(b"\0");
    h.update(&(index as u64).to_le_bytes());
    h.update(b"\0");
    h.update(&start_secs.to_bits().to_le_bytes());
    h.update(&duration_secs.to_bits().to_le_bytes());
    Ok(h.finalize().to_hex().to_string())
}

#[derive(Serialize, Deserialize)]
struct SavedChunkResult {
    scope: String,
    result: AsrResult,
}

fn chunk_checkpoint_path(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("chunk_{index:04}.json"))
}

fn load_chunk_checkpoint(path: &Path, scope: &str) -> Option<AsrResult> {
    let bytes = std::fs::read(path).ok()?;
    let saved: SavedChunkResult = serde_json::from_slice(&bytes).ok()?;
    (saved.scope == scope).then_some(saved.result)
}

fn save_chunk_checkpoint(path: &Path, scope: &str, result: &AsrResult) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建分片断点目录失败: {e}"))?;
    }
    let saved = SavedChunkResult {
        scope: scope.to_string(),
        result: result.clone(),
    };
    let json = serde_json::to_vec(&saved).map_err(|e| format!("序列化分片结果失败: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, &json).map_err(|e| format!("写入分片断点失败: {e}"))?;
    if std::fs::rename(&tmp, path).is_err() {
        // Windows 的 rename 不会覆盖已存在的文件：先删旧断点再换新。
        let _ = std::fs::remove_file(path);
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("写入分片断点失败: {e}"));
        }
    }
    Ok(())
}

/// 流水线上下文
pub struct Pipeline {
    /// 数据库连接
    pub db: Arc<std::sync::Mutex<Connection>>,
    /// 配置
    pub config: Arc<std::sync::Mutex<AppConfig>>,
    /// LLM 整理 Map 阶段跨重试缓存的分片结果（成功后按作用域清除）
    chunk_cache: Arc<ChunkCache>,
}

impl Pipeline {
    /// 创建流水线
    pub fn new(
        db: Arc<std::sync::Mutex<Connection>>,
        config: Arc<std::sync::Mutex<AppConfig>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            config,
            chunk_cache: Arc::new(ChunkCache::new()),
        })
    }

    /// 清掉某录音的全部分片缓存（删除录音时调用，避免脏条目留到进程退出）。
    pub fn clear_chunk_cache_for_recording(&self, recording_uuid: &str) {
        self.chunk_cache.clear_recording(recording_uuid);
    }

    fn cfg(&self) -> AppConfig {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// 执行 ASR 任务：转写并写入文稿。
    ///
    /// 转写完成后是否接着整理，只由配置里的 `tasks.auto_llm`（以及 LLM 是否启用）
    /// 决定 —— 转写与整理是两个独立环节，单独转写就停在「已转写」。
    pub async fn run_asr(&self, recording_uuid: &str) -> Result<(), TaskError> {
        let cfg = self.cfg();

        // 取录音信息
        let (audio_path, status, content_hash): (String, String, String) = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            db.query_row(
                "SELECT raw_file_path, status, content_hash FROM recording WHERE uuid = ?1",
                rusqlite::params![recording_uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| format!("查询录音失败: {e}"))?
        };

        if status == "success" {
            return Ok(());
        }

        self.set_recording_status(recording_uuid, "processing", None)?;

        let path = PathBuf::from(&audio_path);
        if !path.exists() {
            let msg = format!("录音文件不存在: {audio_path}");
            self.set_recording_status(recording_uuid, "failed", Some(msg.clone()))?;
            return Err(msg.into());
        }

        // ── 统一音频格式：16kHz / 单声道 / 16bit WAV ──
        //
        // 扫描层收 m4a/aac/opus 等格式，但本地插件（whisper.cpp + miniaudio）
        // 解不了 AAC，只会返回「插件退出码 11：failed to read audio data」；
        // 48kHz 录音又会让分片写出「16k 头 + 48k 数据」的错位文件。
        // 在进 ASR 之前统一归一化，后面每一环都只需面对一种格式。
        let chunk_dir = crate::paths::chunks_dir()?.join(recording_uuid);
        let _chunk_dir_guard = ChunkDirGuard(chunk_dir.clone());
        let normalize_src = path.clone();
        let normalize_dir = chunk_dir.clone();
        let normalized = tokio::task::spawn_blocking(move || {
            let _ = std::fs::remove_dir_all(&normalize_dir);
            crate::audio::decode::normalize(&normalize_src, &normalize_dir)
        })
        .await
        .map_err(|e| format!("音频归一化任务异常: {e}"))?
        .map_err(|e| {
            let msg = format!("音频解码失败: {e}");
            let _ = self.set_recording_status(recording_uuid, "failed", Some(msg.clone()));
            msg
        })?;
        let path = normalized.path().to_path_buf();
        if normalized.duration_secs() > 0.0 {
            // 时长以归一化后的真实数据为准（文件头里的时长常被录音机写错）
            let _ = self.set_recording_duration(recording_uuid, normalized.duration_secs());
        }

        // ── 选择 ASR 提供者 ──
        let provider = self.build_asr_provider(&cfg).await?;
        let lang = cfg
            .asr
            .language
            .clone()
            .or_else(|| Some(cfg.language.code().to_string()));

        // ── 转写模板（ASR initial prompt） ──
        // 场景默认模板也会生效；自定义 CLI 插件不支持 prompt 时由 trait 默认实现忽略。
        let asr_prompt: Option<String> = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            let tid: Option<i64> = db
                .query_row(
                    "SELECT asr_template_id FROM recording WHERE uuid = ?1",
                    rusqlite::params![recording_uuid],
                    |r| r.get(0),
                )
                .unwrap_or(None);
            let p = crate::llm::prompt::resolve(&db, tid, crate::llm::prompt::APPLIES_TRANSCRIBE);
            let text = p.user.trim().to_string();
            if text.is_empty() { None } else { Some(text) }
        };

        // ── 分片参数 ──
        let params = ChunkParams {
            max_bytes: cfg.tasks.chunk_max_mib * 1024 * 1024,
            overlap_secs: cfg.tasks.chunk_overlap_secs,
            sample_rate: crate::audio::capture::TARGET_SAMPLE_RATE,
        };

        // ── 判断是否需要分片 ──
        // 阈值：按字节预算折算成时长。超过则切分，否则整段送 ASR。
        let file_size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let needs_chunking = file_size > params.max_bytes as u64;

        let (text, segments, asr_model) = if needs_chunking {
            eprintln!(
                "[VoiceDrawer] 录音 {} 超过 {} MiB，启用分片转写",
                recording_uuid, cfg.tasks.chunk_max_mib
            );
            let checkpoint_dir = crate::paths::chunks_dir()?
                .join("asr_checkpoints")
                .join(recording_uuid);
            let transcribe_result = self
                .transcribe_chunked(
                    recording_uuid,
                    &content_hash,
                    &provider,
                    &path,
                    &params,
                    &chunk_dir,
                    &checkpoint_dir,
                    lang.as_deref(),
                    asr_prompt.as_deref(),
                )
                .await;
            match transcribe_result {
                Ok(v) => v,
                Err(e) => {
                    let _ = self.set_recording_status(
                        recording_uuid,
                        "failed",
                        Some(e.message.clone()),
                    );
                    // 确定性失败（鉴权、格式等）重试也不会成功：清掉该录音的断点，
                    // 别让孤儿分片长期占磁盘。可重试错误保留断点供下次续传。
                    if e.retryable == Some(false) {
                        cleanup_asr_checkpoints(recording_uuid).await;
                    }
                    return Err(e);
                }
            }
        } else {
            // 短音频：整段转写
            let result = provider
                .transcribe_with_prompt(&path, lang.as_deref(), asr_prompt.as_deref())
                .await
                .map_err(|e| {
                    let msg = format!("ASR 失败: {e}");
                    let _ = self.set_recording_status(recording_uuid, "failed", Some(msg.clone()));
                    TaskError::classified(msg, e.is_retryable())
                })?;
            (result.text, result.segments, Some(result.model))
        };
        let asr_model = asr_model.filter(|m| !m.trim().is_empty());
        let asr_engine = asr_engine_id(&cfg, provider.as_ref(), asr_model.as_deref());

        // ── 繁转简 ──
        // whisper 的中文结果常常是繁体（训练语料所致）。只在「开启了简繁转换」
        // 且「识别语言是中文」时转换 —— 日文里的汉字（東 / 學）也在 T2s 的
        // 映射表里，对日文文稿无条件转换会改坏正文。
        let (text, segments) = if should_simplify(&cfg, lang.as_deref()) {
            let converted: Vec<AsrSegment> = segments
                .into_iter()
                .map(|s| AsrSegment {
                    text: crate::zh::to_simplified(&s.text).into_owned(),
                    ..s
                })
                .collect();
            (crate::zh::to_simplified(&text).into_owned(), converted)
        } else {
            (text, segments)
        };

        // ── 写入文稿 ──
        self.upsert_transcript(
            recording_uuid,
            &text,
            &segments,
            asr_model.as_deref(),
            Some(asr_engine.as_str()),
        )?;
        // 文稿已经真正落库，成功路径的断点不再需要；在此之前清掉会让
        // upsert 失败的重试被迫从第 1 片全量重转。
        cleanup_asr_checkpoints(recording_uuid).await;

        // ── 是否继续整理 ──
        // 转写与整理是两个独立环节：这里尊重用户的自动整理开关。
        // 不串时录音停在「已转写」，而不是永远显示「待处理」。
        //
        // 串起来时**不复写状态**：此刻状态仍是开头写入的 processing，
        // 队列里也有了一条活跃的 llm 任务 —— 这就是「处理中」的真实含义，
        // 由 LLM 任务自己收尾（成功 → 已整理，失败 → 已转写）。
        // LLM 在模型设置里被停用时，**自动**整理不入队：否则队列池会被
        // 「已停用」刷满失败任务，用户还得一条条清。手动点「整理」仍然入队，
        // 失败原因（LLM 已在模型设置中停用）在任务详情里看得见。
        let auto_chain = cfg.tasks.auto_llm && cfg.llm.enabled;
        if cfg.tasks.auto_llm && !cfg.llm.enabled {
            eprintln!("[VoiceDrawer] LLM 已停用，跳过自动整理");
        }

        if auto_chain {
            match crate::tasks::TaskQueue::shared() {
                Some(q) => {
                    if let Err(e) = q.enqueue(recording_uuid, TaskType::Llm, Some("summarize")) {
                        // 入队失败不能装作没事：状态会永远停在「处理中」，
                        // 而队列里没有任何任务会再碰这条录音。
                        let msg = format!("整理任务入队失败: {e}");
                        self.set_recording_status(
                            recording_uuid,
                            "transcribed",
                            Some(msg.clone()),
                        )?;
                        return Err(msg.into());
                    }
                }
                None => {
                    // 非应用环境（没有共享队列）：转写结果是好的，停在「已转写」
                    eprintln!("[VoiceDrawer] 任务队列未初始化，跳过自动整理");
                    self.set_recording_status(recording_uuid, "transcribed", None)?;
                }
            }
        } else {
            self.set_recording_status(recording_uuid, "transcribed", None)?;
        }

        // 临时分片目录由 `_chunk_dir_guard` 在离开函数时清理（含各错误返回路径）。
        Ok(())
    }

    /// 分片转写：切分 → 逐片 ASR → 时间轴去重合并。
    ///
    /// 分片按**字节预算**切分（远端接口有 25MiB 硬限），相邻片重叠
    /// `overlap_secs` 秒，合并时按时间轴裁剪掉重叠区的重复内容。
    // 分片参数较多（录音/内容哈希/provider/切分目录/断点目录/语言/提示词），
    // 拆成结构体会让这条线性流水线更难读，保留位置参数。
    #[allow(clippy::too_many_arguments)]
    async fn transcribe_chunked(
        &self,
        _recording_uuid: &str,
        content_hash: &str,
        provider: &Arc<dyn AsrProvider>,
        path: &Path,
        params: &ChunkParams,
        chunk_dir: &Path,
        checkpoint_dir: &Path,
        lang: Option<&str>,
        prompt: Option<&str>,
    ) -> Result<(String, Vec<AsrSegment>, Option<String>), TaskError> {
        // 第一步：按估算时长切分。
        // 此时还没有段落时间戳，因此先按等间隔切（带重叠），
        // 转写第一片后再用其时间戳 refine 后续切点。
        let total_secs = crate::tasks::chunk::wav_duration_secs(path)?;
        let bytes_per_sec = params.sample_rate.max(1) as u64 * 2;
        let max_secs = (params.max_bytes.saturating_sub(44) as u64 / bytes_per_sec.max(1)) as f64;

        if max_secs <= 0.0 {
            return Err("分片字节预算过小，无法切分".into());
        }

        // 无段落信息时按等间隔切
        let split_path = path.to_path_buf();
        let split_dir = chunk_dir.to_path_buf();
        let split_params = params.clone();
        let plan = tokio::task::spawn_blocking(move || {
            crate::tasks::chunk::split_audio(&split_path, &split_dir, &split_params, &[])
        })
        .await
        .map_err(|e| format!("音频分片任务异常: {e}"))??;
        let chunks = plan.chunks;

        if chunks.is_empty() {
            // 估算判断有误（实际文件不大），退回整段转写
            let result = provider
                .transcribe_with_prompt(path, lang, prompt)
                .await
                .map_err(|e| TaskError::classified(e.to_string(), e.is_retryable()))?;
            return Ok((result.text, result.segments, Some(result.model)));
        }

        // 断点：每片成功的结果立即落盘；重试时按 manifest + 分片音频字节的指纹
        // 命中已成功分片，不再重复调用 ASR（长录音失败重试不再从第 1 片重来）。
        let manifest = AsrCheckpointManifest {
            version: ASR_CHECKPOINT_VERSION,
            content_hash: content_hash.to_string(),
            language: lang.map(str::to_string),
            prompt: prompt.map(str::to_string),
            max_bytes: params.max_bytes,
            overlap_secs: params.overlap_secs,
            sample_rate: params.sample_rate,
            provider: asr_provider_cache_key(&self.cfg(), provider.as_ref()),
        };
        let begin_dir = checkpoint_dir.to_path_buf();
        let begin_manifest = manifest.clone();
        match tokio::task::spawn_blocking(move || {
            begin_asr_checkpoints(&begin_dir, &begin_manifest)
        })
        .await
        {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                // 断点只是加速/省钱：写不了就退回每片都真实调用，不能让转写失败。
                eprintln!("[VoiceDrawer] 初始化分片断点失败（本次不复用旧结果）: {e}");
            }
            Err(e) => {
                eprintln!("[VoiceDrawer] 初始化分片断点任务异常（本次不复用旧结果）: {e}");
            }
        }

        eprintln!(
            "[VoiceDrawer] 音频约 {total_secs:.0}s，切为 {} 片（每片约 {max_secs:.0}s，重叠 {}s）",
            chunks.len(),
            params.overlap_secs
        );

        // 第二步：逐片转写
        let mut all_segments: Vec<AsrSegment> = Vec::new();
        let mut text_parts: Vec<String> = Vec::new();
        let mut asr_model: Option<String> = None;

        for (i, chunk) in chunks.iter().enumerate() {
            eprintln!(
                "[VoiceDrawer] 转写分片 {}/{}（{:.0}s - {:.0}s）",
                i + 1,
                chunks.len(),
                chunk.start_secs,
                chunk.start_secs + chunk.duration_secs
            );

            let scope = asr_chunk_scope(&manifest, i, chunk.start_secs, chunk.duration_secs)?;
            let checkpoint = chunk_checkpoint_path(checkpoint_dir, i);
            let result = match load_chunk_checkpoint(&checkpoint, &scope) {
                Some(saved) => {
                    eprintln!(
                        "[VoiceDrawer] 分片 {}/{} 复用上次成功的结果",
                        i + 1,
                        chunks.len()
                    );
                    saved
                }
                None => {
                    let result = provider
                        .transcribe_with_prompt(&chunk.path, lang, prompt)
                        .await
                        .map_err(|e| {
                            TaskError::classified(
                                format!("分片 {}/{} 转写失败: {e}", i + 1, chunks.len()),
                                e.is_retryable(),
                            )
                        })?;
                    if let Err(e) = save_chunk_checkpoint(&checkpoint, &scope, &result) {
                        eprintln!("[VoiceDrawer] 保存分片断点失败（不影响本次转写）: {e}");
                    }
                    result
                }
            };
            if asr_model.is_none() && !result.model.trim().is_empty() {
                asr_model = Some(result.model.clone());
            }

            if !result.text.trim().is_empty() {
                text_parts.push(result.text);
            }

            // 分片内的段落时间戳是**局部**的，转成全局
            for s in result.segments {
                all_segments.push(AsrSegment {
                    start_ms: (s.start_ms as f64 + chunk.start_secs * 1000.0).round() as i64,
                    end_ms: (s.end_ms as f64 + chunk.start_secs * 1000.0).round() as i64,
                    text: s.text,
                    speaker: s.speaker,
                });
            }
        }

        // 第三步：按时间轴去重（重叠区内容只保留一份）
        all_segments.sort_by_key(|s| (s.start_ms, s.end_ms));
        crate::tasks::chunk::dedup_segments(&mut all_segments);

        // 文本也按段落重建，保证与去重后的段落一致
        let text = if all_segments.is_empty() {
            text_parts.join("\n")
        } else {
            all_segments
                .iter()
                .map(|s| s.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };

        // 注意：这里不能清断点 —— 调用方还要把结果 upsert 进数据库，
        // upsert 失败后的重试需要靠断点跳过已成功的分片。
        Ok((text, all_segments, asr_model))
    }

    /// 执行 LLM 任务：整理 ASR 文本并写入 polished_text。
    pub async fn run_llm(&self, recording_uuid: &str) -> Result<(), TaskError> {
        let cfg = self.cfg();

        let (transcript_uuid, raw_text, segments, chosen_template, base_polished): (
            Option<String>,
            Option<String>,
            Vec<AsrSegment>,
            Option<i64>,
            Option<String>,
        ) = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            // 整理的对象：优先 ASR 原文，没有再退到用户编辑稿。
            // 太窄（只认 raw_asr_text）会造出「有文稿却整理不了」的死角 ——
            // 例如只导入/手写过编辑稿的录音。
            // 历史回收缺陷可能给同一录音留下多份文稿；固定取最近更新的一份，
            // 而不是让 query_row 因「返回多行」报错、导致整理彻底失败。
            let row: Option<(Option<String>, Option<String>, Option<i64>, Option<String>)> = db
                .query_row(
                    "SELECT uuid,
                            COALESCE(NULLIF(TRIM(raw_asr_text),''),
                                     NULLIF(TRIM(edit_content),'')),
                            template_id,
                            polished_text
                     FROM transcript WHERE recording_uuid = ?1
                     ORDER BY updated_at DESC, id DESC LIMIT 1",
                    rusqlite::params![recording_uuid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()
                .map_err(|e| format!("查询对应文稿失败: {e}"))?;
            let (uuid, text, chosen_template, base_polished) = row.ok_or("未找到对应的文稿")?;
            let segs = {
                let mut stmt = db
                    .prepare(
                        "SELECT start_ms, end_ms, text, speaker FROM transcript_segment
                         WHERE transcript_uuid = ?1 ORDER BY idx",
                    )
                    .map_err(|e| format!("查询段落失败: {e}"))?;
                let v: Vec<AsrSegment> = stmt
                    .query_map(rusqlite::params![uuid], |r| {
                        Ok(AsrSegment {
                            start_ms: r.get(0)?,
                            end_ms: r.get(1)?,
                            text: r.get(2)?,
                            speaker: r.get(3)?,
                        })
                    })
                    .map_err(|e| format!("查询段落失败: {e}"))?
                    .filter_map(|r| r.ok())
                    .collect();
                v
            };
            (uuid, text, segs, chosen_template, base_polished)
        };

        let raw_text = raw_text.unwrap_or_default();
        if raw_text.trim().is_empty() {
            let msg = "没有可整理的文本：转写稿与编辑稿都是空的".to_string();
            self.set_recording_status(recording_uuid, "failed", Some(msg.clone()))?;
            return Err(msg.into());
        }

        self.set_recording_status(recording_uuid, "processing", None)?;

        // ── 构建 LLM 提供者 ──
        let provider = self.build_llm_provider(&cfg)?;

        // ── 模板：优先本次/该文稿记下的选择，未选时用默认（用户可在
        // 「提示词」面板里改，含系统提示词）──
        let p = self
            .resolve_prompt(
                chosen_template.or(cfg.llm.template_id),
                crate::llm::prompt::APPLIES_SUMMARIZE,
            )
            .await;

        // ── 整理 ──
        // Map 分片缓存的作用域：录音/文稿/输入哈希 + 提供者 + 模型与生成参数。
        // 作用域变化就不命中旧结果；见 Summarizer::with_chunk_cache。
        let cache_scope = format!(
            "{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}{}\u{1f}",
            recording_uuid,
            transcript_uuid.as_deref().unwrap_or_default(),
            provider.name(),
            cfg.llm.model,
            cfg.llm.base_url,
            cfg.llm.temperature,
            cfg.llm.max_tokens,
            blake3::hash(raw_text.as_bytes()).to_hex(),
        );
        self.chunk_cache
            .retain_current_scope(recording_uuid, &cache_scope);
        let summarizer = Summarizer::new(provider, p.user)
            .with_system_prompts(p.system, p.map_system, p.reduce_system)
            .with_map_threshold(cfg.llm.map_threshold_tokens)
            .with_concurrency(cfg.tasks.concurrency.max(1))
            .with_chunk_cache(self.chunk_cache.clone(), cache_scope.clone());

        let polished = summarizer
            .summarize(&raw_text, &segments, cfg.language.code())
            .await
            .map_err(|e| {
                // 整理失败不该把整条录音判死：转写稿仍然可用，
                // 状态退回「已转写」，错误留在 error_msg 与任务行里。
                let msg = format!("LLM 整理失败: {e}");
                let _ = self.set_recording_status(recording_uuid, "transcribed", Some(msg.clone()));
                TaskError::classified(msg, e.is_retryable())
            })?;

        // LLM 用繁体提问时会照抄繁体回来，与 ASR 走同一套简繁规则
        let polished = if should_simplify(&cfg, Some(cfg.language.code())) {
            crate::zh::to_simplified(&polished).into_owned()
        } else {
            polished
        };

        // ── 写回 ──
        //
        // 正文更新与检索索引在同一个事务里：中途失败不会留下「纪要已更新、
        // 索引还是旧的」这种搜索与内容对不上的状态。
        if let Some(uuid) = &transcript_uuid {
            let mut db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            let tx = db
                .transaction()
                .map_err(|e| format!("开启整理写回事务失败: {e}"))?;
            write_polished_if_unchanged(
                &tx,
                uuid,
                base_polished.as_deref(),
                &polished,
                &cfg.llm.model,
            )?;
            // 更新检索索引：索引完整正文（编辑稿 + 提炼稿 + 原文），
            // 否则整理完成后用户在搜索框里找不到只在原文出现过的细节。
            // 索引写入失败必须随事务回滚：不能留下「纪要已更新但搜不到」的状态。
            crate::reindex_transcript(&tx, uuid)?;
            tx.commit().map_err(|e| format!("提交整理结果失败: {e}"))?;
        }

        self.set_recording_status(recording_uuid, "success", None)?;

        // 归档是整理完成后的附属动作：只改 archive_file_path / archive_error，
        // 失败不回滚 status —— 纪要已经写好，音频归档失败不该让整条录音显示失败。
        self.archive_after_refine(recording_uuid, &cfg).await;
        // 成功后清掉本次 Map 分片缓存：下次手动重新整理会重新调用 LLM，
        // 而不是静默复用上次成功的分片结果（缓存只为队列重试服务）。
        self.chunk_cache.clear_scope(&cache_scope);
        Ok(())
    }

    /// 纪要润色：对当前定稿（编辑稿 → 提炼稿 → 原始 ASR）应用润色模板，
    /// 结果写回 `polished_text`（不动 `raw_asr_text` 与用户编辑稿 `edit_content`）。
    pub async fn run_polish(&self, recording_uuid: &str) -> Result<(), TaskError> {
        let cfg = self.cfg();

        let (transcript_uuid, polished_old, chosen_template): (
            String,
            Option<String>,
            Option<i64>,
        ) = {
            let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            db.query_row(
                "SELECT uuid, polished_text, polish_template_id
                 FROM transcript WHERE recording_uuid = ?1
                 ORDER BY updated_at DESC, id DESC LIMIT 1",
                rusqlite::params![recording_uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| format!("未找到对应的文稿: {e}"))?
        };

        // 纪要润色只针对「纪要稿」(polished_text)：用户编辑稿 edit_content 既不作为输入，也不被覆盖
        let source = polished_old.clone().unwrap_or_default();
        if source.trim().is_empty() {
            return Err(TaskError::from(
                "没有可润色的纪要稿；请先在文稿库整理".to_string(),
            ));
        }

        let provider = self.build_llm_provider(&cfg)?;
        let p = self
            .resolve_prompt(chosen_template, crate::llm::prompt::APPLIES_POLISH)
            .await;
        let summarizer = Summarizer::new(provider, p.user)
            .with_system_prompts(p.system, p.map_system, p.reduce_system)
            .with_map_threshold(cfg.llm.map_threshold_tokens)
            .with_concurrency(cfg.tasks.concurrency.max(1));

        let out = summarizer
            .summarize(&source, &[], cfg.language.code())
            .await
            .map_err(|e| TaskError::classified(format!("LLM 润色失败: {e}"), e.is_retryable()))?;

        // LLM 用繁体提问时会照抄繁体回来，与 ASR / 整理走同一套简繁规则
        let out = if should_simplify(&cfg, Some(cfg.language.code())) {
            crate::zh::to_simplified(&out).into_owned()
        } else {
            out
        };

        let mut db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let tx = db
            .transaction()
            .map_err(|e| format!("开启润色写回事务失败: {e}"))?;
        write_polished_if_unchanged(
            &tx,
            &transcript_uuid,
            polished_old.as_deref(),
            &out,
            &cfg.llm.model,
        )?;
        crate::reindex_transcript(&tx, &transcript_uuid)?;
        tx.commit().map_err(|e| format!("提交润色结果失败: {e}"))?;
        Ok(())
    }

    /// 整理成功后按配置归档音频。
    ///
    /// 单独成方法是为了把「归档失败不影响主流程」固定在调用点：内部错误
    /// 只写 `archive_error`，不向外传播。
    async fn archive_after_refine(&self, recording_uuid: &str, cfg: &AppConfig) {
        if cfg.archive.strategy == ArchiveStrategy::None {
            return;
        }
        let dir = match crate::paths::archive_audio_dir() {
            Ok(d) => d,
            Err(e) => {
                eprintln!("[VoiceDrawer] 无法定位归档目录: {e}");
                return;
            }
        };

        // 只短暂持锁读库：复制 / 移动在锁外做，几百 MB 的录音不会把界面卡住。
        let job = {
            let db = match self.db.lock() {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("[VoiceDrawer] 数据库锁已中毒，跳过归档 {recording_uuid}");
                    return;
                }
            };
            match crate::library::archive::prepare_archive(
                &db,
                &dir,
                cfg.archive.strategy,
                recording_uuid,
            ) {
                Ok(Some(job)) => job,
                Ok(None) => return,
                Err(e) => {
                    eprintln!("[VoiceDrawer] 录音 {recording_uuid} 归档失败: {e}");
                    return;
                }
            }
        };

        // 复制 / 移动几百 MB 是同步阻塞 IO，必须在阻塞线程池执行：
        // 在 async 任务里直接跑会占住 Tokio worker（整理/模型请求的调度也会受害）。
        let job_for_copy = job.clone();
        let dest = match tokio::task::spawn_blocking(move || {
            crate::library::archive::run_archive(&job_for_copy)
        })
        .await
        {
            Ok(Ok(d)) => d,
            Ok(Err(e)) => {
                if let Ok(db) = self.db.lock() {
                    crate::library::archive::record_archive_error(&db, recording_uuid, &e);
                }
                eprintln!("[VoiceDrawer] 录音 {recording_uuid} 归档失败: {e}");
                return;
            }
            Err(e) => {
                let e = format!("归档任务异常: {e}");
                if let Ok(db) = self.db.lock() {
                    crate::library::archive::record_archive_error(&db, recording_uuid, &e);
                }
                eprintln!("[VoiceDrawer] 录音 {recording_uuid} 归档失败: {e}");
                return;
            }
        };

        // 先在独立语句里取锁、提交、释放 guard：guard 不能跨越下面的 await。
        let commit_result = match self.db.lock() {
            Ok(db) => Some(crate::library::archive::commit_archive(&db, &job, &dest)),
            Err(_) => None,
        };
        match commit_result {
            Some(Ok(())) => {
                eprintln!(
                    "[VoiceDrawer] 录音 {recording_uuid} 已归档: {}",
                    crate::paths::redact_path(&dest)
                );
            }
            Some(Err(e)) => {
                eprintln!("[VoiceDrawer] 录音 {recording_uuid} 归档失败: {e}");
            }
            None => {
                // 写不进库就把文件恢复原位，别留下「文件已搬走、库里还指向旧路径」的状态
                let job_for_rollback = job.clone();
                let dest_for_rollback = dest.clone();
                let result = tokio::task::spawn_blocking(move || {
                    crate::library::archive::rollback_archive_files(
                        &job_for_rollback,
                        &dest_for_rollback,
                    )
                })
                .await;
                match result {
                    Ok(Ok(())) => {
                        eprintln!("[VoiceDrawer] 数据库锁已中毒，归档已回滚 {recording_uuid}")
                    }
                    Ok(Err(e)) => {
                        eprintln!(
                            "[VoiceDrawer] 数据库锁已中毒，归档回滚失败 {recording_uuid}: {e}"
                        )
                    }
                    Err(e) => {
                        eprintln!(
                            "[VoiceDrawer] 数据库锁已中毒，归档回滚任务异常 {recording_uuid}: {e}"
                        )
                    }
                }
            }
        }
    }

    /// 构建 ASR 提供者：**远端优先，本地插件兜底**。
    ///
    /// 远端配置「有效」= base_url、model 非空且 API Key 能取到。有效就走远端，
    /// 按 provider 选择构建 ASR 提供者。
    ///
    /// 与向量库同构：**显式选择、不隐式回落**。选了远端就用远端（失败报错），
    /// 选了本地就用本地（失败报错）；本地模式支持 `local_plugin_id` 指定插件，
    /// `None` 时自动选第一个可用插件（与插件页扫描顺序一致）。
    async fn build_asr_provider(&self, cfg: &AppConfig) -> Result<Arc<dyn AsrProvider>, TaskError> {
        match cfg.asr.provider {
            crate::config::AsrProvider::Local => {
                let plugin = if let Some(id) = &cfg.asr.local_plugin_id {
                    if id.trim().is_empty() {
                        crate::asr::local::first_usable_plugin()
                    } else {
                        crate::asr::local::find_first_usable_plugin_by_id(id)
                    }
                    .ok_or_else(|| {
                        TaskError::classified(format!("未找到本地 ASR 插件：{id}"), false)
                    })?
                } else {
                    crate::asr::local::first_usable_plugin().ok_or_else(|| {
                        TaskError::classified(
                            "未找到可用的本地 ASR 插件（把 whisper-cli 放进 plugins/asr/ 后重试）"
                                .to_string(),
                            false,
                        )
                    })?
                };
                eprintln!(
                    "[VoiceDrawer] ASR 提供者：本地插件 {}（{}）",
                    plugin.manifest.id,
                    plugin.dir.display()
                );
                Ok(Arc::new(LocalAsrProvider::new(plugin)))
            }
            crate::config::AsrProvider::Remote => {
                if cfg.asr.base_url.trim().is_empty() || cfg.asr.model.trim().is_empty() {
                    return Err(TaskError::classified(
                        "远端 ASR 的 Base URL / 模型未填写".to_string(),
                        false,
                    ));
                }
                let key = secrets::resolve(&cfg.asr.api_key_ref).map_err(|e| {
                    TaskError::classified(format!("远端 ASR 密钥不可用：{e}"), false)
                })?;
                let p = RemoteAsrProvider::new(
                    cfg.asr.base_url.clone(),
                    key,
                    cfg.asr.model.clone(),
                    std::time::Duration::from_secs(cfg.asr.timeout_secs),
                )
                .map_err(|e| TaskError::classified(e.to_string(), false))?;
                eprintln!("[VoiceDrawer] ASR 提供者：远端 {}", cfg.asr.base_url);
                Ok(Arc::new(p))
            }
        }
    }

    /// 构建 LLM 提供者
    ///
    /// 用户在模型设置里停用 LLM 后，任何整理动作都会在这里拿到明确的错误 ——
    /// 自动整理在入队前就已跳过（见 `auto_llm_enabled`），只有手动点「整理」会看到它。
    fn build_llm_provider(&self, cfg: &AppConfig) -> Result<Arc<dyn LlmProvider>, TaskError> {
        if !cfg.llm.enabled {
            return Err(TaskError::classified(
                "LLM 已在模型设置中停用".to_string(),
                false,
            ));
        }
        let key =
            secrets::resolve(&cfg.llm.api_key_ref).map_err(|e| TaskError::classified(e, false))?;
        OpenAiLlmProvider::new(
            cfg.llm.base_url.clone(),
            key,
            cfg.llm.model.clone(),
            std::time::Duration::from_secs(cfg.llm.timeout_secs),
            Some(cfg.llm.temperature),
            Some(cfg.llm.max_tokens),
        )
        .map(|p| Arc::new(p) as Arc<dyn LlmProvider>)
        .map_err(|e| TaskError::classified(e.to_string(), false))
    }

    /// 解析本次要用的提示词（user + 三段系统提示词）。
    ///
    /// 优先级与回落逻辑都在 [`crate::llm::prompt::resolve`] 里；这里只负责取锁。
    async fn resolve_prompt(
        &self,
        template_id: Option<i64>,
        applies_to: &str,
    ) -> crate::llm::prompt::ResolvedPrompt {
        let db = self.db.lock().ok();
        match db.as_ref() {
            Some(db) => crate::llm::prompt::resolve(db, template_id, applies_to),
            None => crate::llm::prompt::ResolvedPrompt::builtin(applies_to),
        }
    }

    /// 更新录音状态
    fn set_recording_status(
        &self,
        uuid: &str,
        status: &str,
        error: Option<String>,
    ) -> Result<(), String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        db.execute(
            "UPDATE recording SET status = ?1, error_msg = ?2, updated_at = ?3 WHERE uuid = ?4",
            rusqlite::params![status, error, chrono::Utc::now().timestamp(), uuid],
        )
        .map_err(|e| format!("更新录音状态失败: {e}"))?;
        Ok(())
    }

    /// 任务失败后的状态收口。
    ///
    /// 只在当前状态仍是 `processing` 时改写 —— 失败路径里已经写好的
    /// `failed` / `transcribed`（连同 `error_msg`）不该被覆盖。
    /// 这是「任务抛错、录音永远停在处理中」的唯一兜底点：执行器在
    /// `run_asr` / `run_llm` 返回 `Err` 后调用它，把状态按数据事实落定。
    pub fn settle_status(&self, recording_uuid: &str, status: &str, error: Option<&str>) {
        let Ok(db) = self.db.lock() else {
            eprintln!("[VoiceDrawer] 数据库锁已中毒，无法落定录音状态 {recording_uuid}");
            return;
        };
        let _ = db.execute(
            "UPDATE recording
                SET status = ?1,
                    error_msg = COALESCE(?2, error_msg),
                    updated_at = ?3
              WHERE uuid = ?4 AND status = 'processing'",
            rusqlite::params![
                status,
                error,
                chrono::Utc::now().timestamp(),
                recording_uuid
            ],
        );
    }

    /// 更新录音时长（秒）
    ///
    /// 时长以归一化后的真实采样数为准 —— 录音机写进文件头的时长常常是错的，
    /// 而界面上显示的是数据库里这一列。
    fn set_recording_duration(&self, uuid: &str, secs: f64) -> Result<(), String> {
        let db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        db.execute(
            "UPDATE recording SET duration = ?1, updated_at = ?2 WHERE uuid = ?3",
            rusqlite::params![secs, chrono::Utc::now().timestamp(), uuid],
        )
        .map_err(|e| format!("更新录音时长失败: {e}"))?;
        Ok(())
    }

    /// 写入或更新文稿与段落
    ///
    /// 所有写操作在**一个事务**里完成：正文、旧纪要清理、段落、检索索引要么
    /// 全部生效、要么全部回滚。中途崩溃不会留下「正文是新的、段落还是旧的」
    /// 这种时间轴对不上的半套状态。
    fn upsert_transcript(
        &self,
        recording_uuid: &str,
        text: &str,
        segments: &[AsrSegment],
        asr_model: Option<&str>,
        asr_engine: Option<&str>,
    ) -> Result<(), String> {
        let asr_model = asr_model.filter(|m| !m.trim().is_empty());
        let asr_engine = asr_engine.filter(|e| !e.trim().is_empty());
        let now = chrono::Utc::now().timestamp();
        let mut db = self.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let tx = db
            .transaction()
            .map_err(|e| format!("开启文稿事务失败: {e}"))?;

        // 标题：从 ASR 文本首句提取（最多 30 字）
        let title = text
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim().chars().take(30).collect::<String>())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "未命名录音".to_string());

        // 当前录音文件哈希：写进 asr_source_hash，用于判断转写是否还对得上音频。
        // 文件在外部被替换后，扫描能凭它识别「转写是旧的」，不必只靠 status 猜。
        let audio_hash: Option<String> = tx
            .query_row(
                "SELECT content_hash FROM recording WHERE uuid = ?1",
                rusqlite::params![recording_uuid],
                |r| r.get(0),
            )
            .ok();

        // 已存在则更新，否则新建
        let existing: Option<(String, Option<String>)> = tx
            .query_row(
                "SELECT uuid, raw_asr_text FROM transcript WHERE recording_uuid = ?1
                 ORDER BY updated_at DESC, id DESC LIMIT 1",
                rusqlite::params![recording_uuid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("查询已有文稿失败: {e}"))?;

        // 转写前在录音库选定的整理模板（None = 默认模板）；转写阶段文稿可能
        // 还不存在，所以先记在 recording 上，这里复制到 transcript.template_id。
        let chosen_template: Option<i64> = tx
            .query_row(
                "SELECT summarize_template_id FROM recording WHERE uuid = ?1",
                rusqlite::params![recording_uuid],
                |r| r.get(0),
            )
            .optional()
            .ok()
            .flatten();

        let transcript_uuid = match existing {
            Some((u, old_raw)) => {
                // 转写内容变了，旧纪要就不再对应这段文字：清掉 polished_text、
                // llm_model 与该文稿的知识库索引。用户手写的 edit_content 不动
                // （那是他的稿子），由编辑器按 edit_base_hash 提示「基于旧转写」。
                let raw_changed = old_raw.as_deref().map(str::trim).unwrap_or("") != text.trim();
                if raw_changed {
                    tx.execute(
                        "UPDATE transcript
                            SET raw_asr_text = ?1, polished_text = NULL, llm_model = NULL,
                                asr_source_hash = ?2, updated_at = ?3, template_id = ?5
                          WHERE uuid = ?4",
                        rusqlite::params![text, audio_hash, now, u, chosen_template],
                    )
                    .map_err(|e| format!("更新文稿失败: {e}"))?;
                    crate::kb::store::remove_transcript(&tx, &u)
                        .map_err(|e| format!("清理旧知识库索引失败: {e}"))?;
                    eprintln!(
                        "[VoiceDrawer] 录音 {recording_uuid} 的转写内容已更新，旧纪要与知识库索引已清除"
                    );
                } else {
                    tx.execute(
                        "UPDATE transcript
                            SET raw_asr_text = ?1, asr_source_hash = ?2, updated_at = ?3,
                                template_id = ?5
                          WHERE uuid = ?4",
                        rusqlite::params![text, audio_hash, now, u, chosen_template],
                    )
                    .map_err(|e| format!("更新文稿失败: {e}"))?;
                }
                u
            }
            None => {
                let u = uuid::Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO transcript (uuid, recording_uuid, title, raw_asr_text, edit_content,
                                             asr_source_hash, created_at, updated_at, template_id)
                     VALUES (?1, ?2, ?3, ?4, '', ?5, ?6, ?6, ?7)",
                    rusqlite::params![u, recording_uuid, title, text, audio_hash, now, chosen_template],
                )
                .map_err(|e| format!("创建文稿失败: {e}"))?;
                u
            }
        };

        // 模型来源属于本次转写结果：与正文、段落、索引同一事务。保留
        // AsrResult.model 的原值（本地是模型文件名，远端是配置的模型标识）；
        // 空串按 NULL 写，重新转写同文换模型时也要更新。asr_engine 另存
        // 本地/远端类别与插件标识，供列表「来源」悬停显示。
        tx.execute(
            "UPDATE transcript SET asr_model = ?1, asr_engine = ?2 WHERE uuid = ?3",
            rusqlite::params![asr_model, asr_engine, transcript_uuid],
        )
        .map_err(|e| format!("更新文稿 ASR 模型来源失败: {e}"))?;
        tx.execute(
            "UPDATE recording SET asr_model = ?1, asr_engine = ?2 WHERE uuid = ?3",
            rusqlite::params![asr_model, asr_engine, recording_uuid],
        )
        .map_err(|e| format!("更新录音 ASR 模型来源失败: {e}"))?;

        // 段落（先清后写，保证幂等）
        tx.execute(
            "DELETE FROM transcript_segment WHERE transcript_uuid = ?1",
            rusqlite::params![transcript_uuid],
        )
        .map_err(|e| format!("清理旧段落失败: {e}"))?;

        for (i, s) in segments.iter().enumerate() {
            tx.execute(
                "INSERT INTO transcript_segment
                 (transcript_uuid, idx, start_ms, end_ms, speaker, text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                rusqlite::params![
                    transcript_uuid,
                    i as i64,
                    s.start_ms,
                    s.end_ms,
                    s.speaker,
                    s.text
                ],
            )
            .map_err(|e| format!("写入段落失败: {e}"))?;
        }

        // 转写写入后立即更新检索索引：`ensure_index` 只在启动时补「缺行」，
        // 不会重扫已有行，所以本次会话内新建/更新的文稿必须当场索引。
        // 索引正文由 reindex_transcript 统一拼接（编辑稿 + 提炼稿 + 原文）。
        // 索引失败同样要回滚转写写回，不能吞掉错误只留下正文与索引不一致。
        crate::reindex_transcript(&tx, &transcript_uuid)?;

        tx.commit().map_err(|e| format!("提交文稿事务失败: {e}"))?;
        Ok(())
    }
}

/// 内置兜底用户提示词模板。
///
/// 文案真源是 [`crate::llm::prompt::BUILTIN_MEETING_USER`] —— 这里只做别名，
/// 避免网关文案在两处各存一份后各自漂移。
pub const DEFAULT_TEMPLATE: &str = crate::llm::prompt::BUILTIN_MEETING_USER;

/// 这段文本是否需要做繁转简。
///
/// 两个条件同时成立才转：用户开启了简繁转换，且识别语言是中文。
/// 语言未知时按中文处理（本产品的主场景就是中文会议）。
fn should_simplify(cfg: &AppConfig, lang: Option<&str>) -> bool {
    if !cfg.text.chinese_simplified {
        return false;
    }
    let Some(lang) = lang else {
        return true;
    };
    let tag = lang
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(tag.as_str(), "zh" | "cmn" | "chinese")
}

/// 分片后合并段落的辅助（供测试与外部调用）
pub fn merge_chunk_segments(chunks: &[crate::tasks::chunk::Chunk]) -> Vec<AsrSegment> {
    merge_segments(chunks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_dir_guard_cleans_temp_files_even_without_success_path() {
        let dir = tempfile::tempdir().unwrap();
        let chunk_dir = dir.path().join("chunks/r1");
        std::fs::create_dir_all(&chunk_dir).unwrap();
        std::fs::write(chunk_dir.join("normalized.wav"), b"temporary").unwrap();
        {
            let _guard = ChunkDirGuard(chunk_dir.clone());
        }
        assert!(
            !chunk_dir.exists(),
            "提前返回/失败路径也必须清掉临时分片目录"
        );
        assert!(dir.path().exists(), "只清理自己的临时目录，不动父目录");
    }

    #[test]
    fn default_template_has_placeholder() {
        assert!(DEFAULT_TEMPLATE.contains("{{transcript}}"));
    }

    #[test]
    fn default_template_has_required_sections() {
        assert!(DEFAULT_TEMPLATE.contains("## 决策与结论"));
        assert!(DEFAULT_TEMPLATE.contains("## 待办事项"));
    }

    #[test]
    fn simplify_only_for_chinese() {
        let mut cfg = AppConfig::default();
        assert!(cfg.text.chinese_simplified, "默认开启简繁转换");

        // 中文（含带地区的标签）要转
        for lang in ["zh", "zh-CN", "zh_CN", "cmn"] {
            assert!(should_simplify(&cfg, Some(lang)), "{lang} 应转简体");
        }
        // 其他语言不转：日文汉字也在 T2s 映射表里，转了就改坏正文
        for lang in ["ja", "en", "ko", "zhx"] {
            assert!(!should_simplify(&cfg, Some(lang)), "{lang} 不该转");
        }
        // 语言未知按中文处理
        assert!(should_simplify(&cfg, None));

        // 用户关掉开关后一律不转
        cfg.text.chinese_simplified = false;
        assert!(!should_simplify(&cfg, Some("zh")));
    }

    #[test]
    fn retranscribe_clears_stale_polished_but_keeps_user_edit() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at)
             VALUES ('r1', 'external', 'C:/x.wav', 'newhash', 1, 0, 'processing', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript (uuid, recording_uuid, title, raw_asr_text, polished_text,
                                     edit_content, llm_model, asr_source_hash, edit_base_hash,
                                     created_at, updated_at)
             VALUES ('t1', 'r1', 't', 'old text', 'old summary', 'my draft', 'old-model',
                     'oldhash', 'oldhash', 0, 0)",
            [],
        )
        .unwrap();

        let db = Arc::new(std::sync::Mutex::new(conn));
        let cfg = Arc::new(std::sync::Mutex::new(AppConfig::default()));
        let p = Pipeline::new(db.clone(), cfg);

        p.upsert_transcript(
            "r1",
            "new text",
            &[],
            Some("model-v1.bin"),
            Some("local:asr.test:model-v1.bin"),
        )
        .unwrap();

        let guard = db.lock().unwrap();
        type FirstWriteRow = (
            String,
            Option<String>,
            String,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
        );
        let (raw, polished, edit, llm, hash, asr_model, asr_engine): FirstWriteRow = guard
            .query_row(
                "SELECT raw_asr_text, polished_text, edit_content, llm_model, asr_source_hash, asr_model, asr_engine
                   FROM transcript WHERE uuid = 't1'",
                [],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                    ))
                },
            )
            .unwrap();
        assert_eq!(raw, "new text");
        assert!(polished.is_none(), "转写变了，旧纪要必须清掉");
        assert_eq!(edit, "my draft", "用户手稿不能被自动清空");
        assert!(llm.is_none(), "旧模型标记要一起清掉");
        assert_eq!(hash, "newhash", "要记录新音频的哈希");
        assert_eq!(asr_model.as_deref(), Some("model-v1.bin"));
        assert_eq!(asr_engine.as_deref(), Some("local:asr.test:model-v1.bin"));

        // 转写内容没变时保留已有的提炼稿，避免用户点一次「重新转写」就白丢整理结果
        guard
            .execute(
                "UPDATE transcript SET polished_text = 'keep' WHERE uuid = 't1'",
                [],
            )
            .unwrap();
        drop(guard);
        p.upsert_transcript(
            "r1",
            "new text",
            &[],
            Some("model-v2.bin"),
            Some("remote:whisper-1"),
        )
        .unwrap();
        let guard = db.lock().unwrap();
        type ModelRow = (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let (polished, transcript_model, recording_model, transcript_engine, recording_engine): ModelRow =
            guard
            .query_row(
                "SELECT t.polished_text, t.asr_model, r.asr_model, t.asr_engine, r.asr_engine
                   FROM transcript t JOIN recording r ON r.uuid = t.recording_uuid
                  WHERE t.uuid = 't1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        assert_eq!(polished.as_deref(), Some("keep"));
        assert_eq!(
            transcript_model.as_deref(),
            Some("model-v2.bin"),
            "同文换模型也要更新来源"
        );
        assert_eq!(recording_model.as_deref(), Some("model-v2.bin"));
        assert_eq!(transcript_engine.as_deref(), Some("remote:whisper-1"));
        assert_eq!(recording_engine.as_deref(), Some("remote:whisper-1"));

        // 空白模型标识按 NULL 写；重新转写时清掉旧值
        drop(guard);
        p.upsert_transcript("r1", "new text", &[], Some("   "), Some("  "))
            .unwrap();
        let guard = db.lock().unwrap();
        let (transcript_model, recording_model, transcript_engine, recording_engine): (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        ) = guard
            .query_row(
                "SELECT t.asr_model, r.asr_model, t.asr_engine, r.asr_engine FROM transcript t
                   JOIN recording r ON r.uuid = t.recording_uuid WHERE t.uuid = 't1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap();
        assert!(transcript_model.is_none());
        assert!(recording_model.is_none());
        assert!(transcript_engine.is_none());
        assert!(recording_engine.is_none());
    }

    #[test]
    fn asr_engine_id_distinguishes_remote_and_local() {
        let stub = ChunkAsrStub {
            calls: Arc::new(std::sync::Mutex::new(Vec::new())),
            fail_on: Arc::new(std::sync::Mutex::new(None)),
        };
        let mut cfg = AppConfig::default();
        cfg.asr.provider = crate::config::AsrProvider::Remote;
        cfg.asr.model = "whisper-1".into();
        assert_eq!(
            asr_engine_id(&cfg, &stub, Some("whisper-1")),
            "remote:whisper-1"
        );
        cfg.asr.provider = crate::config::AsrProvider::Local;
        assert_eq!(
            asr_engine_id(&cfg, &stub, Some("ggml-small.bin")),
            "local:fake-chunk-asr:ggml-small.bin"
        );
        assert_eq!(asr_engine_id(&cfg, &stub, None), "local:fake-chunk-asr");
    }

    fn write_test_wav(path: &Path, secs: f64) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for _ in 0..(16_000.0 * secs) as u32 {
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
    }

    /// 假分片 ASR：按文件名记调用；`fail_on` 命中时失败（由测试手动恢复）。
    struct ChunkAsrStub {
        calls: Arc<std::sync::Mutex<Vec<String>>>,
        fail_on: Arc<std::sync::Mutex<Option<String>>>,
    }

    impl AsrProvider for ChunkAsrStub {
        fn transcribe<'a>(
            &'a self,
            audio: &'a Path,
            _lang: Option<&'a str>,
        ) -> crate::asr::AsrFuture<'a> {
            Box::pin(async move {
                let name = audio.file_name().unwrap().to_string_lossy().to_string();
                self.calls.lock().unwrap().push(name.clone());
                if self.fail_on.lock().unwrap().as_deref() == Some(name.as_str()) {
                    return Err(crate::asr::AsrError::Network("blip".to_string()));
                }
                Ok(crate::types::AsrResult {
                    text: format!("文字-{name}"),
                    segments: vec![AsrSegment {
                        start_ms: 0,
                        end_ms: 500,
                        text: format!("文字-{name}"),
                        speaker: None,
                    }],
                    model: "fake-asr".to_string(),
                    elapsed_ms: 1,
                })
            })
        }

        fn name(&self) -> &str {
            "fake-chunk-asr"
        }
    }

    fn chunk_stub_pipeline() -> Arc<Pipeline> {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        Pipeline::new(
            Arc::new(std::sync::Mutex::new(conn)),
            Arc::new(std::sync::Mutex::new(AppConfig::default())),
        )
    }

    #[tokio::test]
    async fn chunked_asr_reuses_persisted_chunk_results_after_retry() {
        let work = tempfile::tempdir().unwrap();
        let wav = work.path().join("norm.wav");
        write_test_wav(&wav, 6.0); // 16k/16bit mono → 192000 字节
        let chunk_dir = work.path().join("chunks");
        let ckpt_dir = work.path().join("checkpoints");
        // (64044-44)/32000 = 2 秒/片，6 秒被切成 3 片
        let params = ChunkParams {
            max_bytes: 64_044,
            overlap_secs: 0,
            sample_rate: 16_000,
        };
        let p = chunk_stub_pipeline();
        let calls = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let fail_on = Arc::new(std::sync::Mutex::new(Some("chunk_0001.wav".to_string())));
        let provider: Arc<dyn AsrProvider> = Arc::new(ChunkAsrStub {
            calls: calls.clone(),
            fail_on: fail_on.clone(),
        });

        // 第一次：第 0 片成功（结果已落盘），第 1 片失败 → 整体 Err
        let first = p
            .transcribe_chunked(
                "rec-1",
                "hash-v1",
                &provider,
                &wav,
                &params,
                &chunk_dir,
                &ckpt_dir,
                Some("zh"),
                Some("提示"),
            )
            .await;
        assert!(first.is_err(), "第 1 片失败应整体失败");
        assert_eq!(
            calls.lock().unwrap().as_slice(),
            ["chunk_0000.wav", "chunk_0001.wav"],
            "第 1 片失败后不应继续调用第 2 片"
        );
        assert!(
            ckpt_dir.join("chunk_0000.json").is_file(),
            "已成功的分片结果应落盘"
        );
        assert!(
            !ckpt_dir.join("chunk_0001.json").exists(),
            "失败的分片不应写断点"
        );

        // 重试：同一 Pipeline（同配置/参数），第 1 片恢复正常
        *fail_on.lock().unwrap() = None;
        let (text, segments, model) = p
            .transcribe_chunked(
                "rec-1",
                "hash-v1",
                &provider,
                &wav,
                &params,
                &chunk_dir,
                &ckpt_dir,
                Some("zh"),
                Some("提示"),
            )
            .await
            .unwrap();
        assert!(text.contains("文字-chunk_0000.wav"));
        assert!(text.contains("文字-chunk_0002.wav"));
        assert_eq!(segments.len(), 3);
        assert_eq!(model.as_deref(), Some("fake-asr"));
        assert_eq!(
            calls.lock().unwrap().as_slice(),
            [
                "chunk_0000.wav",
                "chunk_0001.wav",
                "chunk_0001.wav",
                "chunk_0002.wav"
            ],
            "重试应跳过已成功的第 0 片，只调用第 1、2 片"
        );
        assert!(
            ckpt_dir.join("chunk_0001.json").is_file(),
            "重试成功的分片结果也应落盘"
        );
        assert!(
            ckpt_dir.join("chunk_0002.json").is_file(),
            "转写完成后应保留断点，等文稿落库成功再清"
        );
    }

    #[test]
    fn asr_checkpoint_scope_binds_manifest_and_chunk_range() {
        let manifest = AsrCheckpointManifest {
            version: ASR_CHECKPOINT_VERSION,
            content_hash: "hash-v1".to_string(),
            language: Some("zh".to_string()),
            prompt: Some("提示".to_string()),
            max_bytes: 64_044,
            overlap_secs: 0,
            sample_rate: 16_000,
            provider: "remote|https://example.com|whisper-1".to_string(),
        };
        let scope1 = asr_chunk_scope(&manifest, 0, 0.0, 2.0).unwrap();
        assert_eq!(scope1, asr_chunk_scope(&manifest, 0, 0.0, 2.0).unwrap());

        assert_ne!(
            scope1,
            asr_chunk_scope(&manifest, 1, 2.0, 2.0).unwrap(),
            "分片序号变化必须换缓存键"
        );
        assert_ne!(
            scope1,
            asr_chunk_scope(&manifest, 0, 1.0, 2.0).unwrap(),
            "分片起点变化必须换缓存键"
        );
        assert_ne!(
            scope1,
            asr_chunk_scope(&manifest, 0, 0.0, 3.0).unwrap(),
            "分片范围变化必须换缓存键"
        );

        let mut changed_lang = manifest.clone();
        changed_lang.language = Some("en".to_string());
        assert_ne!(
            scope1,
            asr_chunk_scope(&changed_lang, 0, 0.0, 2.0).unwrap(),
            "语言变化必须换缓存键"
        );
        let mut changed_content = manifest.clone();
        changed_content.content_hash = "hash-v2".to_string();
        assert_ne!(
            scope1,
            asr_chunk_scope(&changed_content, 0, 0.0, 2.0).unwrap(),
            "内容版本变化必须换缓存键"
        );
        let mut changed_model = manifest.clone();
        changed_model.provider = "remote|https://example.com|whisper-2".to_string();
        assert_ne!(
            scope1,
            asr_chunk_scope(&changed_model, 0, 0.0, 2.0).unwrap(),
            "模型变化必须换缓存键"
        );

        let work = tempfile::tempdir().unwrap();
        let path = chunk_checkpoint_path(work.path(), 0);
        let result = crate::types::AsrResult {
            text: "结果".to_string(),
            segments: Vec::new(),
            model: "m".to_string(),
            elapsed_ms: 0,
        };
        save_chunk_checkpoint(&path, &scope1, &result).unwrap();
        let loaded = load_chunk_checkpoint(&path, &scope1).expect("相同作用域应命中");
        assert_eq!(loaded.text, "结果");
        assert!(
            load_chunk_checkpoint(&path, "another-scope").is_none(),
            "作用域不同必须拒绝"
        );
        std::fs::write(&path, b"not json").unwrap();
        assert!(
            load_chunk_checkpoint(&path, &scope1).is_none(),
            "损坏的断点应视为未命中"
        );
    }

    #[test]
    fn stale_asr_checkpoint_manifest_drops_old_chunk_results() {
        let work = tempfile::tempdir().unwrap();
        let dir = work.path().join("ckpt");
        let manifest = AsrCheckpointManifest {
            version: ASR_CHECKPOINT_VERSION,
            content_hash: "hash-v1".to_string(),
            language: Some("zh".to_string()),
            prompt: None,
            max_bytes: 64_044,
            overlap_secs: 0,
            sample_rate: 16_000,
            provider: "local|auto".to_string(),
        };
        begin_asr_checkpoints(&dir, &manifest).unwrap();
        let stale_chunk = chunk_checkpoint_path(&dir, 0);
        save_chunk_checkpoint(
            &stale_chunk,
            "scope-v1",
            &crate::types::AsrResult {
                text: "旧结果".to_string(),
                segments: Vec::new(),
                model: "m".to_string(),
                elapsed_ms: 0,
            },
        )
        .unwrap();
        assert!(stale_chunk.is_file());

        let mut changed = manifest.clone();
        changed.content_hash = "hash-v2".to_string();
        begin_asr_checkpoints(&dir, &changed).unwrap();
        assert!(!stale_chunk.exists(), "换了内容版本后旧分片断点必须作废");
        assert!(dir.join("manifest.json").is_file());
        // 同一 manifest 再来一次不应清掉已有进度
        save_chunk_checkpoint(
            &stale_chunk,
            "scope-v2",
            &crate::types::AsrResult {
                text: "新结果".to_string(),
                segments: Vec::new(),
                model: "m".to_string(),
                elapsed_ms: 0,
            },
        )
        .unwrap();
        begin_asr_checkpoints(&dir, &changed).unwrap();
        assert!(stale_chunk.is_file(), "相同 manifest 不能清掉已完成的分片");
    }

    #[test]
    fn orphan_asr_checkpoint_dirs_are_cleaned_but_active_ones_kept() {
        let work = tempfile::tempdir().unwrap();
        let dir = work.path().join("asr_checkpoints");
        std::fs::create_dir_all(dir.join("keep-me")).unwrap();
        std::fs::create_dir_all(dir.join("orphan-a")).unwrap();
        std::fs::write(dir.join("orphan-a").join("chunk_0000.json"), b"{}").unwrap();
        std::fs::write(dir.join("orphan-file.txt"), b"x").unwrap();
        let keep: std::collections::HashSet<String> =
            ["keep-me".to_string(), "not-present".to_string()]
                .into_iter()
                .collect();

        let removed = cleanup_orphan_asr_checkpoints_in(&dir, &keep);
        assert_eq!(removed, 1);
        assert!(dir.join("keep-me").is_dir(), "活跃任务断点必须保留");
        assert!(!dir.join("orphan-a").exists(), "孤儿断点目录必须清理");
        assert!(
            dir.join("orphan-file.txt").is_file(),
            "非目录文件不归断点清理管"
        );
    }

    #[test]
    fn stale_polish_result_is_not_written_over_newer_text() {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at)
             VALUES ('rec-1', 'external', 'C:/tmp/rec.wav', 'h', 1, 0, 'success', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript (uuid, recording_uuid, title, raw_asr_text,
                                     polished_text, edit_content, created_at, updated_at)
             VALUES ('t1', 'rec-1', 't', 'raw', '旧纪要', '', 0, 1)",
            [],
        )
        .unwrap();

        // 读取时是「旧纪要」，但期间被并发写成了「新纪要」：旧输入算出的润色结果必须被拒绝
        conn.execute(
            "UPDATE transcript SET polished_text = '新纪要' WHERE uuid = 't1'",
            [],
        )
        .unwrap();
        let err = write_polished_if_unchanged(&conn, "t1", Some("旧纪要"), "过期润色", "m")
            .expect_err("快照不一致时不得写入");
        assert!(err.contains("已被更新"), "错误应说明快照过期: {err}");
        let stored: String = conn
            .query_row(
                "SELECT polished_text FROM transcript WHERE uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, "新纪要", "较新的纪要不能被旧结果覆盖");

        // 快照一致时正常写入
        write_polished_if_unchanged(&conn, "t1", Some("新纪要"), "润色后", "m").unwrap();
        let stored: String = conn
            .query_row(
                "SELECT polished_text FROM transcript WHERE uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stored, "润色后");

        // 文稿已被删除：也不能复活或写回
        let err = write_polished_if_unchanged(&conn, "missing", None, "x", "m")
            .expect_err("文稿不存在时应失败");
        assert!(err.contains("已被删除"), "错误应说明文稿已删除: {err}");
    }
}
