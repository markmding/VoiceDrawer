// 設定ページ（SettingsPage.svelte）のUI文言 —— 日本語
//
// 説明：
// - 技術用語（`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` / `RMS` /
//   `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM` 等）は各言語で
//   そのまま保持し、翻訳する必要はありません。
// - `settings.savedWithWarnings` は `{n}` の差し替え Placeholder を含みます。
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine` は
//   `<strong>` のインラインタグを含むため、コンポーネントは `{@html}` で描画します。
//   この 2 つのタグは訳文でもそのまま保持してください。
export const settings: Record<string, string> = {
  // ── 読み込みとメッセージ ──
  "settings.loading": "読み込み中…",
  "settings.configSaved": "設定を保存しました",
  "settings.unsavedLeave": "未保存の設定があります。移動すると破棄されます。移動しますか？",
  "settings.savedWithWarnings": "保存しました（{n} 件の注意）",
  "settings.savedWarningsTitle": "注意の詳細を表示",
  "settings.confirmDeleteKey":
    "この API Key をシステムキーチェーンから削除しますか？関連するタスクはすぐに認証エラーになり、元に戻せません。",
  "settings.keyStored": "キーをシステムキーチェーンに書き込みました",
  "settings.keyDeleted": "キーを削除しました",
  "settings.defaultWakeWord": "新しいウェイクワード",
  "settings.wakeWordItem": "ウェイクワード {n}",
  "settings.thresholdItem": "感度 {n}",

  // ── スイッチ／パラメータの分類表示 ──
  // スイッチは変更がすぐ反映・保存されます。パラメータは下部の「保存」待ちです。
  "settings.tagInstant": "即時反映",
  "settings.tagPending": "未保存",
  "settings.applied": "反映しました",
  "settings.pendingHint": "未保存のパラメータがあります。「保存設定」で書き込みます。",
  "settings.noPendingHint": "すべてのパラメータは保存済みです。スイッチの変更は即座に反映されます。",

  // ── 処理フロー（一番探されやすいスイッチなので先頭に置く）──
  "settings.flow": "処理フロー",
  "settings.autoAsr": "自動文字起こし（取り込み後すぐキューへ）",
  "settings.autoLlm": "自動整理（文字起こし後すぐキューへ）",
  "settings.chineseSimplified": "中国語を简体字に統一",
  "settings.simplifyAll": "既存の文稿",
  "settings.simplifyAllAction": "簡体字に変換",
  "settings.simplifyAllRunning": "変換中…",
  "settings.simplifyAllConfirm": "既存の文字起こし稿と抽出稿を簡体字に変換しますか？ご自身で編集した稿は変更しません。",
  "settings.simplifyAllDone": "{n} 件の文稿を変換しました",
  "settings.hintSimplifyAll": "文字起こし稿と抽出稿のみ",
  "settings.hintFlow":
    "どちらの自動処理も既定ではオフです。録音とスキャンしたファイルは登録だけ行われます。「録音ライブラリ → 処理」で不足している工程をまとめて補えます —— 未処理の録音は文字起こしへ、文字起こし済みで抽出稿がないものは整理へ入れられます。「自動文字起こし」をオンにすると取り込み直後にキューへ入り、「自動整理」は文字起こし後に続けて整理するかを決めます。",

  // ── 一般 ──
  "settings.general": "一般",
  "settings.uiLanguage": "表示言語",
  "settings.languageSystem": "システムに従う",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "テーマ",
  "settings.themeSystem": "システムに合わせる",
  "settings.themeLight": "ライト",
  "settings.themeDark": "ダーク",
  "settings.recursiveScan": "サブディレクトリも再帰的にスキャン",

  // ── 録音 ──
  "settings.recording": "録音",
  "settings.maxDurationSecs": "1 回の最大長（秒）",
  "settings.silenceThreshold": "無音判定のしきい値（RMS）",
  "settings.silenceWarnSecs": "無音警告の遅延（秒）",

  // ── アーカイブ ──
  "settings.archive": "アーカイブ",
  "settings.archiveStrategy": "アーカイブ方法",
  "settings.archiveNone": "自動アーカイブしない",
  "settings.archiveCopy": "コピーのみ",
  "settings.archiveMove": "元ファイルを移動（外部取り込みはコピー）",
  "settings.archiveDir": "アーカイブ先",
  "settings.openArchiveDir": "アーカイブ先を開く",
  "settings.hintArchive":
    "整理に成功した後に実行します。コピーはデータフォルダーの assets/archive に複製を残します。移動はアプリ内で録音したファイルだけが対象で、外部から取り込んだファイルは元のフォルダーから移動しません。アーカイブに失敗しても議事録には影響せず、録音ライブラリの展開行から再試行できます。",

  // ── ウェイクワード ──
  "settings.wakeWord": "音声起動",
  "settings.enable": "有効",
  "settings.sensitivity": "感度",
  // マイクチェック：音声起動を有効にする前に必ず一度テストする
  "settings.kwsMicCheck": "マイクチェック",
  "settings.kwsMicCheckAction": "マイクをテスト",
  "settings.kwsMicChecking": "テスト中…",
  "settings.kwsMicOk": "マイクは使用可能です",
  "settings.kwsMicFail": "マイクを使用できません",
  "settings.kwsNeedMic":
    "音声起動を有効にする前にマイクのチェックに合格する必要があります。音声起動はマイクで音を拾うため、端末が使えないとコマンドが届きません。",
  "settings.commandWindowMs": "コマンド受付ウィンドウ（ミリ秒）",
  "settings.hintCommandWindow": "起動後、この時間内に「開始／終了」を受け付けます",
  "settings.cooldownMs": "クールダウン時間（ミリ秒）",
  "settings.playSound": "効果音を鳴らす",
  "settings.showPopup": "ウェイクワード検出時にメインウィンドウを表示",
  "settings.addWakeWord": "ウェイクワードを追加",
  "settings.noteWakeWordUsage":
    "ウェイクワードは会議で頻出する語を避けてください。「開始」「終了」は会議での出現が非常に多いためウェイクワードには適さず、ここでは<strong>コマンドワード</strong>としてのみ使用します。先に呼びかけてからコマンドを発令します。",
  "settings.noteWakeWordEngine":
    "ウェイクワードは会議で頻出する語を避けてください。「開始」「終了」は会議での出現が非常に多いため、ここでは<strong>コマンドワード</strong>としてのみ使用します —— まずウェイクワードを話してから、コマンド受付ウィンドウ内でコマンドを話します。",

  // ── 遠端 ASR / LLM / ベクトルDB：共通フィールド ──
  "settings.baseUrl": "Base URL",
  "settings.model": "モデル",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "設定済み（入力すると置き換わります）",
  "settings.keyPlaceholderUnset": "未設定",

  // ── 遠端 ASR ──
  "settings.remoteAsr": "ASR モデル",
  "settings.timeoutSecs": "タイムアウト（秒）",

  // ── LLM ──
  "settings.temperature": "温度",
  "settings.maxOutputTokens": "最大出力 token",
  "settings.mapThresholdTokens": "階層化のしきい値（token）",
  "settings.hintMapReduce": "この値を超えると Map-Reduce を使います",

  // ── タスク ──
  "settings.tasks": "タスク",
  "settings.concurrency": "同時実行数の上限",
  "settings.hintConcurrency": "変更はアプリの再起動後に有効になります",
  "settings.maxRetry": "最大リトライ回数",
  "settings.chunkMaxMib": "チャンク上限（MiB）",
  "settings.hintChunkMaxMib": "遠端の上限は 25MiB なので余裕をみてください",
  "settings.chunkOverlapSecs": "チャンクの重なり（秒）",
  "settings.taskTimeoutSecs": "タスクのタイムアウト（秒）",
  "settings.hintTaskTimeout": "1 回のタスク実行の上限時間。超えると中止し失敗として扱い、詰まりで並列枠が埋まるのを防ぎます。",

  // ── ウィンドウとトレイ ──
  "settings.windowAndTray": "ウィンドウとトレイ",
  "settings.trayEnabled": "システムトレイを有効にする",
  "settings.trayOn": "トレイ有効",
  "settings.trayOff": "トレイ無効",
  "settings.hintTray": "オフの場合、トレイアイコンは登録されず、ウィンドウを閉じたり最小化したりしてもトレイに隠れません。",
  "settings.closeToTray": "閉じるときトレイへ",
  "settings.hintKeepRunning": "閉じるときトレイへ移動してもアプリはバックグラウンドで動き続けます。音声起動とグローバルショートカットには常駐が必要です",
  "settings.minimizeToTray": "最小化でトレイに格納",
  "settings.hintMinimizeToTray": "最小化ボタンを押すとタスクバーではなくトレイに隠れます。先にシステムトレイを有効にしてください",
  "settings.autostart": "ログイン時にトレイへ起動",
  "settings.hintAutostart": "Windows にサインインするとバックグラウンドで起動します。先にシステムトレイを有効にしてください。トレイのマスタースイッチをオフにするとこの項目もオフになります",

  // ── グローバルショートカット ──
  "settings.shortcuts": "グローバルショートカット",
  "settings.shortcutsEnabled": "グローバルショートカットを有効にする",
  "settings.shortcutsHint": "ウィンドウが非アクティブでも有効。例：CommandOrControl+Shift+R",
  "settings.shortcutRecord": "録音の開始 / 停止",
  "settings.shortcutKws": "音声起動の切り替え",
  "settings.shortcutSilence": "無音マーカーを挿入",
  "settings.shortcutPlaceholder": "空欄なら未割り当て",
  "settings.shortcutsFailed": "次のショートカットを登録できませんでした：",
  "settings.shortcutDuplicate": "別のショートカットと重複しています",
  "settings.shortcutRejected": "システムに拒否されました：{reason}",

  // ── 音声起動エンジン ──
  "settings.wakeEngine": "音声起動エンジン",
  "settings.kwsModelMissingTitle": "KWS モデルのディレクトリが見つかりません：",
  "settings.kwsModelMissingHint":
    "sherpa-onnx の中国語 KWS モデル（encoder/decoder/joiner/tokens）をこのディレクトリに配置してください。",

  // ── 話者分離 ──
  "settings.diarization": "話者分離",
  "settings.diarizationModelMissingTitle": "分離モデルが見つかりません：",
  "settings.diarizationModelMissingHint":
    "pyannote のセグメーションモデルと 3D-Speaker の埋め込みモデル（いずれも .onnx）が必要です。",
  "settings.noteDiarization":
    "分離結果は時間的な重なり度で文稿の段落に注釈されます（重なりが 30% 未満の場合は注釈しないので、回り込みによる誤判定を避けられます）。録音ライブラリページで録音ごとに実行できます。",

  // ── ベクトルナレッジベース ──
  "settings.vectorKb": "埋め込みモデル",
  "settings.vectorDimension": "ベクトル次元",
  "settings.hintRebuildIndex": "モデルを変更したらインデックスの再構築が必要です",
  "settings.topK": "取得件数",
  "settings.kbProvider": "ベクトルの取得元",
  "settings.kbProviderRemote": "リモート API",
  "settings.kbProviderLocal": "ローカルプラグイン",
  "settings.kbLocalPlugin": "ローカル埋め込みモデル",
  "settings.kbLocalPluginAuto": "自動（最初に使えるプラグイン）",
  "settings.kbLocalNoPlugin":
    "使えるローカル埋め込みプラグインがありません。「プラグイン」ページの手順で llama-embedding と GGUF モデルを導入してください。",
  "settings.hintKbLocal":
    "完全オフライン：llama.cpp を子プロセスで呼び出し、ローカルの GGUF モデルを読み込みます。ローカルとリモートのベクトルは互換性がないため、切り替えたらインデックスの再構築が必要です。",
  "settings.hintKbRemote":
    "OpenAI 互換の /v1/embeddings を呼び出します。リモートとローカルのベクトルは互換性がないため、切り替えたらインデックスの再構築が必要です。",

  // ── 文字起こしエンジン（ベクトル KB と同じ provider 選択）──
  "settings.asrProvider": "文字起こしエンジン",
  "settings.asrProviderRemote": "リモート API",
  "settings.asrProviderLocal": "ローカルプラグイン ASR",
  "settings.asrLocalPlugin": "ローカル ASR プラグイン",
  "settings.asrLocalPluginAuto": "自動（最初に使えるプラグイン）",
  "settings.asrLocalNoPlugin":
    "使えるローカル ASR プラグインがありません。「プラグイン」ページの手順で whisper-local とモデルファイルを導入してください。",
  "settings.hintAsrLocal":
    "完全オフライン：ローカルの whisper-cli プラグインを音声に呼び出します。ローカルを選択するとリモート API は文字起こしに参加しません。",
  "settings.hintAsrRemote":
    "OpenAI 互換の /v1/audio/transcriptions を呼び出します。リモート失敗時にローカルへ自動フォールバックはしないため、必要な場合は手動でローカルに戻してください。",

  // ── モデル設定ページ ──
  "models.lead":
    "ここにはクラウドモデルと API 認証情報だけを置きます。編集後は下部の保存を押してください。API Key はシステムのキーチェーンにのみ書き込まれ、設定ファイルには保存されません。",

  // ── エクスポート ──
  "settings.export": "エクスポート",
  "settings.pandocPath": "pandoc のパス",
  "settings.exportDefaultDir": "デフォルトのエクスポート先フォルダ",
  "settings.exportDefaultDirPlaceholder": "空欄 = データディレクトリ内の exports",
  "settings.exportDefaultDirChoose": "フォルダを選択…",
  "settings.exportDefaultDirClear": "デフォルトに戻す",
  "settings.placeholderPandocPath": "PATH で見つからない場合にこのパスを使用します",
  "settings.pdfEngine": "PDF エンジン",
  "settings.pdfEngineAuto": "自動（typst を優先）",
  "settings.pdfEngineFromPlugin": "プラグイン：{name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "PDF エンジンが見つからないため PDF は書き出せません",
  "settings.defaultExporter": "既定のエクスポートプラグイン",
  "settings.defaultExporterNone": "プラグインなし（pandoc 既定スタイル）",
  "settings.exporterBundled": "同梱",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc が見つかりません。書き出せるのは Markdown のみです。",

  // ── 状態バッジ ──
  "settings.enabled": "オン",
  "settings.disabled": "オフ",
  "settings.modelReady": "モデルあり",
  "settings.modelMissing": "モデルなし",

  // ── 操作ボタン ──
  "settings.save": "保存",
  "settings.delete": "削除",
  "settings.saveConfig": "設定を保存",

  // ── 補足 ──
  "settings.noteKeychain":
    "キーはシステムキーチェーン（Windows Credential Manager / macOS Keychain / Linux Secret Service）に書き込まれ、設定ファイルにもデータベースにも平文では残りません。",

  // ---- 環境診断（0.9.0 でプラグインページから設定ページ下部へ移動、0.12.0 で ffmpeg を追加） ----
  "settings.environmentTitle": "環境診断",
  "settings.environmentRecheck": "再検出",

  // ---- 清理存储空间（临时 / 缓存产物）----
  "settings.storageCleanup": "ストレージを整理",
  "settings.storageBusyLabel": "整理中…",
  "settings.storageBusy": "{n} 件のタスクが実行中です。終了してから実行してください。",
  "settings.storageNothing": "整理できる一時ファイルはありません。",
  "settings.storageConfirm": "約 {size} の一時ファイルを削除します（録音と文稿には影響しません）。続行しますか？",
  "settings.storageDone": "整理しました。{size} を解放しました。",
  "settings.storageDonePartial": "{size} を解放しました。{n} 件は削除できませんでした。",
  "settings.storageCat.serverLogs": "ローカル埋め込みサーバーのログ",
  "settings.storageCat.asrProbe": "書き起こしテスト音声",
  "settings.storageCat.exportTmp": "エクスポート用一時フォルダー",
  "settings.storageCat.asrStage": "書き起こし中継フォルダー",
  "settings.storageCat.chunks": "書き起こし分割の残骸",
  "settings.environmentPdfEngine": "PDF エンジン",
  "settings.environmentCjkFont": "中国語フォント",
  "settings.environmentMic": "マイク",
  "settings.environmentMicUnavailable": "キャプチャ不可",
  "settings.micNoSignal": "開けますが、音声信号がありません",
  "settings.environmentMicOpenSettings": "マイクのアクセス許可設定を開く",
  "settings.environmentNotInstalled": "未インストール",
  "settings.environmentNotDetected": "検出できません",
  "settings.environmentFfmpegOptional": "（任意。音声のデコードは内蔵デコーダーが行うため、なくても動作に影響しません）",
  "settings.environmentFfmpegBroken": "ファイルはありますが実行できません",
  "settings.environmentPdfEngineRecommended": "（typst を推奨）",
  "settings.environmentListSeparator": "、",
  "settings.environmentNote": "pandoc は GPL v2+ ライセンスであり、インストールパッケージに同梱するとソース提供の義務が生じます。そのためユーザーが自分でインストールし、メインプログラムは検出と呼び出しのみを行います。中国語フォントがない場合、PDF 内の中国語は文字化けではなく**丸ごと消えます**。そのためエクスポート前に必ず検査します。",
  "settings.pandocSourcePath": "（PATH から）",
  "settings.pandocSourceConfigured": "（カスタムパスから）",
  "settings.pandocSourcePlugin": "（プラグイン内蔵）",

  // ---- 模型设置页：连通性自检与停用语义 ----
  "models.testAction": "接続テスト",
  "models.testing": "テスト中…",
  "models.testOk": "接続 OK",
  "models.testFail": "接続失敗",
  "models.asrDisabledHint": "無効にすると文字起こしは利用できません（ローカル・リモートのどちらも実行されません）。",
  "models.llmDisabledHint": "無効にすると自動整理はスキップされキューに入りません。「整理」を手動で押したときにモデル設定で無効になっている旨が表示されます。",
  "models.kbDisabledHint": "無効にするとナレッジベースへの質問は使えなくなります。既存のインデックスは保持されます。",
  "settings.recycleRetention": "ごみ箱の保持期間",
  "settings.hintRecycleRetention": "削除した録音/文稿/議事録はまずアプリのごみ箱へ入ります。期限切れまたは手動清空で OS のごみ箱へ移動し、永久削除はしません。",
  "settings.recycleDays7": "7 日（1 週間）",
  "settings.recycleDays30": "30 日（1 か月）",
  "settings.recycleDays90": "90 日（四半期）",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "表示言語は要約・推敲・Q&A の出力言語にも使われます。ローカルの SenseVoice は中国語・英語・日本語・韓国語・広東語のみ対応し、その他の言語は自動検出になります。ローカルの埋め込みモデルは中国語向けのため、他言語のナレッジベース検索は精度が限られる場合があります。",
};
