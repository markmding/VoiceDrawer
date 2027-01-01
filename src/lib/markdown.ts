/**
 * VoiceDrawer · 声屉 —— 轻量 Markdown 渲染（编辑页预览与知识库问答共用）
 *
 * 不引入 marked 等第三方库（减少依赖面与 XSS 面）。
 * 支持 LLM 常见输出：标题、段落、有序/无序列表（含任务项）、围栏代码块、
 * 引用、水平线、表格、行内代码、粗体/斜体、链接。原始 HTML 一律转义。
 * 不追求完整 CommonMark：嵌套列表按平铺处理，脚注/内嵌 HTML 等不专门支持。
 */

// HTML 转义映射表。用字符码构造实体，避免源码里出现裸的可疑序列。
const AMP = String.fromCharCode(38);

const ESC_MAP: Record<string, string> = {
  "&": AMP + "amp;",
  "<": AMP + "lt;",
  ">": AMP + "gt;",
  '"': AMP + "quot;",
  "'": AMP + "#39;",
};

/**
 * 转义 HTML 特殊字符。
 *
 * 渲染的是 LLM 产出的内容，必须先转义再插入 DOM，否则 LLM 输出的 script
 * 标签会被当作真实标签执行（Tauri webview 里的 XSS 可以调用已暴露的 command，
 * 危害比普通网页大）。
 */
export function escapeHtml(s: string): string {
  let out = "";
  for (const ch of s) {
    out += ESC_MAP[ch] ?? ch;
  }
  return out;
}

/**
 * 链接协议白名单。
 *
 * LLM 可能输出 `[点我](javascript:...)` 或 `data:` 链接；在 Tauri webview 里
 * 打开这类链接危害远大于普通网页。只放行 http / https / mailto，以及相对路径
 * 与锚点；其它带协议的 URL 退化成纯文本。
 */
