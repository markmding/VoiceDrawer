// VoiceDrawer · 声屉 —— 界面国际化
//
// 当前语言是**模块级响应式状态**（Svelte 5 rune），所以在模板里直接调用
// `t("key")` 就能自动随语言变化重新渲染 —— 不需要任何额外的订阅或事件。
//
// 用法：
//   import { t, getLocale, setLocale, LOCALES } from "../lib/i18n.svelte";
//
//   <h1>{t("nav.record")}</h1>
//   <p>{t("common.count", { n: 5 })}</p>
//
// key 缺失时**回退到中文**，再退到 key 本身 —— 缺一个翻译不会让界面出现空白。

import { zh } from "./locales/zh";
import { en } from "./locales/en";
import { ja } from "./locales/ja";
import { ko } from "./locales/ko";

export type Locale = "zh" | "en" | "ja" | "ko" | "es" | "fr" | "de" | "ru" | "pt";

/** 可选界面语言（显示名用各自语言写，便于识别） */
export const LOCALES: { code: Locale; name: string }[] = [
  { code: "zh", name: "中文" },
  { code: "en", name: "English" },
  { code: "ja", name: "日本語" },
  { code: "ko", name: "한국어" },
  { code: "es", name: "Español" },
  { code: "fr", name: "Français" },
  { code: "de", name: "Deutsch" },
  { code: "ru", name: "Русский" },
  { code: "pt", name: "Português" },
];

// 原有四种语言随主包加载；新增语言按需拆包，避免每次启动都下载/解析整套词典。
const DICTS: Partial<Record<Locale, Record<string, string>>> = { zh, en, ja, ko };
const LAZY_LOADERS: Partial<Record<Locale, () => Promise<Record<string, string>>>> = {
  es: () => import("./locales/es").then((m) => m.es),
  fr: () => import("./locales/fr").then((m) => m.fr),
  de: () => import("./locales/de").then((m) => m.de),
  ru: () => import("./locales/ru").then((m) => m.ru),
  pt: () => import("./locales/pt").then((m) => m.pt),
};
const pending = new Map<Locale, Promise<void>>();

/** 确保某种语言的词典已加载（新增语言是动态导入的）。 */
export async function ensureLocale(locale: Locale): Promise<void> {
  if (DICTS[locale]) return;
  const load = LAZY_LOADERS[locale];
  if (!load) return;
  let task = pending.get(locale);
  if (!task) {
    task = load()
      .then((dict) => {
        DICTS[locale] = dict;
      })
      .finally(() => pending.delete(locale));
    pending.set(locale, task);
  }
  await task;
}

/** 是否是受支持的界面语言 */
export function isLocale(code: string): code is Locale {
  return LOCALES.some((l) => l.code === code);
}

/** 当前界面语言 */
let current = $state<Locale>("zh");

export function getLocale(): Locale {
  return current;
}

/** 切换界面语言（立即生效） */
export function setLocale(locale: Locale): void {
  current = locale;
  // 同步 <html lang>，影响浏览器/系统级的字体与朗读行为
  if (typeof document !== "undefined") {
    document.documentElement.setAttribute("lang", locale);
  }
}

/**
 * 取一条译文。
 *
 * @param key  点分命名空间 key，如 `nav.record`
 * @param vars 插值变量，字符串里用 `{name}` 占位
 */
export function t(key: string, vars?: Record<string, string | number>): string {
  const raw = DICTS[current]?.[key] ?? zh[key] ?? key;
  if (!vars) return raw;
  return raw.replace(/\{(\w+)\}/g, (_, name: string) => {
    const v = vars[name];
    return v === undefined ? `{${name}}` : String(v);
  });
}

/** 供测试/调试：某个 key 在各语言下的译文 */
export function peek(key: string): Record<Locale, string | undefined> {
  return {
    zh: DICTS.zh?.[key],
    en: DICTS.en?.[key],
    ja: DICTS.ja?.[key],
    ko: DICTS.ko?.[key],
    es: DICTS.es?.[key],
    fr: DICTS.fr?.[key],
    de: DICTS.de?.[key],
    ru: DICTS.ru?.[key],
    pt: DICTS.pt?.[key],
  };
}
