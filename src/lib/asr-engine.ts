import { t } from "./i18n.svelte";

/**
 * 转写引擎标识（数据库 `asr_engine` 列）的解析结果。
 *
 * 新记录写入 `remote:<model>` 或 `local:<plugin>:<model>`；旧记录只有
 * `asr_model`（模型文件名或远端模型名），解析为 `legacy` 并在文案里注明
 * 「未区分本地/远端」，不冒充新格式。
 */
export type AsrEngineInfo =
  | { kind: "remote"; model: string }
  | { kind: "local"; plugin: string; model?: string }
  | { kind: "legacy"; model: string };

export function parseAsrEngine(
  engine: string | null | undefined,
  model: string | null | undefined,
): AsrEngineInfo | null {
  const raw = engine?.trim() ?? "";
  const modelText = model?.trim() ?? "";
  if (raw.startsWith("remote:")) {
    const m = raw.slice("remote:".length).trim() || modelText || "—";
    return { kind: "remote", model: m };
  }
  if (raw.startsWith("local:")) {
    const rest = raw.slice("local:".length);
    const sep = rest.indexOf(":");
    const plugin = (sep >= 0 ? rest.slice(0, sep) : rest).trim() || "—";
    // 模型名本身可能含冒号（如远端模型 id），只按前两个冒号切分
    const m = (sep >= 0 ? rest.slice(sep + 1) : "").trim() || modelText;
    return m ? { kind: "local", plugin, model: m } : { kind: "local", plugin };
  }
  if (modelText) return { kind: "legacy", model: modelText };
  if (raw) return { kind: "legacy", model: raw };
  return null;
}

/** 本地化的引擎说明，如「远端 · whisper-1」「本地 · asr.whisper-local · ggml-small.bin」 */
export function asrEngineLabel(
  engine: string | null | undefined,
  model: string | null | undefined,
): string | null {
  const info = parseAsrEngine(engine, model);
  if (!info) return null;
  switch (info.kind) {
    case "remote":
      return t("transcripts.engine.remote", { model: info.model });
    case "local":
      return info.model
        ? t("transcripts.engine.local", { plugin: info.plugin, model: info.model })
        : t("transcripts.engine.localNoModel", { plugin: info.plugin });
    case "legacy":
      return t("transcripts.engine.legacy", { model: info.model });
  }
}

/**
 * 「来源」单元格的悬停提示：可见文案仍是来源标签，悬停追加转写引擎。
 * 没有引擎信息（未转写 / 扫描文档 / 空白文稿）时原样返回来源标签。
 */
export function sourceWithEngineTooltip(
  sourceLabel: string,
  engine: string | null | undefined,
  model: string | null | undefined,
): string {
  const engineLabel = asrEngineLabel(engine, model);
  return engineLabel
    ? t("transcripts.engine.tooltip", { source: sourceLabel, engine: engineLabel })
    : sourceLabel;
}
