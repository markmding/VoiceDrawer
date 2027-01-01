<script module lang="ts">
  // 模块作用域与组件作用域的同名 import 会冲突（svelte-check 报 duplicate
  // identifier），所以这里用别名引入同一类型。
  import type { CaptureProbe as ProbeResult } from "../lib/tauri";

  /**
   * 采集自检结果缓存（模块级：跨页面挂载保留）。
   *
   * 自检会**真的打开一次麦克风**再释放，代价不低，且可能触发系统输入提示音。
   * 每进一次页面就跑一次既慢又吵，所以缓存 1 小时；用户手动点「自检」时
   * 强制绕过缓存刷新。缓存 key 用设备名（换设备即失效）。
   */
  const PROBE_TTL_MS = 60 * 60 * 1000;

  let probeCache: { key: string; result: ProbeResult; at: number } | null = null;

  /** 读缓存；过期 / 换设备 / 没跑过都返回 null */
  export function readProbeCache(key: string): ProbeResult | null {
    if (!probeCache || probeCache.key !== key) return null;
    if (Date.now() - probeCache.at > PROBE_TTL_MS) return null;
    return probeCache.result;
  }

  /** 只缓存**成功**的结果：失败要留给下次自动重试，不能被缓存钉住一小时 */
  function writeProbeCache(key: string, result: ProbeResult): void {
    if (!result.ok) return;
    probeCache = { key, result, at: Date.now() };
  }
</script>

