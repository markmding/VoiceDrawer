//! VoiceDrawer · 声屉 —— 应用核心
//!
//! 本模块负责组装 Tauri 应用：注册插件、注册 command、启动自检。
//!
//! # 模块地图
//!
//! | 模块 | 职责 |
//! |---|---|
//! | [`audio`] | 麦克风采集、重采样、WAV 写入、电平计算 |
//! | [`config`] | JSON 配置（不含密钥） |
//! | [`secrets`] | 系统密钥链 |
//! | [`db`] | SQLite 数据层与迁移 |
//! | [`search`] | 中文全文检索 |
//! | [`export`] | pandoc 导出 |
//! | [`tasks`] | 任务队列与分片 |
//! | [`library`] | 录音库扫描与归档命名 |
//! | [`asr`] | ASR（远端 + 本地插件） |
//! | [`llm`] | LLM 与 Map-Reduce 整理 |
//! | [`plugins`] | 插件边界：根目录、运行时来源（系统 / 自带）与入口解析 |

pub mod asr;
pub mod audio;
pub mod autostart;
pub mod commands;
pub mod config;
pub mod connectivity;
pub mod db;
pub mod diarization;
pub mod docs;
pub mod export;
pub mod kb;
pub mod kws;
pub mod library;
pub mod llm;
pub mod ocr;
pub mod paths;
pub mod pdf_engine;
pub mod pipeline;
pub mod plugin;
pub mod plugins;
pub mod proc;
pub mod recycle;
pub mod search;
pub mod secrets;
pub mod shortcuts;
pub mod state;
pub mod storage;
pub mod tasks;
pub mod tools;
pub mod tray;
pub mod types;
pub mod warn;
pub mod watermark;
pub mod zh;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::OptionalExtension;
use serde::Serialize;
use tauri::{Manager, State};

use crate::audio::CaptureSnapshot;
use crate::config::AppConfig;
use crate::state::AppState;
use crate::types::*;
use crate::warn::AppError;

/// 数据库查询失败（prepare / 读取 / 行转换）→ 带稳定错误码的命令错误。
///
/// `detail` 留作界面里的具体原因；`message` 还带上下文，方便日志排查。
/// 不要退回空数组：空结果和读库失败必须是两件事。
fn database_query_error(context: &str, error: impl std::fmt::Display) -> AppError {
    let detail = error.to_string();
    AppError::new("database.queryFailed", format!("{context}: {detail}")).param("detail", detail)
}

fn database_locked_error() -> AppError {
    AppError::new("database.locked", "数据库锁已中毒")
}

/// 把重活挪到阻塞线程池执行，命令本身保持 async。
///
/// Tauri 2 的**同步** command 在主线程里跑：扫描大目录、解码长录音、重建
/// 知识库、等 pandoc 导出 PDF 时，窗口会直接卡死（拖不动、切不了页）。
/// `State<'_>` 不能跨线程移动，所以闭包只拿 `AppHandle`，进线程后再取状态。
///
/// 错误类型泛型化：返回 `String` 的命令保持原样；想给用户看本地化文案的
/// 命令返回 [`AppError`]（带稳定 code），两边共用同一条执行路径。
async fn run_blocking<T, E, F>(app: tauri::AppHandle, f: F) -> Result<T, E>
where
    T: Send + 'static,
    E: From<String> + Send + 'static,
    F: FnOnce(&AppState) -> Result<T, E> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        f(state.inner())
    })
    .await
    .map_err(|e| E::from(format!("后台任务异常退出: {e}")))?
}

/// 应用信息
#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub name_zh: &'static str,
    pub slogan: &'static str,
    pub version: &'static str,
    pub author: &'static str,
    pub watermark: String,
    pub data_dir: String,
}

/// 健康检查
#[derive(Debug, Serialize)]
pub struct HealthInfo {
    pub app: &'static str,
    pub status: &'static str,
    pub version: &'static str,
    pub watermark: String,
    pub database: bool,
    /// sqlite-vec 扩展是否可用（不可用时向量检索整体不可用）
    pub vector: bool,
}

/// 返回应用基本信息
#[tauri::command]
fn app_info() -> Result<AppInfo, AppError> {
    let data_dir = paths::data_dir()
        .map(|p| paths::redact_path(&p))
        .unwrap_or_else(|_| "<unavailable>".to_string());
    Ok(AppInfo {
        name: "VoiceDrawer",
        name_zh: "声屉",
        slogan: "几屉旧文，半匣思绪。",
        version: env!("CARGO_PKG_VERSION"),
        author: "EZVE",
        watermark: watermark::watermark_signature(),
        data_dir,
    })
}

/// 健康检查
#[tauri::command]
fn app_health(state: State<'_, AppState>) -> Result<HealthInfo, AppError> {
    let db_ok = state
        .db
        .lock()
        .map(|c| db::migrate(&c).is_ok())
        .unwrap_or(false);
    // sqlite-vec 是 auto extension，注册时机不对（晚于 Connection::open）时
    // 生产连接里根本没有 vec0，重建索引会报 `no such module: vec0`。
    // 这里主动查一次版本，让问题在健康检查里就暴露，而不是等用户点重建。
    let vector_ok = state
        .db
        .lock()
        .map(|c| {
            c.query_row("SELECT vec_version()", [], |r| r.get::<_, String>(0))
                .is_ok()
        })
        .unwrap_or(false);
    Ok(HealthInfo {
        app: "voicedrawer",
        status: if db_ok { "ok" } else { "degraded" },
        version: env!("CARGO_PKG_VERSION"),
        watermark: watermark::watermark_signature(),
        database: db_ok,
        vector: vector_ok,
    })
}

/// 获取配置
#[tauri::command]
fn get_config(state: State<'_, AppState>) -> AppConfig {
    state.config()
}

/// 保存配置
#[tauri::command]
fn set_config(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    config: AppConfig,
) -> Result<Vec<crate::warn::UserNotice>, String> {
    // 先记下旧配置：托盘或开机启动同步失败时要回滚，不能让界面以为设置已生效。
    let old_config = state.config();
    let kws_before = old_config.kws.enabled;
    let task_timeout = config.tasks.task_timeout_secs;
    state.set_config(config)?;
    let cfg = state.config();
    // 托盘总开关、关闭/最小化到托盘都必须即时生效，不能等重启。
    if let Err(e) = tray::apply_tray_config(&app, cfg.ui.tray_enabled) {
        eprintln!("[VoiceDrawer] 更新系统托盘失败: {e}");
        let _ = state.set_config(old_config.clone());
        let _ = tray::apply_tray_config(&app, old_config.ui.tray_enabled);
        tray::set_close_to_tray(old_config.ui.close_to_tray);
        tray::set_minimize_to_tray(old_config.ui.minimize_to_tray);
        return Err(format!("更新系统托盘失败: {e}"));
    }
    tray::set_close_to_tray(cfg.ui.close_to_tray);
    tray::set_minimize_to_tray(cfg.ui.minimize_to_tray);
    if let Err(e) = autostart::sync(cfg.ui.autostart) {
        eprintln!("[VoiceDrawer] 同步开机自动启动失败: {e}");
        let _ = state.set_config(old_config.clone());
        let _ = tray::apply_tray_config(&app, old_config.ui.tray_enabled);
        tray::set_close_to_tray(old_config.ui.close_to_tray);
        tray::set_minimize_to_tray(old_config.ui.minimize_to_tray);
        let _ = autostart::sync(old_config.ui.autostart);
        return Err(format!("设置开机自动启动失败: {e}"));
    }
    state.tasks.set_task_timeout_secs(task_timeout);
    let kws_after = state.config().kws.enabled;
    if kws_before != kws_after {
        // 关闭立即生效（很快）；启用要加载模型（数秒），不能卡住保存命令，
        // 否则设置页「保存」按钮会一直转圈。
        if kws_after {
            let app2 = app.clone();
            std::thread::spawn(move || {
                if let Err(e) = kws::set_listening_impl(&app2, true) {
                    // 模型缺失 / 麦克风占用等：设置已保存，只是引擎没起来。
                    eprintln!("[VoiceDrawer] sync keyword listening failed: {e}");
                }
            });
        } else if let Err(e) = kws::set_listening_impl(&app, false) {
            eprintln!("[VoiceDrawer] sync keyword listening failed: {e}");
        }
    }
    // 快捷键可能被改过：按新配置立刻重注册。失败项存进 state，
    // 由 `shortcuts_status` 交给前端显示；这里不吞掉也不重复上报。
    let _ = shortcuts::apply(&app);
    Ok(state.warnings())
}

/// 全局快捷键注册失败项（启动时与每次保存设置后刷新）
#[tauri::command]
fn shortcuts_status(state: State<'_, AppState>) -> Vec<shortcuts::ShortcutFailure> {
    state
        .shortcut_failures
        .lock()
        .map(|f| f.clone())
        .unwrap_or_default()
}

/// 列出警告
#[tauri::command]
fn get_warnings(state: State<'_, AppState>) -> Vec<crate::warn::UserNotice> {
    state.warnings()
}

/// 当前界面语言（`system` 已解析成具体的一种）
///
/// 前端在配置为「跟随系统」时用它决定加载哪份词典 —— 界面语言的选择逻辑
/// 放在后端一处，免得「设置页选的语言」和「启动时用的语言」各算各的。
#[tauri::command]
fn ui_locale(state: State<'_, AppState>) -> String {
    state.config().language.resolved().code().to_string()
}

// ─────────────────────────── 密钥 ───────────────────────────

/// 保存密钥到系统密钥链
#[tauri::command]
fn secret_set(account: String, value: String) -> Result<(), AppError> {
    secrets::set_secret(&account, &value).map_err(|e| e.to_app_error())
}

/// 删除密钥
#[tauri::command]
fn secret_delete(account: String) -> Result<(), AppError> {
    secrets::delete_secret(&account).map_err(|e| e.to_app_error())
}

/// 检查密钥是否存在（不返回明文）
#[tauri::command]
fn secret_has(account: String) -> bool {
    secrets::has_secret(&account)
}

// ─────────────────────────── 录音 ───────────────────────────

/// 列出输入设备
///
/// 命令名必须与前端 `invoke("list_input_devices")` 一致。Tauri v2 的
/// `#[tauri::command]` 默认用**函数名**作为命令名 —— 之前这里写成
/// `list_input_devices_cmd`（当时想避开与 `audio::capture` 里同名函数的
/// 冲突），前端 invoke 的是 `list_input_devices`，于是运行期报
/// 「Command list_input_devices not found」。函数体用的是全限定路径，
/// 不需要改名后缀。
#[tauri::command]
async fn list_input_devices(
    app: tauri::AppHandle,
) -> Result<Vec<audio::capture::DeviceInfo>, AppError> {
    // 设备枚举可能打开音频子系统，耗时不确定：放到阻塞线程池，不占主线程。
    run_blocking(app, |_state| {
        audio::capture::list_input_devices().map_err(|e| AppError::from(e.to_string()))
    })
    .await
}

/// 采集自检（打开设备跑一小段再释放）
#[tauri::command]
async fn capture_probe(
    app: tauri::AppHandle,
    device: Option<String>,
) -> Result<audio::capture::CaptureProbe, AppError> {
    // 自检会真的打开麦克风跑一小段（最长约 2 秒）并枚举设备：不能堵在窗口主线程上。
    run_blocking(app, move |state| {
        Ok::<_, AppError>(commands::capture_probe_impl(state, device))
    })
    .await
}

/// 打开系统麦克风权限设置页
#[tauri::command]
fn open_mic_settings() -> Result<(), AppError> {
    commands::open_mic_settings_impl().map_err(AppError::from)
}

/// 启动采集（打开麦克风流）
///
/// 错误带分类（`CaptureError`），前端据此给出「去开权限」这类可执行提示。
#[tauri::command]
fn recording_start(state: State<'_, AppState>) -> Result<(), audio::CaptureError> {
    commands::recording_start_impl(&state)
}

/// 停止采集并释放设备
#[tauri::command]
fn recording_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    commands::recording_stop_impl(&state).map_err(AppError::from)
}

/// 开始录音（写入文件并进入录音态）
#[tauri::command]
fn recording_begin(state: State<'_, AppState>) -> Result<String, AppError> {
    commands::recording_begin_impl(&state).map_err(AppError::from)
}

/// 结束录音，返回文件路径并入队处理
#[tauri::command]
fn recording_end(state: State<'_, AppState>) -> Result<String, AppError> {
    commands::recording_end_impl(&state).map_err(AppError::from)
}

/// 取录音实时状态
#[tauri::command]
fn recording_status(state: State<'_, AppState>) -> CaptureSnapshot {
    state.capture_state.snapshot()
}

/// 提取录音波形（PRD §3.3 波形总览）
#[tauri::command]
async fn recording_waveform(
    app: tauri::AppHandle,
    uuid: String,
    buckets: Option<usize>,
) -> Result<audio::waveform::Waveform, AppError> {
    run_blocking(app, move |state| {
        recording_waveform_impl(state, uuid, buckets)
    })
    .await
}

fn recording_waveform_impl(
    state: &AppState,
    uuid: String,
    buckets: Option<usize>,
) -> Result<audio::waveform::Waveform, AppError> {
    let path: String = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.query_row(
            "SELECT raw_file_path FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::from(format!("查询录音失败: {e}")))?
        .ok_or_else(|| AppError::new("recording.notFound", "未找到录音").param("uuid", &uuid))?
    };
    audio::waveform::extract_waveform(std::path::Path::new(&path), buckets.unwrap_or(400))
        .map_err(AppError::from)
}

/// 打开录音所在文件夹
#[tauri::command]
fn recording_open_folder(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    uuid: String,
) -> Result<(), AppError> {
    let path: String = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.query_row(
            "SELECT raw_file_path FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| AppError::from(format!("查询录音失败: {e}")))?
        .ok_or_else(|| AppError::new("recording.notFound", "未找到录音").param("uuid", &uuid))?
    };

    // 用 opener 插件在系统文件管理器中定位到该文件
    tauri_plugin_opener::OpenerExt::opener(&app)
        .reveal_item_in_dir(std::path::PathBuf::from(&path))
        .map_err(|e| AppError::from(format!("打开文件夹失败: {e}")))
}

/// 手动重试归档（用于上次整理成功但归档失败的情况）。
///
/// 归档策略为「不自动归档」时直接报错：手动重试也应该尊重用户关掉的开关。
#[tauri::command]
async fn recording_archive(
    app: tauri::AppHandle,
    uuid: String,
) -> Result<Option<String>, AppError> {
    // 复制/移动几百 MB 文件不能占主线程，否则整窗冻结
    run_blocking(app, move |state| recording_archive_impl(state, uuid)).await
}

/// [`recording_archive`] 的实现：短锁读库 → 锁外搬文件 → 短锁写库。
fn recording_archive_impl(state: &AppState, uuid: String) -> Result<Option<String>, AppError> {
    let strategy = state.config().archive.strategy;
    if strategy == crate::config::ArchiveStrategy::None {
        return Err(AppError::new(
            "recording.archiveDisabled",
            "归档策略为「不自动归档」",
        ));
    }
    let dir = crate::paths::archive_audio_dir()?;

    // 和流水线一样分三步：读库 / 搬文件 / 写库，搬文件时不占数据库锁
    let job = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        crate::library::archive::prepare_archive(&db, &dir, strategy, &uuid)?
    };
    let Some(job) = job else { return Ok(None) };

    let dest = match crate::library::archive::run_archive(&job) {
        Ok(d) => d,
        Err(e) => {
            if let Ok(db) = state.db.lock() {
                crate::library::archive::record_archive_error(&db, &uuid, &e);
            }
            return Err(AppError::from(e));
        }
    };

    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    crate::library::archive::commit_archive(&db, &job, &dest)?;
    Ok(Some(dest.display().to_string()))
}

/// 在文件管理器中定位归档文件；没有归档文件时打开归档目录
#[tauri::command]
fn recording_open_archive(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    uuid: String,
) -> Result<(), AppError> {
    let archived: Option<String> = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.query_row(
            "SELECT archive_file_path FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| r.get(0),
        )
        .ok()
        .flatten()
    };

    let target = match archived {
        Some(p) if std::path::Path::new(&p).exists() => std::path::PathBuf::from(p),
        _ => {
            let dir = crate::paths::archive_audio_dir()?;
            std::fs::create_dir_all(&dir)
                .map_err(|e| AppError::from(format!("创建归档目录失败: {e}")))?;
            dir
        }
    };

    tauri_plugin_opener::OpenerExt::opener(&app)
        .reveal_item_in_dir(target)
        .map_err(|e| AppError::from(format!("打开归档位置失败: {e}")))
}

/// 打开归档目录（设置页用）
#[tauri::command]
fn archive_open_dir(app: tauri::AppHandle) -> Result<(), AppError> {
    let dir = crate::paths::archive_audio_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| AppError::from(format!("创建归档目录失败: {e}")))?;
    tauri_plugin_opener::OpenerExt::opener(&app)
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::from(format!("打开归档目录失败: {e}")))
}

/// KWS 引擎状态
#[tauri::command]
fn kws_status(state: State<'_, AppState>) -> kws::KwsStatus {
    kws::status(&state)
}

/// 加载 KWS 引擎并开启监听
///
/// 模型加载要数秒，必须走阻塞线程池：否则启用口令监听时整个窗口会冻住。
#[tauri::command]
async fn kws_load(app: tauri::AppHandle) -> Result<(), AppError> {
    let app2 = app.clone();
    run_blocking(app, move |_state| kws::set_listening_impl(&app2, true))
        .await
        .map_err(AppError::from)
}

/// 卸载 KWS 引擎并停止监听
#[tauri::command]
async fn kws_unload(app: tauri::AppHandle) -> Result<(), AppError> {
    let app2 = app.clone();
    run_blocking(app, move |_state| kws::set_listening_impl(&app2, false))
        .await
        .map_err(AppError::from)
}

/// 开关口令监听（兼容旧接口）
#[tauri::command]
async fn kws_set_listening(app: tauri::AppHandle, enabled: bool) -> Result<(), AppError> {
    let app2 = app.clone();
    run_blocking(app, move |_state| kws::set_listening_impl(&app2, enabled))
        .await
        .map_err(AppError::from)
}

/// 说话人分离状态
#[tauri::command]
fn diarization_status() -> diarization::DiarizationStatus {
    diarization::probe_status()
}

/// 对指定录音做说话人分离，并把结果写回文稿段落
///
/// 解码与推理都放到阻塞线程池：1 小时录音要几十秒到数分钟，留在主线程会
/// 冻结整个窗口。DB 锁只在开头取路径、结尾写回时短暂持有。
#[tauri::command]
async fn diarization_apply(
    app: tauri::AppHandle,
    recording_uuid: String,
) -> Result<usize, AppError> {
    run_blocking(app, move |state| {
        diarization_apply_impl(state, &recording_uuid)
    })
    .await
}

fn diarization_apply_impl(state: &AppState, recording_uuid: &str) -> Result<usize, AppError> {
    let lookup = diarization::lookup_model_dir();
    let dir = lookup.resolved.clone().ok_or_else(|| {
        AppError::new("diarization.modelMissing", "未找到说话人分离模型目录").param(
            "paths",
            lookup
                .searched
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("；"),
        )
    })?;

    // ① 短锁：只取路径与文稿 uuid
    let (audio_path, transcript_uuid) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let row: Option<(String, Option<String>)> = db
            .query_row(
                "SELECT r.raw_file_path, t.uuid FROM recording r
                 LEFT JOIN transcript t ON t.recording_uuid = r.uuid
                 WHERE r.uuid = ?1",
                rusqlite::params![recording_uuid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (audio_path, transcript_uuid) = row.ok_or_else(|| {
            AppError::new("recording.notFound", "未找到录音").param("uuid", recording_uuid)
        })?;
        (
            audio_path,
            transcript_uuid
                .ok_or_else(|| AppError::new("diarization.noTranscript", "该录音尚未生成文稿"))?,
        )
    };

    // ② 无锁：归一化 → 解码 → 推理。
    // 复用流水线的 normalize：mp3/m4a 等压缩格式先解码，非 16k WAV 会重采样。
    // 否则模型会把 44.1k 当成 16k 处理，时间戳整体缩放、说话人张冠李戴。
    let out_dir = crate::paths::chunks_dir()?.join("diarization");
    let normalized = crate::audio::decode::normalize(std::path::Path::new(&audio_path), &out_dir)
        .map_err(|e| {
        AppError::new(
            "diarization.decodeFailed",
            format!("该录音无法用于说话人分离（需先归一化音频）：{e}"),
        )
        .param("detail", e.to_string())
    })?;
    let samples = read_wav_mono_f32(normalized.path())?;
    let diarizer = diarization::Diarizer::from_dir(&dir)?;
    let result = diarizer.process(&samples)?;

    // ③ 短锁 + 事务：读段落、标注、写回
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    let tx = db
        .transaction()
        .map_err(|e| AppError::from(format!("开启说话人写回事务失败: {e}")))?;

    let mut segments: Vec<types::AsrSegment> = {
        let mut stmt = tx
            .prepare(
                "SELECT start_ms, end_ms, text, speaker FROM transcript_segment
                 WHERE transcript_uuid = ?1 ORDER BY idx",
            )
            .map_err(|e| AppError::from(format!("查询段落失败: {e}")))?;

        stmt.query_map(rusqlite::params![transcript_uuid], |r| {
            Ok(types::AsrSegment {
                start_ms: r.get(0)?,
                end_ms: r.get(1)?,
                text: r.get(2)?,
                speaker: r.get(3)?,
            })
        })
        .map_err(|e| AppError::from(format!("查询段落失败: {e}")))?
        .filter_map(|r| r.ok())
        .collect()
    };

    diarization::assign_speakers(&mut segments, &result);

    let count = segments.len();
    {
        let mut stmt = tx
            .prepare("UPDATE transcript_segment SET speaker = ?1 WHERE transcript_uuid = ?2 AND idx = ?3")
            .map_err(|e| AppError::from(format!("准备更新段落失败: {e}")))?;
        for (i, s) in segments.iter().enumerate() {
            stmt.execute(rusqlite::params![s.speaker, transcript_uuid, i as i64])
                .map_err(|e| AppError::from(format!("更新段落失败: {e}")))?;
        }
    }

    tx.commit()
        .map_err(|e| AppError::from(format!("提交说话人写回失败: {e}")))?;
    Ok(count)
}

/// 读取 WAV 为 16k mono f32
fn read_wav_mono_f32(path: &std::path::Path) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| format!("打开音频失败: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;

    let raw: Vec<i16> = reader
        .samples::<i16>()
        .map(|s| s.map_err(|e| format!("读取样本失败: {e}")))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| format!("读取样本失败: {e}"))?;

    if channels == 1 {
        Ok(raw.iter().map(|&s| s as f32 / 32768.0).collect())
    } else {
        Ok(raw
            .chunks_exact(channels)
            .map(|frame| frame.iter().sum::<i16>() as f32 / channels as f32 / 32768.0)
            .collect())
    }
}

// ─────────────────────────── 录音库 ───────────────────────────

