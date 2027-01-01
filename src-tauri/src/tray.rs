//! VoiceDrawer · 声屉 —— 系统托盘
//!
//! PRD §3.13：托盘常驻是**核心依赖**——口令唤醒与全局热键都要求应用在
//! 后台存活，因此关闭窗口不应等于退出应用。
//!
//! 托盘菜单：
//! - 开始/停止录音（随当前状态变化）
//! - 开关口令监听
//! - 显示待处理任务数
//! - 打开主窗口
//! - 退出
//!
//! 实现用 Tauri 2 **内置**的 `tray-icon` feature，无需独立插件。

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime, image::Image};

use crate::audio::{CaptureError, CaptureErrorKind, CaptureState};
use crate::config::Language;

/// 产品名（各语言一致，品牌不翻译）
const APP_NAME: &str = "VoiceDrawer 声屉";

/// 托盘文案（按配置语言选一套）
struct TrayText {
    start_record: &'static str,
    stop_record: &'static str,
    kws_enable: &'static str,
    kws_disable: &'static str,
    kws_disabled: &'static str,
    open_main: &'static str,
    quit: &'static str,
    idle: &'static str,
    recording: &'static str,
    listening: &'static str,
    /// 用 `{n}` 占位待处理任务数
    pending: &'static str,
    record_failed: &'static str,
}

/// 按语言返回托盘文案。`System` 由 `Language::resolved` 解析成具体语言。
fn tray_text(lang: Language) -> TrayText {
    match lang.resolved() {
        Language::En => TrayText {
            start_record: "Start recording",
            stop_record: "Stop recording",
            kws_enable: "Enable voice wake",
            kws_disable: "Disable voice wake",
            kws_disabled: "Voice wake is off",
            open_main: "Open main window",
            quit: "Quit",
            idle: "Idle",
            recording: "Recording",
            listening: "Listening for wake word",
            pending: "{n} pending task(s)",
            record_failed: "Recording failed",
        },
        Language::Ja => TrayText {
            start_record: "録音を開始",
            stop_record: "録音を停止",
            kws_enable: "ウェイクワード監視を開始",
            kws_disable: "ウェイクワード監視を停止",
            kws_disabled: "ウェイクワードは無効",
            open_main: "メインウィンドウを開く",
            quit: "終了",
            idle: "待機中",
            recording: "録音中",
            listening: "ウェイクワードを待機中",
            pending: "保留中のタスク {n} 件",
            record_failed: "録音に失敗",
        },
        Language::Ko => TrayText {
            start_record: "녹음 시작",
            stop_record: "녹음 중지",
            kws_enable: "웨이크 워드 감시 시작",
            kws_disable: "웨이크 워드 감시 중지",
            kws_disabled: "웨이크 워드가 비활성화됨",
            open_main: "기본 창 열기",
            quit: "종료",
            idle: "대기 중",
            recording: "녹음 중",
            listening: "웨이크 워드 대기 중",
            pending: "대기 중인 작업 {n}개",
            record_failed: "녹음 실패",
        },
        Language::Es => TrayText {
            start_record: "Iniciar grabación",
            stop_record: "Detener grabación",
            kws_enable: "Activar activación por voz",
            kws_disable: "Desactivar activación por voz",
            kws_disabled: "Activación por voz desactivada",
            open_main: "Abrir ventana principal",
            quit: "Salir",
            idle: "Inactivo",
            recording: "Grabando",
            listening: "Escuchando palabra de activación",
            pending: "{n} tarea(s) pendiente(s)",
            record_failed: "Error al grabar",
        },
        Language::Fr => TrayText {
            start_record: "Démarrer l'enregistrement",
            stop_record: "Arrêter l'enregistrement",
            kws_enable: "Activer le réveil vocal",
            kws_disable: "Désactiver le réveil vocal",
            kws_disabled: "Réveil vocal désactivé",
            open_main: "Ouvrir la fenêtre principale",
            quit: "Quitter",
            idle: "Inactif",
            recording: "Enregistrement",
            listening: "En attente du mot d'activation",
            pending: "{n} tâche(s) en attente",
            record_failed: "Échec de l'enregistrement",
        },
        Language::De => TrayText {
            start_record: "Aufnahme starten",
            stop_record: "Aufnahme beenden",
            kws_enable: "Sprachaktivierung einschalten",
            kws_disable: "Sprachaktivierung ausschalten",
            kws_disabled: "Sprachaktivierung ist aus",
            open_main: "Hauptfenster öffnen",
            quit: "Beenden",
            idle: "Leerlauf",
            recording: "Aufnahme läuft",
            listening: "Warten auf Aktivierungswort",
            pending: "{n} ausstehende Aufgabe(n)",
            record_failed: "Aufnahme fehlgeschlagen",
        },
        Language::Ru => TrayText {
            start_record: "Начать запись",
            stop_record: "Остановить запись",
            kws_enable: "Включить голосовую активацию",
            kws_disable: "Выключить голосовую активацию",
            kws_disabled: "Голосовая активация выключена",
            open_main: "Открыть главное окно",
            quit: "Выйти",
            idle: "Бездействие",
            recording: "Идёт запись",
            listening: "Ожидание слова активации",
            pending: "Ожидает задач: {n}",
            record_failed: "Ошибка записи",
        },
        Language::Pt => TrayText {
            start_record: "Iniciar gravação",
            stop_record: "Parar gravação",
            kws_enable: "Ativar ativação por voz",
            kws_disable: "Desativar ativação por voz",
            kws_disabled: "Ativação por voz desativada",
            open_main: "Abrir janela principal",
            quit: "Sair",
            idle: "Ocioso",
            recording: "Gravando",
            listening: "Aguardando palavra de ativação",
            pending: "{n} tarefa(s) pendente(s)",
            record_failed: "Falha na gravação",
        },
        // System 已经解析过，Zh 与回退都落在这里
        _ => TrayText {
            start_record: "开始录音",
            stop_record: "停止录音",
            kws_enable: "开启口令监听",
            kws_disable: "停止口令监听",
            kws_disabled: "口令唤醒未启用",
            open_main: "打开主窗口",
            quit: "退出",
            idle: "空闲",
            recording: "录音中",
            listening: "监听口令",
            pending: "{n} 个待处理任务",
            record_failed: "录音失败",
        },
    }
}