<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import {
    api,
    events,
    formatDuration,
    type CaptureError,
    type CaptureProbe,
    type CaptureSnapshot,
    type KwsStatus,
  } from "../lib/tauri";
  import {
    cacheHub,
    configCache,
    recordCache,
    ensureFresh,
    touch,
  } from "../lib/cache-hub.svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { t } from "../lib/i18n.svelte";
  import { captureErrorAdvice, errorText } from "../lib/capture-error";

  let snapshot = $state<CaptureSnapshot>({
    state: "idle",
    elapsed_secs: 0,
    level: 0,
    peaks: [],
    device_sample_rate: 0,
    target_sample_rate: 16000,
    device_name: null,
    requested_device: null,
    last_error: null,
  });
  // 设备列表走模块级缓存：进入即有内容，避免下拉框闪空、误报「设备缺失」
  const devices = $derived(recordCache.devices);
  /** 选中的设备名；空串表示跟随系统默认设备 */
  let selectedDevice = $state<string>("");
  /**
   * 录音交互模式。
   *
   * 只有「怎么开始/结束」这一层是模式；口令是**叠加**在任意模式之上的
   * 自驱动能力（喊「开始」/「结束」直接驱动录音），不再单列为第三种模式 ——
   * 原来的「口令唤醒」模式与「口令监听」按钮功能重叠，是同一个东西的两个入口。
   */
  let mode = $state<"click" | "press">("click");
  /** 采集失败详情（带后端给的分类） */
  let captureError = $state<CaptureError | null>(null);
  /** 设备枚举失败的原因 */
  let deviceListError = $state<string | null>(null);
  /** 自检结果 */
  let probe = $state<CaptureProbe | null>(null);
  let testing = $state(false);
  let busy = $state(false);
  let kws = $state<KwsStatus | null>(null);
  /** 最近的口令命中 */
  let lastHit = $state<string | null>(null);
  /** 口令动作的反馈（生效 / 未生效及原因） */
  let kwsFeedback = $state<{ action: string; applied: boolean; reason: string | null } | null>(
    null,
  );
  /** 设置里是否开启了口令唤醒 —— 没开就不显示口令入口 */
  let kwsEnabled = $state(false);
  /** 口令命中时的行为（来自配置；进入页面时读取，改完设置再回来即生效） */
  let kwsPlaySound = $state(false);
  let kwsShowPopup = $state(false);
  /** 录音参数：超长自动停止、持续静音提示 */
  let maxDurationSecs = $state(4 * 3600);
  let silenceWarnSecs = $state(10);
  let silenceThreshold = $state(0.001);
  /** 连续静音累计秒数（100ms 轮询累计） */
  let silentSecs = 0;
  let silenceWarned = $state(false);
  /** 本次录音是否已因超长自动停止（避免重复触发） */
  let maxDurationStop = $state(false);
  /** 全局快捷键插入静默标记的反馈 */
  let silenceFeedback = $state<{ ok: boolean; seconds: number } | null>(null);
  /** 空闲态降频计数：100ms 定时器每 10 次才真正查一次后端 */
  let pollTick = 0;
  let unlisten: (() => void) | undefined;
  /** 组件已销毁：异步 onMount 的各段 await 之后要短路，不再创建定时器/监听器。 */
  let destroyed = false;

  let timer: number | undefined;
  let kwsTimer: number | undefined;
  let canvas: HTMLCanvasElement | undefined = $state();
  let pressTimer: number | undefined;
  /** 本次按住发起的录音的启动过程 —— 松开时等它落地再决定要不要停 */
  let pressStart: Promise<boolean> | null = null;

  const isRecording = $derived(snapshot.state === "recording");
  /** 口令引擎是否已加载（后端状态为准，不用本地标志 —— 引擎可能自己被卸掉） */
  const kwsOn = $derived(!!kws?.loaded);
  /** 正在等口令（引擎在跑但没在录音） */
  const isListening = $derived(kwsOn && !isRecording);

  /**
   * 其他页面 `touch("recordings")`（扫描入库、删除、转写）后，本页自动刷新
   * 设备列表。只订阅 recordings：录音状态由 100ms 轮询负责，不需要事件。
   */
  $effect(() => {
    if (cacheHub.dirty["recordings"]) void ensureFresh("recordings");
  });

  /** 配置里选过、但现在枚举不到的设备（拔了或改过名） */
  const configuredDeviceMissing = $derived(
    selectedDevice !== "" && !devices.some((d) => d.name === selectedDevice),
  );

  /** 后端退回了默认设备：配置的设备与实际打开的不一致 */
  const fellBack = $derived(
    !!snapshot.requested_device &&
      !!snapshot.device_name &&
      snapshot.requested_device !== snapshot.device_name,
  );

  /** 录音状态 100ms 定时器（空闲时 pollStatus 自身降到 1 秒一次） */
  function startPollTimer() {
    if (timer !== undefined) return;
    timer = window.setInterval(() => {
      if (!destroyed && !document.hidden) void pollStatus();
    }, 100);
  }

  function stopPollTimer() {
    if (timer !== undefined) {
      clearInterval(timer);
      timer = undefined;
    }
  }

  /** 口令 1 秒轮询只在可见 + 已启用 + 引擎已加载时运行 */
  function startKwsTimer() {
    if (kwsTimer !== undefined || !kwsEnabled || !kws?.loaded) return;
    kwsTimer = window.setInterval(() => {
      if (!destroyed && !document.hidden && kwsEnabled && kws?.loaded) void refreshKws();
    }, 1000);
  }

  function stopKwsTimer() {
    if (kwsTimer !== undefined) {
      clearInterval(kwsTimer);
      kwsTimer = undefined;
    }
  }

  function syncTimers() {
    if (destroyed || document.hidden) {
      stopPollTimer();
      stopKwsTimer();
      return;
    }
    startPollTimer();
    if (kwsEnabled && kws?.loaded) startKwsTimer();
    else stopKwsTimer();
  }

  /** 页面隐藏：停掉两组定时器；恢复可见：同步唤醒并立即补一次状态 */
  function onVisibilityChange() {
    if (destroyed) return;
    syncTimers();
    if (document.hidden) return;
    // 隐藏期间没跑 100ms tick：把空闲降频计数清零，保证这次恢复立刻真正查一次后端
    pollTick = 0;
    void pollStatus();
    if (kwsEnabled && kws?.loaded) void refreshKws();
  }

  onMount(async () => {
    // 定时器**同步创建**并在回调里用 destroyed 短路：若先 await 再建，用户在首屏
    // 加载完成前离开时，onDestroy 拿到的还是 undefined，这个 100ms 轮询 / 1 秒
    // KWS 轮询就永远清理不掉（每提前离开一次泄漏一组 timer + IPC）。
    document.addEventListener("visibilitychange", onVisibilityChange);
    syncTimers();

    await loadConfiguredDevice();
    if (destroyed) return;
    // 设备列表只在录音页按需枚举（不再混在录音库列表刷新里）。
    await refreshDevices();
    if (destroyed) return;
    // 刷新录音库/文稿/标签缓存（设备列表已在上方单独按需刷新）。
    try {
      await ensureFresh("recordings");
    } catch (e) {
      deviceListError = errorText(e);
    }
    if (destroyed) return;
    await pollStatus();
    if (destroyed) return;
    // 进页面自动自检一次：命中 1 小时缓存时是零开销的（不会开麦克风）
    void runSelfTest();

    // 事件监听要 await 注册：如果等待期间组件已销毁，注册成功后必须立即退订，
    // 不能把全局回调留给一个已经不存在的页面。
    const offs: (() => void)[] = [];
    const remember = (off: (() => void) | undefined): boolean => {
      if (destroyed) {
        off?.();
        for (const prev of offs.splice(0)) prev();
        return false;
      }
      if (off) {
        offs.push(off);
        // 每登记一个就立刻更新 unlisten：若在等下一个监听期间被销毁，
        // onDestroy 仍能退订已经注册成功的监听。
        unlisten = () => {
          for (const o of offs.splice(0)) o();
        };
      }
      return true;
    };
    if (destroyed) return;
    // 监听口令命中事件
    const un = await events.onKeywordHit((p) => {
      lastHit = p.keyword;
      setTimeout(() => (lastHit = null), 3000);
      // 唤醒词命中：按设置播放提示音 / 把隐藏的主窗口拉回来。
      // 命令词（开始/结束…）不重复提示，避免一句话响两次。
      if (p.kind === "wake") {
        if (kwsPlaySound) playBeep();
        if (kwsShowPopup) void revealMainWindow();
      }
    });
    if (!remember(un)) return;

    // 口令动作的执行结果：生效了刷新界面，没生效要告诉用户为什么
    const unAction = await events.onKwsAction((p) => {
      kwsFeedback = p;
      setTimeout(() => {
        if (kwsFeedback === p) kwsFeedback = null;
      }, 4000);
    });
    if (!remember(unAction)) return;

    // 全局快捷键打静默标记的结果：成功 / 不在录音中都要在界面上说清楚
    const unSilence = await events.onSilenceMarked((p) => {
      const item = { ok: p.ok, seconds: p.seconds };
      silenceFeedback = item;
      setTimeout(() => {
        // 按对象身份判断：连续按两次时，前一次的定时器不能把新提示清掉
        if (silenceFeedback === item) silenceFeedback = null;
      }, 4000);
    });
    if (!remember(unSilence)) return;

    await refreshKws();
  });

  /** 从配置里读回用户上次选的设备（否则下拉框永远只显示「系统默认」） */
  async function loadConfiguredDevice() {
    try {
      const cfg = await api.getConfig();
      selectedDevice = cfg.recording.input_device ?? "";
      kwsEnabled = cfg.kws.enabled;
      kwsPlaySound = cfg.kws.play_sound;
      kwsShowPopup = cfg.kws.show_popup;
      maxDurationSecs = cfg.recording.max_duration_secs;
      silenceWarnSecs = cfg.recording.silence_warn_secs;
      silenceThreshold = cfg.recording.silence_threshold;
    } catch {
      selectedDevice = "";
    }
  }

  onDestroy(() => {
    destroyed = true;
    document.removeEventListener("visibilitychange", onVisibilityChange);
    stopPollTimer();
    stopKwsTimer();
    if (pressTimer) clearTimeout(pressTimer);
    unlisten?.();
  });

  async function refreshKws() {
    try {
      kws = await api.kwsStatus();
    } catch {
      kws = null;
    }
    // 引擎被加载/卸载后按需启停 1 秒轮询（未启用或未加载时不空转）
    if (!destroyed) syncTimers();
  }

  /**
   * 重新枚举输入设备。
   *
   * 枚举失败时把原因显示出来 —— 列表为空和「读取失败」是两回事，
   * 静默清空会让用户以为机器上没有麦克风。
   */
  async function refreshDevices() {
    deviceListError = null;
    try {
      recordCache.devices = await api.listInputDevices();
    } catch (e) {
      deviceListError = errorText(e);
    }
  }

  /** 下拉框当前选择对应的设备名（空串 → 跟随系统默认） */
  function targetDevice(): string | null {
    return selectedDevice === "" ? null : selectedDevice;
  }

  async function onDeviceChange() {
    try {
      const cfg = await api.getConfig();
      cfg.recording.input_device = targetDevice();
      await api.setConfig(cfg);
      // 同步共享缓存，否则设置页 / 模型页会按旧快照把设备选择写回去
      configCache.config = cfg;
      touch("config");
      probe = null;
      captureError = null;
    } catch (e) {
      captureError = { kind: "other", message: errorText(e) };
    }
  }

  async function pollStatus() {
    // 100ms 轮询只服务于录音中的电平 / 波形。空闲时每秒问一次足够，
    // 否则页面挂着不动也在持续打 IPC（审计 P2-5）。
    if (snapshot.state !== "recording") {
      pollTick = (pollTick + 1) % 10;
      if (pollTick !== 0) return;
    }
    try {
      snapshot = await api.recordingStatus();
      trackSilenceAndDuration();
      drawWaveform();
    } catch {
      /* 后端未就绪时忽略 */
    }
  }

  /**
   * 录音中的静音 / 超长检查。
   *
   * 轮询间隔 100ms，所以静音计时按 0.1 秒累计。阈值与时长来自配置；
   * 只在录音态累计，停止/暂停后清零，下一段录音重新算。
   */
  function trackSilenceAndDuration() {
    if (snapshot.state !== "recording") {
      silentSecs = 0;
      silenceWarned = false;
      // `maxDurationStop` 不在这里清：停止后要让「已自动停止」的提示留在界面上，
      // 下一次录音开始时才复位（见 `startRecording`）。
      return;
    }

    if (snapshot.level < silenceThreshold) silentSecs += 0.1;
    else silentSecs = 0;

    if (!silenceWarned && silenceWarnSecs > 0 && silentSecs >= silenceWarnSecs) {
      silenceWarned = true;
    }

    if (!maxDurationStop && maxDurationSecs > 0 && snapshot.elapsed_secs >= maxDurationSecs) {
      maxDurationStop = true;
      void stopRecording();
    }
  }

  /** 唤醒提示音：用 Web Audio 合成一声短音，不依赖任何音频文件 */
  function playBeep() {
    try {
      const Ctor =
        window.AudioContext ??
        (window as unknown as { webkitAudioContext?: typeof AudioContext })
          .webkitAudioContext;
      if (!Ctor) return;
      const ctx = new Ctor();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.value = 880;
      gain.gain.setValueAtTime(0.08, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.18);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.2);
      osc.onended = () => void ctx.close();
    } catch {
      // 浏览器策略可能不允许无手势的音频；听不到提示音不算致命错误
    }
  }

  /** 口令命中时把隐藏到托盘的主窗口拉回来（show_popup 设置） */
  async function revealMainWindow() {
    try {
      const win = getCurrentWindow();
      if (!(await win.isVisible())) {
        await win.show();
        await win.unminimize();
        await win.setFocus();
      }
    } catch {
      // 非 Tauri 运行时（纯 vite dev）没有窗口 API
    }
  }

  /** 绘制波形 */
  function drawWaveform() {
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    // 中线
    ctx.strokeStyle = "rgba(128,128,128,0.25)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, h / 2);
    ctx.lineTo(w, h / 2);
    ctx.stroke();

    const peaks = snapshot.peaks;
    if (peaks.length === 0) return;

    const barW = 3;
    const gap = 1;
    const count = Math.floor(w / (barW + gap));
    const start = Math.max(0, peaks.length - count);

    ctx.fillStyle = isRecording
      ? getComputedStyle(document.documentElement).getPropertyValue("--record-active")
      : getComputedStyle(document.documentElement).getPropertyValue("--brand-accent");

    for (let i = 0; i < count; i++) {
      const p = peaks[start + i] ?? 0;
      const barH = Math.max(1, p * h * 0.9);
      const x = i * (barW + gap);
      const y = (h - barH) / 2;
      ctx.fillRect(x, y, barW, barH);
    }
  }

  /** 记下失败原因（尽量带上后端给的分类） */
  function fail(e: unknown) {
    const kind = (e as { kind?: string } | null)?.kind;
    captureError = { kind: kind as CaptureError["kind"], message: errorText(e) };
  }

  /**
   * 开始录音。
   *
   * `recording_start` 失败必须**真的中止**：之前这里吞掉了错误继续调
   * `recording_begin`，于是界面最后显示的是「采集尚未启动」，把真正的
   * 原因（比如权限被拒）盖掉了。
   *
   * 返回是否真的开录成功 —— 按住录音的「松开」要靠它判断该不该停。
   */
  async function startRecording(): Promise<boolean> {
    if (busy) return false;
    busy = true;
    captureError = null;
    probe = null;
    // 新一段录音从干净的计数开始，上一段的「已自动停止」提示也随之消失
    silentSecs = 0;
    silenceWarned = false;
    maxDurationStop = false;
    try {
      await api.recordingStart();
      await api.recordingBegin();
      return true;
    } catch (e) {
      fail(e);
      return false;
    } finally {
      busy = false;
    }
  }

  async function stopRecording() {
    captureError = null;
    try {
      await api.recordingEnd();
      // 录音入库 + 可能自动入队转写：其他已挂载页面要能看到新录音 / 新任务
      touch("recordings", "tasks");
    } catch (e) {
      fail(e);
    }
  }

  /** 按住录音：按下开始，松开停止 */
  async function onPressStart() {
    if (mode !== "press") return;
    // 已经有人在录（手动点的或口令开的）就不要再起一次
    if (isRecording) return;
    pressStart = startRecording();
  }

  function onPressEnd() {
    if (mode !== "press") return;
    if (pressTimer) clearTimeout(pressTimer);
    pressTimer = window.setTimeout(() => {
      const pending = pressStart;
      pressStart = null;
      // 等本次按住的启动流程落地再决定要不要停：
      // ① 启动失败 → 压根没在录，别去停（否则报「当前没有正在进行的录音」）
      // ② 录音是口令开的 → 不是本次按住起的，这次松开不该把它停掉
      void (pending ?? Promise.resolve(false)).then((started) => {
        if (!started) return;
        void stopRecording();
      });
    }, 0);
  }

  async function toggleClick() {
    if (isRecording) {
      await stopRecording();
    } else {
      await startRecording();
    }
  }

  /**
   * 口令监听开关。
   *
   * 口令是**叠加**能力：开启后喊「开始」/「结束」直接驱动录音，与点按/按住
   * 两种模式并存，不占用第三个模式位。
   */
  async function toggleListening() {
    if (busy) return;
    busy = true;
    captureError = null;
    probe = null;
    try {
      if (kwsOn) {
        await api.kwsUnload();
      } else {
        // kws_load 内部会先启动采集（口令需要麦克风流），失败原因多半出在采集上
        await api.kwsLoad();
      }
    } catch (e) {
      // 口令链路的错误是字符串，拿不到分类；跑一次自检把它翻译成可执行建议
      const result = await api.captureProbe(targetDevice()).catch(() => null);
      if (result?.error) {
        captureError = result.error;
      } else {
        fail(e);
      }
    } finally {
      busy = false;
      await refreshKws();
    }
  }

  /** 自检缓存 key：空串代表「系统默认设备」 */
  function probeKey(): string {
    return selectedDevice || "__default__";
  }

  /**
   * 采集自检：打开设备跑一小段再释放。
   *
   * - 进页面时自动调用一次（`force = false`）：1 小时内有成功缓存就直接复用；
   * - 用户点「自检」按钮时 `force = true`：忽略缓存强制重跑。
   */
  async function runSelfTest(force = false) {
    if (testing) return;
    const key = probeKey();
    if (!force) {
      const cached = readProbeCache(key);
      if (cached) {
        probe = cached;
        captureError = null;
        return;
      }
    }
    testing = true;
    probe = null;
    captureError = null;
    try {
      const result = await api.captureProbe(targetDevice());
      probe = result;
      writeProbeCache(key, result);
      if (!result.ok && result.error) captureError = result.error;
    } catch (e) {
      fail(e);
    } finally {
      testing = false;
    }
  }

  async function openMicSettings() {
    try {
      await api.openMicSettings();
    } catch (e) {
      fail(e);
    }
  }

  /** 电平条百分比 */
  /**
   * 电平条显示的百分比。
   *
   * `snapshot.level` 只有**录音流在跑时**才有值：后端在采集回调里 push，
   * 空闲时恒为 0。自检是「开设备测一次就关」，不会留下持续数据源。
   *
   * 所以空闲时改为显示上次自检测到的峰值，让人确认「这条能收到声音」，
   * 并在下面明确标注「录音时才实时」—— 不做常驻开麦，避免程序在你没
   * 录音时一直占着麦克风。
   */
  const levelPct = $derived(
    isRecording
      ? Math.min(100, Math.round(snapshot.level * 200))
      : Math.min(100, Math.round((probe?.peak_level ?? 0) * 100)),
  );

  /** 关键词唤醒（KWS）当前状态文案 */
  const kwsStateLabel = $derived(
    kws?.state === "waiting"
      ? t("record.kwsStateWaiting")
      : kws?.state === "command_window"
        ? t("record.kwsStateCommandWindow")
        : t("record.kwsStateCooldown"),
  );

  /**
   * 口令未生效的原因码 → 文案。
   *
   * 后端只给语言中立的原因码（不产出用户可见文案），具体措辞在这里定。
   */
  function kwsReasonText(reason: string | null): string {
    switch (reason) {
      case "not_recording":
        return t("record.kwsReasonNotRecording");
      case "already_recording":
        return t("record.kwsReasonAlreadyRecording");
      case "already_paused":
        return t("record.kwsReasonAlreadyPaused");
      case "not_paused":
        return t("record.kwsReasonNotPaused");
      case "start_failed":
        return t("record.kwsReasonStartFailed");
      case "stop_failed":
        return t("record.kwsReasonStopFailed");
      default:
        return t("record.kwsReasonUnknown");
    }
  }
