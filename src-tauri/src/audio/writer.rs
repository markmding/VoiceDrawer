//! VoiceDrawer · 声屉 —— WAV 写入
//!
//! 输出格式固定为 **16kHz / 16bit / 单声道**，直接适配 ASR。
//!
//! 原始文件命名：`raw_{unix_ts}_{uuid}.wav`（UUID 含连字符，不经归档过滤）。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use hound::{SampleFormat, WavSpec, WavWriter};

/// 写入队列的块数上限。按常见的 10ms 采集回调估算，256 块 ≈ 2.5 秒的
/// 磁盘短暂卡顿；队列在正常写盘时几乎总是空的。
const WRITE_QUEUE_CHUNKS: usize = 256;

/// 非阻塞写入尝试结果：插入静音需要区分「队列满可重试」与真正失败。
pub(crate) enum WriteAttempt {
    Written,
    QueueFull,
    Failed(String),
}

/// WAV 写入器（线程安全；采集回调只做非阻塞入队，磁盘写入由独立线程完成）
pub struct WavFileWriter {
    /// 采样块交给后台写入线程；`Option` 仅用于 finalize 时先释放发送端。
    sender: Option<SyncSender<Vec<i16>>>,
    /// 后台写盘线程；finalize 时 join 它，确保 WAV 头写完再返回路径。
    worker: Option<JoinHandle<Result<(), String>>>,
    /// 后台线程写入失败的原始信息（仅在失败路径读取）。
    worker_error: Arc<Mutex<Option<String>>>,
    path: PathBuf,
    sample_rate: u32,
    /// 已成功入队的采样点数（采集回调读时长不需要等磁盘写完）
    frames: AtomicU64,
}

