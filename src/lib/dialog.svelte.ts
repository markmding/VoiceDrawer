import { t } from "./i18n.svelte";

// 应用内对话框。
//
// 浏览器原生 prompt() / confirm() 在 Tauri WebView 里标题会显示成
// 「tauri.localhost 显示」，而且样式不受主题控制。这里提供与原生调用
// 相近的异步 API，统一由 App.svelte 挂载的 DialogHost 渲染。

export interface ConfirmOptions {
  confirmLabel?: string;
  cancelLabel?: string;
  /** 危险操作（删除 / 清空）用红色确认按钮 */
  danger?: boolean;
}

export interface PromptOptions {
  title: string;
  value?: string;
  placeholder?: string;
  confirmLabel?: string;
  cancelLabel?: string;
}

export interface DialogRequest {
  kind: "prompt" | "confirm";
  /** prompt 的标题；confirm 可省略 */
  title?: string;
  /** confirm 的正文；prompt 可省略 */
  message?: string;
  value?: string;
  placeholder?: string;
  confirmLabel: string;
  cancelLabel: string;
  danger?: boolean;
}

/** 当前请求。DialogHost 读取它决定是否渲染。 */
export const dialog = $state<{ request: DialogRequest | null }>({
  request: null,
});

let pendingResolve: ((value: string | null | boolean) => void) | null = null;

function open(request: DialogRequest): Promise<string | null | boolean> {
  // 同一时刻只允许一个对话框。极端情况下（例如连续触发两个操作）
  // 后来的请求会把前一个按「取消」处理，避免 Promise 永远悬着。
  if (pendingResolve) {
    const previous = pendingResolve;
    pendingResolve = null;
    previous(request.kind === "prompt" ? null : false);
  }
  dialog.request = request;
  return new Promise((resolve) => {
    pendingResolve = resolve;
  });
}

/** 文本输入框。取消返回 null，确认返回输入内容。 */
export function askText(options: PromptOptions): Promise<string | null> {
  return open({
    kind: "prompt",
    title: options.title,
    value: options.value ?? "",
    placeholder: options.placeholder,
    confirmLabel: options.confirmLabel ?? t("common.confirm"),
    cancelLabel: options.cancelLabel ?? t("common.cancel"),
  }) as Promise<string | null>;
}

/** 确认框。取消返回 false，确认返回 true。 */
export function askConfirm(
  message: string,
  options: ConfirmOptions = {},
): Promise<boolean> {
  return open({
    kind: "confirm",
    message,
    confirmLabel: options.confirmLabel ?? t("common.confirm"),
    cancelLabel: options.cancelLabel ?? t("common.cancel"),
    danger: options.danger ?? false,
  }) as Promise<boolean>;
}

/** DialogHost 的唯一出口：关闭并把结果交还给调用方。 */
export function finishDialog(value: string | null | boolean): void {
  const resolve = pendingResolve;
  pendingResolve = null;
  dialog.request = null;
  resolve?.(value);
}
