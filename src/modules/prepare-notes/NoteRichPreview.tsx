import React, { useMemo } from "react";
import katex from "katex";
import "katex/dist/katex.min.css";
import { JsxGraphBoard } from "@/components/jsxgraph/JsxGraphBoard";
import type { JsxGraphSpec } from "@/components/jsxgraph/jsxgraphSpec";
import type { EditorThemePalette, EditorTypographySettings } from "./noteThemes";
import { sanitizeHtmlForRender } from "@/utils/sanitizeHtml";

interface NoteRichPreviewProps {
  title: string;
  markdown: string;
  theme: EditorThemePalette;
  typography: EditorTypographySettings;
}

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function renderLatex(expr: string, displayMode: boolean): string {
  const cleaned = expr.trim();
  if (!cleaned) return "";
  try {
    return katex.renderToString(cleaned, {
      displayMode,
      throwOnError: false,
      strict: false,
      trust: false,
      output: "html",
    });
  } catch {
    return `<span class="mcraft-math-error">${escapeHtml(cleaned)}</span>`;
  }
}

/**
 * Renders MCraft Markdown with offline KaTeX math support ($$...$$, $...$, \[...\], \(...\)),
 * tables, headings, code blocks, checklists, ==highlights==, %%comments%%, and [[Wiki-Links]].
 * Escapes all raw HTML first to prevent XSS.
 */
