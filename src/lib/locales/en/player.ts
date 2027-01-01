// Player component (Player.svelte) UI strings —— English
//
// Notes:
// - The visible play/pause symbols (⏸ / ▶) are not translated, only their
//   accessible labels.
// - `player.playbackFailed` carries a `{message}` placeholder that is filled
//   with the underlying error message at runtime.
export const player: Record<string, string> = {
  // ── Playback control ──
  "player.play": "Play",
  "player.pause": "Pause",

  // ── Waveform ──
  "player.waveformProgress": "Waveform progress",

  // ── Errors ──
  "player.playbackFailed": "Playback failed: {message}",
};
