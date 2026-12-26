import { describe, expect, it } from "vitest";
import {
  computeMirageFontSizePx,
  resolveMirageLayoutBlocks,
  resolveProofreadLayoutRows,
} from "@/components/pdf/layoutGeometry";
import type { ProofreadSpan } from "@/lib/types";
import type { MirageLayoutBlock } from "@/components/pdf/mirageTypes";

function mkSpan(overrides: Partial<ProofreadSpan>): ProofreadSpan {
  return {
    text: "word",
    left_pct: 10,
    right_pct: 20,
    top_pct: 10,
    height_pct: 2,
    font_size_px: 12,
    bold: false,
    italic: false,
    script: "latin",
    rtl: false,
    was_repaired: false,
    ...overrides,
  };
}

function mkBlock(overrides: Partial<MirageLayoutBlock>): MirageLayoutBlock {
  return {
    id: "b1",
    reading_order: 1,
    column_index: 1,
    block_type: "prose",
    bbox: { x: 0.05, y: 0.1, width: 0.4, height: 0.05 },
    raw_text: "Sample",
    katex_markdown: "Sample",
    plain_clean_text: "Sample",
    script: "latin",
    ocr_engine: "mirage",
    confidence: 0.9,
    ...overrides,
  };
}

describe("layoutGeometry — non-overlapping & bounded Text Layout", () => {
  it("merges adjacent and slightly overlapping same-line words into one flowing segment", () => {
    const spans = [
      mkSpan({ text: "Newton's", left_pct: 5, right_pct: 18, top_pct: 10 }),
      mkSpan({ text: "second", left_pct: 17.5, right_pct: 27, top_pct: 10.2 }),
      mkSpan({ text: "law", left_pct: 28, right_pct: 33, top_pct: 10.1 }),
    ];
    const resolved = resolveProofreadLayoutRows(spans);
    expect(resolved).toHaveLength(1);
    expect(resolved[0].text).toBe("Newton's second law");
    expect(resolved[0].mergedCount).toBe(3);
    expect(resolved[0].left_pct + resolved[0].maxWidthPct).toBeLessThanOrEqual(100);
  });

  it("keeps two-column segments separate and prevents horizontal overlap & overflow", () => {
    const spans = [
      mkSpan({ text: "Q1. Left column text", left_pct: 4, right_pct: 44, top_pct: 15 }),
      mkSpan({ text: "Q2. Right column text", left_pct: 52, right_pct: 120, top_pct: 15.1 }),
    ];
    const resolved = resolveProofreadLayoutRows(spans);
    expect(resolved).toHaveLength(2);
    const [left, right] = resolved;
    expect(left.left_pct + left.maxWidthPct).toBeLessThanOrEqual(right.left_pct);
    expect(right.left_pct + right.maxWidthPct).toBeLessThanOrEqual(100);
  });

  it("clamps out-of-bounds spans inside the page frame and separates overlapping rows", () => {
    const spans = [
      mkSpan({ text: "Row 1", left_pct: -8, right_pct: 40, top_pct: 10, height_pct: 4 }),
      mkSpan({ text: "Row 2", left_pct: 2, right_pct: 45, top_pct: 11.5, height_pct: 3 }),
      mkSpan({ text: "Off-bottom", left_pct: 5, right_pct: 50, top_pct: 120, height_pct: 3 }),
    ];
    const resolved = resolveProofreadLayoutRows(spans);
    expect(resolved).toHaveLength(3);
    expect(resolved[0].left_pct).toBeGreaterThanOrEqual(0);
    expect(resolved[1].top_pct).toBeGreaterThanOrEqual(resolved[0].top_pct + resolved[0].height_pct);
    for (const seg of resolved) {
      expect(seg.left_pct).toBeGreaterThanOrEqual(0);
      expect(seg.top_pct).toBeGreaterThanOrEqual(0);
      expect(seg.left_pct + seg.maxWidthPct).toBeLessThanOrEqual(100);
      expect(seg.top_pct).toBeLessThanOrEqual(98.5);
    }
  });

  it("resolves overlapping Mirage blocks inside [0, 1] and protects 2-column gutter", () => {
    const blocks = [
      mkBlock({
        id: "l1",
        reading_order: 1,
        column_index: 1,
        bbox: { x: 0.05, y: 0.1, width: 0.52, height: 0.08 },
      }),
      mkBlock({
        id: "l2",
        reading_order: 2,
        column_index: 1,
        bbox: { x: 0.05, y: 0.14, width: 0.42, height: 0.08 },
      }),
      mkBlock({
        id: "r1",
        reading_order: 3,
        column_index: 2,
        bbox: { x: 0.54, y: 0.95, width: 0.6, height: 0.12 },
      }),
    ];
    const resolved = resolveMirageLayoutBlocks(blocks);
    const l1 = resolved.find((b) => b.id === "l1")!;
    const l2 = resolved.find((b) => b.id === "l2")!;
    const r1 = resolved.find((b) => b.id === "r1")!;

    expect(l1.bbox.x + l1.bbox.width).toBeLessThanOrEqual(0.495);
    expect(l2.bbox.y).toBeGreaterThanOrEqual(l1.bbox.y + l1.bbox.height);
    expect(r1.bbox.x + r1.bbox.width).toBeLessThanOrEqual(1);
    expect(r1.bbox.y + r1.bbox.height).toBeLessThanOrEqual(1);
  });

  it("scales Mirage layout font sizes proportionally and within safe bounds", () => {
    expect(computeMirageFontSizePx(0.002, 1000, 1)).toBe(9);
    expect(computeMirageFontSizePx(0.025, 1000, 1)).toBe(16);
    expect(computeMirageFontSizePx(0.02, 1000, 1.5)).toBe(19);
    // 200-DPI raster height (2200px) should be clamped to CSS height (~980px), not blown up
    expect(computeMirageFontSizePx(0.02, 2200, 1)).toBe(12);
  });
});