/// 把目录加入 asset 协议作用域，供前端 `<audio>` 播放录音。
///
/// `tauri.conf.json` 的静态 scope 只能覆盖内置数据目录；用户挂载的外部录音库
/// 是运行时选择的，必须逐目录放行，否则 `<audio>` 会 403，播放器只显示加载失败。
fn allow_asset_dir(app: &tauri::AppHandle, path: &std::path::Path) {
    if let Err(e) = app.asset_protocol_scope().allow_directory(path, true) {
        eprintln!("[VoiceDrawer] 放行音频目录失败 {}: {e}", path.display());
    }
}

/// 列出录音库
/// 列出录音库（只列音频库：文档库有自己的 `doc_library_list`）
#[tauri::command]
fn library_list(state: State<'_, AppState>) -> Result<Vec<LibraryItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    let mut stmt = db
        .prepare(
            "SELECT id, name, path, kind, enabled, last_scan_at, last_error,
                    (SELECT COUNT(*) FROM recording r
                      WHERE r.library_id = library.id AND r.ignored = 0) AS recording_count
             FROM library WHERE media_kind = 'audio' ORDER BY id",
        )
        .map_err(|e| database_query_error("准备录音库查询", e))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(LibraryItem {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                kind: r.get(3)?,
                enabled: r.get::<_, i64>(4)? != 0,
                last_scan_at: r.get(5)?,
                last_error: r.get(6)?,
                recording_count: r.get(7)?,
            })
        })
        .map_err(|e| database_query_error("查询录音库", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取录音库行", e))
}

/// 规范化录音库路径：`canonicalize` → 去掉 Windows verbatim 前缀。
///
/// `D:\Rec`、`d:\rec`、`D:\Rec\` 在字符串上互不相同，规范化后统一为同一个路径。
/// 不规范化的话 `UNIQUE(path)` 挡不住「同一目录加两次」。
fn normalize_library_path(raw: &str) -> Result<PathBuf, AppError> {
    let p = PathBuf::from(raw);
    if !p.exists() {
        return Err(
            AppError::new("library.pathMissing", format!("目录不存在: {raw}")).param("path", raw),
        );
    }
    let canon = p.canonicalize().map_err(|e| {
        AppError::new(
            "library.pathInvalid",
            format!("无法解析目录路径 {raw}: {e}"),
        )
        .param("path", raw)
    })?;
    if !canon.is_dir() {
        return Err(
            AppError::new("library.pathNotDir", format!("不是目录: {raw}")).param("path", raw),
        );
    }
    Ok(strip_verbatim(canon))
}

/// 去掉 Windows `\\?\` / `\\?\UNC\` 前缀（`canonicalize` 的副产物，展示很难看）。
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p
    }
}

/// 旧记录里的路径可能没规范化；比较前尽量 canonicalize，失败就按原样比。
fn normalized_existing(raw: &str) -> PathBuf {
    match PathBuf::from(raw).canonicalize() {
        Ok(p) => strip_verbatim(p),
        Err(_) => PathBuf::from(raw),
    }
}

/// 添加录音库前的冲突检查结果。
enum LibraryConflict {
    /// 规范化后是同一个目录（停用的库会重新启用）
    Reuse { id: i64, enabled: bool },
    /// 与已启用的库互为父子目录
    Overlap(String),
    /// 可以新建
    New,
}

/// 判断新目录是否与已有库重复或重叠。
///
/// 父目录与子目录同时挂载时，同一文件会按两个库各入库一次 ——
/// 录音身份是 `(library_id, raw_file_path)`，于是重复转写、重复花钱。
fn library_conflict(
    conn: &rusqlite::Connection,
    normalized: &Path,
) -> Result<LibraryConflict, AppError> {
    library_conflict_for(conn, normalized, "audio")
}

/// 按媒体类型判断新目录是否与已有库重复或重叠（录音库与文档库共用）。
fn library_conflict_for(
    conn: &rusqlite::Connection,
    normalized: &Path,
    media_kind: &str,
) -> Result<LibraryConflict, AppError> {
    let kind_label = if media_kind == "document" {
        "文档库"
    } else {
        "录音库"
    };
    let mut stmt = conn
        .prepare("SELECT id, name, path, enabled FROM library WHERE media_kind = ?1 ORDER BY id")
        .map_err(|e| AppError::from(format!("查询{kind_label}失败: {e}")))?;
    let rows = stmt
        .query_map([media_kind], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| AppError::from(format!("查询{kind_label}失败: {e}")))?;

    let mut overlap: Option<String> = None;
    for row in rows {
        let (id, name, raw, enabled) =
            row.map_err(|e| AppError::from(format!("查询{kind_label}失败: {e}")))?;
        let existing = normalized_existing(&raw);
        if existing == normalized {
            return Ok(LibraryConflict::Reuse {
                id,
                enabled: enabled != 0,
            });
        }
        if enabled != 0 && (normalized.starts_with(&existing) || existing.starts_with(normalized)) {
            overlap = Some(if name.trim().is_empty() { raw } else { name });
        }
    }
    Ok(match overlap {
        Some(name) => LibraryConflict::Overlap(name),
        None => LibraryConflict::New,
    })
}

/// [`library_add`] 的数据库部分：同一路径复用（停用的重新启用），否则新建。
///
/// 返回 `(库 id, 是否新建)`。抽出来是为了能单测「重复路径不会插出第二个库」。
///
/// **只在 `media_kind = 'audio'` 范围内查找**：同一个目录可以同时挂成音频库和
/// 文档库（两边扫的文件类型不同，互不干扰），所以路径唯一性实际上是
/// `(path, media_kind)` 唯一，见迁移 12。
fn library_upsert(
    conn: &rusqlite::Connection,
    name: &str,
    path: &str,
    now: i64,
) -> Result<(i64, bool), String> {
    let existing: Option<(i64, i64)> = conn
        .query_row(
            "SELECT id, enabled FROM library WHERE path = ?1 AND media_kind = 'audio'",
            rusqlite::params![path],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("查询录音库失败: {e}"))?;
    if let Some((id, enabled)) = existing {
        if enabled == 0 {
            conn.execute(
                "UPDATE library SET enabled = 1, name = ?1 WHERE id = ?2",
                rusqlite::params![name, id],
            )
            .map_err(|e| format!("重新启用录音库失败: {e}"))?;
        }
        return Ok((id, false));
    }

    conn.execute(
        "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
         VALUES (?1, ?2, 'external', 'audio', 1, ?3)",
        rusqlite::params![name, path, now],
    )
    .map_err(|e| format!("添加录音库失败: {e}"))?;
    Ok((conn.last_insert_rowid(), true))
}

/// 添加外部录音库
#[tauri::command]
fn library_add(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    name: String,
    path: String,
) -> Result<i64, AppError> {
    // 先规范化再入库：消除大小写 / 尾部分隔符 / 符号链接差异，并要求确实是目录。
    let p = normalize_library_path(&path)?;
    // 空名字落成目录名：列表里出现一行空白，用户根本认不出是哪个库
    let name = {
        let n = name.trim();
        if n.is_empty() {
            p.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "未命名库".to_string())
        } else {
            n.to_string()
        }
    };
    let now = chrono::Utc::now().timestamp();
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    // 同一路径只允许一个库；父目录与子目录也不能同时挂载，
    // 否则同一批文件会按两个库入库两次，重复转写、重复花钱。
    match library_conflict(&db, &p)? {
        LibraryConflict::Reuse { id, enabled } => {
            if !enabled {
                db.execute(
                    "UPDATE library SET enabled = 1, name = ?1 WHERE id = ?2",
                    rusqlite::params![name, id],
                )
                .map_err(|e| AppError::from(format!("重新启用录音库失败: {e}")))?;
            }
            drop(db);
            allow_asset_dir(&app, &p);
            return Ok(id);
        }
        LibraryConflict::Overlap(other) => {
            return Err(AppError::new(
                "library.pathOverlap",
                format!("该目录与已启用的录音库「{other}」重叠"),
            )
            .param("name", other));
        }
        LibraryConflict::New => {}
    }
    let path = p.display().to_string();
    let (id, _created) = library_upsert(&db, &name, &path, now)?;
    drop(db);
    allow_asset_dir(&app, &p);
    Ok(id)
}

/// 移除录音库（保留已入库记录，标记来源目录已卸载）
#[tauri::command]
fn library_remove(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    library_remove_impl(&db, id)
}

/// [`library_remove`] 的数据库部分（不持 `State`，便于单测）。
///
/// 只停用音频库：同一路径可以同时挂音频库和文档库（唯一键是
/// `(path, media_kind)`），按路径停用但不限 media_kind 会把文档库一起停掉。
/// 也不清 `recording.library_id`：记录身份是 `(library_id, raw_file_path)`，
/// 置 NULL 会让重新启用后的扫描找不到原记录，同一文件被当成新录音再入库一次。
fn library_remove_impl(conn: &rusqlite::Connection, id: i64) -> Result<(), AppError> {
    // 老版本可能给同一路径插了多行：只停用一行会留下「另一个还启用的同路径库」。
    // 按路径一次性全部停用；仅限音频库，且仅当传入的 id 本身是音频库。
    let path: Option<String> = conn
        .query_row(
            "SELECT path FROM library WHERE id = ?1 AND media_kind = 'audio'",
            rusqlite::params![id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("查询录音库失败: {e}"))?;
    let Some(path) = path else {
        return Ok(());
    };
    // library_id 保留；library.enabled=0 标记卸载
    conn.execute(
        "UPDATE library SET enabled = 0 WHERE path = ?1 AND media_kind = 'audio'",
        rusqlite::params![path],
    )
    .map_err(|e| format!("移除录音库失败: {e}"))?;
    Ok(())
}

/// 扫描录音库（阻塞线程池：大目录 stat + 哈希不能卡 UI）
#[tauri::command]
async fn library_scan(app: tauri::AppHandle, id: i64) -> Result<ScanSummary, AppError> {
    run_blocking(app, move |state| library_scan_impl(state, id)).await
}

/// [`library_scan`] 的实现（不持 `State`，便于单测与后台线程调用）
fn library_scan_impl(state: &AppState, id: i64) -> Result<ScanSummary, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    let path: Option<String> = db
        .query_row(
            // 只认音频库：文档库有独立的扫描入口，混着扫会把 .md 当音频去探时长
            "SELECT path FROM library WHERE id = ?1 AND media_kind = 'audio'",
            rusqlite::params![id],
            |r| r.get(0),
        )
        .ok();
    let path = path.ok_or_else(|| {
        AppError::new("library.notFound", "录音库不存在").param("id", id.to_string())
    })?;
    drop(db);

    let summary = {
        // 扫描器内部只在「查已有记录 / 写回结果」时取短锁；
        // 遍历目录与算哈希都在锁外，扫描期间列表与任务轮询照常可用。
        let scanner = library::scan::Scanner::new(state.db.as_ref())
            .with_auto_asr(state.config().tasks.auto_asr);
        scanner.scan_library(
            id,
            std::path::Path::new(&path),
            state.config().scan.recursive,
        )?
    };

    // 更新扫描时间
    {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        db.execute(
            "UPDATE library SET last_scan_at = ?1, last_error = ?2 WHERE id = ?3",
            rusqlite::params![
                chrono::Utc::now().timestamp(),
                if summary.errors.is_empty() {
                    None
                } else {
                    Some(summary.errors.join("; "))
                },
                id
            ],
        )
        .map_err(|e| format!("更新扫描状态失败: {e}"))?;
    }

    // 扫描器只把任务写进 `task_queue` 表，**不接触派发通道**。
    // 不在这里补一次派发，扫到的录音会永远停在 pending。
    let dispatched = state.tasks.redispatch_pending();
    if dispatched > 0 {
        eprintln!("[VoiceDrawer] 扫描后派发 {dispatched} 个待处理任务");
    }

    Ok(summary)
}

/// 启动回收：把「状态还是处理中、但队列里已没有任何任务」的录音按**数据事实**落定。
///
/// 旧版本有若干失败路径只把任务行标失败、不碰录音状态，用户于是永远看到
/// 「处理中」。这里不伪造错误，只按已有数据回填：
/// 有提炼稿 → 已整理（success）；有转写稿 → 已转写（transcribed）；都没有 → 待处理。
///
/// 必须在 `redispatch_pending()` **之前**调用：还在排队的录音有活跃任务行，
/// 不会被动到。
fn settle_stuck_recordings(conn: &rusqlite::Connection) -> Result<usize, String> {
    conn.execute(
        "UPDATE recording
            SET status = CASE
                  WHEN EXISTS (SELECT 1 FROM transcript t
                                WHERE t.recording_uuid = recording.uuid
                                  AND COALESCE(TRIM(t.polished_text),'') <> '') THEN 'success'
                  WHEN EXISTS (SELECT 1 FROM transcript t
                                WHERE t.recording_uuid = recording.uuid
                                  AND COALESCE(TRIM(t.raw_asr_text),'') <> '') THEN 'transcribed'
                  ELSE 'pending'
                END,
                updated_at = ?1
          WHERE status = 'processing'
            AND NOT EXISTS (SELECT 1 FROM task_queue q
                             WHERE q.recording_uuid = recording.uuid
                               AND q.status IN ('pending','running','suspended'))",
        rusqlite::params![chrono::Utc::now().timestamp()],
    )
    .map_err(|e| format!("回收卡住的录音失败: {e}"))
}

/// 录音库「开始」：扫描全部已启用目录 → 把尚未转写的录音排进 ASR 队列，
/// 并把上次「停止」时挂起的转写任务恢复。
///
/// 这不是后台定时轮询，只在用户点「开始」时跑一次。
///
/// 判断「待处理」不看入库时间，而看**有没有转写文本、有没有活跃任务**：
/// 这样「只入库没转写」「转写失败过」「文件内容变过」的都会重新排上，
/// 已经转写完的不动，正在转写的也不会被重复排队。
#[tauri::command]
async fn recordings_process(app: tauri::AppHandle) -> Result<ProcessSummary, AppError> {
    run_blocking(app, recordings_process_impl)
        .await
        .map_err(AppError::from)
}

