// Player component (Player.svelte) UI strings —— French
//
// Notes:
// - The visible play/pause symbols (⏸ / ▶) are not translated, only their
//   accessible labels.
// - `player.playbackFailed` carries a `{message}` placeholder that is filled
//   with the underlying error message at runtime.
export const player: Record<string, string> = {
  // ── Playback control ──
  "player.play": "Lire",
  "player.pause": "Pause",

  // ── Waveform ──
  "player.waveformProgress": "Progression de la forme d'onde",

  // ── Errors ──
  "player.playbackFailed": "Échec de la lecture : {message}",
};
