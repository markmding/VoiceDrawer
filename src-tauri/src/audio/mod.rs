//! VoiceDrawer · 声屉 —— 音频采集管线
//!
//! # 设计要点
//!
//! **单流 + 状态分流**（PRD §3.2）：始终只打开一个麦克风流，采集到的样本
//! 按当前状态决定去向。
//!
//! ```text
//! 麦克风 (cpal) ─ 16kHz mono f32（重采样后）
//!        │
//!        └─ 分流器 ─┬─→ [状态=录音] → WAV writer（落盘）
//!                   ├─→ [状态=录音] → 电平/峰值计算（波形）
//!                   └─→ [状态=监听] → KWS 引擎（口令唤醒）
//! ```
//!
//! 之所以不用「监听 + 录音」两条独立链路：桌面端同设备并发打开两个麦克风流
//! 在 Windows 部分驱动与 macOS CoreAudio 下会直接失败。
//!
//! 重采样：设备原生采样率通常是 44.1/48kHz，ASR 需要 16kHz，用 rubato 的
//! `FftFixedIn` 做流式重采样。

pub mod capture;
pub mod decode;
pub mod ffmpeg;
pub mod level;
pub mod waveform;
pub mod writer;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

/// 采集状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptureState {
    /// 空闲（流可能仍开着，样本被丢弃）
    Idle,
    /// 正在录音
    Recording,
    /// 仅监听（口令唤醒）
    Listening,
}

/// 口令监听开关对采集状态的影响。
///
/// **只在当前不是录音态时才改状态。** 原来的实现无条件写 `Listening`，把正在
/// 录音的 `Recording` 覆盖掉了，后果是：
///
/// - 录音文件停止写入（`Listening` 分支不写文件）→ 录到一半的音频被静默截断
/// - 口令「结束」永远无效 —— `apply_action(Stop)` 要求当前是 `Recording`
/// - 界面上的电平/波形冻结 → 看起来像程序卡死
///
/// 口令是**叠加**能力：录音时也该能喊「结束」。所以录音中开/关口令监听
/// 都不该动录音状态。
///
/// 抽成纯函数是为了能直接测 —— 搭一个完整的 `AppState` 太重，而这里恰恰
/// 是最容易回归的一处。
pub fn kws_listening_state_change(enabled: bool, current: CaptureState) -> Option<CaptureState> {
    match (enabled, current) {
        // 开监听：只在空闲时进监听态；正在录音就保持录音态
        (true, CaptureState::Idle) => Some(CaptureState::Listening),
        // 关监听：只在监听态时回空闲；正在录音就保持录音态
        (false, CaptureState::Listening) => Some(CaptureState::Idle),
        _ => None,
    }
}

/// 采集错误分类
///
/// 采集失败的原因差别很大，用户能采取的动作也完全不同：
/// 权限没开要去系统设置，设备被独占要关掉别的录音程序，
/// 采样率不支持要换设备。分类后才能给出可执行的提示，而不是一句
/// 「创建音频流失败」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureErrorKind {
    /// 系统拒绝了麦克风访问（Windows 隐私设置 / macOS 授权）
    AccessDenied,
    /// 设备被其他程序独占
    DeviceBusy,
    /// 找不到设备（未插、已拔出、配置里记的设备不在了）
    DeviceMissing,
    /// 设备不支持请求的采样格式/采样率
    ConfigUnsupported,
    /// 流创建后运行期出错
    StreamError,
    /// 录音文件/写入队列出错（磁盘满、无权限、写入队列积压等）
    WriteError,
    /// 设备可打开但收不到任何声音信号（已拔出 / 硬件静音 / 输入源错误）
    SilentInput,
    /// 其他
    Other,
}

/// 采集错误（带分类）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureError {
    pub kind: CaptureErrorKind,
    /// 原始错误文本（语言中立，供日志与详情展示）
    pub message: String,
}

