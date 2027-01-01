// 任务中心页（TasksPage.svelte）的界面文案 —— 简体中文
//
// 说明：
// - `tasks.stat.*` / `tasks.flow.*` 使用 `{n}` 之类的插值占位符。
// - `tasks.flow.step*Prefix` 与 `tasks.flow.step*Suffix` 是一对：中间的
//   `<code>asr</code>` / `<code>llm</code>` 是技术标识，由模板原样渲染，
//   翻译时两部分需按顺序拼接成一个完整句子。
// - `tasks.status.*` / `tasks.type.*` 是状态与类型的展示名；
//   未知取值会原样显示技术标识（不经过本词典）。
export const tasks: Record<string, string> = {
  // ── 顶部统计条 ──
  "tasks.stat.pending": "排队 {n}",
  "tasks.stat.running": "执行 {n}",
  "tasks.stat.suspended": "暂停 {n}",
  "tasks.stat.success": "成功 {n}",
  "tasks.stat.failed": "失败 {n}",

  // ── 操作按钮 ──
  "tasks.action.refresh": "刷新",
  "tasks.action.clear": "清空记录",
  "tasks.action.cancel": "取消",
  "tasks.action.suspend": "暂停",
  "tasks.action.resume": "继续",
  "tasks.action.delete": "删除",
  "tasks.action.retry": "重试",
  "tasks.clearConfirm": "清空所有已结束（成功 / 失败 / 已取消）的任务记录？排队和正在执行的任务会保留。",
  "tasks.deleteConfirm": "删除这条任务记录？",

  // ── 行内提示 ──
  "tasks.hint.queued": "等待执行",

  // ── 空状态 ──
  "tasks.empty": "还没有任务。录音结束或扫描录音库后会自动创建 ASR 任务。",
  "tasks.list.truncated":
    "仅显示最近 {shown} 条，共 {total} 条。清空终态记录可减少总数。",

  // ── 表格列标题 ──
  "tasks.column.type": "类型",
  "tasks.column.recording": "录音",
  "tasks.column.status": "状态",
  "tasks.column.duration": "耗时",
  "tasks.column.retry": "重试",
  "tasks.column.updatedAt": "更新时间",
  "tasks.column.error": "错误",

  // ── 任务状态 ──
  "tasks.status.pending": "排队中",
  "tasks.status.running": "执行中",
  "tasks.status.suspended": "已暂停",
  "tasks.status.success": "成功",
  "tasks.status.failed": "失败",
  "tasks.status.cancelled": "已取消",

  // ── 任务类型 ──
  "tasks.type.asr": "语音识别",
  "tasks.type.llm": "AI 整理",
  "tasks.type.polish": "纪要润色",

  // ── 流程说明 ──
  "tasks.flow.title": "任务流程",
  "tasks.flow.stepAsrPrefix": "录音保存或扫描入库 → 创建",
  "tasks.flow.stepAsrSuffix": "任务（分片 → 远端/本地 ASR → 合并去重）",
  "tasks.flow.stepLlmPrefix": "ASR 成功（且开启自动整理）→ 创建",
  "tasks.flow.stepLlmSuffix": "任务（短文本单次调用，长文本走 Map-Reduce）",
  "tasks.flow.stepWrite": "LLM 完成 → 写入文稿库并建立检索索引",
  "tasks.flow.note":
    "鉴权错误（401/403）不自动重试；网络超时按指数退避重试。程序退出后未完成任务保留在 SQLite，重启自动续跑。设置里可关闭自动转写 / 自动整理，于是只入库、只转写或只整理都能单独跑；录音库页与任务池也可手动触发与重试。",
};
