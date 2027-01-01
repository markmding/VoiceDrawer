//! PDF 引擎插件（Pandoc `--pdf-engine` 提供方）。
//!
//! 独立于导出样式插件 `exporters`：这里只声明「用哪个已安装的可执行文件
//! 作为某个规范引擎键（如 `typst`）的运行时」。宿主解析出绝对路径后以
//! `--pdf-engine=<路径>` 交给 Pandoc，仍走 argv 数组，不接受自由命令模板。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::export::PDF_ENGINES;
use crate::plugins::{self, PluginKind, RuntimeMode};
use crate::warn::UserNotice;

/// 本域唯一的 manifest 类型标识。
pub const PLUGIN_TYPE: &str = "pandoc-pdf-engine";

/// 插件页展示用的 PDF 引擎插件信息（与前端 `PdfEnginePluginInfo` 对应）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfEnginePluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub plugin_type: String,
    pub platform: String,
    pub arch: String,
    /// 宿主交给 Pandoc 的规范引擎键（`typst` / `xelatex` …）。
    pub pandoc_engine: String,
    pub runtime_mode: String,
    pub entry_path: String,
    pub entry_exists: bool,
    /// 来源：`bundled` 程序目录 / `user` 数据目录。
    pub source: String,
    #[serde(default)]
    pub description: Option<String>,
    pub error: Option<String>,
}

/// 一次导出环境体检里某个可用 PDF 引擎的来源与路径。
/// 它是 `ExportEnvironment.pdf_engine_details` 的契约。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PdfEngineDetail {
    pub key: String,
    /// `plugin` 或 `path`。
    pub source: String,
    /// 实际交给 Pandoc 的可执行文件路径。
    pub path: String,
    #[serde(default)]
    pub plugin_id: Option<String>,
    #[serde(default)]
    pub plugin_name: Option<String>,
}

/// 当前可用的 PDF 引擎及需要在设置页显式展示的问题。
#[derive(Debug, Clone, Default)]
pub struct EngineAvailability {
    /// 规范键，按 `PDF_ENGINES` 的既有优先级排列。
    pub engines: Vec<String>,
    pub details: Vec<PdfEngineDetail>,
    pub notes: Vec<UserNotice>,
}

/// 解析成功后的引擎运行时。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEngine {
    pub engine: String,
    pub executable: PathBuf,
    pub plugin_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct PdfEngineManifest {
    #[serde(default)]
    schema_version: u32,
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(rename = "type")]
    plugin_type: String,
    #[serde(default)]
    platform: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    runtime_mode: RuntimeMode,
    entry: String,
    pandoc_engine: String,
    #[serde(default)]
    description: Option<String>,
}

/// 已通过清单与路径沙箱校验的插件（可执行文件是否存在另判）。
#[derive(Debug, Clone)]
struct LoadedPlugin {
    manifest: PdfEngineManifest,
    entry_path: PathBuf,
}

impl LoadedPlugin {
    fn is_compatible(&self) -> bool {
        crate::asr::platform_matches(&self.manifest.platform)
            && crate::asr::arch_matches(&self.manifest.arch)
    }

    fn entry_exists(&self) -> bool {
        plugins::entry_exists(&self.entry_path, self.manifest.runtime_mode)
    }

    fn conflict_message(&self, ids: &[String]) -> String {
        format!(
            "PDF 引擎 {} 存在冲突：插件 {} 同时声明了它；请只保留一个后重试",
            self.manifest.pandoc_engine,
            ids.join("、")
        )
    }

    fn to_info(&self, source: &str, conflict_ids: Option<&[String]>) -> PdfEnginePluginInfo {
        let mut error = if self.is_compatible() {
            None
        } else {
            Some(format!(
                "与当前环境不匹配（platform={} arch={}）",
                self.manifest.platform, self.manifest.arch
            ))
        };
        if error.is_none() {
            if let Some(ids) = conflict_ids {
                error = Some(self.conflict_message(ids));
            }
        }
        PdfEnginePluginInfo {
            id: self.manifest.id.clone(),
            name: self.manifest.name.clone(),
            version: self.manifest.version.clone(),
            plugin_type: self.manifest.plugin_type.clone(),
            platform: self.manifest.platform.clone(),
            arch: self.manifest.arch.clone(),
            pandoc_engine: self.manifest.pandoc_engine.clone(),
            runtime_mode: self.manifest.runtime_mode.as_str().to_string(),
            entry_path: self.entry_path.display().to_string(),
            entry_exists: self.entry_exists(),
            source: source.to_string(),
            description: self.manifest.description.clone(),
            error,
        }
    }
}

