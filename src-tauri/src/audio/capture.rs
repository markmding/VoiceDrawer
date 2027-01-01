//! VoiceDrawer · 声屉 —— 麦克风采集
//!
//! 单流采集 + 状态分流（PRD §3.2）：
//!
//! - 始终只打开**一个**麦克风流
//! - 设备原生采样率（如 48kHz）经 rubato 流式重采样到 16kHz
//! - 样本按当前状态分流：录音时落盘 + 计算电平；监听时送 KWS
//!
//! 重采样用 rubato 的 `FftFixedIn`：固定输入块大小，输出块大小由比率决定。
//! 采集回调拿到的数据块大小不固定，因此需要缓冲凑满输入块再处理。
//!
//! # 打开设备的兼容性策略
//!
//! 用户机器上的坑比协议文档多，因此打开设备分四级退让：
//!
//! 1. 配置里指定的设备 → 找不到就退到系统默认设备（USB 麦克风拔掉后
//!    不该让整个录音功能变砖）
//! 2. 设备的默认配置 → 默认配置格式不支持时，枚举
//!    `supported_input_configs()` 自己挑一个能用的
//! 3. 挑配置时单声道优先、48k/44.1k/16k 优先
//! 4. 失败一律带上分类（[`CaptureErrorKind`]），前端才能给出「去开权限」
//!    这类可执行提示，而不是只甩一句「创建音频流失败」

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, SampleRate, SupportedStreamConfig, SupportedStreamConfigRange};
use rubato::Resampler;
use serde::{Deserialize, Serialize};

use super::level::{LevelMeter, i8_to_f32, i16_to_f32, u16_to_f32};
use super::writer::{WavFileWriter, WriteAttempt};
use super::{
    CaptureError, CaptureErrorKind, CaptureHandle, CaptureState, SharedState, SharedStateHandle,
};

/// 目标采样率（ASR 适配）
pub const TARGET_SAMPLE_RATE: u32 = 16_000;

/// 挑配置时优先尝试的采样率
const PREFERRED_RATES: [u32; 3] = [48_000, 44_100, 16_000];

/// 自检采样窗口（毫秒）。
///
/// 200ms 只够判断「流开了没有」，判断不了「有没有声音」：设备被拔出后
/// Windows 仍会返回一个可打开、但恒定输出 0 的端点，短窗口里和真人停顿
/// 无法区分。窗口拉长到 2 秒，并提示用户自检时开口说话 —— 系统级降噪
/// 在无人说话时也会把输出门限成精确 0，不要求用户出声就会把正常设备
/// 误判成「已拔出」。
const PROBE_DURATION_MS: u64 = 2_000;

/// 判定「有声音信号」的幅度阈值（满量程 1.0 的绝对值）。
///
/// 取 -66 dBFS 量级：安静的房间里真实麦克风的自噪声也远高于此，
/// 而设备被拔出/被静音时驱动送出的是**精确的 0**。阈值放太低会把
/// 「静音设备」误判为正常，放太高则会把安静的会议室误判为故障。
const SIGNAL_THRESHOLD: f32 = 0.0005;

/// 输入设备信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub is_default: bool,
    /// 设备默认配置的采样率（读不到时为 0）
    pub sample_rate: u32,
    /// 设备默认配置的声道数（读不到时为 0）
    pub channels: u16,
}

/// 列出可用的输入设备
///
/// 单个设备读名字/配置失败不影响其他设备——USB 设备半拔出的状态确实会
/// 让个别接口报错，整张列表因此变空是最难排查的一种「没有设备」。
pub fn list_input_devices() -> Result<Vec<DeviceInfo>, CaptureError> {
    let host = cpal::default_host();
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .map(|n| n.to_string());

    let devices = host
        .input_devices()
        .map_err(|e| CaptureError::classify(format!("枚举输入设备失败: {e}")))?;

    let mut out = Vec::new();
    for d in devices {
        let name = d
            .name()
            .ok()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "<unknown>".into());
        let is_default = default_name.as_deref() == Some(name.as_str());
        let (sample_rate, channels) = match d.default_input_config() {
            Ok(c) => (c.sample_rate().0, c.channels()),
            Err(_) => (0, 0),
        };
        out.push(DeviceInfo {
            name,
            is_default,
            sample_rate,
            channels,
        });
    }
    Ok(out)
}

/// 打开设备的结果
struct OpenedDevice {
    device: cpal::Device,
    name: String,
    /// 配置里指定的设备名（用户选过的）
    requested: Option<String>,
    /// 指定的设备不存在、退回了默认设备
    fell_back: bool,
    config: SupportedStreamConfig,
}

fn device_by_name(host: &cpal::Host, name: &str) -> Option<cpal::Device> {
    let devices = host.input_devices().ok()?;
    devices
        .into_iter()
        .find(|d| d.name().ok().map(|n| n.to_string()).as_deref() == Some(name))
}

/// 打开输入设备（带回退）
fn open_device(host: &cpal::Host, requested: Option<&str>) -> Result<OpenedDevice, CaptureError> {
    let (device, fell_back) = match requested {
        Some(name) => match device_by_name(host, name) {
            Some(d) => (d, false),
            // 配置里记着的设备不在了（拔了 USB、换了机器）：退回默认设备，
            // 并把「没找到」的事实通过 requested_device 暴露给界面。
            None => (
                host.default_input_device().ok_or_else(|| {
                    CaptureError::new(
                        CaptureErrorKind::DeviceMissing,
                        format!("未找到输入设备: {name}（系统也没有可用的默认设备）"),
                    )
                })?,
                true,
            ),
        },
        None => (
            host.default_input_device().ok_or_else(|| {
                CaptureError::new(CaptureErrorKind::DeviceMissing, "未找到默认输入设备")
            })?,
            false,
        ),
    };

    let name = device
        .name()
        .map_err(|e| CaptureError::classify(format!("读取设备名失败: {e}")))?;
    let config = pick_config(&device)?;

    Ok(OpenedDevice {
        device,
        name,
        requested: requested.map(|s| s.to_string()),
        fell_back,
        config,
    })
}