/// 列出已启用的**音频库**（文档库拥有独立扫描入口，不能混入录音处理流程）。
fn audio_library_roots(db: &rusqlite::Connection) -> Result<Vec<(i64, String)>, String> {
    let mut stmt = db
        .prepare(
            "SELECT id, path FROM library WHERE enabled = 1 AND media_kind = 'audio' ORDER BY id",
        )
        .map_err(|e| format!("查询录音库失败: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("查询录音库失败: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

/// 找出「没有有效转写文本、也没有活跃 ASR 任务」且**未被忽略**的录音。
fn pending_asr_candidates(db: &rusqlite::Connection) -> Result<Vec<(String, String)>, String> {
    let mut stmt = db
        .prepare(
            "SELECT r.uuid, r.raw_file_path FROM recording r
             LEFT JOIN transcript t ON t.recording_uuid = r.uuid
             WHERE r.status <> 'missing'
               AND r.ignored = 0
               AND (
                     t.raw_asr_text IS NULL OR TRIM(t.raw_asr_text) = ''
                     -- 文件内容已变：转写仍停留在旧音频上，必须重新排队
                     OR t.asr_source_hash IS NULL
                     OR t.asr_source_hash <> r.content_hash
                   )
               AND NOT EXISTS (
                   SELECT 1 FROM task_queue q
                   WHERE q.recording_uuid = r.uuid AND q.task_type = 'asr'
                     AND q.status IN ('pending','running','suspended')
               )
             ORDER BY r.created_at ASC",
        )
        .map_err(|e| format!("查询待处理录音失败: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("查询待处理录音失败: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

/// [`recordings_process`] 的实现（扫描 + 入队，不能在主线程跑）
fn recordings_process_impl(state: &AppState) -> Result<ProcessSummary, String> {
    let cfg = state.config();

    // ── 1. 扫描所有已启用的音频库目录（只入库，不在这里排队）──
    let libs: Vec<(i64, String)> = {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        audio_library_roots(&db)?
    };

    let mut summary = ProcessSummary {
        libraries: libs.len(),
        ..Default::default()
    };
    let now = chrono::Utc::now().timestamp();

    for (id, path) in libs {
        let scanned = {
            library::scan::Scanner::new(state.db.as_ref())
                .with_auto_asr(cfg.tasks.auto_asr)
                .scan_library(id, std::path::Path::new(&path), cfg.scan.recursive)
        };

        let lib_errors = match scanned {
            Ok(s) => {
                summary.scanned += s.scanned;
                summary.added += s.added;
                summary.changed += s.changed;
                s.errors
            }
            Err(e) => vec![e],
        };

        {
            let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            db.execute(
                "UPDATE library SET last_scan_at = ?1, last_error = ?2 WHERE id = ?3",
                rusqlite::params![
                    now,
                    if lib_errors.is_empty() {
                        None
                    } else {
                        Some(lib_errors.join("; "))
                    },
                    id
                ],
            )
            .map_err(|e| format!("更新扫描状态失败: {e}"))?;
        }
        if !lib_errors.is_empty() {
            summary
                .errors
                .push(format!("{path}: {}", lib_errors.join("; ")));
        }
    }

    // ── 2. 找出「没有转写文本、也没有活跃 ASR 任务」的未忽略录音 ──
    let candidates: Vec<(String, String)> = {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        pending_asr_candidates(&db)?
    };

    // ── 3. 入队 ──
    {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        for (uuid, raw_path) in candidates {
            if !std::path::Path::new(&raw_path).is_file() {
                // 文件已被移走/删除：标成「已丢失」，界面显示并提供删除。
                // 不再逐条写进错误列表 —— 同一条记录每次「开始」都报一次，
                // 用户只会看到永远清不掉的错误横幅。
                db.execute(
                    "UPDATE recording SET status = 'missing', updated_at = ?1 WHERE uuid = ?2",
                    rusqlite::params![now, uuid],
                )
                .map_err(|e| format!("标记文件丢失失败: {e}"))?;
                continue;
            }
            let inserted = db
                .execute(
                    "INSERT OR IGNORE INTO task_queue
                     (recording_uuid, task_type, stage, status, created_at, updated_at)
                     VALUES (?1, 'asr', 'asr', 'pending', ?2, ?2)",
                    rusqlite::params![uuid, now],
                )
                .map_err(|e| format!("任务入队失败: {e}"))?;
            if inserted > 0 {
                // 重新排队后回到「待处理」：失败过的录音不该继续挂红，
                // 内容已变但状态还停在 success 的也要落回 pending —— `run_asr`
                // 见到 success 会直接跳过，不重置就永远跑不到新内容。
                db.execute(
                    "UPDATE recording SET status = 'pending', error_msg = NULL, updated_at = ?1
                     WHERE uuid = ?2",
                    rusqlite::params![now, uuid],
                )
                .map_err(|e| format!("重置录音状态失败: {e}"))?;
                summary.enqueued += 1;
            } else {
                summary.already_queued += 1;
            }
        }
    }

    // ── 4. 恢复之前被「停止」暂停的转写任务 ──
    //
    // 「开始」是转写任务池的总开关：除了把新录音入队，还要把上次停止时
    // 挂起的任务放回队列，否则用户会看到「点了开始却不动」。
    let resumed = state.tasks.resume_suspended_asr().unwrap_or(0);

    // 任务行只是写进了表，派发通道要单独补一次（同 `library_scan`）
    let dispatched = state.tasks.redispatch_pending();
    eprintln!(
        "[VoiceDrawer] 开始转写：扫描 {} 个库 / {} 个文件，新增 {}，转写入队 {}，恢复 {}，派发 {}",
        summary.libraries, summary.scanned, summary.added, summary.enqueued, resumed, dispatched
    );

    Ok(summary)
}

/// 录音库「停止」：暂停所有排队中的转写任务。
///
/// 正在执行的那一条不会被打断（whisper 子进程没有协作式取消协议），
/// 跑完后队列自然停下。返回本次暂停的任务数。
#[tauri::command]
fn recordings_stop(state: State<'_, AppState>) -> Result<usize, AppError> {
    state.tasks.suspend_pending_asr().map_err(AppError::from)
}

/// 列出录音
#[tauri::command]
fn recording_list(state: State<'_, AppState>) -> Result<Vec<RecordingItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    recording_list_impl(&db)
}

/// `recording_list` 的数据库部分（不持 `State`，便于单测）。
fn recording_list_impl(db: &rusqlite::Connection) -> Result<Vec<RecordingItem>, AppError> {
    // 转写 / 整理各自的最新任务状态：两者是独立环节，列表要能分别显示，
    // 否则「已转写、待整理」只能看到汇总状态，用户无从判断卡在哪一步。
    let mut stmt = db
        .prepare(
            "SELECT r.uuid, r.raw_file_path, r.archive_file_path, r.source_type, r.duration,
                    r.record_mode, r.status, r.error_msg, r.location, r.topic, r.speakers,
                    r.created_at, r.updated_at, t.title,
                    (SELECT status FROM task_queue
                      WHERE recording_uuid = r.uuid AND task_type = 'asr'
                      ORDER BY id DESC LIMIT 1),
                    (SELECT status FROM task_queue
                      WHERE recording_uuid = r.uuid AND task_type = 'llm'
                      ORDER BY id DESC LIMIT 1),
                    (t.raw_asr_text IS NOT NULL AND TRIM(t.raw_asr_text) <> ''),
                    t.uuid,
                    r.archive_error,
                    COALESCE(t.asr_engine, r.asr_engine),
                    COALESCE(t.asr_model, r.asr_model)
             FROM recording r
             LEFT JOIN transcript t ON t.recording_uuid = r.uuid
             WHERE r.ignored = 0
             ORDER BY r.created_at DESC",
        )
        .map_err(|e| database_query_error("准备录音列表查询", e))?;
    let rows = stmt
        .query_map([], |r| {
            let raw_file_path: String = r.get(1)?;
            let file_type = file_type_of(&raw_file_path);
            Ok(RecordingItem {
                uuid: r.get(0)?,
                title: r.get(13)?,
                raw_file_path,
                file_type,
                archive_file_path: r.get(2)?,
                archive_error: r.get(18)?,
                source_type: r.get(3)?,
                asr_engine: r.get(19)?,
                asr_model: r.get(20)?,
                duration: r.get(4)?,
                record_mode: r.get(5)?,
                status: r.get(6)?,
                error_msg: r.get(7)?,
                asr_status: r.get(14)?,
                llm_status: r.get(15)?,
                has_transcript: r.get(16)?,
                transcript_uuid: r.get(17)?,
                location: r.get(8)?,
                topic: r.get(9)?,
                speakers: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })
        .map_err(|e| database_query_error("查询录音列表", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取录音列表行", e))
}

/// `recording_delete` 的数据库部分（不持 `State`，便于单测）。
///
/// 这些表没有外键指向 recording，删录音不会自动清理，必须显式处理：
/// - `tag_rel`：否则标签关联变成孤儿，按标签筛选会数到不存在的录音
/// - `task_queue`：否则任务池里留着一条永远跑不了的记录
///
/// 文稿按 PRD 保留（`recording_uuid` 由外键置 NULL），知识库块跟着文稿走。
fn recording_delete_impl(conn: &mut rusqlite::Connection, uuid: &str) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("删除录音失败: {e}"))?;
    tx.execute(
        "DELETE FROM tag_rel WHERE target_type = 'recording' AND target_uuid = ?1",
        rusqlite::params![uuid],
    )
    .map_err(|e| format!("删除录音标签失败: {e}"))?;
    tx.execute(
        "DELETE FROM task_queue WHERE recording_uuid = ?1",
        rusqlite::params![uuid],
    )
    .map_err(|e| format!("删除录音任务失败: {e}"))?;
    tx.execute(
        "DELETE FROM recording WHERE uuid = ?1",
        rusqlite::params![uuid],
    )
    .map_err(|e| format!("删除录音失败: {e}"))?;
    tx.commit().map_err(|e| format!("删除录音失败: {e}"))?;
    Ok(())
}

/// 删除录音
///
/// 顺序固定为「先删库、后删文件」：删库失败时文件原样保留（可重试），
/// 不会出现「文件没了但记录还在」；删库成功后再尽力删文件，失败项作为
/// 警告返回给界面（记录已删、磁盘残留，用户可手动清理）。
#[tauri::command]
async fn recording_delete(
    app: tauri::AppHandle,
    uuid: String,
    delete_file: bool,
) -> Result<Vec<String>, AppError> {
    run_blocking(app, move |state| {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let result = recycle::delete_recording(&mut db, &uuid, delete_file).map_err(AppError::from);
        drop(db);
        if result.is_ok() {
            if let Some(pipeline) = state.pipeline.get() {
                pipeline.clear_chunk_cache_for_recording(&uuid);
            }
        }
        result
    })
    .await
}

/// 录音「移除 / 恢复」：软隐藏，**不动磁盘文件**。
///
/// - `ignored = true`：从录音列表隐藏，进「忽略文件清单」；
/// - `ignored = false`：恢复显示。
///
/// 为什么用标记而不是删行：记录身份是 `(library_id, raw_file_path)`，
/// 删行之后下次扫描会把这个文件当成新文件重新入库，用户「移除」了又冒出来。
/// 保留行 + `ignored` 标记，扫描认得它、不会再入库。
#[tauri::command]
fn recording_ignore(
    state: State<'_, AppState>,
    uuid: String,
    ignored: bool,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    let n = db
        .execute(
            "UPDATE recording SET ignored = ?2, updated_at = unixepoch() WHERE uuid = ?1",
            rusqlite::params![uuid, if ignored { 1 } else { 0 }],
        )
        .map_err(|e| AppError::from(format!("更新录音忽略状态失败: {e}")))?;
    if n == 0 {
        return Err(AppError::new("recording.notFound", "录音不存在").param("uuid", uuid));
    }
    Ok(())
}

/// 文稿「移除 / 恢复」：软隐藏，**不动磁盘文件**（与 `recording_ignore` 同构）。
///
/// 对 `source = document` 的扫描文档与 `source = recording` 的转写产物一视同仁
/// （D5：同一张表里点「移除」不该按来源报错）。被忽略的文稿从文稿库 / 纪要库
/// 列表、全文检索、知识库索引里一并消失；扫描认得它（`ignored` 行仍按路径匹配），
/// 不会重新入库。
#[tauri::command]
fn transcript_ignore(
    state: State<'_, AppState>,
    uuid: String,
    ignored: bool,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    let n = db
        .execute(
            "UPDATE transcript SET ignored = ?2, updated_at = unixepoch() WHERE uuid = ?1",
            rusqlite::params![uuid, if ignored { 1 } else { 0 }],
        )
        .map_err(|e| AppError::from(format!("更新文稿忽略状态失败: {e}")))?;
    if n == 0 {
        return Err(AppError::new("transcript.notFound", "文稿不存在").param("uuid", uuid));
    }
    Ok(())
}

/// 列出被「移除」的文稿 —— 文稿库「文件夹管理 → 忽略清单」用。
///
/// 不按库过滤：录音转写产物的 `library_id` 为 NULL，按库查会把它们漏掉；
/// 文稿库列表本来就是混排的，忽略清单也应当是全量的。
#[tauri::command]
fn transcript_ignored_list(
    state: State<'_, AppState>,
) -> Result<Vec<types::IgnoredTranscriptItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    let mut stmt = db
        .prepare(
            "SELECT t.uuid, t.title, t.source,
                    COALESCE(t.doc_path, r.raw_file_path, '') AS path,
                    t.created_at
             FROM transcript t
             LEFT JOIN recording r ON r.uuid = t.recording_uuid
             WHERE t.ignored = 1
             ORDER BY t.created_at DESC",
        )
        .map_err(|e| database_query_error("准备忽略文稿查询", e))?;
    let rows = stmt
        .query_map([], |r| {
            let path: String = r.get(3)?;
            Ok(types::IgnoredTranscriptItem {
                uuid: r.get(0)?,
                title: r.get(1)?,
                source: r.get(2)?,
                file_exists: !path.is_empty() && std::path::Path::new(&path).exists(),
                path,
                created_at: r.get(4)?,
            })
        })
        .map_err(|e| database_query_error("查询忽略文稿", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取忽略文稿行", e))
}

/// 列出某个录音库里被「移除」（忽略）的录音 —— 「忽略文件清单」弹层用。
///
/// 只返回 `ignored = 1` 的行；`file_exists` 让界面能区分「文件还在」
/// 与「用户已在资源管理器里删掉了」（后者恢复后也会显示为缺失）。
#[tauri::command]
fn library_ignored_list(
    state: State<'_, AppState>,
    library_id: i64,
) -> Result<Vec<types::IgnoredRecordingItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    let mut stmt = db
        .prepare(
            "SELECT r.uuid, t.title, r.raw_file_path, r.duration, r.created_at, r.error_msg
             FROM recording r
             LEFT JOIN transcript t ON t.recording_uuid = r.uuid
             WHERE r.library_id = ?1 AND r.ignored = 1
             ORDER BY r.created_at DESC",
        )
        .map_err(|e| database_query_error("准备忽略录音查询", e))?;
    let rows = stmt
        .query_map(rusqlite::params![library_id], |r| {
            let path: String = r.get(2)?;
            Ok(types::IgnoredRecordingItem {
                uuid: r.get(0)?,
                title: r.get(1)?,
                raw_file_path: path.clone(),
                duration: r.get(3)?,
                created_at: r.get(4)?,
                file_exists: std::path::Path::new(&path).is_file(),
                error_msg: r.get(5)?,
            })
        })
        .map_err(|e| database_query_error("查询忽略录音", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取忽略录音行", e))
}

/// 该录音是否已有**正在执行**的某类任务；有则返回任务 id。
///
/// 手动入口先查这个：队列本身是幂等的（存在活跃任务就复用），但**不能连带重置录音状态** ——
/// 否则界面会同时显示「处理中」（任务）与「待处理」（录音），用户以为点了两次。
fn active_task_id(
    state: &State<'_, AppState>,
    uuid: &str,
    task_type: TaskType,
) -> Result<Option<i64>, String> {
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    db.query_row(
        "SELECT id FROM task_queue
         WHERE recording_uuid = ?1 AND task_type = ?2 AND status = 'running'
         ORDER BY id DESC LIMIT 1",
        rusqlite::params![uuid, task_type.as_str()],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("查询任务失败: {e}"))
}

/// 把录音状态重置为「待处理」，清掉上次的错误。
///
/// 转写 / 重新处理两个手动入口都要先做这一步：
/// 流水线里「已是 success 就跳过」的短路只对自动流程成立，
/// 用户显式点按钮时不能什么都不做。
fn reset_recording_status(state: &State<'_, AppState>, uuid: &str) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    db.execute(
        "UPDATE recording SET status = 'pending', error_msg = NULL, updated_at = ?1 WHERE uuid = ?2",
        rusqlite::params![chrono::Utc::now().timestamp(), uuid],
    )
    .map_err(|e| format!("重置录音状态失败: {e}"))?;
    Ok(())
}

/// 记录「转写后整理」要用的模板（None = 默认）。转写阶段文稿可能尚未创建，
/// 先记在录音上；pipeline 写入/更新文稿时复制到 `transcript.template_id`。
fn set_recording_templates(
    state: &State<'_, AppState>,
    uuid: &str,
    summarize_template_id: Option<i64>,
    asr_template_id: Option<i64>,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    db.execute(
        "UPDATE recording SET summarize_template_id = ?1, asr_template_id = ?2 WHERE uuid = ?3",
        rusqlite::params![summarize_template_id, asr_template_id, uuid],
    )
    .map_err(|e| format!("保存模板选择失败: {e}"))?;
    Ok(())
}

/// 只做转写：入队 ASR，不接整理。
#[tauri::command]
fn recording_transcribe(
    state: State<'_, AppState>,
    uuid: String,
    template_id: Option<i64>,
    asr_template_id: Option<i64>,
) -> Result<i64, AppError> {
    if let Some(id) = active_task_id(&state, &uuid, TaskType::Asr)? {
        return Ok(id);
    }
    reset_recording_status(&state, &uuid)?;
    set_recording_templates(&state, &uuid, template_id, asr_template_id).map_err(AppError::from)?;
    state
        .tasks
        .enqueue(&uuid, TaskType::Asr, None)
        .map_err(AppError::from)
        .and_then(|id| resume_if_suspended(&state, id))
}

/// 只做整理：入队 LLM，要求已有可整理的文本。
///
/// 「可整理」= 转写稿或编辑稿至少一个非空 —— 与流水线里的取文本规则保持一致，
/// 否则会出现「文稿里有字，点整理却说没有文本」的矛盾。
#[tauri::command]
fn recording_summarize(
    state: State<'_, AppState>,
    uuid: String,
    template_id: Option<i64>,
) -> Result<i64, AppError> {
    // 手动整理是唯一会「当场报错」的入口：自动整理在流水线里已静默跳过。
    if !state.config().llm.enabled {
        return Err(AppError::new("llm.disabled", "LLM 已在模型设置中停用"));
    }
    {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let has_text: Option<bool> = db
            .query_row(
                "SELECT COALESCE(NULLIF(TRIM(raw_asr_text),''),
                                 NULLIF(TRIM(edit_content),'')) IS NOT NULL
                 FROM transcript WHERE recording_uuid = ?1",
                rusqlite::params![uuid],
                |r| r.get(0),
            )
            .ok();
        if !has_text.unwrap_or(false) {
            return Err(AppError::new(
                "transcript.noText",
                "还没有可整理的文本，请先执行转写",
            ));
        }
        // 记录本次选择的模板（None = 用默认模板）；流水线执行时读取
        db.execute(
            "UPDATE transcript SET template_id = ?1 WHERE recording_uuid = ?2",
            rusqlite::params![template_id, uuid],
        )
        .map_err(|e| AppError::from(format!("保存模板选择失败: {e}")))?;
    }
    state
        .tasks
        .enqueue(&uuid, TaskType::Llm, Some("summarize"))
        .map_err(AppError::from)
}

/// 重新转写录音：清空上一次结果后重新入队 ASR。
///
/// 录音库只负责转写；整理属于原稿库的动作。`stage = None` 表示走常规
/// ASR 流程，是否自动接整理仍由配置里的自动整理开关决定。
#[tauri::command]
fn recording_reprocess(
    state: State<'_, AppState>,
    uuid: String,
    template_id: Option<i64>,
    asr_template_id: Option<i64>,
) -> Result<i64, AppError> {
    if let Some(id) = active_task_id(&state, &uuid, TaskType::Asr)? {
        return Ok(id);
    }
    reset_recording_status(&state, &uuid)?;
    set_recording_templates(&state, &uuid, template_id, asr_template_id).map_err(AppError::from)?;
    state
        .tasks
        .enqueue(&uuid, TaskType::Asr, None)
        .map_err(AppError::from)
        .and_then(|id| resume_if_suspended(&state, id))
}

/// 手动「转写 / 重新转写」命中已有 suspended 任务时是显式要继续：
/// 队列的 enqueue 本着「暂停由用户决定」不会自动恢复，这里补上恢复动作。
/// pending 直接由 enqueue 派发，running 已在上游短路。
fn resume_if_suspended(state: &State<'_, AppState>, id: i64) -> Result<i64, AppError> {
    let suspended = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.query_row(
            "SELECT status = 'suspended' FROM task_queue WHERE id = ?1",
            rusqlite::params![id],
            |r| r.get::<_, bool>(0),
        )
        .optional()
        .map_err(|e| AppError::from(format!("查询任务状态失败: {e}")))?
        .unwrap_or(false)
    };
    if suspended {
        state.tasks.resume(id)?;
    }
    Ok(id)
}

// ─────────────────────────── 文稿 ───────────────────────────

/// 统计非空白字符数。中文一个字算 1，空格 / 换行不计入。
fn count_chars(text: &str) -> i64 {
    text.chars().filter(|c| !c.is_whitespace()).count() as i64
}

/// 列表展示用的具体文件类型（小写扩展名，不含点）。
/// 只读路径最后一段，不读文件内容、不探测 MIME；没有扩展名时为空串。
fn file_type_of(path: &str) -> String {
    crate::docs::extension_of(std::path::Path::new(path))
}

/// 文稿列表展示用的文件类型。
///
/// 扫描入库的文档保留源文件扩展名；录音转写产物和新建文稿没有独立的源文档文件，
/// 在应用内以 Markdown 编辑与导出，统一显示 `md`，不再借用关联录音（mp4/wav）的扩展名。
fn transcript_file_type(source: &str, doc_path: Option<&str>) -> String {
    if source == "document" {
        file_type_of(doc_path.unwrap_or(""))
    } else {
        "md".to_string()
    }
}

/// 详情与列表共用同一口径；文档取 doc_path，转写产物与新建文稿固定为 Markdown。
fn transcript_file_type_by_uuid(db: &rusqlite::Connection, uuid: &str) -> rusqlite::Result<String> {
    let (source, doc_path): (String, Option<String>) = db.query_row(
        "SELECT source, doc_path FROM transcript WHERE uuid = ?1",
        rusqlite::params![uuid],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(transcript_file_type(&source, doc_path.as_deref()))
}

/// 按编辑器加载优先级取正文：编辑稿 → 提炼稿 → 原始 ASR。
///
/// 用 `is_empty()` 而不是 `trim().is_empty()`，与前端 `a || b || c`
/// 的语义严格一致：纯空白也算「有内容」。
fn display_text<'a>(edit: &'a str, polished: Option<&'a str>, raw: Option<&'a str>) -> &'a str {
    if !edit.is_empty() {
        edit
    } else if let Some(p) = polished.filter(|p| !p.is_empty()) {
        p
    } else {
        raw.unwrap_or("")
    }
}

/// 列出文稿（数据库部分，便于单测）
fn transcript_list_impl(db: &rusqlite::Connection) -> Result<Vec<TranscriptItem>, AppError> {
    let mut stmt = db
        .prepare(
            "SELECT t.uuid, t.recording_uuid, t.title, t.edit_content, t.polished_text,
                    t.created_at, t.updated_at,
                    (SELECT status FROM task_queue
                      WHERE recording_uuid = t.recording_uuid AND task_type = 'asr'
                      ORDER BY id DESC LIMIT 1),
                    (SELECT status FROM task_queue
                      WHERE recording_uuid = t.recording_uuid AND task_type = 'llm'
                      ORDER BY id DESC LIMIT 1),
                    t.raw_asr_text, t.source, t.template_id, t.doc_path,
                    t.asr_engine, t.asr_model
             FROM transcript t
             WHERE t.ignored = 0 ORDER BY t.updated_at DESC",
        )
        .map_err(|e| database_query_error("准备文稿列表查询", e))?;
    let rows = stmt
        .query_map([], |r| {
            let edit: String = r.get(3)?;
            let polished: Option<String> = r.get(4)?;
            let raw: Option<String> = r.get(9)?;
            let source: String = r.get(10)?;
            let doc_path: Option<String> = r.get(12)?;
            let file_type = transcript_file_type(&source, doc_path.as_deref());
            Ok(TranscriptItem {
                uuid: r.get(0)?,
                recording_uuid: r.get(1)?,
                source,
                asr_engine: r.get(13)?,
                asr_model: r.get(14)?,
                title: r.get(2)?,
                file_type,
                edited: !edit.is_empty() && polished.as_deref() != Some(edit.as_str()),
                // 「提炼库」按这个字段筛行：有提炼稿才算整理过
                has_polished: polished
                    .as_deref()
                    .map(|p| !p.trim().is_empty())
                    .unwrap_or(false),
                asr_status: r.get(7)?,
                llm_status: r.get(8)?,
                char_count: count_chars(display_text(&edit, polished.as_deref(), raw.as_deref())),
                refined_char_count: count_chars(polished.as_deref().unwrap_or("")),
                template_id: r.get(11)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| database_query_error("查询文稿列表", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取文稿列表行", e))
}

/// 列出文稿
#[tauri::command]
fn transcript_list(state: State<'_, AppState>) -> Result<Vec<TranscriptItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    transcript_list_impl(&db)
}

/// 取文稿详情
#[tauri::command]
fn transcript_get(state: State<'_, AppState>, uuid: String) -> Result<TranscriptDetail, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    let row: Option<(
        i64,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
        String,
        i64,
        i64,
        Option<String>,
        String,
        Option<i64>,
        Option<String>,
        Option<String>,
    )> = db
        .query_row(
            "SELECT id, recording_uuid, title, raw_asr_text, polished_text, edit_content,
                    created_at, updated_at, edit_base_hash, source, template_id,
                    asr_engine, asr_model
             FROM transcript WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                    r.get(8)?,
                    r.get(9)?,
                    r.get(10)?,
                    r.get(11)?,
                    r.get(12)?,
                ))
            },
        )
        .ok();

    let (
        _id,
        recording_uuid,
        title,
        raw_asr_text,
        polished_text,
        edit_content,
        created_at,
        updated_at,
        edit_base_hash,
        source,
        template_id,
        asr_engine,
        asr_model,
    ) = row.ok_or_else(|| AppError::new("transcript.notFound", "文稿不存在"))?;
    let file_type = transcript_file_type_by_uuid(&db, &uuid)
        .map_err(|e| database_query_error("读取文稿文件类型", e))?;

    let mut segs_stmt = db
        .prepare(
            "SELECT idx, start_ms, end_ms, speaker, speaker_name, text
             FROM transcript_segment WHERE transcript_uuid = ?1 ORDER BY idx",
        )
        .map_err(|e| format!("查询段落失败: {e}"))?;
    let segments: Vec<TranscriptSegment> = segs_stmt
        .query_map(rusqlite::params![uuid], |r| {
            Ok(TranscriptSegment {
                idx: r.get(0)?,
                start_ms: r.get(1)?,
                end_ms: r.get(2)?,
                speaker: r.get(3)?,
                speaker_name: r.get(4)?,
                text: r.get(5)?,
            })
        })
        .map_err(|e| format!("查询段落失败: {e}"))?
        .filter_map(|r| r.ok())
        .collect();
    drop(segs_stmt);

    let (asr_status, llm_status) = match &recording_uuid {
        Some(rec) => {
            let latest = |task_type: &str| -> Option<String> {
                db.query_row(
                    "SELECT status FROM task_queue
                     WHERE recording_uuid = ?1 AND task_type = ?2
                     ORDER BY id DESC LIMIT 1",
                    rusqlite::params![rec, task_type],
                    |r| r.get(0),
                )
                .ok()
            };
            (latest("asr"), latest("llm"))
        }
        None => (None, None),
    };

    // 字数与列表口径一致：原稿看编辑器实际内容，纪要只看提炼稿
    let char_count = count_chars(display_text(
        &edit_content,
        polished_text.as_deref(),
        raw_asr_text.as_deref(),
    ));
    let refined_char_count = count_chars(polished_text.as_deref().unwrap_or(""));

    Ok(TranscriptDetail {
        item: TranscriptItem {
            uuid,
            recording_uuid,
            source,
            asr_engine,
            asr_model,
            title,
            file_type,
            edited: !edit_content.is_empty()
                && polished_text.as_deref() != Some(edit_content.as_str()),
            has_polished: polished_text
                .as_deref()
                .map(|p| !p.trim().is_empty())
                .unwrap_or(false),
            asr_status,
            llm_status,
            char_count,
            refined_char_count,
            template_id,
            created_at,
            updated_at,
        },
        raw_asr_text: raw_asr_text.clone(),
        polished_text,
        edit_content,
        edit_base_stale: match edit_base_hash.as_deref() {
            // 空哈希 = 保存时还没有转写，不算「基于旧转写」，不误报
            Some(h) if !h.is_empty() => h != crate::kb::rag::source_hash(raw_asr_text.as_deref()),
            _ => false,
        },
        segments,
    })
}

/// 把一条文稿重新写入全文索引。
///
/// 索引范围是 **PRD §3.9.2 要求的「ASR 原文 + 编辑稿 + 标题」**：
/// 正文把编辑稿、提炼稿、原文拼接（去重），标题单列。只索引其中一处会让
/// 另外两处的独有词搜不到 —— 整理完成后原文里的细节仍然必须可检索。
fn reindex_transcript(db: &rusqlite::Connection, uuid: &str) -> Result<(), String> {
    let row: Option<(i64, String, String, String, String)> = db
        .query_row(
            "SELECT id, title,
                    COALESCE(edit_content, ''),
                    COALESCE(polished_text, ''),
                    COALESCE(raw_asr_text, '')
             FROM transcript WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()
        .map_err(|e| format!("查询文稿索引信息失败: {e}"))?;

    if let Some((id, title, edit, polished, raw)) = row {
        let body = search::compose_index_body(&edit, &polished, &raw);
        search::Searcher::new(db).index_transcript(id, &title, &body)?;
    }
    Ok(())
}

/// 保存文稿编辑内容
#[tauri::command]
fn transcript_save(
    state: State<'_, AppState>,
    uuid: String,
    content: String,
) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    // 记录这份手稿是基于哪一版转写写的；转写以后再变，编辑器据此提示过期，
    // 但不会自动覆盖用户写的字。
    let raw: Option<String> = db
        .query_row(
            "SELECT raw_asr_text FROM transcript WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("查询文稿失败: {e}"))?;
    let base_hash = crate::kb::rag::source_hash(raw.as_deref());
    db.execute(
        "UPDATE transcript
            SET edit_content = ?1, edit_base_hash = ?2, updated_at = ?3
          WHERE uuid = ?4",
        rusqlite::params![content, base_hash, chrono::Utc::now().timestamp(), uuid],
    )
    .map_err(|e| format!("保存文稿失败: {e}"))?;

    // 更新检索索引（失败不阻塞保存，下次启动自检会补）
    let _ = reindex_transcript(&db, &uuid);
    Ok(())
}

/// 重命名文稿
#[tauri::command]
fn transcript_rename(
    state: State<'_, AppState>,
    uuid: String,
    title: String,
) -> Result<(), AppError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::new("transcript.emptyTitle", "标题不能为空"));
    }
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    db.execute(
        "UPDATE transcript SET title = ?1, updated_at = ?2 WHERE uuid = ?3",
        rusqlite::params![title, chrono::Utc::now().timestamp(), uuid],
    )
    .map_err(|e| format!("重命名失败: {e}"))?;
    let _ = reindex_transcript(&db, &uuid);
    Ok(())
}

/// [`transcript_delete`] 的数据库部分（不持 `State`，便于单测）。
///
/// 清理范围：FTS 索引、知识库块与索引状态、标签关联；若它关联的录音因此
/// 没有任何文稿了，把录音状态回收成 `pending` —— 否则录音库会一直显示
/// 「已转写」，用户点重新转写才发现没有稿子。
fn transcript_delete_impl(conn: &mut rusqlite::Connection, uuid: &str) -> Result<(), String> {
    let row: Option<(i64, Option<String>)> = conn
        .query_row(
            "SELECT id, recording_uuid FROM transcript WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("查询文稿失败: {e}"))?;
    let Some((id, recording_uuid)) = row else {
        return Ok(());
    };

    let tx = conn
        .transaction()
        .map_err(|e| format!("删除文稿失败: {e}"))?;
    // 向量表不随外键级联：必须先按维度删掉块对应的向量，再删 kb_chunk / kb_doc_state。
    kb::store::remove_transcript(&tx, uuid).map_err(|e| format!("清理知识库索引失败: {e}"))?;
    // 索引是独立内容表，不会随外键级联删除，必须显式移除。
    search::Searcher::new(&tx)
        .remove_transcript(id)
        .map_err(|e| format!("清理全文索引失败: {e}"))?;
    tx.execute(
        "DELETE FROM tag_rel WHERE target_type = 'transcript' AND target_uuid = ?1",
        rusqlite::params![uuid],
    )
    .map_err(|e| format!("删除文稿标签失败: {e}"))?;
    tx.execute(
        "DELETE FROM transcript WHERE uuid = ?1",
        rusqlite::params![uuid],
    )
    .map_err(|e| format!("删除文稿失败: {e}"))?;

    if let Some(rec) = recording_uuid {
        let left: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE recording_uuid = ?1",
                rusqlite::params![rec],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if left == 0 {
            tx.execute(
                "UPDATE recording SET status = 'pending', error_msg = NULL, updated_at = ?1
                 WHERE uuid = ?2",
                rusqlite::params![chrono::Utc::now().timestamp(), rec],
            )
            .map_err(|e| format!("回收录音状态失败: {e}"))?;
        }
    }

    tx.commit().map_err(|e| format!("删除文稿失败: {e}"))?;
    Ok(())
}

/// 删除文稿
#[tauri::command]
fn transcript_delete(state: State<'_, AppState>, uuid: String) -> Result<(), AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    recycle::delete_transcript(&mut db, &uuid).map_err(AppError::from)
}

/// 纪要库删除纪要稿：只清空纪要稿（进入纪要回收站），文稿与原始转写保留。
#[tauri::command]
fn transcript_minutes_delete(state: State<'_, AppState>, uuid: String) -> Result<(), AppError> {
    let mut db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    recycle::delete_minutes(&mut db, &uuid).map_err(AppError::from)
}

/// 回收站列表（kind: recording/transcript/minutes；不传 = 全部）
#[tauri::command]
fn recycle_list(
    state: State<'_, AppState>,
    kind: Option<String>,
) -> Result<Vec<recycle::RecycleItem>, AppError> {
    let days = state.config().recycle.retention_days;
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    recycle::list(&db, kind.as_deref(), days).map_err(AppError::from)
}

/// 从回收站恢复（音频移回原路径 / 文稿、纪要写回数据库）
#[tauri::command]
async fn recycle_restore(app: tauri::AppHandle, id: i64) -> Result<(), AppError> {
    let app_for_sync = app.clone();
    let restored = run_blocking(app, move |state| {
        let mut db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        recycle::restore(&mut db, id).map_err(AppError::from)
    })
    .await?;
    if restored.kind == recycle::KIND_TRANSCRIPT || restored.kind == recycle::KIND_MINUTES {
        request_kb_sync(&app_for_sync, Some(restored.ref_uuid));
    }
    Ok(())
}

/// 把一条回收站条目交给系统回收站（不永久删除）
#[tauri::command]
async fn recycle_purge(app: tauri::AppHandle, id: i64) -> Result<(), AppError> {
    run_blocking(app, move |state| {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        recycle::purge(&db, id).map_err(AppError::from)
    })
    .await
}

/// 清空回收站（kind 为空则全部）：全部交给系统回收站
#[tauri::command]
async fn recycle_empty(app: tauri::AppHandle, kind: Option<String>) -> Result<usize, AppError> {
    run_blocking(app, move |state| {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        recycle::empty(&db, kind.as_deref()).map_err(AppError::from)
    })
    .await
}

/// 新建空白文稿
#[tauri::command]
fn transcript_create(state: State<'_, AppState>, title: String) -> Result<String, AppError> {
    let title = title.trim();
    let title = if title.is_empty() {
        "未命名文稿"
    } else {
        title
    };
    let uuid = uuid::Uuid::new_v4().to_string();
    let now = chrono::Utc::now().timestamp();
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
    db.execute(
        "INSERT INTO transcript (uuid, title, edit_content, created_at, updated_at)
         VALUES (?1, ?2, '', ?3, ?3)",
        rusqlite::params![uuid, title, now],
    )
    .map_err(|e| format!("创建文稿失败: {e}"))?;
    // 新建文稿也要能按标题搜到
    let _ = reindex_transcript(&db, &uuid);
    Ok(uuid)
}

/// 按文稿 uuid 触发 LLM 整理（原稿库 / 纪要库的行内「整理」）。
///
/// 整理走的是录音级流水线，需要关联录音；空白文稿没有录音，无法整理。
/// 文本判据与 [`recording_summarize`] 一致：转写稿或编辑稿至少一个非空。
#[tauri::command]
fn transcript_summarize(
    state: State<'_, AppState>,
    uuid: String,
    template_id: Option<i64>,
) -> Result<i64, AppError> {
    if !state.config().llm.enabled {
        return Err(AppError::new("llm.disabled", "LLM 已在模型设置中停用"));
    }

    let (recording_uuid, has_text) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let row: Option<(Option<String>, bool)> = db
            .query_row(
                "SELECT recording_uuid,
                        COALESCE(NULLIF(TRIM(raw_asr_text),''),
                                 NULLIF(TRIM(edit_content),'')) IS NOT NULL
                 FROM transcript WHERE uuid = ?1",
                rusqlite::params![uuid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        row.ok_or_else(|| AppError::new("transcript.notFound", "文稿不存在"))?
    };

    let recording_uuid = recording_uuid
        .ok_or_else(|| AppError::new("transcript.noRecording", "这篇文稿没有关联录音，无法整理"))?;
    if !has_text {
        return Err(AppError::new(
            "transcript.noText",
            "还没有可整理的文本，请先转写或编辑",
        ));
    }
    {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.execute(
            "UPDATE transcript SET template_id = ?1 WHERE uuid = ?2",
            rusqlite::params![template_id, uuid],
        )
        .map_err(|e| AppError::from(format!("保存模板选择失败: {e}")))?;
    }
    state
        .tasks
        .enqueue(&recording_uuid, TaskType::Llm, Some("summarize"))
        .map_err(AppError::from)
}

/// 校验一篇文稿可以润色，并返回它所属的录音 uuid。
///
/// 前置校验与 `pipeline::run_polish` 同口径：润色的输入与目标只有纪要稿
/// `polished_text`（PRD §3.7.3）。只有原始转写或用户编辑稿时执行器必然失败，
/// 入口直接明确拒绝，不把必然失败的任务排进队列。
fn polish_recording_uuid(db: &rusqlite::Connection, uuid: &str) -> Result<String, AppError> {
    let row: Option<(Option<String>, bool)> = db
        .query_row(
            "SELECT recording_uuid,
                    NULLIF(TRIM(polished_text), '') IS NOT NULL
             FROM transcript WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| AppError::from(format!("查询文稿失败: {e}")))?;
    let (recording_uuid, has_polished) =
        row.ok_or_else(|| AppError::new("transcript.notFound", "文稿不存在"))?;
    let recording_uuid = recording_uuid
        .ok_or_else(|| AppError::new("transcript.noRecording", "这篇文稿没有关联录音，无法润色"))?;
    if !has_polished {
        return Err(AppError::new(
            "transcript.noPolishedText",
            "还没有纪要稿，请先整理出纪要再润色",
        ));
    }
    Ok(recording_uuid)
}

/// 纪要润色：对文稿当前定稿套用润色模板（scope=polish），写回 `polished_text`。
#[tauri::command]
fn transcript_polish(
    state: State<'_, AppState>,
    uuid: String,
    template_id: Option<i64>,
) -> Result<i64, AppError> {
    if !state.config().llm.enabled {
        return Err(AppError::new("llm.disabled", "LLM 已在模型设置中停用"));
    }

    let recording_uuid = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        polish_recording_uuid(&db, &uuid)?
    };
    {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        db.execute(
            "UPDATE transcript SET polish_template_id = ?1 WHERE uuid = ?2",
            rusqlite::params![template_id, uuid],
        )
        .map_err(|e| AppError::from(format!("保存润色模板选择失败: {e}")))?;
    }
    state
        .tasks
        .enqueue(&recording_uuid, TaskType::Polish, None)
        .map_err(AppError::from)
}

/// 把已有文稿的转写与提炼稿转成简体，返回改动的文稿数。
///
/// - 只动 `raw_asr_text` / `polished_text` / `transcript_segment.text`
/// - **绝不改 `edit_content`**：那是用户自己敲的字，程序无权替他改写
/// - `title` 也不动（可能已被用户重命名过）
///
/// 这是显式动作，不会在启动时自动跑 —— 改用户已有数据必须由他点头。
#[tauri::command]
async fn transcripts_simplify_all(app: tauri::AppHandle) -> Result<usize, AppError> {
    run_blocking(app, transcripts_simplify_all_impl)
        .await
        .map_err(AppError::from)
}

/// [`transcripts_simplify_all`] 的实现：批量改写 + 重建全文索引，耗时较长
fn transcripts_simplify_all_impl(state: &AppState) -> Result<usize, String> {
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    let n = simplify_all_transcripts(&db)?;
    // 简繁转换改写了正文，索引里的分词必须跟着重建，否则按简体字搜不到。
    if n > 0 {
        let _ = search::Searcher::new(&db).rebuild_all();
    }
    Ok(n)
}

/// [`transcripts_simplify_all`] 的实现（不持 `State`，便于单测）
fn simplify_all_transcripts(db: &rusqlite::Connection) -> Result<usize, String> {
    let now = chrono::Utc::now().timestamp();

    let rows: Vec<(String, Option<String>, Option<String>)> = {
        let mut stmt = db
            .prepare("SELECT uuid, raw_asr_text, polished_text FROM transcript")
            .map_err(|e| format!("查询文稿失败: {e}"))?;
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| format!("查询文稿失败: {e}"))?
            .filter_map(|r| r.ok())
            .collect()
    };

    let mut changed = 0usize;
    for (uuid, raw, polished) in rows {
        let raw_new = raw.as_deref().map(crate::zh::to_simplified);
        let polished_new = polished.as_deref().map(crate::zh::to_simplified);

        let raw_changed = match (&raw, &raw_new) {
            (Some(old), Some(new)) => new.as_ref() != old,
            _ => false,
        };
        let polished_changed = match (&polished, &polished_new) {
            (Some(old), Some(new)) => new.as_ref() != old,
            _ => false,
        };

        if raw_changed || polished_changed {
            // 没变的字段写回原值，避免把 NULL 变成空串
            let raw_value = if raw_changed {
                raw_new.as_ref().map(|c| c.to_string())
            } else {
                raw.clone()
            };
            let polished_value = if polished_changed {
                polished_new.as_ref().map(|c| c.to_string())
            } else {
                polished.clone()
            };
            db.execute(
                "UPDATE transcript SET raw_asr_text = ?1, polished_text = ?2, updated_at = ?3
                 WHERE uuid = ?4",
                rusqlite::params![raw_value, polished_value, now, uuid],
            )
            .map_err(|e| format!("改写文稿失败: {e}"))?;
        }

        let segs: Vec<(i64, String)> = {
            let mut stmt = db
                .prepare("SELECT id, text FROM transcript_segment WHERE transcript_uuid = ?1")
                .map_err(|e| format!("查询段落失败: {e}"))?;
            stmt.query_map(rusqlite::params![uuid], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| format!("查询段落失败: {e}"))?
                .filter_map(|r| r.ok())
                .collect()
        };

        let mut seg_changed = false;
        for (id, text) in segs {
            let simple = crate::zh::to_simplified(&text);
            if simple.as_ref() != text.as_str() {
                db.execute(
                    "UPDATE transcript_segment SET text = ?1 WHERE id = ?2",
                    rusqlite::params![simple.as_ref(), id],
                )
                .map_err(|e| format!("改写段落失败: {e}"))?;
                seg_changed = true;
            }
        }

        if raw_changed || polished_changed || seg_changed {
            changed += 1;
        }
    }

    // 正文变了，检索索引要跟着重建
    if changed > 0 {
        search::Searcher::new(db).rebuild_all()?;
    }
    Ok(changed)
}

// ─────────────────────────── 检索 ───────────────────────────

/// 全文检索
#[tauri::command]
fn search_transcripts(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, String> {
    // 只把 FTS 查询留在 DB 锁内；高亮需要扫描正文/构造摘要，移到锁外做，
    // 否则一次搜索会长时间阻塞其它读写。
    let raw = {
        let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        let s = search::Searcher::new(&db);
        s.search_raw(&query, limit.unwrap_or(50))?
    };
    Ok(raw.into_iter().map(|r| r.into_hit(&query)).collect())
}

// ─────────────────────────── 任务 ───────────────────────────

/// 列出任务
#[tauri::command]
fn task_list(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<TaskItem>, AppError> {
    state.tasks.list(limit.unwrap_or(200))
}

/// 按任务 id 精确查询（共享 watcher 轮询用）
#[tauri::command]
fn task_list_by_ids(state: State<'_, AppState>, ids: Vec<i64>) -> Result<Vec<TaskItem>, AppError> {
    state.tasks.list_by_ids(&ids)
}

/// 取消任务
#[tauri::command]
fn task_cancel(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.tasks.cancel(id)
}

/// 暂停排队中的任务
#[tauri::command]
fn task_suspend(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.tasks.suspend(id)
}

/// 继续被暂停的任务
#[tauri::command]
fn task_resume(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.tasks.resume(id)
}

/// 删除一条已结束的任务记录
#[tauri::command]
fn task_delete(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.tasks.delete_task(id)
}

/// 重试失败或已取消的任务
#[tauri::command]
fn task_retry(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.tasks.retry(id)
}

/// 任务状态统计
#[tauri::command]
fn task_counts(state: State<'_, AppState>) -> Result<Vec<(String, i64)>, AppError> {
    state.tasks.counts()
}

/// 角标用的活跃任务数（pending + running），不扫描已完成历史
#[tauri::command]
fn task_active_count(state: State<'_, AppState>) -> Result<i64, AppError> {
    state.tasks.active_count()
}

/// 清空已结束的任务记录（成功 / 失败 / 已取消），返回删除条数
#[tauri::command]
fn task_clear(state: State<'_, AppState>) -> Result<usize, AppError> {
    state.tasks.clear_finished().map_err(AppError::from)
}

// ─────────────────────────── 标签 ───────────────────────────

/// 列出标签
#[tauri::command]
fn tag_list(state: State<'_, AppState>) -> Result<Vec<TagItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    tag_list_impl(&db)
}

/// [`tag_list`] 的数据库部分（不持 `State`，便于单测）。
fn tag_list_impl(conn: &rusqlite::Connection) -> Result<Vec<TagItem>, AppError> {
    let mut stmt = conn
        .prepare("SELECT id, name, color FROM tag ORDER BY name")
        .map_err(|e| database_query_error("准备标签列表查询", e))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(TagItem {
                id: r.get(0)?,
                name: r.get(1)?,
                color: r.get(2)?,
            })
        })
        .map_err(|e| database_query_error("查询标签列表", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取标签列表行", e))
}

/// [`tag_relations`] 的数据库部分（不持 `State`，便于单测）。
fn tag_relations_impl(
    conn: &rusqlite::Connection,
    target_type: &str,
) -> Result<Vec<TagRelItem>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT r.target_uuid, t.id, t.name, t.color
             FROM tag_rel r JOIN tag t ON t.id = r.tag_id
             WHERE r.target_type = ?1
             ORDER BY t.name COLLATE NOCASE",
        )
        .map_err(|e| database_query_error("准备标签关联查询", e))?;
    let rows = stmt
        .query_map(rusqlite::params![target_type], |r| {
            Ok(TagRelItem {
                target_uuid: r.get(0)?,
                id: r.get(1)?,
                name: r.get(2)?,
                color: r.get(3)?,
            })
        })
        .map_err(|e| database_query_error("查询标签关联", e))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| database_query_error("读取标签关联行", e))
}

/// 列出某类对象（录音 / 文稿）已挂的全部标签
#[tauri::command]
fn tag_relations(
    state: State<'_, AppState>,
    target_type: String,
) -> Result<Vec<TagRelItem>, AppError> {
    // 未知对象类型是调用方错误，不是数据库错误。
    if target_type != "recording" && target_type != "transcript" {
        return Ok(Vec::new());
    }
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    tag_relations_impl(&db, &target_type)
}

/// 给文稿打标签
#[tauri::command]
fn tag_attach(
    state: State<'_, AppState>,
    target_type: String,
    target_uuid: String,
    tag_name: String,
) -> Result<(), String> {
    let tag_name = tag_name.trim();
    if tag_name.is_empty() {
        return Err("标签名不能为空".into());
    }
    if target_type != "recording" && target_type != "transcript" {
        return Err(format!("不支持的标签对象: {target_type}"));
    }
    if target_uuid.trim().is_empty() {
        return Err("标签对象不能为空".into());
    }
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    let now = chrono::Utc::now().timestamp();
    db.execute(
        "INSERT OR IGNORE INTO tag (name, created_at) VALUES (?1, ?2)",
        rusqlite::params![tag_name, now],
    )
    .map_err(|e| format!("创建标签失败: {e}"))?;
    let tag_id: i64 = db
        .query_row(
            "SELECT id FROM tag WHERE name = ?1",
            rusqlite::params![tag_name],
            |r| r.get(0),
        )
        .map_err(|e| format!("查询标签失败: {e}"))?;
    db.execute(
        "INSERT OR IGNORE INTO tag_rel (target_type, target_uuid, tag_id) VALUES (?1, ?2, ?3)",
        rusqlite::params![target_type, target_uuid, tag_id],
    )
    .map_err(|e| format!("关联标签失败: {e}"))?;
    Ok(())
}

/// 移除标签
#[tauri::command]
fn tag_detach(
    state: State<'_, AppState>,
    target_type: String,
    target_uuid: String,
    tag_id: i64,
) -> Result<(), String> {
    let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
    db.execute(
        "DELETE FROM tag_rel WHERE target_type = ?1 AND target_uuid = ?2 AND tag_id = ?3",
        rusqlite::params![target_type, target_uuid, tag_id],
    )
    .map_err(|e| format!("移除标签失败: {e}"))?;
    Ok(())
}

// ─────────────────────────── 向量知识库 ───────────────────────────

/// 知识库状态
#[tauri::command]
fn kb_status(state: State<'_, AppState>) -> Result<kb::KbStatus, AppError> {
    let cfg = state.config();

    let (dimension, model, chunk_count, indexed_signature, indexed_at) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        (
            kb::store::current_dimension(&db),
            kb::store::current_model(&db),
            kb::store::count_chunks(&db),
            kb::store::current_signature(&db),
            kb::store::last_indexed_at(&db),
        )
    };

    let mut plugin_id = None;
    let mut plugin_ready = true;
    let mut error = None;

    if cfg.kb.provider == config::KbProvider::Local {
        match kb::embedding::local::resolve_plugin(cfg.kb.local_plugin_id.as_deref()) {
            Ok(p) => {
                plugin_ready = p.is_usable();
                plugin_id = Some(p.manifest.id.clone());
            }
            Err(e) => {
                plugin_ready = false;
                error = Some(e);
            }
        }
    }

    // provider 不可用时 `current_signature` 为 None —— 前端据此提示「先修好插件/密钥」，
    // 而不是拿一个空签名去和索引比、把状态说成「过期」。
    let current_signature = if cfg.kb.enabled {
        match build_embedder(&cfg) {
            Ok(e) => Some(e.signature()),
            Err(e) => {
                if error.is_none() {
                    error = Some(e);
                }
                None
            }
        }
    } else {
        None
    };

    let stale = match (&indexed_signature, &current_signature) {
        (Some(indexed), Some(current)) => indexed != current,
        _ => false,
    };

    Ok(kb::KbStatus {
        enabled: cfg.kb.enabled,
        provider: match cfg.kb.provider {
            config::KbProvider::Remote => "remote".into(),
            config::KbProvider::Local => "local".into(),
        },
        dimension,
        model,
        chunk_count,
        indexed_at,
        indexed_signature,
        current_signature,
        stale,
        plugin_id,
        plugin_ready,
        error,
    })
}

/// 建立 embedding 提供者
///
/// 远端与本地**不互相回退**：两者向量空间不同，混用会让索引静默出错。
fn build_embedder(
    cfg: &config::AppConfig,
) -> Result<Arc<dyn kb::embedding::EmbeddingProvider>, String> {
    match cfg.kb.provider {
        config::KbProvider::Remote => {
            let key = secrets::resolve(&cfg.kb.api_key_ref)?;
            kb::embedding::RemoteEmbeddingProvider::new(
                cfg.kb.base_url.clone(),
                key,
                cfg.kb.model.clone(),
                std::time::Duration::from_secs(cfg.kb.timeout_secs),
                cfg.kb.dimension,
            )
            .map(|p| Arc::new(p) as Arc<dyn kb::embedding::EmbeddingProvider>)
            .map_err(|e| e.to_string())
        }
        config::KbProvider::Local => {
            let plugin = kb::embedding::local::resolve_plugin(cfg.kb.local_plugin_id.as_deref())?;
            Ok(Arc::new(kb::embedding::LocalEmbeddingProvider::new(
                plugin,
                std::time::Duration::from_secs(cfg.kb.timeout_secs.max(30)),
            )))
        }
    }
}

/// 重建知识库索引（全部文稿）
///
/// 在阻塞线程池里用独立 runtime 跑异步的 embedding 调用：
/// - 不用 async command：避免跨 await 持有数据库锁（future 不再是 Send）；
/// - 不留在同步 command：全量重嵌可能跑几分钟，主线程会被锁死。
///
/// 增量策略（P2-12）：当前 provider 的索引签名与库里已建索引一致时，
/// 只重嵌「内容变过」的文稿，未变的直接复用旧向量；签名不一致（换了
/// 模型 / 维度 / 切块版本）则走全量重建——向量空间不同，旧向量作废。
/// 列出已建立索引的文档（知识库浏览列表）
#[tauri::command]
fn kb_documents(state: State<'_, AppState>) -> Result<Vec<kb::store::KbDocRow>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    kb::store::list_docs(&db).map_err(|e| AppError::from(e.to_string()))
}

/// 某篇文档在索引里的全部块（点开列表项后看详情）
#[tauri::command]
fn kb_document_chunks(
    state: State<'_, AppState>,
    transcript_uuid: String,
) -> Result<Vec<kb::store::KbChunkRow>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    kb::store::list_chunks(&db, &transcript_uuid).map_err(|e| AppError::from(e.to_string()))
}

#[tauri::command]
async fn kb_rebuild(app: tauri::AppHandle) -> Result<usize, AppError> {
    run_blocking(app, kb_rebuild_impl).await
}

/// [`kb_rebuild`] 的实现（必须运行在非主线程的阻塞上下文）
/// 读取一篇文稿的知识库输入。
///
/// 与 `kb_rebuild_impl` 共用，保证「全量重建」和「单篇自动同步」切块口径一致
/// （定稿 = 编辑稿优先，没有编辑才用 LLM 提炼稿）。文稿不存在返回 `None`；
/// 内容为空时仍返回 `Some`，让调用方走「清空旧块」的路径。
fn load_kb_doc(db: &rusqlite::Connection, uuid: &str) -> Option<kb::rag::DocInput> {
    let (title, raw, polished, edit): (String, Option<String>, Option<String>, Option<String>) = db
        .query_row(
            "SELECT title, raw_asr_text, polished_text, edit_content
             FROM transcript WHERE uuid = ?1 AND ignored = 0",
            rusqlite::params![uuid],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()?;

    let segments: Vec<types::TranscriptSegment> = db
        .prepare(
            "SELECT idx, start_ms, end_ms, speaker, speaker_name, text
             FROM transcript_segment WHERE transcript_uuid = ?1 ORDER BY idx",
        )
        .and_then(|mut stmt| {
            stmt.query_map(rusqlite::params![uuid], |r| {
                Ok(types::TranscriptSegment {
                    idx: r.get(0)?,
                    start_ms: r.get(1)?,
                    end_ms: r.get(2)?,
                    speaker: r.get(3)?,
                    speaker_name: r.get(4)?,
                    text: r.get(5)?,
                })
            })
            .map(|it| it.filter_map(|x| x.ok()).collect())
        })
        .unwrap_or_default();

    // 定稿：编辑过的提炼稿优先，没有编辑才用 LLM 提炼稿。
    // 两者是同一份内容的不同版本，**不能同时进索引**。
    let final_text = edit
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| {
            polished
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_string)
        });

    Some(kb::rag::DocInput {
        uuid: uuid.to_string(),
        title,
        segments,
        raw_text: raw,
        final_text,
    })
}

fn kb_rebuild_impl(state: &AppState) -> Result<usize, AppError> {
    let cfg = state.config();
    if !cfg.kb.enabled {
        return Err(AppError::new("kb.disabled", "知识库已在模型设置中停用"));
    }
    let embedder = build_embedder(&cfg)?;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 runtime 失败: {e}"))?;

    let result = runtime.block_on(async {
        // 阶段 1（持锁，同步）：取所有有内容的文稿及其段落
        let docs: Vec<kb::rag::DocInput> = {
            let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;

            let mut stmt = db
                .prepare(
                    "SELECT uuid, title, raw_asr_text, polished_text, edit_content FROM transcript
                     WHERE COALESCE(NULLIF(TRIM(raw_asr_text),''),
                                    NULLIF(TRIM(polished_text),''),
                                    NULLIF(TRIM(edit_content),''), '') <> ''
                       AND ignored = 0",
                )
                .map_err(|e| format!("查询文稿失败: {e}"))?;
            let rows: Vec<(
                String,
                String,
                Option<String>,
                Option<String>,
                Option<String>,
            )> = stmt
                .query_map([], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
                })
                .map_err(|e| format!("查询文稿失败: {e}"))?
                .filter_map(|r| r.ok())
                .collect();
            drop(stmt);

            rows.into_iter()
                .map(|(uuid, title, raw, polished, edit)| {
                    let segs: Vec<types::TranscriptSegment> = match db.prepare(
                        "SELECT idx, start_ms, end_ms, speaker, speaker_name, text
                         FROM transcript_segment WHERE transcript_uuid = ?1 ORDER BY idx",
                    ) {
                        Ok(mut seg_stmt) => seg_stmt
                            .query_map(rusqlite::params![uuid], |r| {
                                Ok(types::TranscriptSegment {
                                    idx: r.get(0)?,
                                    start_ms: r.get(1)?,
                                    end_ms: r.get(2)?,
                                    speaker: r.get(3)?,
                                    speaker_name: r.get(4)?,
                                    text: r.get(5)?,
                                })
                            })
                            .map(|it| it.filter_map(|x| x.ok()).collect())
                            .unwrap_or_default(),
                        Err(_) => Vec::new(),
                    };

                    // 定稿：编辑过的提炼稿优先，没有编辑才用 LLM 提炼稿。
                    // 两者是同一份内容的不同版本，**不能同时进索引**。
                    let final_text = edit
                        .as_deref()
                        .map(str::trim)
                        .filter(|t| !t.is_empty())
                        .map(str::to_string)
                        .or_else(|| {
                            polished
                                .as_deref()
                                .map(str::trim)
                                .filter(|t| !t.is_empty())
                                .map(str::to_string)
                        });

                    kb::rag::DocInput {
                        uuid,
                        title,
                        segments: segs,
                        raw_text: raw,
                        final_text,
                    }
                })
                .collect()
        }; // ← 锁在这里释放

        // 阶段 2（无锁，await）：签名匹配时走增量（未变文稿直接跳过），
        // 否则全量重建。中途失败不会把整个索引弄丢。
        let signature_matches = {
            let db = state.db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            match kb::store::current_signature(&db) {
                Some(indexed) => indexed == embedder.signature(),
                // 旧库没有签名（迁移 v4 之前建的索引）：无法确认向量空间一致，
                // 保守走全量重建。
                None => false,
            }
        };

        if signature_matches {
            let (_reindexed, _skipped, total) =
                kb::rag::index_incremental(&state.db, &embedder, &docs).await?;
            Ok(total)
        } else {
            kb::rag::index_all(&state.db, &embedder, &docs).await
        }
    });

    // 不论增量还是全量，都清掉指向已删文稿的孤儿状态：
    // 它们会让「已索引篇数」虚高，也会在下次增量里被反复跳过。
    if let Ok(db) = state.db.lock() {
        let _ = kb::store::prune_orphan_doc_state(&db);
    }
    result.map_err(AppError::from)
}

