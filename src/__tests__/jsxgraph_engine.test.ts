import { describe, expect, it } from "vitest";
import { compileMathExpr, evaluateMathExpr } from "@/components/jsxgraph/safeMathEval";
import {
  evaluateJsxGraphResponse,
  type JsxGraphSpec,
} from "@/components/jsxgraph/jsxgraphSpec";
import { NCERT_JSXGRAPH_PRESETS } from "@/components/jsxgraph/ncertPresets";

describe("safeMathEval (zero-eval CSP-safe evaluator)", () => {
  it("evaluates arithmetic, precedence, right-associative powers, and implicit multiplication", () => {
    expect(evaluateMathExpr("2 + 3 * 4")).toBe(14);
    expect(evaluateMathExpr("2^3^2")).toBe(512);
    expect(evaluateMathExpr("2x + 3(x + 1)", { x: 4 })).toBe(23);
    expect(evaluateMathExpr("-x^2 + 4", { x: 3 })).toBe(-5);
    expect(evaluateMathExpr("1e-3 * 1000")).toBeCloseTo(1, 6);
  });

  it("evaluates scientific functions and constants accurately", () => {
    expect(evaluateMathExpr("sin(pi / 2)")).toBeCloseTo(1, 8);
    expect(evaluateMathExpr("cos(0) + sin(0)")).toBeCloseTo(1, 8);
    expect(evaluateMathExpr("sqrt(9) + cbrt(8) + abs(-5)")).toBeCloseTo(10, 8);
    expect(evaluateMathExpr("a * sin(b * x) + c", { a: 2, b: 0.5, x: Math.PI, c: 1 })).toBeCloseTo(3, 6);
    expect(evaluateMathExpr("pow(2, 5) + max(1, 7, 3) + min(4, 2)")).toBe(41);
    expect(evaluateMathExpr("log10(100) + log2(8)")).toBeCloseTo(5, 8);
  });

  it("rejects XSS, prototype access, eval injection, and excessive lengths/depths", () => {
    const blocked = [
      "__proto__",
      "constructor",
      "prototype",
      "window.alert(1)",
      "document.cookie",
      "eval('1+1')",
      "Function('return 1')()",
      "globalThis",
      "fetch('https://evil.example')",
    ];
    for (const expr of blocked) {
      const res = compileMathExpr(expr);
      expect(res.ok, `expected "${expr}" to be rejected`).toBe(false);
    }
    expect(compileMathExpr("1+".repeat(300) + "1").ok).toBe(false);
    expect(compileMathExpr("(".repeat(30) + "1" + ")".repeat(30)).ok).toBe(false);
    expect(compileMathExpr("   ").ok).toBe(false);
  });

  it("handles division by zero cleanly without throwing", () => {
    expect(Number.isNaN(evaluateMathExpr("1 / 0"))).toBe(true);
  });
});

describe("evaluateJsxGraphResponse (STACK-style auto-grading)", () => {
  const sampleSpec: JsxGraphSpec = {
    version: 1,
    title: "Grading Test",
    subject: "math",
    mode: "2d",
    boundingBox: [-5, 5, 5, -5],
    elements: [
      { id: "sa", type: "slider", from: [-4, 4], to: [-1, 4], range: [0, 1, 5], name: "a" },
      { id: "A", type: "point", coords: [0, 0], name: "A" },
      { id: "B", type: "point", coords: [3, 0], name: "B" },
      { id: "C", type: "point", coords: [0, 4], name: "C" },
    ],
    grading_checks: [
      { id: "c1", label: "Point A at origin", kind: "point_near", elementId: "A", target: [0, 0], tolerance: 0.25 },
      { id: "c2", label: "Slider a = 2", kind: "slider_value", elementId: "sa", target: 2, tolerance: 0.1 },
      { id: "c3", label: "AB distance = 3", kind: "distance_between", fromId: "A", toId: "B", target: 3, tolerance: 0.2 },
      { id: "c4", label: "Right angle BAC", kind: "angle_deg", points: ["B", "A", "C"], targetDeg: 90, toleranceDeg: 2 },
      { id: "c5", label: "Point C on y = x + 4", kind: "point_on_function", elementId: "C", expr: "x + 4", tolerance: 0.2 },
    ],
  };

  it("scores 100% when all geometric and slider checks pass", () => {
    const res = evaluateJsxGraphResponse(sampleSpec, {
      sa: { value: 2.05 },
      A: { x: 0.05, y: 0 },
      B: { x: 3.02, y: 0 },
      C: { x: 0, y: 4.0 },
    });
    expect(res.passed).toBe(true);
    expect(res.scorePct).toBe(100);
    expect(res.results.every((r) => r.passed)).toBe(true);
  });

  it("computes partial scores accurately when some checks miss", () => {
    const res = evaluateJsxGraphResponse(sampleSpec, {
      sa: { value: 4.0 },
      A: { x: 0, y: 0 },
      B: { x: 3, y: 0 },
      C: { x: 0, y: 4 },
    });
    expect(res.passed).toBe(false);
    expect(res.scorePct).toBe(80);
  });
});

