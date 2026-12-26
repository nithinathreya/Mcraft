import type { ProofreadSpan } from "@/lib/types";
import type { MirageLayoutBlock } from "./mirageTypes";

export interface ResolvedLayoutSpan extends ProofreadSpan {
  /** Maximum width as % of page width so this segment never overlaps its right neighbor or overflows the page. */
  maxWidthPct: number;
  /** True when one or more original PDF spans on the same row were merged into this flowing line segment. */
  mergedCount: number;
}

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/**
 * Merges adjacent PDF spans on the same visual row into flowing line segments
 * (preserving real column/table gaps) and caps every segment's `maxWidthPct` so
 * words never overlap neighbors or overflow the viewport in Text Layout mode.
 */
export function resolveProofreadLayoutRows(
  spans: ProofreadSpan[],
  options: { rowTolerancePct?: number; columnGapPct?: number } = {}
): ResolvedLayoutSpan[] {
  const rowTol = options.rowTolerancePct ?? 0.75;
  const colGap = options.columnGapPct ?? 3.2;
  if (!spans || spans.length === 0) return [];

  // 1. Normalize & clamp every span safely inside the page frame [0, 100].
  const clean: ProofreadSpan[] = spans
    .filter((s) => s.text && s.text.length > 0)
    .map((s) => {
      const left = clamp(Number.isFinite(s.left_pct) ? s.left_pct : 0, 0, 98.5);
      const top = clamp(Number.isFinite(s.top_pct) ? s.top_pct : 0, 0, 98.5);
      const height = clamp(Number.isFinite(s.height_pct) ? s.height_pct : 1.8, 0.8, 100 - top);
      const rawRight = Number.isFinite(s.right_pct) && s.right_pct > left ? s.right_pct : left + 1.5;
      const right = clamp(rawRight, left + 0.5, 100);
      return {
        ...s,
        left_pct: left,
        top_pct: top,
        height_pct: height,
        right_pct: right,
      };
    });

  if (clean.length === 0) return [];

  // 2. Sort top-to-bottom, then left-to-right.
  clean.sort((a, b) => a.top_pct - b.top_pct || a.left_pct - b.left_pct);

  // 3. Bucket into horizontal baseline rows.
  const rows: ProofreadSpan[][] = [];
  for (const sp of clean) {
    const lastRow = rows[rows.length - 1];
    if (lastRow) {
      const rowMid = lastRow[0].top_pct;
      if (Math.abs(sp.top_pct - rowMid) <= rowTol) {
        lastRow.push(sp);
        continue;
      }
    }
    rows.push([sp]);
  }

  // 4. Within each row, merge adjacent/slightly-overlapping spans into flowing segments.
  const resolved: ResolvedLayoutSpan[] = [];
  let prevRowBottomPct = 0;

  for (const row of rows) {
    row.sort((a, b) => a.left_pct - b.left_pct);
    const segments: ResolvedLayoutSpan[] = [];

    for (const sp of row) {
      const prev = segments[segments.length - 1];
      if (prev) {
        const gap = sp.left_pct - prev.right_pct;
        const sameStyleBucket = prev.bold === sp.bold && prev.rtl === sp.rtl;
        if (gap <= colGap && (gap <= 0.8 || sameStyleBucket)) {
          const prevEndsWord = /[A-Za-z0-9]$/.test(prev.text);
          const nextStartsWord = /^[A-Za-z0-9]/.test(sp.text);
          const needsSpace =
            (gap > 0.12 || (gap <= 0.12 && prevEndsWord && nextStartsWord)) &&
            !prev.text.endsWith(" ") &&
            !sp.text.startsWith(" ");
          prev.text = `${prev.text}${needsSpace ? " " : ""}${sp.text}`;
          prev.right_pct = Math.max(prev.right_pct, sp.right_pct);
          prev.height_pct = Math.max(prev.height_pct, sp.height_pct);
          prev.font_size_px = Math.max(prev.font_size_px, sp.font_size_px);
          prev.top_pct = Math.min(prev.top_pct, sp.top_pct);
          prev.was_repaired = prev.was_repaired || sp.was_repaired;
          prev.mergedCount += 1;
          continue;
        }
      }
      segments.push({
        ...sp,
        maxWidthPct: Math.max(1, 100 - sp.left_pct),
        mergedCount: 1,
      });
    }

    // Prevent row-to-row vertical overlap by gently nudging if the previous row collided.
    const minRowTop = Math.min(...segments.map((s) => s.top_pct));
    const nudgeY = prevRowBottomPct > minRowTop + 0.05 ? prevRowBottomPct - minRowTop + 0.12 : 0;

    let maxRowBottom = prevRowBottomPct;
    for (let i = 0; i < segments.length; i++) {
      const seg = segments[i];
      if (nudgeY > 0) {
        seg.top_pct = clamp(seg.top_pct + nudgeY, 0, 98.5);
      }
      const next = segments[i + 1];
      const availableToRight = next
        ? Math.max(1.5, next.left_pct - seg.left_pct - 0.5)
        : Math.max(1.5, 100 - seg.left_pct);
      seg.maxWidthPct = clamp(availableToRight, 1, 100 - seg.left_pct);
      maxRowBottom = Math.max(maxRowBottom, seg.top_pct + seg.height_pct);
      resolved.push(seg);
    }
    prevRowBottomPct = Math.min(maxRowBottom, 98.5);
  }

  return resolved;
}