/// 扫描结果：有效插件保留解析后的入口，坏清单也保留成可展示信息。
#[derive(Debug, Clone)]
enum ScannedPlugin {
    Loaded {
        plugin: LoadedPlugin,
        source: String,
    },
    Broken {
        info: PdfEnginePluginInfo,
    },
}

impl ScannedPlugin {
    fn loaded(&self) -> Option<&LoadedPlugin> {
        match self {
            ScannedPlugin::Loaded { plugin, .. } => Some(plugin),
            ScannedPlugin::Broken { .. } => None,
        }
    }
}

/// 解析并校验单个 PDF 引擎插件目录。
fn load_plugin(dir: &Path) -> Result<LoadedPlugin, String> {
    let raw = std::fs::read(dir.join("manifest.json"))
        .map_err(|e| format!("读取 PDF 引擎插件清单失败：{e}"))?;
    let raw = String::from_utf8_lossy(&raw);
    let mut manifest: PdfEngineManifest =
        serde_json::from_str(&raw).map_err(|e| format!("PDF 引擎插件清单解析失败：{e}"))?;

    if manifest.plugin_type != PLUGIN_TYPE {
        return Err(format!(
            "不支持的 PDF 引擎插件类型：{}",
            manifest.plugin_type
        ));
    }
    if manifest.schema_version != 1 {
        return Err(format!(
            "不支持的 PDF 引擎插件 schema_version：{}",
            manifest.schema_version
        ));
    }
    if manifest.id.trim().is_empty() {
        return Err("manifest.id 不能为空".to_string());
    }
    if manifest.name.trim().is_empty() {
        return Err("manifest.name 不能为空".to_string());
    }
    if manifest.version.trim().is_empty() {
        return Err("manifest.version 不能为空".to_string());
    }
    let engine = manifest.pandoc_engine.trim().to_ascii_lowercase();
    if !PDF_ENGINES.contains(&engine.as_str()) {
        return Err(format!(
            "不支持的 PDF 引擎键：{}（可用：{}）",
            manifest.pandoc_engine,
            PDF_ENGINES.join(" / ")
        ));
    }
    manifest.pandoc_engine = engine;
    let entry_path = plugins::resolve_entry(dir, &manifest.entry, manifest.runtime_mode)
        .map_err(|e| format!("PDF 引擎插件 entry 非法：{e}"))?;

    Ok(LoadedPlugin {
        manifest,
        entry_path,
    })
}

/// 扫描两个根目录（程序目录优先）；同 id 先命中的胜出，坏清单也列出。
fn scanned_plugins() -> Vec<ScannedPlugin> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for root in plugins::roots(PluginKind::PdfEngine) {
        for dir in plugins::plugin_dirs(&root.path) {
            match load_plugin(&dir) {
                Ok(plugin) => {
                    if !seen.insert(plugin.manifest.id.clone()) {
                        continue;
                    }
                    out.push(ScannedPlugin::Loaded {
                        plugin,
                        source: root.source.as_str().to_string(),
                    });
                }
                Err(error) => {
                    let fallback_id = dir
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "unknown".to_string());
                    if !seen.insert(fallback_id.clone()) {
                        continue;
                    }
                    out.push(ScannedPlugin::Broken {
                        info: PdfEnginePluginInfo {
                            id: fallback_id.clone(),
                            name: fallback_id,
                            version: "?".to_string(),
                            plugin_type: PLUGIN_TYPE.to_string(),
                            platform: "?".to_string(),
                            arch: "?".to_string(),
                            pandoc_engine: String::new(),
                            runtime_mode: String::new(),
                            entry_path: dir.join("manifest.json").display().to_string(),
                            entry_exists: false,
                            source: root.source.as_str().to_string(),
                            description: None,
                            error: Some(error),
                        },
                    });
                }
            }
        }
    }
    out
}

