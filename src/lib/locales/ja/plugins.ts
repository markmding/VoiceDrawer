// プラグインページのUI文言 —— 日本語
//
// 技術用語（`pandoc` / `whisper-cli` / `sqlite-vec` / `MANIFEST` 等）は
// 各言語でそのまま保持し、翻訳する必要はありません。
export const plugins: Record<string, string> = {
  // ── パネル見出し ──
  "plugins.localAsrTitle": "ローカル ASR プラグイン",
  "plugins.localEmbeddingTitle": "ローカル埋め込みプラグイン",
  "plugins.exporterTitle": "エクスポートプラグイン（pandoc）",

  // ── 操作 ──
  "plugins.refresh": "再読み込み",

  // ── ローカル ASR ──
  "plugins.localAsrEmpty": "ローカル ASR プラグインがまだインストールされていません。",
  // 直後にダウンロードリンクが続くため、全角コロンで区切り、末尾の空白は入れない。
  "plugins.localAsrStepDownloadPrefix": "ダウンロード元：",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "から、お使いのプラットフォーム用のアーカイブをダウンロードしてください（Windows x64 約 8MB、Linux x64 約 10MB）",
  "plugins.localAsrStepExtract": "{path} に展開してください（プログラムディレクトリまたはデータディレクトリ。両方を走査し、プログラムディレクトリが優先）",
  "plugins.localAsrStepModel":
    "モデル（{model} など、約 148MB）をダウンロードし、プラグインディレクトリ内の {modelsDir} に置いてください",
  "plugins.localAsrStepManifest":
    "同じディレクトリに {manifest} を置き、{exampleDir} を参考にするようにしてください",
  "plugins.localAsrNote":
    "メインプログラムは whisper のバイナリとモデルを同梱しません。モデルのサイズが大きく、whisper.cpp は MIT ライセンスですがビルド済みの配布物は自分で入手する必要があります。プラグインは独立プロセスとして呼び出すため、異常終了してもメインプログラムに影響しません。",

  // ── ローカル埋め込みプラグイン ──
  "plugins.localEmbeddingEmpty": "ローカル埋め込みプラグインがまだインストールされていません。",
  "plugins.localEmbeddingStepDownloadPrefix": "ダウンロード元：",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "から、お使いのプラットフォーム用のアーカイブをダウンロードしてください（Windows は DLL 同梱の win-x64 パッケージを選び、展開後は DLL を実行ファイルと同じ場所に置く必要があります）",
  "plugins.localEmbeddingStepExtract": "{path} に展開してください（プログラムディレクトリまたはデータディレクトリ。両方を走査し、プログラムディレクトリが優先）",
  "plugins.localEmbeddingStepModel":
    "GGUF モデルをプラグインディレクトリ内の {modelsDir} に置いてください",
  "plugins.localEmbeddingStepManifest":
    "同じディレクトリに {manifest} を置き、{exampleDir} を参考にするようにしてください",
  "plugins.localEmbeddingNote":
    "メインプログラムは llama.cpp と GGUF モデルを同梱しません（モデルは数百 MB になることがあります）。プラグインは独立プロセスとして呼び出すため、異常終了してもメインプログラムに影響しません。Windows ではプラグインのパスを英数字のみにしてください。llama.cpp は非 ASCII 文字を含むパスを開けないことがあります。",

  // ── エクスポート：pandoc が必須 ──
  "plugins.pandocMissingBadge": "未インストール",
  "plugins.envChecking": "エクスポート環境を確認しています…",
  "plugins.envProbeFailed": "環境チェックに失敗しました",
  "plugins.envRetry": "再チェック",
  "plugins.envProbeTimeout": "エクスポート環境の確認がタイムアウトしました。もう一度お試しください。",
  "plugins.pluginListTimeout": "プラグイン一覧の読み込みがタイムアウトしました。もう一度お試しください。",
  "plugins.pandocMissingHint":
    "エクスポートプラグインは pandoc の Lua スタイルフィルターです。pandoc がないとエクスポートできません。",
  "plugins.pandocInstallLink": "pandoc のインストール方法",
  "plugins.exporterEmpty": "利用できるエクスポートプラグインがまだありません。",
  "plugins.exporterStepPandocPrefix": "まず",
  "plugins.exporterStepPandocLink": "pandoc（≥ 3.0）",
  "plugins.exporterStepPandocSuffix":
    " をインストールしてください：Windows は winget install JohnMacFarlane.Pandoc または公式インストーラー、macOS は brew install pandoc、Linux は apt / dnf / pacman。",
  "plugins.exporterStepExtract":
    "エクスポートプラグインのディレクトリを {path} に置きます（プログラムディレクトリとデータディレクトリの両方を走査します）",
  "plugins.exporterStepReference":
    "ディレクトリには manifest.json と filter.lua が必要です。テンプレートは {exampleDir} を参照してください",
  "plugins.exporterStepPdf":
    "PDF 出力には pandoc の PDF エンジン（typst 推奨）とシステムの CJK フォントも必要です。フォントがないと PDF 内の中国語が丸ごと消えます",
  "plugins.exporterNote":
    "メインプログラムは pandoc を同梱しません。pandoc は GPL v2+ ライセンスで、同梱するとソース提供義務が生じるためです。プラグイン自体はスタイルフィルターにすぎません。pandoc を入れたら「更新」を押すだけで、再起動は不要です。",

  // ── テーブル列 ──
  "plugins.columnName": "名前",
  "plugins.columnSource": "提供元",
  "plugins.columnVersion": "バージョン",
  "plugins.columnType": "種類",
  "plugins.columnCapabilities": "機能",
  "plugins.columnModelId": "モデル識別子",
  "plugins.columnDimension": "次元",
  "plugins.columnSupportedFormats": "対応形式",
  "plugins.columnDescription": "説明",
  "plugins.columnStatus": "状態",
  "plugins.columnRuntime": "ランタイム",
  "plugins.columnLanguages": "言語グループ",

  // ── ローカル OCR プラグイン：一覧・空状態・画像 1 枚の試用 ──
  "plugins.localOcrTitle": "ローカル OCR プラグイン",
  "plugins.localOcrEmpty": "ローカル OCR プラグインはまだインストールされていません。",
  "plugins.localOcrStepExtract":
    "OCR プラグインパッケージを {path} に展開する（プログラムディレクトリまたはデータディレクトリのどちらでも可。両方スキャンし、プログラムディレクトリが優先）",
  "plugins.localOcrStepManifest":
    "プラグインディレクトリには {manifest}、言語設定、モデルが必要です。参考：{exampleDir}",
  "plugins.localOcrNote":
    "本体は OCR エンジンを同梱しません。PaddleOCR-json は独立した子プロセスで動作するため、クラッシュしても本体に影響しません。初版は Windows x64 のみ対応し、AVX クラスの CPU が必要です（古い Pentium / Celeron / Atom では動作保証外）。文書ライブラリの PDF スキャンには未接続で、試用結果はライブラリに書き込まれません。",
  "plugins.ocrTrialTitle": "試しに認識",
  "plugins.ocrTrialHint": "ローカル画像を 1 枚選んで試せます。結果はライブラリに書き込まれません。",
  "plugins.ocrPluginLabel": "プラグイン",
  "plugins.ocrLanguageLabel": "認識言語",
  "plugins.ocrPickImage": "画像を選択",
  "plugins.ocrNoImage": "画像が選択されていません",
  "plugins.ocrRecognize": "認識",
  "plugins.ocrRecognizing": "認識中…",
  "plugins.ocrSelectImageFirst": "先に画像を選択してください。",
  "plugins.ocrNoUsablePlugin":
    "利用可能な OCR プラグインがありません：実行ファイル、モデル設定、ランタイムを確認してください。",
  "plugins.ocrImageFilterName": "画像",
  "plugins.ocrResultTitle": "認識結果",
  "plugins.ocrEmptyResult": "文字は認識されませんでした。",
  "plugins.ocrElapsed": "所要時間 {ms} ms",
  "plugins.ocrLineMeta": "{index} 行目 · スコア {score}",
  "plugins.ocrLineBox": "座標 {box}",
  "plugins.ocrLanguageChinese": "簡体字中国語",
  "plugins.ocrLanguageChineseCht": "繁体字中国語",
  "plugins.ocrLanguageEnglish": "英語",
  "plugins.ocrLanguageJapanese": "日本語",
  "plugins.ocrLanguageKorean": "韓国語",
  "plugins.ocrLanguageCyrillic": "キリル言語",

  // ── PDF エンジンプラグイン（Pandoc の --pdf-engine ランタイム） ──
  "plugins.localPdfEngineTitle": "PDF エンジンプラグイン",
  "plugins.localPdfEngineEmpty": "PDF エンジンプラグインはまだインストールされていません。",
  "plugins.localPdfEngineStepExtract":
    "PDF エンジンプラグインパッケージを {path} に展開してください（プログラムディレクトリとデータディレクトリの両方をスキャンし、プログラムディレクトリが優先されます）",
  "plugins.localPdfEngineStepManifest":
    "プラグインディレクトリに {manifest} を置きます：type は pandoc-pdf-engine、pandoc_engine には正規のエンジンキー（最初は typst をサポート）、entry は実行ファイルを指します。参考：{exampleDir}",
  "plugins.localPdfEngineNote":
    "本プログラムは PDF エンジンを同梱しません：最初は Typst をサポートします（システムにインストールするか、ランタイム同梱の統合パッケージを使用してください）。プラグインは PATH 上の同名エンジンより優先されます。複数のプラグインが同じエンジンを宣言した場合は、スキャン順で選ばず競合として明示的に報告します。統合パッケージもシステムの CJK フォントを使用します。",

  // ── Plugin source ──
  "plugins.sourceBundled": "アプリ同梱",
  "plugins.sourceUser": "ユーザー",

  // ── ランタイムの提供元（プラグインパッケージとランタイムを分離） ──
  "plugins.runtimeSystem": "システム環境",
  "plugins.runtimeBundled": "統合パッケージ",
  "plugins.runtimeSystemHint":
    "システムにインストール済みのプログラム（PATH 上の whisper-cli / pandoc）を呼び出します。既定の最小パッケージ",
  "plugins.runtimeBundledHint":
    "ランタイムをプラグインパッケージに同梱します。システムへのインストールは不要です（プラスパッケージ）",

  // ── 状態 ──
  "plugins.statusReady": "利用可能",
  "plugins.statusExecutableMissing": "実行ファイルがありません",
  "plugins.statusModelMissing": "モデルがありません",
  "plugins.statusPandocMissing": "pandoc 不足",
  "plugins.columnPdfEngineKey": "エンジンキー",
  "plugins.columnEntry": "エントリ",

  // ── 環境診断 ──

};
