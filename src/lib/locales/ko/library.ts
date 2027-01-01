// 녹음 보관함 페이지 UI 문구 —— 한국어
export const library: Record<string, string> = {
  // ── 섹션 제목 ──
  "library.section.libraries": "녹음 보관함",
  "library.section.recordings": "녹음({n})",

  // ── 테이블 열 ──
  "library.column.name": "이름",
  "library.column.path": "경로",
  "library.column.status": "상태",
  "library.column.lastScan": "마지막 스캔",
  "library.column.title": "제목",
  "library.column.fileType": "유형",
  "library.column.duration": "길이",
  "library.column.created": "등록 시각",

  // ── 조작 ──
  "library.action.add": "추가",
  "library.action.addFolder": "폴더 추가",
  "library.action.remove": "제외",
  "library.action.scan": "스캔",
  "library.action.scanning": "스캔 중…",
  "library.action.start": "원클릭 전사",
  "library.action.stop": "중지",
  "library.action.transcribe": "받아쓰기",
  "library.action.retranscribe": "다시 받아쓰기",
  "library.action.transcribing": "받아쓰기 진행 중입니다. 잠시 기다려 주세요",
  "library.action.chooseFolder": "폴더 선택",
  "library.action.openFolder": "폴더 열기",
  "library.action.collapse": "접기",

  // ── 단계(녹음 보관함은 받아쓰기만 담당) ──
  "library.stage.none": "시작 안 함",

  // ── 입력 폼 ──
  "library.form.pathPlaceholder": "녹음 디렉터리의 절대 경로",
  "library.form.namePlaceholder": "표시 이름(비우면 디렉터리 이름 사용)",

  // ── 태그 ──
  "library.tag.filterLabel": "태그 필터",
  "library.tag.all": "전체",
  "library.tag.remove": "태그 제거",
  "library.delete.confirm": "이 녹음을 휴지통으로 이동할까요? 오디오 파일은 원래 위치에 남아 있으며 앱 휴지통에서 복원할 수 있습니다.",
  "library.delete.confirmFile": "이 녹음과 오디오 파일을 함께 휴지통으로 이동할까요? 앱 휴지통에서 복원할 수 있으며, 만료되거나 휴지통을 비우면 시스템 휴지통으로 이동합니다.",
  "library.delete.partial": "휴지통으로 이동했지만 {n}개 파일을 이동하지 못했습니다.",
  "library.archive.path": "보관 파일",
  "library.archive.failed": "보관 실패",
  "library.archive.retrying": "보관 중…",
  "library.action.openArchive": "보관 위치 열기",
  "library.action.retryArchive": "보관 다시 시도",

  "library.tag.placeholder": "태그",
  "library.tag.button": "태그",
  "library.tag.manage": "태그 관리",
  "library.tag.panelTitle": "태그 관리",
  "library.tag.empty": "아직 태그가 없습니다.",
  "library.tag.add": "추가",
  "library.batch.count": "{n}개 선택됨",
  "library.batch.selectAll": "모두 선택",
  "library.batch.selectOne": "{title} 선택",
  "library.batch.transcribe": "일괄 전사",
  "library.batch.tag": "일괄 태그",
  "library.batch.ignore": "일괄 제외",
  "library.batch.delete": "일괄 삭제",
  "library.batch.clear": "선택 해제",
  "library.batch.progress": "처리 중 {done}/{total}",
  "library.batch.done": "{n}개 완료했습니다",
  "library.batch.queued": "전사 작업 {n}개를 등록했습니다",
  "library.batch.failed": "{total}개 중 {failed}개 실패",
  "library.batch.confirmDelete": "선택한 녹음 {n}개와 디스크 파일을 삭제할까요? 되돌릴 수 없습니다.",
  "library.batch.confirmIgnore": "선택한 {n}개의 녹음을 목록에서 제외할까요? 디스크 파일은 이동하거나 삭제되지 않으며 '제외 목록'에서 되돌릴 수 있습니다.",
  "library.batch.tagPrompt": "선택한 녹음 {n}개에 추가할 태그 이름을 입력하세요",

  // ---- 预览与忽略文件清单 ----
  "library.preview.play": "미리 듣기",
  "library.preview.stop": "정지",
  "library.preview.hint": "아래 플레이어에서 이 녹음을 미리 들어보세요",
  "library.ignore.hint": "제외해도 디스크 파일은 이동·삭제되지 않으며 '제외 목록'에서 되돌릴 수 있습니다.",
  "library.ignore.fileMissing": "파일 없음",
  "library.ignore.restore": "복원",
  "library.ignore.moved": "복원했습니다",
  "library.search.placeholder": "제목 또는 파일 이름 검색",
  "library.search.format": "형식",
  "library.search.formatAll": "모든 형식",
  "library.search.time": "등록 날짜",
  "library.search.from": "시작 날짜",
  "library.search.to": "종료 날짜",
  "library.search.clear": "필터 지우기",
  "library.search.empty": "필터 조건에 맞는 녹음이 없습니다.",
  "library.search.resultCount": "{total}개 중 {n}개 일치",

  // ── 페이지 나누기 ──
  "library.list.loadMore": "더 보기(나머지 {n}개)",
  "library.list.pageInfo": "{total}개 중 {shown}개 표시",

  // ── 상태 배지 ──
  "library.badge.normal": "정상",
  "library.badge.abnormal": "이상",
  "library.badge.unmounted": "마운트 해제됨",

  // ── 빈 상태 ──
  "library.empty.libraries": "아직 녹음 보관함이 없습니다. 「{action}」을 클릭해 녹음을 담을 디렉터리를 마운트하세요.",
  "library.empty.recordings": "아직 녹음이 없습니다. 「녹음」 탭에서 녹음하거나, 외부 디렉터리를 마운트한 뒤 스캔하세요.",

  // ── 스캔 결과 ──
  "library.scan.summary":
    "스캔 완료: 신규 {added}, 변경 {changed}, 건너뜀 {skipped}, 누락 {missing}, 오류 {errors}",
  "library.scan.skippedLinks": "건너뛴 심볼릭 링크: {n}개(따라가지 않음)",

  "library.process.summary":
    "시작: 신규 {added}, 받아쓰기 대기 {transcribe}, 이미 대기열 {already}, 오류 {errors}",
  "library.process.nothing": "받아쓰기가 필요한 녹음이 없습니다",

  // ── 녹음 상태(다음 단계만 안내: 받아쓰기 / 다시 받아쓰기) ──
  "library.status.untranscribed": "받아쓰기 전",
  "library.status.transcribed": "받아쓰기 완료",
  "library.status.failed": "실패",
  "library.status.missing": "파일 없음",
  "library.hint.fileMissing":
    "오디오 파일이 디스크에 없습니다. 다시 스캔하면 복구됩니다. 이 기록을 삭제해도 됩니다.",

  // ── 출처 ──
  "library.source.internal": "로컬 녹음",
  "library.source.external": "외부 가져오기",

  // ── 기타 ──
  "library.transcribeTemplateTitle": "템플릿 선택",
  "library.asrTemplateLabel": "전사 템플릿(ASR 프롬프트)",
  "library.summarizeTemplateLabel": "정리 템플릿(전사 후 자동 정리)",
};
