//! VoiceDrawer · 声屉 —— 说话人分离（Diarization）
//!
//! PRD §2.8.1：作为**独立插件能力**，可作用于本地转写与远端转写的结果。
//!
//! # 技术选型
//!
//! 用 sherpa-onnx 的离线说话人分离（pyannote 分段 + 3D-Speaker 嵌入 +
//! fast clustering），已有完整 Rust API，无需 Python 运行时。
//!
//! 远端 diarization（如 OpenAI 的 `gpt-4o-transcribe-diarize`）已废弃且
//! 2027-02-26 关停，不作为主路径。
//!
//! # 模型
//!
//! 需要两个文件（放在模型目录下的 `diarization/` 里）：
//! - `segmentation.onnx` —— pyannote 分割模型
//! - `embedding.onnx` —— 3D-Speaker 说话人嵌入模型
//! - （聚类用 fast clustering，无需额外模型）
//!
//! 「模型目录」按 exe 同级 → 仓库根（debug）→ 用户数据目录的顺序查找，
//! 见 [`crate::paths::find_model_dir`]。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sherpa_onnx::{
    FastClusteringConfig, OfflineSpeakerDiarization, OfflineSpeakerDiarizationConfig,
    OfflineSpeakerSegmentationModelConfig, OfflineSpeakerSegmentationPyannoteModelConfig,
    SpeakerEmbeddingExtractorConfig,
};

/// 说话人分离模型在模型根目录下的子目录名
///
/// 根目录本身按优先级查找（exe 同级 → 仓库根 → 数据目录），
/// 见 [`crate::paths::find_model_dir`]。
pub const DIARIZATION_MODEL_SUBDIR: &str = "diarization";

/// 一个说话人区间
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeakerSegment {
    /// 起始毫秒
    pub start_ms: i64,
    /// 结束毫秒
    pub end_ms: i64,
    /// 说话人标识（S1、S2…）
    pub speaker: String,
}

/// 分离结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiarizationResult {
    pub segments: Vec<SpeakerSegment>,
    /// 说话人数量
    pub num_speakers: usize,
}

/// 分离器
pub struct Diarizer {
    engine: OfflineSpeakerDiarization,
    sample_rate: i32,
}

impl Diarizer {
    /// 从模型目录创建分离器。
    pub fn from_dir(dir: &Path) -> Result<Arc<Self>, String> {
        // 分割模型：文件名含 "segmentation"（官方名如
        // sherpa-onnx-pyannote-segmentation-3-0-model.onnx）
        let segmentation = find_model(dir, &["segmentation", "pyannote"])
            .ok_or_else(|| format!("模型目录缺少分割模型: {}", dir.display()))?;
        // 嵌入模型：官方文件名形如
        // 3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx
        // —— 不含 "embedding" 字样，需多候选匹配
        let embedding = find_model(dir, &["embedding", "3dspeaker", "eres2net", "speaker"])
            .ok_or_else(|| format!("模型目录缺少嵌入模型: {}", dir.display()))?;

        let config = OfflineSpeakerDiarizationConfig {
            segmentation: OfflineSpeakerSegmentationModelConfig {
                pyannote: OfflineSpeakerSegmentationPyannoteModelConfig {
                    model: Some(segmentation.to_string_lossy().to_string()),
                    window_shift_ratio: 0.1,
                },
                ..Default::default()
            },
            embedding: SpeakerEmbeddingExtractorConfig {
                model: Some(embedding.to_string_lossy().to_string()),
                // 默认只有 1 线程，嵌入提取是分离流程的主要开销 —— 用满 CPU 核数。
                num_threads: std::thread::available_parallelism()
                    .map(|n| n.get() as i32)
                    .unwrap_or(4),
                ..Default::default()
            },
            clustering: FastClusteringConfig {
                num_clusters: 4,
                ..Default::default()
            },
            ..Default::default()
        };

        let engine = OfflineSpeakerDiarization::create(&config)
            .ok_or_else(|| "创建说话人分离引擎失败（模型可能不匹配）".to_string())?;

        let sample_rate = engine.sample_rate();
        Ok(Arc::new(Self {
            engine,
            sample_rate,
        }))
    }

    /// 分离一段音频。
    ///
    /// `samples` 必须是 16kHz mono f32。
    pub fn process(&self, samples: &[f32]) -> Result<DiarizationResult, String> {
        if samples.is_empty() {
            return Ok(DiarizationResult {
                segments: Vec::new(),
                num_speakers: 0,
            });
        }

        let result = self
            .engine
            .process(samples)
            .ok_or_else(|| "说话人分离执行失败".to_string())?;

        let mut segments: Vec<SpeakerSegment> = result
            .sort_by_start_time()
            .into_iter()
            .map(|s| SpeakerSegment {
                start_ms: (s.start as f64 * 1000.0).round() as i64,
                end_ms: (s.end as f64 * 1000.0).round() as i64,
                speaker: format!("S{}", s.speaker),
            })
            .collect();

        // 合并同一说话人的相邻区间
        merge_adjacent(&mut segments);

        Ok(DiarizationResult {
            num_speakers: result.num_speakers() as usize,
            segments,
        })
    }

    /// 采样率
    pub fn sample_rate(&self) -> i32 {
        self.sample_rate
    }
}

/// 合并同一说话人的相邻区间
fn merge_adjacent(segments: &mut Vec<SpeakerSegment>) {
    if segments.len() < 2 {
        return;
    }
    let mut merged: Vec<SpeakerSegment> = Vec::with_capacity(segments.len());
    for seg in segments.drain(..) {
        match merged.last_mut() {
            Some(last) if last.speaker == seg.speaker && seg.start_ms <= last.end_ms + 200 => {
                last.end_ms = last.end_ms.max(seg.end_ms);
            }
            _ => merged.push(seg),
        }
    }
    *segments = merged;
}