/// 单篇文稿的知识库增量同步（LLM 整理后 / 编辑器保存后自动调用）。
///
/// 与 [`kb_rebuild_impl`] 的区别：
/// - 只处理一篇，不扫描全库；
/// - 索引签名与当前 embedding 模型不一致时**直接跳过**，不擅自全量重建
///   （那可能耗时很久，且是用户显式动作）；
/// - 内容哈希没变时 `index_incremental` 自己会跳过，不会重复嵌入。
fn kb_sync_transcript_impl(
    db: &Arc<std::sync::Mutex<rusqlite::Connection>>,
    cfg: &AppConfig,
    transcript_uuid: &str,
) -> Result<usize, String> {
    if !cfg.kb.enabled {
        // 知识库停用是正常配置，不是错误：静默跳过。
        return Ok(0);
    }
    let embedder = build_embedder(cfg)?;

    let doc = {
        let guard = db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
        load_kb_doc(&guard, transcript_uuid)
    };
    let Some(doc) = doc else {
        return Ok(0);
    };

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 runtime 失败: {e}"))?;

    runtime.block_on(async {
        let signature_state = {
            let guard = db.lock().map_err(|_| "数据库锁已中毒".to_string())?;
            // Some(true) = 与当前模型一致；Some(false) = 模型换了，等重建；
            // None = 从未建过索引，可以安全地先建这一篇
            kb::store::current_signature(&guard).map(|indexed| indexed == embedder.signature())
        };
        if signature_state == Some(false) {
            return Ok(0);
        }

        let (_reindexed, _skipped, total) =
            kb::rag::index_incremental_single(db, &embedder, std::slice::from_ref(&doc)).await?;
        Ok(total)
    })
}

