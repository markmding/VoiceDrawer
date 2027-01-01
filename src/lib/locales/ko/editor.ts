// 문서 편집 페이지(SettingsPage.svelte)의 UI 문구 —— 한국어
export const editor: Record<string, string> = {
  // ── 빈 상태와 탐색 ──
  "editor.noTranscriptSelected": "「문서 목록」에서 문서를 선택하세요.",
  "editor.goToLibrary": "문서 목록으로",
  "editor.loading": "불러오는 중…",
  "editor.back": "뒤로",
  "editor.unsavedLeave":
    "이 원고가 아직 저장되지 않았습니다. 저장하지 않은 변경을 버리고 이동할까요?",
  "editor.leaveAnyway": "변경 버리고 이동",

  // ── 저장 상태 ──
  "editor.saving": "저장 중…",
  "editor.savedAt": "{time} 저장됨",
  "editor.edited": "수정됨",
  "editor.notModified": "수정 없음",

  // ── 미리보기 ──
  "editor.editMode": "편집",
  "editor.previewMode": "미리보기",

  // ── 원본 ASR 패널 ──
  "editor.rawAsr": "원본 전사",
  "editor.exportPlugin": "내보내기 플러그인",
  "editor.exportPluginNone": "기본 스타일",
  "editor.exportFormat": "내보내기 형식",
  "editor.exportAction": "내보내기",
  "editor.exporting": "내보내는 중…",
  "editor.exportNeedsPandoc": "pandoc을 찾을 수 없습니다. Markdown만 내보낼 수 있습니다.",
  "editor.editBaseStale": "전사가 업데이트되었습니다. 이 초안은 이전 전사를 기준으로 작성되었습니다. 다시 정리하기 전에 내용을 확인하세요.",
  "editor.rawAsrPanelTitle": "원본 전사 텍스트(읽기 전용 기준, 다듬기로 덮어쓰지 않음)",

  // ── 작업 ──
  "editor.renameTitlePrompt": "새 제목",
  "editor.exportedTo": "{path}(으)로 내보냈습니다",
  "editor.exportedWithWarnings": "{path}(으)로 내보냈지만 경고가 있습니다:",
  "editor.polish": "다듬기",
  "editor.polishQueued": "다듬기 대기열에 추가했습니다. 완료되면 자동으로 새로고침됩니다",
  "editor.polishFailed": "다듬기 실패",
  "editor.source.raw": "원본 전사",
  "editor.source.polished": "회의록",
  "editor.source.edit": "편집稿",
};