function renderMarkdownWithMath(source: string): { html: string; mathCount: number } {
  const tokens: string[] = [];
  let mathCount = 0;

  const stash = (renderedHtml: string): string => {
    const idx = tokens.length;
    tokens.push(renderedHtml);
    return `\u0000MCRAFT_TOK_${idx}\u0000`;
  };

  // 1. Protect fenced code blocks first so `$` inside code is untouched
  let text = source.replace(/\r\n/g, "\n").replace(/```([^\n]*)\n([\s\S]*?)```/g, (_, lang, code) => {
    const langLabel = lang.trim()
      ? `<div class="mcraft-code-lang">${escapeHtml(lang.trim())}</div>`
      : "";
    return stash(
      `<pre class="mcraft-pre">${langLabel}<code>${escapeHtml(code.replace(/\n$/, ""))}</code></pre>`
    );
  });

  // 2. Strip Obsidian/MCraft comments %%...%%
  text = text.replace(/%%[\s\S]*?%%/g, "");

  // 3. Protect inline code spans
  text = text.replace(/`([^`\n]+)`/g, (_, code) =>
    stash(`<code class="mcraft-inline-code">${escapeHtml(code)}</code>`)
  );

  // 4. Display equations: $$...$$ and \[...\]
  text = text.replace(/\$\$([\s\S]+?)\$\$/g, (_, expr) => {
    mathCount += 1;
    return stash(`<div class="mcraft-math-block">${renderLatex(expr, true)}</div>`);
  });
  text = text.replace(/\\\[([\s\S]+?)\\\]/g, (_, expr) => {
    mathCount += 1;
    return stash(`<div class="mcraft-math-block">${renderLatex(expr, true)}</div>`);
  });

  // 5. Inline equations: \(...\) and $...$ (avoid matching currency like $100 or \$)
  text = text.replace(/\\\(([\s\S]+?)\\\)/g, (_, expr) => {
    mathCount += 1;
    return stash(`<span class="mcraft-math-inline">${renderLatex(expr, false)}</span>`);
  });
  text = text.replace(/(?<!\\)\$(?!\s)((?:\\.|[^$\\\n])+?)(?<!\s|\\)\$(?!\d)/g, (_, expr) => {
    // Skip pure currency / numbers like "$50" or "$12.99"
    if (/^\d+(?:[.,]\d+)?$/.test(expr.trim())) {
      return `$${expr}$`;
    }
    mathCount += 1;
    return stash(`<span class="mcraft-math-inline">${renderLatex(expr, false)}</span>`);
  });

  // Unescape literal \$
  text = text.replace(/\\\$/g, "$");

  // 6. Block-level formatting on escaped lines
  const formatInline = (raw: string): string => {
    let s = escapeHtml(raw);
    s = s.replace(/==(.+?)==/g, '<mark class="mcraft-mark">$1</mark>');
    s = s.replace(/\[\[([^\]]+)\]\]/g, '<span class="mcraft-wikilink">$1</span>');
    s = s.replace(/\*\*(.+?)\*\*/g, "<strong>$1</strong>");
    s = s.replace(/__(.+?)__/g, "<strong>$1</strong>");
    s = s.replace(/~~(.+?)~~/g, "<del>$1</del>");
    s = s.replace(/(?<!\*)\*([^*\n]+)\*(?!\*)/g, "<em>$1</em>");
    s = s.replace(/(?<!\w)_([^_\n]+)_(?!\w)/g, "<em>$1</em>");
    return s;
  };

  const lines = text.split("\n");
  const out: string[] = [];
  let i = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i += 1;
      continue;
    }

    // Standalone stashed block (code block or display equation)
    const tokOnly = trimmed.match(/^\u0000MCRAFT_TOK_(\d+)\u0000$/);
    if (tokOnly) {
      const idx = Number(tokOnly[1]);
      const tokHtml = tokens[idx] ?? "";
      if (tokHtml.startsWith("<pre") || tokHtml.startsWith("<div")) {
        out.push(tokHtml);
        i += 1;
        continue;
      }
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      out.push('<hr class="mcraft-hr" />');
      i += 1;
      continue;
    }

    // Headings
    const heading = trimmed.match(/^(#{1,6})\s+(.*)$/);
    if (heading) {
      const level = heading[1].length;
      out.push(`<h${level} class="mcraft-h${level}">${formatInline(heading[2])}</h${level}>`);
      i += 1;
      continue;
    }

    // Blockquote
    if (trimmed.startsWith(">")) {
      const qLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith(">")) {
        qLines.push(formatInline(lines[i].trim().replace(/^>\s?/, "")));
        i += 1;
      }
      out.push(`<blockquote class="mcraft-quote">${qLines.join("<br />")}</blockquote>`);
      continue;
    }

    // Markdown table
    if (
      trimmed.includes("|") &&
      i + 1 < lines.length &&
      /^\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1].trim())
    ) {
      const parseCells = (row: string) =>
        row
          .trim()
          .replace(/^\|/, "")
          .replace(/\|$/, "")
          .split("|")
          .map((c) => formatInline(c.trim()));

      const headers = parseCells(lines[i]);
      i += 2;
      const bodyRows: string[][] = [];
      while (i < lines.length && lines[i].trim().includes("|") && lines[i].trim() !== "") {
        bodyRows.push(parseCells(lines[i]));
        i += 1;
      }
      out.push(
        `<div class="mcraft-table-wrap"><table class="mcraft-table"><thead><tr>${headers
          .map((h) => `<th>${h}</th>`)
          .join("")}</tr></thead><tbody>${bodyRows
          .map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join("")}</tr>`)
          .join("")}</tbody></table></div>`
      );
      continue;
    }

    // Unordered / Task list
    if (/^[-*+]\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^[-*+]\s+/.test(lines[i].trim())) {
        const content = lines[i].trim().replace(/^[-*+]\s+/, "");
        const task = content.match(/^\[([ xX])\]\s+(.*)$/);
        if (task) {
          const checked = task[1].toLowerCase() === "x";
          items.push(
            `<li class="mcraft-task"><input type="checkbox" disabled ${
              checked ? "checked" : ""
            } /><span>${formatInline(task[2])}</span></li>`
          );
        } else {
          items.push(`<li>${formatInline(content)}</li>`);
        }
        i += 1;
      }
      out.push(`<ul class="mcraft-ul">${items.join("")}</ul>`);
      continue;
    }

    // Ordered list
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        const content = lines[i].trim().replace(/^\d+\.\s+/, "");
        items.push(`<li>${formatInline(content)}</li>`);
        i += 1;
      }
      out.push(`<ol class="mcraft-ol">${items.join("")}</ol>`);
      continue;
    }

    // Paragraph (collect consecutive plain lines)
    const pLines: string[] = [];
    while (i < lines.length) {
      const cur = lines[i].trim();
      if (
        !cur ||
        /^(#{1,6}\s+|>\s?|[-*+]\s+|\d+\.\s+|(-{3,}|\*{3,}|_{3,})$)/.test(cur)
      ) {
        break;
      }
      if (
        cur.includes("|") &&
        i + 1 < lines.length &&
        /^\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1].trim())
      ) {
        break;
      }
      const soloTok = cur.match(/^\u0000MCRAFT_TOK_(\d+)\u0000$/);
      if (soloTok) {
        const t = tokens[Number(soloTok[1])] ?? "";
        if (t.startsWith("<pre") || t.startsWith("<div")) break;
      }
      pLines.push(formatInline(cur));
      i += 1;
    }
    if (pLines.length > 0) {
      out.push(`<p class="mcraft-p">${pLines.join("<br />")}</p>`);
    }
  }

  // 7. Restore stashed code/math HTML tokens
  let html = out.join("\n");
  for (let pass = 0; pass < 2; pass++) {
    html = html.replace(/\u0000MCRAFT_TOK_(\d+)\u0000/g, (_, idxStr) => {
      return tokens[Number(idxStr)] ?? "";
    });
  }

  return { html, mathCount };
}

