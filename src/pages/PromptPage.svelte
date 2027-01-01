<script lang="ts">
  /**
   * 提示词管理（独立页面）。
   *
   * 一个模板 = 一个场景的完整配方：用户提示词 + 三段系统提示词。
   * 页面上方是**场景**（哪些地方会用到 LLM），下方是该场景的模板列表，
   * 其中标「使用中」的那条就是实际生效的。
   *
   * 内置预设只读：只能克隆成自己的副本再改 —— 否则改坏了就再也回不到
   * 出厂提示词。克隆出来的副本**不会**自动设为默认，需要用户显式点一下，
   * 避免「我只是想看看」直接改掉线上行为。
   */
  import { onMount } from "svelte";
  import { api, type PromptTemplate } from "../lib/tauri";
  import { t } from "../lib/i18n.svelte";
  import { askConfirm, askText } from "../lib/dialog.svelte";

  /** 本轮真正有执行落点的场景；其余场景（访谈/课程/翻译）待后续接入 */
  const SCOPES = [
    { id: "transcribe", labelKey: "prompt.scopeTranscribe", hintKey: "prompt.scopeTranscribeHint" },
    { id: "summarize", labelKey: "prompt.scopeSummarize", hintKey: "prompt.scopeSummarizeHint" },
    { id: "polish", labelKey: "prompt.scopePolish", hintKey: "prompt.scopePolishHint" },
    { id: "kb_ask", labelKey: "prompt.scopeKb", hintKey: "prompt.scopeKbHint" },
  ] as const;

  let items = $state<PromptTemplate[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let scope = $state<string>("transcribe");
  /** 当前展开只读预览的模板 id */
  let viewingId = $state<number | null>(null);

  /** 正在编辑的模板；`id` 为 null 表示新建 */
  let draft = $state<{
    id: number | null;
    name: string;
    description: string;
    applies_to: string;
    system_prompt: string;
    map_system_prompt: string;
    reduce_system_prompt: string;
    prompt: string;
  } | null>(null);
  let saving = $state(false);

  const scoped = $derived(items.filter((x) => x.applies_to === scope));
  /** 当前场景的定义（永远命中：scope 只可能取 SCOPES 里的 id） */
  const currentScope = $derived(SCOPES.find((s) => s.id === scope) ?? SCOPES[0]);

  async function load() {
    loading = true;
    error = null;
    try {
      items = await api.llmTemplateList();
    } catch (e) {
      error = text(e);
    } finally {
      loading = false;
    }
  }

  onMount(load);

  function text(e: unknown): string {
    return e instanceof Error ? e.message : String(e);
  }

  function scopeLabel(id: string): string {
    const s = SCOPES.find((x) => x.id === id);
    return s ? t(s.labelKey) : id;
  }

  function openNew() {
    error = null;
    notice = null;
    viewingId = null;
    draft = {
      id: null,
      name: "",
      description: "",
      applies_to: scope,
      system_prompt: "",
      map_system_prompt: "",
      reduce_system_prompt: "",
      prompt:
        scope === "kb_ask"
          ? "{{context}}\n\n{{question}}"
          : scope === "transcribe"
            ? ""
            : "{{transcript}}",
    };
  }

  function openEdit(tpl: PromptTemplate) {
    error = null;
    notice = null;
    viewingId = null;
    draft = {
      id: tpl.id,
      name: tpl.name,
      description: tpl.description ?? "",
      applies_to: tpl.applies_to,
      system_prompt: tpl.system_prompt ?? "",
      map_system_prompt: tpl.map_system_prompt ?? "",
      reduce_system_prompt: tpl.reduce_system_prompt ?? "",
      prompt: tpl.prompt,
    };
  }

  async function save() {
    if (!draft || saving) return;
    if (!draft.name.trim()) {
      error = t("prompt.nameRequired");
      return;
    }
    saving = true;
    error = null;
    try {
      await api.llmTemplateSave({
        id: draft.id,
        name: draft.name.trim(),
        description: draft.description.trim() || null,
        template_type: draft.applies_to === "summarize" ? "meeting" : "custom",
        prompt: draft.prompt,
        system_prompt: draft.system_prompt,
        map_system_prompt: draft.map_system_prompt,
        reduce_system_prompt: draft.reduce_system_prompt,
        applies_to: draft.applies_to,
        // 该场景还没有自己的模板时，新建的这条直接生效
        is_default: draft.id === null && scoped.length === 0,
      });
      draft = null;
      notice = t("prompt.saved");
      await load();
    } catch (e) {
      error = text(e);
    } finally {
      saving = false;
    }
  }

  async function cloneTemplate(tpl: PromptTemplate) {
    error = null;
    notice = null;
    const name = await askText({
      title: t("prompt.clonePrompt"),
      value: `${tpl.name} 副本`,
    });
    if (name === null) return;
    try {
      await api.llmTemplateClone(tpl.id, name.trim() || null);
      notice = t("prompt.cloned");
      await load();
    } catch (e) {
      error = text(e);
    }
  }

  function toggleView(id: number) {
    viewingId = viewingId === id ? null : id;
  }

  async function setDefault(id: number) {
    error = null;
    try {
      await api.llmTemplateSetDefault(id);
      await load();
    } catch (e) {
      error = text(e);
    }
  }

  async function remove(id: number) {
    if (!(await askConfirm(t("prompt.confirmDelete"), { danger: true }))) return;
    error = null;
    try {
      await api.llmTemplateDelete(id);
      if (viewingId === id) viewingId = null;
      await load();
    } catch (e) {
      error = text(e);
    }
  }
</script>

<div class="page">
  <div class="toolbar">
    {#each SCOPES as s (s.id)}
      <button
        class="chip-btn"
        class:active={scope === s.id}
        onclick={() => {
          scope = s.id;
          viewingId = null;
        }}
      >
        {t(s.labelKey)}
      </button>
    {/each}
    <div class="spacer"></div>
    <button class="small-btn primary" onclick={openNew}>{t("prompt.newCustom")}</button>
  </div>

  <p class="hint">{t(currentScope.hintKey)}</p>

  {#if error}
    <div class="error">{error}</div>
  {/if}
  {#if notice}
    <div class="notice">{notice}</div>
  {/if}

  {#if loading}
    <p class="hint">{t("settings.loading")}</p>
  {:else if scoped.length === 0}
    <p class="hint">{t("prompt.empty")}</p>
  {:else}
    <ul class="tpl-list">
      {#each scoped as tpl (tpl.id)}
        <li class="tpl-item" class:in-use={tpl.is_default}>
          <div class="tpl-row">
            <button
              type="button"
              class="tpl-main"
              aria-expanded={viewingId === tpl.id}
              aria-controls={`tpl-detail-${tpl.id}`}
              onclick={() => toggleView(tpl.id)}
            >
              <span class="tpl-name">
                {tpl.name}
                {#if tpl.is_builtin}
                  <span class="chip">{t("prompt.builtinBadge")}</span>
                {/if}
                {#if tpl.is_default}
                  <span class="chip in-use-chip">{t("prompt.inUse")}</span>
                {/if}
              </span>
              <span class="tpl-summary">
                {tpl.description?.trim() || ""}
              </span>
            </button>
            <div class="tpl-actions">
              <button
                type="button"
                class="tiny-btn"
                aria-expanded={viewingId === tpl.id}
                aria-controls={`tpl-detail-${tpl.id}`}
                onclick={() => toggleView(tpl.id)}
              >
                {viewingId === tpl.id ? t("prompt.collapse") : t("prompt.view")}
              </button>
              {#if tpl.is_builtin}
                <!-- 预设只读：只能克隆 -->
                <button class="tiny-btn" onclick={() => cloneTemplate(tpl)}>
                  {t("prompt.clone")}
                </button>
              {:else}
                <button class="tiny-btn" onclick={() => openEdit(tpl)}>{t("prompt.edit")}</button>
              {/if}
              {#if !tpl.is_default}
                <button class="tiny-btn" onclick={() => setDefault(tpl.id)}>
                  {t("prompt.setDefault")}
                </button>
              {/if}
              {#if !tpl.is_builtin && !tpl.is_default}
                <button class="tiny-btn danger" onclick={() => remove(tpl.id)}>
                  {t("common.delete")}
                </button>
              {/if}
            </div>
          </div>
          {#if viewingId === tpl.id}
            <div class="tpl-detail" id={`tpl-detail-${tpl.id}`}>
              {#if tpl.applies_to === "kb_ask"}
                <p class="detail-note">{t("prompt.kbContractNote")}</p>
              {/if}
              {#if tpl.applies_to !== "transcribe"}
                <div class="prompt-field">
                  <span class="prompt-label">{t("prompt.fieldSystem")}</span>
                  <pre class="prompt-text"
                    >{tpl.system_prompt?.trim()
                      ? tpl.system_prompt
                      : t("prompt.inheritBuiltin")}</pre
                  >
                </div>
              {/if}
              {#if tpl.applies_to === "summarize"}
                <div class="prompt-field">
                  <span class="prompt-label">{t("prompt.fieldMap")}</span>
                  <pre class="prompt-text"
                    >{tpl.map_system_prompt?.trim()
                      ? tpl.map_system_prompt
                      : t("prompt.inheritSystem")}</pre
                  >
                </div>
                <div class="prompt-field">
                  <span class="prompt-label">{t("prompt.fieldReduce")}</span>
                  <pre class="prompt-text"
                    >{tpl.reduce_system_prompt?.trim()
                      ? tpl.reduce_system_prompt
                      : t("prompt.inheritSystem")}</pre
                  >
                </div>
              {/if}
              <div class="prompt-field">
                <span class="prompt-label">{t("prompt.fieldUser")}</span>
                <pre class="prompt-text">{tpl.prompt}</pre>
              </div>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if draft}
    <section class="editor">
      <div class="editor-head">
        <h4>{draft.id === null ? t("prompt.newTitle") : t("prompt.editTitle")}</h4>
        <span class="chip">{scopeLabel(draft.applies_to)}</span>
      </div>

      <label class="field">
        <span>{t("prompt.fieldName")}</span>
        <input bind:value={draft.name} placeholder={t("prompt.namePlaceholder")} />
      </label>

      <label class="field">
        <span>{t("prompt.fieldDescription")}</span>
        <input
          bind:value={draft.description}
          placeholder={t("prompt.fieldDescriptionPlaceholder")}
        />
      </label>

      {#if draft.applies_to !== "transcribe"}
        <label class="field">
          <span>{t("prompt.fieldSystem")}</span>
          <textarea
            bind:value={draft.system_prompt}
            rows="4"
            placeholder={t("prompt.inheritBuiltin")}
          ></textarea>
        </label>
      {/if}

      {#if draft.applies_to === "summarize"}
        <label class="field">
          <span>{t("prompt.fieldMap")}</span>
          <textarea
            bind:value={draft.map_system_prompt}
            rows="3"
            placeholder={t("prompt.inheritSystem")}
          ></textarea>
        </label>
        <label class="field">
          <span>{t("prompt.fieldReduce")}</span>
          <textarea
            bind:value={draft.reduce_system_prompt}
            rows="3"
            placeholder={t("prompt.inheritSystem")}
          ></textarea>
        </label>
      {/if}

      <label class="field">
        <span>{t("prompt.fieldUser")}</span>
        <textarea bind:value={draft.prompt} rows="8"></textarea>
        <small class="hint">
          {draft.applies_to === "transcribe"
            ? t("prompt.userHintTranscribe")
            : t("prompt.userHint")}
        </small>
      </label>

      <div class="editor-actions">
        <button class="small-btn primary" onclick={save} disabled={saving}>
          {saving ? t("prompt.saving") : t("prompt.save")}
        </button>
        <button class="small-btn" onclick={() => (draft = null)}>{t("common.cancel")}</button>
      </div>
    </section>
  {/if}
</div>

<style>
  .page {
    padding: var(--space-5) var(--space-6);
    max-width: 960px;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    margin-bottom: var(--space-2);
  }

  .spacer {
    flex: 1;
  }

  .hint {
    margin: var(--space-1) 0 var(--space-4);
    font-size: 12px;
    color: var(--fg-subtle);
  }

  .tpl-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .tpl-item {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    padding: var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
  }

  .tpl-item.in-use {
    border-color: var(--brand-accent);
  }

  .tpl-main {
    display: block;
    min-width: 0;
    flex: 1;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .tpl-main:hover .tpl-name {
    text-decoration: underline;
  }

  .tpl-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .tpl-name {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    font-weight: 600;
    font-size: 13px;
  }

  .chip {
    font-size: 10px;
    font-weight: 500;
    padding: 1px 6px;
    border-radius: 999px;
    border: 1px solid var(--border-base);
    color: var(--fg-subtle);
  }

  .in-use-chip {
    border-color: var(--brand-accent);
    color: var(--brand-accent);
  }

  .tpl-summary {
    display: block;
    margin-top: 2px;
    font-size: 12px;
    color: var(--fg-subtle);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tpl-actions {
    display: flex;
    gap: var(--space-1);
    flex-shrink: 0;
  }

  .tpl-detail {
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
    margin-top: var(--space-3);
    padding-top: var(--space-3);
    border-top: 1px dashed var(--border-base);
  }

  .detail-note {
    margin: 0;
    font-size: 12px;
    line-height: 1.6;
    color: var(--fg-subtle);
  }

  .prompt-field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
  }

  .prompt-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-subtle);
  }

  .prompt-text {
    margin: 0;
    padding: var(--space-2);
    max-height: 320px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    color: var(--fg-base);
    background: var(--bg-base);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
  }

  .editor {
    margin-top: var(--space-5);
    padding-top: var(--space-4);
    border-top: 1px solid var(--border-base);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .editor-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .editor-head h4 {
    margin: 0;
    font-size: 13px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    font-size: 12px;
  }

  .field textarea,
  .field input {
    font-family: inherit;
    font-size: 12px;
    padding: var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-base);
    color: var(--fg);
    resize: vertical;
  }

  .editor-actions {
    display: flex;
    gap: var(--space-2);
  }

  .error {
    color: var(--danger);
    font-size: 12px;
    margin-bottom: var(--space-2);
  }

  .notice {
    color: var(--success);
    font-size: 12px;
    margin-bottom: var(--space-2);
  }
</style>
