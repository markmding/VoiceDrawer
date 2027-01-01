// 知识库问答页（KnowledgePage.svelte）的界面文案 —— 简体中文
//
// 说明：
// - `Rust` / `CJK` / `unigram` / `bigram` / `SQLite FTS5` / `sqlite-vec` / `LLM` /
//   `ASR` / `embedding` 等技术标识在各语言中保持原样，译员只需原样保留，不必翻译。
// - `knowledge.note.*` 的译文里带 `<strong>` 标签，用来还原原文的加粗强调；
//   渲染时按 HTML 插入。**翻译时请保持标签成对、位置对应**，其余文字照译。
// - 带 `{n}` 的 key 由运行时填入数值，译员保留占位符即可。
export const knowledge: Record<string, string> = {
  // ── 页头与状态标签 ──
  "knowledge.title": "知识库",
  "knowledge.indexedChunks": "已索引 {n} 块",

  // ── 已索引文档列表 ──
  "knowledge.index.title": "最近索引文档",
  "knowledge.index.count": "{n} 篇",
  "knowledge.index.empty": "还没有已索引的文档。",
  "knowledge.index.loading": "加载中…",
  "knowledge.index.chunks": "{n} 块",
  "knowledge.index.raw": "原文",
  "knowledge.index.final": "定稿",
  "knowledge.index.indexedAt": "索引于 {time}",
  "knowledge.index.excerptNote": "摘要取首个片段开头 120 字，不是 LLM 生成的概述。",
  "knowledge.index.noChunks":
    "该文稿暂无索引片段（embedding 维度变更时会被清空，需重建索引）。",
  "knowledge.notIndexed": "尚未建索引",
  "knowledge.dimension": "{n} 维",
  "knowledge.disabledChip": "已停用",
  "knowledge.staleChip": "需重建",
  "knowledge.providerRemote": "远端 API",
  "knowledge.providerLocal": "本地插件 {id}",

  // ── 索引重建 ──
  "knowledge.rebuildIndex": "重建索引",
  "knowledge.rebuilding": "重建中…",
  "knowledge.rebuildCompleted": "索引重建完成，共写入 {n} 个文本块",

  // ── 检索输入 ──
  "knowledge.searchPlaceholder": "用自然语言描述你要找的内容，如「上个季度关于定价的讨论」",

  // ── 操作按钮 ──
  "knowledge.ask": "问答",
  "knowledge.thinking": "思考中…",
  "knowledge.keywordSearch": "关键词检索",
  "knowledge.clear": "清空关键词",
  "knowledge.collapse": "收起",
  "knowledge.expand": "展开",
  "knowledge.updatedAt": "更新于 {time}",
  "knowledge.searchHistory": "搜索历史",
  "knowledge.clearHistory": "清空历史",
  "knowledge.removeHistory": "删除这条历史",
  "knowledge.openDoc": "打开文稿",

  // ── 提示 ──
  "knowledge.vectorIndexMissing":
    "向量索引尚未建立，当前只能做关键词检索。点击「重建索引」把已整理的文稿向量化（需在设置中配置 embedding 服务与密钥）。",
  "knowledge.disabledHint":
    "向量知识库已在「模型设置」中停用，当前只能做关键词检索。",
  "knowledge.staleHint":
    "索引由另一个 embedding 模型建立，与当前设置不一致。请重建索引后再提问，否则会检索到不同向量空间的内容。",

  // ── 结果区 ──
  "knowledge.answerLabel": "回答",
  "knowledge.sourcesLabel": "来源",
  "knowledge.keywordHits": "关键词命中（{n}）",
  "knowledge.noHits": "没有找到匹配的内容，试试更短的关键词或换个说法。",
  "knowledge.answerEmpty":
    "没有找到与这个问题匹配的资料。可以试试更短的关键词、换一种说法，或先导入相关文稿并重建索引。",
  "knowledge.answerWeakBadge": "弱相关线索",
  "knowledge.answerUnavailable":
    "模型这次没有生成回答。可以换个问法重试，或在上方查看原始关键词命中。",
  "knowledge.sourceKeyword": "关键词",

  // ── 检索说明 ──
  "knowledge.notesTitle": "检索说明",
  "knowledge.note.keywordSearch":
    "<strong>关键词检索</strong>：纯 Rust CJK unigram+bigram 切分，「会议」这类 2 字词也能命中（SQLite FTS5 内置分词器做不到这点）。",
  "knowledge.note.semanticAsk":
    "<strong>语义问答</strong>：文稿切块 → 向量化（sqlite-vec）→ 相似度检索 → 拼上下文 → LLM 生成<strong>带来源引用</strong>的答案。",
  "knowledge.note.embeddingModelSwitch":
    "切换 embedding 模型会导致向量维度变化，程序会<strong>拒绝查询并提示重建索引</strong>，避免返回错误结果。",
  "knowledge.note.searchScope":
    "重建索引会把原始转写与当前定稿（编辑稿优先，其次提炼稿）分别收录进向量库；关键词检索按提炼稿 → 编辑稿 → ASR 原文的优先级取正文。",
};
