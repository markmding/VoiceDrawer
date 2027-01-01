//! VoiceDrawer · 声屉 —— 音频分片
//!
//! # 为什么要字节预算而非固定时长
//!
//! 远端 ASR 接口有 **25 MiB** 硬限（OpenAI 兼容：`/v1/audio/transcriptions`）。
//! 16kHz/16bit/mono 的 WAV 约 32 KB/s：
//!
//! - 固定 10 分钟 = 19.2 MB —— 已在限内，但只剩 ~19% 余量
//! - 加上 prompt 字段或服务商更严的限制就会顶破
//!
//! 因此分片长度由**字节预算反推**，而不是固定时长。
//!
//! # 重叠与去重
//!
//! 相邻分片重叠 6 秒（V1.0 的 2 秒既不足以防断句，又会导致边界重复）。
//! 合并时按**时间轴裁剪**去掉重叠区的重复内容：
//!
//! 1. 优先用词级时间戳对齐（精确）
//! 2. 无词级时间戳时退化为文本前后缀最长公共子串裁剪

use std::path::{Path, PathBuf};

use crate::types::AsrSegment;

/// 分片参数
#[derive(Debug, Clone)]
pub struct ChunkParams {
    /// 单片最大字节数
    pub max_bytes: usize,
    /// 重叠时长（秒）
    pub overlap_secs: u64,
    /// 采样率
    pub sample_rate: u32,
}

impl Default for ChunkParams {
    fn default() -> Self {
        Self {
            max_bytes: 18 * 1024 * 1024,
            overlap_secs: 6,
            sample_rate: 16_000,
        }
    }
}

/// 一个分片
#[derive(Debug, Clone)]
pub struct Chunk {
    /// 分片序号（从 0 开始）
    pub index: usize,
    /// 分片文件路径
    pub path: PathBuf,
    /// 分片在原始音频中的起始秒
    pub start_secs: f64,
    /// 分片时长（秒）
    pub duration_secs: f64,
    /// 该分片包含的段落（带**全局**时间戳）
    pub segments: Vec<AsrSegment>,
}

/// 分片结果
#[derive(Debug, Clone)]
pub struct ChunkPlan {
    pub chunks: Vec<Chunk>,
}

/// 读取 WAV 文件的时长（秒）
///
/// 只读 WAV 头，不解码音频数据。
pub fn wav_duration_secs(path: &Path) -> Result<f64, String> {
    let reader = hound::WavReader::open(path).map_err(|e| format!("打开音频文件失败: {e}"))?;
    let spec = reader.spec();
    let frames = reader.duration() as f64;
    let rate = spec.sample_rate.max(1) as f64;
    Ok(frames / rate)
}

/// 读取 WAV 的采样率
pub fn wav_sample_rate(path: &Path) -> Result<u32, String> {
    let reader = hound::WavReader::open(path).map_err(|e| format!("打开音频文件失败: {e}"))?;
    Ok(reader.spec().sample_rate)
}

/// 估算 WAV 文件的时长（按字节大小推算，不读文件头）
///
/// 用于快速判断是否需要分片。
pub fn estimate_wav_secs(path: &Path, sample_rate: u32) -> f64 {
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    // WAV 头约 44 字节；16bit 单声道 = 2 字节/采样
    let bytes_per_sec = sample_rate.max(1) as u64 * 2;
    size.saturating_sub(44) as f64 / bytes_per_sec as f64
}

