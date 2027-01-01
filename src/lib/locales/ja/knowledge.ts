// 知識ベース問答ページのUI文言 —— 日本語
export const knowledge: Record<string, string> = {
  // ── 見出しと状態 ──
  "knowledge.title": "ナレッジベース",
  "knowledge.indexedChunks": "{n} チャンクを索引済み",

  // ── 索引済みの文稿一覧 ──
  "knowledge.index.title": "最近索引した文稿",
  "knowledge.index.count": "{n} 件",
  "knowledge.index.empty": "索引済みの文稿はまだありません。",
  "knowledge.index.loading": "読み込み中…",
  "knowledge.index.chunks": "{n} チャンク",
  "knowledge.index.raw": "原文",
  "knowledge.index.final": "確定稿",
  "knowledge.index.indexedAt": "{time} に索引",
  "knowledge.index.excerptNote":
    "概要は最初のチャンクの先頭 120 文字で、LLM が生成した要約ではありません。",
  "knowledge.index.noChunks":
    "この文稿には索引チャンクがありません（embedding の次元が変わると消去されるため、索引を再構築してください）。",
  "knowledge.notIndexed": "未インデックス",
  "knowledge.dimension": "{n} 次元",
  "knowledge.disabledChip": "無効",
  "knowledge.staleChip": "再構築が必要",
  "knowledge.providerRemote": "リモート API",
  "knowledge.providerLocal": "ローカルプラグイン {id}",
  "knowledge.rebuildIndex": "インデックスを再構築",
  "knowledge.rebuilding": "再構築中…",
  "knowledge.rebuildCompleted": "インデックスの再構築が完了しました。{n} 個のテキストブロックを書き込みました",

  // ── 検索と質問 ──
  "knowledge.searchPlaceholder":
    "探したい内容を自然言語で説明してください（例：「前四半期の価格設定に関する議論」）",
  "knowledge.ask": "質問する",
  "knowledge.thinking": "考え中…",
  "knowledge.keywordSearch": "キーワード検索",
  "knowledge.clear": "キーワードをクリア",
  "knowledge.collapse": "折りたたむ",
  "knowledge.expand": "展開",
  "knowledge.updatedAt": "更新日時 {time}",
  "knowledge.searchHistory": "検索履歴",
  "knowledge.clearHistory": "履歴を消去",
  "knowledge.removeHistory": "この履歴を削除",
  "knowledge.openDoc": "文稿を開く",

  // ── 通知 ──
  "knowledge.vectorIndexMissing":
    "ベクトルインデックスがまだないため、キーワード検索のみ利用できます。「インデックスを再構築」をクリックして整理済みの文稿をベクトル化してください（設定で embedding サービスとキーを設定する必要があります）。",
  "knowledge.disabledHint":
    "ベクトルナレッジベースは「モデル設定」で無効になっているため、キーワード検索のみ利用できます。",
  "knowledge.staleHint":
    "インデックスは別の embedding モデルで構築されており、現在の設定と一致しません。質問する前にインデックスを再構築してください。異なるベクトル空間を検索することになります。",

  // ── 回答パネル ──
  "knowledge.answerLabel": "回答",
  "knowledge.sourcesLabel": "出典",
  "knowledge.keywordHits": "キーワード一致（{n}）",
  "knowledge.noHits": "一致する内容が見つかりませんでした。短いキーワードか別の表現を試してください。",
  "knowledge.answerEmpty":
    "この質問に一致する資料が見つかりませんでした。短いキーワードや別の表現を試すか、関連する文字起こしを取り込んで索引を再構築してください。",
  "knowledge.answerWeakBadge": "弱い手がかり",
  "knowledge.answerUnavailable":
    "今回はモデルが回答を生成しませんでした。言い方を変えて再試行するか、上のキーワード一致を確認してください。",
  "knowledge.sourceKeyword": "キーワード",

  // ── 検索のしくみ ──
  "knowledge.notesTitle": "検索について",
  "knowledge.note.keywordSearch":
    "<strong>キーワード検索</strong>：純 Rust の CJK unigram+bigram 分割により、「会議」のような 2 文字の語句も検索できます（SQLite FTS5 の組み込みトークナイザではできません）。",
  "knowledge.note.semanticAsk":
    "<strong>セマンティック問答</strong>：文稿をチャンク分割 → ベクトル化（sqlite-vec）→ 類似度検索 → コンテキスト組み立て → LLM が<strong>出典付きの回答</strong>を生成します。",
  "knowledge.note.embeddingModelSwitch":
    "embedding モデルを切り替えるとベクトル次元が変わるため、誤った結果を返さないよう、プログラムは<strong>検索を拒否してインデックスの再構築を促します</strong>。",
  "knowledge.note.searchScope":
    "索引を再構築すると、文字起こし原文と現在の最終稿（編集稿を優先し、なければ抽出稿）が別々にベクターストアへ登録されます。キーワード検索の本文は、抽出稿 → 編集稿 → ASR 原文の優先順で選ばれます。",
};
