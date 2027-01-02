import { describe, expect, it } from "vitest";
import {
  normalizePdfExprToLatex,
  renderPdfMathHtml,
  repairPdfMathGlyphs,
} from "@/components/pdf/pdfMathFormat";

describe("pdfMathFormat — KaTeX repair for Clean Reading & Text Layout", () => {
  it("repairs broken private-use PDF Symbol glyphs", () => {
    expect(repairPdfMathGlyphs("a \uF02B b \uF03D c \uF0B4 d")).toBe("a + b = c × d");
  });

  it("normalizes superscripts, subscripts, roots, and derivatives into LaTeX", () => {
    expect(normalizePdfExprToLatex("x² + y² = r²")).toBe("x^{2} + y^{2} = r^{2}");
    expect(normalizePdfExprToLatex("√(a+b)")).toBe("\\sqrt{a+b}");
    expect(normalizePdfExprToLatex("dy/dx")).toBe("\\frac{dy}{dx}");
  });

  it("renders KaTeX markup for equations and skips plain prose", () => {
    expect(renderPdfMathHtml("Read the following passage carefully.")).toBeNull();
    const html = renderPdfMathHtml("x² + 2x + 1 = 0");
    expect(html).toContain("katex");
    const explicit = renderPdfMathHtml("Energy is $E = mc^2$ in relativity.");
    expect(explicit).toContain("katex");
    expect(explicit).toContain("Energy is ");
  });

  it("escapes raw HTML before KaTeX rendering", () => {
    const html = renderPdfMathHtml("<script>alert(1)</script> $x^2$");
    expect(html).not.toContain("<script>");
    expect(html).toContain("&lt;script&gt;");
    expect(html).toContain("katex");
  });

  it("renders ASCII equations, chemistry formulas, derivatives, and Greek symbols with KaTeX", () => {
    expect(renderPdfMathHtml("F = m * a")).toContain("katex");
    expect(renderPdfMathHtml("H2SO4 + CO2")).toContain("katex");
    expect(renderPdfMathHtml("Find dy/dx for the curve")).toContain("katex");
    expect(renderPdfMathHtml("sin(θ) + cos(θ)")).toContain("katex");
  });

  it("preserves prose spacing around inline math written without $...$ delimiters", () => {
    const q = renderPdfMathHtml("What is the vertex of y = x^2 - 2x - 3?");
    expect(q).toContain("What is the vertex of ");
    expect(q).toContain("katex");
    expect(q).toContain("?");

    const hint = renderPdfMathHtml("Vertex is at x = -b/(2a) = 1, y = -4.");
    expect(hint).toContain("Vertex is at ");
    expect(hint).toContain(", ");
    expect(hint).toContain("katex");
    expect(hint).toContain(".");
  });
});