/**
 * Clamps Mirage block bounding boxes strictly inside [0, 1] x [0, 1] and resolves
 * vertical overlaps within the same column so blocks never collide or overflow the page.
 */
export function resolveMirageLayoutBlocks(blocks: MirageLayoutBlock[]): MirageLayoutBlock[] {
  if (!blocks || blocks.length === 0) return [];
  const cloned = blocks.map((b) => {
    const x = clamp(Number.isFinite(b.bbox.x) ? b.bbox.x : 0, 0, 0.98);
    const y = clamp(Number.isFinite(b.bbox.y) ? b.bbox.y : 0, 0, 0.98);
    const width = clamp(Number.isFinite(b.bbox.width) ? b.bbox.width : 0.1, 0.01, 1 - x);
    const height = clamp(Number.isFinite(b.bbox.height) ? b.bbox.height : 0.03, 0.015, 1 - y);
    return {
      ...b,
      bbox: { x, y, width, height },
    };
  });

  // Sort by column then top y so collision resolution flows top-to-bottom per column.
  cloned.sort(
    (a, b) =>
      a.column_index - b.column_index ||
      a.bbox.y - b.bbox.y ||
      a.reading_order - b.reading_order
  );

  const lastBottomByCol = new Map<number, number>();
  const minGap = 0.004;

  for (const blk of cloned) {
    if (blk.suppressed) continue;
    const prevBottom = lastBottomByCol.get(blk.column_index) ?? 0;
    if (blk.bbox.y < prevBottom + minGap) {
      const nextY = clamp(prevBottom + minGap, 0, 0.98);
      blk.bbox.y = nextY;
      blk.bbox.height = clamp(blk.bbox.height, 0.015, 1 - nextY);
    }
    // Prevent horizontal overflow across column boundaries in 2-column layouts.
    if (blk.column_index === 1 && blk.bbox.x + blk.bbox.width > 0.495) {
      blk.bbox.width = Math.max(0.05, 0.495 - blk.bbox.x);
    }
    lastBottomByCol.set(blk.column_index, blk.bbox.y + blk.bbox.height);
  }

  return cloned.sort((a, b) => a.reading_order - b.reading_order);
}

/**
 * Computes a balanced font size in px so text inside a Mirage layout box fits without overflowing.
 * `pageHeightPx` should be the CSS container height (not a 200-DPI raster height); if a large
 * raster height (> 1400) is passed, it is clamped to a standard A4 CSS height (980px).
 */
export function computeMirageFontSizePx(
  bboxHeightNorm: number,
  pageHeightPx: number,
  zoom = 1
): number {
  const cssHeight = pageHeightPx > 1400 ? 980 : Math.max(400, pageHeightPx);
  const boxPx = Math.max(10, bboxHeightNorm * cssHeight);
  const scaled = Math.round(boxPx * 0.62 * zoom);
  return clamp(scaled, 9, Math.round(16 * zoom));
}