/// 按字节预算切分音频。
///
/// 切分基于**段落时间戳**，保证不腰斩句子；没有段落时按估算时长均分。
///
/// 返回的分片文件写到 `out_dir`，命名为 `chunk_{index:04}.wav`。
pub fn split_audio(
    wav_path: &Path,
    out_dir: &Path,
    params: &ChunkParams,
    segments: &[AsrSegment],
) -> Result<ChunkPlan, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建分片目录失败: {e}"))?;

    let total_secs = wav_duration_secs(wav_path)?;
    let bytes_per_sec = params.sample_rate.max(1) as u64 * 2;

    // 预算换算成秒
    let max_secs = (params.max_bytes.saturating_sub(44) as u64 / bytes_per_sec) as f64;
    if max_secs <= 0.0 {
        return Err("分片字节预算过小，无法切分".into());
    }

    // 决定切点
    let cut_points: Vec<f64> =
        compute_cut_points(total_secs, max_secs, params.overlap_secs, segments);

    if cut_points.len() <= 1 {
        // 不需要分片
        return Ok(ChunkPlan { chunks: Vec::new() });
    }

    let mut chunks = Vec::new();
    for i in 0..cut_points.len() - 1 {
        let start = cut_points[i];
        let end = cut_points[i + 1];
        if end - start < 0.2 {
            continue;
        }
        let path = out_dir.join(format!("chunk_{:04}.wav", chunks.len()));
        let frames = extract_wav_range(wav_path, &path, start, end, params.sample_rate)?;
        if frames == 0 {
            // 空分片（切点重合或区间越界）必须跳过：交给 ASR 只会得到
            // 「failed to read audio data / 退出码 11」，把真实原因藏起来。
            let _ = std::fs::remove_file(&path);
            continue;
        }

        let segs: Vec<AsrSegment> = segments
            .iter()
            .filter(|s| {
                let s_start = s.start_ms as f64 / 1000.0;
                let s_end = s.end_ms as f64 / 1000.0;
                // 与分片有重叠
                s_end > start && s_start < end
            })
            .map(|s| {
                let mut c = s.clone();
                // 转换为**全局**时间戳（减去分片起点）
                c.start_ms = (s.start_ms as f64 - start * 1000.0).round() as i64;
                c.end_ms = (s.end_ms as f64 - start * 1000.0).round() as i64;
                c
            })
            .collect();

        chunks.push(Chunk {
            index: chunks.len(),
            path,
            start_secs: start,
            duration_secs: end - start,
            segments: segs,
        });
    }

    Ok(ChunkPlan { chunks })
}

/// 计算切点（秒）。
///
/// 切点尽量落在段落边界，避免腰斩句子。没有段落信息时按等间隔切。
fn compute_cut_points(
    total_secs: f64,
    max_secs: f64,
    overlap_secs: u64,
    segments: &[AsrSegment],
) -> Vec<f64> {
    let overlap = overlap_secs as f64;
    let mut points = vec![0.0];

    if total_secs <= max_secs {
        points.push(total_secs);
        return points;
    }

    if segments.is_empty() {
        // 无段落信息：按预算均分。
        // 切点从 `step` 开始（`0.0` 已经在 points 里）——曾经从 0 开始推，
        // 多出一个重复的 0.0，于是第一片是 [0, 0] 的空文件，ASR 报「读不出音频」。
        let step = (max_secs - overlap).max(1.0);
        let mut t = step;
        while t + 0.5 < total_secs {
            points.push(t);
            t += step;
        }
        points.push(total_secs);
        points.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        return points;
    }

    // 有段落：找接近目标位置的段落边界
    //
    // 返回的 `points` 是**分片起点**序列（含重叠），相邻两点构成一片。
    // 为了让切点落在段落边界上，边界位置记为 `boundary`，
    // 而下一片的起点 = boundary - overlap（重叠区覆盖边界前的内容）。
    let mut chunk_start = 0.0f64;
    loop {
        let target_end = chunk_start + max_secs;
        if target_end >= total_secs {
            break;
        }

        // 在 [target_end - max_secs/4, target_end + max_secs/4] 范围内找最近的段落结束点
        let window_lo = (target_end - max_secs / 4.0).max(chunk_start + 1.0);
        let window_hi = target_end + max_secs / 4.0;

        let mut best: Option<f64> = None;
        for s in segments {
            let end_s = s.end_ms as f64 / 1000.0;
            if end_s >= window_lo && end_s <= window_hi {
                // 取离 target_end 最近的
                match best {
                    Some(b) if (end_s - target_end).abs() < (b - target_end).abs() => {}
                    _ => best = Some(end_s),
                }
            }
        }

        let boundary = best.unwrap_or(target_end);
        // 下一片起点：边界减去重叠，保证与上一片有重叠区
        let next_start = (boundary - overlap).max(chunk_start + 1.0);
        // 剩余不足 1 秒就并入最后一片，避免产出「一秒碎屑」分片
        if next_start + 1.0 >= total_secs {
            break;
        }
        points.push(next_start);
        chunk_start = next_start;
    }

    points.push(total_secs);
    points.dedup_by(|a, b| (*a - *b).abs() < 0.5);
    points
}