/// 待处理任务数与状态拼成提示文字
fn tooltip_for(state: TrayState, pending: usize, lang: Language) -> String {
    let tx = tray_text(lang);
    match state {
        TrayState::Idle if pending > 0 => {
            format!(
                "{APP_NAME} · {}",
                tx.pending.replace("{n}", &pending.to_string())
            )
        }
        TrayState::Idle => format!("{APP_NAME} · {}", tx.idle),
        TrayState::Recording => format!("{APP_NAME} · {}", tx.recording),
        TrayState::Listening => format!("{APP_NAME} · {}", tx.listening),
        TrayState::Busy => {
            format!(
                "{APP_NAME} · {}",
                tx.pending.replace("{n}", &pending.to_string())
            )
        }
    }
}

/// 托盘图标状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    /// 空闲
    Idle,
    /// 录音中
    Recording,
    /// 监听口令
    Listening,
    /// 有待处理任务
    Busy,
}

impl TrayState {
    /// 提示文字（按配置语言）
    pub fn tooltip(&self, pending: usize, lang: Language) -> String {
        tooltip_for(*self, pending, lang)
    }
}

/// 关闭行为
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseBehaviour {
    /// 最小化到托盘（默认）
    MinimiseToTray,
    /// 真正退出
    Exit,
}

/// 托盘总开关：关闭时不注册托盘，关闭/最小化到托盘都失效。
static TRAY_ENABLED: AtomicBool = AtomicBool::new(false);
/// 关闭窗口时是否到托盘（仅托盘开启时生效）
static CLOSE_TO_TRAY: AtomicBool = AtomicBool::new(false);
/// 最小化窗口时是否到托盘（仅托盘开启时生效）
static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(false);

