// 플레이어 컴포넌트(Player.svelte)의 UI 문구 —— 한국어
//
// 재생/일시정지 버튼의 표시 기호(⏸ / ▶)는 번역하지 않고 접근성 레이블만 번역합니다.
// `player.playbackFailed`에는 `{message}` 자리표시자가 들어 있습니다.
export const player: Record<string, string> = {
  // ── 재생 제어 ──
  "player.play": "재생",
  "player.pause": "일시정지",

  // ── 파형 ──
  "player.waveformProgress": "파형 재생 위치",

  // ── 오류 ──
  "player.playbackFailed": "재생에 실패했습니다: {message}",
};
