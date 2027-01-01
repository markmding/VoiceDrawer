// 设置页（SettingsPage.svelte）的界面文案 —— 简体中文
//
// 说明：
// - 技术标识（`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` / `RMS` /
//   `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM` 等）在各语言中保持
//   原样，译员只需保留它们，不必翻译。
// - `settings.savedWithWarnings` 里带 `{n}` 插值，数值由运行时填入。
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine` 里带
//   `<strong>` 行内标记，组件用 `{@html}` 渲染；译员请原样保留这两个标签。
export const settings: Record<string, string> = {
  // ── 加载与提示 ──
  "settings.loading": "加载中…",
  "settings.configSaved": "配置已保存",
  "settings.unsavedLeave": "设置页有尚未保存的参数。离开将丢弃这些改动，确定离开？",
  "settings.savedWithWarnings": "已保存，{n} 项提示",
  "settings.savedWarningsTitle": "查看提示详情",
  "settings.confirmDeleteKey":
    "从系统密钥链删除这枚 API Key？删除后相关任务会立即开始报鉴权失败，且无法恢复。",
  "settings.keyStored": "密钥已写入系统密钥链",
  "settings.keyDeleted": "密钥已删除",
  "settings.defaultWakeWord": "新唤醒词",
  "settings.wakeWordItem": "唤醒词 {n}",
  "settings.thresholdItem": "灵敏度 {n}",

  // ── 开关 / 参数 的归类提示 ──
  // 开关类改完立刻生效并写盘；参数类攒着，点底部「保存更改」才写盘。
  "settings.tagInstant": "即时生效",
  "settings.tagPending": "待保存",
  "settings.applied": "已生效",
  "settings.pendingHint": "有参数尚未保存，点「保存配置」写入。",
  "settings.noPendingHint": "所有参数均已保存。开关类改动即时生效。",

  // ── 处理流程（置顶：用户最容易找的开关）──
  "settings.flow": "处理流程",
  "settings.autoAsr": "自动转写（文件入库后立即排队）",
  "settings.autoLlm": "自动整理（转写完成后立即排队）",
  "settings.chineseSimplified": "中文统一转简体",
  "settings.simplifyAll": "历史文稿",
  "settings.simplifyAllAction": "转为简体",
  "settings.simplifyAllRunning": "转换中…",
  "settings.simplifyAllConfirm": "把已有转写稿与提炼稿转成简体？用户手写的编辑稿不会被改动。",
  "settings.simplifyAllDone": "已转换 {n} 篇文稿",
  "settings.hintSimplifyAll": "只处理转写稿与提炼稿",
  "settings.hintFlow":
    "两个自动化默认都关闭：录音与扫描到的文件只做登记。到「录音库 → 处理」一次补齐 —— 还没转写的排进转写，已转写还没提炼的排进整理。打开「自动转写」则回到入库即排队；「自动整理」决定转写完成后是否自动接着整理。",

  // ── 通用 ──
  "settings.general": "通用",
  "settings.uiLanguage": "界面语言",
  "settings.languageSystem": "跟随系统",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "主题",
  "settings.themeSystem": "跟随系统",
  "settings.themeLight": "浅色",
  "settings.themeDark": "深色",
  "settings.recursiveScan": "递归子目录",

  // ── 录音 ──
  "settings.recording": "录音",
  "settings.maxDurationSecs": "单次最大时长（秒）",
  "settings.silenceThreshold": "静音阈值（RMS）",
  "settings.silenceWarnSecs": "静音告警延时（秒）",

  // ── 归档 ──
  "settings.archive": "归档",
  "settings.archiveStrategy": "归档策略",
  "settings.archiveNone": "不自动归档",
  "settings.archiveCopy": "仅复制副本",
  "settings.archiveMove": "移动原文件（外部导入仍复制）",
  "settings.archiveDir": "归档目录",
  "settings.openArchiveDir": "打开归档目录",
  "settings.hintArchive":
    "整理成功后执行：复制会在数据目录的 assets/archive 留一份副本；移动只对本地录制的文件生效，外部导入的文件不会被搬离原目录。归档失败不影响纪要，可在录音库展开行重试。",

  // ── 口令唤醒 ──
  "settings.wakeWord": "口令唤醒",
  "settings.enable": "启用",
  "settings.sensitivity": "灵敏度",
  // 麦克风检测：开启口令前必须测过一次麦克风
  "settings.kwsMicCheck": "麦克风检测",
  "settings.kwsMicCheckAction": "检测麦克风",
  "settings.kwsMicChecking": "检测中…",
  "settings.kwsMicOk": "麦克风可用",
  "settings.kwsMicFail": "麦克风不可用",
  "settings.kwsNeedMic":
    "开启口令唤醒前需要先通过麦克风检测 —— 口令靠麦克风听声音，设备不可用时开了也听不见。",
  "settings.commandWindowMs": "命令窗口（毫秒）",
  "settings.hintCommandWindow": "唤醒后在此窗口内接受「开始/结束」",
  "settings.cooldownMs": "冷却时长（毫秒）",
  "settings.playSound": "播放提示音",
  "settings.showPopup": "命中唤醒词时显示主窗口",
  "settings.addWakeWord": "添加唤醒词",
  "settings.noteWakeWordUsage":
    "唤醒词应避开会议高频词。「开始」「结束」在会议里出现太频繁，不适合作为唤醒词；此处只把它们作为<strong>命令词</strong>，需先唤醒再下命令。",
  "settings.noteWakeWordEngine":
    "唤醒词应避开会议高频词。「开始」「结束」在会议里出现太频繁，只作为<strong>命令词</strong>使用——需先说出唤醒词，再在命令窗口内下命令。",

  // ── 远端 ASR / LLM / 向量库：共用的字段标签 ──
  "settings.baseUrl": "Base URL",
  "settings.model": "模型",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "已设置（输入以替换）",
  "settings.keyPlaceholderUnset": "未设置",

  // ── ASR 模型 ──
  "settings.remoteAsr": "ASR 模型",
  "settings.timeoutSecs": "超时（秒）",

  // ── LLM ──
  "settings.temperature": "温度",
  "settings.maxOutputTokens": "最大输出 token",
  "settings.mapThresholdTokens": "分层阈值（token）",
  "settings.hintMapReduce": "超过此值走 Map-Reduce",

  // ── 任务 ──
  "settings.tasks": "任务",
  "settings.concurrency": "并发上限",
  "settings.hintConcurrency": "改动需重启应用才生效",
  "settings.maxRetry": "最大重试",
  "settings.chunkMaxMib": "分片上限（MiB）",
  "settings.hintChunkMaxMib": "远端上限 25MiB，留余量",
  "settings.chunkOverlapSecs": "分片重叠（秒）",
  "settings.taskTimeoutSecs": "任务超时（秒）",
  "settings.hintTaskTimeout": "单个任务单次执行的硬超时；超时会中止并标为失败，避免卡住占满并发。",

  // ── 窗口与托盘 ──
  "settings.windowAndTray": "窗口与托盘",
  "settings.trayEnabled": "启用系统托盘",
  "settings.trayOn": "托盘已启用",
  "settings.trayOff": "托盘已关闭",
  "settings.hintTray": "关闭后不注册系统托盘图标；关闭或最小化窗口不会隐藏到托盘。",
  "settings.closeToTray": "关闭时到托盘",
  "settings.hintKeepRunning": "关闭时到托盘会在后台保持运行；口令唤醒与全局热键依赖应用常驻",
  "settings.minimizeToTray": "最小化到托盘",
  "settings.hintMinimizeToTray": "点击最小化按钮时隐藏到托盘，任务栏不再显示窗口；需先启用系统托盘",
  "settings.autostart": "开机启动到托盘",
  "settings.hintAutostart": "登录 Windows 后自动在后台启动；需先启用系统托盘。关闭托盘总开关时会一并关闭此选项",

  // ── 全局快捷键 ──
  "settings.shortcuts": "全局快捷键",
  "settings.shortcutsEnabled": "启用全局快捷键",
  "settings.shortcutsHint": "窗口失焦时也生效，格式如 CommandOrControl+Shift+R",
  "settings.shortcutRecord": "开始 / 停止录音",
  "settings.shortcutKws": "开关口令监听",
  "settings.shortcutSilence": "插入静默标记",
  "settings.shortcutPlaceholder": "留空表示不绑定",
  "settings.shortcutsFailed": "以下快捷键未能注册：",
  "settings.shortcutDuplicate": "与另一个快捷键重复",
  "settings.shortcutRejected": "系统拒绝注册：{reason}",

  // ── 口令唤醒引擎 ──
  "settings.wakeEngine": "口令唤醒引擎",
  "settings.kwsModelMissingTitle": "未找到 KWS 模型目录：",
  "settings.kwsModelMissingHint":
    "请下载 sherpa-onnx 的中文 KWS 模型（encoder/decoder/joiner/tokens）放入该目录。",

  // ── 说话人分离 ──
  "settings.diarization": "说话人分离",
  "settings.diarizationModelMissingTitle": "未找到分离模型：",
  "settings.diarizationModelMissingHint":
    "需要 pyannote 分割模型与 3D-Speaker 嵌入模型（均为 .onnx）。",
  "settings.noteDiarization":
    "分离结果按时间重叠度标注到文稿段落上（重叠不足 30% 不标注，避免串音误判）。可在录音库页对单条录音执行分离。",

  // ── 嵌入模型 ──
  "settings.vectorKb": "嵌入模型",
  "settings.vectorDimension": "向量维度",
  "settings.hintRebuildIndex": "更换模型需重建索引",
  "settings.topK": "检索条数",
  "settings.kbProvider": "向量来源",
  "settings.kbProviderRemote": "远端 API",
  "settings.kbProviderLocal": "本地插件",
  "settings.kbLocalPlugin": "本地向量模型",
  "settings.kbLocalPluginAuto": "自动（第一个可用插件）",
  "settings.kbLocalNoPlugin":
    "还没有可用的本地向量插件。请到「插件」页按步骤安装 llama-embedding 与 GGUF 模型。",
  "settings.hintKbLocal":
    "完全离线：以子进程调用 llama.cpp 读取本地 GGUF 模型。本地与远端向量不通用，切换来源后必须重建索引。",
  "settings.hintKbRemote":
    "调用 OpenAI 兼容的 /v1/embeddings。远端与本地向量不通用，切换来源后必须重建索引。",

  // ── 转写引擎（与向量库同构的 provider 选择）──
  "settings.asrProvider": "转写引擎",
  "settings.asrProviderRemote": "远端 API",
  "settings.asrProviderLocal": "本地插件 ASR",
  "settings.asrLocalPlugin": "本地 ASR 插件",
  "settings.asrLocalPluginAuto": "自动（第一个可用插件）",
  "settings.asrLocalNoPlugin":
    "还没有可用的本地 ASR 插件。请到「插件」页按步骤安装 whisper-local 与模型文件。",
  "settings.hintAsrLocal":
    "完全离线：调用本地 whisper-cli 插件读取音频。选本地后远端 API 不再参与转写。",
  "settings.hintAsrRemote":
    "调用 OpenAI 兼容的 /v1/audio/transcriptions。远端失败不会自动回落本地，需自行改回本地。",

  // ── 模型设置页 ──
  "models.lead":
    "这里只放云端模型与 API 凭证。修改后点底部保存；API Key 单独写入系统密钥链，不随配置落盘。",

  // ── 导出 ──
  "settings.export": "导出",
  "settings.pandocPath": "pandoc 路径",
  "settings.exportDefaultDir": "默认导出文件夹",
  "settings.exportDefaultDirPlaceholder": "留空 = 数据目录里的 exports",
  "settings.exportDefaultDirChoose": "选择文件夹…",
  "settings.exportDefaultDirClear": "恢复默认",
  "settings.placeholderPandocPath": "PATH 中找不到时使用此路径",
  "settings.pdfEngine": "PDF 引擎",
  "settings.pdfEngineAuto": "自动（优先 typst）",
  "settings.pdfEngineFromPlugin": "插件：{name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "未检测到 PDF 引擎，导不了 PDF",
  "settings.defaultExporter": "默认导出插件",
  "settings.defaultExporterNone": "不用插件（pandoc 默认样式）",
  "settings.exporterBundled": "内置",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "未检测到 pandoc：只能导出 Markdown，其余格式不可用。",

  // ── 状态徽标 ──
  "settings.enabled": "已开启",
  "settings.disabled": "已关闭",
  "settings.modelReady": "模型就位",
  "settings.modelMissing": "缺少模型",

  // ── 操作按钮 ──
  "settings.save": "保存",
  "settings.delete": "删除",
  "settings.saveConfig": "保存配置",

  // ── 说明 ──
  "settings.noteKeychain":
    "密钥写入系统密钥链（Windows Credential Manager / macOS Keychain / Linux Secret Service），配置文件与数据库中均无明文。",

  // ---- 环境体检（0.9.0 从插件页移到设置页底部；0.12.0 加入 ffmpeg） ----
  "settings.environmentTitle": "环境体检",
  "settings.environmentRecheck": "重新检测",

  // ---- 清理存储空间（临时 / 缓存产物）----
  "settings.storageCleanup": "清理存储空间",
  "settings.storageBusyLabel": "清理中…",
  "settings.storageBusy": "有 {n} 个任务正在运行，请等它们结束后再清理。",
  "settings.storageNothing": "没有可清理的临时文件。",
  "settings.storageConfirm": "将清理约 {size} 的临时文件（不影响录音与文稿）。继续？",
  "settings.storageDone": "已清理，释放 {size}。",
  "settings.storageDonePartial": "已释放 {size}，{n} 项未能清理。",
  "settings.storageCat.serverLogs": "本地向量服务日志",
  "settings.storageCat.asrProbe": "转写测试音频",
  "settings.storageCat.exportTmp": "导出临时目录",
  "settings.storageCat.asrStage": "转写中转目录",
  "settings.storageCat.chunks": "转写分片残留",
  "settings.environmentPdfEngine": "PDF 引擎",
  "settings.environmentCjkFont": "中文字体",
  "settings.environmentMic": "麦克风",
  "settings.environmentMicUnavailable": "无法采集",
  "settings.micNoSignal": "能打开，但没有声音信号",
  "settings.environmentMicOpenSettings": "打开麦克风权限设置",
  "settings.environmentNotInstalled": "未安装",
  "settings.environmentNotDetected": "未检测到",
  "settings.environmentFfmpegOptional": "（可选，当前音频解码走内置解码器，不影响使用）",
  "settings.environmentFfmpegBroken": "文件存在但无法运行",
  "settings.environmentPdfEngineRecommended": "（推荐 typst）",
  "settings.environmentListSeparator": "、",
  "settings.environmentNote": "pandoc 是 GPL v2+ 许可，打包进安装包会触发源码提供义务，因此由用户自行安装，主程序只做检测与调用。缺中文字体时 PDF 里的中文会**整段消失**（不是乱码），因此导出前会主动检查。",
  "settings.pandocSourcePath": "（来自 PATH）",
  "settings.pandocSourceConfigured": "（来自自定义路径）",
  "settings.pandocSourcePlugin": "（来自插件内置）",

  // ---- 模型设置页：连通性自检与停用语义 ----
  "models.testAction": "测试有效性",
  "models.testing": "测试中…",
  "models.testOk": "连接正常",
  "models.testFail": "连接失败",
  "models.asrDisabledHint": "停用后转写不可用（本地与远端都不跑）。",
  "models.llmDisabledHint": "停用后自动整理会跳过、不入队；手动点「整理」时会提示已在模型设置中停用。",
  "models.kbDisabledHint": "停用后知识库提问入口不可用，已有索引数据保留。",
  "settings.recycleRetention": "回收站保留期",
  "settings.hintRecycleRetention": "删除的录音/文稿/纪要会先进入应用回收站；到期或手动清空后会移入系统回收站，不会永久删除。",
  "settings.recycleDays7": "7 天（一周）",
  "settings.recycleDays30": "30 天（一月）",
  "settings.recycleDays90": "90 天（一季）",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "界面语言也用于整理、润色和问答的输出语言。本地 SenseVoice 仅支持中文、英文、日文、韩文和粤语，其他语言会自动检测；本地嵌入模型以中文为主，其他语言的知识库检索效果可能有限。",
};
