<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    cacheHub,
    pluginsCache,
    ensureFresh,
    forceRefresh,
    ensureExportEnv,
  } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";
  import { api, type OcrLine, type OcrResult } from "../lib/tauri";

  /**
   * 三张插件表共用同一套列宽。
   *
   * 之前每张表各写各的 colgroup，状态列落在不同的横坐标上 —— 三块面板
   * 上下叠放时，一排「就绪」绿标参差不齐。列宽收在一处，以后加列也只改
   * 这一个数组，三张表天然对齐。
   *
   * 约定：**状态列永远是最后一列、宽度永远是 18%**，列的总和恒为 100%。
   *
   * 0.44.0：新增「运行时」列（system = 系统环境 / bundled = 集成包）。
   *
   * 宽度允许重复（例如两列都是 9%）；表头 `#each` 必须用索引作 key，不能用宽度。
   */
  const COLUMN_WIDTHS = ["20%", "9%", "12%", "9%", "15%", "17%", "18%"];

  /** 运行时来源文案；空串是坏清单的回退值，显示破折号。 */
  function runtimeLabel(mode: string): string {
    if (mode === "system") return t("plugins.runtimeSystem");
    if (mode === "bundled") return t("plugins.runtimeBundled");
    return "—";
  }

  function runtimeHint(mode: string): string {
    if (mode === "system") return t("plugins.runtimeSystemHint");
    if (mode === "bundled") return t("plugins.runtimeBundledHint");
    return "";
  }

  onMount(() => {
    void ensureFresh("plugins");
  });

  /** 模型页重新扫描插件后 touch("plugins")，本页自动刷新 */
  $effect(() => {
    if (cacheHub.dirty["plugins"]) void ensureFresh("plugins");
  });

  /** 手动刷新按钮 */
  function refreshPlugins() {
    // 新解压的 PDF 引擎插件要立刻反映到导出环境与设置页下拉。
    void ensureExportEnv(true);
    void forceRefresh("plugins");
  }

  /** 三张表共用的 colgroup —— 列宽唯一来源 */
  const columns = COLUMN_WIDTHS;

  // ── 本地 OCR：单图试用（不写文稿库，不接 PDF 扫描） ──
  let ocrPluginId = $state("");
  let ocrLanguage = $state("");
  let ocrImagePath = $state("");
  let ocrBusy = $state(false);
  let ocrError = $state<string | null>(null);
  let ocrResult = $state<OcrResult | null>(null);

  const usableOcrPlugins = $derived(
    pluginsCache.ocr.filter((p) => !p.error && p.entry_exists && p.model_exists),
  );
  const selectedOcrPlugin = $derived(
    usableOcrPlugins.find((p) => p.id === ocrPluginId) ?? usableOcrPlugins[0] ?? null,
  );
  const ocrLanguageOptions = $derived(selectedOcrPlugin?.available_languages ?? []);
  const activeOcrLanguage = $derived(
    selectedOcrPlugin
      ? ocrLanguageOptions.includes(ocrLanguage)
        ? ocrLanguage
        : ocrLanguageOptions.includes(selectedOcrPlugin.default_language)
          ? selectedOcrPlugin.default_language
          : (ocrLanguageOptions[0] ?? "")
      : "",
  );

  function setOcrPlugin(event: Event) {
    ocrPluginId = (event.currentTarget as HTMLSelectElement).value;
    ocrLanguage = "";
    ocrResult = null;
    ocrError = null;
  }

  function setOcrLanguage(event: Event) {
    ocrLanguage = (event.currentTarget as HTMLSelectElement).value;
    ocrResult = null;
    ocrError = null;
  }

  function ocrLanguageLabel(key: string): string {
    const names: Record<string, string> = {
      chinese: t("plugins.ocrLanguageChinese"),
      chinese_cht: t("plugins.ocrLanguageChineseCht"),
      en: t("plugins.ocrLanguageEnglish"),
      japan: t("plugins.ocrLanguageJapanese"),
      korean: t("plugins.ocrLanguageKorean"),
      cyrillic: t("plugins.ocrLanguageCyrillic"),
    };
    return names[key] ?? key;
  }

  function ocrFileName(path: string): string {
    return path.split(/[\\/]/).pop() ?? path;
  }

  function formatOcrBox(box: OcrLine["box"]): string {
    return box.map((point) => `(${Math.round(point[0])}, ${Math.round(point[1])})`).join(" ");
  }

  function errorMessage(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  async function pickOcrImage() {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [
          {
            name: t("plugins.ocrImageFilterName"),
            extensions: ["png", "jpg", "jpeg", "bmp", "tif", "tiff", "webp"],
          },
        ],
      });
      if (typeof selected === "string") {
        ocrImagePath = selected;
        ocrResult = null;
        ocrError = null;
      }
    } catch (error) {
      ocrError = errorMessage(error);
    }
  }

  async function runOcr() {
    if (!selectedOcrPlugin) {
      ocrError = t("plugins.ocrNoUsablePlugin");
      return;
    }
    if (!ocrImagePath) {
      ocrError = t("plugins.ocrSelectImageFirst");
      return;
    }
    ocrBusy = true;
    ocrError = null;
    try {
      ocrResult = await api.ocrRecognize(
        ocrImagePath,
        activeOcrLanguage || null,
        selectedOcrPlugin.id,
      );
    } catch (error) {
      ocrError = errorMessage(error);
      ocrResult = null;
    } finally {
      ocrBusy = false;
    }
  }
