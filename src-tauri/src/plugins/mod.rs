//! 插件公共边界：能力类别、安装位置、运行时来源与系统命令探测。
//!
//! VoiceDrawer 的插件按**能力**分家（ASR / 向量模型 / 导出 / 未来的 OCR、TTS），
//! 但「插件」这个词在代码里有两层容易混淆的含义，本模块把它们分开：
//!
//! - **插件包**：一个目录（`plugins/<类别>/<任意目录名>/`），里面有 `manifest.json`
//!   与适配资产（Lua filter、模板、脚本）。只负责「怎么用」与「怎么转换」；
//! - **运行时**：真正干活的程序（`whisper-cli`、`llama-server`、`pandoc`…）。
//!   它可以来自系统环境（[`RuntimeMode::System`]），也可以随插件包自带
//!   （[`RuntimeMode::Bundled`]，即 TODO 说的 plus 集成包）。
//!
//! 主程序（宿主）只做编排：发现、状态、超时、错误、生命周期、安全沙箱。
//! 它**不把任何运行时二进制编进自己的包**（DECISIONS D3）；两种运行时来源的区别
//! 只在插件清单里声明，由各能力模块按同一规则解析。
//!
//! 产品约定见 PRD §5.10「插件边界与环境依赖」。

use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 插件类别（也是 `plugins/` 下的子目录名）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginKind {
    Asr,
    Embedding,
    Exporter,
    Ocr,
    PdfEngine,
}

impl PluginKind {
    /// 所有插件域。用户数据目录的创建与未来需要遍历域的代码都从这里派生，
    /// 新增域时只改这一处。
    pub const ALL: [PluginKind; 5] = [
        PluginKind::Asr,
        PluginKind::Embedding,
        PluginKind::Exporter,
        PluginKind::Ocr,
        PluginKind::PdfEngine,
    ];

    /// `plugins/` 下的子目录名。
    pub fn dir_name(self) -> &'static str {
        match self {
            PluginKind::Asr => "asr",
            PluginKind::Embedding => "embedding",
            PluginKind::Exporter => "exporters",
            PluginKind::Ocr => "ocr",
            PluginKind::PdfEngine => "pdf-engines",
        }
    }

    /// 同一个 `id` 出现在两个根目录时，哪一边胜出。
    ///
    /// - 导出插件：**用户目录优先**（PRD §3.10.3：用户复制一份自改样式覆盖内置示例）；
    /// - ASR / embedding / OCR / PDF 引擎：**程序目录优先**（PRD §5.3：便携包「解压即用」，随程序走）。
    ///
    /// 两条都是既有产品约定，集中放在这里，避免各扫描函数各写一套。
    pub fn user_dir_first(self) -> bool {
        matches!(self, PluginKind::Exporter)
    }
}

/// 插件根目录的来源标签（与前端插件表的「来源」列一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginSource {
    /// 程序目录旁的 `plugins/`（开发态是仓库根的 `plugins/`）
    Bundled,
    /// 用户数据目录里的 `plugins/`
    User,
}

impl PluginSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PluginSource::Bundled => "bundled",
            PluginSource::User => "user",
        }
    }
}

/// 一个插件根目录：目录路径 + 来源。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRoot {
    pub path: PathBuf,
    pub source: PluginSource,
}

/// 列出某类插件实际存在的根目录，按该类的优先级排好序。
pub fn roots(kind: PluginKind) -> Vec<PluginRoot> {
    let bundled = crate::paths::bundled_plugins_dir().map(|d| d.join(kind.dir_name()));
    let user = crate::paths::plugins_dir()
        .ok()
        .map(|d| d.join(kind.dir_name()));
    ordered_roots(kind, bundled, user)
}

