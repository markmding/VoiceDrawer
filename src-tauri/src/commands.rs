//! VoiceDrawer · 声屉 —— 命令内部逻辑
//!
//! Tauri command 必须是 `pub fn`，但内部逻辑需要被托盘菜单、任务执行器等
//! 复用。此模块承载这些**可复用实现**，command 只做薄封装。
//!
//! 命名约定：`xxx_impl` 为内部实现，`#[tauri::command] fn xxx` 为对外接口。

use tauri::State;

use crate::audio::capture::{self, CaptureProbe, Recorder};
use crate::audio::writer::{WavFileWriter, raw_file_path};
use crate::audio::{CaptureError, CaptureErrorKind, CaptureState};
use crate::state::AppState;
use crate::types::TaskType;

/// 启动采集（打开麦克风流）
pub fn recording_start_impl(state: &State<'_, AppState>) -> Result<(), CaptureError> {
    let mut guard = state
        .recorder
        .lock()
        .map_err(|_| CaptureError::new(CaptureErrorKind::Other, "录音器锁已中毒"))?;
    if guard.is_some() {
        return Ok(()); // 已在采集中
    }

    let cfg = state.config();
    let rec = Recorder::start(
        state.capture_state.clone(),
        cfg.recording.input_device.as_deref(),
    )?;
    *guard = Some(rec);
    state.capture_state.set_state(CaptureState::Idle);
    Ok(())
}

/// 采集自检：打开设备跑一小段再释放。
///
/// 正在采集（录音或口令监听）时不去抢设备，直接汇报当前状态。
pub fn capture_probe_impl(state: &AppState, device: Option<String>) -> CaptureProbe {
    let running = state.recorder.lock().map(|g| g.is_some()).unwrap_or(false);

    if running {
        let snap = state.capture_state.snapshot();
        let available_devices = capture::list_input_devices()
            .map(|l| l.into_iter().map(|d| d.name).collect())
            .unwrap_or_default();
        let peak_level = snap.peaks.iter().fold(0.0f32, |acc, p| acc.max(p.abs()));
        let signal_ok = !snap.peaks.is_empty() && capture::signal_present(&snap.peaks);
        return CaptureProbe {
            ok: snap.device_name.is_some() && snap.last_error.is_none(),
            device_name: snap.device_name,
            requested_device: snap.requested_device,
            sample_rate: snap.device_sample_rate,
            channels: 0,
            frames: 0,
            peak_level,
            signal_ok,
            available_devices,
            error: snap.last_error,
        };
    }

    // 未显式指定设备时，用配置里保存的选择
    let dev = device.or_else(|| state.config().recording.input_device.clone());
    capture::probe_capture(dev.as_deref())
}

/// 打开系统麦克风权限设置页
///
/// 外部进程按 argv 传参，不经 shell（CLAUDE.md 硬约束 1）。
pub fn open_mic_settings_impl() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .args([
                "url.dll,FileProtocolHandler",
                "ms-settings:privacy-microphone",
            ])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开系统设置失败: {e}"))
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"])
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("打开系统设置失败: {e}"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // 各发行版没有统一的权限设置入口，交给用户手动处理
        Err("当前系统没有统一的麦克风权限设置入口，请检查系统声音设置".to_string())
    }
}

/// 停止采集并释放设备
pub fn recording_stop_impl(state: &State<'_, AppState>) -> Result<(), String> {
    let mut guard = state
        .recorder
        .lock()
        .map_err(|_| "录音器锁已中毒".to_string())?;
    if let Some(mut r) = guard.take() {
        r.stop();
    }
    // 采集器被释放时，KWS 的样本接收器（kws_sink）也一起没了 ——
    // 引擎却还留在 state.kws 里，状态会显示「已加载」但永远听不见口令。
    // 这里一并卸载，保持两边状态一致。
    drop(guard);
    // 没走 `recording_end` 就停采集：这条 uuid 不会再入库，清掉避免下次误用
    if let Ok(mut g) = state.pending_recording.lock() {
        *g = None;
    }
    crate::kws::unload_engine(state);
    state.capture_state.set_state(CaptureState::Idle);
    Ok(())
}

/// 开始录音（写入文件并进入录音态）
pub fn recording_begin_impl(state: &State<'_, AppState>) -> Result<String, String> {
    let dir = crate::paths::raw_audio_dir()?;
    let uuid = uuid::Uuid::new_v4().to_string();
    let ts = chrono::Utc::now().timestamp();
    let path = raw_file_path(&dir, ts, &uuid);

    // 先确认采集器已启动，再创建 WAV 文件：否则每次误触都会在磁盘上
    // 留下一个空文件，而且用户看不到任何「其实没在录」的痕迹。
    let mut guard = state
        .recorder
        .lock()
        .map_err(|_| "录音器锁已中毒".to_string())?;
    let rec = guard.as_mut().ok_or("采集尚未启动")?;

    // 上一段录音的写入错误不代表新的文件仍会失败；清掉旧提示，
    // 但保留流/设备错误（那些问题可能还影响着当前采集流）。
    if state
        .capture_state
        .snapshot()
        .last_error
        .as_ref()
        .is_some_and(|e| e.kind == CaptureErrorKind::WriteError)
    {
        state.capture_state.clear_last_error();
    }
    let writer = WavFileWriter::create(&path, crate::audio::capture::TARGET_SAMPLE_RATE)?;
    rec.set_writer(writer);
    // 记下入库 uuid：结束录音时复用同一个，文件名与数据库记录才对得上
    if let Ok(mut g) = state.pending_recording.lock() {
        *g = Some(uuid.clone());
    }
    state.capture_state.reset();
    state.capture_state.set_state(CaptureState::Recording);
    Ok(path.display().to_string())
}