/// 等待同步的知识库文档。空串代表「需要一次全量增量」。
///
/// 用秒级合并窗口而不是「改完立刻同步」：一次批量整理可能连着改十几篇，
/// 逐篇同步会把 embedding 模型反复加载、或反复打远端 API。合并成一批之后
/// 交给 `index_incremental`（它按内容哈希跳过没变的文档，天然幂等）。
static KB_PENDING: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeSet<String>>> =
    std::sync::OnceLock::new();
static KB_FLUSH_SCHEDULED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// 连续失败的轮次（成功一批后归零），用于失败后自动重排的退避窗口。
static KB_SYNC_FAILED_ROUNDS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// 合并窗口长度（秒）
const KB_SYNC_WINDOW_SECS: u64 = 5;

fn kb_pending() -> &'static std::sync::Mutex<std::collections::BTreeSet<String>> {
    KB_PENDING.get_or_init(|| std::sync::Mutex::new(std::collections::BTreeSet::new()))
}

/// 登记一次知识库同步。
///
/// `Some(uuid)` 只同步该文档；`None` 登记一次「全量增量」（新文档入库、批量变更后
/// 用它，靠哈希跳过未变部分，成本可控）。同一窗口内的多次登记自动合并。
fn request_kb_sync(app: &tauri::AppHandle, transcript_uuid: Option<String>) {
    {
        let Ok(mut guard) = kb_pending().lock() else {
            return;
        };
        guard.insert(transcript_uuid.unwrap_or_default());
    }
    schedule_kb_flush(
        app.clone(),
        std::time::Duration::from_secs(KB_SYNC_WINDOW_SECS),
    );
}

/// 把最终失败的 uuid 放回待同步集合（空串 = 全量增量）。返回是否有失败项。
///
/// 放回集合而不是只在日志里留一句：等下一个合并窗口/下一次手动重建时它们还会被处理，
/// 不会让一篇文稿静默地永远不在知识库里。
fn kb_requeue_failed(uuids: &[String]) -> bool {
    let Ok(mut guard) = kb_pending().lock() else {
        return false;
    };
    for uuid in uuids {
        guard.insert(uuid.clone());
    }
    !uuids.is_empty()
}

/// 配置/鉴权/插件缺失这类确定性错误：重试不会自己好，自动同步必须停下，
/// 否则只会在 300s 封顶窗口里无限重试并反复 emit 同一批失败。
fn kb_sync_error_is_fatal(error: &str) -> bool {
    [
        "未配置 embedding",
        "embedding 鉴权失败",
        "embedding 请求被拒绝",
        "本地 embedding 插件错误",
        "知识库已在模型设置中停用",
        "未找到 embedding 插件",
        "未找到可用的本地 embedding 插件",
    ]
    .iter()
    .any(|needle| error.contains(needle))
}

/// 同一批里既有「全量增量」（空串）又有具体 uuid 时，全量已经覆盖这些文稿，
/// 不应再逐篇重复同步；没有空串时原样返回（集合本身已去重）。
fn normalize_kb_batch(batch: Vec<String>) -> Vec<String> {
    if batch.iter().any(|u| u.is_empty()) {
        vec![String::new()]
    } else {
        batch
    }
}

/// 失败后的自动重试窗口退避：5s → 10s → 20s → … 封顶 5 分钟。
fn kb_retry_delay_secs(round: u32) -> u64 {
    KB_SYNC_WINDOW_SECS
        .saturating_mul(1u64 << round.min(6))
        .min(300)
}

/// `kb:sync-failed` 事件载荷：知识库后台同步当前这一批最终失败（已重新排队稍后重试）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct KbSyncFailed {
    /// 失败的文稿 uuid；空串代表一次全量增量
    pub uuids: Vec<String>,
    /// 第一项最终失败的错误
    pub error: String,
}

/// 在 `delay` 后执行一次知识库同步窗口（同一时刻只允许一个窗口在等）。
fn schedule_kb_flush(app: tauri::AppHandle, delay: std::time::Duration) {
    if KB_FLUSH_SCHEDULED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        // 已经有窗口在等，本次登记合并进去即可
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(delay).await;
        KB_FLUSH_SCHEDULED.store(false, std::sync::atomic::Ordering::SeqCst);
        let batch: Vec<String> = match kb_pending().lock() {
            Ok(mut guard) => std::mem::take(&mut *guard).into_iter().collect(),
            Err(_) => return,
        };
        if batch.is_empty() {
            return;
        }
        let batch = normalize_kb_batch(batch);
        let emit_handle = app.clone();
        let batch_for_requeue = batch.clone();
        let res = run_blocking(app, move |state| {
            let cfg = state.config();
            let mut total = 0usize;
            let mut failed: Vec<String> = Vec::new();
            let mut first_error: Option<String> = None;
            let mut fatal_error: Option<String> = None;
            for (idx, uuid) in batch.iter().enumerate() {
                // 每篇最多试 3 次（300ms/1200ms 退避）；过去这里把错误整个丢掉，
                // 一篇失败后本批后续也无声；现在逐篇记录并重试，最终失败写入日志。
                let mut last_err: Option<String> = None;
                let mut is_fatal = false;
                for attempt in 0..3u64 {
                    let one = if uuid.is_empty() {
                        // 全量增量：复用重建入口，它内部已按签名与哈希做增量
                        kb_rebuild_impl(state).map_err(|e| e.to_string())
                    } else {
                        kb_sync_transcript_impl(&state.db, &cfg, uuid)
                    };
                    match one {
                        Ok(n) => {
                            total += n;
                            last_err = None;
                            break;
                        }
                        Err(e) => {
                            eprintln!(
                                "[VoiceDrawer] 知识库同步失败（第 {} 次，{uuid}）: {e}",
                                attempt + 1
                            );
                            is_fatal = kb_sync_error_is_fatal(&e);
                            last_err = Some(e);
                            // 配置/鉴权/插件缺失：重试没有意义，直接暴露真实原因。
                            if is_fatal {
                                break;
                            }
                            if attempt < 2 {
                                std::thread::sleep(std::time::Duration::from_millis(
                                    300 * (attempt + 1) * (attempt + 1),
                                ));
                            }
                        }
                    }
                }
                if let Some(e) = last_err {
                    eprintln!("[VoiceDrawer] 知识库同步最终失败（{uuid}），已重试 3 次: {e}");
                    if first_error.is_none() {
                        first_error = Some(e.clone());
                    }
                    failed.push(uuid.clone());
                    if is_fatal {
                        // 批次遇致命错误提前终止，不再浪费后续文稿的调用；
                        // 未处理的 uuid 一并记入失败清单，放回待同步集合等用户
                        // 改完配置后的下一次触发，不能悄悄丢掉。
                        fatal_error = Some(e);
                        failed.extend(batch[idx + 1..].iter().cloned());
                        break;
                    }
                }
            }
            Ok::<(usize, Vec<String>, Option<String>, Option<String>), String>((
                total,
                failed,
                first_error,
                fatal_error,
            ))
        })
        .await;

        use tauri::Emitter;
        match res {
            Ok((total, failed, first_error, fatal_error)) => {
                if total > 0 {
                    let _ = emit_handle.emit("kb:synced", ());
                }
                if failed.is_empty() {
                    KB_SYNC_FAILED_ROUNDS.store(0, std::sync::atomic::Ordering::SeqCst);
                    return;
                }
                let error = first_error.unwrap_or_else(|| "知识库同步失败".to_string());
                let _ = emit_handle.emit(
                    "kb:sync-failed",
                    KbSyncFailed {
                        uuids: failed.clone(),
                        error: error.clone(),
                    },
                );
                if fatal_error.is_some() || kb_sync_error_is_fatal(&error) {
                    // 致命错误：不自动排期、不自动重试，等用户改完配置后手动重建或下次保存再触发。
                    // 但失败/未处理的 uuid 仍要放回待同步集合，避免下一次局部保存
                    // 只同步新文稿、漏掉这些旧文稿。
                    kb_requeue_failed(&failed);
                    KB_SYNC_FAILED_ROUNDS.store(0, std::sync::atomic::Ordering::SeqCst);
                    eprintln!(
                        "[VoiceDrawer] 知识库同步遇到配置/鉴权类错误，已停止自动重试: {error}"
                    );
                    return;
                }
                // 最终失败不丢本批：失败 uuid 放回待同步集合，稍后按退避窗口自动重试。
                kb_requeue_failed(&failed);
                let round = KB_SYNC_FAILED_ROUNDS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                eprintln!(
                    "[VoiceDrawer] 知识库同步批次失败，{} 秒后自动重试",
                    kb_retry_delay_secs(round)
                );
                schedule_kb_flush(
                    emit_handle,
                    std::time::Duration::from_secs(kb_retry_delay_secs(round)),
                );
            }
            Err(e) => {
                // 阻塞任务异常（panic/abort 等）：整批都没走完，全部放回并提示。
                kb_requeue_failed(&batch_for_requeue);
                let round = KB_SYNC_FAILED_ROUNDS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = emit_handle.emit(
                    "kb:sync-failed",
                    KbSyncFailed {
                        uuids: batch_for_requeue,
                        error: e.clone(),
                    },
                );
                schedule_kb_flush(
                    emit_handle,
                    std::time::Duration::from_secs(kb_retry_delay_secs(round)),
                );
            }
        }
    });
}

/// 单篇文稿的知识库同步请求（前端保存文稿后调用）
///
/// **只登记，不同步**：真正的工作交给 [`request_kb_sync`] 的 5 秒合并窗口。
/// 编辑器连续保存、批量整理连着改十几篇时，这样只跑一次增量。
/// 返回 0 表示「已登记」，不代表不需要索引 —— 索引结果通过 `kb:synced` 事件通知。
#[tauri::command]
fn kb_sync_transcript(app: tauri::AppHandle, transcript_uuid: String) -> usize {
    request_kb_sync(&app, Some(transcript_uuid));
    0
}

/// 知识库问答
///
/// 与 [`kb_rebuild`] 同样在阻塞线程池里用独立 runtime：
/// 检索 + LLM 往返可能几十秒，留在主线程会让整个窗口假死。
#[tauri::command]
async fn kb_ask(
    app: tauri::AppHandle,
    question: String,
    template_id: Option<i64>,
) -> Result<kb::RagAnswer, AppError> {
    run_blocking(app, move |state| kb_ask_impl(state, question, template_id)).await
}

/// [`kb_ask`] 的实现（必须运行在非主线程的阻塞上下文）
fn kb_ask_impl(
    state: &AppState,
    question: String,
    template_id: Option<i64>,
) -> Result<kb::RagAnswer, AppError> {
    let cfg = state.config();
    if !cfg.kb.enabled {
        return Err(AppError::new("kb.disabled", "知识库已在模型设置中停用"));
    }
    let embedder = build_embedder(&cfg)?;

    let llm_key = secrets::resolve(&cfg.llm.api_key_ref)?;
    let llm: Arc<dyn llm::LlmProvider> = Arc::new(
        llm::openai::OpenAiLlmProvider::new(
            cfg.llm.base_url.clone(),
            llm_key,
            cfg.llm.model.clone(),
            std::time::Duration::from_secs(cfg.llm.timeout_secs),
            Some(cfg.llm.temperature),
            Some(cfg.llm.max_tokens),
        )
        .map_err(|e| e.to_string())?,
    );

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("创建 runtime 失败: {e}"))?;

    runtime
        .block_on(async {
            // `RagContext` 持锁句柄而非 `&Connection`：embedding 与 LLM 的
            // 网络往返期间**不持有数据库锁**，应用其它页面照常读写。
            // 系统提示词与用户提示词模板都按 kb_ask 场景解析：未指定模板时用默认，
            // 都可由用户在「提示词」面板里改（模板 applies_to = kb_ask）。
            let rag_prompt = {
                let db = state.db.lock().ok();
                match db.as_ref() {
                    Some(db) => llm::prompt::resolve(
                        db,
                        // 问答按自己的场景（kb_ask）解析：曾经误用 `cfg.llm.template_id`
                        // （那是整理模板的 id），一旦用户选过整理模板，问答就会套用
                        // 整理用的系统提示词。未指定模板时用 kb_ask 的默认模板。
                        template_id,
                        llm::prompt::APPLIES_KB_ASK,
                    ),
                    None => llm::prompt::ResolvedPrompt::builtin(llm::prompt::APPLIES_KB_ASK),
                }
            };
            let ctx = kb::rag::RagContext {
                db: state.db.clone(),
                embedder,
                llm,
                top_k: cfg.kb.top_k,
                min_score: kb::rag::DEFAULT_MIN_SCORE,
                max_chunks_per_transcript: kb::rag::DEFAULT_MAX_CHUNKS_PER_TRANSCRIPT,
                system_prompt: Some(rag_prompt.system),
                user_prompt: Some(rag_prompt.user),
                template_id,
            };
            kb::rag::answer(&ctx, &question).await
        })
        .map_err(AppError::from)
}

// ─────────────────────── 模型连通性自检 ───────────────────────
//
// 模型设置页的「测试有效性」。异步 command：reqwest 的 timeout 已生效
// （5-20 秒），远端无响应时不会无限等。前端按钮在等待期间 disabled
// + 显示「测试中…」，用户知道在等而不是界面死了。
// 测试**不受启用开关影响** —— 用户常常先测通再打开开关。

// 三个测试命令都由前端把**当前表单里的**配置传进来，而不是读已保存的配置：
// 用户改完 Base URL 直接点「测试有效性」时，测的必须是屏幕上那套参数，
// 否则改完不保存就测，测到的还是旧值，失败原因会指错方向。

/// 测试 ASR 是否可用（按 `cfg.provider` 分派：远端测 API 链路，本地测插件链路）
///
/// `api_key` 是前端输入框里尚未保存的临时密钥：优先使用它，缺省再读系统密钥链，
/// 这样用户填完密钥直接点测试也能测到当前表单，不必先保存。
#[tauri::command]
async fn asr_test(
    cfg: crate::config::RemoteAsrConfig,
    api_key: Option<String>,
) -> Result<ConnectivityTestResult, AppError> {
    // 密钥缺失交给 test_asr 判失败，这里不把「没配密钥」当成命令错误
    let key = api_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| secrets::resolve(&cfg.api_key_ref).ok());
    Ok(connectivity::test_asr(&cfg, key).await)
}

/// 测试 LLM 是否可用（`api_key` 语义同 [`asr_test`]）
#[tauri::command]
async fn llm_test(
    cfg: crate::config::LlmConfig,
    api_key: Option<String>,
) -> Result<ConnectivityTestResult, AppError> {
    let key = api_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| secrets::resolve(&cfg.api_key_ref).ok());
    Ok(connectivity::test_llm(&cfg, key).await)
}

/// 拉取 LLM 服务的模型列表（供模型输入框下拉选择；失败不视为测试失败）
#[tauri::command]
async fn llm_list_models(cfg: crate::config::LlmConfig) -> Result<Vec<String>, AppError> {
    let key = secrets::resolve(&cfg.api_key_ref).ok();
    connectivity::list_models(&cfg.base_url, key, cfg.timeout_secs)
        .await
        .map_err(AppError::from)
}

/// 拉取远端 ASR 服务的模型列表
#[tauri::command]
async fn asr_list_models(cfg: crate::config::RemoteAsrConfig) -> Result<Vec<String>, AppError> {
    let key = secrets::resolve(&cfg.api_key_ref).ok();
    connectivity::list_models(&cfg.base_url, key, cfg.timeout_secs)
        .await
        .map_err(AppError::from)
}