/// 把分离结果应用到 ASR 段落上。
///
/// 按时间重叠度给每个段落分配说话人；重叠不足的段落留空。
pub fn assign_speakers(segments: &mut [crate::types::AsrSegment], diarization: &DiarizationResult) {
    for seg in segments.iter_mut() {
        seg.speaker = None;

        let mut best: Option<(f64, String)> = None;
        for d in &diarization.segments {
            // 计算重叠毫秒
            let overlap = seg.end_ms.min(d.end_ms) - seg.start_ms.max(d.start_ms);
            if overlap <= 0 {
                continue;
            }
            // 用重叠比例（相对段落长度）作为权重
            let seg_len = (seg.end_ms - seg.start_ms).max(1);
            let ratio = overlap as f64 / seg_len as f64;
            if ratio <= 0.0 {
                continue;
            }
            match &best {
                Some((r, _)) if *r >= ratio => {}
                _ => best = Some((ratio, d.speaker.clone())),
            }
        }

        if let Some((ratio, speaker)) = best {
            // 重叠不足 30% 不标注（可能是串音或噪声）
            if ratio >= 0.3 {
                seg.speaker = Some(speaker);
            }
        }
    }
}

/// 在模型目录里找模型文件。
///
/// 匹配规则：`.onnx` 文件且文件名**包含**任一候选关键字。
/// 不要求以关键字开头——官方文件名形如
/// `sherpa-onnx-pyannote-segmentation-3-0-model.onnx`，关键字在中间。
///
/// 优先选非 int8 版本（精度更高），其次按文件名排序保证确定性。
fn find_model(dir: &Path, keywords: &[&str]) -> Option<PathBuf> {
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
                        lower.ends_with(".onnx") && keywords.iter().any(|k| lower.contains(k))
                    })
                    .unwrap_or(false)
        })
        .map(|p| {
            // int8 是量化版，排序时靠后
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

/// 分离器状态（供设置页显示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiarizationStatus {
    /// 实际生效的模型目录（未找到时为空串）
    pub model_dir: String,
    /// 模型是否就位
    pub model_present: bool,
    /// 依次搜索过的绝对路径（缺失时前端原样列出）
    pub searched_paths: Vec<String>,
    /// 分割模型是否存在
    pub has_segmentation: bool,
    /// 嵌入模型是否存在
    pub has_embedding: bool,
}

impl DiarizationStatus {
    /// 是否可用
    pub fn is_ready(&self) -> bool {
        self.has_segmentation && self.has_embedding
    }
}

/// 查找说话人分离模型目录（exe 同级 → 仓库根 → 用户数据目录）
pub fn lookup_model_dir() -> crate::paths::ModelDirLookup {
    crate::paths::find_model_dir(DIARIZATION_MODEL_SUBDIR)
}

/// 探测分离器状态
pub fn probe_status() -> DiarizationStatus {
    let lookup = lookup_model_dir();
    let dir = lookup.resolved.clone().unwrap_or_default();
    DiarizationStatus {
        model_present: lookup.resolved.is_some(),
        has_segmentation: find_model(&dir, &["segmentation", "pyannote"]).is_some(),
        has_embedding: find_model(&dir, &["embedding", "3dspeaker", "eres2net", "speaker"])
            .is_some(),
        model_dir: dir.display().to_string(),
        searched_paths: lookup
            .searched
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::AsrSegment;

    fn seg(start: i64, end: i64, text: &str) -> AsrSegment {
        AsrSegment {
            start_ms: start,
            end_ms: end,
            text: text.into(),
            speaker: None,
        }
    }

    #[test]
    fn merges_adjacent_same_speaker() {
        let mut segs = vec![
            SpeakerSegment {
                start_ms: 0,
                end_ms: 1000,
                speaker: "S1".into(),
            },
            SpeakerSegment {
                start_ms: 1000,
                end_ms: 2000,
                speaker: "S1".into(),
            },
            SpeakerSegment {
                start_ms: 2000,
                end_ms: 3000,
                speaker: "S2".into(),
            },
        ];
        merge_adjacent(&mut segs);
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].end_ms, 2000);
        assert_eq!(segs[1].speaker, "S2");
    }

    #[test]
    fn assigns_speaker_by_overlap() {
        let mut segs = vec![seg(0, 1000, "甲说的"), seg(1000, 2000, "乙说的")];
        let diar = DiarizationResult {
            segments: vec![
                SpeakerSegment {
                    start_ms: 0,
                    end_ms: 1200,
                    speaker: "S1".into(),
                },
                SpeakerSegment {
                    start_ms: 900,
                    end_ms: 2000,
                    speaker: "S2".into(),
                },
            ],
            num_speakers: 2,
        };
        assign_speakers(&mut segs, &diar);
        assert_eq!(segs[0].speaker.as_deref(), Some("S1"));
        assert_eq!(segs[1].speaker.as_deref(), Some("S2"));
    }

    #[test]
    fn no_speaker_when_overlap_too_small() {
        let mut segs = vec![seg(0, 1000, "重叠很少")];
        let diar = DiarizationResult {
            segments: vec![SpeakerSegment {
                start_ms: 900,
                end_ms: 2000,
                speaker: "S1".into(),
            }],
            num_speakers: 1,
        };
        assign_speakers(&mut segs, &diar);
        assert_eq!(segs[0].speaker, None);
    }

    #[test]
    fn missing_model_dir_returns_error() {
        assert!(Diarizer::from_dir(Path::new("/nonexistent/diar")).is_err());
    }
}