/// 采集回调能否处理的采样格式
fn format_supported(f: SampleFormat) -> bool {
    matches!(
        f,
        SampleFormat::I16 | SampleFormat::F32 | SampleFormat::U16 | SampleFormat::I8
    )
}

/// 选定设备的流配置
fn pick_config(device: &cpal::Device) -> Result<SupportedStreamConfig, CaptureError> {
    // 正常情况下用设备默认配置，兼容性最好
    if let Ok(cfg) = device.default_input_config() {
        if format_supported(cfg.sample_format()) {
            return Ok(cfg);
        }
        eprintln!(
            "[VoiceDrawer] 设备默认格式不受支持: {:?}，尝试枚举候选配置",
            cfg.sample_format()
        );
    }

    // 默认配置不可用（格式不支持 / 驱动拒绝）时自己挑一个
    let ranges: Vec<SupportedStreamConfigRange> = device
        .supported_input_configs()
        .map_err(|e| CaptureError::classify(format!("读取设备支持的配置失败: {e}")))?
        .collect();

    choose_config(&ranges, &PREFERRED_RATES).ok_or_else(|| {
        CaptureError::new(
            CaptureErrorKind::ConfigUnsupported,
            "设备没有可用于采集的音频配置（支持的格式均不受支持）".to_string(),
        )
    })
}

/// 从设备支持的配置里挑一个（纯函数，便于单测）
///
/// 优先级：单声道 > 多声道；48k > 44.1k > 16k。都不在范围内时取该范围的
/// 最大采样率——重采样器能吃掉任何采样率，所以「有点浪费」远好过「打不开」。
fn choose_config(
    ranges: &[SupportedStreamConfigRange],
    preferred_rates: &[u32],
) -> Option<SupportedStreamConfig> {
    let mut usable: Vec<&SupportedStreamConfigRange> = ranges
        .iter()
        .filter(|c| format_supported(c.sample_format()))
        .collect();
    if usable.is_empty() {
        return None;
    }
    // 稳定排序：单声道优先，同等条件下保持设备自己报告的先后顺序
    usable.sort_by_key(|c| c.channels());

    for range in &usable {
        for rate in preferred_rates {
            if let Some(cfg) = range.try_with_sample_rate(SampleRate(*rate)) {
                return Some(cfg);
            }
        }
    }

    usable
        .first()
        .map(|c| c.with_sample_rate(c.max_sample_rate()))
}

/// 自检结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureProbe {
    pub ok: bool,
    /// 实际打开的设备
    pub device_name: Option<String>,
    /// 配置里指定的设备
    pub requested_device: Option<String>,
    pub sample_rate: u32,
    pub channels: u16,
    /// 本次采到的样本数（0 说明流开了但没数据）
    pub frames: u32,
    /// 自检窗口内的峰值幅度（0.0 - 1.0）。
    ///
    /// 设备能打开但一直输出 0 时，这里会是 0 —— 这是「拔了麦克风」与
    /// 「设备正常但当前静音」最容易混淆的地方，所以单独暴露给界面。
    pub peak_level: f32,
    /// 采样窗口内是否检测到声音信号。
    ///
    /// 独立于 [`ok`](Self::ok)：`ok` 只表示「流健康、能采集」，二者分开是因为
    /// 系统级降噪在用户不说话时也会把输出门限成 0。把静音直接判成「不能采集」
    /// 会让「开启口令监听」这类后台自检误报；界面据此给出提示，而不是拦下操作。
    pub signal_ok: bool,
    /// 系统里能枚举到的输入设备名
    pub available_devices: Vec<String>,
    pub error: Option<CaptureError>,
}

impl CaptureProbe {
    fn failed(mut self, e: CaptureError) -> Self {
        self.ok = false;
        self.error = Some(e);
        self
    }
}

/// 峰值包络里是否存在真实声音信号（纯函数，便于单测）。
///
/// 峰值包络来自 [`LevelMeter::process`](super::level::LevelMeter::process)，
/// 每个点是一个 10ms 桶内的最大绝对值。只要有一个桶超过阈值，就说明
/// 采集链路里确实有波形，而不是恒定的数字静音。
pub fn signal_present(peaks: &[f32]) -> bool {
    peaks.iter().any(|p| p.abs() > SIGNAL_THRESHOLD)
}

