//! VoiceDrawer · 声屉 —— 数据目录与路径管理
//!
//! 数据目录结构：
//! ```text
//! {数据目录}/
//! ├── app.db              SQLite 主库
//! ├── config.json         基础配置（不含任何密钥）
//! ├── health.json         模型健康检查结果
//! ├── assets/             录音文件
//! │   ├── raw/            原始录音（raw_{ts}_{uuid}.wav）
//! │   └── archive/        归档录音（{date}_{location}_{topic}_{speakers}.wav）
//! ├── tmp/chunks/         分片临时文件（任务结束即清）
//! ├── plugins/
//! │   ├── asr/            本地 ASR 插件
//! │   ├── embedding/      本地向量模型插件（llama.cpp）
//! │   └── exporters/      pandoc 导出插件（Lua filter）
//! └── models/             模型回退目录（见下方查找顺序）
//! ```
//!
//! 环境变量 `VOICEDRAWER_DATA_DIR` 可覆盖数据目录（用于测试与便携模式）。
//!
//! 模型目录**不只认数据目录**：查找顺序是 exe 同级 `models/` → 仓库根 `models/`
//! （仅 debug）→ 数据目录 `models/`，先命中者生效（见 [`find_model_dir`]）。

use std::path::{Path, PathBuf};

/// 数据目录环境变量名
pub const DATA_DIR_ENV: &str = "VOICEDRAWER_DATA_DIR";

/// 应用标识（用于目录命名与 keyring service 名）
pub const APP_ID: &str = "voicedrawer";

/// 解析数据目录。
///
/// 优先级：
/// 1. `VOICEDRAWER_DATA_DIR` 环境变量
/// 2. 系统标准应用数据目录
pub fn data_dir() -> Result<PathBuf, String> {
    if let Ok(custom) = std::env::var(DATA_DIR_ENV) {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            // 相对路径相对的是**进程 CWD**：从桌面快捷方式、开机自启、命令行
            // 启动时各不相同，同一个配置会指向不同目录。宁可启动报错。
            if !p.is_absolute() {
                return Err(format!("{DATA_DIR_ENV} 必须是绝对路径（当前为 {trimmed}）"));
            }
            return Ok(p);
        }
    }

    let base = dirs_data_dir().ok_or_else(|| {
        "无法定位系统应用数据目录，请设置 VOICEDRAWER_DATA_DIR 环境变量".to_string()
    })?;
    Ok(base.join(APP_ID))
}

/// 应用回收站目录（用户数据的临时存放处；到期/清空时交给系统回收站，绝不直接硬删）。
pub fn recycle_dir() -> Result<PathBuf, String> {
    let d = data_dir()?.join("recycle_bin");
    std::fs::create_dir_all(&d).map_err(|e| format!("创建回收站目录失败 {}: {e}", d.display()))?;
    Ok(d)
}

fn dirs_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    }
    #[cfg(target_os = "linux")]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

/// 在给定根目录下创建全部数据子目录（纯路径函数，便于隔离测试）。
fn ensure_data_dirs_at(root: &Path) -> Result<(), String> {
    for sub in ["assets/raw", "assets/archive", "tmp/chunks", "models"] {
        std::fs::create_dir_all(root.join(sub))
            .map_err(|e| format!("创建目录 {} 失败: {e}", root.join(sub).display()))?;
    }
    for kind in crate::plugins::PluginKind::ALL {
        let dir = root.join("plugins").join(kind.dir_name());
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("创建目录 {} 失败: {e}", dir.display()))?;
    }
    Ok(())
}

/// 确保数据目录下所有子目录存在。
pub fn ensure_dirs() -> Result<PathBuf, String> {
    let root = data_dir()?;
    ensure_data_dirs_at(&root)?;
    Ok(root)
}

/// 数据库文件路径
pub fn db_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("app.db"))
}

/// 配置文件路径（不含密钥）
pub fn config_path() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("config.json"))
}

/// 插件根目录
pub fn plugins_dir() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("plugins"))
}

/// 本地 ASR 插件目录
pub fn asr_plugins_dir() -> Result<PathBuf, String> {
    Ok(plugins_dir()?.join("asr"))
}

/// pandoc 导出插件目录（用户自己的，可写）
pub fn exporter_plugins_dir() -> Result<PathBuf, String> {
    Ok(plugins_dir()?.join("exporters"))
}