/// 托盘总开关当前是否开启
pub fn tray_enabled() -> bool {
    TRAY_ENABLED.load(Ordering::Relaxed)
}

/// 设置托盘总开关
pub fn set_tray_enabled(enabled: bool) {
    TRAY_ENABLED.store(enabled, Ordering::Relaxed);
}

/// 设置关闭行为（启动读取配置后、以及运行时保存配置后调用）
pub fn set_close_to_tray(minimise: bool) {
    CLOSE_TO_TRAY.store(minimise, Ordering::Relaxed);
}

/// 关闭行为是否为「最小化到托盘」
pub fn close_to_tray() -> bool {
    TRAY_ENABLED.load(Ordering::Relaxed) && CLOSE_TO_TRAY.load(Ordering::Relaxed)
}

/// 设置最小化窗口时是否到托盘
pub fn set_minimize_to_tray(minimise: bool) {
    MINIMIZE_TO_TRAY.store(minimise, Ordering::Relaxed);
}

/// 最小化窗口时是否到托盘
pub fn minimize_to_tray() -> bool {
    TRAY_ENABLED.load(Ordering::Relaxed) && MINIMIZE_TO_TRAY.load(Ordering::Relaxed)
}

/// 按配置创建或移除托盘图标。
///
/// 托盘总开关关闭时移除并释放图标；开启时若尚未创建则重新创建。
/// 创建失败时保持 `tray_enabled() == false`，避免出现「有托盘开关但没有托盘图标」
/// 而用户关闭窗口后无法找回窗口。
pub fn apply_tray_config<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> tauri::Result<()> {
    if enabled {
        if app.tray_by_id("main").is_none() {
            if let Err(e) = setup_tray(app) {
                TRAY_ENABLED.store(false, Ordering::Relaxed);
                return Err(e);
            }
        }
        TRAY_ENABLED.store(true, Ordering::Relaxed);
    } else {
        TRAY_ENABLED.store(false, Ordering::Relaxed);
        // 取出后立即 drop：Tauri 在 drop 时移除系统托盘图标。
        drop(app.remove_tray_by_id("main"));
    }
    Ok(())
}

/// 托盘菜单项 ID
pub const MENU_TOGGLE_RECORD: &str = "toggle_record";
pub const MENU_TOGGLE_KWS: &str = "toggle_kws";
pub const MENU_OPEN: &str = "open_main";
pub const MENU_QUIT: &str = "quit";

/// 创建托盘图标并挂到应用上。
///
/// 菜单项在每次点击时重建（按当前状态显示「开始录音」或「停止录音」）。
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let lang = app.state::<crate::state::AppState>().config().language;
    let tx = tray_text(lang);
    let record_item =
        MenuItem::with_id(app, MENU_TOGGLE_RECORD, tx.start_record, true, None::<&str>)?;
    let kws_item = MenuItem::with_id(app, MENU_TOGGLE_KWS, tx.kws_enable, true, None::<&str>)?;
    let open_item = MenuItem::with_id(app, MENU_OPEN, tx.open_main, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, MENU_QUIT, tx.quit, true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&record_item, &kws_item, &sep, &open_item, &quit_item],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(APP_NAME)
        .on_menu_event(handle_menu_event)
        .on_tray_icon_event(|tray, event| {
            // 左键单击：显示/激活主窗口
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

/// 处理托盘菜单事件
fn handle_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_TOGGLE_RECORD => {
            toggle_record(app);
        }
        MENU_TOGGLE_KWS => {
            toggle_kws(app);
        }
        MENU_OPEN => {
            show_main_window(app);
        }
        MENU_QUIT => {
            // 退出前清理：停止任务队列、embedding server 与所有子进程
            if let Some(q) = crate::tasks::TaskQueue::shared() {
                q.stop();
            }
            crate::kb::embedding::local::stop_all_servers();
            crate::proc::kill_all_children();
            app.exit(0);
        }
        _ => {}
    }
}

