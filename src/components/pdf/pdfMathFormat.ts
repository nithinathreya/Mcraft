import katex from "katex";
import "katex/dist/katex.min.css";

function escapeHtml(raw: string): string {
  return raw
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

const PUA_MATH_MAP: Record<string, string> = {
  "\uF02B": "+",
  "\uF02D": "-",
  "\uF03D": "=",
  "\uF0B1": "±",
  "\uF0B4": "×",
  "\uF0B8": "÷",
  "\uF0A3": "≤",
  "\uF0B3": "≥",
  "\uF0B9": "≠",
  "\uF0BB": "≈",
  "\uF0A5": "∞",
  "\uF0D6": "√",
  "\uF0F2": "∫",
  "\uF0E5": "∑",
  "\uF0AE": "→",
  "\uF0DE": "⇒",
  "\uF0DB": "⇔",
  "\uF061": "α",
  "\uF062": "β",
  "\uF067": "γ",
  "\uF064": "δ",
  "\uF065": "ε",
  "\uF071": "θ",
  "\uF06C": "λ",
  "\uF06D": "μ",
  "\uF070": "π",
  "\uF072": "ρ",
  "\uF073": "σ",
  "\uF077": "ω",
  "\uF044": "Δ",
  "\uF057": "Ω",
};

const SUPER_MAP: Record<string, string> = {
  "⁰": "0",
  "¹": "1",
  "²": "2",
  "³": "3",
  "⁴": "4",
  "⁵": "5",
  "⁶": "6",
  "⁷": "7",
  "⁸": "8",
  "⁹": "9",
  "⁺": "+",
  "⁻": "-",
  "ⁿ": "n",
};

const SUB_MAP: Record<string, string> = {
  "₀": "0",
  "₁": "1",
  "₂": "2",
  "₃": "3",
  "₄": "4",
  "₅": "5",
  "₆": "6",
  "₇": "7",
  "₈": "8",
  "₉": "9",
  "₊": "+",
  "₋": "-",
};

const UNICODE_TO_TEX: Array<[RegExp, string]> = [
  [/≤/g, "\\le "],
  [/≥/g, "\\ge "],
  [/≠/g, "\\ne "],
  [/≈/g, "\\approx "],
  [/±/g, "\\pm "],
  [/×/g, "\\times "],
  [/÷/g, "\\div "],
  [/∞/g, "\\infty "],
  [/→/g, "\\to "],
  [/⇒/g, "\\Rightarrow "],
  [/⇔/g, "\\Leftrightarrow "],
  [/∫/g, "\\int "],
  [/∑/g, "\\sum "],
  [/α/g, "\\alpha "],
  [/β/g, "\\beta "],
  [/γ/g, "\\gamma "],
  [/δ/g, "\\delta "],
  [/ε/g, "\\varepsilon "],
  [/θ/g, "\\theta "],
  [/λ/g, "\\lambda "],
  [/μ/g, "\\mu "],
  [/π/g, "\\pi "],
  [/ρ/g, "\\rho "],
  [/σ/g, "\\sigma "],
  [/ω/g, "\\omega "],
  [/Δ/g, "\\Delta "],
  [/Ω/g, "\\Omega "],
];

/** Replaces broken Symbol-font private-use characters from PDFs with clean Unicode math. */
export function repairPdfMathGlyphs(input: string): string {
  let out = "";
  for (const ch of input) {
    out += PUA_MATH_MAP[ch] ?? ch;
  }
  return out;
}

/** Converts common PDF-extracted equation fragments into KaTeX-compatible LaTeX. */
export function normalizePdfExprToLatex(raw: string): string {
  let s = repairPdfMathGlyphs(raw).trim();
  // Convert Unicode superscript runs (e.g. x²³ -> x^{23})
  s = s.replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻ⁿ]+/g, (run) => {
    const mapped = [...run].map((c) => SUPER_MAP[c] ?? c).join("");
    return `^{${mapped}}`;
  });
  // Convert Unicode subscript runs (e.g. H₂O -> H_{2}O)
  s = s.replace(/[₀₁₂₃₄₅₆₇₈₉₊₋]+/g, (run) => {
    const mapped = [...run].map((c) => SUB_MAP[c] ?? c).join("");
    return `_{${mapped}}`;
  });
  // √(expr) or √x -> \sqrt{expr}
  s = s.replace(/√\s*\(([^()]+)\)/g, "\\sqrt{$1}");
  s = s.replace(/√\s*([A-Za-z0-9]+)/g, "\\sqrt{$1}");
  // d y / d x -> \frac{dy}{dx}
  s = s.replace(/\bd\s*([A-Za-z])\s*\/\s*d\s*([A-Za-z])\b/g, "\\frac{d$1}{d$2}");
  // ASCII arrow -> \to
  s = s.replace(/->/g, "\\to ");
  // Physics units & powers: m/s^2 -> \text{m/s}^2, mol^-1 -> \text{mol}^{-1}, 10^-3 -> 10^{-3}
  s = s.replace(/\bm\/s\^2\b/g, "\\text{m/s}^{2}");
  s = s.replace(/\bmol\^-1\b/g, "\\text{mol}^{-1}");
  s = s.replace(/(\d+|[A-Za-z])\^(-?\d+)/g, "$1^{$2}");
  // Chemical formulas when present (H2O, H2SO4, CO2, NH3)
  if (/\b(?:H2O|H2SO4|CO2|NH3)\b/.test(s)) {
    s = s.replace(/\bH2SO4\b/g, "\\text{H}_{2}\\text{SO}_{4}");
    s = s.replace(/\bH2O\b/g, "\\text{H}_{2}\\text{O}");
    s = s.replace(/\bCO2\b/g, "\\text{CO}_{2}");
    s = s.replace(/\bNH3\b/g, "\\text{NH}_{3}");
  }
  // Replace remaining Unicode math symbols with LaTeX commands
  for (const [re, cmd] of UNICODE_TO_TEX) {
    s = s.replace(re, cmd);
  }
  return s;
}

