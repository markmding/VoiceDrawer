//! VoiceDrawer · 声屉 —— 电平与峰值计算
//!
//! 用于波形绘制与静音检测。计算在采集回调内完成，必须足够轻量（不能有
//! 堆分配抖动），因此峰值包络按固定大小分桶。

/// 电平计算器
pub struct LevelMeter {
    /// 每桶的采样数
    bucket_size: usize,
    /// 当前桶的累加值
    sum_sq: f64,
    /// 当前桶的计数
    count: usize,
    /// 当前桶的峰值
    bucket_peak: f32,
}

impl LevelMeter {
    /// 创建电平计算器，`bucket_size` 为每个峰值点覆盖的采样数
    pub fn new(bucket_size: usize) -> Self {
        Self {
            bucket_size: bucket_size.max(1),
            sum_sq: 0.0,
            count: 0,
            bucket_peak: 0.0,
        }
    }

    /// 送入一批样本，返回该批的 RMS 电平与（可能非空的）峰值包络。
    ///
    /// `peaks` 长度 = 样本数 / bucket_size（向上取整）。
    pub fn process(&mut self, samples: &[f32]) -> (f32, Vec<f32>) {
        let mut peaks = Vec::new();
        // 最近一个完整桶的 RMS：满桶后 count 归零，但仍要返回有效电平
        let mut last_rms = 0.0f32;

        for &s in samples {
            let a = s.abs();
            if a > self.bucket_peak {
                self.bucket_peak = a;
            }
            self.sum_sq += (s as f64) * (s as f64);
            self.count += 1;

            if self.count >= self.bucket_size {
                last_rms = (self.sum_sq / self.count as f64).sqrt() as f32;
                peaks.push(self.bucket_peak.min(1.0));
                self.sum_sq = 0.0;
                self.count = 0;
                self.bucket_peak = 0.0;
            }
        }

        // 未满一桶的部分用当前累积值；已满桶则用最后一个完整桶的值
        let rms = if self.count > 0 {
            (self.sum_sq / self.count as f64).sqrt() as f32
        } else {
            last_rms
        };

        (rms, peaks)
    }

    /// 冲刷剩余的桶（停止录音时调用）
    pub fn flush(&mut self) -> Vec<f32> {
        if self.count == 0 {
            return Vec::new();
        }
        let peak = self.bucket_peak.min(1.0);
        self.sum_sq = 0.0;
        self.count = 0;
        self.bucket_peak = 0.0;
        vec![peak]
    }
}

/// 把多声道交织样本降为单声道（取平均）。
pub fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    if channels <= 1 {
        return samples.to_vec();
    }
    let ch = channels as usize;
    samples
        .chunks_exact(ch)
        .map(|frame| frame.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// i16 采样转 f32（归一化到 -1.0 - 1.0）
pub fn i16_to_f32(samples: &[i16]) -> Vec<f32> {
    samples.iter().map(|&s| s as f32 / 32768.0).collect()
}

/// u16 采样转 f32（归一化到 -1.0 - 1.0）
pub fn u16_to_f32(samples: &[u16]) -> Vec<f32> {
    samples
        .iter()
        .map(|&s| (s as f32 - 32768.0) / 32768.0)
        .collect()
}

/// i8 采样转 f32（归一化到 -1.0 - 1.0）
pub fn i8_to_f32(samples: &[i8]) -> Vec<f32> {
    samples.iter().map(|&s| s as f32 / 128.0).collect()
}

/// f32 采样转 i16（带饱和裁剪）
pub fn f32_to_i16(samples: &[f32]) -> Vec<i16> {
    samples
        .iter()
        .map(|&s| {
            let v = (s * 32767.0).round();
            v.clamp(-32768.0, 32767.0) as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rms_of_silence_is_zero() {
        let mut m = LevelMeter::new(100);
        let (rms, peaks) = m.process(&vec![0.0; 100]);
        assert_eq!(rms, 0.0);
        assert_eq!(peaks.len(), 1);
        assert_eq!(peaks[0], 0.0);
    }

    #[test]
    fn rms_of_full_scale() {
        let mut m = LevelMeter::new(100);
        let (rms, _) = m.process(&vec![1.0; 100]);
        assert!((rms - 1.0).abs() < 0.001);
    }

    #[test]
    fn rms_of_half_scale() {
        let mut m = LevelMeter::new(100);
        let (rms, _) = m.process(&vec![0.5; 100]);
        assert!((rms - 0.5).abs() < 0.001);
    }

    #[test]
    fn peaks_track_maximum() {
        let mut m = LevelMeter::new(4);
        // 第一个桶：[0.1, 0.9, 0.2, 0.3] → 峰值 0.9
        // 第二个桶：[0.05, 0.05, 0.05, 0.05] → 峰值 0.05
        let mut input = vec![0.1, 0.9, 0.2, 0.3];
        input.extend(vec![0.05; 4]);
        let (_, peaks) = m.process(&input);
        assert_eq!(peaks.len(), 2);
        assert!((peaks[0] - 0.9).abs() < 0.001);
        assert!((peaks[1] - 0.05).abs() < 0.001);
    }

    #[test]
    fn mono_downmix_averages_channels() {
        // 立体声：左 1.0 右 -1.0 → 单声道 0.0
        let out = to_mono(&[1.0, -1.0, 0.5, 0.5], 2);
        assert_eq!(out.len(), 2);
        assert!(out[0].abs() < 0.0001);
        assert!((out[1] - 0.5).abs() < 0.0001);
    }

    #[test]
    fn mono_passthrough_for_single_channel() {
        let out = to_mono(&[0.1, 0.2], 1);
        assert_eq!(out, vec![0.1, 0.2]);
    }

    #[test]
    fn i16_roundtrip() {
        let original: Vec<f32> = vec![0.0, 0.5, -0.5, 1.0, -1.0];
        let as_i16 = f32_to_i16(&original);
        let back = i16_to_f32(&as_i16);
        for (a, b) in original.iter().zip(back.iter()) {
            assert!((a - b).abs() < 0.001, "{a} vs {b}");
        }
    }

    #[test]
    fn i16_saturation() {
        let out = f32_to_i16(&[2.0, -2.0]);
        assert_eq!(out[0], 32767);
        assert_eq!(out[1], -32768);
    }
}