/// 采集自检：打开设备、建流、跑一小段，然后立刻释放。
///
/// 两层判定：
///
/// 1. **能不能采** —— 流能否打开、是否真的送样本（权限、独占问题），写入 `ok`。
/// 2. **有没有声音** —— 采样窗口里峰值是否高于噪声阈值，写入 `signal_ok`。
///
/// 第 2 层是必要的：麦克风被拔掉后 Windows 仍会保留一个可打开的音频端点，
/// 流能建立、样本计数也在涨，但内容是恒定 0。只看第 1 层会把「拔了麦克风」
/// 判成「可以采集」，用户在电平表上看到一条永远贴底、毫无波动的线。
///
/// 但第 2 层**只做提示、不判失败**：系统级降噪会把无人说话时的输出门限成
/// 精确 0，和「设备已拔出」在音频层面无法区分。界面用 `signal_ok` 给出
/// 「没有声音信号」的警示，同时不拦住口令监听这类后台自检。
pub fn probe_capture(device_name: Option<&str>) -> CaptureProbe {
    let host = cpal::default_host();
    let available_devices = list_input_devices()
        .map(|list| list.into_iter().map(|d| d.name).collect())
        .unwrap_or_default();

    let base = CaptureProbe {
        ok: false,
        device_name: None,
        requested_device: device_name.map(|s| s.to_string()),
        sample_rate: 0,
        channels: 0,
        frames: 0,
        peak_level: 0.0,
        signal_ok: false,
        available_devices,
        error: None,
    };

    let opened = match open_device(&host, device_name) {
        Ok(o) => o,
        Err(e) => return base.failed(e),
    };

    let rate = opened.config.sample_rate().0;
    let channels = opened.config.channels();
    let base = CaptureProbe {
        device_name: Some(opened.name.clone()),
        sample_rate: rate,
        channels,
        ..base
    };

    // 用一个独立的状态对象跑探针：计数但不落盘（writer 为空），
    // 用累积样本数判断流是否真的在送数据。
    let state = Arc::new(SharedState::new(TARGET_SAMPLE_RATE));
    state.set_state(CaptureState::Recording);
    let args = CtxArgs::new(
        state.clone(),
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        Arc::new(Mutex::new(None)),
        Arc::new(Mutex::new(None)),
        Arc::new(Mutex::new(LevelMeter::new(160))),
        Arc::new(std::sync::atomic::AtomicBool::new(false)),
        rate,
        channels,
    );

    let stream = match build_stream(&opened.device, &opened.config, &args) {
        Ok(s) => s,
        Err(e) => return base.failed(e),
    };
    if let Err(e) = stream.play() {
        return base.failed(CaptureError::classify(format!("启动音频流失败: {e}")));
    }

    // 等够一个完整的采样窗口：48k 设备跨过重采样器首块延迟（约 21ms），
    // 剩下的时间用来观察噪声底是否有波动。
    std::thread::sleep(std::time::Duration::from_millis(PROBE_DURATION_MS));
    let frames = state.samples.load(Ordering::Relaxed);
    let peaks = state.peaks.lock().map(|p| p.clone()).unwrap_or_default();
    drop(stream);

    let peak_level = peaks.iter().fold(0.0f32, |acc, p| acc.max(p.abs()));
    let signal_ok = signal_present(&peaks);
    let probe = CaptureProbe {
        frames,
        peak_level,
        signal_ok,
        ..base
    };

    if frames == 0 {
        return probe.failed(CaptureError::new(
            CaptureErrorKind::StreamError,
            "音频流已打开，但没有收到任何样本".to_string(),
        ));
    }
    // 有样本但全是静音：端点仍在，实际输入可能已经断了（拔线、硬件静音、
    // 驱动把输入源切到不存在的通道），也可能是系统降噪把无人说话的区间
    // 门限成了 0。因此这里**不判失败**，只把 signal_ok=false 交给界面提示。
    CaptureProbe { ok: true, ..probe }
}

/// 采集器
pub struct Recorder {
    state: SharedStateHandle,
    stop: Arc<std::sync::atomic::AtomicBool>,
    stream: Option<cpal::Stream>,
    /// 录音写入器（录音期间有效）
    writer: Arc<Mutex<Option<WavFileWriter>>>,
    /// 采集线程通过它把样本送给 KWS
    kws_sink: Arc<Mutex<Option<Box<dyn Fn(&[f32]) + Send + Sync>>>>,
    /// 暂停标志（暂停时停止写文件，但保持采集流运行）
    paused: Arc<std::sync::atomic::AtomicBool>,
}

impl Recorder {
    /// 启动采集（打开麦克风流）。
    ///
    /// `device_name` 为 None 时使用系统默认输入设备。
    pub fn start(
        state: SharedStateHandle,
        device_name: Option<&str>,
    ) -> Result<Self, CaptureError> {
        let host = cpal::default_host();
        let opened = open_device(&host, device_name)?;
        if opened.fell_back {
            eprintln!(
                "[VoiceDrawer] 配置的设备不可用，已退回默认设备: {}",
                opened.name
            );
        }

        let device_rate = opened.config.sample_rate().0;
        let channels = opened.config.channels();
        state.set_device(Some(&opened.name), opened.requested.as_deref());
        state
            .device_sample_rate
            .store(device_rate, Ordering::Relaxed);
        state
            .target_sample_rate
            .store(TARGET_SAMPLE_RATE, Ordering::Relaxed);
        state.clear_last_error();

        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let writer: Arc<Mutex<Option<WavFileWriter>>> = Arc::new(Mutex::new(None));
        let kws_sink: Arc<Mutex<Option<Box<dyn Fn(&[f32]) + Send + Sync>>>> =
            Arc::new(Mutex::new(None));
        let meter = Arc::new(Mutex::new(LevelMeter::new(160)));
        let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let args = CtxArgs::new(
            state.clone(),
            stop.clone(),
            writer.clone(),
            kws_sink.clone(),
            meter,
            paused.clone(),
            device_rate,
            channels,
        );

        let stream = match build_stream(&opened.device, &opened.config, &args) {
            Ok(s) => s,
            Err(e) => {
                state.set_device(None, opened.requested.as_deref());
                return Err(e);
            }
        };

        if let Err(e) = stream.play() {
            state.set_device(None, opened.requested.as_deref());
            return Err(CaptureError::classify(format!("启动音频流失败: {e}")));
        }

        Ok(Self {
            state,
            stop,
            stream: Some(stream),
            writer,
            kws_sink,
            paused,
        })
    }

    /// 设置录音写入器（开始录音时调用）
    pub fn set_writer(&self, w: WavFileWriter) {
        if let Ok(mut g) = self.writer.lock() {
            *g = Some(w);
        }
    }

    /// 取走写入器（停止录音时调用，调用方负责 finalize）
    pub fn take_writer(&self) -> Option<WavFileWriter> {
        self.writer.lock().ok().and_then(|mut g| g.take())
    }

