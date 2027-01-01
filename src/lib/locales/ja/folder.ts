// フォルダー管理（録音ライブラリ／文書ライブラリ共通）の界面文案 —— 日本語
//
// 概要バーとフォルダー管理モーダルは両ライブラリで共通なので、文案を独立した
// 分片に置く。ライブラリ名や「録音／文書」の違いはページ側から引数で渡す。
export const folder: Record<string, string> = {
  // ── 概要バー ──
  "folder.bar.count": "{n} 個のフォルダー",
  "folder.bar.andMore": " ほか {n} 件",
  "folder.bar.lastScan": "前回のスキャン {time}",
  "folder.bar.attention": "{n} 件要確認",
  "folder.bar.ignored": "除外リスト {n}",
  "folder.bar.manage": "管理",
  "folder.bar.empty":
    "スキャン用フォルダーが未登録です。ここにはローカル録音／新規作成のみ表示されます",

  // ── 管理モーダル ──
  "folder.scanAll": "すべてスキャン",
  "folder.neverScanned": "未スキャン",
  "folder.title": "{lib} · 管理",
  "folder.tabFolders": "フォルダー（{n}）",
  "folder.tabIgnored": "除外リスト（{n}）",
  "folder.countColumn": "{unit}数",
  "folder.adding": "追加中…",

  // ── モーダルの注記 ──
  "folder.footFolders":
    "アンマウントするとそのフォルダー内の項目が表示されなくなるだけで、ディスク上のファイルは削除されません。",
  "folder.footIgnored": "除外した項目の元ファイルはディスク上に残り、除外を解除すると一覧に戻ります。ここでの「ごみ箱へ移動」はアプリのごみ箱へ移すだけで、永久削除はしません。",

  // ── 除外ファイル一覧 ──
  "folder.ignoredEmpty": "除外リストは空です。一覧の「⋯」→「除外」で除外した項目がここに表示されます。",
  "folder.delete": "ごみ箱へ移動",
  "folder.deleteConfirm": "「{title}」をごみ箱へ移動しますか？アプリのごみ箱から復元できます（永久削除ではありません）。",
};
