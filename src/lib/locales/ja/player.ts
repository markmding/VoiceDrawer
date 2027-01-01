// プレイヤーコンポーネント（Player.svelte）のUI文言 —— 日本語
//
// 再生/一時停止ボタンの可視記号（⏸ / ▶）は翻訳せず、代替テキストのみ翻訳します。
// `player.playbackFailed` は `{message}` の差し替え Placeholder を含みます。
export const player: Record<string, string> = {
  // ── 再生制御 ──
  "player.play": "再生",
  "player.pause": "一時停止",

  // ── 波形 ──
  "player.waveformProgress": "波形上の再生位置",

  // ── エラー表示 ──
  "player.playbackFailed": "再生に失敗しました: {message}",
};
