//! VoiceDrawer · 声屉 —— 音频解码与归一化
//!
//! # 为什么需要这一层
//!
//! 扫描层接受 `wav / mp3 / m4a / aac / flac / ogg / opus / wma`（用户手上有什么就收什么），
//! 但本地 ASR 插件是 whisper.cpp，它的音频读取靠 **miniaudio**：
//!
//! ```text
//! read_audio_data: trying to decode with miniaudio
//! read_audio_data: failed to read audio data
//! error: failed to read audio file '...5.m4a'
//! → 退出码 11
//! ```
//!
//! miniaudio 没有 AAC 解码器，**m4a/aac 必挂**；wma/opus 同样不支持。
//! 这类失败会被包装成「插件退出码 11」，对用户毫无信息量。
//!
//! 另一个坑是**采样率**：录音机常给 48kHz，而分片逻辑写死 16kHz 头。
//! 直接把 48k 样本塞进 16k 头，whisper 会按 3 倍速去解 —— 转出来是乱语，
//! 甚至判定为「读不出音频」。
//!
//! 所以：**进 ASR 之前统一归一化成 16kHz / 单声道 / 16bit PCM WAV**。
//! 之后所有环节（分片、暂存、插件、远端上传）都只需面对一种格式。
//!
//! 解码规则：
//! - `.wav` → 用 hound 直读（支持 8/16/24/32bit 整型与 32bit 浮点，含多声道下混）
//! - `.mp3 / .m4a / .mp4 / .aac / .flac / .ogg` → 用 symphonia（纯 Rust，无外部进程）
//! - 其它（`.wma / .opus` 等）→ **明确报错**，不把「解不了」伪装成插件故障

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use rubato::Resampler;

use crate::audio::capture::TARGET_SAMPLE_RATE;

/// 归一化后的音频
///
/// `temporary` 为真时（解码或重采样产生的新文件），Drop 时自动删除，
/// 不留临时垃圾；源文件本来合规时就**原样返回**，不动用户的文件。
pub struct Normalized {
    path: PathBuf,
    duration_secs: f64,
    temporary: bool,
}

impl Normalized {
    /// 可供 ASR 读取的音频路径
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 时长（秒）
    pub fn duration_secs(&self) -> f64 {
        self.duration_secs
    }

    /// 是否产生了临时文件
    pub fn is_temporary(&self) -> bool {
        self.temporary
    }
}

