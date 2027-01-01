<script lang="ts">
  /**
   * 文件夹管理模态（录音库 / 文稿库共用）。
   *
   * 两个 tab 而不是两层浮层：「文件夹」管挂载与扫描，忽略清单原先在录音库里
   * 是一个**独立模态**，照搬会变成「管理模态里再开清单模态」—— Esc 要按两次、
   * 焦点要跳两次。合并成一个模态的两个 tab 后，一次只开一层浮层。
   *
   * 高度：外层锁 `calc(100vh - 96px)`，中间 body 自己滚动。960×600 的最小
   * 窗口下装 10 个文件夹也不会溢出到窗口外。
   *
   * 文案策略：库名、「录音 / 文档」、表单占位符都由调用方传入（它们本来就
   * 归属各自页面），这里只负责两库完全一致的那部分，避免出现第二套文案。
   */
  import { t } from "../i18n.svelte";
  import { askConfirm } from "../dialog.svelte";
  import { formatTime } from "../tauri";
  import type { FolderEntry, IgnoredEntry } from "../folder-types";

  let {
    libLabel,
    unitLabel,
    pathPlaceholder,
    namePlaceholder,
    emptyText,
    folders,
    ignored,
    scanningId = null,
    scanSummary = null,
    scanErrors = [],
    onClose,
    onScanAll,
    onScanFolder,
    onRemoveFolder,
    onAdd,
    onPickFolder,
    onRestoreIgnored,
    onDeleteIgnored,
  }: {
    libLabel: string;
    /** 「录音」或「文档」，用于「录音数 / 文档数」这一列与空态文案 */
    unitLabel: string;
    pathPlaceholder: string;
    namePlaceholder: string;
    /** 空态文案：两个库的措辞不同，由页面传进来 */
    emptyText: string;
    folders: FolderEntry[];
    ignored: IgnoredEntry[];
    scanningId?: number | null;
    scanSummary?: string | null;
    /** 逐文件错误（文稿库扫描会返回）；录音库不传时不渲染详情区 */
    scanErrors?: string[];
    onClose: () => void;
    onScanAll: () => void;
    onScanFolder: (id: number) => void;
    onRemoveFolder: (id: number) => void;
    onAdd: (path: string, name: string) => Promise<void> | void;
    onPickFolder: () => Promise<string | null> | string | null;
    onRestoreIgnored: (uuid: string) => Promise<void> | void;
    onDeleteIgnored: (entry: IgnoredEntry) => Promise<void> | void;
  } = $props();

  let tab = $state<"folders" | "ignored">("folders");
  let showAdd = $state(false);
  let newPath = $state("");
  let newName = $state("");
  let adding = $state(false);

  async function submitAdd() {
    if (!newPath.trim() || adding) return;
    adding = true;
    try {
      await onAdd(newPath.trim(), newName.trim());
      newPath = "";
      newName = "";
      showAdd = false;
    } finally {
      adding = false;
    }
  }

  /** 原生目录选择器：选中的路径填回本模态自己的表单 */
  async function pickFolder() {
    const picked = await onPickFolder();
    if (picked) newPath = picked;
  }

  /** 彻底删除不可恢复：在模态里统一先确认，两个库共用同一句提示 */
  async function confirmDelete(item: IgnoredEntry) {
    const ok = await askConfirm(t("folder.deleteConfirm", { title: item.title }), {
      danger: true,
    });
    if (!ok) return;
    await onDeleteIgnored(item);
  }

  const STATUS_TEXT: Record<FolderEntry["status"], string> = {
    ok: "library.badge.normal",
    error: "library.badge.abnormal",
    off: "library.badge.unmounted",
  };
  const STATUS_CLASS: Record<FolderEntry["status"], string> = {
    ok: "ok",
    error: "err",
    off: "",
  };
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
/>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="modal-backdrop" role="presentation" onclick={onClose}>
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    class="modal-card"
    role="dialog"
    aria-modal="true"
    aria-label={t("folder.title", { lib: libLabel })}
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
  >
    <div class="modal-head">
      <h3>{t("folder.title", { lib: libLabel })}</h3>
      <div class="spacer"></div>
      {#if tab === "folders"}
        {#if folders.length > 0}
          <button class="small-btn" disabled={scanningId !== null} onclick={onScanAll}>
            {t("folder.scanAll")}
          </button>
        {/if}
        <button class="small-btn" onclick={() => (showAdd = !showAdd)}>
          {t("library.action.addFolder")}
        </button>
      {/if}
      <button class="small-btn" onclick={onClose}>{t("common.close")}</button>
    </div>

    <div class="modal-tabs">
      <button
        class="modal-tab"
        class:active={tab === "folders"}
        onclick={() => (tab = "folders")}
      >
        {t("folder.tabFolders", { n: folders.length })}
      </button>
      <button
        class="modal-tab"
        class:active={tab === "ignored"}
        onclick={() => (tab = "ignored")}
      >
        {t("folder.tabIgnored", { n: ignored.length })}
      </button>
    </div>

    <div class="modal-body">
      {#if tab === "folders"}
        {#if showAdd}
          <div class="add-form">
            <input placeholder={pathPlaceholder} bind:value={newPath} />
            <button class="small-btn" onclick={pickFolder}>
              {t("library.action.chooseFolder")}
            </button>
            <input class="name-input" placeholder={namePlaceholder} bind:value={newName} />
            <button
              class="small-btn primary"
              disabled={!newPath.trim() || adding}
              onclick={submitAdd}
            >
              {adding ? t("folder.adding") : t("library.action.add")}
            </button>
          </div>
        {/if}

        {#if folders.length === 0}
          <p class="empty">{emptyText}</p>
        {:else}
          <table class="mgr-table">
            <thead>
              <tr>
                <th>{t("library.column.name")}</th>
                <th>{t("library.column.path")}</th>
                <th>{t("library.column.status")}</th>
                <th>{t("library.column.lastScan")}</th>
                <th class="col-count">{t("folder.countColumn", { unit: unitLabel })}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {#each folders as f (f.id)}
                <tr>
                  <td>{f.name}</td>
                  <td class="path" title={f.path}>{f.path}</td>
                  <td>
                    <span class="badge {STATUS_CLASS[f.status]}">{t(STATUS_TEXT[f.status])}</span>
                  </td>
                  <td class="muted mono">
                    {f.lastScanAt ? formatTime(f.lastScanAt) : t("folder.neverScanned")}
                  </td>
                  <td class="col-count mono">{f.count}</td>
                  <td class="ops">
                    <button
                      class="tiny-btn"
                      disabled={f.status === "off" || scanningId !== null}
                      onclick={() => onScanFolder(f.id)}
                    >
                      {scanningId === f.id ? t("library.action.scanning") : t("library.action.scan")}
                    </button>
                    <button class="tiny-btn danger" onclick={() => onRemoveFolder(f.id)}>
                      {t("library.action.remove")}
                    </button>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
          {#if scanSummary}
            <p class="scan-summary">{scanSummary}</p>
          {/if}
          {#if scanErrors.length > 0}
            <details class="scan-errors">
              <summary>{t("docs.scanErrors", { count: scanErrors.length })}</summary>
              <ul>
                {#each scanErrors as err, i (i)}
                  <li>{err}</li>
                {/each}
              </ul>
            </details>
          {/if}
        {/if}
      {:else}
        {#if ignored.length === 0}
          <p class="empty">{t("folder.ignoredEmpty")}</p>
        {:else}
          <table class="mgr-table">
            <thead>
              <tr>
                <th>{t("library.column.title")}</th>
                <th>{t("transcripts.column.source")}</th>
                <th></th>
              </tr>
            </thead>
            <tbody>
              {#each ignored as item (item.uuid)}
                <tr>
                  <td>
                    {item.title}
                    {#if !item.fileExists}
                      <span class="badge err">{t("library.ignore.fileMissing")}</span>
                    {/if}
                    {#if item.reason}
                      <span class="reason">{item.reason}</span>
                    {/if}
                    <div class="path" title={item.path}>{item.path}</div>
                  </td>
                  <td><span class="badge">{item.kindLabel}</span></td>
                  <td class="ops">
                    <button class="tiny-btn" onclick={() => onRestoreIgnored(item.uuid)}>
                      {t("library.ignore.restore")}
                    </button>
                    <button class="tiny-btn danger" onclick={() => confirmDelete(item)}>
                      {t("folder.delete")}
                    </button>
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {/if}
    </div>

    <div class="modal-foot">
      {#if tab === "folders"}
        {t("folder.footFolders")}
      {:else}
        {t("folder.footIgnored")}
      {/if}
    </div>
  </div>
</div>

<style>
  /* 复用 app.css 里的模态框骨架和公共按钮类，这里只补本组件独有的表格。 */
  .spacer {
    flex: 1;
  }

  .add-form {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    margin-bottom: var(--space-3);
  }

  .add-form input {
    flex: 1;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-sm);
    background: var(--bg-base);
    color: var(--fg-base);
    font-size: 12px;
  }

  .add-form .name-input {
    flex: 0 0 180px;
  }

  .mgr-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  .mgr-table th {
    padding: var(--space-2);
    text-align: left;
    border-bottom: 1px solid var(--border-base);
    color: var(--fg-subtle);
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
  }

  .mgr-table td {
    padding: var(--space-2);
    border-bottom: 1px solid var(--border-base);
    vertical-align: middle;
  }

  .mgr-table tbody tr:last-child td {
    border-bottom: none;
  }

  .mgr-table tbody tr:hover {
    background: var(--bg-hover);
  }

  .mgr-table .path {
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-subtle);
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .mgr-table .col-count {
    text-align: right;
  }

  .mgr-table .ops {
    text-align: right;
    white-space: nowrap;
  }

  .mono {
    font-family: var(--font-mono);
    font-variant-numeric: tabular-nums;
  }

  .muted {
    color: var(--fg-muted);
  }

  .badge {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-base);
    border-radius: 999px;
    color: var(--fg-muted);
    font-size: 10px;
  }

  .badge.ok {
    border-color: color-mix(in srgb, var(--success) 45%, var(--border-base));
    color: var(--success);
  }

  .badge.err {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--border-base));
    color: var(--danger);
  }

  /* 自动忽略的原因（如「视频中没有音轨」）—— 后端写入的中文原因直接展示 */
  .reason {
    margin-left: var(--space-1);
    color: var(--warning);
    font-size: 11px;
  }

  .empty {
    padding: var(--space-6) 0;
    color: var(--fg-subtle);
    text-align: center;
  }

  .scan-summary {
    margin-top: var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--brand-accent) 6%, transparent);
    color: var(--fg-muted);
    font-size: 12px;
  }

  .scan-errors {
    margin-top: var(--space-2);
    color: var(--fg-muted);
    font-size: 12px;
  }

  .scan-errors summary {
    cursor: pointer;
    color: var(--danger);
  }

  .scan-errors ul {
    margin: var(--space-2) 0 0;
    padding-left: var(--space-4);
    max-height: 180px;
    overflow: auto;
  }

  .scan-errors li {
    margin-bottom: var(--space-1);
    overflow-wrap: anywhere;
  }
</style>
