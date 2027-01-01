// 플러그인 페이지의 UI 문구 —— 한국어
//
// 기술 용어(`pandoc` / `whisper-cli` / `sqlite-vec` / `MANIFEST` 등)는
// 각 언어에서 그대로 두고 번역하지 않습니다.
export const plugins: Record<string, string> = {
  // ── 패널 제목 ──
  "plugins.localAsrTitle": "로컬 ASR 플러그인",
  "plugins.localEmbeddingTitle": "로컬 임베딩 플러그인",
  "plugins.exporterTitle": "내보내기 플러그인(pandoc)",

  // ── 동작 ──
  "plugins.refresh": "새로 고침",

  // ── 로컬 ASR ──
  "plugins.localAsrEmpty": "아직 로컬 ASR 플러그인을 설치하지 않았습니다.",
  // 바로 뒤에 내려받기 링크가 이어지므로 콜론 뒤 공백까지 문자열에 포함합니다.
  "plugins.localAsrStepDownloadPrefix": "다운로드 위치: ",
  "plugins.localAsrStepDownloadLink": "whisper.cpp Releases",
  "plugins.localAsrStepDownloadSuffix":
    "에서 사용 중인 플랫폼용 압축 파일을 내려받으세요(Windows x64 약 8MB, Linux x64 약 10MB)",
  "plugins.localAsrStepExtract": "{path}에 압축을 푸세요 (프로그램 디렉터리 또는 데이터 디렉터리 모두 검사하며, 프로그램 디렉터리가 우선)",
  "plugins.localAsrStepModel":
    "모델({model} 등, 약 148MB)을 내려받아 플러그인 디렉터리 안의 {modelsDir}에 넣으세요",
  "plugins.localAsrStepManifest":
    "같은 디렉터리에 {manifest}을 놓고 {exampleDir}을 참고하세요",
  "plugins.localAsrNote":
    "메인 프로그램은 whisper 바이너리와 모델을 포함하지 않습니다. 모델 용량이 크고 whisper.cpp는 MIT 라이선스여도 빌드된 배포물은 직접 받아야 합니다. 플러그인은 별도 프로세스로 호출하므로 오류가 나도 메인 프로그램에는 영향이 없습니다.",

  // ── 로컬 임베딩 플러그인 ──
  "plugins.localEmbeddingEmpty": "아직 로컬 임베딩 플러그인을 설치하지 않았습니다.",
  "plugins.localEmbeddingStepDownloadPrefix": "다운로드 위치: ",
  "plugins.localEmbeddingStepDownloadLink": "llama.cpp Releases",
  "plugins.localEmbeddingStepDownloadSuffix":
    "에서 사용 중인 플랫폼용 압축 파일을 내려받으세요(Windows는 DLL이 포함된 win-x64 패키지를 고르고, 압축을 푼 뒤 DLL을 실행 파일과 같은 위치에 두어야 합니다)",
  "plugins.localEmbeddingStepExtract": "{path}에 압축을 푸세요 (프로그램 디렉터리 또는 데이터 디렉터리 모두 검사하며, 프로그램 디렉터리가 우선)",
  "plugins.localEmbeddingStepModel": "GGUF 모델을 플러그인 디렉터리 안의 {modelsDir}에 넣으세요",
  "plugins.localEmbeddingStepManifest":
    "같은 디렉터리에 {manifest}을 놓고 {exampleDir}을 참고하세요",
  "plugins.localEmbeddingNote":
    "메인 프로그램은 llama.cpp와 GGUF 모델을 포함하지 않습니다(모델은 수백 MB에 이릅니다). 플러그인은 별도 프로세스로 호출하므로 오류가 나도 메인 프로그램에는 영향이 없습니다. Windows에서는 플러그인 경로를 영문으로 유지하세요. llama.cpp는 비 ASCII 문자가 포함된 경로를 열지 못할 수 있습니다.",

  // ── 내보내기: pandoc 필수 ──
  "plugins.pandocMissingBadge": "미설치",
  "plugins.envChecking": "내보내기 환경 확인 중…",
  "plugins.envProbeFailed": "환경 확인 실패",
  "plugins.envRetry": "다시 확인",
  "plugins.envProbeTimeout": "내보내기 환경 확인 시간이 초과되었습니다. 다시 시도하세요.",
  "plugins.pluginListTimeout": "플러그인 목록을 불러오는 시간이 초과되었습니다. 다시 시도하세요.",
  "plugins.pandocMissingHint":
    "내보내기 플러그인은 pandoc용 Lua 스타일 필터입니다. pandoc이 없으면 내보낼 수 없습니다.",
  "plugins.pandocInstallLink": "pandoc 설치 안내",
  "plugins.exporterEmpty": "사용할 수 있는 내보내기 플러그인이 아직 없습니다.",
  "plugins.exporterStepPandocPrefix": "먼저",
  "plugins.exporterStepPandocLink": "pandoc(≥ 3.0)",
  "plugins.exporterStepPandocSuffix":
    "을 설치하세요: Windows는 winget install JohnMacFarlane.Pandoc 또는 공식 설치 파일, macOS는 brew install pandoc, Linux는 apt / dnf / pacman.",
  "plugins.exporterStepExtract":
    "내보내기 플러그인 폴더를 {path}에 둡니다(프로그램 폴더와 데이터 폴더를 모두 검색합니다)",
  "plugins.exporterStepReference":
    "폴더에 manifest.json과 filter.lua가 필요합니다. 템플릿은 {exampleDir}를 참고하세요",
  "plugins.exporterStepPdf":
    "PDF 내보내기에는 pandoc의 PDF 엔진(typst 권장)과 시스템 CJK 폰트도 필요합니다. 폰트가 없으면 PDF의 중국어가 통째로 사라집니다",
  "plugins.exporterNote":
    "메인 프로그램은 pandoc을 포함하지 않습니다. pandoc은 GPL v2+ 라이선스라 포함하면 소스 제공 의무가 생기기 때문입니다. 플러그인 자체는 스타일 필터일 뿐이며, pandoc을 설치한 뒤 '새로고침'만 누르면 되고 재시작은 필요 없습니다.",

  // ── 표 열 ──
  "plugins.columnName": "이름",
  "plugins.columnSource": "출처",
  "plugins.columnVersion": "버전",
  "plugins.columnType": "유형",
  "plugins.columnCapabilities": "기능",
  "plugins.columnModelId": "모델 식별자",
  "plugins.columnDimension": "차원",
  "plugins.columnSupportedFormats": "지원 형식",
  "plugins.columnDescription": "설명",
  "plugins.columnStatus": "상태",
  "plugins.columnRuntime": "런타임",
  "plugins.columnLanguages": "언어 그룹",

  // ── 로컬 OCR 플러그인: 목록, 빈 상태, 이미지 한 장 체험 ──
  "plugins.localOcrTitle": "로컬 OCR 플러그인",
  "plugins.localOcrEmpty": "아직 설치된 로컬 OCR 플러그인이 없습니다.",
  "plugins.localOcrStepExtract":
    "OCR 플러그인 패키지를 {path}에 압축 해제하세요(프로그램 디렉터리 또는 데이터 디렉터리 어디든 가능하며 둘 다 검색되고 프로그램 디렉터리가 우선).",
  "plugins.localOcrStepManifest":
    "플러그인 디렉터리에 {manifest}, 언어 설정, 모델이 필요합니다. 참고: {exampleDir}",
  "plugins.localOcrNote":
    "본 프로그램은 OCR 엔진을 번들하지 않습니다. PaddleOCR-json은 별도 자식 프로세스로 실행되므로 충돌해도 본 프로그램에 영향을 주지 않습니다. 첫 버전은 Windows x64만 지원하며 AVX 등급 CPU가 필요합니다(오래된 Pentium / Celeron / Atom은 보장되지 않음). 문서 라이브러리 PDF 스캔에는 아직 연결되지 않았고, 체험 인식 결과는 라이브러리에 저장되지 않습니다.",
  "plugins.ocrTrialTitle": "인식 체험",
  "plugins.ocrTrialHint": "로컬 이미지 한 장을 선택해 체험해 보세요. 결과는 라이브러리에 저장되지 않습니다.",
  "plugins.ocrPluginLabel": "플러그인",
  "plugins.ocrLanguageLabel": "인식 언어",
  "plugins.ocrPickImage": "이미지 선택",
  "plugins.ocrNoImage": "선택한 이미지 없음",
  "plugins.ocrRecognize": "인식",
  "plugins.ocrRecognizing": "인식 중…",
  "plugins.ocrSelectImageFirst": "먼저 이미지를 선택하세요.",
  "plugins.ocrNoUsablePlugin":
    "사용할 수 있는 OCR 플러그인이 없습니다: 실행 파일, 모델 설정, 런타임을 확인하세요.",
  "plugins.ocrImageFilterName": "이미지",
  "plugins.ocrResultTitle": "인식 결과",
  "plugins.ocrEmptyResult": "인식된 글자가 없습니다.",
  "plugins.ocrElapsed": "소요 시간 {ms} ms",
  "plugins.ocrLineMeta": "{index}번째 줄 · 점수 {score}",
  "plugins.ocrLineBox": "좌표 {box}",
  "plugins.ocrLanguageChinese": "중국어 간체",
  "plugins.ocrLanguageChineseCht": "중국어 번체",
  "plugins.ocrLanguageEnglish": "영어",
  "plugins.ocrLanguageJapanese": "일본어",
  "plugins.ocrLanguageKorean": "한국어",
  "plugins.ocrLanguageCyrillic": "키릴 문자",

  // ── PDF 엔진 플러그인(Pandoc --pdf-engine 런타임) ──
  "plugins.localPdfEngineTitle": "PDF 엔진 플러그인",
  "plugins.localPdfEngineEmpty": "아직 설치된 PDF 엔진 플러그인이 없습니다.",
  "plugins.localPdfEngineStepExtract":
    "PDF 엔진 플러그인 패키지를 {path}에 압축 해제하세요(프로그램 디렉터리와 데이터 디렉터리를 모두 스캔하며 프로그램 디렉터리가 우선합니다)",
  "plugins.localPdfEngineStepManifest":
    "플러그인 디렉터리에 {manifest}를 두세요: type은 pandoc-pdf-engine, pandoc_engine은 정규 엔진 키(첫 버전은 typst 지원), entry는 실행 파일을 가리켜야 합니다. 참고: {exampleDir}",
  "plugins.localPdfEngineNote":
    "본 프로그램은 PDF 엔진을 번들하지 않습니다: 첫 버전은 Typst를 지원합니다(시스템에 설치하거나 런타임을 포함한 통합 패키지를 사용). 플러그인은 PATH의 같은 이름 엔진보다 우선합니다. 여러 플러그인이 같은 엔진을 선언하면 스캔 순서로 고르지 않고 충돌을 명시적으로 보고합니다. 통합 패키지도 시스템 CJK 글꼴을 사용합니다.",

  // ── Plugin source ──
  "plugins.sourceBundled": "앱 동봉",
  "plugins.sourceUser": "사용자",

  // ── 런타임 제공 방식(플러그인 패키지와 런타임 분리) ──
  "plugins.runtimeSystem": "시스템 환경",
  "plugins.runtimeBundled": "통합 패키지",
  "plugins.runtimeSystemHint":
    "시스템에 설치된 프로그램(PATH의 whisper-cli / pandoc)을 호출합니다. 기본 최소 패키지",
  "plugins.runtimeBundledHint":
    "런타임을 플러그인 패키지에 포함합니다. 시스템 설치가 필요 없는 플러스 패키지",

  // ── 상태 ──
  "plugins.statusReady": "사용 가능",
  "plugins.statusExecutableMissing": "실행 파일 없음",
  "plugins.statusModelMissing": "모델 없음",
  "plugins.statusPandocMissing": "pandoc 없음",
  "plugins.columnPdfEngineKey": "엔진 키",
  "plugins.columnEntry": "항목",

  // ── 환경 점검 ──

};