/// 从 WAV 中提取 `[start_secs, end_secs)` 区间写入新文件，返回写入的帧数。
///
/// **必须下混并重采样到 `target_rate`**：曾经的实现直接按源采样率搬运样本、
/// 却把 `target_rate`（16kHz）写进文件头 —— 48kHz 录音于是被标成 16kHz，
/// whisper 按 3 倍速解码，转出来是乱语，还伴随「读不出音频」的假故障。
fn extract_wav_range(
    src: &Path,
    dst: &Path,
    start_secs: f64,
    end_secs: f64,
    target_rate: u32,
) -> Result<usize, String> {
    let rate = wav_sample_rate(src)?;
    let start_frame = (start_secs * rate as f64) as u64;
    let end_frame = (end_secs * rate as f64).ceil() as u64;

    let (mono, src_rate) = crate::audio::decode::read_wav_mono_range(src, start_frame, end_frame)?;
    let pcm = crate::audio::decode::resample(&mono, src_rate, target_rate)?;

    let out_spec = hound::WavSpec {
        channels: 1,
        sample_rate: target_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer =
        hound::WavWriter::create(dst, out_spec).map_err(|e| format!("创建分片文件失败: {e}"))?;
    for s in &pcm {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        writer
            .write_sample(v)
            .map_err(|e| format!("写入分片样本失败: {e}"))?;
    }
    writer
        .finalize()
        .map_err(|e| format!("完成分片文件失败: {e}"))?;
    Ok(pcm.len())
}

/// 合并多个分片的段落，并去掉重叠区的重复内容。
///
/// 分片的段落时间戳已转为**局部**时间戳，这里转回全局并按起点排序，
/// 再按时间重叠 + 文本公共前后缀裁剪。
pub fn merge_segments(chunks: &[Chunk]) -> Vec<AsrSegment> {
    let mut all: Vec<AsrSegment> = Vec::new();

    for c in chunks {
        for s in &c.segments {
            let mut g = s.clone();
            g.start_ms = (s.start_ms as f64 + c.start_secs * 1000.0).round() as i64;
            g.end_ms = (s.end_ms as f64 + c.start_secs * 1000.0).round() as i64;
            all.push(g);
        }
    }

    all.sort_by_key(|s| (s.start_ms, s.end_ms));
    dedup_by_overlap(&mut all);
    all
}

/// `prev` 的结尾与 `next` 的开头最长重合多少个字符（ASCII 忽略大小写）。
///
/// 至少要 2 个非空白字符才算真正重复，避免把单个「的/是/好」当成重复内容误裁。
///
/// 用 KMP 前缀函数在线性时间内求「`next` 前缀 == `prev` 后缀」的最长长度；
/// 旧实现逐字符长度尝试并比较切片，长段落上是 O(n²)。
fn common_text_overlap(prev: &str, next: &str) -> usize {
    let a: Vec<char> = prev.trim_end().chars().collect();
    let b: Vec<char> = next.trim_start().chars().collect();
    let max = a.len().min(b.len());
    if max < 2 {
        return 0;
    }
    let pat = &b[..max];
    let eq = |x: char, y: char| x.eq_ignore_ascii_case(&y);

    // pattern 的前缀函数
    let mut pi = vec![0usize; max];
    for i in 1..max {
        let mut j = pi[i - 1];
        while j > 0 && !eq(pat[i], pat[j]) {
            j = pi[j - 1];
        }
        if eq(pat[i], pat[j]) {
            j += 1;
        }
        pi[i] = j;
    }

    // a 的非空白前缀计数，用于 O(1) 判断命中片段的有效字符数
    let mut nonws = vec![0usize; a.len() + 1];
    for (i, &ch) in a.iter().enumerate() {
        nonws[i + 1] = nonws[i] + usize::from(!ch.is_whitespace());
    }

    // 扫描 a，得到「a 的后缀与 pat 前缀」的最长匹配长度
    let mut q = 0usize;
    for &ch in &a {
        while q > 0 && (q == max || !eq(ch, pat[q])) {
            q = pi[q - 1];
        }
        if q < max && eq(ch, pat[q]) {
            q += 1;
        }
    }
    // 最长匹配可能只含 1 个有效字符（如空白 + 单字），沿 border 回退
    while q >= 2 {
        let matched_nonws = nonws[a.len()] - nonws[a.len() - q];
        if matched_nonws >= 2 {
            return q;
        }
        q = pi[q - 1];
    }
    0
}

/// 按时间轴 + 文本前后缀去掉重叠的重复段落。
///
/// 规则：后一段的起点早于某一段的终点，且该段文本尾部与后一段文本头部
/// 有实际公共部分 → 裁掉前一段被后一段覆盖的尾部（时间戳截到后一段起点）；
/// 时间重叠但文本不重叠（如说话人交叠）→ 两段都原样保留。
///
/// 需要在**整个重叠窗口**内检查历史段落，而不只是 `prev`：若两个重复段之间
/// 夹着一条时间重叠但文本不相关的短段，旧实现会提前把长段落盘，之后再遇到
/// 重复段时漏删。
///
/// 公开供流水线调用（分片转写后合并各片的局部段落）。
pub fn dedup_segments(segments: &mut Vec<AsrSegment>) {
    dedup_by_overlap(segments)
}

/// 按时间轴 + 文本前后缀去掉重叠的重复段落（内部实现）。
fn dedup_by_overlap(segments: &mut Vec<AsrSegment>) {
    if segments.len() < 2 {
        return;
    }

    let mut result: Vec<AsrSegment> = Vec::with_capacity(segments.len());

    // 每个段落最终落盘一次：新段进入时，与所有仍在时间重叠窗口内的历史段
    // 比较（历史段可能已被裁剪或删除）。
    for seg in segments.drain(..) {
        let mut idx = result.len();
        while idx > 0 {
            idx -= 1;
            if result[idx].end_ms <= seg.start_ms {
                continue;
            }
            let common = common_text_overlap(&result[idx].text, &seg.text);
            if common == 0 {
                continue;
            }
            let base = result[idx].text.trim_end();
            let keep = base.chars().count().saturating_sub(common);
            let truncated: String = base
                .chars()
                .take(keep)
                .collect::<String>()
                .trim_end()
                .to_string();
            if truncated.is_empty() {
                // 前一段完全是后一段的前缀：删前段，保留后段（内容与时间以更完整者为准）
                result.remove(idx);
            } else {
                result[idx].text = truncated;
                result[idx].end_ms = seg.start_ms;
            }
        }
        result.push(seg);
    }

    *segments = result;
}

/// 合并分片文本（去重后）
pub fn merge_text(chunks: &[Chunk]) -> String {
    let merged = merge_segments(chunks);
    if merged.is_empty() {
        // 没有段落时退化为按分片顺序拼接
        return chunks
            .iter()
            .filter_map(|c| std::fs::read_to_string(&c.path).ok().map(|_| String::new()))
            .collect::<Vec<_>>()
            .join(" ");
    }
    merged
        .iter()
        .map(|s| s.text.trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(start: i64, end: i64, text: &str) -> AsrSegment {
        AsrSegment {
            start_ms: start,
            end_ms: end,
            text: text.into(),
            speaker: None,
        }
    }

    #[test]
    fn cut_points_single_when_short() {
        let pts = compute_cut_points(60.0, 600.0, 6, &[]);
        assert_eq!(pts, vec![0.0, 60.0]);
    }

    #[test]
    fn cut_points_respect_budget() {
        // 30 分钟音频，10 分钟预算
        let pts = compute_cut_points(1800.0, 600.0, 6, &[]);
        assert!(pts.len() >= 4);
        // 相邻切点的间隔应约等于 预算 - 重叠
        for w in pts.windows(2) {
            assert!(w[1] - w[0] <= 600.0 + 1.0);
        }
    }

    #[test]
    fn cut_points_prefer_segment_boundaries() {
        let segments = vec![
            seg(0, 9_000, "第一句"),
            seg(9_000, 18_000, "第二句"),
            seg(18_000, 27_000, "第三句"),
        ];
        let overlap = 6u64;
        let pts = compute_cut_points(60.0, 20.0, overlap, &segments);
        // 切点 = 段落边界 - 重叠时长。因此每个切点应落在某个段落边界
        // 的「重叠窗口」内（边界 - overlap .. 边界）。
        let boundaries = [9.0, 18.0, 27.0];
        let near_boundary = pts.iter().any(|p| {
            boundaries.iter().any(|b| {
                let delta = (b - p).abs();
                delta <= overlap as f64 + 0.5
            })
        });
        assert!(near_boundary, "切点应靠近段落边界（±重叠时长）: {pts:?}");
    }

    #[test]
    fn merge_keeps_every_segment_of_non_overlapping_chunks_once() {
        let chunks = vec![
            Chunk {
                index: 0,
                path: PathBuf::from("a.wav"),
                start_secs: 0.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 2_000, "第一句"), seg(2_000, 4_000, "第二句")],
            },
            Chunk {
                index: 1,
                path: PathBuf::from("b.wav"),
                start_secs: 10.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 3_000, "第三句")],
            },
            Chunk {
                index: 2,
                path: PathBuf::from("c.wav"),
                start_secs: 20.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 1_000, "第四句")],
            },
        ];
        let merged = merge_segments(&chunks);
        let texts: Vec<&str> = merged.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["第一句", "第二句", "第三句", "第四句"]);
        // 全局时间必须连续正确：不重叠时既不能丢首段，也不能重复最后一段。
        let starts: Vec<i64> = merged.iter().map(|s| s.start_ms).collect();
        assert_eq!(starts, vec![0, 2_000, 10_000, 20_000]);
    }

    #[test]
    fn merge_keeps_both_segments_when_only_two_non_overlapping() {
        let chunks = vec![
            Chunk {
                index: 0,
                path: PathBuf::from("a.wav"),
                start_secs: 0.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 2_000, "前")],
            },
            Chunk {
                index: 1,
                path: PathBuf::from("b.wav"),
                start_secs: 2.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 2_000, "后")],
            },
        ];
        let merged = merge_segments(&chunks);
        let texts: Vec<&str> = merged.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["前", "后"]);
    }

    #[test]
    fn dedup_does_not_trim_when_time_overlaps_but_text_does_not() {
        let mut segments = vec![
            seg(0, 5_000, "我们讨论预算安排"),
            seg(4_000, 8_000, "下午三点开会"),
        ];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["我们讨论预算安排", "下午三点开会"],
            "时间重叠不等于文本重复"
        );
        assert_eq!(segments[0].end_ms, 5_000, "不重复时不得裁剪时间戳");
    }

    #[test]
    fn dedup_trims_common_text_suffix_prefix_once() {
        let mut segments = vec![
            seg(0, 8_000, "今天我们讨论一下预算问题"),
            seg(6_000, 12_000, "预算问题和下周安排"),
        ];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["今天我们讨论一下", "预算问题和下周安排"]);
        assert_eq!(segments[0].end_ms, 6_000);
        assert_eq!(segments[1].start_ms, 6_000);
    }

    #[test]
    fn dedup_text_overlap_is_case_insensitive() {
        let mut segments = vec![
            seg(0, 8_000, "We will discuss the Budget"),
            seg(6_000, 12_000, "the budget and next week"),
        ];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["We will discuss", "the budget and next week"]);
    }

    #[test]
    fn dedup_ignores_single_character_accidental_overlap() {
        let mut segments = vec![seg(0, 5_000, "他说的对"), seg(4_000, 8_000, "对，我们继续")];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["他说的对", "对，我们继续"]);
        assert_eq!(segments[0].end_ms, 5_000);
    }

    #[test]
    fn merge_removes_overlap_duplicates() {
        let chunks = vec![
            Chunk {
                index: 0,
                path: PathBuf::from("a.wav"),
                start_secs: 0.0,
                duration_secs: 10.0,
                segments: vec![seg(0, 5_000, "前半句"), seg(5_000, 10_000, "重叠部分")],
            },
            Chunk {
                index: 1,
                path: PathBuf::from("b.wav"),
                start_secs: 8.0, // 与上一片重叠 2 秒
                duration_secs: 10.0,
                segments: vec![seg(0, 2_000, "重叠部分"), seg(2_000, 8_000, "后半句")],
            },
        ];
        let merged = merge_segments(&chunks);
        let text: String = merged
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("|");
        // 「重叠部分」应只出现一次，且前半句/后半句都不能丢
        assert_eq!(
            text.matches("重叠部分").count(),
            1,
            "重叠内容应去重: {text}"
        );
        assert_eq!(
            text, "前半句|重叠部分|后半句",
            "应保留后一段完整句子并去掉重复"
        );
    }

    #[test]
    fn dedup_checks_all_overlapping_predecessors_not_only_prev() {
        // 长段 P 之后夹着一条时间重叠但文本无关的短段 Q（如旁人插话），
        // 再遇到分片重叠产生的重复段 S。旧实现只比较 prev=Q，P 中的尾部重复漏删。
        let mut segments = vec![
            seg(0, 10_000, "开场内容 重叠内容"),
            seg(4_000, 5_000, "旁支插话"),
            seg(8_000, 12_000, "重叠内容 后续正文"),
        ];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["开场内容", "旁支插话", "重叠内容 后续正文"]);
        assert_eq!(segments[0].end_ms, 8_000);
        assert_eq!(segments[1].text, "旁支插话");
    }

    #[test]
    fn dedup_removes_fully_duplicated_predecessor_in_window() {
        let mut segments = vec![
            seg(0, 6_000, "前文"),
            seg(5_000, 9_000, "完全重叠"),
            seg(7_000, 11_000, "完全重叠"),
        ];
        dedup_segments(&mut segments);
        let texts: Vec<&str> = segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["前文", "完全重叠"]);
    }

    #[test]
    fn common_text_overlap_matches_old_semantics() {
        assert_eq!(
            common_text_overlap("今天我们讨论预算", "预算问题和下周安排"),
            2
        );
        assert_eq!(
            common_text_overlap("We discuss Budget", "budget and more"),
            6
        );
        assert_eq!(common_text_overlap("他说的对", "对，继续"), 0);
        assert_eq!(common_text_overlap("  a b c", "c d e"), 0);
        assert_eq!(common_text_overlap("hello world", "world peace"), 5);
    }

    #[test]
    fn merge_converts_to_global_timestamps() {
        let chunks = vec![Chunk {
            index: 0,
            path: PathBuf::from("a.wav"),
            start_secs: 100.0,
            duration_secs: 10.0,
            segments: vec![seg(0, 2_000, "局部")],
        }];
        let merged = merge_segments(&chunks);
        assert_eq!(merged[0].start_ms, 100_000);
        assert_eq!(merged[0].end_ms, 102_000);
    }

    /// 48kHz 源文件必须切成 16kHz 分片，且没有空分片。
    ///
    /// 旧实现把 48k 样本直接塞进 16k 头：whisper 按 3 倍速解码 → 乱语；
    /// 切点还多推了一个 0.0，第一片是 0 帧的空文件 → 「读不出音频」退出码 11。
    #[test]
    fn split_resamples_to_target_rate_and_skips_empty() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("48k.wav");

        // 30 秒 @48kHz 单声道 → 约 2.88MB @16k
        {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: 48_000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let mut w = hound::WavWriter::create(&src, spec).unwrap();
            for _ in 0..48_000 * 30 {
                w.write_sample(1000i16).unwrap();
            }
            w.finalize().unwrap();
        }

        // 预算 1MiB → 16k 下每片约 32 秒，30 秒刚好一片；
        // 用 256KiB 强制切出多片，验证切点与采样率
        let params = ChunkParams {
            max_bytes: 256 * 1024,
            overlap_secs: 2,
            sample_rate: 16_000,
        };
        let out = dir.path().join("chunks");
        let plan = split_audio(&src, &out, &params, &[]).unwrap();
        assert!(
            plan.chunks.len() >= 2,
            "应切出多片，实际 {}",
            plan.chunks.len()
        );

        for (i, c) in plan.chunks.iter().enumerate() {
            assert_eq!(c.index, i, "分片序号应连续");
            assert!(
                c.duration_secs > 0.5,
                "分片 {} 过短：{}",
                i,
                c.duration_secs
            );
            let reader = hound::WavReader::open(&c.path).unwrap();
            let spec = reader.spec();
            assert_eq!(spec.sample_rate, 16_000, "分片 {i} 采样率应为 16kHz");
            assert_eq!(spec.channels, 1);
            let frames = reader.duration() as f64 / 16_000.0;
            assert!(frames > 0.5, "分片 {i} 是空的（{frames}s）");
            // 文件头声明的时长必须与实际数据一致（±0.2s）
            assert!(
                (frames - c.duration_secs).abs() < 0.2,
                "分片 {i} 时长对不上：头 {frames}s vs 计划 {}s",
                c.duration_secs
            );
        }

        // 覆盖全片：各片时长之和应接近源时长（含重叠会略大）
        let total: f64 = plan.chunks.iter().map(|c| c.duration_secs).sum();
        assert!(total >= 30.0, "分片应覆盖整段音频，实际 {total}s");
    }

    #[test]
    fn estimate_duration_from_size() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("t.wav");
        // 写 1 秒 16k mono
        {
            let w = hound::WavWriter::create(
                &path,
                hound::WavSpec {
                    channels: 1,
                    sample_rate: 16_000,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                },
            )
            .unwrap();
            let mut w = w;
            for _ in 0..16_000 {
                w.write_sample(0i16).unwrap();
            }
            w.finalize().unwrap();
        }
        let d = wav_duration_secs(&path).unwrap();
        assert!((d - 1.0).abs() < 0.01, "实际 {d}");
        let est = estimate_wav_secs(&path, 16_000);
        assert!((est - 1.0).abs() < 0.05, "估算 {est}");
    }
}
