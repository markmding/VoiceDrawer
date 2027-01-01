// 插件页（PluginsPage.svelte）的界面文案 —— 简体中文
//
// 说明：
// - `pandoc` / `whisper.cpp` / `MIT` / `GPL` / `Lua` / `typst` / `ASR` 等技术标识、
//   专有名词保持原样，译员不必翻译。
// - `{path}` / `{model}` / `{manifest}` / `{filter}` / `{dir}` / `{modelsDir}` /
//   `{exampleDir}` / `{example}` 这些插值位填入的是**路径、目录名、文件名**等
//   不该被翻译的字面量，由页面模板传入，不要改写它们的取值。
// - `localAsrStepDownload*` 三个 key 是配合外链 `<a>` 使用的：前缀 → 链接文字 →
//   后缀，译员按这个顺序拼接即可，不要重复链接文字。
export const plugins: Record<string, string> = {
  // ── 面板标题 ──
  "plugins.localAsrTitle": "本地 ASR 插件",
  "plugins.localEmbeddingTitle": "本地向量模型插件",
  "plugins.exporterTitle": "导出插件（pandoc）",

  // ── 按钮 ──
  "plugins.refresh": "刷新",

  // ── 本地 ASR 插件：空状态 ──
  "plugins.localAsrEmpty": "还没有安装本地 ASR 插件。",
  // 第 1 步：前缀 / 链接文字 / 后缀
  "plugins.localAsrStepDownloadPrefix": "从",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "下载对应平台的压缩包（Windows x64 约 8MB，Linux x64 约 10MB）",
  // 第 2 步：{path} = 插件安装目录，如 plugins/asr/<id>/
  "plugins.localAsrStepExtract": "解压到 {path}（程序目录或数据目录均可，两处都会扫描，程序目录优先）",
  // 第 3 步：{model} = 模型文件名，{modelsDir} = 模型目录名
  "plugins.localAsrStepModel": "下载模型（如 {model}，约 148MB）放进插件目录下的 {modelsDir}",
  // 第 4 步：{manifest} = 清单文件名，{exampleDir} = 参考实现目录
  "plugins.localAsrStepManifest": "在同目录放置 {manifest}，参考 {exampleDir}",
  "plugins.localAsrNote":
    "主程序不捆绑 whisper 二进制与模型：模型体积大，且 whisper.cpp 采用 MIT 许可但预编译产物需自行获取。插件以独立进程调用，崩溃不影响主程序。",

  // ── 本地向量模型插件：空状态 ──
  "plugins.localEmbeddingEmpty": "还没有安装本地向量模型插件。",
  "plugins.localEmbeddingStepDownloadPrefix": "从",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "下载对应平台的压缩包（Windows 选带 DLL 的 win-x64 包，解压后 DLL 必须与可执行文件同目录）",
  "plugins.localEmbeddingStepExtract": "解压到 {path}（程序目录或数据目录均可，两处都会扫描，程序目录优先）",
  "plugins.localEmbeddingStepModel": "把 GGUF 模型放进插件目录下的 {modelsDir}",
  "plugins.localEmbeddingStepManifest": "在同目录放置 {manifest}，参考 {exampleDir}",
  "plugins.localEmbeddingNote":
    "主程序不捆绑 llama.cpp 与 GGUF 模型（模型动辄数百 MB）。插件以独立子进程调用，崩溃不影响主程序；Windows 上插件路径请保持纯英文，llama.cpp 打开含中文的路径仍可能失败。",

  // ── 导出插件：pandoc 前置依赖 ──
  "plugins.pandocMissingBadge": "未安装",
  "plugins.envChecking": "正在检测导出环境…",
  "plugins.envProbeFailed": "环境检测失败",
  "plugins.envRetry": "重新检测",
  "plugins.envProbeTimeout": "导出环境检测超时，请重试",
  "plugins.pluginListTimeout": "插件列表加载超时，请重试",
  "plugins.pandocMissingHint":
    "导出插件只是 pandoc 的 Lua 样式过滤器，没有 pandoc 就无法导出。",
  "plugins.pandocInstallLink": "pandoc 安装说明",
  "plugins.exporterEmpty": "还没有可用的导出插件。",
  "plugins.exporterStepPandocPrefix": "先安装",
  "plugins.exporterStepPandocLink": "pandoc（≥ 3.0）",
  "plugins.exporterStepPandocSuffix":
    "：Windows 用 winget install JohnMacFarlane.Pandoc 或从官网下载；macOS 用 brew install pandoc；Linux 用 apt / dnf / pacman 安装。",
  "plugins.exporterStepExtract":
    "把导出插件目录放到 {path}（程序目录或数据目录均可，两处都会扫描）",
  "plugins.exporterStepReference":
    "插件目录内需要 manifest.json 与 filter.lua，参考 {exampleDir}",
  "plugins.exporterStepPdf":
    "导出 PDF 还需要 pandoc 的 PDF 引擎（推荐 typst）与系统中文字体 —— 缺字体时 PDF 里的中文会整段消失",
  "plugins.exporterNote":
    "主程序不捆绑 pandoc：pandoc 是 GPL v2+ 许可，打包进安装包会触发源码提供义务。插件本身只是样式过滤器；装好 pandoc 后无需重启，点「刷新」即可看到状态变化。",

  // ── 本地 OCR 插件：列表、空状态与单图试用 ──
  "plugins.localOcrTitle": "本地 OCR 插件",
  "plugins.localOcrEmpty": "还没有安装本地 OCR 插件。",
  "plugins.localOcrStepExtract":
    "解压 OCR 插件包到 {path}（程序目录或数据目录均可，两处都会扫描，程序目录优先）",
  "plugins.localOcrStepManifest":
    "插件目录内需要 {manifest}、语言配置与模型；参考 {exampleDir}",
  "plugins.localOcrNote":
    "主程序不捆绑 OCR 引擎：PaddleOCR-json 以独立子进程运行，崩溃不影响主程序。首版只支持 Windows x64，要求 AVX 级 CPU（较老的奔腾 / 赛扬 / 凌动不保证可用）。暂不接入文稿库 PDF 扫描，试用结果不写入文稿库。",
  "plugins.ocrTrialTitle": "试用识别",
  "plugins.ocrTrialHint": "选择一张本地图片试用，结果不会写入文稿库。",
  "plugins.ocrPluginLabel": "插件",
  "plugins.ocrLanguageLabel": "识别语言",
  "plugins.ocrPickImage": "选择图片",
  "plugins.ocrNoImage": "未选择图片",
  "plugins.ocrRecognize": "识别",
  "plugins.ocrRecognizing": "识别中…",
  "plugins.ocrSelectImageFirst": "请先选择图片。",
  "plugins.ocrNoUsablePlugin":
    "没有可用的 OCR 插件：请检查可执行文件、模型配置与运行时。",
  "plugins.ocrImageFilterName": "图片",
  "plugins.ocrResultTitle": "识别结果",
  "plugins.ocrEmptyResult": "未识别到文字。",
  "plugins.ocrElapsed": "耗时 {ms} ms",
  "plugins.ocrLineMeta": "第 {index} 行 · 分数 {score}",
  "plugins.ocrLineBox": "坐标 {box}",
  "plugins.ocrLanguageChinese": "简体中文",
  "plugins.ocrLanguageChineseCht": "繁体中文",
  "plugins.ocrLanguageEnglish": "英语",
  "plugins.ocrLanguageJapanese": "日语",
  "plugins.ocrLanguageKorean": "韩语",
  "plugins.ocrLanguageCyrillic": "西里尔语",

  // ── PDF 引擎插件（Pandoc 的 --pdf-engine 运行时） ──
  "plugins.localPdfEngineTitle": "PDF 引擎插件",
  "plugins.localPdfEngineEmpty": "还没有安装 PDF 引擎插件。",
  "plugins.localPdfEngineStepExtract":
    "解压 PDF 引擎插件包到 {path}（程序目录或数据目录均可，两处都会扫描，程序目录优先）",
  "plugins.localPdfEngineStepManifest":
    "插件目录内放置 {manifest}：type 为 pandoc-pdf-engine，pandoc_engine 填规范引擎键（首期支持 typst），entry 指向可执行文件；参考 {exampleDir}",
  "plugins.localPdfEngineNote":
    "主程序不捆绑 PDF 引擎：首期支持 Typst（系统安装或随插件包自带的集成包）。插件优先于 PATH 中的同名引擎；多个插件声明同一引擎会明确报冲突，不会按扫描顺序选择。集成包仍使用系统中文字体。",

  // ── 表格列 ──
  "plugins.columnName": "名称",
  "plugins.columnSource": "来源",
  "plugins.columnVersion": "版本",
  "plugins.columnType": "类型",
  "plugins.columnCapabilities": "能力",
  "plugins.columnModelId": "模型标识",
  "plugins.columnDimension": "维度",
  "plugins.columnSupportedFormats": "支持格式",
  "plugins.columnDescription": "说明",
  "plugins.columnStatus": "状态",
  "plugins.columnRuntime": "运行时",
  "plugins.columnLanguages": "语言组",
  "plugins.columnPdfEngineKey": "引擎键",
  "plugins.columnEntry": "入口",

  // ── 插件来源 ──
  "plugins.sourceBundled": "随程序发行",
  "plugins.sourceUser": "用户",

  // ── 运行时来源（插件包与运行时分离） ──
  "plugins.runtimeSystem": "系统环境",
  "plugins.runtimeBundled": "集成包",
  "plugins.runtimeSystemHint":
    "调用系统已安装的程序（PATH 中的 whisper-cli / pandoc）；默认最小包",
  "plugins.runtimeBundledHint":
    "运行时随插件包自带，不依赖系统安装；plus 集成包",

  // ── 状态徽标 ──
  "plugins.statusReady": "就绪",
  "plugins.statusExecutableMissing": "可执行文件缺失",
  "plugins.statusModelMissing": "模型缺失",
  "plugins.statusPandocMissing": "缺 pandoc",

  // ── 导出环境体检 ──
  // 末尾的 **整段消失** 是原有的 Markdown 加粗标记（Svelte 模板按纯文本渲染），
  // 保留原样以维持现有显示效果。
};