impl CaptureError {
    pub fn new(kind: CaptureErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// 按错误文本判类。
    ///
    /// cpal 把底层错误压成字符串，拿不到结构化的错误码，只能按文本匹配。
    /// 平台差异较大，因此中英日文关键词与 HRESULT 码都列进来。
    pub fn classify(message: impl Into<String>) -> Self {
        let message = message.into();
        let kind = Self::kind_from_text(&message);
        Self { kind, message }
    }

    fn kind_from_text(text: &str) -> CaptureErrorKind {
        let t = text.to_ascii_lowercase();

        // 顺序有意义：先判权限，再判占用。Windows 在隐私关闭时
        // 也可能返回「设备被占用」类提示，但用户要做的动作是开权限。
        const DENIED: [&str; 6] = [
            "0x80070005",
            "e_accessdenied",
            "access is denied",
            "permission denied",
            "拒绝访问",
            "アクセスが拒否",
        ];
        if DENIED.iter().any(|p| t.contains(&p.to_ascii_lowercase())) {
            return CaptureErrorKind::AccessDenied;
        }

        const BUSY: [&str; 6] = [
            "0x8889000a",
            "0x8889000e",
            "device in use",
            "device is in use",
            "被占用",
            "使用中",
        ];
        if BUSY.iter().any(|p| t.contains(&p.to_ascii_lowercase())) {
            return CaptureErrorKind::DeviceBusy;
        }

        const MISSING: [&str; 6] = [
            "0x80070490",
            "no input device",
            "no device",
            "device not found",
            "未找到输入设备",
            "未找到默认输入设备",
        ];
        if MISSING.iter().any(|p| t.contains(&p.to_ascii_lowercase())) {
            return CaptureErrorKind::DeviceMissing;
        }

        const UNSUPPORTED: [&str; 7] = [
            "0x88890008",
            "0x8889000f",
            "not supported",
            "unsupported",
            "invalid format",
            "sample rate",
            "不支持的采样格式",
        ];
        if UNSUPPORTED
            .iter()
            .any(|p| t.contains(&p.to_ascii_lowercase()))
        {
            return CaptureErrorKind::ConfigUnsupported;
        }

        CaptureErrorKind::Other
    }
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CaptureError {}

/// 允许 `?` 把采集错误自动转成命令层通用的 `String` 错误
impl From<CaptureError> for String {
    fn from(e: CaptureError) -> Self {
        e.message
    }
}

/// 录音过程中实时上报的状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaptureSnapshot {
    pub state: CaptureState,
    /// 已录制秒数
    pub elapsed_secs: f64,
    /// 当前 RMS 电平（0.0 - 1.0）
    pub level: f32,
    /// 峰值包络（波形绘制用）
    pub peaks: Vec<f32>,
    /// 设备原生采样率
    pub device_sample_rate: u32,
    /// 目标采样率
    pub target_sample_rate: u32,
    /// 实际打开的设备名（未启动时为 None）
    pub device_name: Option<String>,
    /// 配置里指定的设备名；与实际设备不同说明发生了回退
    pub requested_device: Option<String>,
    /// 最近一次运行期错误（流断开、权限被撤销等）
    pub last_error: Option<CaptureError>,
}

/// 共享状态：由采集线程写、前端读
#[derive(Debug)]
pub struct SharedState {
    /// 当前状态
    pub state: AtomicU32,
    /// 录音是否激活
    pub recording: AtomicBool,
    /// 已采集的采样点数（用于计算时长）
    pub samples: AtomicU32,
    /// 当前电平
    pub level: Mutex<f32>,
    /// 峰值包络
    pub peaks: Mutex<Vec<f32>>,
    /// 设备原生采样率
    pub device_sample_rate: AtomicU32,
    /// 目标采样率
    pub target_sample_rate: AtomicU32,
    /// 实际打开的设备名
    pub device_name: Mutex<Option<String>>,
    /// 配置里指定、但可能没用上的设备名
    pub requested_device: Mutex<Option<String>>,
    /// 最近一次运行期错误
    pub last_error: Mutex<Option<CaptureError>>,
}

impl SharedState {
    /// 创建共享状态
    pub fn new(target_sample_rate: u32) -> Self {
        Self {
            state: AtomicU32::new(0),
            recording: AtomicBool::new(false),
            samples: AtomicU32::new(0),
            level: Mutex::new(0.0),
            peaks: Mutex::new(Vec::new()),
            device_sample_rate: AtomicU32::new(0),
            target_sample_rate: AtomicU32::new(target_sample_rate),
            device_name: Mutex::new(None),
            requested_device: Mutex::new(None),
            last_error: Mutex::new(None),
        }
    }

