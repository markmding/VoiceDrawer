<script lang="ts">
  import { onMount } from "svelte";
  import { api, type RecycleItem } from "../tauri";
  import { t } from "../i18n.svelte";
  import { askConfirm } from "../dialog.svelte";

  let {
    kind,
    onClose,
    onChanged,
  }: {
    kind: "recording" | "transcript" | "minutes";
    onClose: () => void;
    onChanged: () => void | Promise<void>;
  } = $props();

  let items = $state<RecycleItem[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let busy = $state(false);

  async function load() {
    loading = true;
    error = null;
    try {
      items = await api.recycleList(kind);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  onMount(load);

  function kindLabel(): string {
    if (kind === "minutes") return t("recycle.kind.minutes");
    if (kind === "transcript") return t("recycle.kind.transcript");
    return t("recycle.kind.recording");
  }

  function fmt(ts: number): string {
    return new Date(ts * 1000).toLocaleString();
  }

  async function restore(item: RecycleItem) {
    if (busy) return;
    busy = true;
    error = null;
    notice = null;
    try {
      await api.recycleRestore(item.id);
      notice = t("recycle.restored");
      await load();
      await onChanged();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function purge(item: RecycleItem) {
    if (busy) return;
    const ok = await askConfirm(t("recycle.confirmPurge", { title: item.title }), {
      confirmLabel: t("recycle.purge"),
      danger: true,
    });
    if (!ok) return;
    busy = true;
    error = null;
    notice = null;
    try {
      await api.recyclePurge(item.id);
      notice = t("recycle.purged");
      await load();
      await onChanged();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function emptyAll() {
    if (busy) return;
    const ok = await askConfirm(t("recycle.confirmEmpty", { kind: kindLabel() }), {
      confirmLabel: t("recycle.emptyAll"),
      danger: true,
    });
    if (!ok) return;
    busy = true;
    error = null;
    notice = null;
    try {
      await api.recycleEmpty(kind);
      notice = t("recycle.emptied");
      await load();
      await onChanged();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div
  class="overlay"
  role="presentation"
  onclick={(e) => {
    if (e.target === e.currentTarget) onClose();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") onClose();
  }}
>
  <div class="panel" role="dialog" aria-modal="true" aria-label={t("recycle.title")}>
    <div class="head">
      <h3>{t("recycle.title")} · {kindLabel()}</h3>
      <button class="small-btn" onclick={onClose}>{t("common.cancel")}</button>
    </div>
    {#if error}
      <div class="error">{error}</div>
    {/if}
    {#if notice}
      <div class="notice">{notice}</div>
    {/if}
    {#if loading}
      <p class="empty">{t("recycle.loading")}</p>
    {:else if items.length === 0}
      <p class="empty">{t("recycle.empty")}</p>
    {:else}
      <ul class="list">
        {#each items as it (it.id)}
          <li class="item">
            <div class="item-main">
              <div class="item-title">{it.title}</div>
              <div class="item-sub">
                {t("recycle.deletedAt", { time: fmt(it.deleted_at) })} · {t(
                  "recycle.expiresAt",
                  { date: fmt(it.expires_at) },
                )}
              </div>
            </div>
            <div class="item-actions">
              <button class="small-btn" onclick={() => restore(it)} disabled={busy}>
                {t("recycle.restore")}
              </button>
              <button class="small-btn danger" onclick={() => purge(it)} disabled={busy}>
                {t("recycle.purge")}
              </button>
            </div>
          </li>
        {/each}
      </ul>
      <div class="foot">
        <button class="small-btn danger" onclick={emptyAll} disabled={busy}>
          {t("recycle.emptyAll")}
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 100;
    padding: var(--space-4);
  }

  .panel {
    width: min(640px, 100%);
    max-height: 80vh;
    overflow: auto;
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    padding: var(--space-4);
    display: flex;
    flex-direction: column;
    gap: var(--space-3);
  }

  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
  }

  .head h3 {
    margin: 0;
    font-size: 15px;
  }

  .head .small-btn {
    flex: none;
  }

  .empty {
    padding: var(--space-4) 0;
    text-align: center;
    color: var(--fg-subtle);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
  }

  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    padding: var(--space-2) 0;
    border-bottom: 1px solid var(--border-base);
  }

  .item-main {
    min-width: 0;
  }

  .item-title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .item-sub {
    font-size: 11px;
    color: var(--fg-subtle);
  }

  .item-actions {
    display: flex;
    gap: var(--space-2);
    flex: none;
  }

  .foot {
    display: flex;
    justify-content: flex-end;
  }

  .notice {
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-left: 3px solid var(--brand-accent);
    border-radius: var(--radius-sm);
    font-size: 12px;
    color: var(--fg-muted);
  }

  .error {
    padding: var(--space-2) var(--space-3);
    background: var(--bg-elevated);
    border-left: 3px solid var(--danger, #c0392b);
    border-radius: var(--radius-sm);
    font-size: 12px;
    color: var(--danger, #c0392b);
    word-break: break-word;
  }
</style>
