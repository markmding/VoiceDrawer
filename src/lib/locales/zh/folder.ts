// 文件夹管理（录音库 / 文稿库共用）的界面文案 —— 简体中文
//
// 「库概览条」与「文件夹管理模态」是两个库共用的组件，所以文案单独成一
// 分片，不跟着某个页面走。库名与「录音/文档」这类差异由页面通过参数传入，
// 这里只放两库一致的部分。
export const folder: Record<string, string> = {
  // ── 概览条 ──
  "folder.bar.count": "{n} 个文件夹",
  "folder.bar.andMore": " 等 {n} 个",
  "folder.bar.lastScan": "上次扫描 {time}",
  "folder.bar.attention": "{n} 个需注意",
  "folder.bar.ignored": "排除清单 {n}",
  "folder.bar.manage": "管理",
  "folder.bar.empty": "还没有挂载扫描文件夹，这里只显示本机录制 / 新建的内容",

  // ── 管理模态 ──
  "folder.scanAll": "扫描全部",
  "folder.neverScanned": "从未扫描",
  "folder.title": "{lib} · 管理",
  "folder.tabFolders": "文件夹（{n}）",
  "folder.tabIgnored": "排除清单（{n}）",
  "folder.countColumn": "{unit}数",
  "folder.adding": "添加中…",

  // ── 模态底注 ──
  "folder.footFolders": "移除只取消挂载并隐藏该目录下的条目，不会删除磁盘上的任何文件。",
  "folder.footIgnored": "被排除的条目原件仍在磁盘上，取消排除后重新出现在列表里；这里的「移入回收站」会移入应用回收站，不是永久删除。",

  // ── 忽略清单 ──
  "folder.ignoredEmpty": "排除清单是空的。列表里点「⋯」→「排除」的条目会出现在这里。",
  "folder.delete": "移入回收站",
  "folder.deleteConfirm": "将「{title}」移入回收站？可在应用回收站恢复，不是永久删除。",
};