impl WavFileWriter {
    /// 创建 WAV 文件
    pub fn create(path: &Path, sample_rate: u32) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("创建录音目录失败: {e}"))?;
        }

        let spec = WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: SampleFormat::Int,
        };

        // hound 的 `WavWriter::create(path, spec)` 直接接受路径，
        // 内部用 `BufWriter<File>` 包装，返回 `WavWriter<BufWriter<File>>`。
        let writer =
            WavWriter::create(path, spec).map_err(|e| format!("创建 WAV 文件失败: {e}"))?;

        let (sender, receiver) = sync_channel::<Vec<i16>>(WRITE_QUEUE_CHUNKS);
        let worker_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let worker_error_for_thread = worker_error.clone();
        let worker = thread::Builder::new()
            .name("voicedrawer-wav-writer".to_string())
            .spawn(move || -> Result<(), String> {
                let mut writer = writer;
                while let Ok(samples) = receiver.recv() {
                    for &sample in &samples {
                        if let Err(e) = writer.write_sample(sample) {
                            let msg = format!("写入音频样本失败: {e}");
                            if let Ok(mut slot) = worker_error_for_thread.lock() {
                                *slot = Some(msg.clone());
                            }
                            return Err(msg);
                        }
                    }
                }
                writer
                    .finalize()
                    .map_err(|e| format!("完成 WAV 文件失败: {e}"))
            })
            .map_err(|e| format!("启动 WAV 写入线程失败: {e}"))?;

        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            worker_error,
            path: path.to_path_buf(),
            sample_rate,
            frames: AtomicU64::new(0),
        })
    }

    /// 写入 f32 样本（内部转 i16；队列满时阻塞，供插静默/测试等非回调路径使用）
    pub fn write_f32(&self, samples: &[f32]) -> Result<(), String> {
        let pcm = crate::audio::level::f32_to_i16(samples);
        self.write_i16(&pcm)
    }

    /// 写入 i16 样本（队列满时阻塞；**不要**在实时音频回调里调用）
    pub fn write_i16(&self, samples: &[i16]) -> Result<(), String> {
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| "WAV 写入器已完成".to_string())?;
        sender
            .send(samples.to_vec())
            .map_err(|_| self.error_message("WAV 写入线程已退出"))?;
        self.frames
            .fetch_add(samples.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    /// 实时回调专用：只把 i16 块放进有界队列，队列满时立即返回错误，
    /// 绝不阻塞采集线程，也绝不静默丢弃写入失败。
    pub fn try_write_i16(&self, samples: &[i16]) -> Result<(), String> {
        self.try_send_i16(samples.to_vec())
    }

    /// 实时回调专用：转换并尝试非阻塞写入 f32 样本。
    pub fn try_write_f32(&self, samples: &[f32]) -> Result<(), String> {
        let pcm = crate::audio::level::f32_to_i16(samples);
        self.try_send_i16(pcm)
    }

    /// 非阻塞写入 i16，保留「队列满」与「连接断开/已完成」的区别，供调用方
    /// 在锁外做有界重试。
    pub(crate) fn try_write_i16_attempt(&self, samples: &[i16]) -> WriteAttempt {
        self.try_send_i16_attempt(samples.to_vec())
    }

    fn try_send_i16(&self, pcm: Vec<i16>) -> Result<(), String> {
        match self.try_send_i16_attempt(pcm) {
            WriteAttempt::Written => Ok(()),
            WriteAttempt::QueueFull => Err("音频写入队列已满，磁盘写入过慢".to_string()),
            WriteAttempt::Failed(e) => Err(e),
        }
    }

    fn try_send_i16_attempt(&self, pcm: Vec<i16>) -> WriteAttempt {
        let Some(sender) = self.sender.as_ref() else {
            return WriteAttempt::Failed("WAV 写入器已完成".to_string());
        };
        let frames = pcm.len() as u64;
        match sender.try_send(pcm) {
            Ok(()) => {
                self.frames.fetch_add(frames, Ordering::Relaxed);
                WriteAttempt::Written
            }
            Err(TrySendError::Full(_)) => WriteAttempt::QueueFull,
            Err(TrySendError::Disconnected(_)) => {
                WriteAttempt::Failed(self.error_message("WAV 写入线程已退出"))
            }
        }
    }

    fn error_message(&self, fallback: &str) -> String {
        self.worker_error
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .unwrap_or_else(|| fallback.to_string())
    }

    /// 完成写入并关闭文件（写 WAV 头）
    pub fn finalize(mut self) -> Result<PathBuf, String> {
        // 释放发送端 → 后台线程排空队列后 finalize；再 join 等 WAV 头落盘。
        self.sender.take();
        if let Some(worker) = self.worker.take() {
            match worker.join() {
                Ok(Ok(())) => {}
                Ok(Err(e)) => return Err(e),
                Err(_) => return Err("WAV 写入线程异常终止".to_string()),
            }
        }
        Ok(self.path)
    }

    /// 时长（秒）
    pub fn duration_secs(&self) -> f64 {
        self.frames.load(Ordering::Relaxed) as f64 / self.sample_rate.max(1) as f64
    }

    /// 采样率（插入静默时用来算样本数）
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// 文件路径
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 测试用：发送端对端已断开，模拟写入线程已退出。
    #[cfg(test)]
    pub(crate) fn disconnected_for_test() -> Self {
        let (sender, receiver) = sync_channel::<Vec<i16>>(1);
        drop(receiver);
        Self {
            sender: Some(sender),
            worker: None,
            worker_error: Arc::new(Mutex::new(Some("模拟写入线程已退出".to_string()))),
            path: PathBuf::new(),
            sample_rate: 16_000,
            frames: AtomicU64::new(0),
        }
    }

    /// 测试用：先塞满队列并保留接收端待测试手动消费，模拟磁盘写入卡住。
    /// 调用方必须持有返回的接收端，否则发送端会变成 Disconnected 而不是 Full。
    #[cfg(test)]
    pub(crate) fn full_queue_with_receiver_for_test() -> (Self, std::sync::mpsc::Receiver<Vec<i16>>)
    {
        let (sender, receiver) = sync_channel::<Vec<i16>>(1);
        sender.try_send(vec![0i16; 16]).unwrap();
        let writer = Self {
            sender: Some(sender),
            worker: None,
            worker_error: Arc::new(Mutex::new(None)),
            path: PathBuf::new(),
            sample_rate: 16_000,
            frames: AtomicU64::new(0),
        };
        (writer, receiver)
    }
}