/// 本地向量模型插件目录（llama.cpp GGUF 包装）
pub fn embedding_plugins_dir() -> Result<PathBuf, String> {
    Ok(plugins_dir()?.join("embedding"))
}

/// 随程序发行的插件目录。
///
/// 便携包的结构是 `VoiceDrawer/{VoiceDrawer.exe, plugins/, readme.md}`，
/// 所以 release 下取 **exe 同级**的 `plugins/`；开发模式下 exe 在
/// `src-tauri/target/debug`，同级没有插件，改用仓库根目录的 `plugins/`。
///
/// 只读取、不复制进数据目录：复制会让「升级后示例插件还是旧的」，
/// 也会覆盖用户改过的插件。
pub fn bundled_plugins_dir() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()?
        .join("plugins");
    #[cfg(not(debug_assertions))]
    let base = std::env::current_exe().ok()?.parent()?.join("plugins");

    base.is_dir().then_some(base)
}

/// 随程序发行的导出插件目录
pub fn bundled_exporter_plugins_dir() -> Option<PathBuf> {
    let dir = bundled_plugins_dir()?.join("exporters");
    dir.is_dir().then_some(dir)
}

/// 模型根目录的候选位置，从高优先级到低优先级。
///
/// 顺序：**exe 同级** `models/` → **仓库根** `models/`（仅 debug）→ **数据目录** `models/`。
///
/// 原先只认数据目录，便携包用户得先把模型拷到 `%APPDATA%` 才能用；
/// 现在把模型和 exe 放一起即可，解压即用、换机器带着走。
/// 只读查找，不复制、不移动模型文件。
pub fn model_root_candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();

    // ① 主程序目录旁
    if let Some(parent) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        push_unique(&mut out, parent.join("models"));
    }

    // ② 仓库根（开发时不用往用户目录塞模型）
    #[cfg(debug_assertions)]
    if let Some(root) = PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent() {
        push_unique(&mut out, root.join("models"));
    }

    // ③ 用户数据目录
    if let Ok(dir) = data_dir() {
        push_unique(&mut out, dir.join("models"));
    }

    out
}

fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

/// 一次模型目录查找的结果
#[derive(Debug, Clone)]
pub struct ModelDirLookup {
    /// 实际命中的目录；三者都不存在时为 `None`
    pub resolved: Option<PathBuf>,
    /// 依次搜索过的绝对路径（缺失时原样展示给用户）
    pub searched: Vec<PathBuf>,
}

/// 按 [`model_root_candidates`] 的顺序查找 `<root>/<sub>`（如 `kws`、`diarization`）。
///
/// 先命中者生效。全部缺失时 `resolved` 为 `None`，`searched` 仍列出每个候选，
/// 让提示能说清「找过哪些路径」，而不是含糊地要求用户「把模型放到 models 目录」。
pub fn find_model_dir(sub: &str) -> ModelDirLookup {
    find_model_dir_in(&model_root_candidates(), sub)
}

fn find_model_dir_in(roots: &[PathBuf], sub: &str) -> ModelDirLookup {
    let searched: Vec<PathBuf> = roots.iter().map(|root| root.join(sub)).collect();
    let resolved = searched.iter().find(|p| p.is_dir()).cloned();
    ModelDirLookup { resolved, searched }
}

/// 分片临时目录
pub fn chunks_dir() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("tmp/chunks"))
}

/// 原始录音目录
pub fn raw_audio_dir() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("assets/raw"))
}

/// 归档录音目录
pub fn archive_audio_dir() -> Result<PathBuf, String> {
    Ok(data_dir()?.join("assets/archive"))
}

/// keyring service 名（Windows Credential Manager / macOS Keychain / Linux Secret Service）
pub fn keyring_service() -> String {
    APP_ID.to_string()
}