describe("NCERT_JSXGRAPH_PRESETS schema & expression validity", () => {
  it("contains at least 45 presets covering Classes 1–12 with valid CSP-safe math expressions", () => {
    expect(NCERT_JSXGRAPH_PRESETS.length).toBeGreaterThanOrEqual(45);
    expect(NCERT_JSXGRAPH_PRESETS.some((p) => p.tier === "class_1_5")).toBe(true);
    expect(NCERT_JSXGRAPH_PRESETS.some((p) => p.tier === "class_6_8")).toBe(true);
    expect(NCERT_JSXGRAPH_PRESETS.some((p) => p.tier === "class_9_10")).toBe(true);
    expect(NCERT_JSXGRAPH_PRESETS.some((p) => p.tier === "class_11_12_math")).toBe(true);
    expect(NCERT_JSXGRAPH_PRESETS.some((p) => p.tier === "physics_jee")).toBe(true);
    const ids = new Set<string>();
    for (const preset of NCERT_JSXGRAPH_PRESETS) {
      expect(ids.has(preset.id)).toBe(false);
      ids.add(preset.id);
      expect(preset.spec.version).toBe(1);
      expect(preset.spec.boundingBox.length).toBe(4);
      expect(preset.spec.elements.length).toBeGreaterThan(0);

      for (const el of preset.spec.elements) {
        if (el.type === "functiongraph") {
          expect(compileMathExpr(el.expr).ok, `${preset.id}:${el.id}`).toBe(true);
        } else if (el.type === "curve") {
          expect(compileMathExpr(el.xExpr).ok, `${preset.id}:${el.id}.xExpr`).toBe(true);
          expect(compileMathExpr(el.yExpr).ok, `${preset.id}:${el.id}.yExpr`).toBe(true);
          if (typeof el.tRange[0] === "string") {
            expect(compileMathExpr(el.tRange[0]).ok, `${preset.id}:${el.id}.tRange[0]`).toBe(true);
          }
          if (typeof el.tRange[1] === "string") {
            expect(compileMathExpr(el.tRange[1]).ok, `${preset.id}:${el.id}.tRange[1]`).toBe(true);
          }
        } else if (el.type === "point") {
          if (typeof el.coords[0] === "string") {
            expect(compileMathExpr(el.coords[0]).ok, `${preset.id}:${el.id}.x`).toBe(true);
          }
          if (typeof el.coords[1] === "string") {
            expect(compileMathExpr(el.coords[1]).ok, `${preset.id}:${el.id}.y`).toBe(true);
          }
        } else if (el.type === "text") {
          for (const match of el.text.matchAll(/\{\{([^}]+)\}\}/g)) {
            expect(compileMathExpr(match[1]).ok, `${preset.id}:${el.id} template ${match[1]}`).toBe(true);
          }
        } else if (el.type === "functiongraph3d") {
          expect(compileMathExpr(el.zExpr).ok, `${preset.id}:${el.id}.zExpr`).toBe(true);
        } else if (el.type === "slopefield" || el.type === "vectorfield") {
          expect(compileMathExpr(el.dyExpr).ok, `${preset.id}:${el.id}.dyExpr`).toBe(true);
          if (el.dxExpr) {
            expect(compileMathExpr(el.dxExpr).ok, `${preset.id}:${el.id}.dxExpr`).toBe(true);
          }
        }
      }
    }
  });
});
