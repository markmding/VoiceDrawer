// 지식 기반问答 페이지(KnowledgePage.svelte)의 UI 문구 —— 한국어
export const knowledge: Record<string, string> = {
  // ── 제목과 상태 ──
  "knowledge.title": "지식 베이스",
  "knowledge.indexedChunks": "{n}개 청크 색인됨",

  // ── 색인된 문서 목록 ──
  "knowledge.index.title": "최근 색인된 문서",
  "knowledge.index.count": "{n}개",
  "knowledge.index.empty": "아직 색인된 문서가 없습니다.",
  "knowledge.index.loading": "불러오는 중…",
  "knowledge.index.chunks": "{n}개 청크",
  "knowledge.index.raw": "원문",
  "knowledge.index.final": "최종본",
  "knowledge.index.indexedAt": "{time} 색인",
  "knowledge.index.excerptNote":
    "요약은 첫 청크의 앞 120자이며 LLM이 생성한 요약이 아닙니다.",
  "knowledge.index.noChunks":
    "이 문서에는 색인된 청크가 없습니다(embedding 차원이 바뀌면 비워지므로 색인을 다시 구축하세요).",
  "knowledge.notIndexed": "아직 색인되지 않음",
  "knowledge.dimension": "{n}차원",
  "knowledge.disabledChip": "비활성화됨",
  "knowledge.staleChip": "재구축 필요",
  "knowledge.providerRemote": "원격 API",
  "knowledge.providerLocal": "로컬 플러그인 {id}",
  "knowledge.rebuildIndex": "색인 재구축",
  "knowledge.rebuilding": "재구축 중…",
  "knowledge.rebuildCompleted": "색인 재구축이 완료되었습니다. 텍스트 블록 {n}개를 기록했습니다",

  // ── 검색과 질문 ──
  "knowledge.searchPlaceholder":
    "찾고 내용을 자연어로 설명하세요(예: \"지난 분기의 가격 결정 논의\")",
  "knowledge.ask": "질문하기",
  "knowledge.thinking": "생각 중…",
  "knowledge.keywordSearch": "키워드 검색",
  "knowledge.clear": "키워드 지우기",
  "knowledge.collapse": "접기",
  "knowledge.expand": "펼치기",
  "knowledge.updatedAt": "{time} 업데이트",
  "knowledge.searchHistory": "검색 기록",
  "knowledge.clearHistory": "기록 지우기",
  "knowledge.removeHistory": "이 기록 삭제",
  "knowledge.openDoc": "문서 열기",

  // ── 알림 ──
  "knowledge.vectorIndexMissing":
    "벡터 색인이 아직 없어 키워드 검색만 사용할 수 있습니다. \"색인 재구축\"을 클릭해 정리된 문서를 벡터화하세요(설정에서 embedding 서비스와 키를 구성해야 합니다).",
  "knowledge.disabledHint":
    "벡터 지식 기반이 '모델 설정'에서 비활성화되어 있어 키워드 검색만 사용할 수 있습니다.",
  "knowledge.staleHint":
    "색인이 다른 embedding 모델로 만들어져 현재 설정과 일치하지 않습니다. 질문하기 전에 색인을 다시 만드세요. 그렇지 않으면 다른 벡터 공간을 검색하게 됩니다.",

  // ── 답변 패널 ──
  "knowledge.answerLabel": "답변",
  "knowledge.sourcesLabel": "출처",
  "knowledge.keywordHits": "키워드 일치({n})",
  "knowledge.noHits": "일치하는 내용을 찾지 못했습니다. 더 짧은 키워드나 다른 표현을 시도해 보세요.",
  "knowledge.answerEmpty":
    "이 질문과 일치하는 자료를 찾지 못했습니다. 더 짧은 키워드나 다른 표현을 시도하거나 관련 전사를 가져와 색인을 다시 만들어 보세요.",
  "knowledge.answerWeakBadge": "약한 단서",
  "knowledge.answerUnavailable":
    "이번에는 모델이 답변을 생성하지 않았습니다. 질문을 바꿔 다시 시도하거나 위의 키워드 일치를 확인해 보세요.",
  "knowledge.sourceKeyword": "키워드",

  // ── 검색 방식 ──
  "knowledge.notesTitle": "검색 방식",
  "knowledge.note.keywordSearch":
    "<strong>키워드 검색</strong>: 순수 Rust CJK unigram+bigram 분할을 사용해 \"회의\" 같은 2글어 단어도 찾을 수 있습니다(SQLite FTS5 내장 토크나이저로는 불가능).",
  "knowledge.note.semanticAsk":
    "<strong>의미 기반问答</strong>: 문서 청킹 → 벡터화(sqlite-vec) → 유사도 검색 → 컨텍스트 구성 → LLM이<strong>출처 인용이 포함된</strong> 답변 생성.",
  "knowledge.note.embeddingModelSwitch":
    "embedding 모델을 바꾸면 벡터 차원이 달라집니다. 잘못된 결과를 반환하지 않도록 프로그램은<strong>검색을 거부하고 색인 재구축을 안내합니다</strong>.",
  "knowledge.note.searchScope":
    "색인을 다시 만들면 받아쓰기 원문과 현재 최종본(편집본 우선, 없으면 정제본)이 각각 벡터 저장소에 들어갑니다. 키워드 검색 본문은 정제본 → 편집본 → ASR 원문 순서로 선택됩니다.",
};
