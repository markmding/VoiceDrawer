//! VoiceDrawer · 声屉 —— 全局快捷键
//!
//! PRD §3.13：托盘常驻的核心目的之一就是**窗口失焦时仍能操作**。
//! 这里注册的是系统级热键（`global-hotkey`），不是网页 keydown。
//!
//! 三个默认动作：
//! - `CommandOrControl+Shift+R` 开始 / 停止录音
//! - `CommandOrControl+Shift+K` 开关口令监听
//! - `CommandOrControl+Shift+S` 在当前录音中插入 5 秒静默标记
//!
//! 注册失败（被别的程序占用、Wayland 不支持、macOS 无辅助功能权限）不吞掉：
//! 记录成结构化失败项，由前端映射成用户看得懂的提示。

use std::collections::HashSet;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

/// 静默标记长度（秒）
pub const SILENCE_MARK_SECS: f32 = 5.0;

/// 一条快捷键注册失败记录
#[derive(Debug, Clone, Serialize)]
pub struct ShortcutFailure {
    /// 动作标识：`record` / `kws` / `silence`
    pub action: &'static str,
    /// 用户配置的键位串（原样回显，便于他改）
    pub shortcut: String,
    /// 失败原因。`duplicate` 是语言中立的固定码（与其它动作重复），
    /// 其余是系统返回的原始错误文本。
    pub reason: String,
}

/// 静默标记事件载荷（前端据此给出反馈）
#[derive(Debug, Clone, Serialize)]
pub struct SilenceMarked {
    pub ok: bool,
    pub seconds: f32,
    /// 失败原因（`ok = false` 时有效）
    pub reason: Option<String>,
}

/// 按当前配置（重新）注册全部全局快捷键，返回失败的条目。
///
/// 先 `unregister_all` 再注册：保存设置后重复调用要能生效，
/// 旧的键位不能让位子一直占着。
pub fn apply(app: &AppHandle) -> Vec<ShortcutFailure> {
    let state = app.state::<crate::state::AppState>();
    let cfg = state.config().shortcuts;

    if let Err(e) = app.global_shortcut().unregister_all() {
        eprintln!("[VoiceDrawer] 注销旧快捷键失败: {e}");
    }

    let mut failures = Vec::new();
    if !cfg.enabled {
        store_failures(app, &failures);
        return failures;
    }

    let mut seen: HashSet<String> = HashSet::new();

    add(
        app,
        "record",
        &cfg.toggle_record,
        &mut seen,
        &mut failures,
        |app, _, event| {
            if event.state == ShortcutState::Pressed {
                crate::tray::toggle_record(app);
            }
        },
    );

    add(
        app,
        "kws",
        &cfg.toggle_kws,
        &mut seen,
        &mut failures,
        |app, _, event| {
            if event.state == ShortcutState::Pressed {
                crate::tray::toggle_kws(app);
            }
        },
    );

    add(
        app,
        "silence",
        &cfg.mark_silence,
        &mut seen,
        &mut failures,
        |app, _, event| {
            if event.state == ShortcutState::Pressed {
                mark_silence(app);
            }
        },
    );

    store_failures(app, &failures);
    failures
}

/// 注册一个动作；空串表示不绑定，重复键位直接判失败（否则后注册的静默失效）
fn add<F>(
    app: &AppHandle,
    action: &'static str,
    binding: &str,
    seen: &mut HashSet<String>,
    failures: &mut Vec<ShortcutFailure>,
    handler: F,
) where
    F: Fn(&AppHandle, &Shortcut, ShortcutEvent) + Send + Sync + 'static,
{
    let binding = binding.trim();
    if binding.is_empty() {
        return;
    }
    if !seen.insert(binding.to_lowercase()) {
        failures.push(ShortcutFailure {
            action,
            shortcut: binding.to_string(),
            reason: "duplicate".into(),
        });
        return;
    }
    if let Err(e) = app.global_shortcut().on_shortcut(binding, handler) {
        failures.push(ShortcutFailure {
            action,
            shortcut: binding.to_string(),
            reason: e.to_string(),
        });
    }
}

fn store_failures(app: &AppHandle, failures: &[ShortcutFailure]) {
    let state = app.state::<crate::state::AppState>();
    if let Ok(mut slot) = state.shortcut_failures.lock() {
        *slot = failures.to_vec();
    }
    for f in failures {
        eprintln!(
            "[VoiceDrawer] 快捷键注册失败: action={} shortcut={} reason={}",
            f.action, f.shortcut, f.reason
        );
    }
}

/// 在当前录音里写入 5 秒静默，并把结果通知界面
fn mark_silence(app: &AppHandle) {
    let state = app.state::<crate::state::AppState>();
    let result = crate::commands::insert_silence_impl(&state, SILENCE_MARK_SECS);
    let payload = match result {
        Ok(()) => SilenceMarked {
            ok: true,
            seconds: SILENCE_MARK_SECS,
            reason: None,
        },
        Err(reason) => SilenceMarked {
            ok: false,
            seconds: SILENCE_MARK_SECS,
            reason: Some(reason),
        },
    };
    let _ = app.emit("recording:silence", &payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 静默标记长度是产品约定（PRD §3.13），写死 5 秒，别被随手改成别的值
    #[test]
    fn silence_mark_is_five_seconds() {
        assert!((SILENCE_MARK_SECS - 5.0).abs() < f32::EPSILON);
    }
}
