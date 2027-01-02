import { compileMathExpr } from "./safeMathEval";

export type JsxGraphMode = "2d" | "3d";

export type JsxGraphElementSpec =
  | {
      id: string;
      type: "slider";
      from: [number, number];
      to: [number, number];
      range: [number, number, number]; // [min, initial, max]
      name: string;
      snapWidth?: number;
      precision?: number;
      color?: string;
    }
  | {
      id: string;
      type: "point";
      coords: [number | string, number | string];
      name?: string;
      fixed?: boolean;
      snapToGrid?: boolean;
      color?: string;
      size?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "glider";
      coords: [number, number];
      on: string;
      name?: string;
      color?: string;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "segment" | "line" | "ray" | "arrow";
      from: string;
      to: string;
      name?: string;
      color?: string;
      dash?: number;
      strokeWidth?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "circle";
      center: string;
      radius: number | string;
      color?: string;
      fillColor?: string;
      fillOpacity?: number;
      dash?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "polygon";
      vertices: string[];
      fillColor?: string;
      fillOpacity?: number;
      strokeColor?: string;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "angle";
      points: [string, string, string];
      name?: string;
      radius?: number;
      color?: string;
      showValue?: boolean;
      angleMode?: "inner" | "reflex" | "ccw";
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "midpoint" | "perpendicular" | "parallel" | "bisector" | "tangent";
      parents: string[];
      name?: string;
      color?: string;
      dash?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "functiongraph";
      expr: string;
      domain?: [number | string, number | string];
      name?: string;
      color?: string;
      strokeWidth?: number;
      dash?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "curve";
      xExpr: string;
      yExpr: string;
      tRange: [number | string, number | string];
      name?: string;
      color?: string;
      strokeWidth?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "integral" | "riemannsum";
      curveId: string;
      from: number | string;
      to: number | string;
      bins?: number | string;
      riemannType?: "left" | "right" | "middle" | "upper" | "lower" | "trapezoidal";
      color?: string;
      fillOpacity?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "slopefield" | "vectorfield";
      dxExpr?: string;
      dyExpr: string;
      xBounds?: [number, number, number];
      yBounds?: [number, number, number];
      color?: string;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "tapemeasure";
      from: [number, number];
      to: [number, number];
      name?: string;
      precision?: number;
    }
  | {
      id: string;
      type: "text";
      coords: [number | string, number | string];
      text: string;
      useKatex?: boolean;
      fontSize?: number;
      color?: string;
      fixed?: boolean;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "point3d";
      coords: [number | string, number | string, number | string];
      name?: string;
      color?: string;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "line3d" | "plane3d";
      point: [number | string, number | string, number | string];
      dir1: [number | string, number | string, number | string];
      dir2?: [number | string, number | string, number | string];
      color?: string;
      fillOpacity?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "sphere3d";
      center: [number | string, number | string, number | string];
      radius: number | string;
      color?: string;
      fillOpacity?: number;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "functiongraph3d";
      zExpr: string;
      xRange: [number, number];
      yRange: [number, number];
      stepsU?: number;
      stepsV?: number;
      color?: string;
      answer_only?: boolean;
    }
  | {
      id: string;
      type: "curve3d";
      xExpr: string;
      yExpr: string;
      zExpr: string;
      tRange: [number, number];
      color?: string;
      strokeWidth?: number;
      answer_only?: boolean;
    };

export type JsxGraphGradingCheck =
  | {
      id: string;
      label: string;
      kind: "point_near";
      elementId: string;
      target: [number, number];
      tolerance: number;
    }
  | {
      id: string;
      label: string;
      kind: "slider_value";
      elementId: string;
      target: number;
      tolerance: number;
    }
  | {
      id: string;
      label: string;
      kind: "distance_between";
      fromId: string;
      toId: string;
      target: number;
      tolerance: number;
    }
  | {
      id: string;
      label: string;
      kind: "angle_deg";
      points: [string, string, string];
      targetDeg: number;
      toleranceDeg: number;
    }
  | {
      id: string;
      label: string;
      kind: "point_on_function";
      elementId: string;
      expr: string;
      tolerance: number;
    };

export interface JsxGraphSpec {
  version: 1;
  title: string;
  subject: "math" | "physics" | "statistics" | "chemistry";
  grade_range?: string;
  ncert_chapter_hint?: string;
  mode: JsxGraphMode;
  boundingBox: [number, number, number, number]; // [xMin, yMax, xMax, yMin]
  axis?: boolean;
  grid?: boolean;
  keepAspectRatio?: boolean;
  showNavigation?: boolean;
  view3dBounds?: {
    xRange: [number, number];
    yRange: [number, number];
    zRange: [number, number];
    az?: number;
    el?: number;
  };
  elements: JsxGraphElementSpec[];
  grading_checks?: JsxGraphGradingCheck[];
}

export interface JsxGraphStateSnapshotEntry {
  x?: number;
  y?: number;
  z?: number;
  value?: number;
}

export type JsxGraphStateSnapshot = Record<string, JsxGraphStateSnapshotEntry>;