impl Drop for Normalized {
    fn drop(&mut self) {
        if self.temporary {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// 把任意受支持的音频归一化成 16kHz / 单声道 / 16bit WAV。
///
/// 已经是目标格式时直接返回源路径（零拷贝、零临时文件）。
/// 否则在 `out_dir` 下生成 `normalized-<uuid>.wav`，由 [`Normalized`] 负责清理。
pub fn normalize(src: &Path, out_dir: &Path) -> Result<Normalized, String> {
    let ext = src
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "wav" {
        return normalize_wav(src, out_dir);
    }

    // 视频（含 mp4 容器）：交给外部 ffmpeg 取音轨 —— symphonia 的 isomp4
    // 只认纯音频容器，mkv/webm/avi 等更解不了。缺 ffmpeg 时明确报错。
    if crate::audio::ffmpeg::is_video_file(src) {
        return normalize_with_ffmpeg(src, out_dir);
    }

    if !matches!(ext.as_str(), "mp3" | "m4a" | "aac" | "flac" | "ogg") {
        // 其余容器（wma / opus / …）：ffmpeg 在就抽音轨，不在才明确报错
        if crate::audio::ffmpeg::available() {
            return normalize_with_ffmpeg(src, out_dir);
        }
        return Err(format!(
            "不支持的音频格式「.{ext}」。本地 ASR 插件只接受 wav/mp3/m4a/aac/flac/ogg，\
             请先转换为其中之一（或用支持该格式的远端 ASR）。"
        ));
    }

    let mut decoder = CompressedDecoder::open(src, &ext)?;
    let rate = decoder.rate();
    normalize_with_feeder(
        out_dir,
        rate,
        Some("音频解码后没有任何采样数据（文件可能损坏或只有元数据）"),
        |sink| decoder.decode_stream(|chunk| sink.push(chunk)),
    )
}

/// 用外部 ffmpeg 归一化（视频容器 / symphonia 不支持的格式）。
fn normalize_with_ffmpeg(src: &Path, out_dir: &Path) -> Result<Normalized, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建临时目录失败: {e}"))?;
    let path = out_dir.join(format!("normalized-{}.wav", uuid::Uuid::new_v4().simple()));
    crate::audio::ffmpeg::extract_wav(src, &path)?;
    let reader = hound::WavReader::open(&path).map_err(|e| format!("打开归一化音频失败: {e}"))?;
    let spec = reader.spec();
    let duration_secs = reader.duration() as f64 / spec.sample_rate.max(1) as f64;
    Ok(Normalized {
        path,
        duration_secs,
        temporary: true,
    })
}

/// WAV 输入：合规则直通，否则下混 / 重采样后重写。
fn normalize_wav(src: &Path, out_dir: &Path) -> Result<Normalized, String> {
    let reader = hound::WavReader::open(src).map_err(|e| format!("打开音频文件失败: {e}"))?;
    let spec = reader.spec();
    let frames = reader.duration() as f64;
    let duration_secs = frames / spec.sample_rate.max(1) as f64;

    let already_ok = spec.channels == 1
        && spec.sample_rate == TARGET_SAMPLE_RATE
        && spec.bits_per_sample == 16
        && spec.sample_format == hound::SampleFormat::Int;
    if already_ok {
        return Ok(Normalized {
            path: src.to_path_buf(),
            duration_secs,
            temporary: false,
        });
    }

    let rate = spec.sample_rate.max(1);
    normalize_with_feeder(out_dir, rate, None, move |sink| {
        stream_wav_mono_from(reader, |chunk| sink.push(chunk)).map(|_| ())
    })
}

/// 有界内存的归一化：输入边解码边喂给 `StreamingNormalizer`，峰值内存不随
/// 录音时长增长（只保留重采样尾窗与固定大小输出缓冲）。
fn normalize_with_feeder<F>(
    out_dir: &Path,
    from_rate: u32,
    empty_error: Option<&str>,
    feed: F,
) -> Result<Normalized, String>
where
    F: FnOnce(&mut StreamingNormalizer) -> Result<(), String>,
{
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建临时目录失败: {e}"))?;
    let path = out_dir.join(format!("normalized-{}.wav", uuid::Uuid::new_v4().simple()));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: TARGET_SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let writer =
        hound::WavWriter::create(&path, spec).map_err(|e| format!("创建归一化音频失败: {e}"))?;
    let mut sink = match StreamingNormalizer::new(
        path.clone(),
        writer,
        from_rate,
        TARGET_SAMPLE_RATE,
        empty_error.map(str::to_string),
    ) {
        Ok(s) => s,
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            return Err(e);
        }
    };
    feed(&mut sink)?;
    let duration_secs = sink.finish()?;
    Ok(Normalized {
        path,
        duration_secs,
        temporary: true,
    })
}

/// 流式 WAV 归一化使用的输入输出常量。
const STREAM_WAV_CHUNK_FRAMES: usize = 8192;
const STREAM_OUTPUT_TAIL_SAMPLES: usize = 65_536;

enum StreamMode {
    Direct,
    Resample {
        resampler: rubato::SincFixedIn<f32>,
        pending: Vec<f32>,
        delay_remaining: usize,
    },
}

/// 边解码边重采样、边写盘，只保留固定的尾窗缓冲。
struct StreamingNormalizer {
    path: PathBuf,
    writer: Option<hound::WavWriter<std::io::BufWriter<std::fs::File>>>,
    mode: StreamMode,
    from_rate: u32,
    out_rate: u32,
    total_in: u64,
    written: u64,
    tail: std::collections::VecDeque<f32>,
    tail_keep: usize,
    empty_error: Option<String>,
    finished: bool,
}

fn quantize_pcm_sample(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

fn make_stream_resampler(from: u32, to: u32) -> Result<rubato::SincFixedIn<f32>, String> {
    use rubato::{
        SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
        calculate_cutoff,
    };
    const SINC_LEN: usize = 128;
    let window = WindowFunction::Blackman2;
    let params = SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: calculate_cutoff(SINC_LEN, window),
        oversampling_factor: 256,
        interpolation: SincInterpolationType::Quadratic,
        window,
    };
    SincFixedIn::<f32>::new(to as f64 / from as f64, 1.0, params, 1024, 1)
        .map_err(|e| format!("创建重采样器失败: {e}"))
}

impl StreamingNormalizer {
    fn new(
        path: PathBuf,
        writer: hound::WavWriter<std::io::BufWriter<std::fs::File>>,
        from_rate: u32,
        out_rate: u32,
        empty_error: Option<String>,
    ) -> Result<Self, String> {
        if from_rate == 0 || out_rate == 0 {
            return Err("音频采样率不能为 0".to_string());
        }
        let (mode, tail_keep) = if from_rate == out_rate {
            (StreamMode::Direct, 0)
        } else {
            let resampler = make_stream_resampler(from_rate, out_rate)?;
            let delay_remaining = resampler.output_delay();
            let tail_keep =
                STREAM_OUTPUT_TAIL_SAMPLES.max(resampler.output_frames_max().saturating_mul(4));
            (
                StreamMode::Resample {
                    resampler,
                    pending: Vec::with_capacity(2048),
                    delay_remaining,
                },
                tail_keep,
            )
        };
        Ok(Self {
            path,
            writer: Some(writer),
            mode,
            from_rate,
            out_rate,
            total_in: 0,
            written: 0,
            tail: std::collections::VecDeque::with_capacity(tail_keep),
            tail_keep,
            empty_error,
            finished: false,
        })
    }

