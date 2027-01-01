// 녹음 페이지(RecordPage.svelte) UI 문구 —— 한국어
//
// 설명:
// - `WAV` / `16bit` / `Hz` / `ASR` / `LLM` 등 기술 표기는 모든 언어에서 그대로 두며,
//   번역자는 그것만 유지하면 되고 번역할 필요가 없습니다.
// - `record.formatValue` / `record.sampleRateValue`에는 `{rate}` 보간이 들어가며,
//   값은 런타임에 채워집니다.
export const record: Record<string, string> = {
  // ── 녹음 모드 전환 ──
  "record.modeClick": "탭하여 시작·종료",
  "record.modePress": "누르고 있으면 녹음",

  // ── 상태 표시 ──
  "record.statusRecording": "녹음 중",
  "record.statusListening": "음성 명령 대기 중",
  "record.statusIdle": "대기",

  // ── 명령 감지 알림 ──
  "record.keywordHit": "음성 명령 감지: 「{keyword}」",

  // ── 명령이 적용되지 않았을 때의 안내 ──
  // 백엔드는 언어 중립적인 이유 코드만 보냅니다. 문구는 여기서 정합니다.
  "record.kwsNotApplied": "명령이 적용되지 않았습니다: {reason}",
  "record.silenceMarked": "{n}초 무음 표시를 삽입했습니다",
  "record.silenceNeedsRecording": "무음 표시는 녹음 중에만 사용할 수 있습니다",
  "record.silenceDetected": "{n}초 동안 소리가 감지되지 않았습니다. 입력 장치를 확인하세요",
  "record.maxDurationReached": "최대 녹음 시간({n}초)에 도달하여 자동으로 중지했습니다",
  "record.kwsReasonNotRecording": "현재 녹음 중이 아니어서 실행할 수 없습니다",
  "record.kwsReasonAlreadyRecording": "이미 녹음 중입니다",
  "record.kwsReasonAlreadyPaused": "녹음이 이미 일시 정지된 상태입니다",
  "record.kwsReasonNotPaused": "녹음이 일시 정지된 상태가 아닙니다",
  "record.kwsReasonStartFailed": "녹음을 시작하지 못했습니다. 마이크를 확인하세요",
  "record.kwsReasonStopFailed": "녹음을 끝내지 못했습니다. 이 페이지의 오류 안내를 확인하세요",
  "record.kwsReasonUnknown": "알 수 없는 이유",

  // ── 키워드 깨우기(KWS) 상태 ──
  "record.kwsState": "상태: {state}",
  "record.kwsStateWaiting": "깨우기 단어 대기 중",
  "record.kwsStateCommandWindow": "명령 대기 구간",
  "record.kwsStateCooldown": "쿨다운 중",
  "record.kwsWakeWords": "깨우기 단어: {words}",
  "record.listSeparator": "、",

  // ── 레벨 미터 ──
  "record.levelLabel": "레벨",
  "record.levelValue": "{value}%",
  "record.levelPeakHint": "대기 중에는 마지막 자체 점검의 피크 값을 표시합니다. 녹음 중에만 실시간입니다",
  "record.levelNoProbeHint": "아직 자체 점검을 하지 않아 레벨 데이터가 없습니다. 「자체 점검」을 실행하면 피크 값이 표시됩니다",

  // ── 조작 버튼 ──
  "record.holdToRecord": "누르고 있으면 녹음",
  "record.releaseToStop": "놓으면 종료",
  "record.startRecording": "녹음 시작",
  "record.stopRecording": "녹음 중지",
  "record.startKeywordListening": "음성 명령 감시 시작",
  "record.stopKeywordListening": "음성 명령 감시 중지",

  // ── 사이드바: 입력 장치 ──
  "record.inputDeviceTitle": "입력 장치",
  "record.systemDefaultDevice": "시스템 기본값",
  "record.defaultDeviceSuffix": "(기본)",

  // ── 사이드바: 취득 파라미터 ──
  "record.activeDevice": "현재 장치",
  "record.diagnosticsTitle": "마이크 자가 진단",
  "record.captureParamsTitle": "취득 파라미터",
  "record.channels": "채널 수",
  "record.nativeSampleRate": "장치 기본 샘플레이트",
  "record.targetSampleRate": "목표 샘플레이트",
  "record.format": "포맷",
  "record.formatValue": "16bit · 모노럴 · WAV",
  "record.sampleRateValue": "{rate} Hz",

  // ── 사이드바: 녹음 보관함 안내 ──
  "record.libraryTitle": "녹음 보관함",
  "record.hintSavedAs": "녹음이 끝나면 자동으로 저장됩니다: ",
  "record.timestampPlaceholder": "타임스탬프",
  "record.hintQueued":
    "로 자동 저장되고 녹음 보관함에 등록됩니다. 받아쓰기는 '녹음 보관함 → 처리'에서 시작하세요. '설정 → 처리 흐름'에서 자동 받아쓰기를 켤 수도 있습니다.",

  // ── 사이드바: 장치 새로고침과 대체 안내 ──
  "record.refreshDevices": "새로고침",
  "record.refreshDevicesTitle": "입력 장치 다시 검색",
  "record.deviceRefreshFailed": "장치 목록을 읽지 못했습니다: {error}",
  "record.noDevices": "입력 장치를 찾지 못했습니다",
  "record.deviceListHint":
    "목록은 시스템에서 가져옵니다. 마이크가 보이지 않으면 시스템 사운드 설정에서 사용 중인지 확인한 뒤 '새로고침'을 누르세요.",
  "record.deviceUnavailable": " (사용 불가)",
  "record.deviceFallback":
    "'{requested}'을(를) 사용할 수 없어 시스템 기본 장치 '{actual}'로 전환했습니다.",

  // ── 취득 자가 진단 ──
  "record.selfTest": "진단",
  "record.selfTesting": "진단 중… 마이크에 대고 말해 주세요",
  "record.selfTestOk": "취득 가능: {device} ({rate} Hz · {channels} ch)",
  "record.selfTestPeak": "피크 레벨 {peak}",
  "record.selfTestNoSignal":
    "장치는 열리지만 소리 신호가 감지되지 않았습니다(피크 {peak}). 마이크가 분리되었거나 하드웨어에서 음소거되었거나 다른 프로그램이 사용 중일 수 있습니다.",
  "record.selfTestFailed": "진단에 실패했습니다",
  "record.openMicSettings": "마이크 권한 설정 열기",

  // ── 취득 오류: 분류별 대처 방법 ──
  "record.captureErrorAccessDenied":
    "시스템이 마이크 접근을 거부했습니다. '마이크 권한 설정 열기'에서 이 앱의 접근을 허용한 뒤 다시 시도하세요.",
  "record.captureErrorDeviceBusy":
    "마이크를 다른 프로그램이 사용 중입니다. 녹음 중이거나 통화 중인 앱을 닫은 뒤 다시 시도하세요.",
  "record.captureErrorDeviceMissing":
    "사용할 수 있는 마이크가 없습니다. 장치가 연결되어 있고 시스템 사운드 설정에서 사용 중인지 확인한 뒤 '새로고침'을 누르세요.",
  "record.captureErrorConfigUnsupported":
    "이 장치의 오디오 포맷은 취득에 사용할 수 없습니다. 다른 입력 장치를 선택하거나 다시 연결한 뒤 시도하세요.",
  "record.captureErrorStreamError":
    "오디오 스트림이 중단되었습니다. 장치가 분리되었거나 권한이 취소되었을 수 있습니다.",
  "record.captureErrorWriteError":
    "녹음 파일 쓰기에 실패했습니다. 디스크 공간 부족, 쓰기 권한 없음 또는 쓰기 대기열 정체일 수 있습니다. 녹음을 중지하고 디스크를 확인한 뒤 다시 시도하세요.",
  "record.captureErrorSilentInput":
    "장치는 열리지만 소리 신호가 전혀 들어오지 않습니다. 마이크가 분리되었거나 하드웨어에서 음소거되었거나 다른 프로그램이 사용 중일 수 있습니다. 장치 연결과 음소거 상태를 확인한 뒤 다시 시도하세요.",
  "record.captureErrorOther": "마이크 취득에 실패했습니다.",
  "record.captureErrorDetail": "상세: {message}",
};
