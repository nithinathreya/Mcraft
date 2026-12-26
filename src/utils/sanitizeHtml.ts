/**
 * Defense-in-depth HTML sanitizer for `dangerouslySetInnerHTML` sinks.
 * Strips dangerous tags (`script`, `iframe`, `object`, `embed`, `style`, `link`, `meta`, `base`, `form`),
 * inline event handlers (`on*`), and unsafe URI schemes (`javascript:`, `vbscript:`, `data:text/html`).
 */
export function sanitizeHtmlForRender(rawHtml: string): string {
  if (!rawHtml) return "";

  let cleaned = rawHtml
    // Remove HTML comments
    .replace(/<!--[\s\S]*?-->/g, "")
    // Remove dangerous paired elements and their contents
    .replace(/<\s*(script|iframe|object|embed|style|svg|math|form|textarea|select|button)\b[^>]*>[\s\S]*?<\s*\/\s*\1\s*>/gi, "")
    // Remove dangerous self-closing / unpaired elements
    .replace(/<\s*(script|iframe|object|embed|style|link|meta|base|input|source|track)\b[^>]*\/?\s*>/gi, "");

  // Strip inline event handler attributes (e.g., onerror=..., onclick=...)
  cleaned = cleaned.replace(
    /\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi,
    ""
  );

  // Neutralize unsafe URL schemes in href/src/xlink:href/action/formaction
  cleaned = cleaned.replace(
    /\b(href|src|xlink:href|action|formaction)\s*=\s*(["']?)\s*(?:javascript\s*:|vbscript\s*:|data\s*:\s*text\/html)[^"'>\s]*\2/gi,
    '$1="#"'
  );

  return cleaned;
}