/// 生成原始录音文件名：`raw_{unix_ts}_{uuid}.wav`
///
/// UUID 保留标准连字符形式（原始文件不经过归档过滤规则）。
pub fn raw_file_name(unix_ts: i64, uuid: &str) -> String {
    format!("raw_{unix_ts}_{uuid}.wav")
}

/// 生成原始录音的完整路径
pub fn raw_file_path(dir: &Path, unix_ts: i64, uuid: &str) -> PathBuf {
    dir.join(raw_file_name(unix_ts, uuid))
}

/// 共享写入器句柄
pub type SharedWriter = Arc<WavFileWriter>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_name_format() {
        let name = raw_file_name(1763901234, "0412f3a0-90c4-4078-b106-88e826251452");
        assert_eq!(
            name,
            "raw_1763901234_0412f3a0-90c4-4078-b106-88e826251452.wav"
        );
    }

    #[test]
    fn writes_valid_wav() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        let w = WavFileWriter::create(&path, 16_000).unwrap();
        w.write_f32(&vec![0.0; 16_000]).unwrap(); // 1 秒
        assert!((w.duration_secs() - 1.0).abs() < 0.001);
        let final_path = w.finalize().unwrap();
        assert!(final_path.exists());

        // 读回验证格式
        let reader = hound::WavReader::open(&final_path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, 16_000);
        assert_eq!(spec.bits_per_sample, 16);
        assert_eq!(spec.sample_format, SampleFormat::Int);
    }

    #[test]
    fn duration_tracks_samples() {
        let dir = tempfile::tempdir().unwrap();
        let w = WavFileWriter::create(&dir.path().join("t.wav"), 16_000).unwrap();
        w.write_f32(&vec![0.0; 32_000]).unwrap();
        assert!((w.duration_secs() - 2.0).abs() < 0.001);
    }

    #[test]
    fn creates_parent_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/deep/t.wav");
        let w = WavFileWriter::create(&path, 16_000).unwrap();
        w.write_f32(&[0.0]).unwrap();
        w.finalize().unwrap();
        assert!(path.exists());
    }

    #[test]
    fn background_writer_preserves_submitted_samples_after_finalize() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bg.wav");
        let w = WavFileWriter::create(&path, 16_000).unwrap();
        let first: Vec<f32> = (0..1600).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
        let second = vec![-0.25f32; 1600];
        w.try_write_f32(&first).unwrap();
        w.try_write_f32(&second).unwrap();
        assert!((w.duration_secs() - 0.2).abs() < 0.001);
        let final_path = w.finalize().unwrap();

        let mut reader = hound::WavReader::open(&final_path).unwrap();
        assert_eq!(reader.duration(), 3200);
        let expected = [
            crate::audio::level::f32_to_i16(&first),
            crate::audio::level::f32_to_i16(&second),
        ]
        .concat();
        let actual: Vec<i16> = reader.samples::<i16>().map(|s| s.unwrap()).collect();
        assert_eq!(actual, expected, "后台写入不得丢样本或改变顺序");
    }

    #[test]
    fn realtime_send_is_nonblocking_when_queue_is_full() {
        let (sender, _receiver) = sync_channel::<Vec<i16>>(1);
        let w = WavFileWriter {
            sender: Some(sender),
            worker: None,
            worker_error: Arc::new(Mutex::new(None)),
            path: PathBuf::new(),
            sample_rate: 16_000,
            frames: AtomicU64::new(0),
        };
        w.try_write_f32(&[0.25; 160]).unwrap();
        let started = std::time::Instant::now();
        let err = w.try_write_f32(&[0.25; 160]).unwrap_err();
        assert!(err.contains("队列已满"), "实际错误：{err}");
        assert!(
            started.elapsed() < std::time::Duration::from_millis(200),
            "队列满时必须立即返回错误而不是卡住采集回调"
        );
        assert!(
            (w.duration_secs() - 0.01).abs() < 0.0001,
            "失败块不计入时长"
        );
    }

    #[test]
    fn disconnected_worker_error_is_reported_not_swallowed() {
        let w = WavFileWriter::disconnected_for_test();
        let err = w.try_write_f32(&[0.0; 160]).unwrap_err();
        assert!(
            err.contains("模拟写入线程已退出"),
            "应带回后台线程的原始错误，实际：{err}"
        );
    }
}
