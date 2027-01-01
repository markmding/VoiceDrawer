//! VoiceDrawer · 声屉 —— 模型连通性自检
//!
//! 模型设置页的「测试有效性」按钮走这里：发一次**最小请求**，回报
//! 成功/失败、耗时与原因，不写任何业务数据、不入队、不落盘。
//!
//! 复用真实提供者（[`RemoteAsrProvider`] / [`OpenAiLlmProvider`] /
//! [`RemoteEmbeddingProvider`]）而不是另写一套 HTTP 调用 —— 自检的意义就是
//! 「用户点导出时用的那条代码路径能不能跑通」，另写一套会测出与真实情况不符的结果。
//!
//! 超时统一压到 5–20 秒：配置里的 10 分钟超时是给长录音转写用的，
//! 测试按钮等 10 分钟等于没有反馈。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::asr::AsrProvider;
use crate::asr::local::LocalAsrProvider;
use crate::asr::remote::{RemoteAsrProvider, probe_audio_rejected};
use crate::config::{KbConfig, KbProvider, LlmConfig, RemoteAsrConfig};
use crate::kb::embedding::{EmbeddingProvider, RemoteEmbeddingProvider};
use crate::llm::LlmProvider;
use crate::llm::openai::OpenAiLlmProvider;
use crate::types::{ConnectivityTestResult, LlmMessage};

/// 连通性测试的临时探针路径，Drop 时自动清理。
///
/// 并发测试/多窗口若共用固定文件名，会互相覆盖或删掉对方正在转写的文件；
/// 每次调用用 pid + 进程内递增序号生成唯一名字。
struct TempProbe {
    path: PathBuf,
}

static NEXT_PROBE_ID: AtomicU64 = AtomicU64::new(0);