    /// 记录本次实际打开的设备与配置指定的设备
    pub fn set_device(&self, actual: Option<&str>, requested: Option<&str>) {
        if let Ok(mut g) = self.device_name.lock() {
            *g = actual.map(|s| s.to_string());
        }
        if let Ok(mut g) = self.requested_device.lock() {
            *g = requested.map(|s| s.to_string());
        }
    }

    /// 实际设备名
    pub fn device_name(&self) -> Option<String> {
        self.device_name.lock().ok().and_then(|g| g.clone())
    }

    /// 记录运行期错误（由采集线程回调写入）
    pub fn set_last_error(&self, e: CaptureError) {
        if let Ok(mut g) = self.last_error.lock() {
            *g = Some(e);
        }
    }

    /// 清除运行期错误（重新开流时调用）
    pub fn clear_last_error(&self) {
        if let Ok(mut g) = self.last_error.lock() {
            *g = None;
        }
    }

    /// 设置状态
    pub fn set_state(&self, s: CaptureState) {
        let v = match s {
            CaptureState::Idle => 0,
            CaptureState::Recording => 1,
            CaptureState::Listening => 2,
        };
        self.state.store(v, Ordering::Relaxed);
        self.recording.store(v == 1, Ordering::Relaxed);
    }

    /// 获取状态
    pub fn state(&self) -> CaptureState {
        match self.state.load(Ordering::Relaxed) {
            1 => CaptureState::Recording,
            2 => CaptureState::Listening,
            _ => CaptureState::Idle,
        }
    }

    /// 累加采样点并更新电平
    pub fn push_samples(&self, n: u32, level: f32, peaks: Vec<f32>) {
        self.samples.fetch_add(n, Ordering::Relaxed);
        if let Ok(mut l) = self.level.lock() {
            *l = level;
        }
        if !peaks.is_empty() {
            if let Ok(mut p) = self.peaks.lock() {
                p.extend(peaks);
                // 保留最近 512 个峰值点，避免无限增长
                if p.len() > 512 {
                    let excess = p.len() - 512;
                    p.drain(0..excess);
                }
            }
        }
    }

    /// 已录制秒数
    pub fn elapsed_secs(&self) -> f64 {
        let rate = self.target_sample_rate.load(Ordering::Relaxed).max(1);
        self.samples.load(Ordering::Relaxed) as f64 / rate as f64
    }

    /// 重置（开始新一次录音）
    pub fn reset(&self) {
        self.samples.store(0, Ordering::Relaxed);
        if let Ok(mut p) = self.peaks.lock() {
            p.clear();
        }
        if let Ok(mut l) = self.level.lock() {
            *l = 0.0;
        }
    }