/// 结束录音，返回文件路径并入队处理
pub fn recording_end_impl(state: &State<'_, AppState>) -> Result<String, String> {
    // 录完了：口令引擎还在跑就回监听态，否则界面显示「空闲」，
    // 用户会以为麦克风关了，而口令其实还在听着。
    //
    // **先问再拿锁**：`kws_loaded` 要抢 `state.kws`，别在已经握着
    // `state.recorder` 的情况下再去抢另一把锁。
    let next = if kws_loaded(state) {
        CaptureState::Listening
    } else {
        CaptureState::Idle
    };
    let mut guard = state
        .recorder
        .lock()
        .map_err(|_| "录音器锁已中毒".to_string())?;
    let rec = guard.as_mut().ok_or("采集尚未启动")?;
    state.capture_state.set_state(next);

    let writer = rec.take_writer().ok_or("当前没有正在进行的录音")?;
    let duration = writer.duration_secs();
    let path = writer.finalize()?;

    // 入库并入队
    //
    // 复用 `recording_begin` 生成的 uuid：文件名里的 uuid 与数据库记录
    // 必须是同一个，否则扫描会按路径再建一条重复记录。
    let uuid = state
        .pending_recording
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let now = chrono::Utc::now().timestamp();
    {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let meta = std::fs::metadata(&path).ok();
        let file_size = meta.as_ref().map(|m| m.len()).unwrap_or(0) as i64;
        // mtime 与音频扫描同单位（Unix 毫秒）；拿不到时退回当前毫秒时间。
        let file_mtime = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(now.saturating_mul(1000));
        db.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash, hash_algo,
                                    file_size, mtime, duration, record_mode, status, created_at, updated_at)
             VALUES (?1, 'internal', ?2, '', 'blake3', ?3, ?4, ?5, 'click', 'pending', ?6, ?6)",
            rusqlite::params![
                uuid,
                path.display().to_string(),
                file_size,
                file_mtime,
                duration,
                now
            ],
        )
        .map_err(|e| format!("录音入库失败: {e}"))?;
    }

    // 录音入库与转写是两个独立环节：用户关掉自动转写时，录音只落库，
    // 由录音库页手动点「转写」触发。
    if state.config().tasks.auto_asr {
        state
            .tasks
            .enqueue(&uuid, TaskType::Asr, None)
            .map_err(|e| format!("任务入队失败: {e}"))?;
    }

    Ok(path.display().to_string())
}

/// 在当前录音中插入一段静默（全局快捷键 `Ctrl+Shift+S` 使用）
///
/// 不在录音态时明确报错而不是静默成功：用户按了快捷键却什么都没发生，
/// 会以为快捷键坏了。
pub fn insert_silence_impl(state: &State<'_, AppState>, seconds: f32) -> Result<(), String> {
    if state.capture_state.state() != CaptureState::Recording {
        return Err("当前不在录音中".into());
    }
    let guard = state
        .recorder
        .lock()
        .map_err(|_| "录音器锁已中毒".to_string())?;
    let rec = guard.as_ref().ok_or("录音器尚未启动")?;
    rec.insert_silence(seconds)
}

/// 切换口令监听态
///
/// **只在当前不是录音态时才改状态。** 原实现无条件写 `Listening`，把正在
/// 录音的 `Recording` 覆盖掉了，后果是：
///
/// - 录音文件停止写入（`Listening` 分支不写文件）→ 录到一半的音频被静默截断
/// - 口令「结束」永远无效 —— `apply_action(Stop)` 要求当前是 `Recording`
/// - 界面上的电平/波形冻结（`Listening` 分支不更新电平）→ 看起来像程序卡死
///
/// 口令是**叠加**能力：录音时也该能喊「结束」。所以录音中开/关口令监听
/// 都不该动录音状态。
pub fn kws_set_listening_impl(state: &State<'_, AppState>, enabled: bool) -> Result<(), String> {
    {
        let guard = state
            .recorder
            .lock()
            .map_err(|_| "录音器锁已中毒".to_string())?;
        if guard.is_none() {
            return Err("采集尚未启动，无法开启口令监听".into());
        }
    }
    if let Some(next) =
        crate::audio::kws_listening_state_change(enabled, state.capture_state.state())
    {
        state.capture_state.set_state(next);
    }
    Ok(())
}

/// 口令引擎是否已加载
pub fn kws_loaded(state: &State<'_, AppState>) -> bool {
    state.kws.lock().map(|g| g.is_some()).unwrap_or(false)
}