/// 拉取远端 embedding 服务的模型列表
#[tauri::command]
async fn kb_list_models(cfg: crate::config::KbConfig) -> Result<Vec<String>, AppError> {
    let key = secrets::resolve(&cfg.api_key_ref).ok();
    connectivity::list_models(&cfg.base_url, key, cfg.timeout_secs)
        .await
        .map_err(AppError::from)
}

/// 测试向量知识库的 embedding 服务是否可用（`api_key` 语义同 [`asr_test`]）
#[tauri::command]
async fn kb_test(
    cfg: crate::config::KbConfig,
    api_key: Option<String>,
) -> Result<ConnectivityTestResult, AppError> {
    let key = api_key
        .filter(|k| !k.trim().is_empty())
        .or_else(|| secrets::resolve(&cfg.api_key_ref).ok());
    Ok(connectivity::test_kb(&cfg, key).await)
}

// ─────────────────────────── 插件与导出 ───────────────────────────

/// 列出本地 ASR 插件（exe 同级 `plugins/asr` 与用户数据目录都扫）
#[tauri::command]
fn plugin_list_asr() -> Vec<asr::local::AsrPluginInfo> {
    asr::local::scan_all_plugins()
}

/// 列出本地向量模型插件（`plugins/embedding`）
#[tauri::command]
fn plugin_list_embedding() -> Vec<types::EmbeddingPluginInfo> {
    kb::embedding::local::scan_all_plugins()
}

/// 列出导出插件（用户目录 + 程序自带目录）
#[tauri::command]
fn plugin_list_exporters() -> Vec<ExporterPluginInfo> {
    export::scan_all_exporters()
}

/// 列出本地 OCR 插件（`plugins/ocr`，程序目录优先）。
#[tauri::command]
fn plugin_list_ocr() -> Vec<ocr::OcrPluginInfo> {
    ocr::scan_all_plugins()
}

/// 列出 PDF 引擎插件（含坏清单与冲突信息，不依赖导出环境探测）。
#[tauri::command]
fn plugin_list_pdf_engines() -> Vec<pdf_engine::PdfEnginePluginInfo> {
    pdf_engine::scan_all_plugins()
}

/// 试用识别单张本地图片；不写入文稿库、不接 PDF 扫描。
///
/// 独立子进程 I/O 在异步运行时里等待，不占 Tauri 主线程；结果只回给前端。
#[tauri::command]
async fn ocr_recognize(
    image_path: String,
    language: Option<String>,
    plugin_id: Option<String>,
) -> Result<ocr::OcrResult, String> {
    ocr::recognize_image(&image_path, language.as_deref(), plugin_id.as_deref()).await
}

/// 导出环境体检
///
/// 会跑 `pandoc --version` 子进程并扫描 PDF 引擎 / CJK 字体，可能在几十毫秒
/// 到数秒之间。放到阻塞线程池，避免冻结窗口；同一 pandoc 路径的结果缓存
/// 30 秒，原稿库 / 编辑器 / 插件页共用（版本不会秒变，重复探测只是浪费）。
#[tauri::command]
async fn export_environment(
    app: tauri::AppHandle,
    pandoc_path: Option<String>,
    force: Option<bool>,
) -> Result<ExportEnvironment, AppError> {
    let force = force.unwrap_or(false);
    run_blocking(app, move |state| {
        Ok(export_environment_impl(state, pandoc_path, force))
    })
    .await
}

/// 统计可清理的临时 / 缓存占用（设置页「清理存储空间」的预览）
#[tauri::command]
async fn storage_usage(app: tauri::AppHandle) -> Result<storage::StorageUsage, AppError> {
    // 递归 stat 临时目录/日志（分片、导出临时目录可能很多文件）不能在主线程做。
    run_blocking(app, |state| {
        let active = active_task_count(state)?;
        Ok(storage::usage(active))
    })
    .await
}

/// 执行清理，返回逐类结果
///
/// 有任务在跑时后端直接拒绝（见 [`storage::cleanup`]）—— 正在写的分片被删
/// 会让任务失败，而这个按钮的语义是「清理垃圾」，不是「中断任务」。
#[tauri::command]
async fn storage_cleanup(app: tauri::AppHandle) -> Result<Vec<storage::CleanupOutcome>, AppError> {
    // 删除文件/目录同样是阻塞 IO；任务闸门与清理一起在阻塞线程池里执行。
    run_blocking(app, |state| {
        let active = active_task_count(state)?;
        storage::cleanup(active).map_err(AppError::from)
    })
    .await
}

/// 列出已挂载的文档库
#[tauri::command]
fn doc_library_list(state: State<'_, AppState>) -> Result<Vec<docs::DocLibraryItem>, AppError> {
    let db = state.db.lock().map_err(|_| database_locked_error())?;
    docs::list_libraries(&db).map_err(AppError::from)
}

/// 把一个目录挂成文档库（幂等：同路径复用）
#[tauri::command]
fn doc_library_add(
    state: State<'_, AppState>,
    path: String,
    name: Option<String>,
) -> Result<i64, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    doc_library_add_impl(&db, &path, name.as_deref())
}

fn doc_library_add_impl(
    conn: &rusqlite::Connection,
    path: &str,
    name: Option<&str>,
) -> Result<i64, AppError> {
    // 与录音库一样先 canonicalize 再去 verbatim 前缀，统一大小写/尾部分隔符/符号链接；
    // 否则同一目录的不同拼写会插出多个文档库，扫描后同一篇文档重复入库。
    let canonical = normalize_library_path(path)?;
    // 与录音库同样拒绝启用中的父/子目录重叠：父目录与子目录同时挂成文档库，
    // 同一篇文档会被两个库各扫一次，重复进入知识库并重复占用索引。
    match library_conflict_for(conn, &canonical, "document")? {
        LibraryConflict::Overlap(other) => {
            return Err(AppError::new(
                "library.pathOverlap",
                format!("该目录与已启用的文档库「{other}」重叠"),
            )
            .param("name", other));
        }
        LibraryConflict::Reuse { .. } | LibraryConflict::New => {}
    }
    docs::add_folder(conn, &canonical.to_string_lossy(), name).map_err(AppError::from)
}

/// 扫描文档库，把支持格式的文档读入 transcript 表
///
/// 扫描之间仍串行（保留原先全局 DB 锁提供的串行语义），但不占用 `state.db` 的
/// 互斥锁：可能等待 pdftotext 数十秒的 I/O 不再阻挡其他数据库命令。
static DOC_SCAN_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tauri::command]
async fn doc_library_scan(
    app: tauri::AppHandle,
    id: i64,
) -> Result<docs::DocScanSummary, AppError> {
    let _scan_guard = DOC_SCAN_LOCK.lock().await;
    let summary = run_blocking(app.clone(), move |state| doc_library_scan_impl(state, id)).await?;
    // 扫描可能新增了文档：登记一次全量增量。`index_incremental` 会按内容哈希
    // 跳过没变的文档，所以这里不必先判断「有没有新增」。
    request_kb_sync(&app, None);
    Ok(summary)
}

fn doc_library_scan_impl(state: &AppState, id: i64) -> Result<docs::DocScanSummary, AppError> {
    let recursive = state.config().scan.recursive;
    // 只在这一小段查询期间持有主连接锁。真正的目录遍历与 pdftotext 调用
    // 用独立的 WAL 连接，最长 60 秒/文件的等待不再挡住其他数据库命令。
    let path = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
        let (path, enabled): (String, bool) = db
            .query_row(
                "SELECT path, enabled FROM library WHERE id = ?1 AND media_kind = 'document'",
                rusqlite::params![id],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .map_err(|_| {
                AppError::new("docs.notFound", "文档库不存在").param("id", id.to_string())
            })?;
        if !enabled {
            // 已移除的库不该还能被扫描器命中 —— 重新挂载（add_folder）会重新启用
            return Err(AppError::new(
                "docs.notMounted",
                "文档库已移除，请重新挂载后再扫描",
            ));
        }
        path
    };
    let db_path = crate::paths::db_path().map_err(AppError::from)?;
    let scan_db = crate::db::open_secondary(&db_path).map_err(AppError::from)?;
    docs::scan_library(&scan_db, id, std::path::Path::new(&path), recursive).map_err(AppError::from)
}

/// 移除一个文档库（置 `enabled = 0`，不清文稿行）
#[tauri::command]
fn doc_library_remove(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    docs::remove_library(&db, id).map_err(AppError::from)
}

/// 对一篇**文档**跑 LLM 整理（走提示词模板，与录音转写产物同一套）。
///
/// 结果写进 `polished_text`；原文保留在 `raw_asr_text` 里不动。
#[tauri::command]
async fn doc_process(
    app: tauri::AppHandle,
    uuid: String,
    template_id: Option<i64>,
) -> Result<(), AppError> {
    let uuid_for_sync = uuid.clone();
    run_blocking(app.clone(), move |state| {
        doc_process_impl(state, uuid, template_id)
    })
    .await?;
    // 提炼会重写定稿正文：登记一次同步，让知识库跟上新内容
    request_kb_sync(&app, Some(uuid_for_sync));
    Ok(())
}

/// 仅在文档正文仍与整理开始时一致时写回整理稿，并同步全文索引。
///
/// LLM 整理耗时较长，期间扫描可能已把正文更新、旧整理稿清空（甚至删掉行）。
/// `doc_hash` 是内容版本：用开始读取时的哈希做条件更新，0 行时丢弃本次结果，
/// 避免旧正文的整理稿覆盖新文档。返回是否写回。
fn apply_doc_polish_if_current(
    db: &rusqlite::Connection,
    uuid: &str,
    doc_hash: Option<&str>,
    polished: &str,
    llm_model: &str,
) -> Result<bool, AppError> {
    // 条件更新与全文索引重建必须在同一事务里：索引失败时连 polished_text
    // 一起回滚，否则会留下「正文已更新但搜不到新内容」的不一致状态。
    crate::db::with_savepoint(db, "apply_doc_polish", || {
        let changed = db
            .execute(
                "UPDATE transcript SET polished_text = ?1, llm_model = ?2, updated_at = unixepoch()
                 WHERE uuid = ?3 AND doc_hash IS ?4",
                rusqlite::params![polished, llm_model, uuid, doc_hash],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Ok(false);
        }
        // 整理结果要进检索索引，否则文稿库搜不到整理后的措辞
        // 只重建这一篇（ensure_index 只补缺失/孤儿/版本不一致行，每次都全量代价高）
        reindex_transcript(db, uuid)?;
        Ok(true)
    })
    .map_err(AppError::from)
}

fn doc_process_impl(
    state: &AppState,
    uuid: String,
    template_id: Option<i64>,
) -> Result<(), AppError> {
    let cfg = state.config();
    if !cfg.llm.enabled {
        return Err(AppError::new("llm.disabled", "LLM 已在模型设置中停用"));
    }

    // 取出正文 + 标题 + 内容哈希（只认 source = 'document'）
    let (title, body, doc_hash) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
        db.query_row(
            "SELECT title, COALESCE(raw_asr_text, ''), doc_hash
             FROM transcript WHERE uuid = ?1 AND source = 'document'",
            rusqlite::params![uuid],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .map_err(|_| {
            AppError::new("docs.transcriptNotFound", "文档不存在").param("uuid", uuid.clone())
        })?
    };
    if body.trim().is_empty() {
        return Err(AppError::new(
            "docs.emptyDocument",
            "这篇文档没有正文，无法整理",
        ));
    }

    // 记录本次选择的模板（None = 用默认模板）；重跑时沿用
    {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
        db.execute(
            "UPDATE transcript SET template_id = ?1 WHERE uuid = ?2",
            rusqlite::params![template_id, uuid],
        )
        .map_err(|e| AppError::from(format!("保存模板选择失败: {e}")))?;
    }

    // 提示词：与录音整理同一套模板（applies_to = summarize）
    let prompt = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
        llm::prompt::resolve(&db, template_id, llm::prompt::APPLIES_SUMMARIZE)
    };

    let key = secrets::resolve(&cfg.llm.api_key_ref)?;
    let provider: std::sync::Arc<dyn llm::LlmProvider> = std::sync::Arc::new(
        llm::openai::OpenAiLlmProvider::new(
            cfg.llm.base_url.clone(),
            key,
            cfg.llm.model.clone(),
            std::time::Duration::from_secs(cfg.llm.timeout_secs),
            Some(cfg.llm.temperature),
            Some(cfg.llm.max_tokens),
        )
        .map_err(|e| AppError::from(e.to_string()))?,
    );

    let summarizer = llm::summarize::Summarizer::new(provider, prompt.user)
        .with_system_prompts(prompt.system, prompt.map_system, prompt.reduce_system)
        .with_map_threshold(cfg.llm.map_threshold_tokens);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| AppError::from(format!("创建 runtime 失败: {e}")))?;

    let polished = runtime
        .block_on(summarizer.summarize(&body, &[], cfg.language.code()))
        .map_err(|e| AppError::from(format!("LLM 整理失败: {e}")))?;

    let polished = if cfg.text.chinese_simplified {
        zh::to_simplified(&polished).into_owned()
    } else {
        polished
    };

    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    let applied =
        apply_doc_polish_if_current(&db, &uuid, doc_hash.as_deref(), &polished, &cfg.llm.model)?;
    if !applied {
        // 文档在 LLM 调用期间被扫描更新（或删除）：新正文优先，旧稿已失效。
        return Err(AppError::new(
            "docs.changedDuringProcess",
            "文档在整理期间已发生变化，本次整理结果已丢弃，请重试",
        ));
    }
    let _ = title;
    Ok(())
}

/// 列出提示词模板；`applies_to` 为 None 时返回全部场景
#[tauri::command]
fn llm_template_list(
    state: State<'_, AppState>,
    applies_to: Option<String>,
) -> Result<Vec<llm::prompt::PromptTemplate>, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    llm::prompt::list(&db, applies_to.as_deref()).map_err(|e| AppError::from(e.to_string()))
}

/// 新建或更新提示词模板，返回模板 id
#[tauri::command]
fn llm_template_save(
    state: State<'_, AppState>,
    input: llm::prompt::PromptTemplateInput,
) -> Result<i64, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    // 内置预设只读：允许设默认，但不允许改内容 —— 改坏了就回不到出厂提示词。
    if let Some(id) = input.id {
        if llm::prompt::is_builtin(&db, id).unwrap_or(false) {
            return Err(AppError::new(
                "llmTemplate.builtinReadOnly",
                "内置预设不能直接修改，请先克隆一份",
            ));
        }
    }
    llm::prompt::save(&db, &input).map_err(AppError::from)
}

/// 删除提示词模板（内置预设与默认模板都不允许删）
#[tauri::command]
fn llm_template_delete(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    if llm::prompt::is_builtin(&db, id).unwrap_or(false) {
        return Err(AppError::new(
            "llmTemplate.builtinReadOnly",
            "内置预设不能删除",
        ));
    }
    llm::prompt::delete(&db, id).map_err(|e| AppError::from(e.to_string()))
}

/// 克隆一条模板为可编辑副本，返回新模板 id
#[tauri::command]
fn llm_template_clone(
    state: State<'_, AppState>,
    id: i64,
    name: Option<String>,
) -> Result<i64, AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    llm::prompt::clone(&db, id, name.as_deref()).map_err(|e| AppError::from(e.to_string()))
}

/// 把某模板设为它所属场景的默认
#[tauri::command]
fn llm_template_set_default(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::from("数据库繁忙，请重试"))?;
    llm::prompt::set_default(&db, id).map_err(|e| AppError::from(e.to_string()))
}

/// 当前排队 / 运行中的任务数（清理的前置闸门）
/// 口径与前端角标一致（`taskCounts` 里 pending + running）：被挂起的任务
/// 不会写临时文件，不该挡住清理。
fn active_task_count(state: &AppState) -> Result<u64, AppError> {
    Ok(state
        .tasks
        .counts()?
        .into_iter()
        .filter(|(status, _)| status == "pending" || status == "running")
        .map(|(_, n)| n.max(0) as u64)
        .sum())
}

fn export_environment_impl(
    state: &AppState,
    pandoc_path: Option<String>,
    force: bool,
) -> ExportEnvironment {
    let cfg = state.config();
    // 前端可以传输入框里**还没保存**的路径来现场检测；
    // 没传就用已保存配置，避免「测的不是框里的值」。
    let path = match pandoc_path {
        Some(p) => p,
        None => cfg.export.pandoc_path.clone().unwrap_or_default(),
    };
    let key = path.trim().to_string();

    // force（设置页「重新体检」）必须绕过缓存：用户刚装完 pandoc，
    // 若还命中 30 秒内的旧结果，界面会一口咬定「没装」。
    if !force {
        if let Ok(cache) = state.export_env_cache.lock() {
            if let Some((cached_key, at, env)) = cache.as_ref() {
                if cached_key == &key && at.elapsed() < std::time::Duration::from_secs(30) {
                    return env.clone();
                }
            }
        }
    }

    let env = export::Exporter::probe_environment(if key.is_empty() {
        None
    } else {
        Some(key.as_str())
    });

    if let Ok(mut cache) = state.export_env_cache.lock() {
        *cache = Some((key, std::time::Instant::now(), env.clone()));
    }
    env
}

/// 导出文稿（阻塞线程池：pandoc 子进程可能要几十秒）
#[tauri::command]
async fn export_file(
    app: tauri::AppHandle,
    request: ExportRequest,
) -> Result<ExportResult, AppError> {
    run_blocking(app, move |state| export_file_impl(state, request)).await
}