    /// 在当前录音里插入一段静默（写入全零样本）。
    ///
    /// 用途：全局快捷键 `Ctrl+Shift+S` 手动打一个「此处静音 5 秒」的标记。
    /// 写入的样本同样计入录制时长与波形，音频时间轴不会因此错位。
    ///
    /// 实时采集回调也要拿 `writer` 锁入队，因此这里不能在持锁期间做阻塞
    /// `send`：锁外构造静默 PCM，队列满时释放锁后小睡再重试，超过有界次数
    /// 即报错，避免磁盘卡住时把采集回调一起堵死。
    pub fn insert_silence(&self, seconds: f32) -> Result<(), String> {
        if seconds <= 0.0 {
            return Ok(());
        }
        const MAX_RETRIES: usize = 100;
        const RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(5);

        let rate = {
            let guard = self
                .writer
                .lock()
                .map_err(|_| "录音写入器锁已中毒".to_string())?;
            guard.as_ref().ok_or("当前不在录音中")?.sample_rate().max(1) as usize
        };
        let total = (rate as f32 * seconds).round() as usize;
        if total == 0 {
            return Ok(());
        }
        // 锁外构造全零 PCM（按 1 秒一块分批写入，避免长静音一次占太多内存）。
        let chunk = vec![0i16; rate.min(total)];
        let mut left = total;
        while left > 0 {
            let n = left.min(chunk.len());
            let mut retries = 0usize;
            loop {
                let outcome = {
                    let guard = self
                        .writer
                        .lock()
                        .map_err(|_| "录音写入器锁已中毒".to_string())?;
                    let writer = guard.as_ref().ok_or("当前不在录音中")?;
                    writer.try_write_i16_attempt(&chunk[..n])
                };
                match outcome {
                    WriteAttempt::Written => break,
                    WriteAttempt::QueueFull if retries < MAX_RETRIES => {
                        retries += 1;
                        // 锁已在这之前释放，采集回调仍能拿到锁把实时样本入队。
                        std::thread::sleep(RETRY_DELAY);
                    }
                    WriteAttempt::QueueFull => {
                        return Err("音频写入队列已满，插入静音超时".to_string());
                    }
                    WriteAttempt::Failed(e) => return Err(e),
                }
            }
            left -= n;
        }
        // 同步界面时长与波形：不 push 的话计时器会少 5 秒，播放时却多 5 秒
        self.state.push_samples(total as u32, 0.0, vec![0.0; 24]);
        Ok(())
    }

    /// 设置 KWS 样本接收器
    pub fn set_kws_sink(&self, sink: Box<dyn Fn(&[f32]) + Send + Sync>) {
        if let Ok(mut g) = self.kws_sink.lock() {
            *g = Some(sink);
        }
    }

    /// 暂停录音（停止写入文件，但保持采集流运行）
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Relaxed);
    }

    /// 继续录音
    pub fn resume(&self) {
        self.paused.store(false, Ordering::Relaxed);
    }

    /// 是否处于暂停态
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// 清除 KWS 样本接收器
    pub fn clear_kws_sink(&self) {
        if let Ok(mut g) = self.kws_sink.lock() {
            *g = None;
        }
    }

    /// 设置状态
    pub fn set_state(&self, s: CaptureState) {
        self.state.set_state(s);
    }

    /// 停止采集并释放设备
    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.state.set_state(CaptureState::Idle);
        self.state.set_device(None, None);
        if let Some(s) = self.stream.take() {
            // drop 会停止音频流
            drop(s);
        }
    }

    /// 句柄（供 command 层读取状态与请求停止）
    pub fn handle(&self) -> CaptureHandle {
        CaptureHandle {
            state: self.state.clone(),
            stop: self.stop.clone(),
            output: Arc::new(Mutex::new(None)),
        }
    }
}

/// 建流所需的共享上下文参数
#[derive(Clone)]
struct CtxArgs {
    state: SharedStateHandle,
    stop: Arc<std::sync::atomic::AtomicBool>,
    writer: Arc<Mutex<Option<WavFileWriter>>>,
    kws_sink: Arc<Mutex<Option<Box<dyn Fn(&[f32]) + Send + Sync>>>>,
    meter: Arc<Mutex<LevelMeter>>,
    paused: Arc<std::sync::atomic::AtomicBool>,
    device_rate: u32,
    channels: u16,
}

impl CtxArgs {
    #[allow(clippy::too_many_arguments)]
    fn new(
        state: SharedStateHandle,
        stop: Arc<std::sync::atomic::AtomicBool>,
        writer: Arc<Mutex<Option<WavFileWriter>>>,
        kws_sink: Arc<Mutex<Option<Box<dyn Fn(&[f32]) + Send + Sync>>>>,
        meter: Arc<Mutex<LevelMeter>>,
        paused: Arc<std::sync::atomic::AtomicBool>,
        device_rate: u32,
        channels: u16,
    ) -> Self {
        Self {
            state,
            stop,
            writer,
            kws_sink,
            meter,
            paused,
            device_rate,
            channels,
        }
    }

    fn make(&self) -> Ctx {
        let resampler = if self.device_rate != TARGET_SAMPLE_RATE {
            StreamResampler::new(self.device_rate, TARGET_SAMPLE_RATE).ok()
        } else {
            None
        };
        Ctx {
            state: self.state.clone(),
            stop: self.stop.clone(),
            writer: self.writer.clone(),
            kws_sink: self.kws_sink.clone(),
            meter: self.meter.clone(),
            resampler: Mutex::new(resampler),
            paused: self.paused.clone(),
            channels: self.channels,
        }
    }
}