    fn write_one(&mut self, sample: f32) -> Result<(), String> {
        let writer = self
            .writer
            .as_mut()
            .ok_or_else(|| "归一化音频写入器已关闭".to_string())?;
        writer
            .write_sample(quantize_pcm_sample(sample))
            .map_err(|e| format!("写入归一化音频失败: {e}"))?;
        self.written += 1;
        Ok(())
    }

    fn accept_output(&mut self, produced: &[f32]) -> Result<(), String> {
        if produced.is_empty() {
            return Ok(());
        }
        let skip = match &mut self.mode {
            StreamMode::Resample {
                delay_remaining, ..
            } => {
                let skip = (*delay_remaining).min(produced.len());
                *delay_remaining -= skip;
                skip
            }
            StreamMode::Direct => 0,
        };
        let remaining = &produced[skip..];
        if remaining.is_empty() {
            return Ok(());
        }
        self.tail.extend(remaining.iter().copied());
        while self.tail.len() > self.tail_keep {
            if let Some(sample) = self.tail.pop_front() {
                self.write_one(sample)?;
            }
        }
        Ok(())
    }

    fn push(&mut self, samples: &[f32]) -> Result<(), String> {
        if samples.is_empty() {
            return Ok(());
        }
        self.total_in += samples.len() as u64;

        if matches!(self.mode, StreamMode::Direct) {
            for &sample in samples {
                self.write_one(sample)?;
            }
            return Ok(());
        }

        if let StreamMode::Resample { pending, .. } = &mut self.mode {
            pending.extend_from_slice(samples);
        }
        while let StreamMode::Resample {
            resampler, pending, ..
        } = &mut self.mode
        {
            let chunk_size = resampler.input_frames_next();
            if pending.len() < chunk_size {
                break;
            }
            let input = &pending[..chunk_size];
            let produced = resampler
                .process(&[input], None)
                .map_err(|e| format!("重采样失败: {e}"))?;
            pending.drain(..chunk_size);
            let produced = produced.into_iter().next().unwrap_or_default();
            self.accept_output(&produced)?;
        }
        Ok(())
    }

    fn finalize_writer(&mut self) -> Result<(), String> {
        let writer = self
            .writer
            .take()
            .ok_or_else(|| "归一化音频写入器已关闭".to_string())?;
        writer
            .finalize()
            .map_err(|e| format!("完成归一化音频失败: {e}"))?;
        Ok(())
    }