/// 切换录音状态
pub(crate) fn toggle_record<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<crate::state::AppState>();
    let recording = state.capture_state.state() == CaptureState::Recording;

    let result: Result<(), String> = if recording {
        crate::commands::recording_end_impl(&state).map(|_| ())
    } else {
        // 冷启动时录音器还没打开：必须先 start 再 begin。
        // 只调 begin 会拿到「采集尚未启动」—— 应用刚启动、用户还没进过
        // 录音页时点托盘「开始录音」就永远失败。与 KWS 起录走同一条路径。
        crate::commands::recording_start_impl(&state)
            .map_err(|e| e.to_string())
            .and_then(|_| crate::commands::recording_begin_impl(&state).map(|_| ()))
    };

    let failure = result.err();
    if failure.is_some() && !recording {
        // start 成功但 begin 失败时，别让麦克风一直开着
        let _ = crate::commands::recording_stop_impl(&state);
    }

    // 先重建菜单，再把失败提示写上去 —— 反过来会被 refresh 的 tooltip 覆盖
    refresh_tray(app);

    if let Some(e) = failure {
        eprintln!("[VoiceDrawer] 切换录音失败: {e}");
        // 失败不能只在 stderr 里蒸发：写进采集状态（录音页可见）并亮出主窗口
        state
            .capture_state
            .set_last_error(CaptureError::new(CaptureErrorKind::Other, e.clone()));
        if let Some(tray) = app.tray_by_id("main") {
            let tx = tray_text(state.config().language);
            let _ = tray.set_tooltip(Some(format!("{APP_NAME} · {}: {e}", tx.record_failed)));
        }
        show_main_window(app);
    }
}

/// 切换口令监听
pub(crate) fn toggle_kws<R: Runtime>(app: &AppHandle<R>) {
    // 是否在监听，看**引擎有没有加载**，不看采集状态：
    // 录音中也能开监听（那时采集状态是 Recording），按状态判断会以为没开。
    let target = {
        let state = app.state::<crate::state::AppState>();
        !crate::commands::kws_loaded(&state)
    };

    // **必须走 `kws::set_listening_impl`** —— 它才会真正加载/卸载识别引擎。
    // 加载模型要数秒，托盘事件跑在主线程，同步调用会冻住菜单，
    // 因此丢到阻塞线程池，结束后再刷新菜单。
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Err(e) = crate::kws::set_listening_impl(&app2, target) {
            eprintln!("[VoiceDrawer] 切换口令监听失败: {e}");
        }
        refresh_tray(&app2);
    });
}

