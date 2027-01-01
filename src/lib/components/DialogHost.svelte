<script lang="ts">
  import { tick } from "svelte";
  import { dialog, finishDialog } from "../dialog.svelte";

  let inputEl: HTMLInputElement | undefined = $state();
  let confirmEl: HTMLButtonElement | undefined = $state();
  let text = $state("");
  let shownFor: unknown = null;
  /** 打开对话框前的焦点元素：关闭后还回去，键盘用户不会「丢位置」 */
  let lastFocused: HTMLElement | null = null;

  $effect(() => {
    const request = dialog.request;
    if (!request) {
      if (shownFor) {
        shownFor = null;
        const prev = lastFocused;
        lastFocused = null;
        // 等 DOM 收起再还原，否则焦点会落在即将消失的按钮上
        void tick().then(() => prev?.focus?.());
      }
      return;
    }
    if (request === shownFor) return;
    // 只有「从无到有」才记录触发元素；同一对话框连续换请求不覆盖
    if (!shownFor) {
      lastFocused =
        document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    shownFor = request;
    text = request.value ?? "";
    void tick().then(() => {
      if (request.kind === "prompt") {
        inputEl?.focus();
        inputEl?.select();
      } else {
        confirmEl?.focus();
      }
    });
  });

  function accept() {
    const request = dialog.request;
    if (!request) return;
    finishDialog(request.kind === "prompt" ? text : true);
  }

  function cancel() {
    const request = dialog.request;
    if (!request) return;
    finishDialog(request.kind === "prompt" ? null : false);
  }

  /** Tab 在对话框内循环：没有陷阱时焦点会跑到背后的页面上 */
  function trapTab(event: KeyboardEvent, root: HTMLElement) {
    const items = Array.from(
      root.querySelectorAll<HTMLElement>(
        'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex="-1"])',
      ),
    ).filter((el) => el.offsetParent !== null);
    if (items.length === 0) return;
    const first = items[0];
    const last = items[items.length - 1];
    const active = document.activeElement;
    if (event.shiftKey && (active === first || !root.contains(active))) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && active === last) {
      event.preventDefault();
      first.focus();
    }
  }

  function onKeydown(event: KeyboardEvent) {
    if (!dialog.request) return;
    if (event.key === "Escape") {
      event.preventDefault();
      cancel();
    } else if (
      event.key === "Enter" &&
      !event.isComposing &&
      dialog.request.kind === "prompt"
    ) {
      event.preventDefault();
      accept();
    } else if (event.key === "Tab") {
      trapTab(event, event.currentTarget as HTMLElement);
    }
  }
</script>

{#if dialog.request}
  {@const request = dialog.request}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="overlay" role="presentation" onclick={cancel}>
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div
      class="dialog"
      role="dialog"
      aria-modal="true"
      aria-label={request.title ?? request.message}
      tabindex="-1"
      onclick={(event) => event.stopPropagation()}
      onkeydown={onKeydown}
    >
      {#if request.title}
        <h2>{request.title}</h2>
      {/if}
      {#if request.kind === "prompt"}
        <input
          bind:this={inputEl}
          bind:value={text}
          placeholder={request.placeholder ?? ""}
          aria-label={request.title}
        />
      {:else if request.message}
        <p class="message">{request.message}</p>
      {/if}

      <div class="actions">
        <button class="small-btn" onclick={cancel}>{request.cancelLabel}</button>
        <button
          bind:this={confirmEl}
          class="small-btn primary"
          class:danger={request.danger}
          onclick={accept}
        >
          {request.confirmLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: var(--space-4);
    background: rgb(0 0 0 / 45%);
    backdrop-filter: blur(2px);
  }

  .dialog {
    width: min(440px, 100%);
    padding: var(--space-6);
    background: var(--bg-surface);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-lg);
    box-shadow: 0 18px 48px rgb(0 0 0 / 28%);
    outline: none;
  }

  h2 {
    margin: 0 0 var(--space-4);
    font-size: 15px;
    font-weight: 600;
    color: var(--fg-base);
  }

  .message {
    margin: 0 0 var(--space-5);
    font-size: 13px;
    line-height: 1.7;
    color: var(--fg-muted);
    white-space: pre-wrap;
  }

  input {
    width: 100%;
    box-sizing: border-box;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border-base);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
    color: var(--fg-base);
    font-size: 14px;
  }

  input:focus {
    outline: none;
    border-color: var(--brand-accent);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--brand-accent) 22%, transparent);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-2);
    margin-top: var(--space-5);
  }

</style>