/// 按采样格式分派建流
///
/// cpal 的 `build_input_stream` 是泛型的，格式不同就得各写一遍，
/// 因此把重复的部分收在这里。
fn build_stream(
    device: &cpal::Device,
    config: &SupportedStreamConfig,
    args: &CtxArgs,
) -> Result<cpal::Stream, CaptureError> {
    let stream_config: cpal::StreamConfig = config.clone().into();

    // 运行期错误（拔设备、权限被撤销）必须能被界面看到，
    // 而不是只留一行 stderr —— 用户看不到控制台。
    let err_state = args.state.clone();
    let err_fn = move |err: cpal::StreamError| {
        eprintln!("[VoiceDrawer] 音频流错误: {err}");
        err_state.set_last_error(CaptureError::new(
            CaptureErrorKind::StreamError,
            err.to_string(),
        ));
    };

    let built = match config.sample_format() {
        SampleFormat::I16 => {
            let ctx = args.make();
            device.build_input_stream(
                &stream_config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| ctx.feed_i16(data),
                err_fn,
                None,
            )
        }
        SampleFormat::F32 => {
            let ctx = args.make();
            device.build_input_stream(
                &stream_config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| ctx.feed_f32(data),
                err_fn,
                None,
            )
        }
        SampleFormat::U16 => {
            let ctx = args.make();
            device.build_input_stream(
                &stream_config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| ctx.feed_u16(data),
                err_fn,
                None,
            )
        }
        SampleFormat::I8 => {
            let ctx = args.make();
            device.build_input_stream(
                &stream_config,
                move |data: &[i8], _: &cpal::InputCallbackInfo| ctx.feed_i8(data),
                err_fn,
                None,
            )
        }
        other => {
            return Err(CaptureError::new(
                CaptureErrorKind::ConfigUnsupported,
                format!("不支持的采样格式: {other:?}"),
            ));
        }
    };

    built.map_err(|e| CaptureError::classify(format!("创建音频流失败: {e}")))
}

/// 采集回调上下文
struct Ctx {
    state: SharedStateHandle,
    stop: Arc<std::sync::atomic::AtomicBool>,
    writer: Arc<Mutex<Option<WavFileWriter>>>,
    kws_sink: Arc<Mutex<Option<Box<dyn Fn(&[f32]) + Send + Sync>>>>,
    meter: Arc<Mutex<LevelMeter>>,
    resampler: Mutex<Option<StreamResampler>>,
    /// 暂停标志
    paused: Arc<std::sync::atomic::AtomicBool>,
    channels: u16,
}

impl Ctx {
    fn feed_i16(&self, data: &[i16]) {
        let f = i16_to_f32(data);
        self.feed(&f);
    }
    fn feed_u16(&self, data: &[u16]) {
        let f = u16_to_f32(data);
        self.feed(&f);
    }
    fn feed_i8(&self, data: &[i8]) {
        let f = i8_to_f32(data);
        self.feed(&f);
    }
    fn feed_f32(&self, data: &[f32]) {
        self.feed(data);
    }

    /// 统一处理：降单声道 → 重采样 → 分流
    fn feed(&self, data: &[f32]) {
        if self.stop.load(Ordering::Relaxed) {
            return;
        }

        // 交织数据按声道数切分
        let mono: Vec<f32> = if self.channels > 1 {
            super::level::to_mono(data, self.channels)
        } else {
            data.to_vec()
        };

        // 重采样到 16kHz
        let samples: Vec<f32> = {
            let mut guard = match self.resampler.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            match guard.as_mut() {
                Some(r) => r.process(&mono),
                None => mono,
            }
        };
        if samples.is_empty() {
            return;
        }

        let state = self.state.state();

        // 电平与峰值总是计算（波形显示需要）
        let (rms, peaks) = self
            .meter
            .lock()
            .map(|mut m| m.process(&samples))
            .unwrap_or((0.0, Vec::new()));

        match state {
            CaptureState::Recording => {
                let paused = self.paused.load(Ordering::Relaxed);
                // 暂停时不写文件，也不计录制时长；写队列满/写入失败时样本同样
                // 没有进 WAV，不得计入时长 —— 界面计时与 recording.duration
                // （WAV 实际帧数）必须同口径。电平与波形仍照常更新。
                let mut recorded = 0u32;
                if !paused {
                    match self.writer.lock() {
                        Ok(g) => {
                            if let Some(w) = g.as_ref() {
                                match w.try_write_f32(&samples) {
                                    Ok(()) => recorded = samples.len() as u32,
                                    Err(e) => {
                                        // 回调里绝不能阻塞或吞错：入队失败也要让界面
                                        // 看见，而不是录出一个安静有洞的文件。
                                        self.state.set_last_error(CaptureError::new(
                                            CaptureErrorKind::WriteError,
                                            format!("录音文件写入失败：{e}"),
                                        ));
                                    }
                                }
                            }
                        }
                        Err(_) => self.state.set_last_error(CaptureError::new(
                            CaptureErrorKind::WriteError,
                            "录音文件写入失败：写入器锁已中毒".to_string(),
                        )),
                    }
                }
                self.state.push_samples(recorded, rms, peaks);
            }
            CaptureState::Listening => {
                // 监听态**不计入录制时长**（帧数传 0），但电平与波形要照常更新。
                //
                // 原先这里什么都不做，于是电平表与示波器在开启口令监听的那一刻
                // 就冻住了 —— 用户看着界面毫无反应，以为程序卡死。
                // 监听期间麦克风照样在工作，界面必须把这件事显示出来。
                self.state.push_samples(0, rms, peaks);
            }
            CaptureState::Idle => {
                // 丢弃样本，仅保留电平（用于检测麦克风是否静音）
                self.state.push_samples(0, rms, Vec::new());
            }
        }

        // KWS 只要引擎在跑就要一直喂样本 —— **三个状态都得喂**：
        //
        // - Listening：等唤醒词
        // - Recording：录着的时候也得能喊「结束」。原先只在 Listening 喂，
        //   于是口令一开录就切到 Recording 态、样本不再进识别引擎，
        //   「唤醒词 + 结束」从此**永远不可能触发** —— 用户只能伸手点停止按钮。
        // - Idle：录完之后要能喊「开始」重新录；同理原先也听不见。
        //
        // 引擎没加载时 kws_sink 是 None，这里自然空转，不额外开销。
        if let Ok(g) = self.kws_sink.lock() {
            if let Some(sink) = g.as_ref() {
                sink(&samples);
            }
        }
    }
}