    fn finish(&mut self) -> Result<f64, String> {
        if self.total_in == 0 {
            if let Some(error) = self.empty_error.take() {
                return Err(error);
            }
        }
        if matches!(self.mode, StreamMode::Direct) {
            self.finalize_writer()?;
            self.finished = true;
            return Ok(self.written as f64 / self.out_rate as f64);
        }

        let out_len =
            (self.total_in as f64 * self.out_rate as f64 / self.from_rate as f64).round() as usize;
        if out_len == 0 {
            self.tail.clear();
            self.finalize_writer()?;
            self.finished = true;
            return Ok(0.0);
        }

        let pending_tail = match &mut self.mode {
            StreamMode::Resample { pending, .. } => std::mem::take(pending),
            StreamMode::Direct => unreachable!(),
        };
        if !pending_tail.is_empty() {
            let produced = match &mut self.mode {
                StreamMode::Resample {
                    resampler, pending, ..
                } => {
                    let produced = resampler
                        .process_partial(Some(&[&pending_tail[..]]), None)
                        .map_err(|e| format!("重采样收尾失败: {e}"))?;
                    pending.clear();
                    produced.into_iter().next().unwrap_or_default()
                }
                StreamMode::Direct => unreachable!(),
            };
            self.accept_output(&produced)?;
        }

        let mut stalls = 0usize;
        while self.written as usize + self.tail.len() < out_len {
            let produced = match &mut self.mode {
                StreamMode::Resample { resampler, .. } => resampler
                    .process_partial::<&[f32]>(None, None)
                    .map_err(|e| format!("重采样收尾失败: {e}"))?
                    .into_iter()
                    .next()
                    .unwrap_or_default(),
                StreamMode::Direct => unreachable!(),
            };
            if produced.is_empty() {
                stalls += 1;
                if stalls > 100 {
                    return Err("重采样收尾失败：无法产出足够样本".to_string());
                }
            } else {
                stalls = 0;
            }
            self.accept_output(&produced)?;
        }

        let needed = out_len.saturating_sub(self.written as usize);
        if self.tail.len() < needed {
            return Err(format!(
                "重采样收尾失败：样本不足（需要 {needed}，仅有 {}）",
                self.tail.len()
            ));
        }
        for _ in 0..needed {
            let sample = self
                .tail
                .pop_front()
                .ok_or_else(|| "重采样收尾失败：样本不足".to_string())?;
            self.write_one(sample)?;
        }
        self.tail.clear();
        self.finalize_writer()?;
        self.finished = true;
        Ok(out_len as f64 / self.out_rate as f64)
    }
}

impl Drop for StreamingNormalizer {
    fn drop(&mut self) {
        if !self.finished {
            // 先关闭写入器再删文件，避免 Windows 上句柄未释放导致删除失败。
            self.writer.take();
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// 边读 WAV 边按帧下混并分块回调，内存占用与文件时长无关。
fn stream_wav_mono_from<R, F>(mut reader: hound::WavReader<R>, mut on: F) -> Result<(), String>
where
    R: std::io::Read + std::io::Seek,
    F: FnMut(&[f32]) -> Result<(), String>,
{
    use hound::SampleFormat;

    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let frames = reader.duration() as usize;
    let mut mono = Vec::with_capacity(STREAM_WAV_CHUNK_FRAMES);

    macro_rules! stream_mono {
        ($ty:ty, $scale:expr) => {{
            let mut samples = reader.samples::<$ty>();
            let mut remaining = frames;
            while remaining > 0 {
                mono.clear();
                let want = remaining.min(STREAM_WAV_CHUNK_FRAMES);
                let mut ended = false;
                'frames: for _ in 0..want {
                    let mut sum = 0.0f64;
                    for _ in 0..channels {
                        match samples.next() {
                            Some(Ok(v)) => sum += v as f64 * $scale,
                            Some(Err(e)) => return Err(format!("读取音频样本失败: {e}")),
                            None => {
                                ended = true;
                                break 'frames;
                            }
                        }
                    }
                    mono.push((sum / channels as f64) as f32);
                }
                remaining = remaining.saturating_sub(mono.len());
                if !mono.is_empty() {
                    on(&mono)?;
                }
                if ended {
                    break;
                }
            }
        }};
    }

    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => stream_mono!(f32, 1.0),
        (SampleFormat::Int, 8) => stream_mono!(i8, 1.0 / 128.0),
        (SampleFormat::Int, 16) => stream_mono!(i16, 1.0 / 32768.0),
        (SampleFormat::Int, 24) => stream_mono!(i32, 1.0 / 8_388_608.0),
        (SampleFormat::Int, 32) => stream_mono!(i32, 1.0 / 2_147_483_648.0),
        (fmt, bits) => {
            return Err(format!(
                "不支持的 WAV 采样格式：{fmt:?} / {bits}bit（支持 8/16/24/32bit 整型与 32bit 浮点）"
            ));
        }
    }
    Ok(())
}

/// 读取 WAV 的指定帧区间并下混成单声道 f32。
///
/// `start..end` 以**帧**为单位（多声道算一帧），`end = u64::MAX` 表示读到末尾。
/// 先 seek 到起点再读目标区间，内存只保留目标窗口；分片转写时不会把整段
/// 长录音先用 `collect` 装进内存再切片。
pub fn read_wav_mono_range(src: &Path, start: u64, end: u64) -> Result<(Vec<f32>, u32), String> {
    let reader = hound::WavReader::open(src).map_err(|e| format!("打开音频文件失败: {e}"))?;
    read_wav_mono_range_from(reader, start, end)
}

fn read_wav_mono_range_from<R: std::io::Read + std::io::Seek>(
    mut reader: hound::WavReader<R>,
    start: u64,
    end: u64,
) -> Result<(Vec<f32>, u32), String> {
    use hound::SampleFormat;

    let spec = reader.spec();
    let rate = spec.sample_rate.max(1);
    let channels = spec.channels.max(1) as usize;

    let total_frames = reader.duration() as u64;
    let start = start.min(total_frames);
    let end = end.min(total_frames);
    if start >= end {
        return Ok((Vec::new(), rate));
    }
    reader
        .seek(start as u32)
        .map_err(|e| format!("定位音频位置失败: {e}"))?;

    let frames_to_read = (end - start) as usize;
    // 不按整个目标区间的上限一次性预分配；长录音整段归一化时让它随读取增长。
    let mut mono = Vec::with_capacity(frames_to_read.min(1_048_576));

    // 采样格式 → 归一化到 [-1.0, 1.0] 的换算，边读边按帧下混。
    macro_rules! read_mono {
        ($ty:ty, $scale:expr) => {{
            let mut samples = reader.samples::<$ty>();
            'frames: for _ in 0..frames_to_read {
                let mut sum = 0.0f64;
                for _ in 0..channels {
                    match samples.next() {
                        Some(Ok(v)) => sum += v as f64 * $scale,
                        Some(Err(e)) => return Err(format!("读取音频样本失败: {e}")),
                        None => break 'frames,
                    }
                }
                mono.push((sum / channels as f64) as f32);
            }
        }};
    }

