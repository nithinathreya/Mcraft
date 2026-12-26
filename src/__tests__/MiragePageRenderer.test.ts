import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { normalizePdfExprToLatex, renderMirageBlockToHtml } from "@/components/pdf/pdfMathFormat";

const ROOT = path.resolve(__dirname, "../..");

describe("Mirage (Cactus Compute) → KaTeX → Clean Reading & Text Layout", () => {
  it("normalizes chemical formulas and physics units to KaTeX LaTeX", () => {
    expect(normalizePdfExprToLatex("H2SO4 + CO2")).toContain("\\text{H}_{2}\\text{SO}_{4}");
    expect(normalizePdfExprToLatex("a = 10^-3 m/s^2")).toContain("10^{-3}");
    expect(normalizePdfExprToLatex("a = 10^-3 m/s^2")).toContain("\\text{m/s}^{2}");
  });

  it("renders MirageLayoutBlock equations with KaTeX and escapes plain text", () => {
    const eqHtml = renderMirageBlockToHtml({
      block_type: "equation_display",
      katex_markdown: "$$\\frac{a+b}{c}$$",
      plain_clean_text: "(a+b)/c",
    });
    expect(eqHtml).toContain("katex-display");

    const proseHtml = renderMirageBlockToHtml({
      block_type: "prose",
      katex_markdown: "Read <carefully>",
      plain_clean_text: "Read <carefully>",
    });
    expect(proseHtml).toContain("&lt;carefully&gt;");
    expect(proseHtml).not.toContain("<carefully>");
  });

  it("obeys Unslop tokens and disables Cactus telemetry in Python bridge", () => {
    const bridge = fs.readFileSync(
      path.join(ROOT, "vendor/mirage-ocr/mcraft_mirage_bridge.py"),
      "utf8"
    );
    expect(bridge).toContain('CACTUS_TELEMETRY"] = "0"');

    const renderer = fs.readFileSync(
      path.join(ROOT, "src/components/pdf/MiragePageRenderer.tsx"),
      "utf8"
    );
    expect(renderer).not.toContain("Sparkles");
    expect(renderer).not.toContain("indigo-");
    expect(renderer).not.toContain("purple-");
    expect(renderer).toContain("Copy LaTeX");
    expect(renderer).toContain("data-mirage-block");
  });
});