/// 按类别决定顺序并过滤掉不存在的目录（纯函数，便于单测）。
fn ordered_roots(
    kind: PluginKind,
    bundled: Option<PathBuf>,
    user: Option<PathBuf>,
) -> Vec<PluginRoot> {
    let candidates = if kind.user_dir_first() {
        [(user, PluginSource::User), (bundled, PluginSource::Bundled)]
    } else {
        [(bundled, PluginSource::Bundled), (user, PluginSource::User)]
    };
    candidates
        .into_iter()
        .filter_map(|(path, source)| {
            path.filter(|p| p.is_dir())
                .map(|path| PluginRoot { path, source })
        })
        .collect()
}

/// 遍历一个根目录下的全部插件目录（有 `manifest.json` 的子目录），按路径排序。
///
/// 扫描结果的顺序必须稳定：用户看到的插件列表不应在两次刷新之间换位置。
pub fn plugin_dirs(root: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("manifest.json").is_file() {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// 在系统 `PATH` 中查找可执行命令。
///
/// 只接受**命令名**（不含目录分隔符、不是绝对路径、不是 `..`）：系统环境的来源
/// 必须是 PATH，不能借「系统命令」之名把入口指向任意目录。
pub fn find_on_path(command: &str) -> Option<PathBuf> {
    let name = command.trim();
    if !is_bare_command_name(name) {
        return None;
    }
    let path_var = std::env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(&path_var).collect();
    find_in_path_dirs(name, &dirs)
}

/// [`find_on_path`] 的可测试内核：在给定的目录列表里找命令。
fn find_in_path_dirs(name: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if !is_bare_command_name(name) {
        return None;
    }
    let bare = Path::new(name);
    for dir in dirs {
        let candidate = dir.join(bare);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            // Windows 的 PATH 里通常写的是不带扩展名的命令；补一次 .exe。
            // 也可以用 PATHEXT，但这里只需要「可执行文件」这一种形态。
            if bare.extension().is_none() {
                let candidate = dir.join(format!("{name}.exe"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// 命令名是否合法：恰好一个 `Normal` 组件。
fn is_bare_command_name(name: &str) -> bool {
    let mut comps = Path::new(name).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

/// 插件运行时的来源：依赖系统环境，还是随插件包自带。
///
/// 清单字段 `runtime_mode`；缺省为 [`RuntimeMode::Bundled`]，兼容升级前已安装的
/// 插件（它们的入口都在插件目录里）。
///
/// - `System` = **默认最小包**：只有清单与适配资产，`entry` 是系统 PATH 里的命令名；
/// - `Bundled` = **plus 集成包**：`entry` 是插件目录内的相对路径，随包自带运行时。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeMode {
    /// 依赖系统环境（默认分发的最小包）
    System,
    /// 插件包自带运行时（plus 集成包）；缺省值以兼容旧清单
    #[default]
    Bundled,
}

impl RuntimeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            RuntimeMode::System => "system",
            RuntimeMode::Bundled => "bundled",
        }
    }
}

/// 解析插件入口路径（规则与 [`RuntimeMode`] 一一对应）。
///
/// - `bundled`：必须是插件目录内的相对路径，沿用 [`crate::plugin::resolve_within`]
///   的越界检查；
/// - `system`：**必须是命令名**，在 `PATH` 中查找并返回命中的绝对路径；
///   找不到时原样返回命令名，调用方用 [`entry_exists`] 判断「可执行文件缺失」。
pub fn resolve_entry(dir: &Path, entry: &str, mode: RuntimeMode) -> Result<PathBuf, String> {
    match mode {
        RuntimeMode::Bundled => crate::plugin::resolve_within(dir, entry),
        RuntimeMode::System => {
            let name = entry.trim();
            if name.is_empty() {
                return Err("manifest.entry 不能为空".to_string());
            }
            if !is_bare_command_name(name) {
                return Err(format!(
                    "系统运行时的 entry 只能是命令名（不能带目录）：{entry}"
                ));
            }
            Ok(find_on_path(name).unwrap_or_else(|| PathBuf::from(name)))
        }
    }
}

/// 入口是否真的存在。
///
/// `system` 模式只在找到了绝对路径时才算存在：未在 PATH 找到时 `entry_path`
/// 保留命令名，不能因为当前工作目录恰好有同名文件就误判为可用。
pub fn entry_exists(path: &Path, mode: RuntimeMode) -> bool {
    match mode {
        RuntimeMode::Bundled => path.is_file(),
        RuntimeMode::System => path.is_absolute() && path.is_file(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_order_is_per_kind() {
        let tmp = tempfile::tempdir().unwrap();
        let bundled = tmp.path().join("bundled");
        let user = tmp.path().join("user");
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::create_dir_all(&user).unwrap();

        let asr = ordered_roots(PluginKind::Asr, Some(bundled.clone()), Some(user.clone()));
        assert_eq!(asr.len(), 2);
        assert_eq!(asr[0].source, PluginSource::Bundled);
        assert_eq!(asr[1].source, PluginSource::User);

        let exporter = ordered_roots(
            PluginKind::Exporter,
            Some(bundled.clone()),
            Some(user.clone()),
        );
        assert_eq!(exporter.len(), 2);
        assert_eq!(exporter[0].source, PluginSource::User);
        assert_eq!(exporter[1].source, PluginSource::Bundled);
    }

    #[test]
    fn roots_skips_missing_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let gone = tmp.path().join("gone");
        let roots = ordered_roots(PluginKind::Asr, Some(gone), None);
        assert!(roots.is_empty());
    }

    #[test]
    fn plugin_dirs_requires_manifest_and_sorts() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("b")).unwrap();
        std::fs::write(tmp.path().join("b").join("manifest.json"), "{}").unwrap();
        std::fs::create_dir_all(tmp.path().join("a")).unwrap();
        std::fs::write(tmp.path().join("a").join("manifest.json"), "{}").unwrap();
        std::fs::create_dir_all(tmp.path().join("no-manifest")).unwrap();

        let dirs = plugin_dirs(tmp.path());
        assert_eq!(dirs.len(), 2);
        assert!(dirs[0].ends_with("a"));
        assert!(dirs[1].ends_with("b"));
        assert!(plugin_dirs(&tmp.path().join("missing")).is_empty());
    }

    #[test]
    fn find_in_path_dirs_finds_bare_command_only() {
        let tmp = tempfile::tempdir().unwrap();
        let tool = tmp.path().join(if cfg!(windows) {
            "my-tool.exe"
        } else {
            "my-tool"
        });
        std::fs::write(&tool, b"x").unwrap();

        let dirs = vec![tmp.path().to_path_buf()];
        assert_eq!(
            find_in_path_dirs("my-tool", &dirs),
            Some(tool.clone()),
            "应补全 .exe 并命中"
        );
        assert!(find_in_path_dirs("nope", &dirs).is_none());
        assert!(find_in_path_dirs("../my-tool", &dirs).is_none());
        assert!(find_in_path_dirs(r"C:\tools\my-tool", &dirs).is_none());
        assert!(find_in_path_dirs("", &dirs).is_none());
    }

    #[test]
    fn system_mode_rejects_paths_and_returns_command_when_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let err = resolve_entry(tmp.path(), "../evil", RuntimeMode::System).unwrap_err();
        assert!(err.contains("命令名"));
        let err = resolve_entry(tmp.path(), r"C:\evil.exe", RuntimeMode::System).unwrap_err();
        assert!(err.contains("命令名"));

        let missing = resolve_entry(
            tmp.path(),
            "definitely-not-on-path-vd-test",
            RuntimeMode::System,
        )
        .unwrap();
        assert!(!entry_exists(&missing, RuntimeMode::System));
    }

    #[test]
    fn bundled_mode_keeps_sandbox() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(resolve_entry(tmp.path(), "../evil", RuntimeMode::Bundled).is_err());
        let p = resolve_entry(tmp.path(), "bin/tool.exe", RuntimeMode::Bundled).unwrap();
        assert_eq!(p, tmp.path().join("bin/tool.exe"));
        assert!(!entry_exists(&p, RuntimeMode::Bundled));
    }
}