/// [`export_file`] 的实现
fn export_file_impl(state: &AppState, request: ExportRequest) -> Result<ExportResult, AppError> {
    let cfg = state.config();
    let fmt = request.format.to_lowercase();

    // 取文稿内容
    let (title, content, meta): (String, String, Vec<(String, String)>) = {
        let db = state
            .db
            .lock()
            .map_err(|_| AppError::new("database.locked", "数据库锁已中毒"))?;
        let row: Option<(
            String,
            Option<String>,
            String,
            Option<String>,
            Option<String>,
        )> = db
            .query_row(
                "SELECT title, polished_text, edit_content, raw_asr_text, recording_uuid
                 FROM transcript WHERE uuid = ?1",
                rusqlite::params![request.transcript_uuid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .ok();
        let (title, polished, edit, raw, rec_uuid) = row
            .ok_or_else(|| AppError::new("export.transcriptMissing", "文稿不存在，可能已被删除"))?;
        let content = if !edit.is_empty() {
            edit
        } else if let Some(p) = polished {
            p
        } else {
            raw.unwrap_or_default()
        };
        let mut meta = vec![("title".to_string(), title.clone())];
        if let Some(r) = rec_uuid {
            meta.push(("recording".to_string(), r));
        }
        (title, content, meta)
    };

    // 输出路径
    let mut reserved = false;
    let output_path = match request.output_path {
        Some(p) => PathBuf::from(p),
        None => {
            let safe = library::archive::sanitize_export_name(&title);
            // 设置里的默认导出文件夹优先；没设（或空白）才回落数据目录/exports
            let dir = match cfg
                .export
                .default_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(d) => PathBuf::from(d),
                None => paths::data_dir()?.join("exports"),
            };
            std::fs::create_dir_all(&dir).map_err(|e| format!("创建导出目录失败: {e}"))?;
            // 同名不覆盖：两篇都叫「会议纪要」的文稿导出 PDF，后一份自动变成「会议纪要_2.pdf」。
            // `unique_path` 会原子占位，导出失败时由下面清理这个空占位文件。
            reserved = true;
            library::archive::unique_path(&dir, &format!("{safe}.{fmt}"))?
        }
    };

    // 选哪个插件：显式传入优先；`Some("")` = 明确不用插件；
    // `None` = 跟随设置里的默认导出插件。
    let requested_plugin = match &request.plugin_id {
        Some(id) if id.trim().is_empty() => None,
        Some(id) => Some(id.trim().to_string()),
        None => cfg
            .export
            .default_exporter
            .clone()
            .filter(|id| !id.trim().is_empty()),
    };

    let plugin = match requested_plugin {
        Some(id) => Some(export::locate_exporter(&id).ok_or_else(|| {
            AppError::new("export.pluginMissing", format!("未找到导出插件：{id}")).param("id", &id)
        })?),
        None => None,
    };
    let (manifest, plugin_dir) = match &plugin {
        Some((man, dir)) => (Some(man), Some(dir.as_path())),
        None => (None, None),
    };

    // 不选插件的 md 直接写文件，不需要 pandoc
    if fmt == "md" && manifest.is_none() {
        let exp = export::Exporter::new(PathBuf::from("pandoc"), None, 120);
        let result = exp.export(&content, &meta, "md", &output_path, None, None);
        if result.is_err() && reserved {
            // 占位是空文件：失败必须删掉，否则数据目录里堆一排 0 字节「导出」
            let _ = std::fs::remove_file(&output_path);
        }
        let (elapsed, warnings) = result?;
        return Ok(ExportResult {
            output_path: output_path.display().to_string(),
            elapsed_ms: elapsed,
            warnings,
        });
    }

    // pandoc 路径
    let pandoc =
        export::Exporter::find_pandoc(cfg.export.pandoc_path.as_deref()).ok_or_else(|| {
            AppError::new(
                "export.pandocMissing",
                "未检测到 pandoc，请安装后重试（md 导出不受影响）",
            )
        })?;

    let exp = export::Exporter::new(pandoc, cfg.export.pdf_engine.clone(), 300);
    let result = exp.export(&content, &meta, &fmt, &output_path, manifest, plugin_dir);
    if result.is_err() && reserved {
        let _ = std::fs::remove_file(&output_path);
    }
    let (elapsed, warnings) = result?;

    Ok(ExportResult {
        output_path: output_path.display().to_string(),
        elapsed_ms: elapsed,
        warnings,
    })
}

// ─────────────────────────── 应用入口 ───────────────────────────

/// 应用启动
#[cfg_attr(mobile, tauri::mobile_entry_point)]
/// 打印一条启动分段耗时（stderr，语言中立）。
///
/// 单独抽成函数而不是闭包：`setup` 是 `move` 闭包，自由函数在这里更好传。
fn stage(t0: std::time::Instant, name: &str) {
    eprintln!(
        "[VoiceDrawer] startup +{}ms：{name}",
        t0.elapsed().as_millis()
    );
}

pub fn run() {
    // 启动分段计时：`startup +Nms：<阶段>`（stderr，语言中立）。
    // 用户反馈「启动偏慢」，先量出各阶段真实耗时再优化，避免凭感觉改。
    let t0 = std::time::Instant::now();

    // 启动自检：水印种子漂移则拒绝启动
    if let Err(e) = watermark::verify() {
        eprintln!("[VoiceDrawer] 启动自检失败：{e}");
        std::process::exit(1);
    }
    stage(t0, "watermark");

    let data_dir = match paths::ensure_dirs() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[VoiceDrawer] 数据目录创建失败：{e}");
            std::process::exit(1);
        }
    };
    stage(t0, "ensure_dirs");

    let db_path = paths::db_path().expect("数据目录已创建");
    // **必须在任何 Connection::open 之前**：sqlite 的 auto extension 只对
    // 注册之后打开的连接生效。放到 `KnowledgeBase::new`（太晚）会让生产连接
    // 没有 vec0，重建索引报 `no such module: vec0`、问答静默返回空。
    kb::store::register_extension();
    let conn = match db::open(&db_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[VoiceDrawer] 打开数据库失败：{e}");
            std::process::exit(1);
        }
    };
    stage(t0, "db_open");

    // 全文索引自检：旧库迁移后索引是空的，缺行/脏行时回填一次。
    match search::ensure_index(&conn) {
        Ok(0) => {}
        Ok(n) => eprintln!("[VoiceDrawer] 已回填 {n} 条文稿检索索引"),
        Err(e) => eprintln!("[VoiceDrawer] 检索索引自检失败：{e}"),
    }
    stage(t0, "ensure_index");

    // 知识库向量表自检：旧版 prune 误删 vec0 影子表会让问答报
    // 「no such table: main.kb_vec_N_rowids」。损坏就清空索引状态（用户点
    // 「重建索引」可整篇重嵌），绝不带着坏表继续跑。
    match kb::store::repair_broken_vector_tables(&conn) {
        Ok(true) => {
            eprintln!("[VoiceDrawer] 已清理损坏的知识库向量表（索引状态已清空，需重建索引）");
        }
        Ok(false) => {}
        Err(e) => eprintln!("[VoiceDrawer] 知识库向量表自检失败：{e}"),
    }

    // 崩溃恢复
    match db::recover_stale_tasks(&conn) {
        Ok(n) if n > 0 => eprintln!("[VoiceDrawer] 已恢复 {n} 个中断任务"),
        Ok(_) => {}
        Err(e) => eprintln!("[VoiceDrawer] 任务恢复失败：{e}"),
    }

    // 回收「处理中」的僵尸状态（旧版本的失败路径会留下）。必须在派发之前跑，
    // 否则还在排队的录音会被误判成「没有任务」而回填成已转写。
    match settle_stuck_recordings(&conn) {
        Ok(n) if n > 0 => eprintln!("[VoiceDrawer] 已回收 {n} 条卡在「处理中」的录音"),
        Ok(_) => {}
        Err(e) => eprintln!("[VoiceDrawer] {e}"),
    }
    stage(t0, "recover_settle");

    // 每次启动本地向量 server 都会新写一份日志且从不回收，这里按保留期清理一次。
    // 失败静默：清理失败不该阻塞启动。
    match storage::prune_old_server_logs() {
        0 => {}
        n => eprintln!("[VoiceDrawer] 已清理 {n} 个过期 server 日志"),
    }

    let config_path = paths::config_path().unwrap_or_else(|_| data_dir.join("config.json"));
    let (config, startup_notices) = AppConfig::load(&config_path);
    for n in &startup_notices {
        eprintln!("[VoiceDrawer] config notice: {}", n.code);
    }
    stage(t0, "config_load");

    let db = Arc::new(std::sync::Mutex::new(conn));

    // 启动时后台清理孤儿 ASR 分片断点目录：只保留仍有活跃 ASR 任务的录音，
    // 其余（已删录音 / 永久失败 / 取消 / 旧版本遗留）都清掉；查询失败时跳过，
    // 绝不能因为读库失败就把所有断点当成孤儿删掉。
    {
        let db_bg = db.clone();
        std::thread::spawn(move || {
            let keep: Result<std::collections::HashSet<String>, String> = (|| {
                let conn = db_bg.lock().map_err(|_| "数据库锁已中毒".to_string())?;
                let mut stmt = conn
                    .prepare(
                        "SELECT DISTINCT recording_uuid FROM task_queue
                          WHERE task_type = 'asr'
                            AND status IN ('pending','running','suspended')",
                    )
                    .map_err(|e| e.to_string())?;
                let rows = stmt
                    .query_map([], |r| r.get::<_, String>(0))
                    .map_err(|e| e.to_string())?;
                rows.collect::<Result<std::collections::HashSet<_>, _>>()
                    .map_err(|e| e.to_string())
            })();
            match keep {
                Ok(keep) => {
                    let n = pipeline::cleanup_orphan_asr_checkpoints(&keep);
                    if n > 0 {
                        eprintln!("[VoiceDrawer] 已清理 {n} 个孤儿 ASR 分片断点目录");
                    }
                }
                Err(e) => {
                    eprintln!("[VoiceDrawer] 跳过孤儿 ASR 断点清理（查询活跃任务失败）: {e}")
                }
            }
        });
    }
    let tasks = tasks::TaskQueue::new(db.clone(), config.tasks.concurrency);
    tasks.set_task_timeout_secs(config.tasks.task_timeout_secs);
    tasks::TaskQueue::register_shared(tasks.clone());

    // 配置共享句柄：Pipeline 需要读配置
    let config = Arc::new(std::sync::Mutex::new(config));

    // 回收站过期清理：启动时 + 每小时检查一次；过期条目交给系统回收站（绝不硬删用户数据）
    {
        let db_bg = db.clone();
        let cfg_bg = config.clone();
        std::thread::spawn(move || {
            loop {
                let days = cfg_bg
                    .lock()
                    .map(|c| c.recycle.retention_days)
                    .unwrap_or(30);
                if let Ok(conn) = db_bg.lock() {
                    match recycle::purge_expired(&conn, days) {
                        Ok(n) if n > 0 => {
                            eprintln!("[VoiceDrawer] 回收站到期条目 {n} 条已移入系统回收站")
                        }
                        Err(e) => eprintln!("[VoiceDrawer] 回收站过期清理失败：{e}"),
                        _ => {}
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        });
    }

    // 流水线：ASR → 文稿 → LLM 整理
    let pipeline = pipeline::Pipeline::new(db.clone(), config.clone());
    let pipeline_for_executor = pipeline.clone();

    // executor 只负责跑流水线；终态事件由 `TaskQueue` 在状态落库之后统一发出
    // （见 `TaskQueue::set_terminal_hook`），避免前端收到事件时读到的还是旧状态。
    tasks.set_executor(Arc::new(move |task: tasks::QueuedTask| {
        let pipeline = pipeline_for_executor.clone();
        tokio::spawn(async move {
            match task.task_type {
                TaskType::Asr => {
                    let result = pipeline.run_asr(&task.recording_uuid).await;
                    if let Err(e) = &result {
                        // 失败路径只在状态仍是 processing 时落定，不会覆盖已写好的错误态
                        pipeline.settle_status(
                            &task.recording_uuid,
                            "failed",
                            Some(e.message.as_str()),
                        );
                    }
                    result
                }
                TaskType::Llm => {
                    let result = pipeline.run_llm(&task.recording_uuid).await;
                    if let Err(e) = &result {
                        // 整理失败时转写稿仍可用：退回「已转写」，错误留在 error_msg
                        pipeline.settle_status(
                            &task.recording_uuid,
                            "transcribed",
                            Some(e.message.as_str()),
                        );
                    }
                    result
                }
                TaskType::Polish => pipeline.run_polish(&task.recording_uuid).await,
            }
        })
    }));

    // 启动恢复：`recover_stale_tasks` 只把残留 running 改回 pending，
    // 不会重新投递。这里补上派发，否则上次退出时没跑完的任务永远不动。
    let restored = tasks.redispatch_pending();
    if restored > 0 {
        eprintln!("[VoiceDrawer] 启动后派发 {restored} 个待处理任务");
    }

    let app_state = AppState::new(db, config, tasks);
    let _ = app_state.pipeline.set(pipeline);
    // 启动期的配置迁移提示要出现在界面上（前端读 `get_warnings`），不能只进 stderr。
    for n in startup_notices {
        app_state.push_warning(n);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(app_state)
        .setup(move |app| {
            eprintln!("[VoiceDrawer] 数据目录：{}", data_dir.display());

            // 任务终态事件：在 `TaskQueue` 把状态写进库之后发出，
            // 前端收到就能读到终态行（包含「执行中被取消」的真实结果）。
            {
                let handle = app.handle().clone();
                let sync_db = app.state::<AppState>().db.clone();
                app.state::<AppState>().tasks.set_terminal_hook(Arc::new(
                    move |t: tasks::queue::TaskTerminal| {
                        use tauri::Emitter;
                        let payload = types::TaskProgress {
                            task_id: t.task_id,
                            recording_uuid: t.recording_uuid.clone(),
                            status: t.status.clone(),
                            progress: 1.0,
                            message: t.error.clone(),
                        };
                        let _ = handle.emit("task:progress", &payload);

                        // 取消 / 超时 / 失败的终态：任务已经不在活跃列表里，
                        // 但执行器可能直接被 abort 而没机会 settle_status。按
                        // 数据事实收口录音状态（有整理稿→success、有原文→
                        // transcribed、都没有→pending），只动 processing 的行。
                        if t.status != "success" {
                            if let Ok(db) = sync_db.lock() {
                                if let Err(e) = settle_stuck_recordings(&db) {
                                    eprintln!("[VoiceDrawer] 终态收口失败: {e}");
                                }
                            }
                        }

                        // 转写或整理成功 → 把这篇文稿增量同步进知识库。
                        // 放到独立线程：嵌入可能几十秒，绝不能卡住任务队列。
                        //
                        // ASR 也必须在列：转写一完成 raw_asr_text 就变了，
                        // 只挂 llm 会让「只转写不整理」的文稿永远进不了知识库。
                        if (t.task_type == "llm" || t.task_type == "asr" || t.task_type == "polish")
                            && t.status == "success"
                        {
                            // 统一走 request_kb_sync 的 5 秒合并窗口：每成功一个
                            // 任务就起一个线程直接同步会绕过合并、并发打 embedding
                            // 服务。这里只做一次短 DB 查询并登记，不做嵌入。
                            let tid = sync_db.lock().ok().and_then(|g| {
                                g.query_row(
                                    "SELECT uuid FROM transcript
                                      WHERE recording_uuid = ?1
                                      ORDER BY updated_at DESC LIMIT 1",
                                    rusqlite::params![t.recording_uuid],
                                    |r| r.get::<_, String>(0),
                                )
                                .optional()
                                .ok()
                                .flatten()
                            });
                            if let Some(tid) = tid {
                                request_kb_sync(&handle, Some(tid));
                            }
                        }
                    },
                ));
            }

            // asset 协议：放行内置数据目录与所有已启用的外部录音库，
            // 否则前端 <audio> 拿不到录音文件（静态 scope 覆盖不到用户自选目录）。
            allow_asset_dir(app.handle(), &data_dir);
            {
                let state = app.state::<AppState>();
                if let Ok(db) = state.db.lock() {
                    if let Ok(mut stmt) = db.prepare("SELECT path FROM library WHERE enabled = 1") {
                        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                            for p in rows.flatten() {
                                allow_asset_dir(app.handle(), std::path::Path::new(&p));
                            }
                        }
                    }
                }
            }

            // 系统托盘改为总开关控制，默认关闭；开启后才注册托盘并允许联动行为。
            let cfg = app.state::<AppState>().config();
            if let Err(e) = tray::apply_tray_config(app.handle(), cfg.ui.tray_enabled) {
                eprintln!("[VoiceDrawer] 初始化系统托盘失败: {e}");
            }
            tray::set_close_to_tray(cfg.ui.close_to_tray);
            tray::set_minimize_to_tray(cfg.ui.minimize_to_tray);

            // 开机自启动项指向当前 exe；若用户移动了便携包，启动时顺便校正。
            if let Err(e) = autostart::sync(cfg.ui.autostart && tray::tray_enabled()) {
                eprintln!("[VoiceDrawer] 同步开机自动启动失败: {e}");
            }

            // 仅由开机启动项拉起的进程隐藏到托盘；用户手动双击启动仍显示窗口。
            if cfg.ui.autostart && tray::tray_enabled() && autostart::launched_by_autostart() {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            // 全局快捷键（PRD §3.13）：窗口失焦时也能起停录音 / 开关口令 / 打标记
            shortcuts::apply(app.handle());

            // setup 走完 = 窗口可以显示、前端可以开始 bootstrap
            stage(t0, "setup_done");

            Ok(())
        })
        .on_window_event(|window, event| {
            // 最小化按钮到托盘：仅当托盘总开关和该联动开关都开启时隐藏窗口。
            // Windows 最小化会触发 Resized；is_minimized 再确认一次，避免普通缩放误隐藏。
            if let tauri::WindowEvent::Resized(size) = event {
                if tray::minimize_to_tray()
                    && (window.is_minimized().unwrap_or(false)
                        || (size.width == 0 && size.height == 0))
                {
                    let _ = window.hide();
                }
            }
            // 关闭窗口时最小化到托盘（可配置为真正退出）
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if tray::close_to_tray() {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    // 真正退出：终止托管的本地 embedding server（llama-server）
                    // 与所有登记的子进程（ASR / pandoc 等）
                    kb::embedding::local::stop_all_servers();
                    proc::kill_all_children();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            app_health,
            get_config,
            set_config,
            shortcuts_status,
            get_warnings,
            ui_locale,
            secret_set,
            secret_delete,
            secret_has,
            list_input_devices,
            capture_probe,
            open_mic_settings,
            recording_start,
            recording_stop,
            recording_begin,
            recording_end,
            recording_status,
            diarization_status,
            diarization_apply,
            kws_status,
            kws_load,
            kws_unload,
            kws_set_listening,
            library_list,
            library_add,
            library_remove,
            library_scan,
            recordings_process,
            recordings_stop,
            recording_list,
            recording_delete,
            recording_ignore,
            library_ignored_list,
            recording_reprocess,
            recording_transcribe,
            recording_summarize,
            recording_waveform,
            recording_open_folder,
            recording_archive,
            recording_open_archive,
            archive_open_dir,
            transcript_list,
            transcript_get,
            transcript_save,
            transcript_rename,
            transcript_delete,
            transcript_ignore,
            transcript_ignored_list,
            transcript_create,
            transcript_summarize,
            transcript_polish,
            transcript_minutes_delete,
            recycle_list,
            recycle_restore,
            recycle_purge,
            recycle_empty,
            transcripts_simplify_all,
            search_transcripts,
            kb_status,
            kb_documents,
            kb_document_chunks,
            kb_rebuild,
            kb_sync_transcript,
            kb_ask,
            asr_test,
            llm_test,
            kb_test,
            llm_list_models,
            asr_list_models,
            kb_list_models,
            task_list,
            task_list_by_ids,
            task_cancel,
            task_suspend,
            task_resume,
            task_delete,
            task_retry,
            task_counts,
            task_active_count,
            task_clear,
            tag_list,
            tag_relations,
            tag_attach,
            tag_detach,
            plugin_list_asr,
            plugin_list_embedding,
            plugin_list_exporters,
            plugin_list_ocr,
            plugin_list_pdf_engines,
            ocr_recognize,
            export_environment,
            storage_usage,
            storage_cleanup,
            llm_template_list,
            llm_template_save,
            llm_template_delete,
            llm_template_set_default,
            llm_template_clone,
            doc_library_list,
            doc_library_add,
            doc_library_scan,
            doc_library_remove,
            doc_process,
            export_file,
        ])
        .build(tauri::generate_context!())
        .expect("启动 VoiceDrawer 失败")
        .run(|_app, event| {
            // 不论从窗口关闭、托盘「退出」还是系统注销触发，退出前统一清理。
            // 只停 embedding server 不够：ASR / pandoc 子进程没有句柄托管，
            // 主进程一退就会变成孤儿进程继续占用 CPU 和内存。
            if let tauri::RunEvent::Exit = event {
                if let Some(q) = tasks::TaskQueue::shared() {
                    q.stop();
                }
                kb::embedding::local::stop_all_servers();
                proc::kill_all_children();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 建一条 recording + 可选 transcript + 可选任务行，方便逐分支验证
    fn fixture(
        conn: &rusqlite::Connection,
        uuid: &str,
        status: &str,
        raw: Option<&str>,
        polished: Option<&str>,
        task_status: Option<&str>,
    ) {
        conn.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at)
             VALUES (?1, 'external', ?2, 'h', 1, 0, ?3, 0, 0)",
            rusqlite::params![uuid, format!("C:/tmp/{uuid}.wav"), status],
        )
        .unwrap();
        if raw.is_some() || polished.is_some() {
            conn.execute(
                "INSERT INTO transcript (uuid, recording_uuid, title, raw_asr_text,
                                         polished_text, edit_content, created_at, updated_at)
                 VALUES (?1, ?2, 't', ?3, ?4, '', 0, 0)",
                rusqlite::params![format!("t-{uuid}"), uuid, raw, polished],
            )
            .unwrap();
        }
        if let Some(ts) = task_status {
            conn.execute(
                "INSERT INTO task_queue (recording_uuid, task_type, stage, status, created_at, updated_at)
                 VALUES (?1, 'asr', 'asr', ?2, 0, 0)",
                rusqlite::params![uuid, ts],
            )
            .unwrap();
        }
    }

    fn status_of(conn: &rusqlite::Connection, uuid: &str) -> String {
        conn.query_row(
            "SELECT status FROM recording WHERE uuid = ?1",
            rusqlite::params![uuid],
            |r| r.get(0),
        )
        .unwrap()
    }

    #[test]
    fn settle_stuck_recordings_fills_facts() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();

        // 有提炼稿 → 已整理
        fixture(
            &conn,
            "with-polished",
            "processing",
            Some("原文"),
            Some("提炼"),
            None,
        );
        // 只有转写稿 → 已转写
        fixture(&conn, "only-raw", "processing", Some("原文"), None, None);
        // 什么都没有 → 待处理
        fixture(&conn, "empty", "processing", None, None, None);
        // 还有活跃任务 → 不许动（正在干活）
        fixture(
            &conn,
            "busy",
            "processing",
            Some("原文"),
            None,
            Some("running"),
        );

        let n = settle_stuck_recordings(&conn).unwrap();
        assert_eq!(n, 3, "只应收敛三条没有活跃任务的录音");

        assert_eq!(status_of(&conn, "with-polished"), "success");
        assert_eq!(status_of(&conn, "only-raw"), "transcribed");
        assert_eq!(status_of(&conn, "empty"), "pending");
        assert_eq!(
            status_of(&conn, "busy"),
            "processing",
            "有活跃任务的录音不该被改"
        );
    }

    #[test]
    fn settle_stuck_recordings_ignores_non_processing() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();
        // 已成功的录音即便没有文稿也不该被打回 pending
        fixture(&conn, "done", "success", None, None, None);
        let n = settle_stuck_recordings(&conn).unwrap();
        assert_eq!(n, 0);
        assert_eq!(status_of(&conn, "done"), "success");
    }

    #[test]
    fn recording_delete_cleans_orphans_but_keeps_transcript() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("test.db")).unwrap();
        fixture(&conn, "r1", "success", Some("原文"), None, Some("success"));
        conn.execute("INSERT INTO tag (name, created_at) VALUES ('x', 0)", [])
            .unwrap();
        let tag_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO tag_rel (target_type, target_uuid, tag_id) VALUES ('recording', 'r1', ?1)",
            [tag_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tag_rel (target_type, target_uuid, tag_id) VALUES ('transcript', 't-r1', ?1)",
            [tag_id],
        )
        .unwrap();

        recording_delete_impl(&mut conn, "r1").unwrap();

        let rec: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recording WHERE uuid = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rec, 0);
        let tasks: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM task_queue WHERE recording_uuid = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tasks, 0, "录音的任务行必须一起删掉");
        let rec_tags: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tag_rel WHERE target_type = 'recording' AND target_uuid = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rec_tags, 0, "录音标签关联必须清掉");
        let tr_tags: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tag_rel WHERE target_type = 'transcript' AND target_uuid = 't-r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tr_tags, 1, "文稿标签不应被录音删除连带清掉");

        let rec_uuid: Option<String> = conn
            .query_row(
                "SELECT recording_uuid FROM transcript WHERE uuid = 't-r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rec_uuid, None, "文稿按 PRD 保留，只断开录音关联");
    }

    #[test]
    fn transcript_delete_cleans_index_kb_tags_and_reclaims_recording() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("test.db")).unwrap();
        fixture(&conn, "r2", "success", Some("原文"), None, None);
        conn.execute("INSERT INTO tag (name, created_at) VALUES ('y', 0)", [])
            .unwrap();
        let tag_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO tag_rel (target_type, target_uuid, tag_id) VALUES ('transcript', 't-r2', ?1)",
            [tag_id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO kb_chunk (transcript_uuid, chunk_idx, text, embedding_dim, created_at)
             VALUES ('t-r2', 0, '块', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO kb_doc_state (transcript_uuid, chunk_count) VALUES ('t-r2', 1)",
            [],
        )
        .unwrap();

        transcript_delete_impl(&mut conn, "t-r2").unwrap();

        let left: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transcript WHERE uuid = 't-r2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
        let chunks: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kb_chunk WHERE transcript_uuid = 't-r2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(chunks, 0, "知识库块必须同步删除");
        let state: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kb_doc_state WHERE transcript_uuid = 't-r2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(state, 0, "增量索引状态必须一并清掉");
        let tags: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tag_rel WHERE target_type = 'transcript' AND target_uuid = 't-r2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tags, 0);
        assert_eq!(
            status_of(&conn, "r2"),
            "pending",
            "没有文稿了，录音不应继续显示已转写"
        );
    }

    #[test]
    fn tag_relations_are_grouped_and_filtered_by_type() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();
        conn.execute("INSERT INTO tag (name, created_at) VALUES ('会议', 0)", [])
            .unwrap();
        let meeting = conn.last_insert_rowid();
        conn.execute("INSERT INTO tag (name, created_at) VALUES ('待办', 0)", [])
            .unwrap();
        let todo = conn.last_insert_rowid();

        for (kind, uuid, tag) in [
            ("transcript", "t1", meeting),
            ("transcript", "t1", todo),
            ("transcript", "t2", meeting),
            ("recording", "r1", meeting),
        ] {
            conn.execute(
                "INSERT INTO tag_rel (target_type, target_uuid, tag_id) VALUES (?1, ?2, ?3)",
                rusqlite::params![kind, uuid, tag],
            )
            .unwrap();
        }

        let tr = tag_relations_impl(&conn, "transcript").unwrap();
        assert_eq!(tr.len(), 3, "文稿标签关联应一次全部返回");
        assert_eq!(
            tr.iter().filter(|x| x.target_uuid == "t1").count(),
            2,
            "同一对象的多个标签都要保留"
        );
        let rec = tag_relations_impl(&conn, "recording").unwrap();
        assert_eq!(rec.len(), 1);
        assert_eq!(rec[0].target_uuid, "r1");
        assert!(
            tag_relations_impl(&conn, "bogus").unwrap().is_empty(),
            "未知对象类型不应泄露其他关联"
        );
    }

    #[test]
    fn library_conflict_rejects_overlapping_directories() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("rec");
        let child = parent.join("sub");
        std::fs::create_dir_all(&child).unwrap();
        let parent = normalize_library_path(parent.to_str().unwrap()).unwrap();
        let child = normalize_library_path(child.to_str().unwrap()).unwrap();

        let conn = db::open(&root.path().join("test.db")).unwrap();
        // 先挂父目录
        conn.execute(
            "INSERT INTO library (name, path, kind, enabled, created_at)
             VALUES ('rec', ?1, 'external', 1, 1)",
            rusqlite::params![parent.display().to_string()],
        )
        .unwrap();

        // 同一目录（即使写法不同）应复用
        assert!(matches!(
            library_conflict(&conn, &parent).unwrap(),
            LibraryConflict::Reuse { .. }
        ));
        // 子目录应被拒绝
        match library_conflict(&conn, &child).unwrap() {
            LibraryConflict::Overlap(name) => assert_eq!(name, "rec"),
            _ => panic!("子目录必须判定为重叠"),
        }

        // 反过来：已有子目录时，添加父目录也要拒绝
        let conn2 = db::open(&root.path().join("test2.db")).unwrap();
        conn2
            .execute(
                "INSERT INTO library (name, path, kind, enabled, created_at)
                 VALUES ('sub', ?1, 'external', 1, 1)",
                rusqlite::params![child.display().to_string()],
            )
            .unwrap();
        assert!(matches!(
            library_conflict(&conn2, &parent).unwrap(),
            LibraryConflict::Overlap(_)
        ));
    }

    #[test]
    fn normalize_library_path_requires_directory() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.wav");
        std::fs::write(&file, b"x").unwrap();
        assert!(
            normalize_library_path(file.to_str().unwrap()).is_err(),
            "文件路径不能当录音库"
        );
        assert!(normalize_library_path("Z:/definitely/not/here/xyz").is_err());
    }

    #[test]
    fn library_remove_scopes_to_audio_and_keeps_recording_identity() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();
        let shared = dir.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let path = shared.display().to_string();

        conn.execute(
            "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
             VALUES ('录音', ?1, 'external', 'audio', 1, 0)",
            rusqlite::params![path],
        )
        .unwrap();
        let audio_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
             VALUES ('文档', ?1, 'external', 'document', 1, 0)",
            rusqlite::params![path],
        )
        .unwrap();
        let doc_id = conn.last_insert_rowid();

        let raw = shared.join("a.wav").display().to_string();
        conn.execute(
            "INSERT INTO recording (uuid, library_id, source_type, raw_file_path, content_hash,
                                     file_size, mtime, status, created_at, updated_at)
             VALUES ('r1', ?1, 'external', ?2, 'h', 1, 0, 'pending', 0, 0)",
            rusqlite::params![audio_id, raw],
        )
        .unwrap();

        library_remove_impl(&conn, audio_id).unwrap();

        let enabled = |id: i64| -> i64 {
            conn.query_row(
                "SELECT enabled FROM library WHERE id = ?1",
                rusqlite::params![id],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(enabled(audio_id), 0, "被移除的音频库应停用");
        assert_eq!(enabled(doc_id), 1, "同路径的文档库不能被一起停用");
        let lib: Option<i64> = conn
            .query_row(
                "SELECT library_id FROM recording WHERE uuid = 'r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            lib,
            Some(audio_id),
            "记录身份 (library_id, raw_file_path) 不能清空"
        );

        // 误把文档库 id 传给录音库命令，也不能停用文档库。
        library_remove_impl(&conn, doc_id).unwrap();
        assert_eq!(enabled(doc_id), 1, "library_remove 不得停用文档库");

        // 重新启用走 library_upsert：复用原 id、不插新行；旧录音仍按原身份存在，
        // 扫描按 (library_id, raw_file_path) 能命中同一行，不会重复入库。
        let (id, created) = library_upsert(&conn, "录音", &path, 2).unwrap();
        assert_eq!(id, audio_id);
        assert!(!created);
        assert_eq!(enabled(audio_id), 1);
        let libs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM library WHERE path = ?1 AND media_kind = 'audio'",
                rusqlite::params![path],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(libs, 1);
        let same: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM recording WHERE library_id = ?1 AND raw_file_path = ?2",
                rusqlite::params![audio_id, raw],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(same, 1, "重新启用后扫描仍应按原身份命中同一行");
    }

    #[test]
    fn library_upsert_reuses_same_path() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();

        let (id1, created1) = library_upsert(&conn, "A", "/media/rec", 1).unwrap();
        assert!(created1, "首次添加应新建");

        let (id2, created2) = library_upsert(&conn, "B", "/media/rec", 2).unwrap();
        assert!(!created2, "同一路径不应新建第二个库");
        assert_eq!(id1, id2);

        // 停用后再添加：复用同一行并重新启用，而不是插入新行
        conn.execute(
            "UPDATE library SET enabled = 0 WHERE id = ?1",
            rusqlite::params![id1],
        )
        .unwrap();
        let (id3, created3) = library_upsert(&conn, "C", "/media/rec", 3).unwrap();
        assert!(!created3);
        assert_eq!(id3, id1);

        let (enabled, name): (i64, String) = conn
            .query_row(
                "SELECT enabled, name FROM library WHERE id = ?1",
                rusqlite::params![id1],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(enabled, 1, "重新添加应把停用的库启用");
        assert_eq!(name, "C", "重新启用时应更新显示名");
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM library", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1, "始终只应有一行库记录");
    }

    #[test]
    fn simplify_all_converts_transcript_but_not_user_edits() {
        let dir = tempfile::tempdir().unwrap();
        let conn = db::open(&dir.path().join("test.db")).unwrap();
        conn.execute(
            "INSERT INTO transcript (uuid, title, raw_asr_text, polished_text, edit_content,
                                     created_at, updated_at)
             VALUES ('t1', '測試文稿', '這是原始的轉寫稿。', '這是提煉稿。', '我手寫的編輯稿。', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript_segment (transcript_uuid, idx, start_ms, end_ms, text)
             VALUES ('t1', 0, 0, 1000, '這是一段轉寫。')",
            [],
        )
        .unwrap();

        let n = simplify_all_transcripts(&conn).unwrap();
        assert_eq!(n, 1);

        let (raw, polished, edit): (String, String, String) = conn
            .query_row(
                "SELECT raw_asr_text, polished_text, edit_content FROM transcript WHERE uuid = 't1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(raw, "这是原始的转写稿。");
        assert_eq!(polished, "这是提炼稿。");
        assert_eq!(edit, "我手寫的編輯稿。", "用户手写的编辑稿绝不能被改写");

        let seg: String = conn
            .query_row(
                "SELECT text FROM transcript_segment WHERE transcript_uuid = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(seg, "这是一段转写。");

        // 已经是简体了，再跑一次不应再算改动
        assert_eq!(simplify_all_transcripts(&conn).unwrap(), 0);
    }

    #[test]
    fn char_count_ignores_whitespace_and_follows_editor_priority() {
        assert_eq!(count_chars("你好 世界\n"), 4);
        assert_eq!(count_chars("a b\tc"), 3);
        assert_eq!(count_chars(""), 0);

        assert_eq!(display_text("改过", Some("提炼"), Some("原始")), "改过");
        assert_eq!(display_text("", Some("提炼"), Some("原始")), "提炼");
        assert_eq!(display_text("", Some(""), Some("原始")), "原始");
        // 纯空白也算「有内容」：与前端 `edit || polished || raw` 一致
        assert_eq!(display_text(" ", Some("提炼"), None), " ");
    }

    #[test]
    fn transcript_list_reports_editor_and_refined_char_counts() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, title, raw_asr_text, polished_text, edit_content, created_at, updated_at)
             VALUES
                ('edit', '有编辑', '原始 文本', '提 炼', '改 过 的', 0, 3),
                ('raw', '只有原始', '原 始 文 本', NULL, '', 0, 2),
                ('polish', '只有提炼', '原始', '提 炼 稿', '', 0, 1)",
            [],
        )
        .unwrap();

        let items = transcript_list_impl(&conn).unwrap();
        let get = |uuid: &str| items.iter().find(|i| i.uuid == uuid).unwrap();

        // 编辑稿优先：3 个非空白字；纪要字数只算提炼稿：2 个
        assert_eq!(get("edit").char_count, 3);
        assert_eq!(get("edit").refined_char_count, 2);
        // 没有编辑稿 / 提炼稿时回落到原始 ASR
        assert_eq!(get("raw").char_count, 4);
        assert_eq!(get("raw").refined_char_count, 0);
        // 有提炼稿但没有编辑时，原稿库展示提炼稿，两边字数一致
        assert_eq!(get("polish").char_count, 3);
        assert_eq!(get("polish").refined_char_count, 3);
    }

    #[test]
    fn list_queries_expose_asr_engine_and_legacy_model_fallback() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at, asr_model, asr_engine)
             VALUES
                ('new', 'external', '/tmp/new.wav', 'h', 1, 0, 'done', 0, 2,
                 'whisper-1', 'remote:whisper-1'),
                ('legacy', 'external', '/tmp/legacy.wav', 'h', 1, 0, 'done', 0, 1,
                 'ggml-small.bin', NULL)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, recording_uuid, title, raw_asr_text, source, created_at, updated_at,
                 asr_model, asr_engine)
             VALUES
                ('t-new', 'new', '新记录', '正文', 'recording', 0, 2,
                 'whisper-1', 'remote:whisper-1'),
                ('t-legacy', 'legacy', '旧记录', '正文', 'recording', 0, 1,
                 'ggml-small.bin', NULL)",
            [],
        )
        .unwrap();

        let recs = recording_list_impl(&conn).unwrap();
        let rec = |uuid: &str| recs.iter().find(|r| r.uuid == uuid).unwrap();
        assert_eq!(rec("new").asr_engine.as_deref(), Some("remote:whisper-1"));
        assert_eq!(rec("new").asr_model.as_deref(), Some("whisper-1"));
        assert!(rec("legacy").asr_engine.is_none());
        assert_eq!(rec("legacy").asr_model.as_deref(), Some("ggml-small.bin"));

        let rows = transcript_list_impl(&conn).unwrap();
        let row = |uuid: &str| rows.iter().find(|r| r.uuid == uuid).unwrap();
        assert_eq!(row("t-new").asr_engine.as_deref(), Some("remote:whisper-1"));
        assert_eq!(row("t-new").asr_model.as_deref(), Some("whisper-1"));
        assert!(row("t-legacy").asr_engine.is_none());
        assert_eq!(row("t-legacy").asr_model.as_deref(), Some("ggml-small.bin"));
    }

    #[test]
    fn transcript_file_type_is_markdown_for_derived_docs_not_recording_extension() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO recording
                (uuid, source_type, raw_file_path, content_hash, file_size, mtime,
                 status, created_at, updated_at)
             VALUES
                ('rec-mp4', 'external', 'C:/视频/会议.MP4', 'h', 1, 0, 'pending', 0, 0),
                ('rec-m4a', 'external', 'C:/语音/采访.M4A', 'h', 1, 0, 'pending', 0, 0),
                ('rec-noext', 'external', 'C:/语音/无扩展名', 'h', 1, 0, 'pending', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, recording_uuid, title, doc_path, source, created_at, updated_at)
             VALUES
                ('doc-md', NULL, '不是标题里的 pdf', 'C:/资料/会议记录.MD', 'document', 0, 0),
                ('doc-pdf', NULL, '扫描文档', 'C:/资料/报告.PDF', 'document', 0, 0),
                ('doc-noext', NULL, '无扩展名文档', 'C:/资料/README', 'document', 0, 0),
                ('doc-nopath', NULL, '缺少源路径的文档', NULL, 'document', 0, 0),
                ('rec-mp4', 'rec-mp4', 'mp4 转写', NULL, 'recording', 0, 0),
                ('rec-m4a', 'rec-m4a', 'm4a 转写', NULL, 'recording', 0, 0),
                ('blank', NULL, '新建空白文稿', NULL, 'recording', 0, 0)",
            [],
        )
        .unwrap();

        let recs = recording_list_impl(&conn).unwrap();
        let rec = |uuid: &str| recs.iter().find(|r| r.uuid == uuid).unwrap();
        // 录音库展示的是录音源文件本身，仍保留音频/视频扩展名。
        assert_eq!(rec("rec-mp4").file_type, "mp4");
        assert_eq!(rec("rec-m4a").file_type, "m4a");
        assert_eq!(rec("rec-noext").file_type, "");

        let rows = transcript_list_impl(&conn).unwrap();
        let row = |uuid: &str| rows.iter().find(|r| r.uuid == uuid).unwrap();
        assert_eq!(row("doc-md").file_type, "md");
        assert_eq!(row("doc-pdf").file_type, "pdf");
        assert_eq!(row("doc-noext").file_type, "");
        assert_eq!(row("doc-nopath").file_type, "");
        // 转写产物在应用内是 Markdown 文稿，不能显示关联录音的 mp4/m4a 扩展名。
        assert_eq!(row("rec-mp4").file_type, "md");
        assert_eq!(row("rec-m4a").file_type, "md");
        assert_eq!(row("blank").file_type, "md");
        assert_eq!(row("doc-md").title, "不是标题里的 pdf");

        // 详情与列表共用同一口径。
        assert_eq!(
            transcript_file_type_by_uuid(&conn, "doc-pdf").unwrap(),
            "pdf"
        );
        assert_eq!(
            transcript_file_type_by_uuid(&conn, "rec-mp4").unwrap(),
            "md"
        );
        assert_eq!(transcript_file_type_by_uuid(&conn, "blank").unwrap(), "md");
    }

    #[test]
    fn list_queries_report_database_errors_instead_of_empty_lists() {
        // 正常空库必须返回 Ok(空数组)。
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        assert!(recording_list_impl(&conn).unwrap().is_empty());
        assert!(transcript_list_impl(&conn).unwrap().is_empty());
        assert!(tag_list_impl(&conn).unwrap().is_empty());
        assert!(tag_relations_impl(&conn, "recording").unwrap().is_empty());

        // 故障注入：未迁移的库缺表 → 每个列表查询都返回可翻译的错误，而不是冒充「暂无数据」。
        let broken = rusqlite::Connection::open_in_memory().unwrap();
        let assert_query_error = |name: &str, err: AppError| {
            assert_eq!(err.code, "database.queryFailed", "{name}");
            assert!(
                err.params.get("detail").is_some_and(|d| !d.is_empty()),
                "{name} 应保留 SQLite 原始细节"
            );
        };
        assert_query_error("录音", recording_list_impl(&broken).unwrap_err());
        assert_query_error("文稿", transcript_list_impl(&broken).unwrap_err());
        assert_query_error("标签", tag_list_impl(&broken).unwrap_err());
        assert_query_error(
            "标签关联",
            tag_relations_impl(&broken, "recording").unwrap_err(),
        );
    }

    #[test]
    fn doc_polish_is_dropped_when_document_changed_during_llm_call() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, title, raw_asr_text, polished_text, edit_content, source, doc_hash, created_at, updated_at)
             VALUES ('doc-1', '会议', '新正文', NULL, '', 'document', 'hash-new', 0, 0)",
            [],
        )
        .unwrap();

        // LLM 调用开始时读到的还是旧正文（doc_hash = hash-old）；期间文档被扫描更新为 hash-new。
        let applied =
            apply_doc_polish_if_current(&conn, "doc-1", Some("hash-old"), "旧纪要", "m").unwrap();
        assert!(!applied, "内容已变更的文档不能写回旧整理稿");

        let (polished, model, raw): (Option<String>, Option<String>, String) = conn
            .query_row(
                "SELECT polished_text, llm_model, raw_asr_text FROM transcript WHERE uuid = 'doc-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert!(polished.is_none(), "新文档的整理稿不能被旧结果覆盖");
        assert!(model.is_none());
        assert_eq!(raw, "新正文");
        assert!(
            crate::search::Searcher::new(&conn)
                .search("旧纪要", 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn doc_polish_writes_and_reindexes_while_document_is_unchanged() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, title, raw_asr_text, polished_text, llm_model, edit_content, source, doc_hash, created_at, updated_at)
             VALUES ('doc-1', '会议', '新正文', '旧纪要词', 'm1', '', 'document', 'hash-1', 0, 0)",
            [],
        )
        .unwrap();
        crate::reindex_transcript(&conn, "doc-1").unwrap();
        let searcher = crate::search::Searcher::new(&conn);
        assert_eq!(searcher.search("旧纪要词", 10).unwrap().len(), 1);

        let applied =
            apply_doc_polish_if_current(&conn, "doc-1", Some("hash-1"), "新纪要量子纠缠", "m2")
                .unwrap();
        assert!(applied, "内容未变时必须写回新整理稿");

        let (polished, model): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT polished_text, llm_model FROM transcript WHERE uuid = 'doc-1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(polished.as_deref(), Some("新纪要量子纠缠"));
        assert_eq!(model.as_deref(), Some("m2"));
        assert_eq!(
            searcher.search("量子纠缠", 10).unwrap().len(),
            1,
            "新整理稿应可检索"
        );
        assert!(
            searcher.search("旧纪要词", 10).unwrap().is_empty(),
            "旧整理稿应从索引移除"
        );
    }

    #[test]
    fn doc_library_add_reuses_canonical_path_spelling_variants() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let raw = dir.path().to_string_lossy().to_string();
        let canonical = normalize_library_path(&raw).unwrap();
        let variant = format!("{}{}", raw, std::path::MAIN_SEPARATOR);

        let first = doc_library_add_impl(&conn, &raw, Some("文档")).unwrap();
        let second = doc_library_add_impl(&conn, &variant, Some("又改名")).unwrap();
        assert_eq!(second, first, "同一目录的路径拼写变体必须复用同一个文档库");
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM library WHERE media_kind = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "规范化后不能插出第二个文档库");
        let stored: String = conn
            .query_row("SELECT path FROM library WHERE id = ?1", [first], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, canonical.to_string_lossy());
    }

    #[test]
    fn doc_library_add_rejects_parent_child_overlap() {
        let root = tempfile::tempdir().unwrap();
        let parent = root.path().join("docs");
        let child = parent.join("sub");
        std::fs::create_dir_all(&child).unwrap();
        let parent_s = parent.to_string_lossy().to_string();
        let child_s = child.to_string_lossy().to_string();

        // 先挂父目录：子目录必须被拒绝
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        doc_library_add_impl(&conn, &parent_s, Some("文档")).unwrap();
        let err = doc_library_add_impl(&conn, &child_s, None).unwrap_err();
        assert_eq!(
            err.code, "library.pathOverlap",
            "子目录应与父文档库判为重叠"
        );
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM library WHERE media_kind = 'document'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "被拒绝的重叠目录不得插入新库");

        // 反过来：先挂子目录，再挂父目录也必须拒绝
        let conn2 = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn2).unwrap();
        doc_library_add_impl(&conn2, &child_s, Some("子文档")).unwrap();
        let err = doc_library_add_impl(&conn2, &parent_s, None).unwrap_err();
        assert_eq!(
            err.code, "library.pathOverlap",
            "父目录应与子文档库判为重叠"
        );
    }

    #[test]
    fn polish_entry_requires_polished_text() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at)
             VALUES ('rec-1', 'external', 'C:/tmp/rec.wav', 'h', 1, 0, 'success', 0, 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO transcript
                (uuid, recording_uuid, title, raw_asr_text, polished_text, edit_content, created_at, updated_at)
             VALUES
                ('t-raw', 'rec-1', '原文', '原始转写', NULL, '', 0, 1),
                ('t-edit', 'rec-1', '编辑稿', '原始转写', NULL, '用户编辑的稿子', 0, 2),
                ('t-polished', 'rec-1', '纪要稿', '原始转写', '整理后的纪要', '用户编辑', 0, 3)",
            [],
        )
        .unwrap();

        // 润色的输入/目标是 polished_text（PRD 3.7.3）：只有原文或编辑稿时入口就应拒绝，
        // 不能先入队再由执行器失败。
        assert_eq!(
            polish_recording_uuid(&conn, "t-raw").unwrap_err().code,
            "transcript.noPolishedText"
        );
        assert_eq!(
            polish_recording_uuid(&conn, "t-edit").unwrap_err().code,
            "transcript.noPolishedText"
        );
        assert_eq!(polish_recording_uuid(&conn, "t-polished").unwrap(), "rec-1");
        assert_eq!(
            polish_recording_uuid(&conn, "missing").unwrap_err().code,
            "transcript.notFound"
        );
    }

    #[test]
    fn audio_library_roots_only_returns_enabled_audio_libraries() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO library (name, path, kind, media_kind, enabled, created_at)
             VALUES ('audio-on', '/tmp/a', 'external', 'audio', 1, 0),
                    ('audio-off', '/tmp/b', 'external', 'audio', 0, 0),
                    ('docs', '/tmp/c', 'external', 'document', 1, 0);",
        )
        .unwrap();

        let roots = audio_library_roots(&conn).unwrap();
        let paths: Vec<&str> = roots.iter().map(|(_, p)| p.as_str()).collect();
        assert_eq!(paths, vec!["/tmp/a"], "只能返回已启用的音频库");
    }

    #[test]
    fn pending_asr_candidates_excludes_ignored_recordings() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        crate::db::migrate(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO recording (uuid, source_type, raw_file_path, content_hash,
                                    file_size, mtime, status, created_at, updated_at, ignored)
             VALUES ('normal', 'external', 'C:/tmp/normal.wav', 'h', 1, 0, 'pending', 0, 0, 0),
                    ('ignored', 'external', 'C:/tmp/ignored.wav', 'h', 1, 0, 'pending', 0, 0, 1);",
        )
        .unwrap();

        let candidates = pending_asr_candidates(&conn).unwrap();
        let uuids: Vec<&str> = candidates.iter().map(|(u, _)| u.as_str()).collect();
        assert_eq!(
            uuids,
            vec!["normal"],
            "被忽略的录音不得被「开始转写」重新入队"
        );
    }

    #[test]
    fn kb_failed_batch_is_requeued_and_retry_backoff_is_capped() {
        {
            let mut guard = kb_pending().lock().unwrap();
            guard.clear();
        }
        assert!(kb_requeue_failed(&["doc-1".to_string(), String::new()]));
        {
            let guard = kb_pending().lock().unwrap();
            assert!(
                guard.contains("doc-1"),
                "最终失败的文稿 uuid 必须重新进入待同步集合"
            );
            assert!(guard.contains(""), "空串代表全量增量，也要保留");
        }
        kb_pending().lock().unwrap().clear();

        assert_eq!(kb_retry_delay_secs(0), KB_SYNC_WINDOW_SECS);
        assert_eq!(kb_retry_delay_secs(1), KB_SYNC_WINDOW_SECS * 2);
        assert_eq!(kb_retry_delay_secs(99), 300, "连续失败退避封顶 5 分钟");

        assert!(kb_sync_error_is_fatal("未配置 embedding 服务: 缺少地址"));
        assert!(kb_sync_error_is_fatal("embedding 鉴权失败: 401"));
        assert!(kb_sync_error_is_fatal(
            "本地 embedding 插件错误: 缺少模型文件"
        ));
        assert!(kb_sync_error_is_fatal("知识库已在模型设置中停用"));
        assert!(!kb_sync_error_is_fatal("网络连接超时，请稍后重试"));

        // 同批既有全量增量又列出具体 uuid：只保留全量，避免重复同步
        assert_eq!(
            normalize_kb_batch(vec![
                "doc-1".to_string(),
                String::new(),
                "doc-2".to_string(),
            ]),
            vec![String::new()]
        );
        assert_eq!(
            normalize_kb_batch(vec!["doc-1".to_string(), "doc-2".to_string()]),
            vec!["doc-1".to_string(), "doc-2".to_string()]
        );
    }
}
