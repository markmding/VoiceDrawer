// 작업 센터 페이지(TasksPage.svelte)의 UI 문구 —— 한국어
export const tasks: Record<string, string> = {
  // ── 통계 ──
  "tasks.stat.pending": "대기 {n}",
  "tasks.stat.running": "실행 중 {n}",
  "tasks.stat.suspended": "일시 정지 {n}",
  "tasks.stat.success": "성공 {n}",
  "tasks.stat.failed": "실패 {n}",

  // ── 동작 ──
  "tasks.action.refresh": "새로 고침",
  "tasks.action.clear": "기록 지우기",
  "tasks.action.cancel": "취소",
  "tasks.action.suspend": "일시 정지",
  "tasks.action.resume": "재개",
  "tasks.action.delete": "삭제",
  "tasks.action.retry": "재시도",
  "tasks.clearConfirm":
    "종료된(성공 / 실패 / 취소) 작업 기록을 모두 지울까요? 대기 중이거나 실행 중인 작업은 남습니다.",
  "tasks.deleteConfirm": "이 작업 기록을 삭제할까요?",

  // ── 행 안내 ──
  "tasks.hint.queued": "실행 대기",

  // ── 빈 상태 ──
  "tasks.empty":
    "아직 작업이 없습니다. 녹음이 끝나거나 녹음 라이브러리를 스캔하면 ASR 작업이 자동으로 만들어집니다.",
  "tasks.list.truncated":
    "최근 {shown}개만 표시합니다(전체 {total}개). 완료된 작업을 지우면 줄어듭니다.",

  // ── 표 열 ──
  "tasks.column.type": "유형",
  "tasks.column.recording": "녹음",
  "tasks.column.status": "상태",
  "tasks.column.duration": "소요 시간",
  "tasks.column.retry": "재시도",
  "tasks.column.updatedAt": "수정 시각",
  "tasks.column.error": "오류",

  // ── 상태 ──
  "tasks.status.pending": "대기 중",
  "tasks.status.running": "실행 중",
  "tasks.status.suspended": "일시 정지됨",
  "tasks.status.success": "성공",
  "tasks.status.failed": "실패",
  "tasks.status.cancelled": "취소됨",

  // ── 유형 ──
  "tasks.type.asr": "음성 인식",
  "tasks.type.llm": "AI 정리",
  "tasks.type.polish": "회의록 다듬기",

  // ── 처리 흐름 ──
  "tasks.flow.title": "작업 흐름",
  "tasks.flow.stepAsrPrefix": "녹음 저장 또는 스캔으로 가져오기 →",
  "tasks.flow.stepAsrSuffix": "작업 생성(청크 분할 → 원격/로컬 ASR → 병합 및 중복 제거)",
  "tasks.flow.stepLlmPrefix": "ASR 성공(자동 정리가 켜진 경우) →",
  "tasks.flow.stepLlmSuffix": "작업 생성(짧은 텍스트는 단일 호출, 긴 텍스트는 Map-Reduce)",
  "tasks.flow.stepWrite": "LLM 완료 → 문서 목록에 기록하고 검색 색인 생성",
  "tasks.flow.note":
    "인증 오류(401/403)는 자동으로 재시도하지 않습니다. 네트워크 타임아웃은 지수 백오프로 재시도합니다. 프로그램을 종료해도 미완료 작업은 SQLite에 남아 재시작 시 자동으로 이어서 실행합니다. 설정에서 자동 받아쓰기 / 자동 정리를 각각 끌 수 있어 가져오기만, 받아쓰기만, 정리만 따로 쓸 수 있습니다. 보관함 화면과 큐 풀에서 직접 실행하거나 재시도할 수도 있습니다.",
};
