// 백엔드 알림(UserNotice) UI 문구 —— 한국어
//
// 키는 `src/lib/warnings.svelte.ts`에서 백엔드 코드에 매핑됩니다.
// 기술 식별자(pandoc / typst / pdftotext / poppler / CJK / PATH / md /
// Base URL 등)는 원문 그대로 둡니다.
export const notice: Record<string, string> = {
  // ── 설정 검증 ──
  "notice.config.concurrencyZero": "작업 동시 실행 상한이 0이라 작업을 실행할 수 없습니다",
  "notice.config.chunkMaxZero": "분할 상한이 0이라 분할이 실패합니다",
  "notice.config.asrBaseUrlEmpty": "원격 ASR의 Base URL이 비어 있습니다",
  "notice.config.llmBaseUrlEmpty": "LLM의 Base URL이 비어 있습니다",
  "notice.config.kwsNoWakeWords": "키워드 대기가 켜져 있지만 호출어가 설정되지 않았습니다",
  "notice.config.kwsThresholdMismatch":
    "호출어 개수와 감도 설정 개수가 다릅니다. 기본값으로 채웁니다",

  // ── 설정 읽기/쓰기 ──
  "notice.config.readFailed": "설정 파일을 읽지 못했습니다. 기본값을 사용합니다: {error}",
  "notice.config.parseFailed": "설정 파일 형식이 잘못되었습니다. 기본값을 사용합니다: {error}",
  "notice.config.backedUp": "원본 파일을 {path}(으)로 백업했습니다",
  "notice.config.backupFailed":
    "원본 파일 백업에 실패했습니다({error}). 원본은 그대로 남아 있으며 다음 저장 시 덮어써집니다",
  "notice.config.migrated":
    "설정이 업그레이드되었습니다: 자동 전사 / 자동 정리는 기본적으로 꺼져 있습니다. 일괄 처리는 녹음 라이브러리의 “처리”에서 실행하세요.",

  // ── 내보내기 환경 ──
  "notice.export.customPandocMissing":
    "사용자 지정 pandoc 경로가 없습니다({path}). PATH의 pandoc을 사용합니다",
  "notice.export.pluginPandoc":
    "내보내기 플러그인에 포함된 pandoc(시스템 외)을 사용 중입니다. 호환성을 위해 시스템 pandoc 설치를 권장합니다.",
  "notice.export.pandocMissing":
    "pandoc을 찾지 못했습니다. 설치하면 docx / pdf / html 내보내기를 사용할 수 있습니다(md 내보내기는 영향 없음).",
  "notice.export.pandocOld":
    "pandoc {version} 버전이 낮습니다. 3.0 이상으로 업그레이드하는 것을 권장합니다(Typst 엔진과 CJK 글꼴 안내에는 3.x가 필요합니다)",
  "notice.export.noPdfEngine":
    "사용 가능한 PDF 엔진이 없습니다(typst 권장). PDF 내보내기를 사용할 수 없습니다",
  "notice.export.pdfEngineConflict":
    "PDF 엔진 {engine}을(를) 여러 플러그인({plugins})이 선언해 충돌합니다. 이 엔진은 건너뜁니다. 하나만 남기세요.",
  "notice.export.pdfEngineRuntimeMissing":
    "PDF 엔진 {engine}의 플러그인 {plugin}을(를) 사용할 수 없습니다: 실행 파일이 없습니다({path})",
  "notice.export.noCjkFont":
    "시스템에서 CJK 글꼴을 찾지 못했습니다. PDF의 중국어가 공백으로 보일 수 있습니다(깨짐이 아님)",

  // ── 내보내기 결과 ──
  "notice.export.cjkFontMissing":
    "시스템에서 CJK 글꼴을 찾지 못했습니다: PDF의 중국어가 통째로 사라질 수 있습니다. Noto CJK 글꼴을 설치한 뒤 다시 시도하세요.",
  "notice.export.verifyFailed":
    "PDF의 중국어를 검증하지 못했습니다(pdftotext 오류): {detail}",
  "notice.export.verifyNoPdftotext":
    "PDF의 중국어를 검증하지 못했습니다: pdftotext(poppler)가 설치되어 있지 않습니다. 열었을 때 중국어가 빠져 있다면 CJK 글꼴을 설치한 뒤 다시 내보내세요.",
  "notice.export.verifyError": "PDF의 중국어를 검증하지 못했습니다: {detail}",

  // ── 명령 오류(error.*) ──
  "error.library.pathMissing": "디렉터리가 없습니다: {path}",
  "error.library.pathInvalid": "디렉터리 경로를 확인할 수 없습니다: {path}",
  "error.library.pathNotDir": "디렉터리가 아닙니다: {path}",
  "error.library.pathOverlap":
    "이 디렉터리는 활성 녹음 라이브러리 “{name}”와(과) 겹칩니다(같은 디렉터리 또는 하위 디렉터리). 같은 파일이 두 번 가져오기·받아쓰기되지 않도록 먼저 하나를 제거하세요.",
  "error.library.notFound": "녹음 라이브러리가 없습니다: {id}",
  "error.database.locked": "데이터베이스를 일시적으로 사용할 수 없습니다. 잠시 후 다시 시도하세요",
  "error.database.queryFailed": "로컬 데이터를 읽지 못했습니다. 다시 시도하세요: {detail}",
  "error.export.transcriptMissing": "원고가 없습니다. 삭제되었을 수 있습니다",
  "error.export.pluginMissing": "내보내기 플러그인을 찾지 못했습니다: {id}",
  "error.export.pandocMissing":
    "pandoc을 찾지 못했습니다. 설치한 뒤 다시 시도하세요(md 내보내기는 영향 없음).",
  "error.task.notCancellable": "작업이 없거나 이미 종료되어 취소할 수 없습니다",
  "error.task.notSuspendable": "작업이 없거나 이미 실행 중이라 일시중지할 수 없습니다",
  "error.task.notResumable": "작업이 없거나 일시중지 상태가 아니라 재개할 수 없습니다",
  "error.task.notDeletable": "작업이 없거나 실행 중입니다(먼저 취소하세요)",
  "error.task.stillRunning": "작업이 아직 실행 중입니다. 끝난 뒤 다시 시도하세요",
  "error.task.notRetryable": "작업이 없거나 아직 대기/실행 중입니다",
  "error.recording.archiveDisabled":
    "보관 정책이 「자동 보관 안 함」으로 설정되어 있습니다",
  "error.kb.disabled": "지식 베이스가 모델 설정에서 비활성화되어 있습니다",
  "error.llm.disabled": "LLM이 모델 설정에서 비활성화되어 있습니다",
  "error.transcript.noText":
    "정리할 텍스트가 아직 없습니다. 먼저 받아쓰기하거나 편집하세요",
  "error.transcript.notFound": "원고가 없습니다. 삭제되었을 수 있습니다",
  "error.transcript.noRecording":
    "이 원고에는 연결된 녹음이 없어 정리할 수 없습니다",
  "error.transcript.emptyTitle": "제목은 비워 둘 수 없습니다",
  "error.secret.notFound": "키가 없습니다",
  "error.secret.unavailable": "시스템 키체인을 사용할 수 없습니다: {detail}",
  "error.secret.failed": "키체인 작업에 실패했습니다: {detail}",
  "error.diarization.modelMissing":
    "화자 분리 모델 디렉터리를 찾지 못했습니다. 검색한 위치: {paths}",
  "error.diarization.noTranscript":
    "이 녹음에는 아직 원고가 없어 화자 분리를 실행할 수 없습니다",
  "error.diarization.decodeFailed":
    "이 녹음은 화자 분리에 사용할 수 없습니다(먼저 오디오를 정규화하세요): {detail}",
  "error.recording.notFound": "녹음을 찾지 못했습니다: {uuid}",
  "error.docs.changedDuringProcess":
    "문서가 정리 중에 변경되었습니다. 이번 결과는 폐기되었으니 다시 시도하세요.",
  "error.llmTemplate.missingPlaceholder":
    "프롬프트 템플릿에 {placeholder} 자리 표시자가 없습니다. 사용자 프롬프트에 추가한 뒤 저장하세요.",
  "notice.kb.syncFailed":
    "지식 베이스 백그라운드 동기화에 실패했습니다. 나중에 자동으로 다시 시도하도록 다시 대기열에 넣었습니다: {error}",
};
