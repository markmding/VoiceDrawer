// 설정 페이지(SettingsPage.svelte)의 UI 문구 —— 한국어
//
// 설명:
// - 기술 용어(`pandoc` / `typst` / `PATH` / `API Key` / `Base URL` / `RMS` /
//   `MiB` / `token` / `Map-Reduce` / `KWS` / `ASR` / `LLM` 등)는 각 언어에서
//   그대로 두고 번역하지 않습니다.
// - `settings.savedWithWarnings`에는 `{n}` 자리표시자가 들어 있습니다.
// - `settings.noteWakeWordUsage` / `settings.noteWakeWordEngine`에는
//   `<strong>` 인라인 태그가 들어 있어 컴포넌트가 `{@html}`로 렌더링합니다.
//   이 두 태그는 번역문에서도 그대로 유지하세요.
export const settings: Record<string, string> = {
  // ── 불러오는 중과 알림 ──
  "settings.loading": "불러오는 중…",
  "settings.configSaved": "설정을 저장했습니다",
  "settings.unsavedLeave": "저장하지 않은 설정이 있습니다. 이동하면 변경 사항이 사라집니다. 계속할까요?",
  "settings.savedWithWarnings": "저장했습니다({n}개 참고 항목)",
  "settings.savedWarningsTitle": "알림 세부 정보 보기",
  "settings.confirmDeleteKey":
    "이 API Key를 시스템 키체인에서 삭제할까요? 관련 작업이 즉시 인증 오류를 내기 시작하며 복구할 수 없습니다.",
  "settings.keyStored": "키를 시스템 키체인에 저장했습니다",
  "settings.keyDeleted": "키를 삭제했습니다",
  "settings.defaultWakeWord": "새 웨이크 워드",
  "settings.wakeWordItem": "호출어 {n}",
  "settings.thresholdItem": "감도 {n}",

  // ── 스위치 / 파라미터 구분 표시 ──
  // 스위치는 변경 즉시 반영·저장됩니다. 파라미터는 하단 「저장」을 눌러야 합니다.
  "settings.tagInstant": "즉시 반영",
  "settings.tagPending": "저장 안 됨",
  "settings.applied": "반영됨",
  "settings.pendingHint": "저장되지 않은 파라미터가 있습니다. 「설정 저장」을 눌러 기록하세요.",
  "settings.noPendingHint": "모든 파라미터가 저장되었습니다. 스위치 변경은 즉시 반영됩니다.",

  // ── 처리 흐름(가장 먼저 찾는 스위치라 맨 위에 둡니다) ──
  "settings.flow": "처리 흐름",
  "settings.autoAsr": "자동 받아쓰기(가져온 직후 대기열에 추가)",
  "settings.autoLlm": "자동 정리(받아쓰기 완료 후 대기열에 추가)",
  "settings.chineseSimplified": "중국어를 간체자로 통일",
  "settings.simplifyAll": "기존 문서",
  "settings.simplifyAllAction": "간체자로 변환",
  "settings.simplifyAllRunning": "변환 중…",
  "settings.simplifyAllConfirm": "기존 받아쓰기본과 정제본을 간체자로 변환할까요? 직접 편집한 글은 변경되지 않습니다.",
  "settings.simplifyAllDone": "문서 {n}개를 변환했습니다",
  "settings.hintSimplifyAll": "받아쓰기본과 정제본만 처리",
  "settings.hintFlow":
    "두 자동 처리 모두 기본값은 꺼짐입니다. 녹음과 스캔한 파일은 등록만 됩니다. 녹음 보관함에서 '처리'를 누르면 부족한 단계를 한 번에 채웁니다 —— 받아쓰기가 없는 녹음은 받아쓰기 대기열로, 받아쓰기는 됐지만 정제본이 없는 문서는 정리 대기열로 들어갑니다. '자동 받아쓰기'를 켜면 가져온 즉시 대기열에 들어가고, '자동 정리'는 받아쓰기 후 정리를 이어서 할지 정합니다.",

  // ── 일반 ──
  "settings.general": "일반",
  "settings.uiLanguage": "인터페이스 언어",
  "settings.languageSystem": "시스템 설정 따르기",
  "settings.languageChinese": "中文",
  "settings.languageEnglish": "English",
  "settings.languageJapanese": "日本語",
  "settings.languageKorean": "한국어",
  "settings.theme": "테마",
  "settings.themeSystem": "시스템 설정 따르기",
  "settings.themeLight": "밝게",
  "settings.themeDark": "어둡게",
  "settings.recursiveScan": "하위 디렉터리 재귀 스캔",

  // ── 녹음 ──
  "settings.recording": "녹음",
  "settings.maxDurationSecs": "1회 최대 길이(초)",
  "settings.silenceThreshold": "무음 임계값(RMS)",
  "settings.silenceWarnSecs": "무음 경고 지연(초)",

  // ── 보관 ──
  "settings.archive": "보관",
  "settings.archiveStrategy": "보관 방식",
  "settings.archiveNone": "자동 보관 안 함",
  "settings.archiveCopy": "복사본만 보관",
  "settings.archiveMove": "원본 파일 이동(외부 가져오기는 복사)",
  "settings.archiveDir": "보관 폴더",
  "settings.openArchiveDir": "보관 폴더 열기",
  "settings.hintArchive":
    "정리가 성공한 뒤 실행됩니다. 복사는 데이터 폴더의 assets/archive 에 사본을 남깁니다. 이동은 앱에서 녹음한 파일에만 적용되며, 외부에서 가져온 파일은 원래 폴더에서 옮기지 않습니다. 보관에 실패해도 회의록에는 영향이 없으며 녹음 보관함의 펼친 행에서 다시 시도할 수 있습니다.",

  // ── 웨이크 워드 ──
  "settings.wakeWord": "음성 기동",
  "settings.enable": "사용",
  "settings.sensitivity": "민감도",
  // 마이크 검사: 음성 기동을 켜기 전에 반드시 한 번 검사합니다
  "settings.kwsMicCheck": "마이크 검사",
  "settings.kwsMicCheckAction": "마이크 검사",
  "settings.kwsMicChecking": "검사 중…",
  "settings.kwsMicOk": "마이크 사용 가능",
  "settings.kwsMicFail": "마이크를 사용할 수 없음",
  "settings.kwsNeedMic":
    "음성 기동을 켜려면 마이크 검사를 통과해야 합니다. 음성 기동은 마이크로 소리를 듣기 때문에, 장치를 쓸 수 없으면 명령이 전혀 전달되지 않습니다.",
  "settings.commandWindowMs": "명령 대기 창(밀리초)",
  "settings.hintCommandWindow": "기동 후 이 시간 안에 「시작/종료」를 받습니다",
  "settings.cooldownMs": "재대기 시간(밀리초)",
  "settings.playSound": "알림음 재생",
  "settings.showPopup": "웨이크 워드 감지 시 메인 창 표시",
  "settings.addWakeWord": "웨이크 워드 추가",
  "settings.noteWakeWordUsage":
    "웨이크 워드는 회의에서 자주 나오는 단어를 피하세요. 「시작」「종료」는 회의에 너무 자주 등장해 웨이크 워드로 부적합하며, 여기서는<strong>명령어</strong>로만 씁니다. 먼저 호출한 뒤 명령을 내야 합니다.",
  "settings.noteWakeWordEngine":
    "웨이크 워드는 회의에서 자주 나오는 단어를 피하세요. 「시작」「종료」는 회의에 너무 자주 등장하므로 여기서는<strong>명령어</strong>로만 씁니다 —— 먼저 웨이크 워드를 말한 뒤 명령 대기 창 안에서 명령을 말하세요.",

  // ── 원격 ASR / LLM / 벡터 KB: 공통 필드 ──
  "settings.baseUrl": "Base URL",
  "settings.model": "모델",
  "settings.apiKey": "API Key",
  "settings.keyPlaceholderSet": "설정됨(입력하면 교체)",
  "settings.keyPlaceholderUnset": "설정 안 됨",

  // ── 원격 ASR ──
  "settings.remoteAsr": "ASR 모델",
  "settings.timeoutSecs": "타임아웃(초)",

  // ── LLM ──
  "settings.temperature": "온도",
  "settings.maxOutputTokens": "최대 출력 token",
  "settings.mapThresholdTokens": "계층화 임계값(token)",
  "settings.hintMapReduce": "이 값을 넘으면 Map-Reduce로 처리",

  // ── 작업 ──
  "settings.tasks": "작업",
  "settings.concurrency": "동시 실행 상한",
  "settings.hintConcurrency": "변경은 앱을 다시 시작한 후 적용됩니다",
  "settings.maxRetry": "최대 재시도",
  "settings.chunkMaxMib": "청크 상한(MiB)",
  "settings.hintChunkMaxMib": "원격 상한 25MiB, 여유를 두세요",
  "settings.chunkOverlapSecs": "청크 겹침(초)",
  "settings.taskTimeoutSecs": "작업 시간 초과(초)",
  "settings.hintTaskTimeout": "단일 작업 실행의 하드 타임아웃. 초과하면 중단하고 실패로 처리해 멈춘 작업이 동시 실행 자리를 독점하지 않게 합니다.",

  // ── 창과 트레이 ──
  "settings.windowAndTray": "창과 트레이",
  "settings.trayEnabled": "시스템 트레이 사용",
  "settings.trayOn": "트레이 켜짐",
  "settings.trayOff": "트레이 꺼짐",
  "settings.hintTray": "끄면 트레이 아이콘이 등록되지 않으며, 창을 닫거나 최소화해도 트레이로 숨기지 않습니다.",
  "settings.closeToTray": "닫을 때 트레이로",
  "settings.hintKeepRunning": "닫을 때 트레이로 이동하면 앱이 백그라운드에서 계속 실행됩니다. 음성 기동과 전역 단축키에는 상주 실행이 필요합니다",
  "settings.minimizeToTray": "최소화 시 트레이로",
  "settings.hintMinimizeToTray": "최소화 버튼을 누르면 작업 표시줄 대신 트레이로 숨깁니다. 먼저 시스템 트레이를 켜세요",
  "settings.autostart": "로그인 시 트레이에서 시작",
  "settings.hintAutostart": "Windows에 로그인하면 백그라운드에서 시작합니다. 먼저 시스템 트레이를 켜세요. 트레이 마스터 스위치를 끄면 이 옵션도 꺼집니다",

  // ── 전역 단축키 ──
  "settings.shortcuts": "전역 단축키",
  "settings.shortcutsEnabled": "전역 단축키 사용",
  "settings.shortcutsHint": "창이 비활성 상태여도 동작합니다. 예: CommandOrControl+Shift+R",
  "settings.shortcutRecord": "녹음 시작 / 중지",
  "settings.shortcutKws": "음성 기동 전환",
  "settings.shortcutSilence": "무음 표시 삽입",
  "settings.shortcutPlaceholder": "비워 두면 지정 안 함",
  "settings.shortcutsFailed": "다음 단축키를 등록하지 못했습니다:",
  "settings.shortcutDuplicate": "다른 단축키와 중복됩니다",
  "settings.shortcutRejected": "시스템이 거부했습니다: {reason}",

  // ── 음성 기동 엔진 ──
  "settings.wakeEngine": "음성 기동 엔진",
  "settings.kwsModelMissingTitle": "KWS 모델 디렉터리를 찾을 수 없습니다: ",
  "settings.kwsModelMissingHint":
    "sherpa-onnx의 중국어 KWS 모델(encoder/decoder/joiner/tokens)을 이 디렉터리에 넣으세요.",

  // ── 화자 분리 ──
  "settings.diarization": "화자 분리",
  "settings.diarizationModelMissingTitle": "분리 모델을 찾을 수 없습니다: ",
  "settings.diarizationModelMissingHint":
    "pyannote 세그멘테이션 모델과 3D-Speaker 임베딩 모델(모두 .onnx)이 필요합니다.",
  "settings.noteDiarization":
    "분리 결과는 시간 겹침 비율로 문서 문단에 표시됩니다(겹침이 30% 미만이면 표시하지 않아 겹침 오탐을 피합니다). 녹음 목록 페이지에서 녹음별로 실행할 수 있습니다.",

  // ── 벡터 지식 기반 ──
  "settings.vectorKb": "임베딩 모델",
  "settings.vectorDimension": "벡터 차원",
  "settings.hintRebuildIndex": "모델을 바꾸면 색인을 다시 만들어야 합니다",
  "settings.topK": "검색 결과 수",
  "settings.kbProvider": "벡터 소스",
  "settings.kbProviderRemote": "원격 API",
  "settings.kbProviderLocal": "로컬 플러그인",
  "settings.kbLocalPlugin": "로컬 임베딩 모델",
  "settings.kbLocalPluginAuto": "자동(사용 가능한 첫 플러그인)",
  "settings.kbLocalNoPlugin":
    "사용 가능한 로컬 임베딩 플러그인이 없습니다. '플러그인' 페이지의 절차에 따라 llama-embedding과 GGUF 모델을 설치하세요.",
  "settings.hintKbLocal":
    "완전 오프라인: llama.cpp를 자식 프로세스로 호출해 로컬 GGUF 모델을 읽습니다. 로컬과 원격 벡터는 호환되지 않으므로 소스를 바꾸면 색인을 다시 만들어야 합니다.",
  "settings.hintKbRemote":
    "OpenAI 호환 /v1/embeddings를 호출합니다. 원격과 로컬 벡터는 호환되지 않으므로 소스를 바꾸면 색인을 다시 만들어야 합니다.",

  // ── 전사 엔진(벡터 KB와 동일한 provider 선택)──
  "settings.asrProvider": "전사 엔진",
  "settings.asrProviderRemote": "원격 API",
  "settings.asrProviderLocal": "로컬 플러그인 ASR",
  "settings.asrLocalPlugin": "로컬 ASR 플러그인",
  "settings.asrLocalPluginAuto": "자동(사용 가능한 첫 플러그인)",
  "settings.asrLocalNoPlugin":
    "사용 가능한 로컬 ASR 플러그인이 없습니다. '플러그인' 페이지의 절차에 따라 whisper-local과 모델 파일을 설치하세요.",
  "settings.hintAsrLocal":
    "완전 오프라인: 로컬 whisper-cli 플러그인을 음성으로 호출합니다. 로컬을 선택하면 원격 API는 전사에 참여하지 않습니다.",
  "settings.hintAsrRemote":
    "OpenAI 호환 /v1/audio/transcriptions를 호출합니다. 원격 실패 시 로컬로 자동 폴백하지 않으므로 필요시 수동으로 로컬로 돌려주세요.",

  // ── 모델 설정 페이지 ──
  "models.lead":
    "여기에는 클라우드 모델과 API 자격 증명만 둡니다. 편집 후 하단에서 저장하세요. API Key는 시스템 키체인에만 기록되며 설정 파일에 저장되지 않습니다.",

  // ── 내보내기 ──
  "settings.export": "내보내기",
  "settings.pandocPath": "pandoc 경로",
  "settings.exportDefaultDir": "기본 내보내기 폴더",
  "settings.exportDefaultDirPlaceholder": "비움 = 데이터 디렉터리의 exports",
  "settings.exportDefaultDirChoose": "폴더 선택…",
  "settings.exportDefaultDirClear": "기본값으로",
  "settings.placeholderPandocPath": "PATH에서 찾지 못하면 이 경로를 사용합니다",
  "settings.pdfEngine": "PDF 엔진",
  "settings.pdfEngineAuto": "자동(typst 우선)",
  "settings.pdfEngineFromPlugin": "플러그인: {name}",
  "settings.pdfEngineFromPath": "PATH",
  "settings.hintNoPdfEngine": "PDF 엔진이 없어 PDF로 내보낼 수 없습니다",
  "settings.defaultExporter": "기본 내보내기 플러그인",
  "settings.defaultExporterNone": "플러그인 없음(pandoc 기본 스타일)",
  "settings.exporterBundled": "내장",
  "settings.pandocFound": "pandoc {version} — {path}",
  "settings.pandocMissing": "pandoc을 찾을 수 없습니다. Markdown만 내보낼 수 있습니다.",

  // ── 상태 배지 ──
  "settings.enabled": "켜짐",
  "settings.disabled": "꺼짐",
  "settings.modelReady": "모델 있음",
  "settings.modelMissing": "모델 없음",

  // ── 버튼 ──
  "settings.save": "저장",
  "settings.delete": "삭제",
  "settings.saveConfig": "설정 저장",

  // ── 참고 ──
  "settings.noteKeychain":
    "키는 시스템 키체인(Windows Credential Manager / macOS Keychain / Linux Secret Service)에 기록되며, 설정 파일과 데이터베이스 어디에도 평문으로 남지 않습니다.",

  // ---- 环境体检（0.9.0 从插件页移到设置页底部；0.12.0 加入 ffmpeg） ----
  "settings.environmentTitle": "환경 점검",
  "settings.environmentRecheck": "다시 검사",

  // ---- 清理存储空间（临时 / 缓存产物）----
  "settings.storageCleanup": "저장 공간 정리",
  "settings.storageBusyLabel": "정리 중…",
  "settings.storageBusy": "{n}개의 작업이 실행 중입니다. 끝난 뒤에 정리하세요.",
  "settings.storageNothing": "정리할 임시 파일이 없습니다.",
  "settings.storageConfirm": "약 {size}의 임시 파일을 삭제합니다(녹음과 문서는 건드리지 않습니다). 계속할까요?",
  "settings.storageDone": "정리 완료, {size}를 확보했습니다.",
  "settings.storageDonePartial": "{size}를 확보했고 {n}개 항목은 삭제하지 못했습니다.",
  "settings.storageCat.serverLogs": "로컬 임베딩 서버 로그",
  "settings.storageCat.asrProbe": "전사 테스트 오디오",
  "settings.storageCat.exportTmp": "내보내기 임시 폴더",
  "settings.storageCat.asrStage": "전사 중계 폴더",
  "settings.storageCat.chunks": "전사 분할 잔여물",
  "settings.environmentPdfEngine": "PDF 엔진",
  "settings.environmentCjkFont": "중국어 글꼴",
  "settings.environmentMic": "마이크",
  "settings.environmentMicUnavailable": "취득 불가",
  "settings.micNoSignal": "열리지만 소리 신호가 없음",
  "settings.environmentMicOpenSettings": "마이크 권한 설정 열기",
  "settings.environmentNotInstalled": "설치 안 됨",
  "settings.environmentNotDetected": "감지되지 않음",
  "settings.environmentFfmpegOptional": " (선택 사항 — 오디오 디코딩은 내장 디코더가 처리하므로 없어도 사용에 지장이 없습니다)",
  "settings.environmentFfmpegBroken": "파일은 있지만 실행할 수 없음",
  "settings.environmentPdfEngineRecommended": "(typst 권장)",
  "settings.environmentListSeparator": ", ",
  "settings.environmentNote": "pandoc은 GPL v2+ 라이선스라 설치 패키지에 포함하면 소스 제공 의무가 발생합니다. 그래서 사용자가 직접 설치하고 메인 프로그램은 감지와 호출만 담당합니다. 중국어 글꼴이 없으면 PDF의 중국어는 깨지는 것이 아니라**통째로 사라집니다**. 그래서 내보내기 전에 반드시 검사합니다.",
  "settings.pandocSourcePath": "(PATH에서)",
  "settings.pandocSourceConfigured": "(사용자 지정 경로)",
  "settings.pandocSourcePlugin": "(플러그인 내장)",

  // ---- 模型设置页：连通性自检与停用语义 ----
  "models.testAction": "연결 테스트",
  "models.testing": "테스트 중…",
  "models.testOk": "연결 정상",
  "models.testFail": "연결 실패",
  "models.asrDisabledHint": "비활성화하면 전사를 사용할 수 없습니다(로컬·원격 모두 실행되지 않음).",
  "models.llmDisabledHint": "비활성화하면 자동 정리는 건너뛰고 대기열에 넣지 않습니다. 직접 정리를 누르면 모델 설정에서 비활성화되었다는 안내가 표시됩니다.",
  "models.kbDisabledHint": "비활성화하면 지식 베이스 질문을 쓸 수 없습니다. 기존 인덱스 데이터는 유지됩니다.",
  "settings.recycleRetention": "휴지통 보관 기간",
  "settings.hintRecycleRetention": "삭제한 녹음/문서/회의록은 먼저 앱 휴지통으로 이동하며, 만료되거나 수동으로 비우면 OS 휴지통으로 이동합니다. 영구 삭제하지 않습니다.",
  "settings.recycleDays7": "7일(1주)",
  "settings.recycleDays30": "30일(1개월)",
  "settings.recycleDays90": "90일(분기)",
  "settings.languageSpanish": "Español",
  "settings.languageFrench": "Français",
  "settings.languageGerman": "Deutsch",
  "settings.languageRussian": "Русский",
  "settings.languagePortuguese": "Português",
  "settings.hintLanguageModels": "인터페이스 언어는 요약·다듬기·질문 응답의 출력 언어로도 사용됩니다. 로컬 SenseVoice는 중국어, 영어, 일본어, 한국어, 광둥어만 지원하며 다른 언어는 자동 감지로 전환됩니다. 로컬 임베딩 모델은 중국어 중심이므로 다른 언어의 지식베이스 검색 품질이 제한될 수 있습니다.",
};