    match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Float, 32) => read_mono!(f32, 1.0),
        (SampleFormat::Int, 8) => read_mono!(i8, 1.0 / 128.0),
        (SampleFormat::Int, 16) => read_mono!(i16, 1.0 / 32768.0),
        (SampleFormat::Int, 24) => read_mono!(i32, 1.0 / 8_388_608.0),
        (SampleFormat::Int, 32) => read_mono!(i32, 1.0 / 2_147_483_648.0),
        (fmt, bits) => {
            return Err(format!(
                "不支持的 WAV 采样格式：{fmt:?} / {bits}bit（支持 8/16/24/32bit 整型与 32bit 浮点）"
            ));
        }
    }
    Ok((mono, rate))
}

/// 压缩格式的流式解码器：边读包边产出单声道 f32，不把整段音频留在内存里。
struct CompressedDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::Decoder>,
    track_id: u32,
    rate: u32,
}

impl CompressedDecoder {
    fn open(src: &Path, ext: &str) -> Result<Self, String> {
        use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
        use symphonia::core::formats::FormatOptions;
        use symphonia::core::io::MediaSourceStream;
        use symphonia::core::meta::MetadataOptions;
        use symphonia::core::probe::Hint;

        let file = std::fs::File::open(src).map_err(|e| format!("打开音频文件失败: {e}"))?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());

        let mut hint = Hint::new();
        hint.with_extension(ext);
        let probed = symphonia::default::get_probe()
            .format(
                &hint,
                mss,
                &FormatOptions {
                    enable_gapless: true,
                    ..Default::default()
                },
                &MetadataOptions::default(),
            )
            .map_err(|e| format!("音频容器解析失败（.{ext}）：{e}"))?;
        let format = probed.format;

        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .ok_or_else(|| "音频文件中没有可解码的音轨".to_string())?;
        let track_id = track.id;
        let rate = track
            .codec_params
            .sample_rate
            .ok_or_else(|| "音频缺少采样率信息".to_string())?;
        let decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())
            .map_err(|e| format!("不支持的音频编码（.{ext}）：{e}"))?;

        Ok(Self {
            format,
            decoder,
            track_id,
            rate,
        })
    }

    fn rate(&self) -> u32 {
        self.rate
    }

    fn decode_stream<F>(&mut self, mut on: F) -> Result<(), String>
    where
        F: FnMut(&[f32]) -> Result<(), String>,
    {
        use symphonia::core::audio::SampleBuffer;
        use symphonia::core::errors::Error as SymError;

        let mut mono: Vec<f32> = Vec::with_capacity(2048);
        loop {
            let packet = match self.format.next_packet() {
                Ok(p) => p,
                Err(SymError::IoError(e)) if e.kind() == ErrorKind::UnexpectedEof => break,
                Err(SymError::ResetRequired) => break,
                Err(e) => return Err(format!("读取音频数据失败：{e}")),
            };
            if packet.track_id() != self.track_id {
                continue;
            }
            let decoded = match self.decoder.decode(&packet) {
                Ok(d) => d,
                // 单个包损坏不该让整段录音失败
                Err(SymError::DecodeError(_)) => continue,
                Err(e) => return Err(format!("解码音频失败：{e}")),
            };
            let spec = *decoded.spec();
            let channels = spec.channels.count().max(1);
            let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
            buf.copy_interleaved_ref(decoded);
            mono.clear();
            for frame in buf.samples().chunks(channels) {
                mono.push(frame.iter().sum::<f32>() / channels as f32);
            }
            if !mono.is_empty() {
                on(&mono)?;
            }
        }
        Ok(())
    }
}

