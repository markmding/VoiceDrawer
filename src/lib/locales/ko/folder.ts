// 폴더 관리 (녹음 라이브러리 / 문서 라이브러리 공용) — 한국어
//
// 개요 표시줄과 폴더 관리 모달은 두 라이브러리가 공용하므로 문구를 별도
// 조각으로 둔다. 라이브러리 이름과 "녹음/문서" 같은 차이는 페이지가 인자로 넘긴다.
export const folder: Record<string, string> = {
  // ── 개요 표시줄 ──
  "folder.bar.count": "폴더 {n}개",
  "folder.bar.andMore": " 외 {n}개",
  "folder.bar.lastScan": "마지막 스캔 {time}",
  "folder.bar.attention": "{n}개 확인 필요",
  "folder.bar.ignored": "제외 목록 {n}",
  "folder.bar.manage": "관리",
  "folder.bar.empty":
    "스캔 폴더가 아직 없습니다. 여기에는 로컬 녹음과 새로 만든 문서만 표시됩니다",

  // ── 관리 모달 ──
  "folder.scanAll": "전체 스캔",
  "folder.neverScanned": "스캔한 적 없음",
  "folder.title": "{lib} · 관리",
  "folder.tabFolders": "폴더 ({n})",
  "folder.tabIgnored": "제외 목록({n})",
  "folder.countColumn": "{unit} 수",
  "folder.adding": "추가 중…",

  // ── 모달 하단 안내 ──
  "folder.footFolders":
    "제거하면 마운트만 해제되어 해당 폴더의 항목이 표시되지 않으며, 디스크의 파일은 삭제되지 않습니다.",
  "folder.footIgnored": "제외한 항목의 원본 파일은 디스크에 그대로 남아 있으며, 제외를 해제하면 목록에 다시 나타납니다. 여기의 '휴지통으로 이동'은 앱 휴지통으로 옮길 뿐 영구 삭제하지 않습니다.",

  // ── 제외 목록 ──
  "folder.ignoredEmpty": "제외 목록이 비어 있습니다. 목록에서 '⋯' → '제외'한 항목이 여기에 표시됩니다.",
  "folder.delete": "휴지통으로 이동",
  "folder.deleteConfirm": "'{title}'을(를) 휴지통으로 이동할까요? 앱 휴지통에서 복원할 수 있습니다(영구 삭제 아님).",
};