</script>

<div class="page">
  {#if pluginsCache.error}
    <div class="error">{pluginsCache.error}</div>
  {/if}

  <div class="panel">
    <div class="panel-head">
      <h3>{t("plugins.localAsrTitle")}</h3>
      <button class="small-btn" onclick={refreshPlugins}>{t("plugins.refresh")}</button>
    </div>

    {#if !cacheHub.loaded["plugins"]}
      <p class="muted">{t("common.loading")}</p>
    {:else if pluginsCache.asr.length === 0}
      <div class="empty-block">
        <p>{t("plugins.localAsrEmpty")}</p>
        <ol class="steps">
          <li>
            {t("plugins.localAsrStepDownloadPrefix")}
            <a
              href="https://github.com/ggml-org/whisper.cpp/releases"
              target="_blank"
              rel="noopener noreferrer"
            >
              {t("plugins.localAsrStepDownloadLink")}
            </a>
            {t("plugins.localAsrStepDownloadSuffix")}
          </li>
          <li>
            {t("plugins.localAsrStepExtract", { path: "plugins/asr/<id>/" })}
          </li>
          <li>
            {t("plugins.localAsrStepModel", {
              model: "ggml-base.bin",
              modelsDir: "models/",
            })}
          </li>
          <li>
            {t("plugins.localAsrStepManifest", {
              manifest: "manifest.json",
              exampleDir: "plugins/asr/whisper-local/",
            })}
          </li>
        </ol>
        <p class="note">{t("plugins.localAsrNote")}</p>
      </div>
    {:else}
      <table class="plugin-table">
        <colgroup>
          {#each columns as width, i (i)}
            <col style="width: {width}" />
          {/each}
        </colgroup>
        <thead>
          <tr>
            <th>{t("plugins.columnName")}</th>
            <th>{t("plugins.columnSource")}</th>
            <th>{t("plugins.columnRuntime")}</th>
            <th>{t("plugins.columnVersion")}</th>
            <th>{t("plugins.columnType")}</th>
            <th>{t("plugins.columnCapabilities")}</th>
            <th>{t("plugins.columnStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {#each pluginsCache.asr as p (p.id)}
            <tr>
              <td title={p.name}>{p.name}</td>
              <td
                class="muted"
                title={p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              >
                {p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              </td>
              <td class="muted" title={runtimeHint(p.runtime_mode)}>
                {runtimeLabel(p.runtime_mode)}
              </td>
              <td class="mono" title={p.version}>{p.version}</td>
              <td class="muted" title={p.plugin_type}>{p.plugin_type}</td>
              <td class="muted" title={p.capabilities.join(", ")}>
                {p.capabilities.join(", ")}
              </td>
              <td>
                {#if p.error}
                  <span class="badge err" title={p.error}>{p.error}</span>
                {:else if !p.entry_exists}
                  <span class="badge err" title={t("plugins.statusExecutableMissing")}>{t("plugins.statusExecutableMissing")}</span>
                {:else if p.model_path && !p.model_exists}
                  <span class="badge warn" title={t("plugins.statusModelMissing")}>{t("plugins.statusModelMissing")}</span>
                {:else}
                  <span class="badge ok" title={t("plugins.statusReady")}>{t("plugins.statusReady")}</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <div class="panel">
    <div class="panel-head">
      <h3>{t("plugins.localEmbeddingTitle")}</h3>
      <button class="small-btn" onclick={refreshPlugins}>{t("plugins.refresh")}</button>
    </div>

    {#if !cacheHub.loaded["plugins"]}
      <p class="muted">{t("common.loading")}</p>
    {:else if pluginsCache.embedding.length === 0}
      <div class="empty-block">
        <p>{t("plugins.localEmbeddingEmpty")}</p>
        <ol class="steps">
          <li>
            {t("plugins.localEmbeddingStepDownloadPrefix")}
            <a
              href="https://github.com/ggml-org/llama.cpp/releases"
              target="_blank"
              rel="noopener noreferrer"
            >
              {t("plugins.localEmbeddingStepDownloadLink")}
            </a>
            {t("plugins.localEmbeddingStepDownloadSuffix")}
          </li>
          <li>
            {t("plugins.localEmbeddingStepExtract", { path: "plugins/embedding/<id>/" })}
          </li>
          <li>
            {t("plugins.localEmbeddingStepModel", { modelsDir: "models/" })}
          </li>
          <li>
            {t("plugins.localEmbeddingStepManifest", {
              manifest: "manifest.json",
              exampleDir: "plugins/embedding/bge-small-zh/",
            })}
          </li>
        </ol>
        <p class="note">{t("plugins.localEmbeddingNote")}</p>
      </div>
    {:else}
      <table class="plugin-table">
        <colgroup>
          {#each columns as width, i (i)}
            <col style="width: {width}" />
          {/each}
        </colgroup>
        <thead>
          <tr>
            <th>{t("plugins.columnName")}</th>
            <th>{t("plugins.columnSource")}</th>
            <th>{t("plugins.columnRuntime")}</th>
            <th>{t("plugins.columnVersion")}</th>
            <th>{t("plugins.columnModelId")}</th>
            <th>{t("plugins.columnDimension")}</th>
            <th>{t("plugins.columnStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {#each pluginsCache.embedding as p (p.id)}
            <tr>
              <td title={p.name || p.id}>{p.name || p.id}</td>
              <td
                class="muted"
                title={p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              >
                {p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              </td>
              <td class="muted" title={runtimeHint(p.runtime_mode)}>
                {runtimeLabel(p.runtime_mode)}
              </td>
              <td class="mono" title={p.version}>{p.version}</td>
              <td class="mono" title={p.model_id}>{p.model_id}</td>
              <td class="mono">{p.dimension}</td>
              <td>
                {#if p.error}
                  <span class="badge err" title={p.error}>{p.error}</span>
                {:else if !p.entry_exists}
                  <span class="badge err" title={t("plugins.statusExecutableMissing")}
                    >{t("plugins.statusExecutableMissing")}</span
                  >
                {:else if p.model_path && !p.model_exists}
                  <span class="badge warn" title={t("plugins.statusModelMissing")}
                    >{t("plugins.statusModelMissing")}</span
                  >
                {:else}
                  <span class="badge ok" title={t("plugins.statusReady")}
                    >{t("plugins.statusReady")}</span
                  >
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <div class="panel">
    <div class="panel-head">
      <h3>{t("plugins.exporterTitle")}</h3>
      <button class="small-btn" onclick={refreshPlugins}>{t("plugins.refresh")}</button>
    </div>

    <!--
      前置依赖：pandoc。无论列表是否为空都必须显示 —— 导出插件本身只是
      一个 Lua 过滤器，真正干活的是外部的 pandoc；不把这件事讲清楚，
      用户会以为装上插件就能导出。
    -->
    <div
      class="env-strip"
      class:bad={!pluginsCache.exportEnvLoading && !pluginsCache.exportEnvError && !pluginsCache.exportEnv?.pandoc_ok}
    >
      {#if pluginsCache.exportEnvLoading}
        <span class="badge warn">{t("plugins.envChecking")}</span>
      {:else if pluginsCache.exportEnvError}
        <span class="badge err">{t("plugins.envProbeFailed")}</span>
        <span class="env-text">{pluginsCache.exportEnvError}</span>
        <button class="small-btn" onclick={() => void ensureExportEnv(true)}>
          {t("plugins.envRetry")}
        </button>
      {:else}
        <span class="badge {pluginsCache.exportEnv?.pandoc_ok ? 'ok' : 'warn'}">
          pandoc
          {#if pluginsCache.exportEnv?.pandoc_ok && pluginsCache.exportEnv.pandoc_version}
            · {pluginsCache.exportEnv.pandoc_version}
          {:else}
            · {t("plugins.pandocMissingBadge")}
          {/if}
          {#if pluginsCache.exportEnv?.pandoc_source === "path"}
            {t("settings.pandocSourcePath")}
          {:else if pluginsCache.exportEnv?.pandoc_source === "configured"}
            {t("settings.pandocSourceConfigured")}
          {:else if pluginsCache.exportEnv?.pandoc_source === "plugin"}
            {t("settings.pandocSourcePlugin")}
          {/if}
        </span>
        {#if pluginsCache.exportEnv?.pandoc_ok}
          <code class="env-path" title={pluginsCache.exportEnv.pandoc_path ?? ""}>
            {pluginsCache.exportEnv.pandoc_path}
          </code>
        {:else}
          <span class="env-text">
            {t("plugins.pandocMissingHint")}
            <a href="https://pandoc.org/installing.html" target="_blank" rel="noopener noreferrer">
              {t("plugins.pandocInstallLink")}
            </a>
          </span>
        {/if}
      {/if}
    </div>

    {#if !cacheHub.loaded["plugins"]}
      <p class="muted">{t("common.loading")}</p>
    {:else if pluginsCache.exporters.length === 0}
      <div class="empty-block">
        <p>{t("plugins.exporterEmpty")}</p>
        <ol class="steps">
          <li>
            {t("plugins.exporterStepPandocPrefix")}
            <a href="https://pandoc.org/installing.html" target="_blank" rel="noopener noreferrer">
              {t("plugins.exporterStepPandocLink")}
            </a>
            {t("plugins.exporterStepPandocSuffix")}
          </li>
          <li>{t("plugins.exporterStepExtract", { path: "plugins/exporters/<id>/" })}</li>
          <li>
            {t("plugins.exporterStepReference", {
              exampleDir: "plugins/exporters/meeting-exporter/",
            })}
          </li>
          <li>{t("plugins.exporterStepPdf")}</li>
        </ol>
        <p class="note">{t("plugins.exporterNote")}</p>
      </div>
    {:else}
      <table class="plugin-table">
        <colgroup>
          {#each columns as width, i (i)}
            <col style="width: {width}" />
          {/each}
        </colgroup>
        <thead>
          <tr>
            <th>{t("plugins.columnName")}</th>
            <th>{t("plugins.columnSource")}</th>
            <th>{t("plugins.columnRuntime")}</th>
            <th>{t("plugins.columnVersion")}</th>
            <th>{t("plugins.columnSupportedFormats")}</th>
            <th>{t("plugins.columnDescription")}</th>
            <th>{t("plugins.columnStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {#each pluginsCache.exporters as p (p.id)}
            <tr>
              <td title={p.name}>{p.name}</td>
              <td
                class="muted"
                title={p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              >
                {p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              </td>
              <td class="muted" title={runtimeHint(p.runtime_mode)}>
                {runtimeLabel(p.runtime_mode)}
              </td>
              <td class="mono" title={p.version}>{p.version}</td>
              <td class="muted" title={p.supported_formats.join(", ")}>
                {p.supported_formats.join(", ") || "—"}
              </td>
              <td class="muted" title={p.description}>{p.description || "—"}</td>
              <td>
                {#if p.error}
                  <span class="badge err" title={p.error}>{p.error}</span>
                {:else if pluginsCache.exportEnvLoading}
                  <span class="badge warn">{t("plugins.envChecking")}</span>
                {:else if pluginsCache.exportEnvError}
                  <span class="badge err" title={pluginsCache.exportEnvError}>
                    {t("plugins.envProbeFailed")}
                  </span>
                {:else if !pluginsCache.exportEnv?.pandoc_ok}
                  <span class="badge warn" title={t("plugins.pandocMissingHint")}>
                    {t("plugins.statusPandocMissing")}
                  </span>
                {:else}
                  <span class="badge ok" title={t("plugins.statusReady")}>{t("plugins.statusReady")}</span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

  <div class="panel">
    <div class="panel-head">
      <h3>{t("plugins.localOcrTitle")}</h3>
      <button class="small-btn" onclick={refreshPlugins}>{t("plugins.refresh")}</button>
    </div>

    {#if !cacheHub.loaded["plugins"]}
      <p class="muted">{t("common.loading")}</p>
    {:else if pluginsCache.ocr.length === 0}
      <div class="empty-block">
        <p>{t("plugins.localOcrEmpty")}</p>
        <ol class="steps">
          <li>{t("plugins.localOcrStepExtract", { path: "plugins/ocr/<id>/" })}</li>
          <li>
            {t("plugins.localOcrStepManifest", {
              manifest: "manifest.json",
              exampleDir: "plugins/ocr/paddle-json/",
            })}
          </li>
        </ol>
        <p class="note">{t("plugins.localOcrNote")}</p>
      </div>
    {:else}
      <table class="plugin-table">
        <colgroup>
          {#each columns as width, i (i)}
            <col style="width: {width}" />
          {/each}
        </colgroup>
        <thead>
          <tr>
            <th>{t("plugins.columnName")}</th>
            <th>{t("plugins.columnSource")}</th>
            <th>{t("plugins.columnRuntime")}</th>
            <th>{t("plugins.columnVersion")}</th>
            <th>{t("plugins.columnType")}</th>
            <th>{t("plugins.columnLanguages")}</th>
            <th>{t("plugins.columnStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {#each pluginsCache.ocr as p (p.id)}
            <tr>
              <td title={p.name}>{p.name}</td>
              <td
                class="muted"
                title={p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              >
                {p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              </td>
              <td class="muted" title={runtimeHint(p.runtime_mode)}>
                {runtimeLabel(p.runtime_mode)}
              </td>
              <td class="mono" title={p.version}>{p.version}</td>
              <td class="muted" title={p.plugin_type}>{p.plugin_type}</td>
              <td class="muted" title={p.languages.join(", ")}>
                {p.languages.join(", ") || "—"}
              </td>
              <td>
                {#if p.error}
                  <span class="badge err" title={p.error}>{p.error}</span>
                {:else if !p.entry_exists}
                  <span class="badge err" title={t("plugins.statusExecutableMissing")}>
                    {t("plugins.statusExecutableMissing")}
                  </span>
                {:else if !p.model_exists}
                  <span class="badge warn" title={t("plugins.statusModelMissing")}>
                    {t("plugins.statusModelMissing")}
                  </span>
                {:else}
                  <span class="badge ok" title={t("plugins.statusReady")}>
                    {t("plugins.statusReady")}
                  </span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>

      <div class="ocr-trial">
        <h4>{t("plugins.ocrTrialTitle")}</h4>
        {#if usableOcrPlugins.length === 0}
          <p class="note">{t("plugins.ocrNoUsablePlugin")}</p>
        {:else}
          <p class="note">{t("plugins.ocrTrialHint")}</p>
          <div class="ocr-controls">
            <label class="ocr-field">
              <span>{t("plugins.ocrPluginLabel")}</span>
              <select
                class="ocr-select"
                value={selectedOcrPlugin?.id ?? ""}
                onchange={setOcrPlugin}
                disabled={ocrBusy}
              >
                {#each usableOcrPlugins as p (p.id)}
                  <option value={p.id}>{p.name}</option>
                {/each}
              </select>
            </label>
            <label class="ocr-field">
              <span>{t("plugins.ocrLanguageLabel")}</span>
              <select
                class="ocr-select"
                value={activeOcrLanguage}
                onchange={setOcrLanguage}
                disabled={ocrBusy}
              >
                {#each ocrLanguageOptions as language (language)}
                  <option value={language}>{ocrLanguageLabel(language)}</option>
                {/each}
              </select>
            </label>
            <button class="small-btn" onclick={pickOcrImage} disabled={ocrBusy}>
              {t("plugins.ocrPickImage")}
            </button>
            <span class="ocr-file" title={ocrImagePath}>
              {ocrImagePath ? ocrFileName(ocrImagePath) : t("plugins.ocrNoImage")}
            </span>
            <button
              class="small-btn primary"
              onclick={runOcr}
              disabled={ocrBusy || !ocrImagePath}
            >
              {ocrBusy ? t("plugins.ocrRecognizing") : t("plugins.ocrRecognize")}
            </button>
          </div>

          {#if ocrError}
            <div class="error ocr-error">{ocrError}</div>
          {/if}
          {#if ocrResult}
            <div class="ocr-result">
              <div class="ocr-result-head">
                <h4>{t("plugins.ocrResultTitle")}</h4>
                <span class="muted">
                  {t("plugins.ocrElapsed", { ms: ocrResult.elapsed_ms })}
                </span>
              </div>
              {#if ocrResult.lines.length === 0}
                <p class="muted">{t("plugins.ocrEmptyResult")}</p>
              {:else}
                <pre class="ocr-text">{ocrResult.text}</pre>
                <ol class="ocr-lines">
                  {#each ocrResult.lines as line, index (index)}
                    <li>
                      <div class="ocr-line-text">{line.text}</div>
                      <div class="ocr-line-meta">
                        <span>
                          {t("plugins.ocrLineMeta", {
                            index: index + 1,
                            score: line.score.toFixed(4),
                          })}
                        </span>
                        <span class="mono">
                          {t("plugins.ocrLineBox", { box: formatOcrBox(line.box) })}
                        </span>
                      </div>
                    </li>
                  {/each}
                </ol>
              {/if}
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </div>

  <div class="panel">
    <div class="panel-head">
      <h3>{t("plugins.localPdfEngineTitle")}</h3>
      <button class="small-btn" onclick={refreshPlugins}>{t("plugins.refresh")}</button>
    </div>

    {#if !cacheHub.loaded["plugins"]}
      <p class="muted">{t("common.loading")}</p>
    {:else if pluginsCache.pdfEngines.length === 0}
      <div class="empty-block">
        <p>{t("plugins.localPdfEngineEmpty")}</p>
        <ol class="steps">
          <li>
            {t("plugins.localPdfEngineStepExtract", { path: "plugins/pdf-engines/<id>/" })}
          </li>
          <li>
            {t("plugins.localPdfEngineStepManifest", {
              manifest: "manifest.json",
              exampleDir: "plugins/pdf-engines/typst/",
            })}
          </li>
        </ol>
        <p class="note">{t("plugins.localPdfEngineNote")}</p>
      </div>
    {:else}
      <table class="plugin-table">
        <colgroup>
          {#each columns as width, i (i)}
            <col style="width: {width}" />
          {/each}
        </colgroup>
        <thead>
          <tr>
            <th>{t("plugins.columnName")}</th>
            <th>{t("plugins.columnSource")}</th>
            <th>{t("plugins.columnRuntime")}</th>
            <th>{t("plugins.columnVersion")}</th>
            <th>{t("plugins.columnPdfEngineKey")}</th>
            <th>{t("plugins.columnEntry")}</th>
            <th>{t("plugins.columnStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {#each pluginsCache.pdfEngines as p (p.id)}
            <tr>
              <td title={p.name}>{p.name}</td>
              <td
                class="muted"
                title={p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              >
                {p.source === "bundled"
                  ? t("plugins.sourceBundled")
                  : t("plugins.sourceUser")}
              </td>
              <td class="muted" title={runtimeHint(p.runtime_mode)}>
                {runtimeLabel(p.runtime_mode)}
              </td>
              <td class="mono" title={p.version}>{p.version}</td>
              <td class="mono" title={p.pandoc_engine}>{p.pandoc_engine || "—"}</td>
              <td class="mono muted" title={p.description ?? p.entry_path}>
                {p.entry_path || "—"}
              </td>
              <td>
                {#if p.error}
                  <span class="badge err" title={p.error}>{p.error}</span>
                {:else if !p.entry_exists}
                  <span class="badge err" title={t("plugins.statusExecutableMissing")}>
                    {t("plugins.statusExecutableMissing")}
                  </span>
                {:else}
                  <span class="badge ok" title={t("plugins.statusReady")}>
                    {t("plugins.statusReady")}
                  </span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </div>

</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: 100%;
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
    margin-bottom: var(--space-3);
  }

  .panel-head h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  /* pandoc 依赖状态条：成功时低调，缺失时整条变警示色 */
  .env-strip {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-bottom: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    font-size: 12px;
  }

  .env-strip.bad {
    border-color: color-mix(in srgb, var(--warning) 45%, var(--border-base));
    background: color-mix(in srgb, var(--warning) 8%, transparent);
  }

  .env-text {
    color: var(--fg-muted);
    line-height: 1.7;
  }

  .env-strip a {
    color: var(--brand-accent);
  }

  .env-path {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--fg-subtle);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }

  .empty-block {
    color: var(--fg-muted);
    font-size: 13px;
  }

  .empty-block p {
    margin: 0 0 var(--space-2);
  }

  .steps {
    margin: 0 0 var(--space-3);
    padding-left: var(--space-6);
    line-height: 2;
    font-size: 12px;
  }

  .steps a {
    color: var(--brand-accent);
  }

  .note {
    margin: var(--space-2) 0 0;
    font-size: 11px;
    color: var(--fg-subtle);
    line-height: 1.9;
  }

  /*
    0.11.0：列宽固定 + 单元格省略号。
    旧版是自动布局，导出插件的长简介会把名称列撑到半屏，其余列被压扁、
    文字折成竖条。现在由 colgroup 定宽，超长内容单行截断，
    完整文字放 title 里悬浮查看。

    0.16.0：三张表共用 COLUMN_WIDTHS，状态列最后一列同宽，
    上下叠放时竖线对齐。
  */
  table.plugin-table {
    width: 100%;
    table-layout: fixed;
    border-collapse: collapse;
    font-size: 13px;
  }

  th {
    text-align: left;
    font-weight: 500;
    color: var(--fg-subtle);
    font-size: 12px;
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-base);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  td {
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-base);
    vertical-align: middle;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .mono {
    font-family: var(--font-mono);
  }

  .muted {
    color: var(--fg-subtle);
    font-size: 12px;
  }

  .badge {
    display: inline-block;
    max-width: 100%;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    vertical-align: middle;
  }

  .badge.ok {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }

  .badge.err {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }

  .badge.warn {
    background: color-mix(in srgb, var(--warning) 18%, transparent);
    color: var(--warning);
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
  }

  /* ── 本地 OCR 单图试用 ── */
  .ocr-trial {
    margin-top: var(--space-6);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border-base);
  }

  .ocr-trial h4,
  .ocr-result h4 {
    margin: 0;
    font-size: 13px;
    font-weight: 600;
  }

  .ocr-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-3);
  }

  .ocr-field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: 12px;
    color: var(--fg-subtle);
  }

  .ocr-select {
    height: var(--control-height-md);
    padding: 0 var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    font-size: 13px;
  }

  .ocr-select:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .ocr-file {
    flex: 1 1 180px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-muted);
    font-size: 12px;
    padding-bottom: var(--space-1);
  }

  .ocr-error {
    margin-top: var(--space-3);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .ocr-result {
    margin-top: var(--space-4);
  }

  .ocr-result-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
  }

  .ocr-text {
    margin: var(--space-3) 0;
    padding: var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    font-family: var(--font-mono);
    font-size: 13px;
    white-space: pre-wrap;
    word-break: break-word;
  }

  .ocr-lines {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .ocr-lines li {
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    padding: var(--space-2) var(--space-3);
  }

  .ocr-line-text {
    font-size: 13px;
    line-height: 1.6;
    word-break: break-word;
  }

  .ocr-line-meta {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin-top: var(--space-1);
    color: var(--fg-subtle);
    font-size: 11px;
  }
</style>
