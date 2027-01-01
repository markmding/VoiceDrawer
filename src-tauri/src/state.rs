//! VoiceDrawer · 声屉 —— 应用状态
//!
//! Tauri 的共享状态：数据库连接、配置、录音器、任务队列。
//!
//! 数据库连接放在 `Mutex` 里共享（单用户桌面应用，写入频率低）。
//! 录音器放在 `Mutex` 里，因为 cpal 的 Stream 不是 Sync 的。

use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::audio::SharedStateHandle;
use crate::audio::capture::Recorder;
use crate::config::AppConfig;
use crate::kws::KwsEngine;
use crate::tasks::TaskQueue;

/// 取锁；中毒时取回内部值。
///
/// 配置与警告只保护内存里的最新快照，持锁线程 panic 不代表数据损坏。
/// 旧实现读失败回落默认配置（程序继续用错配置跑）、写失败 `unwrap()` panic，
/// 两种都比「继续用最后的快照」更糟。
fn lock_or_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    match m.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// 应用共享状态
pub struct AppState {
    /// 数据库连接
    pub db: Arc<Mutex<Connection>>,
    /// 当前配置
    pub config: Arc<Mutex<AppConfig>>,
    /// 录音器（启动采集后存在）
    pub recorder: Mutex<Option<Recorder>>,
    /// 本次录音的入库 uuid（`recording_begin` 生成，`recording_end` 复用）。
    ///
    /// 文件名里的 uuid 与 `recording.uuid` 必须是同一个：否则把数据目录挂成
    /// 录音库时，扫描会按路径再建一条新记录，同一段音频重复入库、重复转写。
    pub pending_recording: Mutex<Option<String>>,
    /// 录音共享状态（前端可读）
    pub capture_state: SharedStateHandle,
    /// 任务队列
    pub tasks: Arc<TaskQueue>,
    /// 关键词唤醒引擎（模型就绪且启用时存在）
    pub kws: Mutex<Option<std::sync::Arc<KwsEngine>>>,
    /// 配置中的警告（带稳定 code，由前端翻译）
    pub warnings: Mutex<Vec<crate::warn::UserNotice>>,
    /// 全局快捷键注册失败项（启动时与每次保存设置后刷新）
    pub shortcut_failures: Mutex<Vec<crate::shortcuts::ShortcutFailure>>,
    /// 导出环境体检缓存：(pandoc 路径, 探测时间, 结果)。
    /// 体检要跑 `pandoc --version` 子进程并扫 PDF 引擎/字体，原稿库、编辑器、
    /// 插件页都会用到；没有缓存时每进一个页面就冻结一次。
    pub export_env_cache:
        Mutex<Option<(String, std::time::Instant, crate::types::ExportEnvironment)>>,
    /// 流水线句柄（启动完成前为空，之后用于删除录音时清理分片缓存）。
    pub pipeline: std::sync::OnceLock<Arc<crate::pipeline::Pipeline>>,
}

impl AppState {
    /// 创建应用状态
    pub fn new(
        db: Arc<Mutex<Connection>>,
        config: Arc<Mutex<AppConfig>>,
        tasks: Arc<TaskQueue>,
    ) -> Self {
        let warnings = lock_or_recover(&config).validate();
        Self {
            db,
            config,
            recorder: Mutex::new(None),
            pending_recording: Mutex::new(None),
            capture_state: std::sync::Arc::new(crate::audio::SharedState::new(
                crate::audio::capture::TARGET_SAMPLE_RATE,
            )),
            tasks,
            kws: Mutex::new(None),
            warnings: Mutex::new(warnings),
            shortcut_failures: Mutex::new(Vec::new()),
            export_env_cache: Mutex::new(None),
            pipeline: std::sync::OnceLock::new(),
        }
    }

    /// 取配置副本
    pub fn config(&self) -> AppConfig {
        lock_or_recover(&self.config).clone()
    }

    /// 取配置共享句柄（供 Pipeline 使用）
    pub fn config_handle(&self) -> Arc<Mutex<AppConfig>> {
        self.config.clone()
    }

    /// 保存配置
    pub fn set_config(&self, mut cfg: AppConfig) -> Result<(), String> {
        // 写盘前统一空串 / 越界数值的语义，避免把 `""` 或 `0` 存成「有效值」
        cfg.normalize();
        let path = crate::paths::config_path()?;
        cfg.save(&path)?;
        let warnings = cfg.validate();
        *lock_or_recover(&self.warnings) = warnings;
        *lock_or_recover(&self.config) = cfg;
        Ok(())
    }

    /// 取警告列表
    pub fn warnings(&self) -> Vec<crate::warn::UserNotice> {
        lock_or_recover(&self.warnings).clone()
    }

    /// 追加一条启动期警告（如配置迁移提示），置顶显示。
    ///
    /// 放在这里而不是只 `eprintln!`：配置迁移会**改变用户已有的行为**
    /// （自动转写从开变关），只在控制台打一行等于没告知。
    pub fn push_warning(&self, msg: crate::warn::UserNotice) {
        let mut list = lock_or_recover(&self.warnings);
        if !list.iter().any(|w| w == &msg) {
            list.insert(0, msg);
        }
    }
}