/// 流式重采样器（rubato FftFixedIn 封装）
///
/// rubato 的 `FftFixedIn` 需要固定大小的输入块，采集回调给的数据块大小不固定，
/// 因此这里用 `buffer` 凑满输入块再处理，块尾的残余留给下次。
struct StreamResampler {
    inner: rubato::FftFixedIn<f32>,
    /// 凑块用的缓冲
    buffer: Vec<f32>,
    /// 输入块大小（帧）
    chunk_size: usize,
    /// 输出缓冲的最大帧数
    out_capacity: usize,
}

impl StreamResampler {
    /// 创建重采样器。
    ///
    /// **固定按单声道配置**：采集回调已先把交织数据降成单声道
    /// （见 [`Ctx::feed`]），送进来的永远是单声道。若这里按设备声道数配置，
    /// rubato 会因输入/输出通道数不匹配而直接报错，`process` 里的
    /// `Err(_) => break` 会**静默丢弃整块音频**——表现为立体声设备上录不到声音。
    fn new(from: u32, to: u32) -> Result<Self, String> {
        // 输入块取 1024 帧（约 21ms @48kHz），兼顾延迟与效率
        let chunk_size = 1024;
        let inner = rubato::FftFixedIn::<f32>::new(from as usize, to as usize, chunk_size, 1, 1)
            .map_err(|e| format!("创建重采样器失败: {e:?}"))?;
        let out_capacity = chunk_size * (to as usize) / (from as usize).max(1) + 64;
        Ok(Self {
            inner,
            buffer: Vec::with_capacity(chunk_size * 2),
            chunk_size,
            out_capacity,
        })
    }

