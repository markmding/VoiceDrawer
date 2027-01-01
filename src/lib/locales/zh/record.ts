// 录音页（RecordPage.svelte）的界面文案 —— 简体中文
//
// 说明：
// - `WAV` / `16bit` / `Hz` / `ASR` / `LLM` 等技术标识在各语言中保持原样，
//   译员只需保留它们，不必翻译。
// - `record.formatValue` / `record.sampleRateValue` 里带 `{rate}` 插值，
//   数值由运行时填入。
export const record: Record<string, string> = {
  // ── 录音模式切换 ──
  "record.modeClick": "点按启停",
  "record.modePress": "按住录音",

  // ── 状态指示 ──
  "record.statusRecording": "录音中",
  "record.statusListening": "监听口令中",
  "record.statusIdle": "空闲",

  // ── 口令命中提示 ──
  "record.keywordHit": "命中口令「{keyword}」",

  // ── 口令动作未生效时的反馈 ──
  // 后端只给语言中立的原因码，具体措辞在前端按语言映射。
  "record.kwsNotApplied": "口令没有生效：{reason}",
  "record.silenceMarked": "已插入 {n} 秒静默标记",
  "record.silenceNeedsRecording": "静默标记只在录音中可用",
  "record.silenceDetected": "已连续 {n} 秒没有检测到声音，请检查输入设备",
  "record.maxDurationReached": "已达到最大录音时长 {n} 秒，已自动停止",
  "record.kwsReasonNotRecording": "当前没有在录音，无法执行",
  "record.kwsReasonAlreadyRecording": "已经在录音了",
  "record.kwsReasonAlreadyPaused": "录音已经处于暂停状态",
  "record.kwsReasonNotPaused": "录音没有处于暂停状态",
  "record.kwsReasonStartFailed": "启动录音失败，请检查麦克风",
  "record.kwsReasonStopFailed": "结束录音失败，请查看录音页的错误提示",
  "record.kwsReasonUnknown": "未知原因",

  // ── 关键词唤醒（KWS）状态 ──
  "record.kwsState": "状态：{state}",
  "record.kwsStateWaiting": "等待唤醒词",
  "record.kwsStateCommandWindow": "命令窗口",
  "record.kwsStateCooldown": "冷却中",
  "record.kwsWakeWords": "唤醒词：{words}",
  "record.listSeparator": "、",

  // ── 电平表 ──
  "record.levelLabel": "电平",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "空闲时显示上次自检的峰值；开始录音后这里才是实时电平",
  "record.levelNoProbeHint": "还没做过采集自检，电平暂无数据；点「自检」后这里会显示峰值",

  // ── 操作按钮 ──
  "record.holdToRecord": "按住录音",
  "record.releaseToStop": "松开结束",
  "record.startRecording": "开始录音",
  "record.stopRecording": "停止录音",
  "record.startKeywordListening": "开启口令监听",
  "record.stopKeywordListening": "停止口令监听",

  // ── 侧栏：输入设备 ──
  "record.inputDeviceTitle": "输入设备",
  "record.systemDefaultDevice": "系统默认",
  "record.defaultDeviceSuffix": "（默认）",

  // ── 侧栏：采集参数 ──
  "record.activeDevice": "当前设备",
  "record.diagnosticsTitle": "麦克风自检",
  "record.captureParamsTitle": "采集参数",
  "record.channels": "声道",
  "record.nativeSampleRate": "设备原生采样率",
  "record.targetSampleRate": "目标采样率",
  "record.format": "格式",
  "record.formatValue": "16bit · 单声道 · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── 侧栏：录音库提示 ──
  "record.libraryTitle": "录音库",
  "record.hintSavedAs": "录音结束后自动保存为",
  "record.timestampPlaceholder": "时间戳",
  "record.hintQueued":
    "并登记到录音库。要转写请到「录音库 → 处理」排队；也可在「设置 → 处理流程」打开自动转写。",

  // ── 侧栏：设备刷新与回退提示 ──
  "record.refreshDevices": "刷新",
  "record.refreshDevicesTitle": "重新枚举输入设备",
  "record.deviceRefreshFailed": "读取设备列表失败：{error}",
  "record.noDevices": "没有枚举到任何输入设备",
  "record.deviceListHint":
    "列表来自系统枚举。看不到你的麦克风时，先在系统声音设置里确认设备已启用，再点「刷新」。",
  "record.deviceUnavailable": "（不可用）",
  "record.deviceFallback":
    "已改用系统默认设备「{actual}」，配置里的「{requested}」当前不可用。",

  // ── 采集自检 ──
  "record.selfTest": "自检",
  "record.selfTesting": "检测中…请对着麦克风说话",
  "record.selfTestOk": "可以采集：{device}（{rate} Hz · {channels} 声道）",
  "record.selfTestPeak": "峰值电平 {peak}",
  "record.selfTestNoSignal":
    "设备能打开，但没有任何声音信号（峰值 {peak}）。麦克风可能已被拔出、被硬件静音，或被其他程序独占。",
  "record.selfTestFailed": "自检未通过",
  "record.openMicSettings": "打开麦克风权限设置",

  // ── 采集错误：按分类给处置建议 ──
  "record.captureErrorAccessDenied":
    "系统拒绝了麦克风访问。请点「打开麦克风权限设置」允许本应用使用麦克风，然后重试。",
  "record.captureErrorDeviceBusy":
    "麦克风被其他程序占用。请先关闭正在录音或开会的应用，然后重试。",
  "record.captureErrorDeviceMissing":
    "没有可用的麦克风。请确认设备已插好、在系统声音设置里已启用，然后点「刷新」。",
  "record.captureErrorConfigUnsupported":
    "该设备的音频格式无法用于采集。请换一个输入设备，或重新插拔后重试。",
  "record.captureErrorStreamError": "音频流已中断：设备可能被拔出，或权限被撤销。",
  "record.captureErrorWriteError":
    "录音文件写入失败：磁盘空间不足、没有写入权限，或写入队列积压。请停止录音并检查磁盘后重试。",
  "record.captureErrorSilentInput":
    "设备能打开，但收不到任何声音信号。麦克风可能已被拔出、被硬件静音，或被其他程序独占。请确认设备插好、没有静音，然后重试。",
  "record.captureErrorOther": "麦克风采集失败。",
  "record.captureErrorDetail": "原始信息：{message}",
};
