import { useEffect, useRef, useState } from "react";
import * as pdfjsLib from "pdfjs-dist";
import { shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type {
  ProofreadPageResult,
  ProofreadParagraph,
  ProofreadSpan,
  RawPdfTextItem,
} from "@/lib/types";
import {
  decodeLegacyIndicText,
  detectLegacyIndicEncoding,
  repairDisjointedIndicAndLatinText,
  repairHybridKannadaLeaks,
} from "./indicLegacyDecoder";

const PAGE_CACHE_MAX = 30;
const pageResultCache = new Map<string, ProofreadPageResult>();
const docWatermarkCache = new Map<string, string[]>();

const KNOWN_WM_PHRASE_RE =
  /not to be republished|@ktbs|ncert not to be|rationalis(?:e|z)d 2023-24|downloaded from|sample copy|specimen copy|draft copy|confidential|do not distribute|for review only|watermark|https?:\/\/|www\./i;

function isDiagonalRotation(rotDeg = 0): boolean {
  if (!Number.isFinite(rotDeg)) return false;
  const a = Math.abs(rotDeg) % 180;
  const nearHoriz = a <= 8 || a >= 172;
  const nearVert = Math.abs(a - 90) <= 8;
  return !nearHoriz && !nearVert;
}

/**
 * Lightweight client-side cross-page repeated watermark sampler (cached per `docKey`).
 * Samples up to 8 pages and flags exact repeated text strings appearing at the same
 * quantized coordinates on >= 60% of sampled pages (minimum 3 pages).
 */
export async function sampleDocumentWatermarks(
  pdfDoc: pdfjsLib.PDFDocumentProxy,
  docKey: string
): Promise<string[]> {
  const existing = docWatermarkCache.get(docKey);
  if (existing) return existing;

  const numPages = pdfDoc.numPages || 0;
  if (numPages < 3) {
    docWatermarkCache.set(docKey, []);
    return [];
  }

  const maxSample = Math.min(8, numPages);
  const step = Math.max(1, Math.floor(numPages / maxSample));
  const pagesToSample: number[] = [];
  for (let p = 1; p <= numPages && pagesToSample.length < maxSample; p += step) {
    pagesToSample.push(p);
  }

  const sampledPages: RawPdfTextItem[][] = [];
  for (const pNum of pagesToSample) {
    try {
      const page = await pdfDoc.getPage(pNum);
      const vp = page.getViewport({ scale: 1.0 });
      const tc = await page.getTextContent();
      sampledPages.push(extractRawPdfTextItems(tc, vp));
    } catch {
      // skip unreadable pages
    }
  }

  if (shouldUseRemoteOrTauri() && sampledPages.length >= 3) {
    try {
      const rustProfile = await tauriApi.buildDocumentWatermarkProfile(sampledPages);
      docWatermarkCache.set(docKey, rustProfile);
      return rustProfile;
    } catch {
      // fall through to lightweight local fallback
    }
  }

  const counts = new Map<string, { text: string; pages: Set<number>; interior: boolean }>();
  sampledPages.forEach((items, idx) => {
    for (const it of items) {
      const norm = it.raw_text.trim().toLowerCase().replace(/\s+/g, " ");
      if (!norm || norm.length < 3 || /^\d+$/.test(norm)) continue;
      const rotBucket = Math.round((it.rotation_deg ?? 0) / 5);
      const gridKey = `${Math.round(it.left_pct / 2)}_${Math.round(it.top_pct / 2)}_${rotBucket}_${norm}`;
      const interior = it.top_pct > 10 && it.top_pct < 90;
      const rec = counts.get(gridKey) ?? { text: norm, pages: new Set<number>(), interior };
      rec.pages.add(idx);
      rec.interior = rec.interior || interior;
      counts.set(gridKey, rec);
    }
  });

  const threshold = Math.max(3, Math.ceil(pagesToSample.length * 0.6));
  const found = new Set<string>();
  for (const rec of counts.values()) {
    if (rec.pages.size >= threshold && (rec.interior || KNOWN_WM_PHRASE_RE.test(rec.text))) {
      found.add(rec.text);
    }
  }
  const result = Array.from(found);
  docWatermarkCache.set(docKey, result);
  return result;
}

function filterFallbackWatermarks(
  items: RawPdfTextItem[],
  repeatedWatermarks: string[] = []
): { kept: RawPdfTextItem[]; removed: number } {
  const repeatedSet = new Set(
    repeatedWatermarks.map((s) => s.trim().toLowerCase().replace(/\s+/g, " ")).filter(Boolean)
  );
  const kept: RawPdfTextItem[] = [];
  let removed = 0;

  for (const it of items) {
    const txt = it.raw_text.trim();
    if (!txt) continue;
    if (isDiagonalRotation(it.rotation_deg ?? 0) || (it.opacity ?? 1) < 0.55) {
      removed++;
      continue;
    }
    const norm = txt.toLowerCase().replace(/\s+/g, " ");
    const interior = it.top_pct > 10 && it.top_pct < 90;
    const isPageNum = /^\d+$/.test(norm) || /^page\s+\d+$/i.test(norm);
    if (!isPageNum && repeatedSet.has(norm) && (interior || KNOWN_WM_PHRASE_RE.test(norm))) {
      removed++;
      continue;
    }
    if (!isPageNum && KNOWN_WM_PHRASE_RE.test(norm) && (!interior || norm.includes("@ktbs") || norm.includes("not to be republished"))) {
      removed++;
      continue;
    }
    kept.push(it);
  }
  return { kept, removed };
}

function cacheSet(key: string, value: ProofreadPageResult) {
  if (pageResultCache.has(key)) {
    pageResultCache.delete(key);
  } else if (pageResultCache.size >= PAGE_CACHE_MAX) {
    const oldest = pageResultCache.keys().next().value;
    if (oldest) pageResultCache.delete(oldest);
  }
  pageResultCache.set(key, value);
}

/**
 * Returns the script-appropriate CSS font family stack for OpenType Indic/RTL shaping.
 */
export function scriptToFontFamily(script?: string): string {
  switch (script) {
    case "kannada":
      return "var(--font-kannada), var(--font-sans)";
    case "devanagari":
      return "var(--font-devanagari), var(--font-sans)";
    case "tamil":
      return "var(--font-tamil), var(--font-sans)";
    case "telugu":
      return "var(--font-telugu), var(--font-sans)";
    case "malayalam":
      return "var(--font-malayalam), var(--font-sans)";
    case "bengali":
      return "var(--font-bengali), var(--font-sans)";
    case "gujarati":
      return "var(--font-gujarati), var(--font-sans)";
    case "gurmukhi":
      return "var(--font-gurmukhi), var(--font-sans)";
    case "odia":
      return "var(--font-odia), var(--font-sans)";
    case "perso_arabic":
      return "var(--font-urdu), var(--font-sans)";
    default:
      return "var(--font-sans)";
  }
}

export function isIndicOrRtlScript(script?: string): boolean {
  return (
    !!script &&
    script !== "latin" &&
    script !== "digit" &&
    script !== "punctuation"
  );
}

/**
 * Extracts raw positioned text items from a `pdfjs-dist` TextContent response
 * in viewport percentage coordinates `[0, 100]`.
 */
export function extractRawPdfTextItems(
  tc: { items: Array<unknown>; styles?: Record<string, { fontFamily?: string }> },
  viewport: pdfjsLib.PageViewport
): RawPdfTextItem[] {
  const styles = tc.styles;
  const items: RawPdfTextItem[] = [];

  for (const raw of tc.items) {
    const item = raw as {
      str?: string;
      transform?: number[];
      width?: number;
      fontName?: string;
    };
    if (!item || typeof item.str !== "string" || !item.str) continue;
    if (!Array.isArray(item.transform) || item.transform.length < 6) continue;

    const tx = pdfjsLib.Util.transform(viewport.transform, item.transform);
    const fontHeight = Math.hypot(tx[2], tx[3]) || 12;
    const rotationDeg = (Math.atan2(tx[1], tx[0]) * 180) / Math.PI;
    const itemWidth = Math.max(1, (item.width ?? 0) * viewport.scale);
    const leftPct = Math.max(0, Math.min(100, (tx[4] / viewport.width) * 100));
    const widthPct = Math.max(0.1, Math.min(100, (itemWidth / viewport.width) * 100));
    const topPct = Math.max(
      0,
      Math.min(100, ((tx[5] - fontHeight * 0.85) / viewport.height) * 100)
    );
    const heightPct = Math.max(
      0.8,
      Math.min(100, ((fontHeight * 1.1) / viewport.height) * 100)
    );
    const fontName = typeof item.fontName === "string" ? item.fontName : "";
    const styleFamily = styles?.[fontName]?.fontFamily ?? "";

    items.push({
      raw_text: item.str,
      font_name: fontName,
      style_family: styleFamily,
      left_pct: leftPct,
      right_pct: Math.min(100, leftPct + widthPct),
      top_pct: topPct,
      height_pct: heightPct,
      font_size_px: fontHeight,
      item_width_px: itemWidth,
      rotation_deg: rotationDeg,
      opacity: 1.0,
    });
  }
  return items;
}

/**
 * Synchronous Stage 1+2 TypeScript fallback for instant first paint and non-Tauri browser dev mode.
 */
export function buildFallbackProofreadResult(
  items: RawPdfTextItem[],
  viewportWidth: number,
  zoom: number,
  langHint?: string | null,
  enableRepair = true,
  stripWatermarks = true,
  repeatedWatermarks: string[] = []
): ProofreadPageResult {
  const started = performance.now();
  const filtered = stripWatermarks
    ? filterFallbackWatermarks(items, repeatedWatermarks)
    : { kept: items, removed: 0 };
  const activeItems = filtered.kept;
  const sample = activeItems
    .slice(0, 80)
    .map((i) => i.raw_text)
    .join(" ");
  const fontHints = activeItems
    .slice(0, 40)
    .map((i) => `${i.font_name} ${i.style_family}`)
    .join(" ");
  const pageEnc = detectLegacyIndicEncoding(fontHints, sample, langHint ?? undefined);

  const sorted = [...activeItems]
    .filter((i) => i.raw_text.trim().length > 0)
    .sort((a, b) => a.top_pct - b.top_pct || a.left_pct - b.left_pct);

  const buckets: { top: number; height: number; items: RawPdfTextItem[] }[] = [];
  for (const it of sorted) {
    const last = buckets[buckets.length - 1];
    if (last && Math.abs(last.top - it.top_pct) <= Math.max(0.85, last.height * 0.68)) {
      last.items.push(it);
    } else {
      buckets.push({ top: it.top_pct, height: it.height_pct, items: [it] });
    }
  }

  const layout_spans: ProofreadSpan[] = [];
  const flow_paragraphs: ProofreadParagraph[] = [];

  for (const b of buckets) {
    b.items.sort((a, c) => a.left_pct - c.left_pct);
    const merged: RawPdfTextItem[] = [];
    for (const cur of b.items) {
      const prev = merged[merged.length - 1];
      const gap = prev ? cur.left_pct - prev.right_pct : 999;
      const emPct = prev ? (Math.max(prev.font_size_px, cur.font_size_px) / Math.max(100, viewportWidth)) * 100 : 1;
      if (prev && gap <= 0.35 * emPct) {
        prev.raw_text += cur.raw_text.trimStart();
        prev.right_pct = Math.max(prev.right_pct, cur.right_pct);
        prev.font_size_px = Math.max(prev.font_size_px, cur.font_size_px);
      } else {
        merged.push({ ...cur, raw_text: cur.raw_text.trim() });
      }
    }

    const lineWords: string[] = [];
    let maxFont = 12;
    let allBold = true;
    let anyItalic = false;

    for (const m of merged) {
      const baseDecoded = decodeLegacyIndicText(m.raw_text, pageEnc);
      const decoded = enableRepair
        ? repairHybridKannadaLeaks(repairDisjointedIndicAndLatinText(baseDecoded))
        : baseDecoded;
      if (!decoded.trim()) continue;
      const bold = /bold|black|heavy/i.test(`${m.font_name} ${m.style_family}`);
      const italic = /italic|oblique/i.test(`${m.font_name} ${m.style_family}`);
      const rtl = /[\u0600-\u06FF]/.test(decoded);
      layout_spans.push({
        text: decoded,
        left_pct: m.left_pct,
        right_pct: m.right_pct,
        top_pct: m.top_pct,
        height_pct: m.height_pct,
        font_size_px: m.font_size_px,
        bold,
        italic,
        script: rtl ? "perso_arabic" : /[\u0C80-\u0CFF]/.test(decoded) ? "kannada" : /[\u0900-\u097F]/.test(decoded) ? "devanagari" : "latin",
        rtl,
        was_repaired: decoded !== m.raw_text,
      });
      lineWords.push(decoded);
      maxFont = Math.max(maxFont, m.font_size_px / Math.max(0.25, zoom));
      if (!bold) allBold = false;
      if (italic) anyItalic = true;
    }

    if (lineWords.length > 0) {
      const joined = enableRepair
        ? repairDisjointedIndicAndLatinText(lineWords.join(" "))
        : lineWords.join(" ");
      const rtl = /[\u0600-\u06FF]/.test(joined);
      flow_paragraphs.push({
        text: joined,
        is_heading: maxFont >= 16 || (allBold && joined.length < 80),
        font_size_px: maxFont,
        bold: allBold,
        italic: anyItalic,
        script: rtl ? "perso_arabic" : "latin",
        rtl,
        repaired_word_count: 0,
      });
    }
  }

  return {
    layout_spans,
    flow_paragraphs,
    telemetry: {
      detected_script: langHint ?? "latin",
      detected_encoding: pageEnc ?? "unicode",
      adaptive_tau_pct: 0.42,
      raw_item_count: items.length,
      coalesced_span_count: layout_spans.length,
      viterbi_joins_applied: 0,
      akshara_repairs_applied: 0,
      glyph_repairs_applied: 0,
      unresolved_glyph_count: 0,
      watermarks_removed: filtered.removed,
      quality_score: 1,
      elapsed_ms: performance.now() - started,
    },
  };
}

/**
 * Shared React hook invoking the unified MIPA pipeline (fast TS fallback + Rust Viterbi proofreader)
 * with LRU caching across page turns, zoom changes, and Raw vs Proofread toggling.
 */
export function useProofreadPdfPage(args: {
  docKey: string;
  pageNumber: number;
  zoom: number;
  langHint?: string | null;
  enableViterbi: boolean;
  stripWatermarks?: boolean;
  repeatedWatermarks?: string[];
  items: RawPdfTextItem[];
  viewportWidth: number;
  viewportHeight: number;
  active: boolean;
}): { result: ProofreadPageResult | null; loading: boolean } {
  const {
    docKey,
    pageNumber,
    zoom,
    langHint,
    enableViterbi,
    stripWatermarks = true,
    repeatedWatermarks = [],
    items,
    viewportWidth,
    viewportHeight,
    active,
  } = args;

  const [result, setResult] = useState<ProofreadPageResult | null>(null);
  const [loading, setLoading] = useState(false);
  const repeatedKey = repeatedWatermarks.join("\0");
  const repeatedRef = useRef(repeatedWatermarks);
  repeatedRef.current = repeatedWatermarks;

  useEffect(() => {
    if (!active || items.length === 0) {
      if (items.length === 0) setResult(null);
      return;
    }

    const activeRepeated = repeatedRef.current;
    const cacheKey = `v3::${docKey}::p${pageNumber}::z${zoom.toFixed(2)}::v${enableViterbi ? 1 : 0}::w${stripWatermarks ? 1 : 0}::l${langHint ?? "auto"}::n${items.length}::r${activeRepeated.length}`;
    const cached = pageResultCache.get(cacheKey);
    if (cached) {
      setResult(cached);
      return;
    }

    let cancelled = false;
    const preview = buildFallbackProofreadResult(
      items,
      viewportWidth,
      zoom,
      langHint,
      enableViterbi,
      stripWatermarks,
      activeRepeated
    );
    setResult(preview);

    if (!shouldUseRemoteOrTauri()) {
      cacheSet(cacheKey, preview);
      return;
    }

    setLoading(true);
    tauriApi
      .proofreadIndicPageLayout({
        lang_hint: langHint ?? null,
        force_encoding: "auto",
        viewport_width_px: viewportWidth,
        viewport_height_px: viewportHeight,
        zoom,
        enable_viterbi: enableViterbi,
        strip_watermarks: stripWatermarks,
        repeated_watermarks: activeRepeated,
        items,
      })
      .then((rustRes) => {
        if (cancelled) return;
        cacheSet(cacheKey, rustRes);
        setResult(rustRes);
      })
      .catch(() => {
        // Keep synchronous TS preview on error
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
    };
  }, [docKey, pageNumber, zoom, langHint, enableViterbi, stripWatermarks, repeatedKey, items, viewportWidth, viewportHeight, active]);

  return { result, loading };
}