impl TempProbe {
    fn new() -> Self {
        let id = NEXT_PROBE_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "voicedrawer-asr-probe-{}-{id}.wav",
            std::process::id()
        ));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempProbe {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// 测试请求的超时区间（秒）
fn probe_timeout(configured_secs: u64) -> Duration {
    Duration::from_secs(configured_secs.clamp(5, 20))
}

/// 远端 ASR 探针的超时区间（秒）：首次请求可能触发服务商冷启动，20 秒偏紧。
fn asr_probe_timeout(configured_secs: u64) -> Duration {
    Duration::from_secs(configured_secs.clamp(5, 60))
}

/// 测试 ASR：按 provider 分派（与向量库的 [`test_kb`] 同构）。
///
/// - 远端：把一段 1 秒静音送去转写，只看接口是否通、鉴权是否过；
/// - 本地：用同样的探针音频真实跑一次本地插件（whisper-cli），验证
///   插件二进制 / 模型文件 / 依赖 DLL 全部就位且可执行。
///
/// `key` 由调用方从密钥链取出；远端模式下 `None` 表示密钥缺失，直接判失败
/// （本地模式不用密钥）。
pub async fn test_asr(cfg: &RemoteAsrConfig, key: Option<String>) -> ConnectivityTestResult {
    let started = Instant::now();

    match cfg.provider {
        crate::config::AsrProvider::Local => test_asr_local(cfg, started).await,
        crate::config::AsrProvider::Remote => test_asr_remote(cfg, key, started).await,
    }
}

/// 远端 ASR 测试：1 秒静音探针 + 鉴权校验。
async fn test_asr_remote(
    cfg: &RemoteAsrConfig,
    key: Option<String>,
    started: Instant,
) -> ConnectivityTestResult {
    let Some(key) = key.filter(|k| !k.trim().is_empty()) else {
        return fail("未设置远端 ASR 的 API Key", started);
    };

    let provider = match RemoteAsrProvider::new(
        cfg.base_url.clone(),
        key,
        cfg.model.clone(),
        asr_probe_timeout(cfg.timeout_secs),
    ) {
        Ok(p) => p,
        Err(e) => return fail(&e.to_string(), started),
    };

    // 探针文件放在临时目录，每次调用唯一文件名；Drop guard 保证提前返回也清理
    let probe = TempProbe::new();
    if let Err(e) = write_silence_wav(probe.path(), 2.0) {
        return fail(&format!("无法生成测试音频：{e}"), started);
    }

    let result = provider
        .transcribe(probe.path(), cfg.language.as_deref())
        .await;

    match result {
        Ok(r) => ok(
            format!("{} · {} chars", cfg.model, r.text.chars().count()),
            started,
        ),
        Err(e) if probe_audio_rejected(&e) => ok(
            format!(
                "{} · 接口可达、鉴权通过（服务商拒绝静音探针，不影响真实录音转写）",
                cfg.model
            ),
            started,
        ),
        Err(e) => fail(&e.to_string(), started),
    }
}

/// 本地 ASR 测试：选插件（`local_plugin_id` 或自动）→ 生成探针音频 → 真实转写一次。
async fn test_asr_local(cfg: &RemoteAsrConfig, started: Instant) -> ConnectivityTestResult {
    let plugin = match resolve_local_plugin(cfg) {
        Some(p) => p,
        None => {
            return fail(
                "没有可用的本地 ASR 插件（需把 whisper-cli 与模型放进 plugins/asr/，点「重新扫描」刷新）",
                started,
            );
        }
    };

    let provider = LocalAsrProvider::new(plugin.clone());
    let probe = TempProbe::new();
    if let Err(e) = write_silence_wav(probe.path(), 1.0) {
        return fail(&format!("无法生成测试音频：{e}"), started);
    }

    // 本地插件加载模型 + 转写 1 秒探针：默认 600s 上限太宽（卡住时用户等不起），
    // 探针对本地链路用 120s 封顶；转写 1 秒音频正常远小于此。
    let result = provider
        .with_timeout(Duration::from_secs(120))
        .transcribe(probe.path(), cfg.language.as_deref())
        .await;

    match result {
        Ok(r) => ok(
            format!(
                "{} · {} · {} chars",
                plugin.manifest.id,
                r.model,
                r.text.chars().count()
            ),
            started,
        ),
        Err(e) => fail(&e.to_string(), started),
    }
}

/// 按配置解析本地 ASR 插件（`local_plugin_id` 指定或自动选第一个可用）。
fn resolve_local_plugin(cfg: &RemoteAsrConfig) -> Option<crate::asr::AsrPlugin> {
    match &cfg.local_plugin_id {
        Some(id) if !id.trim().is_empty() => crate::asr::local::find_first_usable_plugin_by_id(id),
        _ => crate::asr::local::first_usable_plugin(),
    }
}

/// 测试 LLM：发一条极短补全请求，只校验连通与鉴权。
pub async fn test_llm(cfg: &LlmConfig, key: Option<String>) -> ConnectivityTestResult {
    let started = Instant::now();

    let Some(key) = key.filter(|k| !k.trim().is_empty()) else {
        return fail("未设置 LLM 的 API Key", started);
    };

    let provider = match OpenAiLlmProvider::new(
        cfg.base_url.clone(),
        key,
        cfg.model.clone(),
        probe_timeout(cfg.timeout_secs),
        Some(0.0),
        // 只验证能否拿到补全，16 个 token 足够，费用可以忽略
        Some(16),
    ) {
        Ok(p) => p,
        Err(e) => return fail(&e.to_string(), started),
    };

    let messages = vec![LlmMessage {
        role: "user".into(),
        content: "ping".into(),
    }];

    match provider.chat(&messages, Some(0.0), Some(16)).await {
        Ok(r) => ok(
            format!("{} · {} tokens", r.model, r.completion_tokens),
            started,
        ),
        Err(e) => fail(&e.to_string(), started),
    }
}

/// 拉取 OpenAI 兼容服务的模型列表（`GET {base_url}/v1/models`）。
///
/// 仅用于「测试有效」之后给模型输入框提供候选项：拉取失败不影响测试结论。
/// `base_url` 已以 `/v1` 结尾时不重复拼接。
pub async fn list_models(
    base_url: &str,
    key: Option<String>,
    timeout_secs: u64,
) -> Result<Vec<String>, String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("未设置服务地址".to_string());
    }
    let url = if base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1/models")
    };
    let client = reqwest::Client::builder()
        .timeout(probe_timeout(timeout_secs))
        .build()
        .map_err(|e| format!("创建 HTTP 客户端失败: {e}"))?;
    let mut req = client.get(&url);
    if let Some(k) = key.filter(|k| !k.trim().is_empty()) {
        req = req.bearer_auth(k);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("拉取模型列表失败: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("拉取模型列表失败: HTTP {}", resp.status().as_u16()));
    }
    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("解析模型列表失败: {e}"))?;
    let mut ids: Vec<String> = body
        .get("data")
        .and_then(|d| d.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("id").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// 测试向量知识库：用一段短文本调 embeddings，顺带核对维度。
///
/// 维度不符按失败处理：配置的维度和索引表对不上时，检索会静默失效，
/// 让用户当场看到比事后排查便宜得多。
pub async fn test_kb(cfg: &KbConfig, key: Option<String>) -> ConnectivityTestResult {
    let started = Instant::now();

    let provider: Box<dyn EmbeddingProvider> = match cfg.provider {
        KbProvider::Remote => {
            let Some(key) = key.filter(|k| !k.trim().is_empty()) else {
                return fail("未设置向量知识库的 API Key", started);
            };
            match RemoteEmbeddingProvider::new(
                cfg.base_url.clone(),
                key,
                cfg.model.clone(),
                probe_timeout(20),
                cfg.dimension,
            ) {
                Ok(p) => Box::new(p),
                Err(e) => return fail(&e.to_string(), started),
            }
        }
        KbProvider::Local => {
            // 本地 server 首次启动要加载权重，60 秒可能不够；给 120 秒
            match crate::kb::embedding::local::resolve_plugin(cfg.local_plugin_id.as_deref()) {
                Ok(p) => Box::new(crate::kb::embedding::LocalEmbeddingProvider::new(
                    p,
                    Duration::from_secs(120),
                )),
                Err(e) => return fail(&e, started),
            }
        }
    };

    let texts = vec!["ping".to_string()];
    match provider.embed(&texts).await {
        Ok(vectors) => {
            let dim = vectors.first().map(|v| v.len()).unwrap_or(0);
            let expected = provider.dimension();
            if dim != expected {
                return fail(
                    &format!("向量维度不符：期望 {expected}，实际 {dim}"),
                    started,
                );
            }
            ok(format!("{} · dim {dim}", provider.model()), started)
        }
        Err(e) => fail(&e.to_string(), started),
    }
}

fn ok(detail: String, started: Instant) -> ConnectivityTestResult {
    ConnectivityTestResult {
        ok: true,
        detail,
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

fn fail(detail: &str, started: Instant) -> ConnectivityTestResult {
    ConnectivityTestResult {
        ok: false,
        detail: detail.to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
    }
}

/// 写一段 16kHz / 单声道 / 16bit 的静音 WAV（44 字节头 + 全零采样）。
fn write_silence_wav(path: &std::path::Path, secs: f32) -> std::io::Result<()> {
    const SAMPLE_RATE: u32 = 16_000;
    const CHANNELS: u16 = 1;
    const BITS: u16 = 16;

    let frames = (SAMPLE_RATE as f32 * secs) as u32;
    let data_len = frames * CHANNELS as u32 * (BITS / 8) as u32;
    let block_align = CHANNELS * (BITS / 8);
    let byte_rate = SAMPLE_RATE * block_align as u32;

    let mut buf = Vec::with_capacity(44 + data_len as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_len).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_len.to_le_bytes());
    buf.resize(44 + data_len as usize, 0);

    std::fs::write(path, buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_key_fails_without_network() {
        let mut cfg = RemoteAsrConfig::default();
        // 默认 provider 是 Local，这里显式测远端分支的缺密钥路径
        cfg.provider = crate::config::AsrProvider::Remote;
        let r = test_asr(&cfg, None).await;
        assert!(!r.ok);
        assert!(r.detail.contains("API Key"));
    }

    #[tokio::test]
    async fn local_provider_does_not_use_remote_api_key_semantics() {
        let cfg = RemoteAsrConfig::default();
        assert_eq!(cfg.provider, crate::config::AsrProvider::Local);
        // 无论测试机上装没装本地插件，本地分支都**不允许**出现远端专属的
        // 「未设置 API Key」语义 —— 那是 0.32.x 之前 bug 的误报特征
        // （本地模式误测远端配置）。装了插件会真实跑一次探针转写（成功即 ok），
        // 没装则报「没有可用的本地 ASR 插件」，两种都不该出现 API Key 字样。
        let r = test_asr(&cfg, None).await;
        assert!(
            !r.detail.contains("API Key"),
            "本地分支误走远端语义：{}",
            r.detail
        );
        // 若测试机有插件，应真实转写成功；没有插件，则给出可操作提示。
        // 两者都符合预期，不在此断言结果。
    }

    #[tokio::test]
    async fn empty_base_url_fails_fast() {
        let mut cfg = LlmConfig::default();
        cfg.base_url = "  ".into();
        let r = test_llm(&cfg, Some("sk-test".into())).await;
        assert!(!r.ok);
        assert!(r.detail.contains("base_url"));
    }

    #[test]
    fn writes_valid_wav_header() {
        let path = std::env::temp_dir().join("vd-silence-test.wav");
        write_silence_wav(&path, 1.0).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        // 1 秒 16k 单声道 16bit = 32000 字节数据 + 44 字节头
        assert_eq!(bytes.len(), 44 + 32_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn probe_timeout_is_clamped() {
        assert_eq!(probe_timeout(600), Duration::from_secs(20));
        assert_eq!(probe_timeout(1), Duration::from_secs(5));
        assert_eq!(asr_probe_timeout(600), Duration::from_secs(60));
        assert_eq!(asr_probe_timeout(1), Duration::from_secs(5));
    }

    #[test]
    fn temp_probe_paths_are_unique_and_removed_on_drop() {
        let a = TempProbe::new();
        let b = TempProbe::new();
        assert_ne!(a.path(), b.path(), "并发调用不得共用探针文件");
        std::fs::write(a.path(), b"x").unwrap();
        let a_path = a.path().to_path_buf();
        assert!(a_path.exists());
        drop(a);
        assert!(!a_path.exists(), "drop 后探针文件必须被清理");
    }
}
