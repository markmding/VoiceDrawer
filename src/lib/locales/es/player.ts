// Player component (Player.svelte) UI strings —— Spanish
//
// Notes:
// - The visible play/pause symbols (⏸ / ▶) are not translated, only their
//   accessible labels.
// - `player.playbackFailed` carries a `{message}` placeholder that is filled
//   with the underlying error message at runtime.
export const player: Record<string, string> = {
  // ── Playback control ──
  "player.play": "Reproducir",
  "player.pause": "Pausar",

  // ── Waveform ──
  "player.waveformProgress": "Progreso de la forma de onda",

  // ── Errors ──
  "player.playbackFailed": "Error de reproducción: {message}",
};