/**
 * Renders a `MirageLayoutBlock`'s `katex_markdown` to safe HTML with KaTeX math.
 * Always falls back cleanly to HTML-escaped readable text if any expression fails parsing.
 */
export function renderMirageBlockToHtml(block: {
  block_type: string;
  katex_markdown: string;
  plain_clean_text: string;
}): string {
  const source = (block.katex_markdown || block.plain_clean_text || "").trim();
  if (!source) return "";
  if (block.block_type === "equation_display") {
    const inner = source.replace(/^\$\$|\$\$$/g, "").trim();
    return safeKatex(normalizePdfExprToLatex(inner), true);
  }
  return renderPdfMathHtml(source) ?? escapeHtml(source);
}

const HAS_EXPLICIT_TEX = /(\$\$[\s\S]+?\$\$|\$[^$\n]+?\$|\\\([\s\S]+?\\\)|\\\[[\s\S]+?\\\])/;
const HAS_TEX_CMD = /\\(?:frac|sqrt|int|sum|lim|sin|cos|tan|log|ln|alpha|beta|gamma|theta|pi|lambda|mu|omega|Delta|Omega|pm|times|div|le|ge|ne|approx|infty|to|Rightarrow)\b/;
const HAS_MATH_CUE = /[\uF02B\uF02D\uF03D\uF0A3\uF0A5\uF0B1\uF0B3\uF0B4\uF0B8\uF0B9\uF0D6\uF0F2\uF0E5⁰¹²³⁴⁵⁶⁷⁸⁹₀₁₂₃₄₅₆₇₈₉√∫∑±×÷≤≥≠≈∞→⇒⇔αβγδεθλμπρσωΔΩ]|\^[A-Za-z0-9({-]|\bd\s*[A-Za-z]\s*\/\s*d\s*[A-Za-z]\b|\b(?:H2O|H2SO4|CO2|NH3)\b|->|\b[A-Za-z0-9()]{1,6}\s*=\s*[-+]?[A-Za-z0-9()√]+(?:\s*[+\-*/^]\s*[A-Za-z0-9()√]+)*/;

function safeKatex(expr: string, displayMode: boolean): string {
  try {
    return katex.renderToString(expr.trim(), {
      displayMode,
      throwOnError: false,
      strict: false,
      trust: false,
    });
  } catch {
    return escapeHtml(expr);
  }
}

/**
 * Renders a PDF Clean Reading paragraph or Text Layout span with KaTeX for broken
 * equations and math expressions. Returns `null` when the input is plain prose so
 * non-math text stays lightweight React text nodes.
 */
export function renderPdfMathHtml(rawText: string): string | null {
  if (!rawText) return null;
  const text = repairPdfMathGlyphs(rawText);
  const explicit = HAS_EXPLICIT_TEX.test(text);
  const texCmd = HAS_TEX_CMD.test(text);
  const cue = HAS_MATH_CUE.test(text);
  if (!explicit && !texCmd && !cue) return null;

  // Case 1: Explicit LaTeX delimiters ($...$, $$...$$, \(...\), \[...\])
  if (explicit) {
    const tokenRe = /(\$\$[\s\S]+?\$\$|\\\[[\s\S]+?\\\]|\$[^$\n]+?\$|\\\([\s\S]+?\\\))/g;
    let html = "";
    let last = 0;
    let match: RegExpExecArray | null;
    while ((match = tokenRe.exec(text)) !== null) {
      if (match.index > last) {
        html += escapeHtml(text.slice(last, match.index));
      }
      const tok = match[0];
      if (tok.startsWith("$$") && tok.endsWith("$$")) {
        html += safeKatex(tok.slice(2, -2), true);
      } else if (tok.startsWith("\\[") && tok.endsWith("\\]")) {
        html += safeKatex(tok.slice(2, -2), true);
      } else if (tok.startsWith("\\(") && tok.endsWith("\\)")) {
        html += safeKatex(tok.slice(2, -2), false);
      } else {
        html += safeKatex(tok.slice(1, -1), false);
      }
      last = match.index + tok.length;
    }
    if (last < text.length) {
      html += escapeHtml(text.slice(last));
    }
    return html;
  }

  // Case 2: Short standalone equation / expression (common in Text Layout spans & formula lines)
  const MATH_ONLY_WORDS = new Set([
    "sin", "cos", "tan", "cot", "sec", "csc",
    "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "log", "ln", "exp", "lim", "max", "min", "mod", "det",
    "deg", "rad", "dx", "dy", "dz", "dt", "dr", "da",
    "mol", "kg", "cm", "mm", "km", "hz", "pa", "ev", "kj", "kw", "ma", "mv", "ph",
  ]);
  const trimmed = text.trim();
  const wordCount = trimmed.split(/\s+/).length;
  const proseWords = (trimmed.match(/\b[A-Za-z]{2,}\b/g) ?? []).filter(
    (w) => !MATH_ONLY_WORDS.has(w.toLowerCase())
  );
  const looksLikeSentence = trimmed.endsWith("?") || trimmed.includes(". ");
  if (texCmd && proseWords.length === 0 && !looksLikeSentence) {
    return safeKatex(normalizePdfExprToLatex(trimmed), false);
  }
  if (cue && wordCount <= 12 && proseWords.length === 0 && !looksLikeSentence) {
    return safeKatex(normalizePdfExprToLatex(trimmed), false);
  }

  // Case 3: Mixed prose + inline math fragments (replace individual formula tokens with KaTeX)
  const inlineExprRe =
    /((?:[A-Za-z0-9()]+(?:\s*(?:[+\-*/=×÷±≤≥≠≈→]|->)\s*[+\-]?[A-Za-z0-9()√⁰¹²³⁴⁵⁶⁷⁸⁹₀₁₂₃₄₅₆₇₈₉^_{}]+)+)|(?:√\s*(?:\([^()]+\)|[A-Za-z0-9]+))|(?:\bd\s*[A-Za-z]\s*\/\s*d\s*[A-Za-z]\b)|(?:\b(?:H2O|H2SO4|CO2|NH3)\b)|(?:[A-Za-z0-9)]+[⁰¹²³⁴⁵⁶⁷⁸⁹₀₁₂₃₄₅₆₇₈₉]+(?:\^[A-Za-z0-9({-]+)?)|(?:[A-Za-z0-9)]+\^[A-Za-z0-9({-]+[)}]?))/g;
  let html = "";
  let last = 0;
  let m: RegExpExecArray | null;
  let replaced = false;
  while ((m = inlineExprRe.exec(text)) !== null) {
    const seg = m[0];
    if (!HAS_MATH_CUE.test(seg) && !/[=^]/.test(seg)) continue;
    if (m.index > last) {
      html += escapeHtml(text.slice(last, m.index));
    }
    html += safeKatex(normalizePdfExprToLatex(seg), false);
    last = m.index + seg.length;
    replaced = true;
  }
  if (!replaced) return null;
  if (last < text.length) {
    html += escapeHtml(text.slice(last));
  }
  return html;
}
