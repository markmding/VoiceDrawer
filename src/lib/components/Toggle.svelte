<script lang="ts">
  /**
   * 滑块开关。
   *
   * 用原生 `<button role="switch">` 而不是给 `<input type="checkbox">` 套样式：
   * 键盘可达、读屏可读都是原生的，不用额外写 `:focus-visible` 之外的东西。
   */
  let {
    checked = $bindable(false),
    disabled = false,
    label = "",
    onchange,
  }: {
    checked?: boolean;
    disabled?: boolean;
    label?: string;
    /** 状态翻转后的回调（开关类设置用它做「即时保存」） */
    onchange?: (checked: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  class="toggle"
  class:on={checked}
  {disabled}
  onclick={() => {
    checked = !checked;
    onchange?.(checked);
  }}
>
  <span class="knob"></span>
</button>

<style>
  .toggle {
    flex-shrink: 0;
    width: 44px;
    height: 24px;
    padding: 2px;
    border: 1px solid var(--border-strong);
    border-radius: 999px;
    background: var(--bg-hover);
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s;
    display: inline-flex;
    align-items: center;
  }

  .toggle.on {
    background: var(--brand-accent);
    border-color: var(--brand-accent);
  }

  .toggle:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .toggle:focus-visible {
    outline: 2px solid var(--brand-accent);
    outline-offset: 2px;
  }

  .knob {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--bg-surface);
    box-shadow: 0 1px 2px rgb(0 0 0 / 22%);
    transition: transform 0.15s;
  }

  .toggle.on .knob {
    transform: translateX(20px);
  }
</style>