    /// 处理输入，返回重采样后的 16kHz 单声道样本
    fn process(&mut self, input: &[f32]) -> Vec<f32> {
        self.buffer.extend_from_slice(input);

        let mut out = Vec::new();
        while self.buffer.len() >= self.chunk_size {
            let chunk: Vec<f32> = self.buffer.drain(0..self.chunk_size).collect();
            let mut scratch = vec![vec![0.0f32; self.out_capacity]];
            match self
                .inner
                .process_into_buffer(&[&chunk], &mut scratch, None)
            {
                Ok((_, produced)) => out.extend_from_slice(&scratch[0][..produced]),
                Err(_) => break,
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::SupportedBufferSize;

    #[test]
    fn digital_silence_has_no_signal() {
        // 拔掉设备后驱动送出的就是这种恒定 0
        assert!(!signal_present(&[0.0; 120]));
        assert!(!signal_present(&[]));
    }

    #[test]
    fn noise_floor_counts_as_signal() {
        // 安静房间里的麦克风噪声底远高于阈值
        assert!(signal_present(&[0.0002, 0.0012, 0.0003]));
    }

    #[test]
    fn threshold_is_the_boundary() {
        assert!(!signal_present(&[SIGNAL_THRESHOLD]));
        assert!(signal_present(&[SIGNAL_THRESHOLD * 1.01]));
    }

    fn range(
        channels: u16,
        min: u32,
        max: u32,
        format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            SampleRate(min),
            SampleRate(max),
            SupportedBufferSize::Range { min: 16, max: 4096 },
            format,
        )
    }

    #[test]
    fn resampler_changes_rate() {
        // 48k → 16k，1 秒输入应得约 1 秒输出
        let mut r = StreamResampler::new(48_000, 16_000).unwrap();
        let input = vec![0.5f32; 48_000];
        let out = r.process(&input);
        // FFT 重采样有内部延迟，输出会略少，但不应为零
        assert!(out.len() > 15_000, "输出样本过少: {}", out.len());
        assert!(out.len() < 17_000, "输出样本过多: {}", out.len());
    }

    #[test]
    fn resampler_preserves_signal_level() {
        let mut r = StreamResampler::new(48_000, 16_000).unwrap();
        let input = vec![0.5f32; 48_000];
        let out = r.process(&input);
        let avg: f32 = out.iter().sum::<f32>() / out.len().max(1) as f32;
        assert!((avg - 0.5).abs() < 0.05, "电平应保持, 实际 {avg}");
    }

    #[test]
    fn resampler_handles_partial_chunks() {
        let mut r = StreamResampler::new(48_000, 16_000).unwrap();
        let mut total = 0;
        for _ in 0..100 {
            let out = r.process(&vec![0.1f32; 480]);
            total += out.len();
        }
        assert!(total > 15_000, "分块输入应累计产出样本, 实际 {total}");
    }

    #[test]
    fn stereo_device_path_produces_audio() {
        // 采集回调的完整路径：交织立体声 → 降单声道 → 重采样到 16k。
        // 重采样器必须按单声道配置 —— 若按设备声道数（2）配置，rubato 会因
        // 通道数不匹配直接报错，`process` 里的 `Err(_) => break` 会**静默丢弃
        // 整块音频**，表现为「立体声设备上录不到声音」。
        let channels = 2u16;
        let frames = 48_000usize;
        let interleaved: Vec<f32> = (0..frames * channels as usize).map(|_| 0.5).collect();
        let mono = super::super::level::to_mono(&interleaved, channels);

        let mut r = StreamResampler::new(48_000, 16_000).unwrap();
        let out = r.process(&mono);
        assert!(
            out.len() > 15_000,
            "立体声设备路径下应有输出, 实际 {} 个样本",
            out.len()
        );
        let avg: f32 = out.iter().sum::<f32>() / out.len().max(1) as f32;
        assert!((avg - 0.5).abs() < 0.05, "电平应保持, 实际 {avg}");
    }

    #[test]
    fn device_listing_does_not_panic() {
        // 设备枚举在无音频硬件的环境下可能失败，但不应 panic
        let _ = list_input_devices();
    }

    /// 造一个只做状态/电平处理、不接真实设备的采集上下文
    fn test_ctx(state: SharedStateHandle, channels: u16) -> Ctx {
        Ctx {
            state,
            stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            writer: Arc::new(Mutex::new(None)),
            kws_sink: Arc::new(Mutex::new(None)),
            meter: Arc::new(Mutex::new(LevelMeter::new(160))),
            resampler: Mutex::new(None),
            paused: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            channels,
        }
    }

    /// 给测试上下文挂一个真实可写的 WAV 写入器（新口径下只有成功入队的
    /// 样本才计入录制时长，Recording 状态计时测试需要能写入的目标）。
    fn attach_temp_writer(ctx: &Ctx) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let writer = WavFileWriter::create(&dir.path().join("captured.wav"), 16_000).unwrap();
        *ctx.writer.lock().unwrap() = Some(writer);
        dir
    }

    /// **监听态也必须更新电平与波形。**
    ///
    /// 回归的是「点开启口令监听 → 示波器立刻冻住 → 看着像程序卡死」。
    /// 监听期间麦克风照样在工作，界面必须把这件事显示出来。
    #[test]
    fn listening_state_keeps_updating_level_and_waveform() {
        let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
        state.set_state(CaptureState::Listening);
        let ctx = test_ctx(state.clone(), 1);

        // 喂一段有声音的样本
        let samples: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        ctx.feed(&samples);

        assert!(
            state.level.lock().unwrap().abs() > 0.0,
            "监听态应更新电平，实际 {}",
            state.level.lock().unwrap()
        );
        assert!(
            !state.peaks.lock().unwrap().is_empty(),
            "监听态应更新波形峰值"
        );
        assert_eq!(state.elapsed_secs(), 0.0, "监听态不计入录制时长");
    }

    /// **录音态照常写文件、计时，监听态不写。**
    ///
    /// 三个状态对「写不写文件 / 算不算时长」的影响各不相同，混了就会出
    /// 「录到一半被截断」「监听时计时器乱走」这类问题。
    #[test]
    fn only_recording_state_counts_elapsed_time() {
        for (st, expect_counted) in [
            (CaptureState::Recording, true),
            (CaptureState::Listening, false),
            (CaptureState::Idle, false),
        ] {
            let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
            state.set_state(st);
            let ctx = test_ctx(state.clone(), 1);
            let _dir = attach_temp_writer(&ctx);
            ctx.feed(&vec![0.5f32; 1600]);
            let counted = state.elapsed_secs() > 0.0;
            assert_eq!(counted, expect_counted, "{st:?} 状态的计时处理不对");
        }
    }

    /// 暂停期间不写文件，因此也不得把暂停样本计入录制时长：
    /// 否则界面计时/最大时长保护会比实际 WAV 时长提前跑完。
    /// 电平与波形仍要照常更新（麦克风还在采集）。
    #[test]
    fn paused_recording_keeps_metering_but_does_not_count_elapsed_time() {
        let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
        state.set_state(CaptureState::Recording);
        let ctx = test_ctx(state.clone(), 1);
        let _dir = attach_temp_writer(&ctx);
        ctx.paused.store(true, Ordering::Relaxed);

        ctx.feed(&vec![0.25f32; 1_600]);
        assert_eq!(state.elapsed_secs(), 0.0, "暂停样本不得计入录制时长");
        assert!(
            state.level.lock().unwrap().abs() > 0.0,
            "暂停时电平仍应更新"
        );
        assert!(
            !state.peaks.lock().unwrap().is_empty(),
            "暂停时波形峰值仍应更新"
        );

        ctx.paused.store(false, Ordering::Relaxed);
        ctx.feed(&vec![0.25f32; 1_600]);
        assert!(
            (state.elapsed_secs() - 0.1).abs() < 0.001,
            "恢复后只计恢复后的样本"
        );
    }

    #[test]
    fn recording_feed_uses_background_writer_and_flushes_on_finalize() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("captured.wav");
        let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
        state.set_state(CaptureState::Recording);
        let ctx = test_ctx(state.clone(), 1);
        let writer = WavFileWriter::create(&path, 16_000).unwrap();
        *ctx.writer.lock().unwrap() = Some(writer);

        ctx.feed(&vec![0.25f32; 1_600]);
        assert!(state.snapshot().last_error.is_none());
        assert!((state.elapsed_secs() - 0.1).abs() < 0.001);

        let writer = ctx.writer.lock().unwrap().take().unwrap();
        writer.finalize().unwrap();
        let mut reader = hound::WavReader::open(&path).unwrap();
        assert_eq!(reader.duration(), 1_600);
        let samples: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(samples.len(), 1_600);
        assert!(samples.iter().all(|&s| s != 0), "回调入队的样本应写进文件");
    }

    #[test]
    fn write_failure_is_surfaced_in_capture_snapshot() {
        let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
        state.set_state(CaptureState::Recording);
        let ctx = test_ctx(state.clone(), 1);
        *ctx.writer.lock().unwrap() = Some(WavFileWriter::disconnected_for_test());

        ctx.feed(&vec![0.25f32; 160]);

        let err = state
            .snapshot()
            .last_error
            .expect("写入失败必须出现在 capture snapshot 的 last_error 里");
        assert_eq!(err.kind, CaptureErrorKind::WriteError);
        assert!(
            err.message.contains("录音文件写入失败"),
            "实际：{}",
            err.message
        );
        assert!(
            err.message.contains("模拟写入线程已退出"),
            "实际：{}",
            err.message
        );
        assert_eq!(
            state.elapsed_secs(),
            0.0,
            "写入失败的样本没有进 WAV，不得计入录制时长"
        );
        assert!(
            state.level.lock().unwrap().abs() > 0.0,
            "写入失败时电平与波形仍应更新"
        );
        assert!(
            !state.peaks.lock().unwrap().is_empty(),
            "写入失败时波形峰值仍应更新"
        );
    }

    fn test_recorder(state: SharedStateHandle, writer: Option<WavFileWriter>) -> Recorder {
        Recorder {
            state,
            stop: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            stream: None,
            writer: Arc::new(Mutex::new(writer)),
            kws_sink: Arc::new(Mutex::new(None)),
            paused: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        }
    }