</script>

<div class="page">
  <!--
    模式只管「怎么手动开始/结束」。口令是叠加在上面的自驱动能力，
    入口只有一个（下方「开启口令监听」按钮），不再单列第三种模式。
  -->
  <div class="mode-switch">
    <button
      class="small-btn"
      class:active={mode === "click"}
      onclick={() => (mode = "click")}
    >
      {t("record.modeClick")}
    </button>
    <button
      class="small-btn"
      class:active={mode === "press"}
      onclick={() => (mode = "press")}
    >
      {t("record.modePress")}
    </button>
  </div>

  <!-- 两列网格只放主面板与参数面板；模式切换在网格之外，
       否则它会占掉第一列，把主面板挤进右侧 280px 窄列。 -->
  <div class="record-page">
    <div class="panel main-panel">
    <div class="status-row">
      <span class="dot" class:on={isRecording} class:listen={isListening}></span>
      <span class="status-text">
        {#if isRecording}
          {t("record.statusRecording")}
        {:else if isListening}
          {t("record.statusListening")}
        {:else}
          {t("record.statusIdle")}
        {/if}
      </span>
      <span class="timer">{formatDuration(snapshot.elapsed_secs)}</span>
    </div>

    {#if lastHit}
      <div class="hit-banner">🎤 {t("record.keywordHit", { keyword: lastHit })}</div>
    {/if}
    {#if silenceFeedback}
      <div class="notice">
        {silenceFeedback.ok
          ? t("record.silenceMarked", { n: silenceFeedback.seconds })
          : t("record.silenceNeedsRecording")}
      </div>
    {/if}
    {#if silenceWarned && isRecording}
      <div class="notice">{t("record.silenceDetected", { n: silenceWarnSecs })}</div>
    {/if}
    {#if maxDurationStop}
      <div class="notice">{t("record.maxDurationReached", { n: maxDurationSecs })}</div>
    {/if}
    {#if kwsFeedback && !kwsFeedback.applied}
      <!--
        口令喊了但没生效 —— 必须说清楚为什么，否则用户以为口令坏了。
        reason 是后端给的语言中立原因码，这里映射成文案。
      -->
      <div class="notice">
        {t("record.kwsNotApplied", { reason: kwsReasonText(kwsFeedback.reason) })}
      </div>
    {/if}
    {#if kws && kws.loaded}
      <div class="kws-state">
        {t("record.kwsState", { state: kwsStateLabel })}
        · {t("record.kwsWakeWords", { words: kws.wake_words.join(t("record.listSeparator")) })}
      </div>
    {/if}

    {#if fellBack}
      <div class="notice">
        {t("record.deviceFallback", {
          actual: snapshot.device_name ?? "",
          requested: snapshot.requested_device ?? "",
        })}
      </div>
    {/if}

    <canvas bind:this={canvas} width="900" height="140" class="wave"></canvas>

    <div class="level-row" class:idle={!isRecording}>
      <span class="label">{t("record.levelLabel")}</span>
      <div class="level-track">
        <div class="level-fill" style="width: {levelPct}%"></div>
      </div>
      <span class="value">{t("record.levelValue", { value: levelPct })}</span>
    </div>
    {#if !isRecording}
      <p class="level-hint">
        {probe?.ok ? t("record.levelPeakHint") : t("record.levelNoProbeHint")}
      </p>
    {/if}

    <div class="controls">
      {#if mode === "press"}
        <button
          class="record-btn press"
          class:active={isRecording}
          onpointerdown={onPressStart}
          onpointerup={onPressEnd}
          onpointerleave={onPressEnd}
          onpointercancel={onPressEnd}
        >
          {isRecording ? t("record.releaseToStop") : t("record.holdToRecord")}
        </button>
      {:else}
        <button
          class="record-btn"
          class:active={isRecording}
          onclick={toggleClick}
          disabled={busy}
        >
          {isRecording ? t("record.stopRecording") : t("record.startRecording")}
        </button>
      {/if}

      <!--
        口令入口只有一个。没在设置里开启口令唤醒时**不显示**这个按钮 ——
        显示一个必然失败的按钮比不显示更让人困惑。
      -->
      {#if kwsEnabled}
        <button
          class="small-btn"
          class:active={kwsOn}
          onclick={toggleListening}
          disabled={busy}
        >
          {kwsOn ? t("record.stopKeywordListening") : t("record.startKeywordListening")}
        </button>
      {/if}
    </div>

    {#if captureError}
      <div class="error">
        <div class="error-advice">{captureErrorAdvice(captureError.kind)}</div>
        <div class="error-detail">
          {t("record.captureErrorDetail", { message: captureError.message })}
        </div>
        {#if captureError.kind === "access_denied"}
          <button class="small-btn" onclick={openMicSettings}>
            {t("record.openMicSettings")}
          </button>
        {/if}
      </div>
    {:else if snapshot.last_error}
      <!-- 运行期错误（拔设备、权限被撤销）：采集线程写进快照，这里呈现 -->
      <div class="error">
        <div class="error-advice">{captureErrorAdvice(snapshot.last_error.kind)}</div>
        <div class="error-detail">
          {t("record.captureErrorDetail", { message: snapshot.last_error.message })}
        </div>
        {#if snapshot.last_error.kind === "access_denied"}
          <button class="small-btn" onclick={openMicSettings}>
            {t("record.openMicSettings")}
          </button>
        {/if}
      </div>
    {/if}

    <!-- 采集参数跟在录音区块下方，与录音状态同屏对照；
         右侧面板只留下需要操作/判断的设备与自检。 -->
    <div class="capture-params">
      <h3>{t("record.captureParamsTitle")}</h3>
      <!--
        自检成功后用**实测值**回填（自检才真的打开了设备）：
        设备默认值读不到时（有些驱动不报 native rate）显示「—」，
        自检补上这个空缺。
      -->
      <dl class="specs">
        <div>
          <dt>{t("record.activeDevice")}</dt>
          <dd>{probe?.device_name || snapshot.device_name || "—"}</dd>
        </div>
        <div>
          <dt>{t("record.nativeSampleRate")}</dt>
          <dd>
            {t("record.sampleRateValue", {
              rate: probe?.sample_rate || snapshot.device_sample_rate || "—",
            })}
          </dd>
        </div>
        <div>
          <dt>{t("record.targetSampleRate")}</dt>
          <dd>{t("record.sampleRateValue", { rate: snapshot.target_sample_rate })}</dd>
        </div>
        {#if probe?.ok && probe.channels > 0}
          <div>
            <dt>{t("record.channels")}</dt>
            <dd>{probe.channels}</dd>
          </div>
        {/if}
        <div><dt>{t("record.format")}</dt><dd>{t("record.formatValue")}</dd></div>
      </dl>
    </div>
  </div>

  <div class="panel side-panel">
    <h3>{t("record.inputDeviceTitle")}</h3>
    <div class="device-row">
      <select bind:value={selectedDevice} onchange={onDeviceChange}>
        <option value="">{t("record.systemDefaultDevice")}</option>
        {#each devices as d (d.name)}
          <option value={d.name}>
            {d.name}{d.is_default ? t("record.defaultDeviceSuffix") : ""}{d.sample_rate
              ? ` · ${d.sample_rate} Hz`
              : ""}
          </option>
        {/each}
        {#if configuredDeviceMissing}
          <!-- 配置里记着的设备现在枚举不到：保留在选项里，
               否则下拉框会默默跳回「系统默认」，用户以为设置被清掉了 -->
          <option value={selectedDevice}>
            {selectedDevice}{t("record.deviceUnavailable")}
          </option>
        {/if}
      </select>
      <button
        class="small-btn"
        onclick={refreshDevices}
        title={t("record.refreshDevicesTitle")}
      >
        {t("record.refreshDevices")}
      </button>
    </div>
    {#if deviceListError}
      <p class="warn-text">{t("record.deviceRefreshFailed", { error: deviceListError })}</p>
    {:else if devices.length === 0}
      <p class="warn-text">{t("record.noDevices")}</p>
    {:else}
      <p class="hint">{t("record.deviceListHint")}</p>
    {/if}

    <h3>{t("record.diagnosticsTitle")}</h3>
    <button class="small-btn" onclick={() => void runSelfTest(true)} disabled={testing || busy}>
      {testing ? t("record.selfTesting") : t("record.selfTest")}
    </button>
    {#if probe?.ok && probe.signal_ok}
      <p class="ok-text">
        {t("record.selfTestOk", {
          device: probe.device_name ?? "—",
          rate: probe.sample_rate,
          channels: probe.channels,
        })}
        · {t("record.selfTestPeak", { peak: `${Math.round(probe.peak_level * 100)}%` })}
      </p>
    {:else if probe?.ok}
      <p class="warn-text">
        {t("record.selfTestNoSignal", { peak: `${Math.round(probe.peak_level * 100)}%` })}
      </p>
      <p class="warn-text">{captureErrorAdvice("silent_input")}</p>
    {:else if probe}
      <p class="warn-text">{t("record.selfTestFailed")}</p>
    {/if}

    <h3>{t("record.libraryTitle")}</h3>
    <p class="hint">
      {t("record.hintSavedAs")} <code>raw&#123;{t("record.timestampPlaceholder")}&#125;_&#123;uuid&#125;.wav</code>
      {t("record.hintQueued")}
    </p>
  </div>
  </div>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  .record-page {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: var(--space-4);
    align-items: start;
  }

  .mode-switch {
    display: flex;
    gap: var(--space-2);
  }

  @media (max-width: 1080px) {
    .record-page {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .panel {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-6);
  }

  .status-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-4);
  }

  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--fg-subtle);
    flex-shrink: 0;
  }

  .dot.on {
    background: var(--record-active);
    animation: pulse 1.2s ease-in-out infinite;
  }

  .dot.listen {
    background: var(--brand-accent);
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.3; }
  }

  .status-text {
    font-weight: 500;
  }

  .timer {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 20px;
    color: var(--fg-muted);
  }

  .wave {
    width: 100%;
    height: 140px;
    background: var(--bg-base);
    border-radius: var(--radius-md);
    display: block;
  }

  .level-row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    margin: var(--space-4) 0;
  }

  .label {
    font-size: 12px;
    color: var(--fg-subtle);
    width: 30px;
  }

  .level-track {
    flex: 1;
    height: 6px;
    background: var(--bg-hover);
    border-radius: 3px;
    overflow: hidden;
  }

  .level-fill {
    height: 100%;
    background: linear-gradient(90deg, var(--success), var(--warning) 75%, var(--danger));
    transition: width 0.08s linear;
  }

  /*
   * 空闲时这条显示的是「上次自检的峰值」，不是实时电平。
   * 压暗 + 下面的说明文案一起表达「这是参考值」，避免误以为在监看。
   */
  .level-row.idle .level-fill {
    opacity: 0.45;
  }

  .level-hint {
    margin: calc(-1 * var(--space-3)) 0 var(--space-3);
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .value {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--fg-subtle);
    width: 42px;
    text-align: right;
  }

  .controls {
    display: flex;
    gap: var(--space-3);
    align-items: center;
  }

  .capture-params {
    margin-top: var(--space-6);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border-base);
  }

  .capture-params h3 {
    margin: 0 0 var(--space-2);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
  }

  .capture-params .specs {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    column-gap: var(--space-6);
  }

  @media (max-width: 720px) {
    .capture-params .specs {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  .record-btn {
    padding: var(--space-3) var(--space-8);
    border: none;
    border-radius: var(--radius-md);
    background: var(--brand-accent);
    color: var(--fg-on-accent);
    font-size: 15px;
    font-weight: 500;
  }

  .record-btn.active {
    background: var(--record-active);
  }

  .record-btn.press {
    user-select: none;
    touch-action: none;
  }

  .error {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    align-items: flex-start;
    margin-top: var(--space-4);
    padding: var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 13px;
  }

  .error-advice {
    line-height: 1.6;
  }

  /* 原始错误文本（含平台错误码）折叠成次要信息：用户看建议，排查时看它 */
  .error-detail {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--fg-subtle);
    word-break: break-all;
  }

  .notice {
    margin-bottom: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--warning) 12%, transparent);
    border-left: 3px solid var(--warning);
    border-radius: var(--radius-sm);
    color: var(--fg-muted);
    font-size: 12px;
    line-height: 1.6;
  }

  .device-row {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .device-row select {
    flex: 1;
  }

  .warn-text {
    margin: var(--space-2) 0 0;
    font-size: 12px;
    line-height: 1.6;
    color: var(--warning);
  }

  .ok-text {
    margin: var(--space-2) 0 0;
    font-size: 12px;
    line-height: 1.6;
    color: var(--success);
    word-break: break-all;
  }

  .device-row .small-btn {
    flex-shrink: 0;
  }

  .side-panel .small-btn {
    width: 100%;
    margin-top: var(--space-2);
  }

  .side-panel .device-row .small-btn {
    width: auto;
    margin-top: 0;
  }

  .hit-banner {
    margin-bottom: var(--space-3);
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--brand-accent) 12%, transparent);
    border-left: 3px solid var(--brand-accent);
    border-radius: var(--radius-sm);
    color: var(--brand-accent);
    font-size: 13px;
    animation: slide-in 0.2s ease-out;
  }

  @keyframes slide-in {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .kws-state {
    margin-bottom: var(--space-3);
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .side-panel h3 {
    margin: 0 0 var(--space-2);
    font-size: 13px;
    font-weight: 600;
    color: var(--fg-muted);
  }

  .side-panel h3:not(:first-child) {
    margin-top: var(--space-6);
  }

  select {
    width: 100%;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
  }

  .specs {
    margin: 0;
    font-size: 12px;
  }

  .specs div {
    display: flex;
    justify-content: space-between;
    padding: var(--space-1) 0;
  }

  .specs dt {
    color: var(--fg-subtle);
  }

  .specs dd {
    margin: 0;
    font-family: var(--font-mono);
    color: var(--fg-muted);
  }

  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--fg-subtle);
    line-height: 1.8;
  }

  .hint code {
    font-family: var(--font-mono);
    font-size: 11px;
    background: var(--bg-hover);
    padding: 1px 4px;
    border-radius: 3px;
  }
</style>
