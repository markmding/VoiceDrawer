// タスク管理ページ（TasksPage.svelte）のUI文言 —— 日本語
export const tasks: Record<string, string> = {
  // ── 統計 ──
  "tasks.stat.pending": "待機中 {n}",
  "tasks.stat.running": "実行中 {n}",
  "tasks.stat.suspended": "一時停止 {n}",
  "tasks.stat.success": "成功 {n}",
  "tasks.stat.failed": "失敗 {n}",

  // ── 操作 ──
  "tasks.action.refresh": "再読み込み",
  "tasks.action.clear": "記録を消去",
  "tasks.action.cancel": "キャンセル",
  "tasks.action.suspend": "一時停止",
  "tasks.action.resume": "再開",
  "tasks.action.delete": "削除",
  "tasks.action.retry": "リトライ",
  "tasks.clearConfirm":
    "終了済み（成功 / 失敗 / キャンセル）のタスク記録をすべて消去しますか？待機中と実行中のタスクは残ります。",
  "tasks.deleteConfirm": "このタスク記録を削除しますか？",

  // ── 行内ヒント ──
  "tasks.hint.queued": "実行待ち",

  // ── 空状態 ──
  "tasks.empty":
    "まだタスクがありません。録音が終わるか録音ライブラリをスキャンすると ASR タスクが自動的に作成されます。",
  "tasks.list.truncated":
    "最新 {shown} 件のみ表示しています（全 {total} 件）。完了したタスクを消去すると減らせます。",

  // ── テーブル列 ──
  "tasks.column.type": "種類",
  "tasks.column.recording": "録音",
  "tasks.column.status": "状態",
  "tasks.column.duration": "所要時間",
  "tasks.column.retry": "リトライ",
  "tasks.column.updatedAt": "更新時刻",
  "tasks.column.error": "エラー",

  // ── 状態 ──
  "tasks.status.pending": "待機中",
  "tasks.status.running": "実行中",
  "tasks.status.suspended": "一時停止中",
  "tasks.status.success": "成功",
  "tasks.status.failed": "失敗",
  "tasks.status.cancelled": "キャンセル済み",

  // ── 種類 ──
  "tasks.type.asr": "音声認識",
  "tasks.type.llm": "AI による整理",
  "tasks.type.polish": "議事録の推敲",

  // ── 処理の流れ ──
  "tasks.flow.title": "タスクの流れ",
  "tasks.flow.stepAsrPrefix": "録音の保存またはスキャンでの取り込み →",
  "tasks.flow.stepAsrSuffix": "タスクを作成（チャンク分割 → 遠端/ローカル ASR → 結合と重複除去）",
  "tasks.flow.stepLlmPrefix": "ASR 成功（自動整理がオンの場合）→",
  "tasks.flow.stepLlmSuffix": "タスクを作成（短いテキストは 1 回、長文は Map-Reduce）",
  "tasks.flow.stepWrite": "LLM 完了 → 文稿ライブラリへ書き込み、検索インデックスを構築",
  "tasks.flow.note":
    "認証エラー（401/403）は自動リトライしません。ネットワークのタイムアウトは指数バックオフでリトライします。プログラム終了時に未完了のタスクは SQLite に残り、再起動時に自動で再開します。設定で自動文字起こし／自動整理をそれぞれオフにできるため、取り込みのみ・文字起こしのみ・整理のみの使い方も可能です。ライブラリ画面とキュープールから手動で実行・再試行もできます。",
};