function splitMarkdownAndJsxGraph(source: string): Array<
  | { kind: "markdown"; content: string }
  | { kind: "jsxgraph"; spec: JsxGraphSpec | null; raw: string }
> {
  const parts: Array<
    | { kind: "markdown"; content: string }
    | { kind: "jsxgraph"; spec: JsxGraphSpec | null; raw: string }
  > = [];
  const re = /```jsxgraph\s*\r?\n([\s\S]*?)```/g;
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  while ((match = re.exec(source)) !== null) {
    if (match.index > lastIndex) {
      parts.push({ kind: "markdown", content: source.slice(lastIndex, match.index) });
    }
    const raw = match[1].trim();
    let parsed: JsxGraphSpec | null = null;
    try {
      const obj = JSON.parse(raw) as JsxGraphSpec;
      if (obj && Array.isArray(obj.boundingBox) && Array.isArray(obj.elements)) {
        parsed = obj;
      }
    } catch {
      parsed = null;
    }
    parts.push({ kind: "jsxgraph", spec: parsed, raw });
    lastIndex = re.lastIndex;
  }
  if (lastIndex < source.length) {
    parts.push({ kind: "markdown", content: source.slice(lastIndex) });
  }
  return parts;
}

export const NoteRichPreview: React.FC<NoteRichPreviewProps> = ({
  title,
  markdown,
  theme,
  typography,
}) => {
  const segments = useMemo(() => splitMarkdownAndJsxGraph(markdown), [markdown]);
  const mathCount = useMemo(
    () =>
      segments.reduce((acc, seg) => {
        if (seg.kind !== "markdown") return acc;
        return acc + renderMarkdownWithMath(seg.content).mathCount;
      }, 0),
    [segments]
  );

  return (
    <div
      className="mcraft-rich-preview h-full w-full overflow-auto px-6 py-5"
      style={{
        backgroundColor: theme.paneBg,
        color: theme.text,
        fontFamily: typography.monospace ? "var(--font-mono)" : "var(--font-sans)",
        fontSize: `${typography.fontSize}px`,
        lineHeight: typography.lineSpacing,
      }}
    >
      <style>{`
        .mcraft-rich-preview .mcraft-h1 { font-size: 1.55em; font-weight: 700; margin: 0.4em 0 0.5em; line-height: 1.25; }
        .mcraft-rich-preview .mcraft-h2 { font-size: 1.3em; font-weight: 700; margin: 0.9em 0 0.4em; line-height: 1.3; }
        .mcraft-rich-preview .mcraft-h3 { font-size: 1.12em; font-weight: 600; margin: 0.8em 0 0.35em; }
        .mcraft-rich-preview .mcraft-h4,
        .mcraft-rich-preview .mcraft-h5,
        .mcraft-rich-preview .mcraft-h6 { font-size: 1em; font-weight: 600; margin: 0.7em 0 0.25em; }
        .mcraft-rich-preview .mcraft-p { margin: 0.55em 0; }
        .mcraft-rich-preview .mcraft-ul { list-style: disc; padding-left: 1.4em; margin: 0.5em 0; }
        .mcraft-rich-preview .mcraft-ol { list-style: decimal; padding-left: 1.4em; margin: 0.5em 0; }
        .mcraft-rich-preview .mcraft-task { list-style: none; margin-left: -1.1em; display: flex; align-items: baseline; gap: 0.45em; }
        .mcraft-rich-preview .mcraft-quote { border-left: 3px solid ${theme.accent}; padding: 0.25em 0.9em; margin: 0.7em 0; background: ${theme.accentSoft}; border-radius: 0 6px 6px 0; }
        .mcraft-rich-preview .mcraft-hr { border: 0; border-top: 1px solid ${theme.border}; margin: 1.1em 0; }
        .mcraft-rich-preview .mcraft-mark { background: rgba(250, 204, 21, 0.35); color: inherit; padding: 0 0.2em; border-radius: 3px; }
        .mcraft-rich-preview .mcraft-wikilink { color: ${theme.accent}; background: ${theme.accentSoft}; padding: 0 0.35em; border-radius: 4px; font-weight: 500; }
        .mcraft-rich-preview .mcraft-inline-code { font-family: var(--font-mono); font-size: 0.9em; background: ${theme.sidebarBg}; border: 1px solid ${theme.border}; padding: 0.05em 0.32em; border-radius: 4px; }
        .mcraft-rich-preview .mcraft-pre { font-family: var(--font-mono); font-size: 0.86em; background: ${theme.sidebarBg}; border: 1px solid ${theme.border}; padding: 0.75em 0.9em; border-radius: 8px; overflow-x: auto; margin: 0.75em 0; }
        .mcraft-rich-preview .mcraft-code-lang { font-size: 0.75em; text-transform: uppercase; letter-spacing: 0.05em; opacity: 0.6; margin-bottom: 0.35em; }
        .mcraft-rich-preview .mcraft-table-wrap { overflow-x: auto; margin: 0.75em 0; }
        .mcraft-rich-preview .mcraft-table { width: 100%; border-collapse: collapse; font-size: 0.92em; }
        .mcraft-rich-preview .mcraft-table th,
        .mcraft-rich-preview .mcraft-table td { border: 1px solid ${theme.border}; padding: 0.45em 0.65em; text-align: left; }
        .mcraft-rich-preview .mcraft-table th { background: ${theme.sidebarBg}; font-weight: 600; }
        .mcraft-rich-preview .mcraft-math-block { margin: 0.9em 0; padding: 0.6em 0.8em; overflow-x: auto; text-align: center; border-radius: 8px; background: ${theme.sidebarBg}; border: 1px solid ${theme.border}; }
        .mcraft-rich-preview .mcraft-math-inline .katex { font-size: 1.05em; }
        .mcraft-rich-preview .mcraft-math-block .katex-display { margin: 0.15em 0; }
        .mcraft-rich-preview .mcraft-math-error { color: #e11d48; font-family: var(--font-mono); font-size: 0.9em; }
        .mcraft-rich-preview .katex { color: inherit; }
      `}</style>

      <div className="mx-auto max-w-2xl">
        <div
          className="mb-4 flex items-center justify-between border-b pb-2"
          style={{ borderColor: theme.border }}
        >
          <h1 className="text-lg font-semibold leading-tight" style={{ color: theme.text }}>
            {title || "Untitled Note"}
          </h1>
          {mathCount > 0 && (
            <span
              className="shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold"
              style={{ backgroundColor: theme.accentSoft, color: theme.accent }}
            >
              {mathCount} eq{mathCount === 1 ? "" : "s"} • KaTeX
            </span>
          )}
        </div>

        {markdown.trim() ? (
          <div className="space-y-4">
            {segments.map((seg, idx) => {
              if (seg.kind === "jsxgraph") {
                return seg.spec ? (
                  <JsxGraphBoard
                    key={`jxg-${idx}`}
                    spec={seg.spec}
                    displayMode="interactive"
                    interactive
                    showToolbar
                    height={320}
                  />
                ) : (
                  <div
                    key={`jxg-err-${idx}`}
                    className="rounded border border-rose-200 bg-rose-50 px-3 py-2 text-xs text-rose-700"
                  >
                    Invalid JSXGraph JSON block in note.
                  </div>
                );
              }
              const { html } = renderMarkdownWithMath(seg.content);
              return (
                <div
                  key={`md-${idx}`}
                  dangerouslySetInnerHTML={{ __html: sanitizeHtmlForRender(html) }}
                />
              );
            })}
          </div>
        ) : (
          <p className="text-xs opacity-60">
            Start typing to see a live preview with KaTeX equations (<code>$...$</code> and{" "}
            <code>$$...$$</code>).
          </p>
        )}
      </div>
    </div>
  );
};