    #[test]
    fn insert_silence_releases_writer_lock_while_queue_is_full() {
        let state: SharedStateHandle = Arc::new(SharedState::new(16_000));
        state.set_state(CaptureState::Recording);
        let (writer, receiver) = WavFileWriter::full_queue_with_receiver_for_test();
        let recorder = test_recorder(state.clone(), Some(writer));
        let writer_handle = recorder.writer.clone();

        let joiner = std::thread::spawn(move || recorder.insert_silence(0.05));

        // 队列满时插入静音应重试；重试期间锁必须已释放，采集回调才能拿到锁。
        let deadline = std::time::Instant::now() + std::time::Duration::from_millis(150);
        let mut lock_available = false;
        while std::time::Instant::now() < deadline {
            if writer_handle.try_lock().is_ok() {
                lock_available = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        // 旧实现会一直阻塞在 send 上并占着锁：此时消费掉预填项把它解开，
        // 避免测试进程挂死；新实现锁已可用，保持队列满才能验证有界重试超时。
        if !lock_available {
            let _ = receiver.try_recv();
        }
        let result = joiner.join().expect("插入静音线程不应 panic");
        assert!(
            lock_available,
            "插入静音在写入队列满时长期持有写入器锁，会卡住实时采集回调"
        );
        if lock_available {
            // 新实现有界重试后应报错（旧实现已经消费掉阻塞项，result 为 Ok 也会被上面断言拦住）。
            assert!(result.is_err(), "队列持续满时插入静音应有界重试后报错");
            assert_eq!(state.elapsed_secs(), 0.0, "未成功写入的静音不得计入时长");
        }
    }

    // ---- 重采样器：真实信号 ----

    /// 用**真实语音信号**跑一遍 48k → 16k 的重采样。
    ///
    /// 单元测试里用常量 0.5 验过电平，但常量信号不携带语音的频谱结构 ——
    /// 重采样器把语音频段搞坏（幅度压缩、频谱镜像、整段丢失）时，常量测试
    /// 依然会过。真实信号才验得出「重采样之后还认不认得出唤醒词」。
    #[test]
    fn resampler_preserves_real_speech() {
        // 找一个 48k 的真实录音素材：优先用测试用的 fixture（22.05k），
        // 拿不到就跳过 —— 这里要的是「有没有被搞坏」，不是「测哪个文件」。
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join("kws")
            .join("kws-wake-声屉同学.wav");
        if !fixture.is_file() {
            eprintln!("跳过：fixture 不存在（{}）", fixture.display());
            return;
        }
        let mut reader = hound::WavReader::open(&fixture).expect("打开 fixture");
        let spec = reader.spec();
        let raw: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        let src: Vec<f32> = raw.iter().map(|&s| s as f32 / 32768.0).collect();

        // 线性插值上采样到 48k，模拟 48k 设备送进来的样子
        let up = (src.len() as f64 * 48_000.0 / spec.sample_rate as f64) as usize;
        let mut input48 = Vec::with_capacity(up);
        for i in 0..up {
            let pos = i as f64 * spec.sample_rate as f64 / 48_000.0;
            let i0 = pos.floor() as usize;
            let i1 = (i0 + 1).min(src.len() - 1);
            let f = (pos - i0 as f64) as f32;
            input48.push(src[i0] * (1.0 - f) + src[i1] * f);
        }

        // 按 cpal 回调的量级分块喂进去（480 帧 ≈ 10ms @48k）
        let mut r = StreamResampler::new(48_000, 16_000).unwrap();
        let mut out = Vec::new();
        for c in input48.chunks(480) {
            out.extend(r.process(c));
        }

        assert!(!out.is_empty(), "重采样后没有任何输出");
        let peak = out.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
        let rms = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
        eprintln!(
            "48k→16k 重采样输出: {} 个样本, 峰值 {peak:.4}, RMS {rms:.5}",
            out.len()
        );
        // 原始信号的峰值约 0.3、RMS 约 0.03；重采样后不该塌掉
        assert!(peak > 0.1, "重采样后峰值塌了: {peak:.4}");
        assert!(rms > 0.005, "重采样后 RMS 塌了: {rms:.5}");
    }

    // ---- 配置挑选 ----

    #[test]
    fn choose_config_prefers_mono_and_48k() {
        let ranges = vec![
            range(2, 44_100, 48_000, SampleFormat::F32),
            range(1, 44_100, 48_000, SampleFormat::F32),
        ];
        let cfg = choose_config(&ranges, &PREFERRED_RATES).expect("应能选出配置");
        assert_eq!(cfg.channels(), 1, "应优先单声道");
        assert_eq!(cfg.sample_rate().0, 48_000);
    }

    #[test]
    fn choose_config_skips_unsupported_formats() {
        // 默认格式若是 F64/I32 这类我们处理不了的，必须跳过
        let ranges = vec![
            range(1, 44_100, 48_000, SampleFormat::F64),
            range(2, 16_000, 48_000, SampleFormat::I16),
        ];
        let cfg = choose_config(&ranges, &PREFERRED_RATES).expect("应跳过不支持格式");
        assert_eq!(cfg.sample_format(), SampleFormat::I16);
    }

    #[test]
    fn choose_config_falls_back_to_max_rate() {
        // 只有 8k/11k 这种非常规范围时，仍要能打开
        let ranges = vec![range(1, 8_000, 11_025, SampleFormat::I16)];
        let cfg = choose_config(&ranges, &PREFERRED_RATES).expect("应退到最大采样率");
        assert_eq!(cfg.sample_rate().0, 11_025);
    }

    #[test]
    fn choose_config_returns_none_when_empty() {
        assert!(choose_config(&[], &PREFERRED_RATES).is_none());
        let only_f64 = vec![range(1, 48_000, 48_000, SampleFormat::F64)];
        assert!(choose_config(&only_f64, &PREFERRED_RATES).is_none());
    }
}
