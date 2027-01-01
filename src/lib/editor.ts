/**
 * VoiceDrawer · 声屉 —— CodeMirror 6 集成
 *
 * 不依赖第三方 Svelte wrapper，手写绑定，避免版本耦合。
 * 用法见 `src/pages/EditorPage.svelte`。
 */

import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap, lineNumbers, highlightActiveLine } from "@codemirror/view";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { searchKeymap, highlightSelectionMatches, search } from "@codemirror/search";
import { syntaxHighlighting, defaultHighlightStyle } from "@codemirror/language";
import { languages } from "@codemirror/language-data";

/** 编辑器主题（跟随应用的深浅色） */
export function createTheme(dark: boolean): Extension {
  return EditorView.theme(
    {
      "&": {
        height: "100%",
        fontSize: "13px",
        backgroundColor: dark ? "#1e2025" : "#ffffff",
        color: dark ? "#e8eaed" : "#1a1c1f",
      },
      ".cm-content": {
        fontFamily:
          "'SF Mono', 'Cascadia Code', Consolas, 'Noto Sans Mono', 'Microsoft YaHei', monospace",
        padding: "12px",
        lineHeight: "1.7",
      },
      ".cm-gutters": {
        backgroundColor: dark ? "#1a1c1f" : "#f6f7f9",
        color: dark ? "#767c88" : "#8a909e",
        border: "none",
      },
      ".cm-activeLine": {
        backgroundColor: dark ? "rgba(255,255,255,0.04)" : "rgba(0,0,0,0.03)",
      },
      ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
        // 选中底色跟随品牌色（此前写死紫色 rgba，换主题色时会残留旧色）
        backgroundColor: dark
          ? "color-mix(in srgb, var(--brand-accent) 25%, transparent)"
          : "color-mix(in srgb, var(--brand-accent) 18%, transparent)",
      },
      ".cm-cursor": { borderLeftColor: "var(--brand-accent)" },
      ".cm-selectionMatch": {
        backgroundColor: dark
          ? "color-mix(in srgb, var(--brand-accent) 18%, transparent)"
          : "color-mix(in srgb, var(--brand-accent) 12%, transparent)",
      },
    },
    { dark },
  );
}

/** 每个编辑器实例的主题槽位：深浅色切换时只重配主题，不重建编辑器（保留撤销栈/光标） */
const themeCompartments = new WeakMap<EditorView, Compartment>();

/** 运行时切换编辑器主题（跟随应用 data-theme 变化） */
export function applyEditorTheme(view: EditorView, dark: boolean): void {
  const compartment = themeCompartments.get(view);
  if (!compartment) return;
  view.dispatch({ effects: compartment.reconfigure(createTheme(dark)) });
}

/** 创建编辑器实例 */
export function createEditor(
  parent: HTMLElement,
  doc: string,
  onChange: (value: string) => void,
  dark: boolean,
): EditorView {
  const theme = new Compartment();
  const state = EditorState.create({
    doc,
    extensions: [
      lineNumbers(),
      history(),
      highlightActiveLine(),
      highlightSelectionMatches(),
      search({ top: true }),
      markdown({ base: markdownLanguage, codeLanguages: languages }),
      syntaxHighlighting(defaultHighlightStyle, { fallback: true }),
      keymap.of([...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
      theme.of(createTheme(dark)),
      EditorView.lineWrapping,
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          onChange(update.state.doc.toString());
        }
      }),
    ],
  });

  const view = new EditorView({ state, parent });
  themeCompartments.set(view, theme);
  return view;
}

export { escapeHtml, renderMarkdown } from "./markdown";