function safeHref(raw: string): string | null {
  const url = raw.trim();
  if (url === "") return null;
  if (/^(https?:|mailto:)/i.test(url)) return url;
  // 相对路径 / 锚点 / 查询串
  if (/^[/#?]/.test(url)) return url;
  // 任何形如 `scheme:` 但不在白名单里的都拒绝
  if (/^[a-z][a-z0-9+.-]*:/i.test(url)) return null;
  // 没有协议：按相对链接处理
  return url;
}

/** 粗体/斜体（输入已经过 HTML 转义；链接与行内代码已由占位符保护） */
function applyEmphasis(escaped: string): string {
  return escaped
    .replace(/\*\*([^*\n]+)\*\*/g, "<strong>$1</strong>")
    .replace(/__([^_\n]+)__/g, "<strong>$1</strong>")
    .replace(/(^|[^\w*])\*([^*\n]+)\*(?!\*)/g, "$1<em>$2</em>")
    .replace(/(^|[^\w_])_([^_\n]+)_(?=$|[^\w])/g, "$1<em>$2</em>");
}

/** 行内标记渲染（在已转义的文本上做替换） */
function renderInline(escaped: string): string {
  // 行内代码与链接先暂存为占位符，避免 URL 里的下划线/星号被强调规则改写，
  // 也避免代码片段里的星号被当成粗体。
  const stash: string[] = [];
  const keep = (html: string): string => {
    stash.push(html);
    return `\u0000${stash.length - 1}\u0000`;
  };

  let text = escaped.replace(/`([^`\n]+)`/g, (_whole: string, code: string) =>
    keep(`<code>${code}</code>`),
  );
  text = text.replace(
    /\[([^\]]+)\]\(([^)\s]+)(?:\s+[^)]*)?\)/g,
    (_whole: string, label: string, href: string) => {
      const safe = safeHref(href);
      // 不安全协议按纯文本保留，链接本身不渲染
      return safe
        ? keep(`<a href="${safe}" rel="noopener noreferrer">${applyEmphasis(label)}</a>`)
        : label;
    },
  );
  text = applyEmphasis(text);
  return text.replace(/\u0000(\d+)\u0000/g, (_whole: string, i: string) => stash[Number(i)] ?? "");
}

/**
 * Markdown 预览渲染。
 *
 * 只处理标题、段落（连续行用 <br> 保持换行）、有序/无序列表（含任务项）、
 * 粗体/斜体、行内代码、围栏代码块、引用、水平线、表格、链接。
 */
export function renderMarkdown(md: string): string {
  const lines = md.replace(/\r\n?/g, "\n").split("\n");
  const out: string[] = [];
  let inCode = false;
  let fence = "";
  let codeLines: string[] = [];
  let listKind: "ul" | "ol" | null = null;
  let inTable = false;
  let para: string[] = [];

  const flushParagraph = (): void => {
    if (para.length > 0) {
      out.push(`<p>${para.join("<br>")}</p>`);
      para = [];
    }
  };
  const closeList = (): void => {
    if (listKind) {
      out.push(`</${listKind}>`);
      listKind = null;
    }
  };
  const closeTable = (): void => {
    if (inTable) {
      out.push("</tbody></table>");
      inTable = false;
    }
  };
  const closeBlocks = (): void => {
    flushParagraph();
    closeList();
    closeTable();
  };

  for (const raw of lines) {
    // 围栏代码块（``` 或 ~~~；闭合围栏需同字符且不短于开头）
    const fenceMatch = raw.match(/^\s*(`{3,}|~{3,})/);
    if (inCode) {
      if (
        fenceMatch &&
        fenceMatch[1][0] === fence[0] &&
        fenceMatch[1].length >= fence.length
      ) {
        out.push(`<pre><code>${codeLines.join("\n")}</code></pre>`);
        inCode = false;
        fence = "";
        codeLines = [];
      } else {
        codeLines.push(escapeHtml(raw));
      }
      continue;
    }
    if (fenceMatch) {
      closeBlocks();
      inCode = true;
      fence = fenceMatch[1];
      codeLines = [];
      continue;
    }

    const trimmed = raw.trim();

    // 表格行
    if (trimmed.startsWith("|")) {
      flushParagraph();
      closeList();
      const cells = trimmed
        .replace(/^\|/, "")
        .replace(/\|$/, "")
        .split("|")
        .map((c) => c.trim());
      // 分隔行
      if (cells.every((c) => /^:?-{2,}:?$/.test(c))) continue;
      if (!inTable) {
        out.push("<table><thead><tr>");
        out.push(cells.map((c) => `<th>${renderInline(escapeHtml(c))}</th>`).join(""));
        out.push("</tr></thead><tbody>");
        inTable = true;
      } else {
        out.push(
          `<tr>${cells.map((c) => `<td>${renderInline(escapeHtml(c))}</td>`).join("")}</tr>`,
        );
      }
      continue;
    }
    closeTable();

    // 空行
    if (trimmed === "") {
      flushParagraph();
      closeList();
      continue;
    }

    // 标题
    const h = raw.match(/^\s{0,3}(#{1,6})\s+(.*)$/);
    if (h) {
      flushParagraph();
      closeList();
      const level = h[1].length;
      out.push(`<h${level}>${renderInline(escapeHtml(h[2]))}</h${level}>`);
      continue;
    }

    // 引用
    const q = raw.match(/^\s{0,3}>\s?(.*)$/);
    if (q) {
      flushParagraph();
      closeList();
      out.push(`<blockquote>${renderInline(escapeHtml(q[1]))}</blockquote>`);
      continue;
    }

    // 水平线
    if (/^\s{0,3}([-*_])(?:\s*\1){2,}\s*$/.test(raw)) {
      flushParagraph();
      closeList();
      out.push("<hr>");
      continue;
    }

    // 无序列表（含任务项）/ 有序列表
    const ul = raw.match(/^\s*[-*+]\s+(.*)$/);
    const ol = ul ? null : raw.match(/^\s*(\d+)[.)]\s+(.*)$/);
    if (ul || ol) {
      flushParagraph();
      const kind: "ul" | "ol" = ul ? "ul" : "ol";
      if (listKind !== kind) {
        closeList();
        out.push(kind === "ul" ? "<ul>" : "<ol>");
        listKind = kind;
      }
      if (ul) {
        const task = ul[1].match(/^\[([ xX])\]\s*(.*)$/);
        if (task) {
          const checked = task[1].toLowerCase() === "x" ? " checked" : "";
          out.push(
            `<li><input type="checkbox" disabled${checked}/> ${renderInline(escapeHtml(task[2]))}</li>`,
          );
        } else {
          out.push(`<li>${renderInline(escapeHtml(ul[1]))}</li>`);
        }
      } else if (ol) {
        out.push(`<li>${renderInline(escapeHtml(ol[2]))}</li>`);
      }
      continue;
    }
    closeList();

    // 段落：连续普通行合并，行间保留软换行
    para.push(renderInline(escapeHtml(trimmed)));
  }

  if (inCode) out.push(`<pre><code>${codeLines.join("\n")}</code></pre>`);
  closeBlocks();

  return out.join("\n");
}
