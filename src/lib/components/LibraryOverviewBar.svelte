<script lang="ts">
  /**
   * 库概览条 —— 恒定 44px 的一行摘要。
   *
   * 为什么要把高度钉死：原先文件夹面板是一行一个文件夹，挂 10 个就吃掉首屏
   * 三分之二，列表只剩三四行。这里用 height + min/max-height 三处同时锁死，
   * 内容再多也只能走省略号 —— 在 CSS 层面就不可能被数据量撑开。
   *
   * 组件不认识「录音库 / 文稿库」的差异：名字、单位、回调全由页面传入，
   * 文件夹的增删扫描则交给 `FolderManagerModal`，这里只做概览与入口。
   */
  import { t, getLocale } from "../i18n.svelte";
  import { formatTime } from "../tauri";
  import type { FolderEntry } from "../folder-types";

  let {
    folders,
    ignoredCount = 0,
    loading = false,
    onManage,
    onScanAll,
    onAdd,
  }: {
    folders: FolderEntry[];
    ignoredCount?: number;
    /** 首载中：显示中性占位，不显示空态主按钮（避免「添加文件夹」绿色按钮闪现） */
    loading?: boolean;
    onManage: () => void;
    onScanAll?: () => void;
    onAdd?: () => void;
  } = $props();

  // 「A、B」是中日文习惯，英文要用逗号。语言来自模块级响应式状态，切换即时生效。
  const separator = $derived(getLocale() === "en" ? ", " : "、");

  /** 所有文件夹里最近的一次扫描 */
  const lastScan = $derived(
    folders
      .map((f) => f.lastScanAt)
      .filter((v): v is number => v != null)
      .reduce<number | null>((acc, v) => (acc === null || v > acc ? v : acc), null),
  );

  /** 异常或从未扫描的个数 —— 这是用户唯一需要在这一行里被提醒的事 */
  const attention = $derived(
    folders.filter((f) => f.status !== "ok" || f.lastScanAt == null).length,
  );

  /** 名字最多展示两个，再多就折叠成「等 N 个」 */
  const names = $derived(folders.slice(0, 2).map((f) => f.name).join(separator));
</script>

<div class="kb-bar" class:empty={!loading && folders.length === 0}>
  {#if loading}
    <span class="kb-badge">{t("common.loading")}</span>
    <div class="kb-info"></div>
  {:else}
    <span class="kb-badge">
      {#if folders.length > 0}<span class="dot"></span>{/if}
      {t("folder.bar.count", { n: folders.length })}
    </span>

    {#if folders.length === 0}
      <div class="kb-info"><span>{t("folder.bar.empty")}</span></div>
    {:else}
      <div class="kb-info">
        <span class="kb-names">
          {names}{#if folders.length > 2}{t("folder.bar.andMore", { n: folders.length })}{/if}
        </span>
        {#if lastScan !== null}
          <span class="kb-meta">· {t("folder.bar.lastScan", { time: formatTime(lastScan) })}</span>
        {/if}
        {#if ignoredCount > 0}
          <span class="kb-meta">· {t("folder.bar.ignored", { n: ignoredCount })}</span>
        {/if}
        {#if attention > 0}
          <span class="kb-warn">· {t("folder.bar.attention", { n: attention })}</span>
        {/if}
      </div>
    {/if}

    <div class="kb-actions">
      {#if folders.length === 0}
        <button class="small-btn primary" onclick={() => onAdd?.()}>
          {t("library.action.addFolder")}
        </button>
      {:else}
        {#if onScanAll}
          <button class="small-btn" onclick={onScanAll}>{t("folder.scanAll")}</button>
        {/if}
        <button class="small-btn" onclick={onManage}>{t("folder.bar.manage")}</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  /* 按钮复用 app.css 的公共类，本组件只负责 44px 概览条自身的布局。 */
  .kb-bar {
    height: 44px;
    min-height: 44px;
    max-height: 44px;
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 0 var(--space-3);
    overflow: hidden;
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-surface);
  }

  .kb-bar.empty {
    border-style: dashed;
  }

  .kb-badge {
    flex: 0 0 auto;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px var(--space-2);
    border: 1px solid var(--border-base);
    border-radius: 999px;
    background: var(--bg-hover);
    color: var(--fg-muted);
    font-size: 11px;
    font-weight: 600;
  }

  .dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--success);
  }

  /*
   * 唯一的可伸缩区。flex 子元素默认不收缩，必须显式给 min-width: 0
   * 才会出现省略号 —— 否则长名字会把整条撑出容器。
   */
  .kb-info {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    overflow: hidden;
    white-space: nowrap;
  }

  .kb-info > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .kb-names {
    flex: 0 1 auto;
    min-width: 0;
    color: var(--fg-base);
    font-weight: 600;
  }

  .kb-meta {
    flex: 0 0 auto;
    color: var(--fg-subtle);
    font-size: 12px;
  }

  .kb-warn {
    flex: 0 0 auto;
    color: var(--warning);
    font-size: 12px;
  }

  .kb-actions {
    flex: 0 0 auto;
    display: flex;
    gap: var(--space-1);
  }

</style>