/// 把路径转成可展示的脱敏形式（日志用，隐藏用户目录名）
pub fn redact_path(path: &Path) -> String {
    match path.file_name().and_then(|n| n.to_str()) {
        Some(name) => format!("…/{name}"),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 环境变量是进程级的：这几个用例必须串行，否则 `data_dir()` 可能读到
    /// 另一个用例刚写进去的路径（禁用相对路径后，读到相对值会直接报错）。
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn env_guard() -> std::sync::MutexGuard<'static, ()> {
        ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn data_dir_respects_env() {
        let _g = env_guard();
        // 仅验证函数在显式设置时采用该值（必须是绝对路径）
        let key = DATA_DIR_ENV;
        let prev = std::env::var_os(key);
        let custom = std::env::temp_dir().join("vd-test");
        unsafe {
            std::env::set_var(key, &custom);
        }
        let dir = data_dir().unwrap();
        assert_eq!(dir, custom);
        match prev {
            Some(v) => unsafe {
                std::env::set_var(key, v);
            },
            None => unsafe {
                std::env::remove_var(key);
            },
        }
    }

    #[test]
    fn relative_data_dir_is_rejected() {
        let _g = env_guard();
        let key = DATA_DIR_ENV;
        let prev = std::env::var_os(key);
        unsafe {
            std::env::set_var(key, "relative/place");
        }
        assert!(data_dir().is_err(), "相对路径随启动方式变化，必须拒绝");
        match prev {
            Some(v) => unsafe {
                std::env::set_var(key, v);
            },
            None => unsafe {
                std::env::remove_var(key);
            },
        }
    }

    #[test]
    fn redact_path_hides_parent_dirs() {
        let p = Path::new("/home/user/secret/recording.wav");
        assert_eq!(redact_path(p), "…/recording.wav");
    }

    #[test]
    fn ensure_dirs_creates_every_plugin_domain() {
        let base = std::env::temp_dir().join(format!("vd-ensure-dirs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let root = base.join("data");
        ensure_data_dirs_at(&root).unwrap();

        for kind in crate::plugins::PluginKind::ALL {
            let dir = root.join("plugins").join(kind.dir_name());
            assert!(dir.is_dir(), "缺少插件目录：{}", dir.display());
        }
        assert!(root.join("plugins/pdf-engines").is_dir());
        assert!(root.join("plugins/ocr").is_dir());
        for sub in ["assets/raw", "assets/archive", "tmp/chunks", "models"] {
            assert!(root.join(sub).is_dir(), "缺少数据目录：{sub}");
        }

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn model_root_candidates_are_ordered_and_unique() {
        let _g = env_guard();
        let roots = model_root_candidates();
        assert!(!roots.is_empty(), "至少应有数据目录一个候选");
        // 数据目录永远在最后：用户显式配置的目录优先级最低
        assert_eq!(roots.last().unwrap(), &data_dir().unwrap().join("models"));
        let mut deduped = roots.clone();
        deduped.dedup();
        assert_eq!(deduped.len(), roots.len(), "候选不应重复");
    }

    #[test]
    fn find_model_dir_reports_every_searched_path() {
        let lookup = find_model_dir("vд-subdir-that-does-not-exist");
        assert!(lookup.resolved.is_none());
        assert_eq!(lookup.searched.len(), model_root_candidates().len());
    }

    #[test]
    fn find_model_dir_prefers_earlier_root() {
        // 两个候选都存在时，取列表里靠前的那个（exe 同级 > 用户目录）
        let base = std::env::temp_dir().join("vd-modeldir-test");
        let _ = std::fs::remove_dir_all(&base);
        let exe_root = base.join("exe").join("models");
        let user_root = base.join("user").join("models");
        std::fs::create_dir_all(exe_root.join("kws")).unwrap();
        std::fs::create_dir_all(user_root.join("kws")).unwrap();

        let roots = vec![exe_root.clone(), user_root.clone()];
        let lookup = find_model_dir_in(&roots, "kws");
        assert_eq!(lookup.resolved, Some(exe_root.join("kws")));
        assert_eq!(lookup.searched.len(), 2);

        // 前一个不存在时回落到后一个
        std::fs::remove_dir_all(exe_root.join("kws")).unwrap();
        let lookup = find_model_dir_in(&roots, "kws");
        assert_eq!(lookup.resolved, Some(user_root.join("kws")));

        // 都不存在时 resolved 为空，但搜索路径仍然完整
        std::fs::remove_dir_all(user_root.join("kws")).unwrap();
        let lookup = find_model_dir_in(&roots, "kws");
        assert!(lookup.resolved.is_none());
        assert_eq!(lookup.searched.len(), 2);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn bundled_plugins_dir_points_at_repo_plugins() {
        // 调试构建下应指向仓库的 plugins/，这样开发时不用手工拷插件
        let dir = bundled_plugins_dir().expect("仓库 plugins/ 应存在");
        assert!(dir.join("exporters").is_dir(), "应能找到 exporters 子目录");
        assert!(bundled_exporter_plugins_dir().is_some());
    }
}
