// 录音库页的界面文案 —— 简体中文
export const library: Record<string, string> = {
  // ── 分区标题 ──
  "library.section.libraries": "录音库",
  "library.section.recordings": "录音（{n}）",

  // ── 表格列 ──
  "library.column.name": "名称",
  "library.column.path": "路径",
  "library.column.status": "状态",
  "library.column.lastScan": "上次扫描",
  "library.column.title": "标题",
  "library.column.fileType": "类型",
  "library.column.duration": "时长",
  "library.column.created": "录入时间",

  // ── 操作 ──
  "library.action.add": "添加",
  "library.action.addFolder": "添加文件夹",
  "library.action.remove": "排除",
  "library.action.scan": "扫描",
  "library.action.scanning": "扫描中…",
  "library.action.start": "一键转写",
  "library.action.stop": "停止",
  "library.action.transcribe": "转写",
  "library.action.retranscribe": "重新转写",
  "library.action.transcribing": "转写进行中，请稍候",
  "library.action.chooseFolder": "选择文件夹",
  "library.action.openFolder": "打开所在文件夹",
  "library.action.collapse": "收起",

  // ── 环节（录音库只负责转写） ──
  "library.stage.none": "未开始",

  // ── 表单 ──
  "library.form.pathPlaceholder": "录音目录的绝对路径",
  "library.form.namePlaceholder": "显示名称（留空则用目录名）",

  // ── 标签 ──
  "library.tag.filterLabel": "标签筛选",
  "library.tag.all": "全部",
  "library.tag.remove": "移除标签",
  "library.delete.confirm": "将这条录音移入回收站？音频文件原地保留，可在应用回收站恢复。",
  "library.delete.confirmFile": "将这条录音与音频文件一起移入回收站？可在应用回收站恢复；到期或清空后会移入系统回收站。",
  "library.delete.partial": "已移入回收站，但有 {n} 个文件未能移动。",
  "library.archive.path": "归档文件",
  "library.archive.failed": "归档失败",
  "library.archive.retrying": "归档中…",
  "library.action.openArchive": "打开归档位置",
  "library.action.retryArchive": "重试归档",

  "library.tag.placeholder": "标签",
  "library.tag.button": "标签",
  "library.tag.manage": "管理标签",
  "library.tag.panelTitle": "管理标签",
  "library.tag.empty": "还没有标签。",
  "library.tag.add": "添加",
  "library.batch.count": "已选 {n} 项",
  "library.batch.selectAll": "全选",
  "library.batch.selectOne": "选择 {title}",
  "library.batch.transcribe": "批量转写",
  "library.batch.tag": "批量打标签",
  "library.batch.ignore": "批量排除",
  "library.batch.delete": "批量删除",
  "library.batch.clear": "取消选择",
  "library.batch.progress": "处理中 {done}/{total}",
  "library.batch.done": "已完成 {n} 项",
  "library.batch.queued": "已提交 {n} 条转写任务",
  "library.batch.failed": "{failed} 项失败（共 {total} 项）",
  "library.batch.confirmDelete": "删除选中的 {n} 条录音及其磁盘文件？此操作不可撤销。",
  "library.batch.confirmIgnore": "从列表排除选中的 {n} 条录音？不会移动或删除磁盘文件，可在「排除清单」里取消排除。",
  "library.batch.tagPrompt": "给选中的 {n} 条录音添加标签（输入标签名）",

  // ---- 预览与忽略文件清单 ----
  "library.preview.play": "预览",
  "library.preview.stop": "停止",
  "library.preview.hint": "在下方播放器里直接试听这段录音",
  "library.ignore.hint": "排除后不会移动或删除磁盘文件，可在「排除清单」里取消排除。",
  "library.ignore.fileMissing": "文件已丢失",
  "library.ignore.restore": "恢复",
  "library.ignore.moved": "已恢复",
  "library.search.placeholder": "搜索标题或文件名",
  "library.search.format": "格式",
  "library.search.formatAll": "全部格式",
  "library.search.time": "录入日期",
  "library.search.from": "开始日期",
  "library.search.to": "结束日期",
  "library.search.clear": "清除筛选",
  "library.search.empty": "没有符合筛选条件的录音。",
  "library.search.resultCount": "找到 {n} 条（共 {total} 条）",

  // ── 分页 ──
  "library.list.loadMore": "加载更多（还有 {n} 条）",
  "library.list.pageInfo": "显示 {shown} / {total} 条",

  // ── 状态徽标 ──
  "library.badge.normal": "正常",
  "library.badge.abnormal": "异常",
  "library.badge.unmounted": "已卸载",

  // ── 空状态 ──
  "library.empty.libraries": "还没有录音库。点击「{action}」挂载一个存放录音的目录。",
  "library.empty.recordings": "还没有录音。在「录音」页录制，或挂载外部目录后扫描。",

  // ── 扫描结果 ──
  "library.scan.summary":
    "扫描完成：新增 {added}，变更 {changed}，跳过 {skipped}，缺失 {missing}，出错 {errors}",
  "library.scan.skippedLinks": "跳过的符号链接：{n} 个（不跟随链接）",

  "library.process.summary":
    "开始转写：新增 {added}，入队 {transcribe}，已在队列 {already}，出错 {errors}",
  "library.process.nothing": "没有需要转写的录音",

  // ── 录音状态（只服务「下一步」：转写 / 重转写） ──
  "library.status.untranscribed": "未转写",
  "library.status.transcribed": "已转写",
  "library.status.failed": "失败",
  "library.status.missing": "文件已丢失",
  "library.hint.fileMissing":
    "音频文件已不在磁盘上。重新扫描可恢复；也可以直接删除这条记录。",

  // ── 来源 ──
  "library.source.internal": "本地录制",
  "library.source.external": "外部导入",

  // ── 其它 ──
  "library.transcribeTemplateTitle": "选择模板",
  "library.asrTemplateLabel": "转写模板（ASR 提示词）",
  "library.summarizeTemplateLabel": "整理模板（转写后自动整理）",
};
