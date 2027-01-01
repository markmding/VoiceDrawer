// VoiceDrawer · 声屉 —— 采集错误的界面文案
//
// 后端把采集失败分成 access_denied / device_busy / device_missing /
// config_unsupported / stream_error / write_error / silent_input / other 八类（见
// `audio::CaptureErrorKind`），每一类的处置方式完全不同：权限没开要去系统
// 设置，被占用要关掉别的程序，「能打开但没声音」要查设备是否被拔出/静音。
// 所以文案按分类查表，而不是直接把「拒绝访问 (0x80070005)」甩给用户。

import { t } from "./i18n.svelte";
import type { CaptureErrorKind } from "./tauri";

const ADVICE: Record<CaptureErrorKind, string> = {
  access_denied: "record.captureErrorAccessDenied",
  device_busy: "record.captureErrorDeviceBusy",
  device_missing: "record.captureErrorDeviceMissing",
  config_unsupported: "record.captureErrorConfigUnsupported",
  stream_error: "record.captureErrorStreamError",
  write_error: "record.captureErrorWriteError",
  silent_input: "record.captureErrorSilentInput",
  other: "record.captureErrorOther",
};

/** 按错误分类取处置建议；未知分类落到通用文案 */
export function captureErrorAdvice(kind: string | null | undefined): string {
  const key = kind ? ADVICE[kind as CaptureErrorKind] : undefined;
  return t(key ?? ADVICE.other);
}

/** 把任意捕获到的错误转成一行文本 */
export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
