<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { api, formatDuration, type TranscriptSegment } from "../tauri";
  import { t } from "../i18n.svelte";

  let {
    recordingUuid,
    audioPath,
    segments = [],
    onTimeUpdate,
    autoplay = false,
  }: {
    recordingUuid: string;
    audioPath: string | null;
    segments?: TranscriptSegment[];
    onTimeUpdate?: (secs: number) => void;
    /** 挂载后立即开始播放（录音库「预览」按钮用） */
    autoplay?: boolean;
  } = $props();

  let audioEl: HTMLAudioElement | undefined = $state();
  let peaks = $state<number[]>([]);
  let duration = $state(0);
  let currentTime = $state(0);
  let playing = $state(false);
  let playbackRate = $state(1);
  let error = $state<string | null>(null);
  let canvas: HTMLCanvasElement | undefined = $state();
  /** 鼠标在波形上的相对位置（0..1）；null 表示不在波形上 */
  let hoverRatio = $state<number | null>(null);

  /** 悬停位置对应的时间，用于气泡显示 */
  const hoverTime = $derived(
    hoverRatio === null ? null : hoverRatio * Math.max(duration, 0),
  );

  /**
   * 原始绝对路径不能直接喂给 `<audio>`：WebView 不认 `E:\...`。
   * 走 Tauri 的 asset 协议；浏览器里预览（无 Tauri 运行时）时退回原路径，
   * 至少不会因为调用内部 API 抛错而白屏。
   */
  function toAssetUrl(path: string): string {
    try {
      return convertFileSrc(path);
    } catch {
      return path;
    }
  }

  const audioSrc = $derived(audioPath ? toAssetUrl(audioPath) : null);

  onMount(async () => {
    try {
      const wf = await api.recordingWaveform(recordingUuid, 600);
      peaks = wf.peaks;
      duration = wf.duration_secs;
      draw();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }

    // 「预览」入口要求点开即播。音频元素随组件挂载已就绪，
    // 这里等波形加载完再 play，失败按普通播放失败提示。
    if (autoplay && audioEl) {
      audioEl.play().catch((e) => {
        error = t("player.playbackFailed", { message: String(e) });
      });
    }
  });

  onDestroy(() => {
    audioEl?.pause();
  });

  /** 绘制波形总览（含播放进度与播放头） */
  function draw() {
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    if (peaks.length === 0) return;

    const barW = 2;
    const gap = 1;
    const count = Math.floor(w / (barW + gap));
    if (count <= 0) return;

    /*
     * 把**整段**音频压缩到可视宽度。
     *
     * 旧实现是 `start = peaks.length - count`，取的是 peaks 的尾部窗口：
     * 请求 600 个峰值、画布只能画 300 根柱子时，画出来的是音频**后半段**，
     * 而进度判断 `start + i < peaks.length * progress` 拿的是全长索引 ——
     * 两者对不上，已播/未播的分界几乎是随机位置，播放头也就无从谈起。
     */
    const step = peaks.length / count;
    const progress =
      duration > 0 ? Math.min(1, Math.max(0, currentTime / duration)) : 0;
    const playedBars = count * progress;

    // 主题色每帧只解析一次：旧实现每根柱子调用两次 getComputedStyle，
    // 600 根柱子一帧就是 1200 次样式解析，播放时肉眼可见掉帧。
    const style = getComputedStyle(document.documentElement);
    const accent = style.getPropertyValue("--brand-accent").trim() || "#7c6cf0";
    const headColor = style.getPropertyValue("--fg-base").trim() || "#111";

    // 已播/未播用同一色相 + 不同透明度区分：`--border-strong` 在 `--bg-base`
    // 上几乎没有对比度，看不出来播到哪。
    for (let i = 0; i < count; i++) {
      const from = Math.floor(i * step);
      const to = Math.max(from + 1, Math.floor((i + 1) * step));
      let p = 0;
      for (let k = from; k < to && k < peaks.length; k++) {
        if (peaks[k] > p) p = peaks[k];
      }
      const barH = Math.max(1, p * h * 0.82);
      const x = i * (barW + gap);
      const y = (h - barH) / 2;
      ctx.globalAlpha = i < playedBars ? 1 : 0.28;
      ctx.fillStyle = accent;
      ctx.fillRect(x, y, barW, barH);
    }
    ctx.globalAlpha = 1;

    // 悬停位置提示线（不改变播放位置，只指示会跳到哪）
    if (hoverRatio !== null) {
      const hx = Math.min(w - 1, Math.round(hoverRatio * w));
      ctx.globalAlpha = 0.45;
      ctx.fillStyle = accent;
      ctx.fillRect(hx, 0, 1, h);
      ctx.globalAlpha = 1;
    }

    // 播放头：竖线 + 顶部三角，位置严格对应已播区间右端
    const headX = Math.min(w - 2, Math.round(playedBars * (barW + gap)));
    ctx.fillStyle = headColor;
    ctx.fillRect(headX, 0, 2, h);
    ctx.beginPath();
    ctx.moveTo(headX - 3, 0);
    ctx.lineTo(headX + 5, 0);
    ctx.lineTo(headX + 1, 5);
    ctx.closePath();
    ctx.fill();
  }

  function onTimeUpdateInternal() {
    currentTime = audioEl?.currentTime ?? 0;
    draw();
    onTimeUpdate?.(currentTime);
  }

  function toggle() {
    if (!audioEl) return;
    if (playing) {
      audioEl.pause();
    } else {
      audioEl.play().catch((e) => {
        error = t("player.playbackFailed", { message: String(e) });
      });
    }
  }

  /** 点击波形跳转 */
  function seek(evt: MouseEvent) {
    if (!audioEl || !canvas || duration <= 0) return;
    const rect = canvas.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (evt.clientX - rect.left) / rect.width));
    audioEl.currentTime = ratio * duration;
    currentTime = audioEl.currentTime;
    draw();
  }

  /** 悬停：画一条指示线，告诉用户「点这里会跳到哪里」 */
  function onWavePointerMove(evt: PointerEvent) {
    if (!canvas || duration <= 0) return;
    const rect = canvas.getBoundingClientRect();
    hoverRatio = Math.max(0, Math.min(1, (evt.clientX - rect.left) / rect.width));
    draw();
  }

  function onWavePointerLeave() {
    hoverRatio = null;
    draw();
  }

  /**
   * 波形键盘操作：← / → 每次 5 秒，按住 Shift 为 1 秒，Home / End 到首尾。
   *
   * 波形带 `role="slider"`，读屏会把它当滑块播报；没有键盘处理时
   * 「可聚焦但按了没反应」比不给 tabindex 更糟。
   */
  function onWaveKeydown(evt: KeyboardEvent) {
    if (!audioEl || duration <= 0) return;
    const step = evt.shiftKey ? 1 : 5;
    let next: number;
    switch (evt.key) {
      case "ArrowLeft":
        next = audioEl.currentTime - step;
        break;
      case "ArrowRight":
        next = audioEl.currentTime + step;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = duration;
        break;
      default:
        return;
    }
    evt.preventDefault();
    audioEl.currentTime = Math.max(0, Math.min(duration, next));
    currentTime = audioEl.currentTime;
    draw();
  }

  /**
   * 波形接口拿不到时长时，用音频元数据兜底。
   *
   * 旧实现只信 `recordingWaveform` 返回的 `duration_secs`：接口失败时
   * 总时长恒为 0，进度条点击与键盘跳转全部失效，看起来像播放器坏了。
   */
  function syncDurationFromAudio() {
    const d = audioEl?.duration;
    if (duration <= 0 && d && Number.isFinite(d)) {
      duration = d;
      draw();
    }
  }

  function setRate(r: number) {
    playbackRate = r;
    if (audioEl) audioEl.playbackRate = r;
  }

  /** 跳到指定段落（逐句跳转） */
  function jumpTo(seg: TranscriptSegment) {
    if (!audioEl) return;
    audioEl.currentTime = seg.start_ms / 1000;
    currentTime = audioEl.currentTime;
    draw();
  }

  const RATES = [0.75, 1, 1.25, 1.5, 2];
