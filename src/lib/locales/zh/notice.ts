// 后端提示（UserNotice）的界面文案 —— 简体中文
//
// 这些 key 由 `src/lib/warnings.svelte.ts` 的 NOTICE_KEYS 映射到后端 code。
// 技术标识（pandoc / typst / pdftotext / poppler / CJK / PATH / md / url 等）
// 保持原样，不要翻译。
export const notice: Record<string, string> = {
  // ── 配置校验 ──
  "notice.config.concurrencyZero": "任务并发上限为 0，任务将无法执行",
  "notice.config.chunkMaxZero": "分片上限为 0，分片将失败",
  "notice.config.asrBaseUrlEmpty": "远端 ASR 的 Base URL 为空",
  "notice.config.llmBaseUrlEmpty": "LLM 的 Base URL 为空",
  "notice.config.kwsNoWakeWords": "口令监听已开启但未设置唤醒词",
  "notice.config.kwsThresholdMismatch": "唤醒词数量与灵敏度设置数量不一致，将按默认值补齐",

  // ── 配置读写 ──
  "notice.config.readFailed": "读取配置文件失败，已使用默认配置：{error}",
  "notice.config.parseFailed": "配置文件格式错误，已使用默认配置：{error}",
  "notice.config.backedUp": "原文件已备份为 {path}",
  "notice.config.backupFailed":
    "备份原文件失败（{error}）；原文件仍在原处，保存新配置会覆盖它",
  "notice.config.migrated":
    "配置已升级：自动转写 / 自动整理默认关闭；需要批量处理请到录音库点「处理」",

  // ── 导出环境体检 ──
  "notice.export.customPandocMissing":
    "自定义 pandoc 路径不存在（{path}），已使用 PATH 中的 pandoc",
  "notice.export.pluginPandoc":
    "使用的是导出插件内置的 pandoc（非系统级）。建议安装系统 pandoc 以获得更好的兼容性。",
  "notice.export.pandocMissing":
    "未检测到 pandoc，请安装后启用 docx / pdf / html 导出（md 导出不受影响）",
  "notice.export.pandocOld":
    "pandoc 版本 {version} 较低，建议升级到 3.0 以上（Typst 引擎与 CJK 字体提示需 3.x）",
  "notice.export.noPdfEngine": "未检测到可用的 PDF 引擎（推荐 typst），PDF 导出不可用",
  "notice.export.pdfEngineConflict":
    "PDF 引擎 {engine} 存在冲突：插件 {plugins} 同时声明了它，已跳过这个引擎；请只保留一个。",
  "notice.export.pdfEngineRuntimeMissing":
    "PDF 引擎 {engine} 的插件 {plugin} 不可用：可执行文件缺失（{path}）",
  "notice.export.noCjkFont":
    "系统未检测到中文字体，PDF 中的中文可能显示为空白（不是乱码）",

  // ── 导出结果 ──
  "notice.export.cjkFontMissing":
    "未检测到系统 CJK 字体：PDF 中的中文可能整段消失。安装 Noto CJK 字体后重试。",
  "notice.export.verifyFailed": "未能校验 PDF 中文（pdftotext 返回错误）：{detail}",
  "notice.export.verifyNoPdftotext":
    "未能校验 PDF 中文：系统未安装 pdftotext（poppler）。若打开后中文缺失，请安装 CJK 字体后重新导出。",
  "notice.export.verifyError": "未能校验 PDF 中文：{detail}",

  // ── 命令错误（error.*）──
  "error.library.pathMissing": "目录不存在：{path}",
  "error.library.pathInvalid": "无法解析目录路径：{path}",
  "error.library.pathNotDir": "不是目录：{path}",
  "error.library.pathOverlap":
    "该目录与已启用的录音库「{name}」重叠（同一目录或其子目录）。请先移除其中一个，避免同一批文件被重复入库与重复转写。",
  "error.library.notFound": "录音库不存在：{id}",
  "error.database.locked": "数据库暂时不可用，请稍后重试",
  "error.database.queryFailed": "读取本地数据失败，请重试：{detail}",
  "error.export.transcriptMissing": "文稿不存在，可能已被删除",
  "error.export.pluginMissing": "未找到导出插件：{id}",
  "error.export.pandocMissing": "未检测到 pandoc，请安装后重试（md 导出不受影响）",
  "error.task.notCancellable": "任务不存在或已结束，无法取消",
  "error.task.notSuspendable": "任务不存在或已在运行，无法暂停",
  "error.task.notResumable": "任务不存在或未被暂停，无法继续",
  "error.task.notDeletable": "任务不存在，或正在执行中（请先取消）",
  "error.task.stillRunning": "任务仍在执行，请等它结束后再重试",
  "error.task.notRetryable": "任务不存在，或仍在排队/运行中",
  "error.recording.archiveDisabled": "归档策略为「不自动归档」",
  "error.kb.disabled": "知识库已在模型设置中停用",
  "error.llm.disabled": "LLM 已在模型设置中停用",
  "error.transcript.noText": "还没有可整理的文本，请先转写或编辑",
  "error.transcript.notFound": "文稿不存在，可能已被删除",
  "error.transcript.noRecording": "这篇文稿没有关联录音，无法整理",
  "error.transcript.emptyTitle": "标题不能为空",
  "error.secret.notFound": "密钥不存在",
  "error.secret.unavailable": "系统密钥链不可用：{detail}",
  "error.secret.failed": "密钥链操作失败：{detail}",
  "error.diarization.modelMissing": "未找到说话人分离模型目录。已搜索：{paths}",
  "error.diarization.noTranscript": "该录音尚未生成文稿，无法做说话人分离",
  "error.diarization.decodeFailed":
    "该录音无法用于说话人分离（需先归一化音频）：{detail}",
  "error.recording.notFound": "录音不存在：{uuid}",
  "error.docs.changedDuringProcess":
    "文档在整理期间已发生变化，本次整理结果已丢弃，请重试",
  "error.llmTemplate.missingPlaceholder":
    "提示词模板缺少 {placeholder} 占位符，请在用户提示词中补上后再保存",
  "notice.kb.syncFailed": "知识库后台同步失败，已重新排队，稍后自动重试：{error}",
};