/// 刷新托盘菜单（按当前状态重建）
pub fn refresh_tray<R: Runtime>(app: &AppHandle<R>) {
    // 托盘关闭时不创建任何菜单/图标对象；系统托盘图标由总开关控制。
    if !tray_enabled() {
        return;
    }
    let state = app.state::<crate::state::AppState>();
    let capture = state.capture_state.state();
    // 托盘菜单没有错误区可显示；查询失败至少留日志，不能让菜单刷新整个崩掉。
    let counts = state.tasks.counts().unwrap_or_else(|e| {
        eprintln!("[VoiceDrawer] 读取托盘任务统计失败: {e}");
        Vec::new()
    });
    let pending = counts
        .iter()
        .find(|(s, _)| s == "pending")
        .map(|(_, n)| *n)
        .unwrap_or(0)
        + counts
            .iter()
            .find(|(s, _)| s == "running")
            .map(|(_, n)| *n)
            .unwrap_or(0);

    let lang = state.config().language;
    let tx = tray_text(lang);
    let record_label = if capture == CaptureState::Recording {
        tx.stop_record
    } else {
        tx.start_record
    };
    // 同上：口令开没开看引擎，不看采集状态。
    // 设置里没启用口令唤醒时如实说明 —— 点了也没用，菜单不该假装能开。
    let kws_label = if !state.config().kws.enabled {
        tx.kws_disabled
    } else if crate::commands::kws_loaded(&state) {
        tx.kws_disable
    } else {
        tx.kws_enable
    };

    let record_item =
        match MenuItem::with_id(app, MENU_TOGGLE_RECORD, record_label, true, None::<&str>) {
            Ok(i) => i,
            Err(_) => return,
        };
    let kws_item = match MenuItem::with_id(app, MENU_TOGGLE_KWS, kws_label, true, None::<&str>) {
        Ok(i) => i,
        Err(_) => return,
    };
    let open_item = match MenuItem::with_id(app, MENU_OPEN, tx.open_main, true, None::<&str>) {
        Ok(i) => i,
        Err(_) => return,
    };
    let sep = match PredefinedMenuItem::separator(app) {
        Ok(i) => i,
        Err(_) => return,
    };
    let quit_item = match MenuItem::with_id(app, MENU_QUIT, tx.quit, true, None::<&str>) {
        Ok(i) => i,
        Err(_) => return,
    };

    let menu = match Menu::with_items(
        app,
        &[&record_item, &kws_item, &sep, &open_item, &quit_item],
    ) {
        Ok(m) => m,
        Err(_) => return,
    };

    let tray_state = match capture {
        CaptureState::Recording => TrayState::Recording,
        CaptureState::Listening => TrayState::Listening,
        CaptureState::Idle if pending > 0 => TrayState::Busy,
        CaptureState::Idle => TrayState::Idle,
    };

    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_menu(Some(menu));
        let _ = tray.set_tooltip(Some(tray_state.tooltip(pending as usize, lang)));
        // macOS 用 title 显示状态文字
        #[cfg(target_os = "macos")]
        {
            let title = match tray_state {
                TrayState::Recording => "●",
                TrayState::Listening => "◉",
                _ => "",
            };
            let _ = tray.set_title(Some(title));
        }
    }
}

/// 显示并聚焦主窗口
pub fn show_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 切换主窗口可见性（左键单击托盘时用）
fn toggle_main_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

/// 设置托盘图标（不同状态用不同图标）
pub fn set_tray_icon<R: Runtime>(app: &AppHandle<R>, icon: Option<Image<'static>>) {
    if let Some(tray) = app.tray_by_id("main") {
        let _ = tray.set_icon(icon);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_reflects_state() {
        assert!(
            TrayState::Recording
                .tooltip(0, Language::Zh)
                .contains("录音中")
        );
        assert!(
            TrayState::Listening
                .tooltip(0, Language::Zh)
                .contains("监听口令")
        );
        assert!(TrayState::Idle.tooltip(3, Language::Zh).contains('3'));
        assert!(TrayState::Idle.tooltip(0, Language::Zh).contains("空闲"));
    }

    #[test]
    fn tooltip_follows_language() {
        assert!(
            TrayState::Recording
                .tooltip(0, Language::En)
                .contains("Recording")
        );
        assert!(TrayState::Idle.tooltip(2, Language::Ja).contains('2'));
        assert!(
            TrayState::Listening
                .tooltip(0, Language::Ko)
                .contains("웨이크 워드")
        );
    }

    #[test]
    fn close_behaviour_toggles() {
        let prev_enabled = tray_enabled();
        let prev_minimize = minimize_to_tray();
        let prev = close_to_tray();
        set_tray_enabled(false);
        set_close_to_tray(true);
        assert!(!close_to_tray(), "托盘关闭时关闭到托盘必须失效");
        set_tray_enabled(true);
        set_close_to_tray(false);
        assert!(!close_to_tray());
        set_close_to_tray(true);
        assert!(close_to_tray());
        set_minimize_to_tray(true);
        assert!(minimize_to_tray());
        set_tray_enabled(false);
        assert!(!minimize_to_tray(), "托盘关闭时最小化到托盘必须失效");
        set_tray_enabled(prev_enabled);
        set_minimize_to_tray(prev_minimize);
        set_close_to_tray(prev);
    }
}
