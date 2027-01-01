// Knowledge Q&A page (KnowledgePage.svelte) UI strings —— English
//
// Notes:
// - Technical identifiers such as `Rust` / `CJK` / `unigram` / `bigram` /
//   `SQLite FTS5` / `sqlite-vec` / `LLM` / `ASR` / `embedding` are kept verbatim
//   across all languages; there is nothing to translate.
// - `knowledge.note.*` values carry `<strong>` tags that reproduce the bold
//   emphasis of the source text; they are inserted as HTML. **Keep the tags
//   balanced and in the same position**, and translate the rest.
// - Keys carrying `{n}` get the number filled in at runtime; keep the placeholder.
export const knowledge: Record<string, string> = {
  // ── Page header and status labels ──
  "knowledge.title": "Knowledge Base",
  "knowledge.indexedChunks": "{n} chunks indexed",

  // ── Indexed documents list ──
  "knowledge.index.title": "Recently indexed documents",
  "knowledge.index.count": "{n} docs",
  "knowledge.index.empty": "No indexed documents yet.",
  "knowledge.index.loading": "Loading…",
  "knowledge.index.chunks": "{n} chunks",
  "knowledge.index.raw": "Raw",
  "knowledge.index.final": "Final",
  "knowledge.index.indexedAt": "Indexed {time}",
  "knowledge.index.excerptNote":
    "The excerpt is the first 120 characters of the first chunk — not an LLM-generated summary.",
  "knowledge.index.noChunks":
    "This document has no indexed chunks (they are cleared when the embedding dimension changes — rebuild the index).",
  "knowledge.notIndexed": "Not indexed yet",
  "knowledge.dimension": "{n}-dim",
  "knowledge.disabledChip": "Disabled",
  "knowledge.staleChip": "Rebuild needed",
  "knowledge.providerRemote": "Remote API",
  "knowledge.providerLocal": "Local plugin {id}",

  // ── Index rebuild ──
  "knowledge.rebuildIndex": "Rebuild index",
  "knowledge.rebuilding": "Rebuilding…",
  "knowledge.rebuildCompleted": "Index rebuilt, {n} chunks written",

  // ── Retrieval input ──
  "knowledge.searchPlaceholder":
    "Describe what you are looking for in natural language, e.g. \"last quarter's discussion about pricing\"",

  // ── Action buttons ──
  "knowledge.ask": "Ask",
  "knowledge.thinking": "Thinking…",
  "knowledge.keywordSearch": "Keyword search",
  "knowledge.clear": "Clear keyword",
  "knowledge.collapse": "Collapse",
  "knowledge.expand": "Expand",
  "knowledge.updatedAt": "Updated {time}",
  "knowledge.searchHistory": "Search history",
  "knowledge.clearHistory": "Clear history",
  "knowledge.removeHistory": "Remove this entry",
  "knowledge.openDoc": "Open document",

  // ── Hints ──
  "knowledge.vectorIndexMissing":
    "The vector index has not been built yet, so only keyword search is available. Click \"Rebuild index\" to vectorize the organized transcripts (requires an embedding service and key configured in Settings).",
  "knowledge.disabledHint":
    "The vector knowledge base is disabled in Models settings, so only keyword search is available.",
  "knowledge.staleHint":
    "The index was built by a different embedding model and does not match the current settings. Rebuild the index before asking, otherwise you will search a different vector space.",

  // ── Results ──
  "knowledge.answerLabel": "Answer",
  "knowledge.sourcesLabel": "Sources",
  "knowledge.keywordHits": "Keyword hits ({n})",
  "knowledge.noHits": "No matching content. Try a shorter keyword or a different phrase.",
  "knowledge.answerEmpty":
    "No knowledge-base material matched this question. Try a shorter keyword or a different phrasing, or import relevant transcripts and rebuild the index.",
  "knowledge.answerWeakBadge": "Weak clues",
  "knowledge.answerUnavailable":
    "The model did not produce an answer this time. Try rephrasing, or check the raw keyword hits above.",
  "knowledge.sourceKeyword": "keyword",

  // ── Retrieval notes ──
  "knowledge.notesTitle": "How retrieval works",
  "knowledge.note.keywordSearch":
    "<strong>Keyword search</strong>: pure Rust CJK unigram+bigram segmentation, so 2-character words like \"会议\" are matched too (the built-in SQLite FTS5 tokenizer cannot do this).",
  "knowledge.note.semanticAsk":
    "<strong>Semantic Q&amp;A</strong>: chunk the transcripts → vectorize (sqlite-vec) → similarity search → assemble the context → the LLM writes an answer <strong>with source citations</strong>.",
  "knowledge.note.embeddingModelSwitch":
    "Switching the embedding model changes the vector dimension, so the app will <strong>refuse queries and ask you to rebuild the index</strong> instead of returning wrong results.",
  "knowledge.note.searchScope":
    "Rebuilding the index stores the raw transcript and the current final draft (edited draft first, otherwise the refined draft) separately in the vector store; keyword search picks its body text in the order refined → edited → raw ASR.",
};
