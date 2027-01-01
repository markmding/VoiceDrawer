// 録音ライブラリページのUI文言 —— 日本語
export const library: Record<string, string> = {
  // ── セクション見出し ──
  "library.section.libraries": "録音ライブラリ",
  "library.section.recordings": "録音（{n}）",

  // ── テーブルの列 ──
  "library.column.name": "名前",
  "library.column.path": "パス",
  "library.column.status": "状態",
  "library.column.lastScan": "前回のスキャン",
  "library.column.title": "タイトル",
  "library.column.fileType": "種類",
  "library.column.duration": "長さ",
  "library.column.created": "登録日時",

  // ── 操作 ──
  "library.action.add": "追加",
  "library.action.addFolder": "フォルダーを追加",
  "library.action.remove": "除外",
  "library.action.scan": "スキャン",
  "library.action.scanning": "スキャン中…",
  "library.action.start": "ワンクリック転写",
  "library.action.stop": "停止",
  "library.action.transcribe": "文字起こし",
  "library.action.retranscribe": "文字起こしをやり直す",
  "library.action.transcribing": "文字起こし実行中です。お待ちください",
  "library.action.chooseFolder": "フォルダーを選択",
  "library.action.openFolder": "フォルダーを開く",
  "library.action.collapse": "折りたたむ",

  // ── 工程（録音ライブラリは文字起こしのみ担当） ──
  "library.stage.none": "未着手",

  // ── フォーム ──
  "library.form.pathPlaceholder": "録音ディレクトリの絶対パス",
  "library.form.namePlaceholder": "表示名（空欄の場合はディレクトリ名）",

  // ── タグ ──
  "library.tag.filterLabel": "タグで絞り込み",
  "library.tag.all": "すべて",
  "library.tag.remove": "タグを削除",
  "library.delete.confirm": "この録音をごみ箱へ移動しますか？音声ファイルは元の場所に残り、アプリのごみ箱から復元できます。",
  "library.delete.confirmFile": "この録音と音声ファイルをまとめてごみ箱へ移動しますか？アプリのごみ箱から復元できます。期限切れまたは清空後はシステムのごみ箱へ移ります。",
  "library.delete.partial": "ごみ箱へ移動しましたが、{n} 個のファイルを移動できませんでした。",
  "library.archive.path": "アーカイブファイル",
  "library.archive.failed": "アーカイブに失敗",
  "library.archive.retrying": "アーカイブ中…",
  "library.action.openArchive": "アーカイブ先を開く",
  "library.action.retryArchive": "アーカイブを再試行",

  "library.tag.placeholder": "タグ",
  "library.tag.button": "タグ",
  "library.tag.manage": "タグを管理",
  "library.tag.panelTitle": "タグを管理",
  "library.tag.empty": "タグはまだありません。",
  "library.tag.add": "追加",
  "library.batch.count": "{n} 件を選択",
  "library.batch.selectAll": "すべて選択",
  "library.batch.selectOne": "{title} を選択",
  "library.batch.transcribe": "まとめて書き起こし",
  "library.batch.tag": "まとめてタグ付け",
  "library.batch.ignore": "一括除外",
  "library.batch.delete": "まとめて削除",
  "library.batch.clear": "選択を解除",
  "library.batch.progress": "処理中 {done}/{total}",
  "library.batch.done": "{n} 件完了しました",
  "library.batch.queued": "書き起こし {n} 件を登録しました",
  "library.batch.failed": "{total} 件中 {failed} 件失敗",
  "library.batch.confirmDelete": "選択した {n} 件の録音とディスク上のファイルを削除しますか？元に戻せません。",
  "library.batch.confirmIgnore": "選択した {n} 件の録音を一覧から除外しますか？ディスク上のファイルは移動・削除されません。「除外リスト」から戻せます。",
  "library.batch.tagPrompt": "選択した {n} 件に付けるタグ名を入力してください",

  // ---- 预览与忽略文件清单 ----
  "library.preview.play": "試聴",
  "library.preview.stop": "停止",
  "library.preview.hint": "下のプレーヤーでこの録音を試聴します",
  "library.ignore.hint": "除外してもディスク上のファイルは移動・削除されません。「除外リスト」から戻せます。",
  "library.ignore.fileMissing": "ファイルが見つかりません",
  "library.ignore.restore": "復元",
  "library.ignore.moved": "復元しました",
  "library.search.placeholder": "タイトルまたはファイル名を検索",
  "library.search.format": "形式",
  "library.search.formatAll": "すべての形式",
  "library.search.time": "登録日",
  "library.search.from": "開始日",
  "library.search.to": "終了日",
  "library.search.clear": "絞り込みを解除",
  "library.search.empty": "条件に一致する録音はありません。",
  "library.search.resultCount": "{total} 件中 {n} 件が一致",

  // ── ページ送り ──
  "library.list.loadMore": "さらに読み込む（残り {n} 件）",
  "library.list.pageInfo": "{total} 件中 {shown} 件を表示",

  // ── 状態のバッジ ──
  "library.badge.normal": "正常",
  "library.badge.abnormal": "異常",
  "library.badge.unmounted": "アンマウント済み",

  // ── 空の状態 ──
  "library.empty.libraries":
    "録音ライブラリがありません。「{action}」をクリックして録音の保存先ディレクトリをマウントしてください。",
  "library.empty.recordings":
    "録音がまだありません。「録音」ページで記録するか、外部ディレクトリをマウントしてスキャンしてください。",

  // ── スキャン結果 ──
  "library.scan.summary":
    "スキャン完了：追加 {added}、変更 {changed}、スキップ {skipped}、欠落 {missing}、エラー {errors}",
  "library.scan.skippedLinks": "スキップしたシンボリックリンク: {n} 件（追跡しません）",

  "library.process.summary":
    "開始：新規 {added}、文字起こし追加 {transcribe}、既にキュー {already}、エラー {errors}",
  "library.process.nothing": "文字起こしが必要な録音はありません",

  // ── 録音の状態（次の一手だけを示す：文字起こし / やり直し） ──
  "library.status.untranscribed": "未文字起こし",
  "library.status.transcribed": "文字起こし済み",
  "library.status.failed": "失敗",
  "library.status.missing": "ファイルが見つかりません",
  "library.hint.fileMissing":
    "音声ファイルがディスク上にありません。再スキャンで復元できます。この記録を削除しても構いません。",

  // ── ソース ──
  "library.source.internal": "ローカル録音",
  "library.source.external": "外部インポート",

  // ── その他 ──
  "library.transcribeTemplateTitle": "テンプレートを選択",
  "library.asrTemplateLabel": "文字起こしテンプレート（ASR プロンプト）",
  "library.summarizeTemplateLabel": "整理テンプレート（文字起こし後の自動整理）",
};
