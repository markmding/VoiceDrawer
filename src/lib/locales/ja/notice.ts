// バックエンド通知（UserNotice）の UI 文言 —— 日本語
//
// キーは `src/lib/warnings.svelte.ts` でバックエンドのコードに対応付けられます。
// 技術識別子（pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL など）は原文のまま残します。
export const notice: Record<string, string> = {
  // ── 設定の検証 ──
  "notice.config.concurrencyZero": "タスク同時実行数の上限が 0 のため、タスクを実行できません",
  "notice.config.chunkMaxZero": "分割上限が 0 のため、分割に失敗します",
  "notice.config.asrBaseUrlEmpty": "リモート ASR の Base URL が空です",
  "notice.config.llmBaseUrlEmpty": "LLM の Base URL が空です",
  "notice.config.kwsNoWakeWords": "キーワード待機は有効ですが、ウェイクワードが未設定です",
  "notice.config.kwsThresholdMismatch":
    "ウェイクワードの数と感度設定の数が一致しません。既定値で補完します",

  // ── 設定の読み書き ──
  "notice.config.readFailed": "設定ファイルを読み込めませんでした。既定値を使用します：{error}",
  "notice.config.parseFailed": "設定ファイルの形式が不正です。既定値を使用します：{error}",
  "notice.config.backedUp": "元のファイルは {path} にバックアップされました",
  "notice.config.backupFailed":
    "元のファイルのバックアップに失敗しました（{error}）。元のファイルはそのまま残っており、次回保存時に上書きされます",
  "notice.config.migrated":
    "設定をアップグレードしました：自動文字起こし / 自動要約は既定でオフです。一括処理は録音ライブラリの「処理」から実行してください。",

  // ── エクスポート環境 ──
  "notice.export.customPandocMissing":
    "カスタム pandoc パスが存在しません（{path}）。PATH 上の pandoc を使用します",
  "notice.export.pluginPandoc":
    "エクスポートプラグイン同梱の pandoc（システム外）を使用しています。互換性のためシステムへの pandoc インストールを推奨します。",
  "notice.export.pandocMissing":
    "pandoc が見つかりません。インストールすると docx / pdf / html エクスポートが有効になります（md エクスポートは影響を受けません）。",
  "notice.export.pandocOld":
    "pandoc {version} は古いため、3.0 以上へのアップグレードを推奨します（Typst エンジンと CJK フォントの案内には 3.x が必要です）",
  "notice.export.noPdfEngine":
    "使用可能な PDF エンジンが見つかりません（typst 推奨）。PDF エクスポートは利用できません",
  "notice.export.pdfEngineConflict":
    "PDF エンジン {engine} は複数のプラグイン（{plugins}）が宣言しているため競合しています。このエンジンはスキップされます。1 つだけを残してください。",
  "notice.export.pdfEngineRuntimeMissing":
    "PDF エンジン {engine} のプラグイン {plugin} は利用できません：実行ファイルがありません（{path}）",
  "notice.export.noCjkFont":
    "システムに CJK フォントが見つかりません。PDF 内の中国語が空白で表示される可能性があります（文字化けではありません）",

  // ── エクスポート結果 ──
  "notice.export.cjkFontMissing":
    "システムに CJK フォントが見つかりません：PDF 内の中国語が丸ごと消える可能性があります。Noto CJK フォントをインストールして再試行してください。",
  "notice.export.verifyFailed":
    "PDF 内の中国語を検証できませんでした（pdftotext がエラーを返しました）：{detail}",
  "notice.export.verifyNoPdftotext":
    "PDF 内の中国語を検証できませんでした：pdftotext（poppler）がインストールされていません。開いたときに中国語が欠けている場合は、CJK フォントをインストールして再エクスポートしてください。",
  "notice.export.verifyError": "PDF 内の中国語を検証できませんでした：{detail}",

  // ── コマンドエラー（error.*）──
  "error.library.pathMissing": "ディレクトリが存在しません：{path}",
  "error.library.pathInvalid": "ディレクトリパスを解決できません：{path}",
  "error.library.pathNotDir": "ディレクトリではありません：{path}",
  "error.library.pathOverlap":
    "このディレクトリは有効な録音ライブラリ「{name}」と重複しています（同一ディレクトリまたはそのサブディレクトリ）。同じファイルが二重に取り込まれ、二重に文字起こしされるため、先に片方を削除してください。",
  "error.library.notFound": "録音ライブラリが存在しません：{id}",
  "error.database.locked": "データベースが一時的に利用できません。しばらくしてから再試行してください",
  "error.database.queryFailed": "ローカルデータの読み込みに失敗しました。再試行してください：{detail}",
  "error.export.transcriptMissing": "原稿が存在しません。削除された可能性があります",
  "error.export.pluginMissing": "エクスポートプラグインが見つかりません：{id}",
  "error.export.pandocMissing":
    "pandoc が見つかりません。インストールして再試行してください（md エクスポートは影響を受けません）。",
  "error.task.notCancellable":
    "タスクが存在しないか既に終了しているため、キャンセルできません",
  "error.task.notSuspendable":
    "タスクが存在しないか既に実行中のため、一時停止できません",
  "error.task.notResumable":
    "タスクが存在しないか一時停止されていないため、再開できません",
  "error.task.notDeletable":
    "タスクが存在しないか、実行中です（先にキャンセルしてください）",
  "error.task.stillRunning":
    "タスクはまだ実行中です。終了してから再試行してください",
  "error.task.notRetryable": "タスクが存在しないか、まだ待機/実行中です",
  "error.recording.archiveDisabled":
    "アーカイブ方針が「自動アーカイブしない」になっています",
  "error.kb.disabled": "ナレッジベースはモデル設定で無効になっています",
  "error.llm.disabled": "LLM はモデル設定で無効になっています",
  "error.transcript.noText":
    "整理できるテキストがまだありません。先に文字起こしまたは編集をしてください",
  "error.transcript.notFound": "原稿が存在しません。削除された可能性があります",
  "error.transcript.noRecording":
    "この原稿には録音が関連付けられていないため、整理できません",
  "error.transcript.emptyTitle": "タイトルは空にできません",
  "error.secret.notFound": "キーが存在しません",
  "error.secret.unavailable": "システムキーチェーンが利用できません：{detail}",
  "error.secret.failed": "キーチェーン操作に失敗しました：{detail}",
  "error.diarization.modelMissing":
    "話者分離モデルのディレクトリが見つかりません。検索した場所：{paths}",
  "error.diarization.noTranscript":
    "この録音にはまだ原稿がないため、話者分離を実行できません",
  "error.diarization.decodeFailed":
    "この録音は話者分離に使用できません（先に音声を正規化してください）：{detail}",
  "error.recording.notFound": "録音が見つかりません：{uuid}",
  "error.docs.changedDuringProcess":
    "文書は整理中に変更されました。今回の結果は破棄されました。もう一度お試しください。",
  "error.llmTemplate.missingPlaceholder":
    "プロンプトテンプレートに {placeholder} プレースホルダーがありません。ユーザープロンプトに追加してから保存してください。",
  "notice.kb.syncFailed":
    "ナレッジベースのバックグラウンド同期に失敗しました。後で自動再試行するためキューに戻しました：{error}",
};
