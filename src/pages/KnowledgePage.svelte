<script lang="ts">
  import { onMount, tick } from "svelte";
  import {
    api,
    formatTime,
    type KbChunkRow,
    type KbDocRow,
    type PromptTemplate,
  } from "../lib/tauri";
  import {
    cacheHub,
    knowledgeCache,
    ensureFresh,
    refreshDomain,
    touch,
  } from "../lib/cache-hub.svelte";
  import { t } from "../lib/i18n.svelte";
  import { knowledgeView } from "../lib/knowledge-view.svelte";
  import { renderMarkdown } from "../lib/markdown";
  import { openUrl } from "@tauri-apps/plugin-opener";

  let { onOpen }: { onOpen: (uuid: string) => void } = $props();

  const status = $derived(knowledgeCache.status);
  let asking = $state(false);
  /** 关键词检索与语义问答**共用**的请求代次：新请求、切换视图或清空都会作废旧响应。 */
  let searchGeneration = 0;
  let rebuilding = $state(false);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  /** 已索引文档摘要列表（列表按文档分组，不按块） */
  let kbDocs = $state<KbDocRow[]>([]);
  let kbDocsLoading = $state(true);
  /** 展开的文档 uuid（null = 都收起） */
  let expandedDoc = $state<string | null>(null);
  /** 点击某篇后懒加载它的块列表 */
  let kbChunks = $state<Record<string, KbChunkRow[]>>({});
  /** 搜索输入框引用：挂载后默认聚焦，清空后也把焦点还给这里 */
  let searchInput: HTMLInputElement | undefined = $state();
  /** 两个列表（关键词命中 / 最近索引文档）整块折叠状态 */
  let hitsCollapsed = $state(false);
  let docsCollapsed = $state(false);
  /** 本次挂载是否已经尝试过自动建索引（只触发一次，失败不反复重试） */
  let autoIndexTried = false;
  /** 问答模板：本次会话按次选择；不选则用 kb_ask 的默认模板 */
  let kbTemplates = $state<PromptTemplate[]>([]);
  let kbTemplateId = $state<number>(0);
  /** 搜索框 DOM 容器（点击外部关闭历史下拉） */
  let searchFieldEl: HTMLDivElement | undefined = $state();
  /** 搜索历史（localStorage 持久化），最多 20 条 */
  const HISTORY_KEY = "voicedrawer.kb.searchHistory";
  const HISTORY_MAX = 20;
  let history = $state<string[]>([]);
  let historyOpen = $state(false);

  /** 回答里的 Markdown 链接：阻止 WebView 直接导航离开应用，改为交给系统默认程序打开。 */
  async function onAnswerClick(event: MouseEvent) {
    const anchor = (event.target as HTMLElement | null)?.closest(".answer-markdown a");
    if (!anchor) return;
    event.preventDefault();
    const href = anchor.getAttribute("href");
    if (!href) return;
    try {
      await openUrl(href);
    } catch (e) {
      error = String(e);
    }
  }

  onMount(async () => {
    await refreshDocs();
    try {
      kbTemplates = await api.llmTemplateList("kb_ask");
    } catch {
      kbTemplates = [];
    }
    await tick();
    searchInput?.focus();
    loadHistory();
    void maybeAutoIndex();
  });

  function loadHistory() {
    try {
      const raw = localStorage.getItem(HISTORY_KEY);
      const arr = raw ? JSON.parse(raw) : [];
      if (Array.isArray(arr)) {
        history = arr
          .filter((x): x is string => typeof x === "string" && x.trim().length > 0)
          .slice(0, HISTORY_MAX);
      }
    } catch {
      history = [];
    }
  }

  function saveHistory() {
    try {
      localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
    } catch {
      /* 存储不可用时忽略（历史仅是本机便利功能） */
    }
  }

  function pushHistory(q: string) {
    const v = q.trim();
    if (!v) return;
    history = [v, ...history.filter((x) => x !== v)].slice(0, HISTORY_MAX);
    saveHistory();
  }

  function removeHistory(q: string) {
    history = history.filter((x) => x !== q);
    saveHistory();
  }

  function clearHistory() {
    history = [];
    historyOpen = false;
    saveHistory();
  }

  function pickHistory(q: string) {
    knowledgeView.question = q;
    historyOpen = false;
    void keywordSearch();
  }

  /** 窗口级 Esc：输入框失焦（点了按钮/下拉/结果项）后也能清空搜索 */
  function handleGlobalKey(e: KeyboardEvent) {
    if (e.key !== "Escape") return;
    if (historyOpen) {
      historyOpen = false;
      e.preventDefault();
      return;
    }
    if (
      knowledgeView.question ||
      knowledgeView.hits.length > 0 ||
      knowledgeView.answer ||
      knowledgeView.searched
    ) {
      e.preventDefault();
      clearSearch();
    }
  }

  function handleWindowMouseDown(e: MouseEvent) {
    if (!historyOpen) return;
    if (searchFieldEl && e.target instanceof Node && !searchFieldEl.contains(e.target)) {
      historyOpen = false;
    }
  }

  /**
   * 打开知识库时，只有「尚未建立索引」（没有任何块）才自动触发一次构建。
   * 已有索引后的内容变化走增量同步（kbSyncTranscript / request_kb_sync），
   * 不在这里每次进页面都全量重建。
   */
  async function maybeAutoIndex() {
    if (autoIndexTried) return;
    const st = knowledgeCache.status;
    if (!st || !st.enabled || st.stale || st.error) return;
    if (st.chunk_count > 0) return;
    autoIndexTried = true;
    await rebuild();
  }

  /** 重建索引 / 文稿删除后 touch("kb")，本页自动刷新 */
  $effect(() => {
    if (cacheHub.dirty["kb"]) void refreshDocs();
  });

  /** 文档列表请求代次：并发加载（刷新/重建/自动刷新）时只允许最新一次写回 */
  let docsGeneration = 0;
  /** 文档刷新代次：多个入口并发触发时，只有最新一次在状态刷新后真正拉列表 */
  let docsRequestGen = 0;

  /** 先等知识库状态刷新完，再拉文档列表；并发触发在 await 后作废，避免重复 IPC */
  async function refreshDocs(): Promise<void> {
    const req = ++docsRequestGen;
    await ensureFresh("kb");
    if (req !== docsRequestGen) return;
    await loadDocs();
  }

  /** 同一时刻只保留一个文档列表 IPC：并发触发共享在途请求，旧响应凭代次作废 */
  let docsLoadInflight: Promise<void> | null = null;

  function loadDocs(): Promise<void> {
    if (docsLoadInflight) return docsLoadInflight;
    const gen = ++docsGeneration;
    const run = (async () => {
      kbDocsLoading = true;
      try {
        const docs = await api.kbDocuments();
        if (gen !== docsGeneration) return;
        kbDocs = docs;
      } catch (e) {
        if (gen !== docsGeneration) return;
        error = e instanceof Error ? e.message : String(e);
      } finally {
        if (gen === docsGeneration) kbDocsLoading = false;
        docsLoadInflight = null;
      }
    })();
    docsLoadInflight = run;
    return run;
  }

  /** 点击文档：首次展开时拉取块列表（懒加载，列表里不做 N 次查询） */
  async function toggleDoc(uuid: string) {
    if (expandedDoc === uuid) {
      expandedDoc = null;
      return;
    }
    expandedDoc = uuid;
    if (kbChunks[uuid]) return;
    try {
      const chunks = await api.kbDocumentChunks(uuid);
      kbChunks = { ...kbChunks, [uuid]: chunks };
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  /** 摘要是「首块前 120 字」，不是 LLM 生成的概述 —— 如实截断，不假装是摘要 */
  function excerpt120(text: string): string {
    const chars = Array.from(text);
    return chars.length > 120 ? `${chars.slice(0, 120).join("")}…` : text;
  }

  /** 清空关键词并回到「已索引文档」列表：清空按钮与 Esc 共用 */
  function clearSearch() {
    // 作废在途的关键词检索/问答：慢响应回来后不能把刚清掉的结果又写回界面。
    searchGeneration += 1;
    asking = false;
    knowledgeView.question = "";
    knowledgeView.hits = [];
    knowledgeView.searched = false;
    knowledgeView.answer = null;
    hitsCollapsed = false;
    // 清空搜索 = 回到最近索引文档列表
    docsCollapsed = false;
    historyOpen = false;
    searchInput?.focus();
  }

  /** 搜索历史：按时间倒序存，去重后最多 20 条 */

  /** 关键词检索 */
  async function keywordSearch() {
    const query = knowledgeView.question.trim();
    const gen = ++searchGeneration;
    asking = false; // 旧问答已作废；它的 finally 会被代次守卫跳过，这里负责复位标记
    if (!query) {
      knowledgeView.hits = [];
      knowledgeView.searched = false;
      return;
    }
    error = null;
    knowledgeView.searched = false;
    // 切到关键词检索时清掉上一次问答结果，避免旧答案被误读成
    // 这次检索的产物。
    knowledgeView.answer = null;
    try {
      const hits = await api.searchTranscripts(query, 30);
      if (gen !== searchGeneration) return;
      knowledgeView.hits = hits;
      knowledgeView.searched = true;
      pushHistory(query);
      // 展示搜索结果时把下方的「最近索引文档」列表折叠起来
      hitsCollapsed = false;
      docsCollapsed = hits.length > 0;
    } catch (e) {
      if (gen !== searchGeneration) return;
      error = e instanceof Error ? e.message : String(e);
      knowledgeView.hits = [];
      knowledgeView.searched = false;
      docsCollapsed = false;
    }
  }

  /** 语义问答（RAG） */
  async function ask() {
    const query = knowledgeView.question.trim();
    if (!query) return;
    const gen = ++searchGeneration;
    pushHistory(query);
    asking = true;
    error = null;
    knowledgeView.answer = null;
    // 问答与关键词检索是两种结果视图，切过来时收起旧命中。
    knowledgeView.hits = [];
    knowledgeView.searched = false;
    try {
      const answer = await api.kbAsk(query, kbTemplateId || null);
      if (gen !== searchGeneration) return;
      knowledgeView.answer = answer;
    } catch (e) {
      if (gen !== searchGeneration) return;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      if (gen === searchGeneration) asking = false;
    }
  }

  async function rebuild() {
    rebuilding = true;
    error = null;
    notice = null;
    try {
      const n = await api.kbRebuild();
      notice = t("knowledge.rebuildCompleted", { n });
      // 先只置脏 tasks；kb 由 refreshDomain 统一 touch + 刷新，避免重复 bump。
      touch("tasks");
      await refreshDomain("kb");
      await refreshDocs();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      rebuilding = false;
    }
  }

  /** 知识库是否在设置中启用 */
  const enabled = $derived(status?.enabled ?? false);
  /** 已建索引且签名与当前 provider 一致 —— 只有这时语义问答才有意义 */
  const ready = $derived(
    !!status && status.enabled && status.chunk_count > 0 && !status.stale,
  );
  /** 悬停提示：过去平铺的维度 / 模型 / 引擎信息 */
  const indexInfo = $derived(
    [
      status?.dimension ? t("knowledge.dimension", { n: status.dimension }) : null,
      status?.model ?? null,
      status
        ? status.provider === "local"
          ? t("knowledge.providerLocal", { id: status.plugin_id ?? "-" })
          : t("knowledge.providerRemote")
        : null,
    ]
      .filter(Boolean)
      .join(" · "),
  );
</script>

<svelte:window onmousedown={handleWindowMouseDown} onkeydown={handleGlobalKey} onclick={onAnswerClick} />

<div class="page">
  <div class="panel search-panel">
    <div class="head-row">
      <h3>{t("knowledge.title")}</h3>
      <div class="status-chips">
        {#if status}
          {#if !status.enabled}
            <span class="chip">{t("knowledge.disabledChip")}</span>
          {:else}
            <span class="chip" class:ok={ready}>
              {status.chunk_count > 0
                ? t("knowledge.indexedChunks", { n: status.chunk_count })
                : t("knowledge.notIndexed")}
            </span>
          {/if}
          {#if status.indexed_at}
            <span class="chip dim" title={indexInfo}>
              {t("knowledge.updatedAt", { time: formatTime(status.indexed_at) })}
            </span>
          {/if}
          {#if status.stale}
            <span class="chip warn">{t("knowledge.staleChip")}</span>
          {/if}
        {/if}
        <button class="small-btn" onclick={rebuild} disabled={rebuilding || !enabled}>
          {rebuilding ? t("knowledge.rebuilding") : t("knowledge.rebuildIndex")}
        </button>
      </div>
    </div>

    <div class="search-row">
      <div class="search-field" bind:this={searchFieldEl}>
        <input
          bind:this={searchInput}
          placeholder={t("knowledge.searchPlaceholder")}
          bind:value={knowledgeView.question}
          onfocus={() => (historyOpen = true)}
          onclick={() => (historyOpen = true)}
          onkeydown={(e) => {
            // 回车只做关键词检索；语义问答保留为明确的按钮动作，
            // 避免用户以为自己在搜关键词、实际却触发了 LLM 调用。
            // 输入法候选框里的回车（isComposing）不能当成提交。
            if (e.key === "Enter" && !e.isComposing) {
              e.preventDefault();
              void keywordSearch();
            }
          }}
        />
        {#if knowledgeView.question}
          <button
            class="clear-btn"
            title={t("knowledge.clear")}
            aria-label={t("knowledge.clear")}
            onclick={clearSearch}
          >
            ×
          </button>
        {/if}
        {#if historyOpen && history.length > 0}
          <div class="history-panel">
            <div class="history-head">{t("knowledge.searchHistory")}</div>
            {#each history as h (h)}
              <div class="history-item">
                <button class="history-text" onclick={() => pickHistory(h)}>{h}</button>
                <button
                  class="history-del"
                  title={t("knowledge.removeHistory")}
                  aria-label={t("knowledge.removeHistory")}
                  onclick={() => removeHistory(h)}
                >
                  ×
                </button>
              </div>
            {/each}
            <button class="history-clear" onclick={clearHistory}>
              {t("knowledge.clearHistory")}
            </button>
          </div>
        {/if}
      </div>
      {#if ready}
        {#if kbTemplates.length > 0}
          <select
            class="small-select"
            bind:value={kbTemplateId}
            title={t("prompt.templateLabel")}
            aria-label={t("prompt.templateLabel")}
          >
            <option value={0}>{t("prompt.templateDefault")}</option>
            {#each kbTemplates as tpl (tpl.id)}
              <option value={tpl.id}>{tpl.name}</option>
            {/each}
          </select>
        {/if}
        <button class="small-btn primary" onclick={ask} disabled={asking}>
          {asking ? t("knowledge.thinking") : t("knowledge.ask")}
        </button>
      {/if}
      <button class="small-btn" onclick={keywordSearch}>{t("knowledge.keywordSearch")}</button>
    </div>

    {#if !enabled}
      <div class="notice">{t("knowledge.disabledHint")}</div>
    {:else if status && status.error}
      <div class="notice">{status.error}</div>
    {:else if status?.stale}
      <div class="notice">{t("knowledge.staleHint")}</div>
    {:else if !ready}
      <div class="notice">{t("knowledge.vectorIndexMissing")}</div>
    {/if}
    {#if notice}
      <div class="notice ok">{notice}</div>
    {/if}
    {#if error}
      <div class="error">{error}</div>
    {/if}

    {#if knowledgeView.answer}
      <div class="answer-box">
        <div class="answer-head">
          <div class="answer-label">{t("knowledge.answerLabel")}</div>
          {#if knowledgeView.answer.status === "weak_evidence"}
            <span class="chip warn">{t("knowledge.answerWeakBadge")}</span>
          {/if}
        </div>
        <div class="answer-text">
          {#if knowledgeView.answer.empty || knowledgeView.answer.status === "no_evidence"}
            {t("knowledge.answerEmpty")}
          {:else if knowledgeView.answer.status === "empty_answer"}
            {t("knowledge.answerUnavailable")}
          {:else}
            <div class="answer-markdown">{@html renderMarkdown(knowledgeView.answer.answer)}</div>
          {/if}
        </div>
        {#if knowledgeView.answer.sources.length > 0}
          <div class="sources">
            <div class="answer-label">{t("knowledge.sourcesLabel")}</div>
            {#each knowledgeView.answer.sources as src, i (src.transcript_uuid + i)}
              <button class="source" onclick={() => onOpen(src.transcript_uuid)}>
                <span class="source-idx">[{i + 1}]</span>
                <span class="source-title">{src.title}</span>
                {#if src.retrieval === "keyword"}
                  <span class="source-score mono">{t("knowledge.sourceKeyword")}</span>
                {:else}
                  <span class="source-score mono">{src.score.toFixed(3)}</span>
                {/if}
                <span class="source-snippet">{src.snippet}</span>
              </button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if knowledgeView.hits.length > 0}
      <div class="section-head">
        <div class="answer-label">
          {t("knowledge.keywordHits", { n: knowledgeView.hits.length })}
        </div>
        <button
          class="tiny-btn"
          aria-expanded={!hitsCollapsed}
          onclick={() => (hitsCollapsed = !hitsCollapsed)}
        >
          {hitsCollapsed ? t("knowledge.expand") : t("knowledge.collapse")}
        </button>
      </div>
      {#if !hitsCollapsed}
        <div class="hit-list">
          {#each knowledgeView.hits as h (h.transcript_uuid)}
            <button class="hit" onclick={() => onOpen(h.transcript_uuid)}>
              <div class="hit-title">{h.title}</div>
              <div class="hit-snippet">{h.snippet}</div>
              <div class="hit-time">{formatTime(h.updated_at)}</div>
            </button>
          {/each}
        </div>
      {/if}
    {:else if knowledgeView.searched && !error}
      <div class="notice">{t("knowledge.noHits")}</div>
    {/if}
  </div>

  <div class="panel">
    <div class="head-row">
      <h3>{t("knowledge.index.title")}</h3>
      <div class="head-actions">
        <span class="chip dim">{t("knowledge.index.count", { n: kbDocs.length })}</span>
        <button
          class="tiny-btn"
          aria-expanded={!docsCollapsed}
          onclick={() => (docsCollapsed = !docsCollapsed)}
        >
          {docsCollapsed ? t("knowledge.expand") : t("knowledge.collapse")}
        </button>
      </div>
    </div>
    {#if !docsCollapsed}
      {#if kbDocsLoading}
        <p class="muted">{t("knowledge.index.loading")}</p>
      {:else if kbDocs.length === 0}
        <p class="muted">{t("knowledge.index.empty")}</p>
      {:else}
        <p class="muted index-note">{t("knowledge.index.excerptNote")}</p>
        <div class="doc-index-list">
          {#each kbDocs as doc (doc.transcript_uuid)}
            <div class="doc-index-item">
              <div class="doc-row-wrap">
              <button class="doc-row" onclick={() => toggleDoc(doc.transcript_uuid)}>
                <span class="doc-title">{doc.title}</span>
                <span class="badge">
                  {doc.source_kind === "final"
                    ? t("knowledge.index.final")
                    : t("knowledge.index.raw")}
                </span>
                <span class="muted">{t("knowledge.index.chunks", { n: doc.chunk_count })}</span>
                <span class="muted">
                  {doc.indexed_at
                    ? t("knowledge.index.indexedAt", { time: formatTime(doc.indexed_at) })
                    : "—"}
                </span>
              </button>
              <button
                class="tiny-btn doc-open"
                title={t("knowledge.openDoc")}
                onclick={() => onOpen(doc.transcript_uuid)}
              >
                {t("knowledge.openDoc")}
              </button>
              </div>
              <div class="doc-excerpt">{excerpt120(doc.excerpt)}</div>
              {#if expandedDoc === doc.transcript_uuid}
                <div class="chunk-list">
                  {#if (kbChunks[doc.transcript_uuid] ?? []).length === 0}
                    <p class="muted">{t("knowledge.index.noChunks")}</p>
                  {:else}
                    {#each kbChunks[doc.transcript_uuid] as chunk (chunk.chunk_idx)}
                      <div class="chunk">
                        <span class="chunk-idx">#{chunk.chunk_idx + 1}</span>
                        <span class="chunk-text">{chunk.text}</span>
                      </div>
                    {/each}
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </div>

  <div class="panel">
    <h3>{t("knowledge.notesTitle")}</h3>
    <ul class="notes">
      <li>{@html t("knowledge.note.keywordSearch")}</li>
      <li>{@html t("knowledge.note.semanticAsk")}</li>
      <li>{@html t("knowledge.note.embeddingModelSwitch")}</li>
      <li>{t("knowledge.note.searchScope")}</li>
    </ul>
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

  .panel h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: var(--space-3);
    gap: var(--space-3);
    flex-wrap: wrap;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }

  .section-head .answer-label {
    margin-bottom: 0;
  }

  .status-chips {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .chip {
    font-size: 11px;
    padding: 1px var(--space-2);
    border-radius: var(--radius-sm);
    background: var(--bg-hover);
    color: var(--fg-subtle);
  }

  .chip.ok {
    background: color-mix(in srgb, var(--success) 16%, transparent);
    color: var(--success);
  }

  .chip.dim {
    font-family: var(--font-mono);
  }

  /* 索引签名与当前 provider 不一致 —— 必须重建，用警告色而不是错误色 */
  .chip.warn {
    background: color-mix(in srgb, var(--warning) 16%, transparent);
    color: var(--warning);
  }

  .search-row {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin-bottom: var(--space-3);
  }

  .search-row input {
    flex: 1;
    height: 32px;
    box-sizing: border-box;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
  }

  .search-field {
    position: relative;
    flex: 1 1 auto;
    display: flex;
  }

  .search-field input {
    width: 100%;
    /* 给右侧清空按钮留位置，长关键词不会被按钮盖住 */
    padding-right: 34px;
  }

  .clear-btn {
    position: absolute;
    right: 6px;
    top: 50%;
    transform: translateY(-50%);
    width: 22px;
    height: 22px;
    line-height: 1;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--fg-subtle);
    font-size: 15px;
  }

  .clear-btn:hover {
    background: var(--bg-hover);
    color: var(--fg-base);
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--warning) 8%, transparent);
    border-left: 3px solid var(--warning);
    border-radius: var(--radius-sm);
    color: var(--fg-muted);
    font-size: 12px;
    margin-bottom: var(--space-3);
    line-height: 1.8;
  }

  .notice.ok {
    background: color-mix(in srgb, var(--success) 10%, transparent);
    border-left-color: var(--success);
    color: var(--success);
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: color-mix(in srgb, var(--danger) 10%, transparent);
    border-left: 3px solid var(--danger);
    border-radius: var(--radius-sm);
    color: var(--danger);
    font-size: 12px;
    margin-bottom: var(--space-3);
  }

  .answer-box {
    background: var(--bg-elevated);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    padding: var(--space-4);
    margin-bottom: var(--space-4);
  }

  .answer-label {
    font-size: 11px;
    color: var(--fg-subtle);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: var(--space-2);
  }

  .answer-head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }

  .answer-head .answer-label {
    margin-bottom: 0;
  }

  .answer-text {
    font-size: 13px;
    line-height: 1.9;
    color: var(--fg-base);
  }

  /* 回答来自 LLM 的 Markdown，经纯模块 renderMarkdown 转义/渲染后再插入 DOM */
  .answer-markdown :global(h1) { font-size: 20px; margin: 0 0 var(--space-3); }
  .answer-markdown :global(h2) {
    font-size: 16px;
    margin: var(--space-4) 0 var(--space-2);
    padding-bottom: var(--space-1);
    border-bottom: 1px solid var(--border-base);
  }
  .answer-markdown :global(h3) { font-size: 14px; margin: var(--space-3) 0 var(--space-2); }
  .answer-markdown :global(h4),
  .answer-markdown :global(h5),
  .answer-markdown :global(h6) { font-size: 13px; margin: var(--space-3) 0 var(--space-2); }
  .answer-markdown :global(p) { margin: var(--space-2) 0; }
  .answer-markdown :global(ul),
  .answer-markdown :global(ol) { margin: var(--space-2) 0; padding-left: var(--space-6); }
  .answer-markdown :global(li) { margin: var(--space-1) 0; }
  .answer-markdown :global(code) {
    font-family: var(--font-mono);
    font-size: 12px;
    background: var(--bg-hover);
    padding: 1px 4px;
    border-radius: 3px;
  }
  .answer-markdown :global(pre) {
    background: var(--bg-hover);
    padding: var(--space-3);
    border-radius: var(--radius-md);
    overflow-x: auto;
  }
  .answer-markdown :global(pre code) { background: none; padding: 0; }
  .answer-markdown :global(blockquote) {
    margin: var(--space-2) 0;
    padding-left: var(--space-3);
    border-left: 3px solid var(--border-strong);
    color: var(--fg-muted);
  }
  .answer-markdown :global(table) {
    border-collapse: collapse;
    width: 100%;
    margin: var(--space-3) 0;
    font-size: 12px;
  }
  .answer-markdown :global(th),
  .answer-markdown :global(td) {
    border: 1px solid var(--border-base);
    padding: var(--space-1) var(--space-2);
    text-align: left;
  }
  .answer-markdown :global(th) { background: var(--bg-hover); }
  .answer-markdown :global(hr) {
    border: none;
    border-top: 1px solid var(--border-base);
    margin: var(--space-4) 0;
  }
  .answer-markdown :global(a) { color: var(--brand-accent); }
  .answer-markdown :global(> :first-child) { margin-top: 0; }
  .answer-markdown :global(> :last-child) { margin-bottom: 0; }

  .sources {
    margin-top: var(--space-4);
    padding-top: var(--space-3);
    border-top: 1px solid var(--border-base);
  }

  .source {
    display: grid;
    grid-template-columns: 28px 1fr auto;
    gap: var(--space-1) var(--space-2);
    width: 100%;
    text-align: left;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-surface);
    color: inherit;
    margin-bottom: var(--space-1);
    font-size: 12px;
  }

  .source:hover {
    border-color: var(--brand-accent);
  }

  .source-idx {
    color: var(--brand-accent);
    font-weight: 600;
  }

  .source-title {
    font-weight: 500;
  }

  .source-score {
    color: var(--fg-subtle);
    font-size: 11px;
  }

  .source-snippet {
    grid-column: 2 / -1;
    color: var(--fg-muted);
    font-size: 11px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hit-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .hit {
    text-align: left;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    padding: var(--space-3);
    color: inherit;
  }

  .hit:hover {
    border-color: var(--brand-accent);
  }

  .hit-title {
    font-weight: 500;
    margin-bottom: var(--space-1);
  }

  .hit-snippet {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    font-size: 12px;
    color: var(--fg-muted);
    line-height: 1.7;
  }

  .hit-time {
    font-size: 11px;
    color: var(--fg-subtle);
    margin-top: var(--space-1);
  }

  .notes {
    margin: 0;
    padding-left: var(--space-6);
    font-size: 12px;
    color: var(--fg-muted);
    line-height: 2;
  }

  .muted {
    color: var(--fg-muted);
    font-size: 12px;
  }

  .index-note {
    margin: 0 0 var(--space-2);
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .doc-index-list {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .doc-index-item {
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    padding: var(--space-2) var(--space-3);
  }

  .doc-row {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
    width: 100%;
    text-align: left;
    border: none;
    background: none;
    padding: 0;
    color: inherit;
  }

  .doc-title {
    font-weight: 600;
    font-size: 13px;
  }

  .badge {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    color: var(--fg-muted);
    font-size: 10px;
  }

  .doc-excerpt {
    margin-top: var(--space-1);
    color: var(--fg-muted);
    font-size: 12px;
    line-height: 1.7;
  }

  .chunk-list {
    margin-top: var(--space-2);
    padding-top: var(--space-2);
    border-top: 1px solid var(--border-base);
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .chunk {
    display: flex;
    gap: var(--space-2);
    font-size: 12px;
    line-height: 1.7;
  }

  .chunk-idx {
    flex: 0 0 auto;
    font-family: var(--font-mono);
    color: var(--fg-subtle);
    font-size: 11px;
  }

  .chunk-text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--fg-base);
  }

  .history-panel {
    position: absolute;
    top: calc(100% + 2px);
    left: 0;
    right: 0;
    z-index: 20;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    box-shadow: 0 6px 18px rgba(0, 0, 0, 0.18);
    padding: var(--space-1) 0;
    max-height: 320px;
    overflow-y: auto;
  }

  .history-head {
    padding: var(--space-1) var(--space-3);
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .history-item {
    display: flex;
    align-items: center;
  }

  .history-text {
    flex: 1;
    min-width: 0;
    text-align: left;
    padding: var(--space-1) var(--space-3);
    border: none;
    background: none;
    color: var(--fg-base);
    font-size: 12px;
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .history-text:hover {
    background: var(--bg-surface);
  }

  .history-del {
    flex: 0 0 auto;
    border: none;
    background: none;
    color: var(--fg-subtle);
    padding: 2px 8px;
    font-size: 13px;
    cursor: pointer;
  }

  .history-del:hover {
    color: var(--danger);
  }

  .history-clear {
    display: block;
    width: 100%;
    text-align: center;
    padding: var(--space-1) var(--space-3);
    margin-top: var(--space-1);
    border: none;
    border-top: 1px solid var(--border-base);
    background: none;
    color: var(--fg-muted);
    font-size: 11px;
    cursor: pointer;
  }

  .history-clear:hover {
    color: var(--danger);
  }

  .doc-row-wrap {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }

  .doc-row-wrap .doc-row {
    flex: 1 1 auto;
    min-width: 0;
    width: auto;
  }

  .doc-open {
    flex: 0 0 auto;
  }
</style>
