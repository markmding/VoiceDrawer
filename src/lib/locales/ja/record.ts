// 録音ページ（RecordPage.svelte）のUI文言 —— 日本語
//
// 注記：
// - `WAV` / `16bit` / `Hz` / `ASR` / `LLM` などの技術識別子は各言語でそのまま保持し、
//   翻訳の必要はありません。
// - `record.formatValue` / `record.sampleRateValue` には `{rate}` の補間値があり、
//   数値は実行時に埋め込まれます。
export const record: Record<string, string> = {
  // ── 録音モードの切り替え ──
  "record.modeClick": "タップで開始／停止",
  "record.modePress": "長押しで録音",

  // ── 状態表示 ──
  "record.statusRecording": "録音中",
  "record.statusListening": "キーワード待機中",
  "record.statusIdle": "アイドル",

  // ── キーワード検出の通知 ──
  "record.keywordHit": "キーワード「{keyword}」に反応しました",

  // ── コマンドが反映されなかったときの通知 ──
  // バックエンドは言語中立な理由コードだけを送る。文言はここで決める。
  "record.kwsNotApplied": "コマンドが反映されませんでした：{reason}",
  "record.silenceMarked": "{n} 秒の無音マーカーを挿入しました",
  "record.silenceNeedsRecording": "無音マーカーは録音中のみ使用できます",
  "record.silenceDetected": "{n} 秒間音声を検出していません。入力デバイスを確認してください",
  "record.maxDurationReached": "最大録音時間（{n} 秒）に達したため、自動停止しました",
  "record.kwsReasonNotRecording": "現在録音中ではないため実行できません",
  "record.kwsReasonAlreadyRecording": "すでに録音しています",
  "record.kwsReasonAlreadyPaused": "録音はすでに一時停止しています",
  "record.kwsReasonNotPaused": "録音は一時停止していません",
  "record.kwsReasonStartFailed": "録音を開始できませんでした。マイクを確認してください",
  "record.kwsReasonStopFailed": "録音を終了できませんでした。このページのエラー表示を確認してください",
  "record.kwsReasonUnknown": "不明な理由",

  // ── キーワード唤醒（KWS）の状態 ──
  "record.kwsState": "状態：{state}",
  "record.kwsStateWaiting": "ウェイクワード待ち",
  "record.kwsStateCommandWindow": "コマンドウィンドウ",
  "record.kwsStateCooldown": "クールダウン中",
  "record.kwsWakeWords": "ウェイクワード：{words}",
  "record.listSeparator": "、",

  // ── レベルメーター ──
  "record.levelLabel": "レベル",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "待機中は前回のセルフテストのピーク値を表示します。録音中のみリアルタイムです",
  "record.levelNoProbeHint": "セルフテスト未実施のためレベルデータがありません。「セルフテスト」を実行するとピーク値が表示されます",

  // ── 操作ボタン ──
  "record.holdToRecord": "長押しで録音",
  "record.releaseToStop": "離して終了",
  "record.startRecording": "録音開始",
  "record.stopRecording": "録音停止",
  "record.startKeywordListening": "キーワード監視を開始",
  "record.stopKeywordListening": "キーワード監視を停止",

  // ── サイドバー：入力デバイス ──
  "record.inputDeviceTitle": "入力デバイス",
  "record.systemDefaultDevice": "システム標準",
  "record.defaultDeviceSuffix": "（既定）",

  // ── サイドバー：キャプチャ設定 ──
  "record.activeDevice": "使用中のデバイス",
  "record.diagnosticsTitle": "マイクの自己診断",
  "record.captureParamsTitle": "キャプチャパラメータ",
  "record.channels": "チャンネル数",
  "record.nativeSampleRate": "デバイスのネイティブサンプリングレート",
  "record.targetSampleRate": "目標サンプリングレート",
  "record.format": "フォーマット",
  "record.formatValue": "16bit · モノラル · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── サイドバー：録音ライブラリの説明 ──
  "record.libraryTitle": "録音ライブラリ",
  "record.hintSavedAs": "録音終了後に",
  "record.timestampPlaceholder": "タイムスタンプ",
  "record.hintQueued":
    "として自動保存され、録音ライブラリに登録されます。文字起こしは「録音ライブラリ → 処理」から。「設定 → 処理フロー」で自動文字起こしも有効にできます。",

  // ── サイドバー：デバイスの再取得とフォールバック ──
  "record.refreshDevices": "更新",
  "record.refreshDevicesTitle": "入力デバイスを再取得",
  "record.deviceRefreshFailed": "デバイス一覧の取得に失敗しました：{error}",
  "record.noDevices": "入力デバイスが見つかりません",
  "record.deviceListHint":
    "一覧はシステムから取得しています。マイクが表示されない場合は、システムのサウンド設定で有効になっているか確認してから「更新」を押してください。",
  "record.deviceUnavailable": "（利用不可）",
  "record.deviceFallback":
    "「{requested}」が使用できないため、システム標準の「{actual}」に切り替えました。",

  // ── キャプチャ自己診断 ──
  "record.selfTest": "診断",
  "record.selfTesting": "診断中…マイクに向かって話してください",
  "record.selfTestOk": "キャプチャ可能：{device}（{rate} Hz · {channels} ch）",
  "record.selfTestPeak": "ピークレベル {peak}",
  "record.selfTestNoSignal":
    "デバイスは開けますが、音声信号が検出されませんでした（ピーク {peak}）。マイクが抜かれている、ハードウェアでミュートされている、または他のアプリが使用中の可能性があります。",
  "record.selfTestFailed": "診断に失敗しました",
  "record.openMicSettings": "マイクのアクセス許可設定を開く",

  // ── キャプチャエラー：分類ごとの対処法 ──
  "record.captureErrorAccessDenied":
    "システムがマイクへのアクセスを拒否しました。「マイクのアクセス許可設定を開く」から本アプリに許可を与えて、もう一度お試しください。",
  "record.captureErrorDeviceBusy":
    "マイクが他のアプリで使用中です。録音中・通話中のアプリを閉じてから、もう一度お試しください。",
  "record.captureErrorDeviceMissing":
    "使用できるマイクがありません。デバイスが接続され、システムのサウンド設定で有効になっているか確認してから「更新」を押してください。",
  "record.captureErrorConfigUnsupported":
    "このデバイスの音声フォーマットはキャプチャに使えません。別の入力デバイスを選ぶか、接続し直してからお試しください。",
  "record.captureErrorStreamError":
    "音声ストリームが中断しました。デバイスが抜かれたか、権限が取り消された可能性があります。",
  "record.captureErrorWriteError":
    "録音ファイルの書き込みに失敗しました。ディスク容量不足、書き込み権限なし、または書き込みキューがあふれた可能性があります。録音を停止してディスクを確認してから再試行してください。",
  "record.captureErrorSilentInput":
    "デバイスは開けますが、音声信号がまったく届きません。マイクが抜かれている、ハードウェアでミュートされている、または他のアプリが使用中の可能性があります。接続とミュートを確認してから再試行してください。",
  "record.captureErrorOther": "マイクのキャプチャに失敗しました。",
  "record.captureErrorDetail": "詳細：{message}",
};