</script>

<div class="player">
  {#if error}
    <div class="err">{error}</div>
  {/if}

  <div class="wave-wrap">
    <canvas
      bind:this={canvas}
      width="900"
      height="70"
      class="wave"
      onclick={seek}
      onpointermove={onWavePointerMove}
      onpointerleave={onWavePointerLeave}
      onkeydown={onWaveKeydown}
      role="slider"
      aria-label={t("player.waveformProgress")}
      aria-valuemin={0}
      aria-valuemax={Math.max(duration, 0)}
      aria-valuenow={currentTime}
      aria-valuetext={formatDuration(currentTime)}
      tabindex="0"
    ></canvas>
    {#if hoverTime !== null && duration > 0}
      <div
        class="hover-tip mono"
        style="left: {Math.min(96, Math.max(4, (hoverRatio ?? 0) * 100))}%"
      >
        {formatDuration(hoverTime)}
      </div>
    {/if}
  </div>

  <div class="controls">
    <button
      class="play-btn"
      onclick={toggle}
      disabled={!audioSrc}
      aria-label={playing ? t("player.pause") : t("player.play")}
    >
      {playing ? "⏸" : "▶"}
    </button>

    <span class="time mono">{formatDuration(currentTime)}</span>
    <span class="sep">/</span>
    <span class="time mono dim">{formatDuration(duration)}</span>

    <div class="spacer"></div>

    <div class="rates">
      {#each RATES as r (r)}
        <button
          class="tiny-btn"
          class:active={playbackRate === r}
          onclick={() => setRate(r)}
        >
          {r}×
        </button>
      {/each}
    </div>
  </div>

  {#if segments.length > 0}
    <div class="segments">
      {#each segments as s (s.idx)}
        <button class="seg" onclick={() => jumpTo(s)}>
          <span class="seg-time mono">{formatDuration(s.start_ms / 1000)}</span>
          {#if s.speaker_name || s.speaker}
            <span class="seg-speaker">{s.speaker_name ?? s.speaker}</span>
          {/if}
          <span class="seg-text">{s.text}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if audioSrc}
    <!-- svelte-ignore a11y_media_has_caption -->
    <audio
      bind:this={audioEl}
      src={audioSrc}
      preload="metadata"
      onloadedmetadata={syncDurationFromAudio}
      ondurationchange={syncDurationFromAudio}
      ontimeupdate={onTimeUpdateInternal}
      onplay={() => (playing = true)}
      onpause={() => (playing = false)}
      onended={() => (playing = false)}
    ></audio>
  {/if}
</div>

<style>
  .player {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .err {
    padding: var(--space-2);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }

  .wave-wrap {
    position: relative;
  }

  .wave {
    width: 100%;
    height: 70px;
    background: var(--bg-base);
    border-radius: var(--radius-md);
    cursor: pointer;
    display: block;
  }

  .hover-tip {
    position: absolute;
    top: -2px;
    transform: translateX(-50%);
    padding: 1px 5px;
    border-radius: var(--radius-sm);
    background: var(--bg-elevated);
    border: 1px solid var(--border-base);
    color: var(--fg-base);
    font-size: 10px;
    pointer-events: none;
    white-space: nowrap;
  }

  /* `mono` 也需要在本组件里定义：样式是按组件作用域编译的，
     类名写在这里才生效，靠页面那份拿不到 */
  .mono {
    font-family: var(--font-mono);
  }

  .wave:focus-visible {
    outline: 2px solid var(--brand-accent);
    outline-offset: 2px;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .spacer {
    flex: 1;
  }

  .play-btn {
    width: 36px;
    height: 36px;
    border: none;
    border-radius: 50%;
    background: var(--brand-accent);
    color: var(--fg-on-accent);
    font-size: 14px;
  }

  .play-btn:disabled {
    opacity: 0.4;
  }

  .time {
    font-size: 12px;
  }

  .dim {
    color: var(--fg-subtle);
  }

  .sep {
    color: var(--fg-subtle);
  }

  .rates {
    display: flex;
    gap: 2px;
  }

  .segments {
    max-height: 220px;
    overflow-y: auto;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
  }

  .seg {
    display: flex;
    gap: var(--space-2);
    width: 100%;
    text-align: left;
    padding: var(--space-1) var(--space-3);
    border: none;
    border-bottom: 1px solid var(--border-base);
    background: transparent;
    color: inherit;
    font-size: 12px;
  }

  .seg:hover {
    background: var(--bg-hover);
  }

  .seg-time {
    color: var(--fg-subtle);
    flex-shrink: 0;
  }

  .seg-speaker {
    color: var(--brand-accent);
    flex-shrink: 0;
    font-weight: 500;
  }

  .seg-text {
    color: var(--fg-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
