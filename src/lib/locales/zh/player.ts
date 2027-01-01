// 播放器组件（Player.svelte）的界面文案 —— 简体中文
//
// 说明：
// - 播放/暂停按钮的可见符号（⏸ / ▶）不翻译，只译其无障碍标签。
// - `player.playbackFailed` 里带 `{message}` 插值，运行时填入底层错误信息。
export const player: Record<string, string> = {
  // ── 播放控制 ──
  "player.play": "播放",
  "player.pause": "暂停",

  // ── 波形 ──
  "player.waveformProgress": "波形进度",

  // ── 错误提示 ──
  "player.playbackFailed": "播放失败: {message}",
};