export interface JsxGraphGradingResultItem {
  id: string;
  label: string;
  passed: boolean;
  actual: string;
}

export interface JsxGraphGradingResult {
  passed: boolean;
  scorePct: number;
  results: JsxGraphGradingResultItem[];
}

export function evaluateJsxGraphResponse(
  spec: JsxGraphSpec,
  snapshot: JsxGraphStateSnapshot
): JsxGraphGradingResult {
  const checks = spec.grading_checks ?? [];
  if (checks.length === 0) {
    return { passed: true, scorePct: 100, results: [] };
  }

  const sliderVars: Record<string, number> = {};
  for (const el of spec.elements) {
    if (el.type === "slider") {
      const snap = snapshot[el.id];
      sliderVars[el.name] = typeof snap?.value === "number" ? snap.value : el.range[1];
    }
  }

  const results: JsxGraphGradingResultItem[] = checks.map((check) => {
    switch (check.kind) {
      case "point_near": {
        const pt = snapshot[check.elementId];
        if (typeof pt?.x !== "number" || typeof pt?.y !== "number") {
          return { id: check.id, label: check.label, passed: false, actual: "missing point" };
        }
        const dist = Math.hypot(pt.x - check.target[0], pt.y - check.target[1]);
        return {
          id: check.id,
          label: check.label,
          passed: dist <= check.tolerance,
          actual: `(${pt.x.toFixed(2)}, ${pt.y.toFixed(2)}) [Δ=${dist.toFixed(2)}]`,
        };
      }
      case "slider_value": {
        const s = snapshot[check.elementId];
        if (typeof s?.value !== "number") {
          return { id: check.id, label: check.label, passed: false, actual: "missing slider" };
        }
        const diff = Math.abs(s.value - check.target);
        return {
          id: check.id,
          label: check.label,
          passed: diff <= check.tolerance,
          actual: `${s.value.toFixed(2)} (target ${check.target})`,
        };
      }
      case "distance_between": {
        const a = snapshot[check.fromId];
        const b = snapshot[check.toId];
        if (
          typeof a?.x !== "number" ||
          typeof a?.y !== "number" ||
          typeof b?.x !== "number" ||
          typeof b?.y !== "number"
        ) {
          return { id: check.id, label: check.label, passed: false, actual: "missing endpoint" };
        }
        const dist = Math.hypot(b.x - a.x, b.y - a.y);
        return {
          id: check.id,
          label: check.label,
          passed: Math.abs(dist - check.target) <= check.tolerance,
          actual: `${dist.toFixed(2)} (target ${check.target})`,
        };
      }
      case "angle_deg": {
        const [p1Id, vId, p2Id] = check.points;
        const p1 = snapshot[p1Id];
        const v = snapshot[vId];
        const p2 = snapshot[p2Id];
        if (
          typeof p1?.x !== "number" ||
          typeof p1?.y !== "number" ||
          typeof v?.x !== "number" ||
          typeof v?.y !== "number" ||
          typeof p2?.x !== "number" ||
          typeof p2?.y !== "number"
        ) {
          return { id: check.id, label: check.label, passed: false, actual: "missing vertex" };
        }
        const ax = p1.x - v.x;
        const ay = p1.y - v.y;
        const bx = p2.x - v.x;
        const by = p2.y - v.y;
        const denom = Math.hypot(ax, ay) * Math.hypot(bx, by);
        if (denom < 1e-9) {
          return { id: check.id, label: check.label, passed: false, actual: "degenerate angle" };
        }
        const cosTheta = Math.max(-1, Math.min(1, (ax * bx + ay * by) / denom));
        const deg = (Math.acos(cosTheta) * 180) / Math.PI;
        return {
          id: check.id,
          label: check.label,
          passed: Math.abs(deg - check.targetDeg) <= check.toleranceDeg,
          actual: `${deg.toFixed(1)}° (target ${check.targetDeg}°)`,
        };
      }
      case "point_on_function": {
        const pt = snapshot[check.elementId];
        if (typeof pt?.x !== "number" || typeof pt?.y !== "number") {
          return { id: check.id, label: check.label, passed: false, actual: "missing point" };
        }
        const compiled = compileMathExpr(check.expr);
        if (!compiled.ok) {
          return { id: check.id, label: check.label, passed: false, actual: compiled.error };
        }
        const expectedY = compiled.fn({ ...sliderVars, x: pt.x });
        if (!Number.isFinite(expectedY)) {
          return { id: check.id, label: check.label, passed: false, actual: "undefined at x" };
        }
        const diff = Math.abs(pt.y - expectedY);
        return {
          id: check.id,
          label: check.label,
          passed: diff <= check.tolerance,
          actual: `y=${pt.y.toFixed(2)}, f(${pt.x.toFixed(2)})=${expectedY.toFixed(2)}`,
        };
      }
    }
  });

  const passedCount = results.filter((r) => r.passed).length;
  return {
    passed: passedCount === results.length,
    scorePct: Math.round((passedCount / results.length) * 100),
    results,
  };
}