    /// 取快照
    pub fn snapshot(&self) -> CaptureSnapshot {
        let level = self.level.lock().map(|l| *l).unwrap_or(0.0);
        CaptureSnapshot {
            state: self.state(),
            elapsed_secs: self.elapsed_secs(),
            level,
            peaks: self.peaks.lock().map(|p| p.clone()).unwrap_or_default(),
            device_sample_rate: self.device_sample_rate.load(Ordering::Relaxed),
            target_sample_rate: self.target_sample_rate.load(Ordering::Relaxed),
            device_name: self.device_name(),
            requested_device: self.requested_device.lock().ok().and_then(|g| g.clone()),
            last_error: self.last_error.lock().ok().and_then(|g| g.clone()),
        }
    }
}

/// 共享状态句柄
pub type SharedStateHandle = Arc<SharedState>;

/// 采集器句柄
pub struct CaptureHandle {
    /// 共享状态
    pub state: SharedStateHandle,
    /// 停止标志
    pub stop: Arc<AtomicBool>,
    /// 录音输出路径（录音时有效）
    pub output: Arc<Mutex<Option<std::path::PathBuf>>>,
}

impl CaptureHandle {
    /// 请求停止采集
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.state.set_state(CaptureState::Idle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_transitions() {
        let s = SharedState::new(16_000);
        assert_eq!(s.state(), CaptureState::Idle);
        s.set_state(CaptureState::Recording);
        assert_eq!(s.state(), CaptureState::Recording);
        assert!(s.recording.load(Ordering::Relaxed));
        s.set_state(CaptureState::Listening);
        assert_eq!(s.state(), CaptureState::Listening);
        assert!(!s.recording.load(Ordering::Relaxed));
    }

    #[test]
    fn elapsed_computed_from_samples() {
        let s = SharedState::new(16_000);
        s.push_samples(16_000, 0.5, vec![0.1, 0.2]);
        assert!((s.elapsed_secs() - 1.0).abs() < 0.001);
        s.push_samples(8_000, 0.5, vec![]);
        assert!((s.elapsed_secs() - 1.5).abs() < 0.001);
    }

    /// **录音中开启口令监听，不得覆盖录音状态。**
    ///
    /// 回归的是「点开启口令监听 → 录音被中断 → 口令「结束」永远无效 →
    /// 界面像卡死」这一整串症状的源头。
    #[test]
    fn kws_toggle_never_clobbers_recording_state() {
        // 开监听：录音态保持录音态
        assert_eq!(
            kws_listening_state_change(true, CaptureState::Recording),
            None,
            "录音中开启口令监听不得改状态"
        );
        // 关监听：录音态同样保持
        assert_eq!(
            kws_listening_state_change(false, CaptureState::Recording),
            None,
            "录音中关闭口令监听不得改状态"
        );
        // 空闲时开关监听才切状态
        assert_eq!(
            kws_listening_state_change(true, CaptureState::Idle),
            Some(CaptureState::Listening)
        );
        assert_eq!(
            kws_listening_state_change(false, CaptureState::Listening),
            Some(CaptureState::Idle)
        );
        // 重复开关是幂等的
        assert_eq!(
            kws_listening_state_change(true, CaptureState::Listening),
            None
        );
        assert_eq!(kws_listening_state_change(false, CaptureState::Idle), None);
    }

    #[test]
    fn peaks_are_bounded() {
        let s = SharedState::new(16_000);
        for _ in 0..100 {
            s.push_samples(10, 0.5, vec![0.1; 10]);
        }
        assert_eq!(s.peaks.lock().unwrap().len(), 512);
    }

    #[test]
    fn reset_clears_counters() {
        let s = SharedState::new(16_000);
        s.push_samples(16_000, 0.5, vec![0.1]);
        s.reset();
        assert_eq!(s.elapsed_secs(), 0.0);
        assert!(s.peaks.lock().unwrap().is_empty());
    }

    #[test]
    fn classifies_access_denied() {
        // Windows 隐私设置关闭时 WASAPI 返回的码
        let e = CaptureError::classify(
            "创建音频流失败: A backend-specific error has occurred: 拒绝访问。 (0x80070005)",
        );
        assert_eq!(e.kind, CaptureErrorKind::AccessDenied);
        // 原始文本必须保留，便于用户回报
        assert!(e.message.contains("0x80070005"));

        // 英文系统
        assert_eq!(
            CaptureError::classify("Access is denied. (0x80070005)").kind,
            CaptureErrorKind::AccessDenied
        );
    }

    #[test]
    fn classifies_device_busy_and_missing() {
        assert_eq!(
            CaptureError::classify("A backend-specific error has occurred: (0x8889000A)").kind,
            CaptureErrorKind::DeviceBusy
        );
        assert_eq!(
            CaptureError::classify("未找到输入设备: USB Microphone").kind,
            CaptureErrorKind::DeviceMissing
        );
    }

    #[test]
    fn classifies_unsupported_config() {
        assert_eq!(
            CaptureError::classify("不支持的采样格式: F64").kind,
            CaptureErrorKind::ConfigUnsupported
        );
        assert_eq!(
            CaptureError::classify("The requested sample rate is not supported").kind,
            CaptureErrorKind::ConfigUnsupported
        );
    }

    #[test]
    fn unknown_error_falls_back_to_other() {
        let e = CaptureError::classify("something odd happened");
        assert_eq!(e.kind, CaptureErrorKind::Other);
        assert_eq!(e.to_string(), "something odd happened");
    }

    #[test]
    fn snapshot_reports_device_and_last_error() {
        let s = SharedState::new(16_000);
        s.set_device(Some("USB Mic"), Some("USB Mic"));
        assert_eq!(s.snapshot().device_name.as_deref(), Some("USB Mic"));
        assert!(s.snapshot().last_error.is_none());

        s.set_last_error(CaptureError::new(CaptureErrorKind::StreamError, "流断开"));
        assert_eq!(
            s.snapshot().last_error.map(|e| e.kind),
            Some(CaptureErrorKind::StreamError)
        );
        s.clear_last_error();
        assert!(s.snapshot().last_error.is_none());
    }
}
