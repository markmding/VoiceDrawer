<script lang="ts">
  import { onMount } from "svelte";
  import {
    api,
    type AppConfig,
    type ConnectivityTestResult,
  } from "../lib/tauri";
  import {
    cacheHub,
    ensureFresh,
    forceRefresh,
    configCache,
    pluginsCache,
    touch,
  } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";
  import { askConfirm } from "../lib/dialog.svelte";
  import { configFingerprint, settingsState } from "../lib/settings-state.svelte";
  import {
    setWarnings,
    noticeText,
    type UserNotice,
  } from "../lib/warnings.svelte";
  import Toggle from "../lib/components/Toggle.svelte";

  let { config = $bindable() }: { config: AppConfig | null } = $props();

  let asrKey = $state("");
  let llmKey = $state("");
  let kbKey = $state("");
  let message = $state<string | null>(null);
  let error = $state<string | null>(null);
  /** 最近一次保存返回的提示（带 code，渲染时本地化） */
  let savedWarnings = $state<UserNotice[]>([]);

  /** 磁盘上的配置快照（与设置页共用：同一份 config 对象的真实基线） */
  const savedConfig = $derived(settingsState.savedConfig);

  /** 取一份普通对象副本（`$state` 是 Proxy，不能 structuredClone） */
  function plainCopy(c: AppConfig): AppConfig {
    return $state.snapshot(c);
  }

  /** 有配置尚未保存（整份配置指纹，与设置页共用同一草稿基线） */
  const dirty = $derived(
    config && savedConfig
      ? configFingerprint(config) !== configFingerprint(savedConfig)
      : false,
  );
  /** 让外壳的离开守卫也能看到模型页的未保存草稿 */
  $effect(() => {
    settingsState.dirty = dirty;
  });

  // 插件列表与密钥状态来自 cache-hub：再次进入直接渲染上次结果，
  // 不会先闪一下「没有本地插件」。
  const asrKeySet = $derived(configCache.keyFlags.asr);
  const llmKeySet = $derived(configCache.keyFlags.llm);
  const kbKeySet = $derived(configCache.keyFlags.kb);
  /** 本地向量模型插件（plugins/embedding） */
  const embeddingPlugins = $derived(pluginsCache.embedding);
  /** 本地 ASR 插件（plugins/asr） */
  const asrPlugins = $derived(pluginsCache.asr);

  /** 三块面板共用的连通性自检状态（互不干扰，可同时测） */
  type ProbeKind = "asr" | "llm" | "kb";
  let probing = $state<Record<ProbeKind, boolean>>({ asr: false, llm: false, kb: false });
  let probes = $state<Record<ProbeKind, ConnectivityTestResult | null>>({
    asr: null,
    llm: null,
    kb: null,
  });
  /** 「检测有效」后拉到的模型列表，供模型输入框的 datalist 选择 */
  let modelOptions = $state<Record<ProbeKind, string[]>>({ asr: [], llm: [], kb: [] });

  const MODEL_CACHE_KEY = "voicedrawer.modelOptions";
  type CachedModels = Partial<Record<ProbeKind, { base: string; ids: string[] }>>;

  function baseUrlOf(kind: ProbeKind): string {
    if (!config) return "";
    return (kind === "asr"
      ? config.asr.base_url
      : kind === "llm"
        ? config.llm.base_url
        : config.kb.base_url
    ).trim();
  }

  /** 读回上次的模型候选；仅当 base_url 仍一致时沿用，避免换服务地址后显示旧模型 */
  function loadModelCache() {
    if (!config) return;
    try {
      const raw = localStorage.getItem(MODEL_CACHE_KEY);
      if (!raw) return;
      const cache = JSON.parse(raw) as CachedModels;
      const next: Record<ProbeKind, string[]> = { asr: [], llm: [], kb: [] };
      for (const kind of ["asr", "llm", "kb"] as ProbeKind[]) {
        const entry = cache[kind];
        if (entry && entry.base === baseUrlOf(kind)) next[kind] = entry.ids;
      }
      modelOptions = next;
    } catch {
      /* localStorage 不可用时忽略 */
    }
  }

  function saveModelCache(kind: ProbeKind, ids: string[]) {
    try {
      const raw = localStorage.getItem(MODEL_CACHE_KEY);
      const cache: CachedModels = raw ? JSON.parse(raw) : {};
      cache[kind] = { base: baseUrlOf(kind), ids };
      localStorage.setItem(MODEL_CACHE_KEY, JSON.stringify(cache));
    } catch {
      /* ignore */
    }
  }

  /** 「检测有效」成功后拉模型列表；失败不影响测试结论（仍可手输模型名） */
  async function fetchModels(kind: ProbeKind) {
    if (!config) return;
    try {
      const ids =
        kind === "asr"
          ? await api.asrListModels(config.asr)
          : kind === "llm"
            ? await api.llmListModels(config.llm)
            : await api.kbListModels(config.kb);
      modelOptions = { ...modelOptions, [kind]: ids };
      saveModelCache(kind, ids);
    } catch {
      /* 端点可能不提供 /v1/models；保留旧候选或空列表 */
    }
  }

  async function runTest(kind: ProbeKind) {
    if (!config || probing[kind]) return;
    probing[kind] = true;
    probes[kind] = null;
    try {
      // 传当前表单值：改了 Base URL 不保存也能测到新参数；密钥输入框里
      // 尚未保存的临时值也一并传入，避免「填了 key 没点保存就测」误报缺密钥
      const result =
        kind === "asr"
          ? await api.asrTest(config.asr, asrKey.trim() || null)
          : kind === "llm"
            ? await api.llmTest(config.llm, llmKey.trim() || null)
            : await api.kbTest(config.kb, kbKey.trim() || null);
      probes[kind] = result;
      if (result.ok) {
        const remote =
          kind === "llm" ||
          (kind === "asr" && config.asr.provider === "remote") ||
          (kind === "kb" && config.kb.provider === "remote");
        if (remote) void fetchModels(kind);
      }
    } catch (e) {
      probes[kind] = {
        ok: false,
        detail: e instanceof Error ? e.message : String(e),
        elapsed_ms: 0,
      };
    } finally {
      probing[kind] = false;
    }
  }

  const disabledHint: Record<ProbeKind, string> = {
    asr: "models.asrDisabledHint",
    llm: "models.llmDisabledHint",
    kb: "models.kbDisabledHint",
  };

  onMount(async () => {
    try {
      /*
       * 基线必须是「磁盘上的那份」，不能拿页面里的 `config` 当对照 ——
       * 它可能含上次未保存的改动，那样脏提示永远不会出现、保存按钮永远置灰。
       *
       * `configCache.config` 本身就是磁盘回读值（整份保存后也会重新读盘），
       * 所以缓存命中时直接用它，不必每次进页面都走一次 `getConfig()` 的 IPC。
       */
      const disk = configCache.config ?? (await api.getConfig());
      const prev = settingsState.savedConfig;
      const hadUnsaved =
        prev !== null &&
        config !== null &&
        configFingerprint(config) !== configFingerprint(prev);
      if (!config || !hadUnsaved) config = disk;
      configCache.config = disk;
      settingsState.savedConfig = plainCopy(disk);
      await Promise.all([ensureFresh("config"), ensureFresh("plugins")]);
      loadModelCache();
    } catch (e) {
      // 拉不到配置时不能停在「加载中」——否则页面看起来像一直在等
      error = e instanceof Error ? e.message : String(e);
    }
  });

  /** 设置页保存配置 / 插件变更后，本页同步刷新 */
  $effect(() => {
    if (cacheHub.dirty["config"]) void ensureFresh("config");
    if (cacheHub.dirty["plugins"]) void ensureFresh("plugins");
  });

  /** 重新扫描本地插件与密钥状态（用户可能刚把 whisper.cpp 解压进去） */
  async function rescan() {
    await Promise.all([forceRefresh("plugins"), forceRefresh("config")]);
    // 新装/新解压的向量插件会改变知识库可用性；必须让知识库页重新查询状态。
    touch("kb");
  }

  async function save() {
    if (!config) return;
    // 先让在途的开关保存写完，避免整份配置保存与它互相覆盖
    await toggleChain;
    error = null;
    message = null;
    try {
      const warns = await api.setConfig(config);
      // 后端会归一化（空串回落默认、数值夹到合法区间）。回读磁盘，
      // 让界面显示的值与真正生效的值一致，而不是显示「我输入的原样」（P3-12）。
      config = await api.getConfig();
      configCache.config = config;
      settingsState.savedConfig = plainCopy(config);
      // kb.enabled / provider / 本地插件选择都可能在这份配置里；同步刷新知识库提示。
      touch("config", "kb");
      // 警告内容就地展示（可折叠）+ 刷新外壳横幅
      setWarnings(warns);
      savedWarnings = warns;
      message =
        warns.length > 0
          ? t("settings.savedWithWarnings", { n: warns.length })
          : t("settings.configSaved");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * 启用开关的即时保存。
   *
   * 只写三个 `enabled`：从磁盘基线出发，参数区里没保存的 Base URL / 模型名
   * 不会被顺手写盘。用户关掉 LLM 后马上切到文稿库点整理，后端必须已经是
   * 「已停用」—— 否则仍会调用付费接口（P2-14）。
   *
   * 连点两下时请求串行化，否则两次写盘可能乱序完成，磁盘留下旧值。
   */
  let toggleChain: Promise<void> = Promise.resolve();

  function saveToggles(): void {
    toggleChain = toggleChain.then(saveTogglesNow);
  }

  async function saveTogglesNow() {
    if (!config) return;
    error = null;
    message = null;
    const base = settingsState.savedConfig;
    const payload = base ? plainCopy(base) : plainCopy(config);
    payload.llm.enabled = config.llm.enabled;
    payload.asr.enabled = config.asr.enabled;
    payload.kb.enabled = config.kb.enabled;
    try {
      const warns = await api.setConfig(payload);
      settingsState.savedConfig = plainCopy(payload);
      configCache.config = payload;
      setWarnings(warns);
      savedWarnings = warns;
      touch("config", "kb");
      message =
        warns.length > 0
          ? t("settings.savedWithWarnings", { n: warns.length })
          : t("settings.applied");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      // 写失败要把开关拨回磁盘值：界面显示「已停用」而后端仍开着，
      // 正是这条审计指出的花钱陷阱
      if (base) {
        config.llm.enabled = base.llm.enabled;
        config.asr.enabled = base.asr.enabled;
        config.kb.enabled = base.kb.enabled;
      }
    }
  }

  async function saveKey(kind: "asr" | "llm" | "kb") {
    if (!config) return;
    error = null;
    message = null;
    const account =
      kind === "asr"
        ? config.asr.api_key_ref
        : kind === "llm"
          ? config.llm.api_key_ref
          : config.kb.api_key_ref;
    const value = kind === "asr" ? asrKey : kind === "llm" ? llmKey : kbKey;
    if (!value.trim()) return;
    try {
      await api.secretSet(account, value.trim());
      if (kind === "asr") {
        asrKey = "";
        configCache.keyFlags.asr = true;
      } else if (kind === "llm") {
        llmKey = "";
        configCache.keyFlags.llm = true;
      } else {
        kbKey = "";
        configCache.keyFlags.kb = true;
      }
      message = t("settings.keyStored");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function deleteKey(kind: "asr" | "llm" | "kb") {
    if (!config) return;
    // 密钥删了不可恢复，且相关任务会立刻开始报鉴权失败；误点一下不该直接生效
    const ok = await askConfirm(t("settings.confirmDeleteKey"), {
      confirmLabel: t("settings.delete"),
      danger: true,
    });
    if (!ok) return;
    error = null;
    message = null;
    const account =
      kind === "asr"
        ? config.asr.api_key_ref
        : kind === "llm"
          ? config.llm.api_key_ref
          : config.kb.api_key_ref;
    try {
      await api.secretDelete(account);
      if (kind === "asr") configCache.keyFlags.asr = false;
      else if (kind === "llm") configCache.keyFlags.llm = false;
      else configCache.keyFlags.kb = false;
      message = t("settings.keyDeleted");
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if !config}
  {#if error}
    <div class="error">{error}</div>
  {:else}
    <p class="empty">{t("settings.loading")}</p>
  {/if}
{:else if !cacheHub.loaded["plugins"]}
  <p class="empty">{t("settings.loading")}</p>
{:else}
  <div class="models">
    {#if message}
      <div class="notice">{message}</div>
    {/if}
    {#if savedWarnings.length > 0}
      <details class="save-warnings">
        <summary>{t("settings.savedWarningsTitle")}</summary>
        <ul>
          {#each savedWarnings as w, i (w.code + i)}
            <li>{noticeText(w)}</li>
          {/each}
        </ul>
      </details>
    {/if}
    {#if error}
      <div class="error">{error}</div>
    {/if}

    <p class="lead">{t("models.lead")}</p>

    <div class="panel">
      <div class="panel-head">
        <h3>LLM</h3>
        <button class="small-btn" disabled={probing.llm} onclick={() => runTest("llm")}>
          {probing.llm ? t("models.testing") : t("models.testAction")}
        </button>
      </div>
      {#if probes.llm}
        <p class="probe" class:ok={probes.llm.ok} class:bad={!probes.llm.ok}>
          {probes.llm.ok ? t("models.testOk") : t("models.testFail")} · {probes.llm.detail} · {probes
            .llm.elapsed_ms} ms
        </p>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.enable")}</span>
        <Toggle
          bind:checked={config.llm.enabled}
          label={t("settings.enable")}
          onchange={() => void saveToggles()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      {#if !config.llm.enabled}
        <p class="probe-hint">{t(disabledHint.llm)}</p>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.baseUrl")}</span>
        <input
          bind:value={config.llm.base_url}
          placeholder="https://api.openai.com"
          aria-label={t("settings.baseUrl")}
        />
      </div>
      <div class="row">
        <span class="row-label">{t("settings.model")}</span>
        <input
          bind:value={config.llm.model}
          list="llm-model-options"
          placeholder="gpt-4o-mini"
          aria-label={t("settings.model")}
        />
        <datalist id="llm-model-options">
          {#each modelOptions.llm as m (m)}
            <option value={m}></option>
          {/each}
        </datalist>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.temperature")}</span>
        <input
          type="number"
          min="0"
          max="2"
          step="0.1"
          bind:value={config.llm.temperature}
          aria-label={t("settings.temperature")}
        />
      </div>
      <div class="row">
        <span class="row-label">{t("settings.maxOutputTokens")}</span>
        <input
          type="number"
          min="256"
          step="256"
          bind:value={config.llm.max_tokens}
          aria-label={t("settings.maxOutputTokens")}
        />
      </div>
      <div class="row">
        <span class="row-label">{t("settings.mapThresholdTokens")}</span>
        <input
          type="number"
          min="4000"
          step="1000"
          bind:value={config.llm.map_threshold_tokens}
          aria-label={t("settings.mapThresholdTokens")}
        />
        <span class="hint">{t("settings.hintMapReduce")}</span>
      </div>
      <div class="row">
        <span class="row-label">{t("settings.apiKey")}</span>
        <input
          type="password"
          bind:value={llmKey}
          aria-label={t("settings.apiKey")}
          placeholder={llmKeySet ? t("settings.keyPlaceholderSet") : t("settings.keyPlaceholderUnset")}
        />
        <button class="small-btn" onclick={() => saveKey("llm")}>{t("settings.save")}</button>
        {#if llmKeySet}
          <button class="small-btn danger" onclick={() => deleteKey("llm")}>{t("settings.delete")}</button>
        {/if}
      </div>
    </div>

    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.remoteAsr")}</h3>
        <button class="small-btn" disabled={probing.asr} onclick={() => runTest("asr")}>
          {probing.asr ? t("models.testing") : t("models.testAction")}
        </button>
      </div>
      {#if probes.asr}
        <p class="probe" class:ok={probes.asr.ok} class:bad={!probes.asr.ok}>
          {probes.asr.ok ? t("models.testOk") : t("models.testFail")} · {probes.asr.detail} · {probes
            .asr.elapsed_ms} ms
        </p>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.enable")}</span>
        <Toggle
          bind:checked={config.asr.enabled}
          label={t("settings.enable")}
          onchange={() => void saveToggles()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      {#if !config.asr.enabled}
        <p class="probe-hint">{t(disabledHint.asr)}</p>
      {/if}
      <!-- 转写引擎：与向量库同构的 provider 单选（远端 API / 本地插件 ASR，默认本地兜底） -->
      <div class="row">
        <span class="row-label">{t("settings.asrProvider")}</span>
        <label class="choice">
          <input type="radio" bind:group={config.asr.provider} value="local" />
          <span>{t("settings.asrProviderLocal")}</span>
        </label>
        <label class="choice">
          <input type="radio" bind:group={config.asr.provider} value="remote" />
          <span>{t("settings.asrProviderRemote")}</span>
        </label>
      </div>
      <p class="probe-hint">
        {config.asr.provider === "local"
          ? t("settings.hintAsrLocal")
          : t("settings.hintAsrRemote")}
      </p>
      {#if config.asr.provider === "local"}
        <div class="row">
          <span class="row-label">{t("settings.asrLocalPlugin")}</span>
          <select bind:value={config.asr.local_plugin_id} aria-label={t("settings.asrLocalPlugin")}>
            <option value={null}>{t("settings.asrLocalPluginAuto")}</option>
            {#each asrPlugins as p (p.id)}
              <option value={p.id} disabled={!!p.error || !p.entry_exists}>
                {p.name || p.id}
                {p.error ? ` · ${p.error}` : ""}
              </option>
            {/each}
          </select>
          <button class="small-btn" onclick={rescan}>{t("plugins.refresh")}</button>
        </div>
        {#if asrPlugins.length === 0}
          <p class="probe-hint">{t("settings.asrLocalNoPlugin")}</p>
        {/if}
      {:else}
        <div class="row">
          <span class="row-label">{t("settings.baseUrl")}</span>
          <input
            bind:value={config.asr.base_url}
            placeholder="https://api.openai.com"
            aria-label={t("settings.baseUrl")}
          />
        </div>
        <div class="row">
          <span class="row-label">{t("settings.model")}</span>
          <input
            bind:value={config.asr.model}
            list="asr-model-options"
            placeholder="whisper-1"
            aria-label={t("settings.model")}
          />
          <datalist id="asr-model-options">
            {#each modelOptions.asr as m (m)}
              <option value={m}></option>
            {/each}
          </datalist>
        </div>
        <div class="row">
          <span class="row-label">{t("settings.timeoutSecs")}</span>
          <input
            type="number"
            min="30"
            bind:value={config.asr.timeout_secs}
            aria-label={t("settings.timeoutSecs")}
          />
        </div>
        <div class="row">
          <span class="row-label">{t("settings.apiKey")}</span>
          <input
            type="password"
            bind:value={asrKey}
            aria-label={t("settings.apiKey")}
            placeholder={asrKeySet ? t("settings.keyPlaceholderSet") : t("settings.keyPlaceholderUnset")}
          />
          <button class="small-btn" onclick={() => saveKey("asr")}>{t("settings.save")}</button>
          {#if asrKeySet}
            <button class="small-btn danger" onclick={() => deleteKey("asr")}>{t("settings.delete")}</button>
          {/if}
        </div>
      {/if}
    </div>

    <div class="panel">
      <div class="panel-head">
        <h3>{t("settings.vectorKb")}</h3>
        <button class="small-btn" disabled={probing.kb} onclick={() => runTest("kb")}>
          {probing.kb ? t("models.testing") : t("models.testAction")}
        </button>
      </div>
      {#if probes.kb}
        <p class="probe" class:ok={probes.kb.ok} class:bad={!probes.kb.ok}>
          {probes.kb.ok ? t("models.testOk") : t("models.testFail")} · {probes.kb.detail} · {probes
            .kb.elapsed_ms} ms
        </p>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.enable")}</span>
        <Toggle
          bind:checked={config.kb.enabled}
          label={t("settings.enable")}
          onchange={() => void saveToggles()}
        />
        <span class="tag instant">{t("settings.tagInstant")}</span>
      </div>
      {#if !config.kb.enabled}
        <p class="probe-hint">{t(disabledHint.kb)}</p>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.kbProvider")}</span>
        <label class="choice">
          <input type="radio" bind:group={config.kb.provider} value="local" />
          <span>{t("settings.kbProviderLocal")}</span>
        </label>
        <label class="choice">
          <input type="radio" bind:group={config.kb.provider} value="remote" />
          <span>{t("settings.kbProviderRemote")}</span>
        </label>
      </div>
      <p class="probe-hint">
        {config.kb.provider === "local"
          ? t("settings.hintKbLocal")
          : t("settings.hintKbRemote")}
      </p>
      {#if config.kb.provider === "local"}
        <div class="row">
          <span class="row-label">{t("settings.kbLocalPlugin")}</span>
          <select bind:value={config.kb.local_plugin_id} aria-label={t("settings.kbLocalPlugin")}>
            <option value={null}>{t("settings.kbLocalPluginAuto")}</option>
            {#each embeddingPlugins as p (p.id)}
              <option value={p.id} disabled={!!p.error || !p.entry_exists}>
                {p.name || p.id} · {p.dimension}d
                {p.error ? ` · ${p.error}` : ""}
              </option>
            {/each}
          </select>
          <button class="small-btn" onclick={rescan}>
            {t("plugins.refresh")}
          </button>
        </div>
        {#if embeddingPlugins.length === 0}
          <p class="probe-hint">{t("settings.kbLocalNoPlugin")}</p>
        {/if}
      {:else}
        <div class="row">
          <span class="row-label">{t("settings.baseUrl")}</span>
          <input
            bind:value={config.kb.base_url}
            placeholder="https://api.openai.com"
            aria-label={t("settings.baseUrl")}
          />
        </div>
        <div class="row">
          <span class="row-label">{t("settings.model")}</span>
          <input
            bind:value={config.kb.model}
            list="kb-model-options"
            placeholder="text-embedding-3-small"
            aria-label={t("settings.model")}
          />
          <datalist id="kb-model-options">
            {#each modelOptions.kb as m (m)}
              <option value={m}></option>
            {/each}
          </datalist>
        </div>
        <div class="row">
          <span class="row-label">{t("settings.vectorDimension")}</span>
          <input
            type="number"
            min="64"
            step="128"
            bind:value={config.kb.dimension}
            aria-label={t("settings.vectorDimension")}
          />
          <span class="hint">{t("settings.hintRebuildIndex")}</span>
        </div>
        <div class="row">
          <span class="row-label">{t("settings.apiKey")}</span>
          <input
            type="password"
            bind:value={kbKey}
            aria-label={t("settings.apiKey")}
            placeholder={kbKeySet ? t("settings.keyPlaceholderSet") : t("settings.keyPlaceholderUnset")}
          />
          <button class="small-btn" onclick={() => saveKey("kb")}>{t("settings.save")}</button>
          {#if kbKeySet}
            <button class="small-btn danger" onclick={() => deleteKey("kb")}>{t("settings.delete")}</button>
          {/if}
        </div>
      {/if}
      <div class="row">
        <span class="row-label">{t("settings.topK")}</span>
        <input
          type="number"
          min="1"
          max="50"
          bind:value={config.kb.top_k}
          aria-label={t("settings.topK")}
        />
      </div>
    </div>

    <p class="note">{t("settings.noteKeychain")}</p>

    <div class="save-bar" class:dirty={dirty}>
      <span class="save-hint">
        {dirty ? t("settings.pendingHint") : t("settings.noPendingHint")}
      </span>
      <button class="save-btn" onclick={save} disabled={!dirty}>
        {t("settings.saveConfig")}
      </button>
    </div>
  </div>
{/if}

<style>
  .models {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 100%;
  }

  .lead {
    margin: 0;
    font-size: 12px;
    line-height: 1.8;
    color: var(--fg-subtle);
  }

  .panel {
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4) var(--space-6);
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin-bottom: var(--space-3);
  }

  .panel-head h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  /* 自检结果：成功绿、失败红，详情与耗时跟在同一行 */
  .probe {
    margin: calc(-1 * var(--space-2)) 0 var(--space-3);
    font-size: 12px;
    line-height: 1.7;
    word-break: break-all;
  }

  .probe.ok {
    color: var(--success);
  }

  .probe.bad {
    color: var(--danger);
  }

  .probe-hint {
    margin: 0 0 var(--space-2);
    padding-left: 160px;
    font-size: 11px;
    line-height: 1.8;
    color: var(--fg-subtle);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border-base);
  }

  .row:last-child {
    border-bottom: none;
  }

  .row .row-label {
    width: 160px;
    flex-shrink: 0;
    font-size: 13px;
    color: var(--fg-muted);
  }

  .row input[type="number"],
  .row input[type="password"],
  .row input:not([type]) {
    flex: 1;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
  }

  .row input[type="number"] {
    max-width: 130px;
  }

  .row select {
    flex: 1;
    min-width: 0;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
  }

  /* 来源二选一：两个单选项横向排，不占满整行 */
  .choice {
    display: inline-flex;
    align-items: center;
    gap: var(--space-1);
    font-size: 13px;
    color: var(--fg-base);
    cursor: pointer;
    white-space: nowrap;
  }

  .choice input {
    margin: 0;
    accent-color: var(--brand-accent);
  }

  .hint {
    font-size: 11px;
    color: var(--fg-subtle);
    white-space: nowrap;
  }

  .note {
    margin: 0;
    font-size: 11px;
    color: var(--fg-subtle);
    line-height: 1.9;
  }

  .save-bar {
    position: sticky;
    bottom: 0;
    padding: var(--space-3) 0;
    background: linear-gradient(transparent, var(--bg-base) 40%);
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .save-hint {
    font-size: 12px;
    color: var(--fg-subtle);
    text-align: center;
  }

  .save-bar.dirty .save-hint {
    color: var(--warning);
  }

  .tag {
    margin-left: auto;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    white-space: nowrap;
  }

  .tag.instant {
    background: color-mix(in srgb, var(--success) 14%, transparent);
    color: var(--success);
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border-left: 3px solid var(--success);
    border-radius: var(--radius-sm);
    color: var(--success);
    font-size: 12px;
  }

  .save-warnings {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--warning) 10%, transparent);
    border-left: 3px solid var(--warning);
    border-radius: var(--radius-sm);
    color: var(--warning);
    font-size: 12px;
  }

  .save-warnings summary {
    cursor: pointer;
    user-select: none;
  }

  .save-warnings ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-6);
    line-height: 1.9;
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }

  .empty {
    color: var(--fg-subtle);
  }
</style>