/// 用 symphonia 解码压缩格式，返回单声道 f32 与源采样率。
pub(crate) fn decode_compressed(src: &Path, ext: &str) -> Result<(Vec<f32>, u32), String> {
    let mut decoder = CompressedDecoder::open(src, ext)?;
    let rate = decoder.rate();
    let mut mono = Vec::new();
    decoder.decode_stream(|chunk| {
        mono.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok((mono, rate))
}

/// 离线带限重采样（rubato `SincFixedIn`）。
///
/// 文件归一化与分片提取都在 ASR 前把音频变成 16 kHz，不能用简单的
/// 线性插值「抽样」：那会把高于目标奈奎斯特频率的成分折回通带，
/// 且样本差异会被 Whisper 放大（0.48.2 审计里英文尾句重复即为一例）。
/// 这里用带抗混叠滤波的 sinc 插值，按整数比与任意采样率都能用；
/// 固定输入块处理完整文件，末尾补零把滤波器的延迟推出后再裁掉，
/// 输出长度沿用旧的按秒数四舍五入约定，避免时间戳漂移。
pub fn resample(samples: &[f32], from: u32, to: u32) -> Result<Vec<f32>, String> {
    if from == 0 || to == 0 {
        return Err("音频采样率不能为 0".to_string());
    }
    if from == to || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    use rubato::{
        Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
        calculate_cutoff,
    };

    const SINC_LEN: usize = 128;
    let window = WindowFunction::Blackman2;
    let params = SincInterpolationParameters {
        sinc_len: SINC_LEN,
        f_cutoff: calculate_cutoff(SINC_LEN, window),
        oversampling_factor: 256,
        interpolation: SincInterpolationType::Quadratic,
        window,
    };
    let mut resampler = SincFixedIn::<f32>::new(to as f64 / from as f64, 1.0, params, 1024, 1)
        .map_err(|e| format!("创建重采样器失败: {e}"))?;

    let out_len = (samples.len() as f64 * to as f64 / from as f64).round() as usize;
    if out_len == 0 {
        return Ok(Vec::new());
    }
    let delay = resampler.output_delay();
    let chunk = resampler.input_frames_next();
    let mut out = Vec::with_capacity(delay + out_len + resampler.output_frames_max());
    let mut pos = 0;
    while pos < samples.len() {
        let end = (pos + chunk).min(samples.len());
        let input = [&samples[pos..end]];
        let produced = if end - pos == chunk {
            resampler.process(&input, None)
        } else {
            resampler.process_partial(Some(&input), None)
        }
        .map_err(|e| format!("重采样失败: {e}"))?;
        out.extend_from_slice(&produced[0]);
        pos = end;
    }
    // 最后一块的滤波尾音还在内部缓冲里；补零把它们推出来，
    // 直到够裁掉前导延迟、拿到完整的目标时长。某些块可能暂不产出样本。
    while out.len() < delay + out_len {
        let produced = resampler
            .process_partial::<&[f32]>(None, None)
            .map_err(|e| format!("重采样收尾失败: {e}"))?;
        out.extend_from_slice(&produced[0]);
    }
    Ok(out[delay..delay + out_len].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// 写一段测试 WAV：channels 声道、rate 采样率、指定秒数（正弦波）
    fn write_wav(path: &Path, channels: u16, rate: u32, secs: f64, freq: f32) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        let frames = (rate as f64 * secs) as usize;
        for i in 0..frames {
            let v = (i as f32 / rate as f32 * freq * std::f32::consts::TAU).sin();
            let s = (v * 16000.0) as i16;
            for _ in 0..channels {
                w.write_sample(s).unwrap();
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn compliant_wav_passes_through() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("ok.wav");
        write_wav(&src, 1, TARGET_SAMPLE_RATE, 1.0, 440.0);

        let n = normalize(&src, dir.path()).unwrap();
        assert!(!n.is_temporary(), "合规的 16k 单声道 WAV 不应复制");
        assert_eq!(n.path(), src);
        assert!((n.duration_secs() - 1.0).abs() < 0.02);
    }

    #[test]
    fn stereo_48k_is_downmixed_and_resampled() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("mic 48k stereo.wav");
        write_wav(&src, 2, 48_000, 2.0, 440.0);

        let n = normalize(&src, dir.path()).unwrap();
        assert!(n.is_temporary(), "48k 立体声必须归一化");

        let reader = hound::WavReader::open(n.path()).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.channels, 1);
        assert_eq!(spec.sample_rate, TARGET_SAMPLE_RATE);
        assert_eq!(spec.bits_per_sample, 16);
        // 2 秒 @48k → 2 秒 @16k（±0.05s）
        assert!(
            (n.duration_secs() - 2.0).abs() < 0.05,
            "实际 {}",
            n.duration_secs()
        );
    }

    #[test]
    fn streaming_normalizer_keeps_bounded_buffers_for_long_input() {
        let dir = tempfile::tempdir().unwrap();
        let chunk_frames = 4096usize;
        let rate = 48_000u32;
        let total_frames = rate as usize * 30;
        let mut fed = 0usize;
        let n = normalize_with_feeder(dir.path(), rate, None, |sink| {
            let chunk: Vec<f32> = (0..chunk_frames).map(|i| (i as f32 * 0.01).sin()).collect();
            while fed < total_frames {
                let take = chunk_frames.min(total_frames - fed);
                sink.push(&chunk[..take])?;
                fed += take;
                if let StreamMode::Resample { pending, .. } = &sink.mode {
                    assert!(
                        pending.len() < 2048,
                        "重采样待处理缓冲应保持有界，实际 {} 样本",
                        pending.len()
                    );
                }
                assert!(
                    sink.tail.len() <= sink.tail_keep,
                    "输出尾窗应不超过上限，实际 {} > {}",
                    sink.tail.len(),
                    sink.tail_keep
                );
            }
            Ok(())
        })
        .unwrap();

        assert!(
            (n.duration_secs() - 30.0).abs() < 0.05,
            "实际 {}",
            n.duration_secs()
        );
        let reader = hound::WavReader::open(n.path()).unwrap();
        assert!(
            (reader.duration() as u64).abs_diff(16_000u64 * 30) <= 2,
            "输出应为 30 秒 16k WAV，实际 {} 帧",
            reader.duration()
        );
    }

    #[test]
    fn temporary_file_is_removed_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("f.wav");
        write_wav(&src, 1, 44_100, 0.5, 440.0);

        let path = {
            let n = normalize(&src, dir.path()).unwrap();
            assert!(n.is_temporary());
            n.path().to_path_buf()
        };
        assert!(!path.exists(), "归一化临时文件应在 Drop 后删除");
        assert!(src.exists(), "源文件不应被移动或删除");
    }

    #[test]
    fn unsupported_extension_reports_clearly() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("voice.wma");
        std::fs::write(&src, b"not really wma").unwrap();

        let Err(err) = normalize(&src, dir.path()) else {
            panic!("wma 应明确报错");
        };
        // 装了 ffmpeg 时会尝试抽取（坏文件仍报错）；没装时才报「不支持的格式」
        if crate::audio::ffmpeg::available() {
            assert!(err.contains("ffmpeg"), "应说明是 ffmpeg 抽取失败: {err}");
        } else {
            assert!(err.contains("不支持的音频格式"), "错误应点名格式: {err}");
            assert!(err.contains("wma"), "错误应带上后缀: {err}");
        }
    }

    #[test]
    fn resample_keeps_duration() {
        let input: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.01).sin()).collect();
        let out = resample(&input, 48_000, 16_000).unwrap();
        assert_eq!(out.len(), 16_000);
    }

    #[test]
    fn resample_keeps_duration_for_common_and_arbitrary_rates() {
        for (from, to) in [
            (22_050, 16_000),
            (44_100, 16_000),
            (48_000, 16_000),
            (24_000, 16_000),
            (8_000, 16_000),
        ] {
            let input = vec![0.0f32; from as usize];
            let out = resample(&input, from, to).unwrap();
            assert_eq!(out.len(), to as usize, "{from} → {to} 样本数");
        }
        assert!(resample(&[], 48_000, 16_000).unwrap().is_empty());
        assert!(resample(&[0.0], 0, 16_000).is_err());
        assert!(resample(&[0.0], 16_000, 0).is_err());
    }

    #[test]
    fn resample_suppresses_aliasing_above_target_nyquist() {
        let (from, to) = (48_000u32, 16_000u32);
        // 10 kHz 高于 16 kHz 输出的 8 kHz 奈奎斯特频率；朴素线性抽样会折回 6 kHz。
        let input: Vec<f32> = (0..from as usize)
            .map(|i| 0.5 * (i as f32 * std::f32::consts::TAU * 10_000.0 / from as f32).sin())
            .collect();
        let out = resample(&input, from, to).unwrap();
        assert_eq!(out.len(), 16_000);
        let start = 1_024;
        let end = out.len() - 1_024;
        let rms =
            (out[start..end].iter().map(|s| s * s).sum::<f32>() / (end - start) as f32).sqrt();
        assert!(rms < 0.001, "带外音应被抗混叠滤掉，实际 RMS={rms}");
    }

    #[test]
    fn resample_preserves_in_band_tone_level() {
        let (from, to) = (48_000u32, 16_000u32);
        let input: Vec<f32> = (0..from as usize)
            .map(|i| 0.5 * (i as f32 * std::f32::consts::TAU * 1_000.0 / from as f32).sin())
            .collect();
        let out = resample(&input, from, to).unwrap();
        let start = 1_024;
        let end = out.len() - 1_024;
        let rms =
            (out[start..end].iter().map(|s| s * s).sum::<f32>() / (end - start) as f32).sqrt();
        let expected = 0.5 / std::f32::consts::SQRT_2;
        assert!(
            (rms - expected).abs() < 0.005,
            "通带 1 kHz 幅度应保持：期望 {expected}，实际 {rms}"
        );
    }

    #[test]
    fn video_is_normalized_to_wav_with_ffmpeg() {
        if !crate::audio::ffmpeg::available() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let (ffmpeg, _) = crate::audio::ffmpeg::tools().unwrap();
        let src = dir.path().join("clip.mp4");
        let mut cmd = std::process::Command::new(&ffmpeg);
        crate::proc::silent(&mut cmd);
        let ok = cmd
            .args([
                "-hide_banner",
                "-nostdin",
                "-y",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:d=1",
                "-shortest",
                "-c:v",
                "mpeg4",
                "-c:a",
                "aac",
            ])
            .arg(&src)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            return;
        }
        let n = normalize(&src, dir.path()).unwrap();
        assert!(n.is_temporary(), "视频抽出的 wav 是临时文件");
        assert!(n.duration_secs() > 0.5, "时长应被正确读出");
        let reader = hound::WavReader::open(n.path()).unwrap();
        assert_eq!(reader.spec().sample_rate, TARGET_SAMPLE_RATE);
        assert_eq!(reader.spec().channels, 1);
    }

    #[test]
    fn resample_is_identity_at_same_rate() {
        let input = vec![0.1f32, -0.2, 0.3];
        assert_eq!(resample(&input, 16_000, 16_000).unwrap(), input);
    }

    #[test]
    fn range_read_extracts_exact_window() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("a.wav");
        write_wav(&src, 1, 16_000, 1.0, 440.0);

        // 第 0.25s - 0.5s：8000 帧
        let (mono, rate) = read_wav_mono_range(&src, 4_000, 8_000).unwrap();
        assert_eq!(rate, 16_000);
        assert_eq!(mono.len(), 4_000, "0.25s-0.5s 应为 4000 帧");
    }

    #[test]
    fn range_read_seeks_instead_of_reading_whole_file() {
        struct CountingReader<R> {
            inner: R,
            bytes: Arc<std::sync::atomic::AtomicUsize>,
        }
        impl<R: std::io::Read> std::io::Read for CountingReader<R> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = self.inner.read(buf)?;
                self.bytes
                    .fetch_add(n, std::sync::atomic::Ordering::Relaxed);
                Ok(n)
            }
        }
        impl<R: std::io::Seek> std::io::Seek for CountingReader<R> {
            fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
                self.inner.seek(pos)
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("long.wav");
        // 5 秒 48kHz 立体声 16bit ≈ 960 KB；只取中间 1600 帧（6.4 KB）
        write_wav(&src, 2, 48_000, 5.0, 440.0);
        let bytes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counting = CountingReader {
            inner: std::fs::File::open(&src).unwrap(),
            bytes: bytes.clone(),
        };
        let reader = hound::WavReader::new(std::io::BufReader::new(counting)).unwrap();
        let (mono, rate) = read_wav_mono_range_from(reader, 16_000, 17_600).unwrap();
        assert_eq!(rate, 48_000);
        assert_eq!(mono.len(), 1_600, "seek 后应精确读到目标帧区间");
        let read = bytes.load(std::sync::atomic::Ordering::Relaxed);
        assert!(
            read < 128 * 1024,
            "应 seek 到目标位置而不是扫描整个文件，实际读取 {read} 字节"
        );
    }

    #[test]
    fn range_read_clamps_bounds_and_handles_empty_window() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.wav");
        write_wav(&src, 2, 48_000, 0.5, 440.0);

        // 0.5 秒共 24000 帧；取 16000..16100 是合法窗口，多声道仍按帧计数。
        let (typical, _) = read_wav_mono_range(&src, 16_000, 16_100).unwrap();
        assert_eq!(
            typical.len(),
            100,
            "48k 立体声应精确读 100 帧（200 个声道采样）"
        );
        assert!(typical.iter().any(|s| s.abs() > 0.01));
        assert!(read_wav_mono_range(&src, 10, 10).unwrap().0.is_empty());
        assert!(
            read_wav_mono_range(&src, u64::MAX, u64::MAX)
                .unwrap()
                .0
                .is_empty()
        );
        let (clamped, _) = read_wav_mono_range(&src, 23_990, u64::MAX).unwrap();
        assert_eq!(clamped.len(), 10, "end 应夹到帧总数");
    }
}
