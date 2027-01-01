//! VoiceDrawer · 声屉 —— 音频波形提取
//!
//! 用于录音详情页的波形总览（PRD §3.3）。按固定桶数聚合峰值包络，供前端绘制。
//!
//! - `.wav` → hound 流式读取，长录音也不会整段进内存
//! - `.mp3 / .m4a / .mp4 / .aac / .flac / .ogg` → 复用 ASR 前处理里的 symphonia 解码
//! - 其它格式 → 明确报错，不画一条假波形

use std::path::Path;

/// 波形数据
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Waveform {
    /// 每个桶的峰值（0.0 - 1.0）
    pub peaks: Vec<f32>,
    /// 总时长（秒）
    pub duration_secs: f64,
    /// 采样率
    pub sample_rate: u32,
    /// 桶数
    pub bucket_count: usize,
}

/// 从受支持的音频文件提取波形峰值。
///
/// `buckets` 为期望的桶数；实际返回的桶数可能略少（取决于文件长度）。
pub fn extract_waveform(path: &Path, buckets: usize) -> Result<Waveform, String> {
    let buckets = buckets.max(1);
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "wav" {
        return extract_wav_streaming(path, buckets);
    }

    if !matches!(ext.as_str(), "mp3" | "m4a" | "mp4" | "aac" | "flac" | "ogg") {
        return Err(format!(
            "不支持的音频格式「.{ext}」，无法绘制波形（支持 wav/mp3/m4a/aac/flac/ogg）"
        ));
    }

    let (mono, rate) = crate::audio::decode::decode_compressed(path, &ext)?;
    let rate = rate.max(1);
    if mono.is_empty() {
        return Err("音频解码后没有任何采样数据（文件可能损坏或只有元数据）".to_string());
    }
    let peaks = peaks_from_mono(&mono, buckets);
    Ok(Waveform {
        bucket_count: peaks.len(),
        peaks,
        duration_secs: mono.len() as f64 / rate as f64,
        sample_rate: rate,
    })
}

/// WAV 流式提取：边读边聚合，不把整段采样留在内存。
fn extract_wav_streaming(path: &Path, buckets: usize) -> Result<Waveform, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("打开音频文件失败: {e}"))?;
    let spec = reader.spec();
    let sample_rate = spec.sample_rate;
    let channels = spec.channels.max(1) as usize;

    // 总帧数与时长
    let total_frames = reader.duration() as usize;
    let duration_secs = total_frames as f64 / sample_rate.max(1) as f64;

    // 每桶覆盖多少帧
    let frames_per_bucket = (total_frames / buckets).max(1);

    // 预分配峰值数组
    let mut peaks: Vec<f32> = Vec::with_capacity(buckets);
    let mut bucket_peak = 0.0f32;
    let mut frame_in_bucket = 0usize;

    for (frame_index, sample) in reader.samples::<i16>().enumerate() {
        let s = sample.map_err(|e| format!("读取音频样本失败: {e}"))? as f32 / 32768.0;

        // 多声道取第一个（录音本身是单声道，这里兜底）
        if frame_index % channels == 0 {
            let a = s.abs();
            if a > bucket_peak {
                bucket_peak = a;
            }
            frame_in_bucket += 1;

            if frame_in_bucket >= frames_per_bucket {
                peaks.push(bucket_peak.min(1.0));
                bucket_peak = 0.0;
                frame_in_bucket = 0;
            }
        }
    }

    // 收尾
    if frame_in_bucket > 0 {
        peaks.push(bucket_peak.min(1.0));
    }

    Ok(Waveform {
        bucket_count: peaks.len(),
        peaks,
        duration_secs,
        sample_rate,
    })
}

/// 把单声道采样按桶聚合为峰值。
fn peaks_from_mono(samples: &[f32], buckets: usize) -> Vec<f32> {
    let frames_per_bucket = (samples.len() / buckets).max(1);
    let mut peaks = Vec::with_capacity(buckets);
    for chunk in samples.chunks(frames_per_bucket) {
        let peak = chunk.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        peaks.push(peak.min(1.0));
    }
    peaks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_wav(path: &std::path::Path, secs: f64, amp: f32) {
        let rate = 16_000u32;
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        let n = (rate as f64 * secs) as u32;
        for i in 0..n {
            // 前半段响，后半段轻
            let v = if i < n / 2 { amp } else { amp / 4.0 };
            w.write_sample((v * 32767.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn extracts_expected_buckets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        make_wav(&path, 1.0, 0.8);

        let wf = extract_waveform(&path, 10).unwrap();
        assert_eq!(wf.sample_rate, 16_000);
        assert!((wf.duration_secs - 1.0).abs() < 0.01);
        assert!(
            wf.peaks.len() >= 10,
            "桶数应约等于请求值，实际 {}",
            wf.peaks.len()
        );
        // 前半段峰值接近 0.8
        assert!(
            wf.peaks[0] > 0.7,
            "首个桶峰值应接近 0.8，实际 {}",
            wf.peaks[0]
        );
        // 后半段约为其 1/4
        assert!(
            wf.peaks[wf.peaks.len() - 1] < wf.peaks[0] * 0.5,
            "后半段应更轻"
        );
    }

    #[test]
    fn handles_short_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        make_wav(&path, 0.05, 0.5);
        let wf = extract_waveform(&path, 100).unwrap();
        assert!(!wf.peaks.is_empty());
        assert!(wf.peaks.len() <= 100);
    }

    #[test]
    fn missing_file_returns_error() {
        assert!(extract_waveform(std::path::Path::new("/nonexistent/x.wav"), 10).is_err());
    }

    #[test]
    fn peaks_from_mono_aggregates_peak_per_bucket() {
        let samples = [0.1, -0.4, 0.2, 0.9, 0.05, -0.3, 0.2, 0.1];
        let peaks = peaks_from_mono(&samples, 2);
        assert_eq!(peaks.len(), 2);
        // 每桶取绝对值最大：第一桶含 0.9，第二桶含 0.3
        assert!((peaks[0] - 0.9).abs() < 1e-6);
        assert!((peaks[1] - 0.3).abs() < 1e-6);
    }
}
