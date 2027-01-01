// VoiceDrawer · 声屉 —— 后端提示的本地化
//
// 后端只返回稳定 `code` + `params`（Rust 侧 `UserNotice`），人类可读的句子
// 全在前端词典 `notice.*` 里 —— 日志保持语言中立，界面才会跟着语言切换。
//
// 这里同时维护一份全局警告列表：外壳横幅、设置页与模型页的保存提示共用同一
// 份数据。保存配置后调用 `setWarnings()`，横幅不用重启就会刷新（P2-15）。

import { t } from "./i18n.svelte";
import type { UserNotice } from "./tauri";

/** 后端返回的用户可见提示（对应 `src-tauri/src/warn.rs`） */
export type { UserNotice };

/**
 * 后端 code → 词典 key。
 *
 * **新增 code 必须四份词典同步**（`locales/{zh,en,ja,ko}/notice.ts`），
 * 并在这里登记；未登记的 code 会退回原始细节文本。
 */
export const NOTICE_KEYS: Record<string, string> = {
  "config.concurrencyZero": "notice.config.concurrencyZero",
  "config.chunkMaxZero": "notice.config.chunkMaxZero",
  "config.asrBaseUrlEmpty": "notice.config.asrBaseUrlEmpty",
  "config.llmBaseUrlEmpty": "notice.config.llmBaseUrlEmpty",
  "config.kwsNoWakeWords": "notice.config.kwsNoWakeWords",
  "config.kwsThresholdMismatch": "notice.config.kwsThresholdMismatch",
  "config.readFailed": "notice.config.readFailed",
  "config.parseFailed": "notice.config.parseFailed",
  "config.backedUp": "notice.config.backedUp",
  "config.backupFailed": "notice.config.backupFailed",
  "config.migrated": "notice.config.migrated",
  "export.customPandocMissing": "notice.export.customPandocMissing",
  "export.pluginPandoc": "notice.export.pluginPandoc",
  "export.pandocMissing": "notice.export.pandocMissing",
  "export.pandocOld": "notice.export.pandocOld",
  "export.noPdfEngine": "notice.export.noPdfEngine",
  "export.pdfEngineConflict": "notice.export.pdfEngineConflict",
  "export.pdfEngineRuntimeMissing": "notice.export.pdfEngineRuntimeMissing",
  "export.noCjkFont": "notice.export.noCjkFont",
  "export.cjkFontMissing": "notice.export.cjkFontMissing",
  "export.verifyFailed": "notice.export.verifyFailed",
  "export.verifyNoPdftotext": "notice.export.verifyNoPdftotext",
  "export.verifyError": "notice.export.verifyError",
  "kb.syncFailed": "notice.kb.syncFailed",
};

/** 把一条后端提示渲染成当前界面语言的文本 */
export function noticeText(n: UserNotice): string {
  const key = NOTICE_KEYS[n.code];
  if (!key) {
    // 旧版后端 / 词典滞后：宁可显示原始错误，也不要显示一串 code
    return n.params?.error ?? n.params?.detail ?? n.code;
  }
  return t(key, n.params ?? {});
}

/**
 * 命令错误码 → 词典 key。
 *
 * 后端把用户可见的命令错误改成 `{ code, params, message }` 后，前端在
 * `invoke` 里统一翻译；未登记或没有 code 的错误继续显示原始 `message`。
 * 新增 code 同样要四份词典同步。
 */
export const ERROR_KEYS: Record<string, string> = {
  "library.pathMissing": "error.library.pathMissing",
  "library.pathInvalid": "error.library.pathInvalid",
  "library.pathNotDir": "error.library.pathNotDir",
  "library.pathOverlap": "error.library.pathOverlap",
  "library.notFound": "error.library.notFound",
  "database.locked": "error.database.locked",
  "database.queryFailed": "error.database.queryFailed",
  "export.transcriptMissing": "error.export.transcriptMissing",
  "export.pluginMissing": "error.export.pluginMissing",
  "export.pandocMissing": "error.export.pandocMissing",
  "task.notCancellable": "error.task.notCancellable",
  "task.notSuspendable": "error.task.notSuspendable",
  "task.notResumable": "error.task.notResumable",
  "task.notDeletable": "error.task.notDeletable",
  "task.stillRunning": "error.task.stillRunning",
  "task.notRetryable": "error.task.notRetryable",
  "recording.archiveDisabled": "error.recording.archiveDisabled",
  "kb.disabled": "error.kb.disabled",
  "llm.disabled": "error.llm.disabled",
  "transcript.noText": "error.transcript.noText",
  "transcript.notFound": "error.transcript.notFound",
  "transcript.noRecording": "error.transcript.noRecording",
  "transcript.emptyTitle": "error.transcript.emptyTitle",
  "secret.notFound": "error.secret.notFound",
  "secret.unavailable": "error.secret.unavailable",
  "secret.failed": "error.secret.failed",
  "diarization.modelMissing": "error.diarization.modelMissing",
  "diarization.noTranscript": "error.diarization.noTranscript",
  "diarization.decodeFailed": "error.diarization.decodeFailed",
  "recording.notFound": "error.recording.notFound",
  "docs.changedDuringProcess": "error.docs.changedDuringProcess",
  "llmTemplate.missingPlaceholder": "error.llmTemplate.missingPlaceholder",
};

/** 翻译命令错误；没有登记时返回 `null`，调用方回退到后端原文 */
export function errorText(
  code: string,
  params?: Record<string, string>,
): string | null {
  const key = ERROR_KEYS[code];
  return key ? t(key, params ?? {}) : null;
}

/** 全局警告列表（外壳横幅与各页保存提示共用） */
export const warningsState = $state({ items: [] as UserNotice[] });

/** 用最新一份警告替换全局列表 */
export function setWarnings(items: UserNotice[]): void {
  warningsState.items = items;
}