/// 每台机器上同一个规范键只允许一个有效提供方（忽略不适用于当前平台的插件）。
fn compatible_providers(records: &[ScannedPlugin]) -> BTreeMap<String, Vec<LoadedPlugin>> {
    let mut map: BTreeMap<String, Vec<LoadedPlugin>> = BTreeMap::new();
    for record in records {
        if let Some(plugin) = record.loaded() {
            if plugin.is_compatible() {
                map.entry(plugin.manifest.pandoc_engine.clone())
                    .or_default()
                    .push(plugin.clone());
            }
        }
    }
    map
}

fn conflict_ids(
    providers: &BTreeMap<String, Vec<LoadedPlugin>>,
    engine: &str,
) -> Option<Vec<String>> {
    let ids: Vec<String> = providers
        .get(engine)?
        .iter()
        .map(|p| p.manifest.id.clone())
        .collect();
    (ids.len() > 1).then_some(ids)
}

/// 插件页使用的完整列表：坏清单和冲突都带 `error`，但不影响其他插件域。
pub fn scan_all_plugins() -> Vec<PdfEnginePluginInfo> {
    let records = scanned_plugins();
    let providers = compatible_providers(&records);
    let mut out = records
        .iter()
        .map(|record| match record {
            ScannedPlugin::Loaded { plugin, source } => {
                let conflicts = conflict_ids(&providers, &plugin.manifest.pandoc_engine);
                plugin.to_info(source, conflicts.as_deref())
            }
            ScannedPlugin::Broken { info } => info.clone(),
        })
        .collect::<Vec<_>>();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn availability_from(
    records: &[ScannedPlugin],
    find_on_path: &dyn Fn(&str) -> Option<PathBuf>,
) -> EngineAvailability {
    let providers = compatible_providers(records);
    let mut out = EngineAvailability::default();
    for engine in PDF_ENGINES {
        if let Some(ids) = conflict_ids(&providers, engine) {
            out.notes.push(
                UserNotice::new("export.pdfEngineConflict")
                    .param("engine", *engine)
                    .param("plugins", ids.join("、")),
            );
            continue;
        }
        if let Some(plugin) = providers.get(*engine).and_then(|list| list.first()) {
            if !plugin.entry_exists() {
                out.notes.push(
                    UserNotice::new("export.pdfEngineRuntimeMissing")
                        .param("engine", *engine)
                        .param("plugin", plugin.manifest.id.clone())
                        .param("path", plugin.entry_path.display().to_string()),
                );
                continue;
            }
            out.engines.push((*engine).to_string());
            out.details.push(PdfEngineDetail {
                key: (*engine).to_string(),
                source: "plugin".to_string(),
                path: plugin.entry_path.display().to_string(),
                plugin_id: Some(plugin.manifest.id.clone()),
                plugin_name: Some(plugin.manifest.name.clone()),
            });
            continue;
        }
        if let Some(path) = find_on_path(engine) {
            out.engines.push((*engine).to_string());
            out.details.push(PdfEngineDetail {
                key: (*engine).to_string(),
                source: "path".to_string(),
                path: path.display().to_string(),
                plugin_id: None,
                plugin_name: None,
            });
        }
    }
    out
}

/// 实际探测环境：先看有效插件，插件未声明的规范键才回落 PATH。
pub fn availability() -> EngineAvailability {
    availability_from(&scanned_plugins(), &crate::export::which)
}

fn blocked_or_missing(
    engine: &str,
    providers: &BTreeMap<String, Vec<LoadedPlugin>>,
    find_on_path: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<ResolvedEngine, Option<String>> {
    if let Some(ids) = conflict_ids(providers, engine) {
        return Err(Some(format!(
            "PDF 引擎 {engine} 存在冲突：插件 {} 同时声明了它；请只保留一个后重试",
            ids.join("、")
        )));
    }
    if let Some(plugin) = providers.get(engine).and_then(|list| list.first()) {
        if !plugin.entry_exists() {
            return Err(Some(format!(
                "PDF 引擎 {engine} 的插件 {} 不可用：可执行文件缺失（{}）",
                plugin.manifest.id,
                plugin.entry_path.display()
            )));
        }
        return Ok(ResolvedEngine {
            engine: engine.to_string(),
            executable: plugin.entry_path.clone(),
            plugin_id: Some(plugin.manifest.id.clone()),
        });
    }
    find_on_path(engine)
        .map(|executable| ResolvedEngine {
            engine: engine.to_string(),
            executable,
            plugin_id: None,
        })
        .ok_or(None)
}

fn resolve_engine_from(
    records: &[ScannedPlugin],
    requested: Option<&str>,
    find_on_path: &dyn Fn(&str) -> Option<PathBuf>,
) -> Result<ResolvedEngine, String> {
    let providers = compatible_providers(records);
    let requested = requested.map(str::trim).filter(|s| !s.is_empty());
    if let Some(engine) = requested {
        if !PDF_ENGINES.contains(&engine) {
            return Err(format!(
                "不支持的 PDF 引擎：{engine}（可用：{}）",
                PDF_ENGINES.join(" / ")
            ));
        }
        return blocked_or_missing(engine, &providers, find_on_path).map_err(|blocked| {
            blocked.unwrap_or_else(|| {
                format!("未检测到可用的 PDF 引擎 {engine}（推荐 typst），请安装后重试")
            })
        });
    }

    let mut blocked = Vec::new();
    for engine in PDF_ENGINES {
        match blocked_or_missing(engine, &providers, find_on_path) {
            Ok(resolved) => return Ok(resolved),
            Err(Some(reason)) => blocked.push(reason),
            Err(None) => {}
        }
    }
    if blocked.is_empty() {
        Err("未检测到可用的 PDF 引擎（推荐 typst），请安装后重试".to_string())
    } else {
        Err(blocked.join("；"))
    }
}

/// 导出前解析要交给 Pandoc 的引擎：插件优先，冲突/坏插件显式报错，不回落 PATH。
pub fn resolve_engine(requested: Option<&str>) -> Result<ResolvedEngine, String> {
    resolve_engine_from(&scanned_plugins(), requested, &crate::export::which)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write_plugin(dir: &Path, id: &str, engine: &str, with_entry: bool) -> LoadedPlugin {
        fs::create_dir_all(dir.join("bin")).unwrap();
        if with_entry {
            fs::write(dir.join("bin").join("typst.exe"), b"stub").unwrap();
        }
        let manifest = serde_json::json!({
            "schema_version": 1,
            "id": id,
            "name": "Typst",
            "version": "1.0.0",
            "type": "pandoc-pdf-engine",
            "platform": "windows",
            "arch": "x86_64",
            "runtime_mode": "bundled",
            "entry": "bin/typst.exe",
            "pandoc_engine": engine,
            "description": "test"
        });
        fs::write(
            dir.join("manifest.json"),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        load_plugin(dir).unwrap()
    }

    fn loaded(plugin: LoadedPlugin) -> ScannedPlugin {
        ScannedPlugin::Loaded {
            plugin,
            source: "user".to_string(),
        }
    }

    fn no_path(_: &str) -> Option<PathBuf> {
        None
    }

    #[test]
    fn plugin_manifest_rejects_wrong_type_unknown_engine_and_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("bad");
        fs::create_dir_all(&dir).unwrap();
        let base = serde_json::json!({
            "schema_version": 1,
            "id": "pdf.bad",
            "name": "Bad",
            "version": "1.0.0",
            "type": "pandoc-pdf-engine",
            "runtime_mode": "bundled",
            "entry": "bin/typst.exe",
            "pandoc_engine": "typst"
        });
        fs::write(dir.join("manifest.json"), base.to_string()).unwrap();

        let mut wrong_type = base.clone();
        wrong_type["type"] = "pandoc-exporter".into();
        fs::write(dir.join("manifest.json"), wrong_type.to_string()).unwrap();
        assert!(load_plugin(&dir).unwrap_err().contains("类型"));

        let mut wrong_engine = base.clone();
        wrong_engine["pandoc_engine"] = "shell-command".into();
        fs::write(dir.join("manifest.json"), wrong_engine.to_string()).unwrap();
        assert!(load_plugin(&dir).unwrap_err().contains("引擎键"));

        let mut traversal = base;
        traversal["entry"] = "../outside.exe".into();
        fs::write(dir.join("manifest.json"), traversal.to_string()).unwrap();
        assert!(load_plugin(&dir).unwrap_err().contains("entry"));
    }

    #[test]
    fn plugin_entry_exists_only_after_file_is_present() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = write_plugin(&tmp.path().join("missing"), "pdf.a", "typst", false);
        assert!(!missing.entry_exists());
        let present = write_plugin(&tmp.path().join("present"), "pdf.b", "typst", true);
        assert!(present.entry_exists());
    }

    #[test]
    fn availability_prefers_plugin_and_falls_back_to_path() {
        let tmp = tempfile::tempdir().unwrap();
        let plugin = write_plugin(&tmp.path().join("p"), "pdf.typst", "typst", true);
        let records = [loaded(plugin.clone())];
        let path = tmp.path().join("from-path.exe");
        let scan = availability_from(&records, &|name| (name == "typst").then(|| path.clone()));
        assert_eq!(scan.engines, vec!["typst"]);
        assert_eq!(scan.details[0].source, "plugin");
        assert_eq!(scan.details[0].plugin_id.as_deref(), Some("pdf.typst"));
        assert_eq!(
            scan.details[0].path,
            plugin.entry_path.display().to_string()
        );

        let without_plugin =
            availability_from(&[], &|name| (name == "typst").then(|| path.clone()));
        assert_eq!(without_plugin.engines, vec!["typst"]);
        assert_eq!(without_plugin.details[0].source, "path");
        assert_eq!(without_plugin.details[0].plugin_id, None);
    }

    #[test]
    fn conflicting_plugins_are_blocked_not_order_dependent() {
        let tmp = tempfile::tempdir().unwrap();
        let a = write_plugin(&tmp.path().join("a"), "pdf.a", "typst", true);
        let b = write_plugin(&tmp.path().join("b"), "pdf.b", "typst", true);
        let records = [loaded(a), loaded(b)];
        let path = tmp.path().join("typst.exe");
        let scan = availability_from(&records, &|name| (name == "typst").then(|| path.clone()));
        assert!(scan.engines.is_empty());
        assert_eq!(scan.notes[0].code, "export.pdfEngineConflict");
        let err = resolve_engine_from(&records, Some("typst"), &|name| {
            (name == "typst").then(|| path.clone())
        })
        .unwrap_err();
        assert!(err.contains("pdf.a") && err.contains("pdf.b"), "{err}");

        // 自动选择也不能绕过冲突回落 PATH。
        let err = resolve_engine_from(&records, None, &|name| {
            (name == "typst").then(|| path.clone())
        })
        .unwrap_err();
        assert!(err.contains("pdf.a") && err.contains("pdf.b"), "{err}");
    }

    #[test]
    fn broken_plugin_entry_blocks_path_instead_of_silently_falling_back() {
        let tmp = tempfile::tempdir().unwrap();
        let missing = write_plugin(&tmp.path().join("p"), "pdf.typst", "typst", false);
        let path = tmp.path().join("typst.exe");
        let records = [loaded(missing)];
        let scan = availability_from(&records, &|name| (name == "typst").then(|| path.clone()));
        assert!(scan.engines.is_empty());
        assert_eq!(scan.notes[0].code, "export.pdfEngineRuntimeMissing");
        let err = resolve_engine_from(&records, Some("typst"), &|name| {
            (name == "typst").then(|| path.clone())
        })
        .unwrap_err();
        assert!(
            err.contains("pdf.typst") && err.contains("可执行文件缺失"),
            "{err}"
        );
    }

    #[test]
    fn explicit_unknown_engine_is_rejected_and_auto_uses_priority() {
        let tmp = tempfile::tempdir().unwrap();
        let plugin = write_plugin(&tmp.path().join("p"), "pdf.typst", "typst", true);
        let records = [loaded(plugin)];
        let err = resolve_engine_from(&records, Some("sh"), &no_path).unwrap_err();
        assert!(err.contains("不支持的 PDF 引擎"));
        let resolved = resolve_engine_from(&records, None, &no_path).unwrap();
        assert_eq!(resolved.engine, "typst");
        assert!(resolved.plugin_id.is_some());
    }

    #[test]
    fn empty_environment_reports_missing_engine() {
        let err = resolve_engine_from(&[], None, &no_path).unwrap_err();
        assert!(err.contains("未检测到可用的 PDF 引擎"));
    }
}
