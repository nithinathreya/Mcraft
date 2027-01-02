import React, {
  forwardRef,
  useCallback,
  useEffect,
  useId,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";
import katex from "katex";
import {
  CheckCircle2,
  Download,
  Image as ImageIcon,
  Maximize2,
  Minimize2,
  RotateCcw,
  XCircle,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { compileMathExpr } from "./safeMathEval";
import {
  evaluateJsxGraphResponse,
  type JsxGraphElementSpec,
  type JsxGraphGradingResult,
  type JsxGraphSpec,
  type JsxGraphStateSnapshot,
} from "./jsxgraphSpec";

export type JsxGraphDisplayMode =
  | "interactive"
  | "question"
  | "solution"
  | "print"
  | "assessment";

export type JsxGraphDrawTool = "select" | "point" | "trace" | "angle" | "circle";

export interface JsxGraphCanvasClickInfo {
  x: number;
  y: number;
  nearestPointId?: string;
}

export interface JsxGraphBoardHandle {
  exportSvg: () => string;
  exportQuestionAndSolutionSvgs: () => { questionSvg: string; solutionSvg: string };
  exportPngDataUrl: (scale?: number) => Promise<string>;
  resetBoard: () => void;
  getStateSnapshot: () => JsxGraphStateSnapshot;
}

interface JsxGraphBoardProps {
  spec: JsxGraphSpec;
  displayMode?: JsxGraphDisplayMode;
  interactive?: boolean;
  showToolbar?: boolean;
  stopPropagation?: boolean;
  className?: string;
  height?: number | string;
  drawTool?: JsxGraphDrawTool;
  angleDraftIds?: string[];
  traceDraftIds?: string[];
  circleCenterId?: string | null;
  snapStep?: number;
  onCanvasClick?: (info: JsxGraphCanvasClickInfo) => void;
  onStateChange?: (snapshot: JsxGraphStateSnapshot) => void;
  onGradeResult?: (result: JsxGraphGradingResult) => void;
}

interface JxgBoardLike {
  renderer?: { svgRoot?: SVGSVGElement | null };
  origin?: { scrCoords?: [number, number, number] };
  unitX?: number;
  unitY?: number;
  stopResizeObserver?: () => void;
  resizeContainer: (w: number, h: number) => void;
  create: (type: string, parents: unknown[], attrs?: Record<string, unknown>) => JxgElementLike;
  zoomIn: () => void;
  zoomOut: () => void;
  update: () => void;
  on: (event: string, cb: () => void) => void;
}

interface JxgElementLike {
  elType?: string;
  coords?: { scrCoords?: [number, number, number] };
  rendNode?: Element | null;
  label?: { rendNode?: Element | null } | null;
  borders?: Array<{ rendNode?: Element | null }>;
  element2D?: JxgElementLike | null;
  center?: JxgElementLike | null;
  mesh?: JxgElementLike | null;
  Value?: () => number;
  X?: () => number;
  Y?: () => number;
  Z?: () => number;
  create?: (type: string, parents: unknown[], attrs?: Record<string, unknown>) => JxgElementLike;
}

interface JxgModuleLike {
  JSXGraph: {
    initBoard: (id: string, attrs: Record<string, unknown>) => JxgBoardLike;
    freeBoard: (board: JxgBoardLike) => void;
  };
  Options?: {
    text?: {
      useKatex?: boolean;
    };
  };
}

function makeScalarFn(
  val: number | string | undefined,
  getVars: () => Record<string, number>,
  fallback = 0
): () => number {
  if (typeof val === "number") return () => val;
  if (typeof val !== "string" || !val.trim()) return () => fallback;
  const compiled = compileMathExpr(val);
  if (!compiled.ok) return () => fallback;
  return () => {
    const out = compiled.fn(getVars());
    return Number.isFinite(out) ? out : fallback;
  };
}

function renderMixedKatexHtml(raw: string): string {
  const escaped = (s: string) =>
    s
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  // Replace \(...\) and $$...$$ with crisp HTML-only KaTeX (prevents doubled MathML text in SVG/DOM)
  let out = raw.replace(/\\\(([\s\S]+?)\\\)/g, (_, expr: string) => {
    try {
      return katex.renderToString(expr.trim(), {
        displayMode: false,
        throwOnError: false,
        strict: false,
        trust: false,
        output: "html",
      });
    } catch {
      return escaped(expr);
    }
  });
  out = out.replace(/\$\$([\s\S]+?)\$\$/g, (_, expr: string) => {
    try {
      return katex.renderToString(expr.trim(), {
        displayMode: true,
        throwOnError: false,
        strict: false,
        trust: false,
        output: "html",
      });
    } catch {
      return escaped(expr);
    }
  });
  return out;
}

function collectElementDomNodes(el: JxgElementLike | undefined, seen = new WeakSet<object>()): Element[] {
  if (!el || typeof el !== "object" || seen.has(el)) return [];
  seen.add(el);
  const out: Element[] = [];
  if (el.rendNode) out.push(el.rendNode);
  if (el.label?.rendNode) out.push(el.label.rendNode);
  if (Array.isArray(el.borders)) {
    for (const b of el.borders) {
      if (b.rendNode) out.push(b.rendNode);
    }
  }
  // 3D elements (`sphere3d`, `point3d`, `line3d`, `plane3d`, `curve3d`, `functiongraph3d`)
  // delegate their SVG nodes to `element2D` (and `center` / `mesh` sub-elements).
  if (el.element2D) out.push(...collectElementDomNodes(el.element2D, seen));
  if (el.center) out.push(...collectElementDomNodes(el.center, seen));
  if (el.mesh) out.push(...collectElementDomNodes(el.mesh, seen));
  return out;
}

function tagAnswerOnlyNode(el: JxgElementLike | undefined) {
  try {
    for (const node of collectElementDomNodes(el)) {
      node.setAttribute("data-mcraft-answer", "1");
    }
  } catch {
    // non-fatal
  }
}

function hideAnswerOnlyNode(el: JxgElementLike | undefined) {
  for (const node of collectElementDomNodes(el)) {
    const htmlNode = node as HTMLElement | SVGElement;
    if ("style" in htmlNode) {
      htmlNode.style.display = "none";
    }
  }
}

function serializeBoardVariantSvg(
  svgRoot: SVGSVGElement | null | undefined,
  width: number,
  height: number,
  variant: "current" | "question" | "solution" | "print"
): string {
  if (!svgRoot) {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${Math.max(100, width)} ${Math.max(100, height)}"></svg>`;
  }
  const clone = svgRoot.cloneNode(true) as SVGSVGElement;
  clone.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  const w = Math.max(1, Math.round(width || Number(clone.getAttribute("width")) || 600));
  const h = Math.max(1, Math.round(height || Number(clone.getAttribute("height")) || 400));
  if (!clone.getAttribute("viewBox")) {
    clone.setAttribute("viewBox", `0 0 ${w} ${h}`);
  }
  clone.setAttribute("width", String(w));
  clone.setAttribute("height", String(h));
  clone.querySelectorAll(".JXGtext").forEach((el) => {
    el.removeAttribute("tabindex");
  });

  if (variant === "question") {
    clone.querySelectorAll('[data-mcraft-answer="1"]').forEach((node) => {
      node.remove();
    });
  } else if (variant === "solution") {
    clone.querySelectorAll('[data-mcraft-answer="1"]').forEach((node) => {
      const style = node.getAttribute("style") ?? "";
      if (style.includes("display: none") || style.includes("display:none")) {
        node.setAttribute(
          "style",
          style.replace(/display\s*:\s*none\s*;?/gi, "")
        );
      }
      if (node.getAttribute("visibility") === "hidden") {
        node.setAttribute("visibility", "visible");
      }
      if (node.tagName.toLowerCase() !== "text" && node.tagName.toLowerCase() !== "foreignobject") {
        node.setAttribute("stroke", "#059669");
      } else {
        node.setAttribute("fill", "#059669");
      }
    });
  }

  const xml = new XMLSerializer().serializeToString(clone);
  return variant === "print" ? convertSvgToMonochromePrint(xml) : xml;
}

function serializeCleanBoardSvg(svgRoot: SVGSVGElement | null | undefined, width: number, height: number): string {
  return serializeBoardVariantSvg(svgRoot, width, height, "current");
}

function convertSvgToMonochromePrint(svg: string): string {
  return svg
    .replace(/(stroke\s*[:=]\s*["']?)#([0-9a-f]{3}|[0-9a-f]{6})/gi, (_, p: string, hex: string) => {
      const h = hex.toLowerCase();
      return h === "fff" || h === "ffffff" ? `${p}#ffffff` : `${p}#111827`;
    })
    .replace(/(fill\s*[:=]\s*["']?)#([0-9a-f]{3}|[0-9a-f]{6})/gi, (_, p: string, hex: string) => {
      const h = hex.toLowerCase();
      if (h === "fff" || h === "ffffff" || h === "none") return `${p}#${h}`;
      if (h === "000" || h === "000000" || h === "111827" || h === "0f172a") return `${p}#111827`;
      return `${p}#f1f5f9`;
    });
}

export const JsxGraphBoard = forwardRef<JsxGraphBoardHandle, JsxGraphBoardProps>(
  (
    {
      spec,
      displayMode = "interactive",
      interactive = true,
      showToolbar = false,
      stopPropagation = true,
      className = "",
      height = 380,
      drawTool = "select",
      angleDraftIds = [],
      traceDraftIds = [],
      circleCenterId = null,
      snapStep = 0.5,
      onCanvasClick,
      onStateChange,
      onGradeResult,
    },
    ref
  ) => {
    const reactId = useId();
    const containerId = useMemo(
      () => `mcraft-jxg-${reactId.replace(/[^a-zA-Z0-9_-]/g, "")}`,
      [reactId]
    );
    const wrapperRef = useRef<HTMLDivElement | null>(null);
    const boxRef = useRef<HTMLDivElement | null>(null);
    const boardRef = useRef<JxgBoardLike | null>(null);
    const jxgModRef = useRef<JxgModuleLike | null>(null);
    const elementsMapRef = useRef<Record<string, JxgElementLike>>({});
    const slidersMapRef = useRef<Record<string, { name: string; el: JxgElementLike }>>({});
    const [resetTick, setResetTick] = useState(0);
    const [loading, setLoading] = useState(true);
    const [errorMsg, setErrorMsg] = useState<string | null>(null);
    const [isFullscreen, setIsFullscreen] = useState(false);
    const [gradeResult, setGradeResult] = useState<JsxGraphGradingResult | null>(null);
    const [hoverState, setHoverState] = useState<{
      sx: number;
      sy: number;
      ux: number;
      uy: number;
      nearestPointId?: string;
      nearestScr?: [number, number];
    } | null>(null);

    const specKey = useMemo(() => JSON.stringify(spec), [spec]);

    useEffect(() => {
      if (drawTool === "select") setHoverState(null);
    }, [drawTool]);

    const pointIdSet = useMemo(
      () => new Set(spec.elements.filter((e) => e.type === "point").map((e) => e.id)),
      [spec.elements]
    );

    const screenToUser = useCallback((sx: number, sy: number): [number, number] | null => {
      const board = boardRef.current;
      const ox = board?.origin?.scrCoords?.[1];
      const oy = board?.origin?.scrCoords?.[2];
      const uxScale = board?.unitX;
      const uyScale = board?.unitY;
      if (
        typeof ox !== "number" ||
        typeof oy !== "number" ||
        typeof uxScale !== "number" ||
        typeof uyScale !== "number" ||
        Math.abs(uxScale) < 1e-6 ||
        Math.abs(uyScale) < 1e-6
      ) {
        return null;
      }
      return [(sx - ox) / uxScale, (oy - sy) / uyScale];
    }, []);

    const getPointScreen = useCallback((pointId: string): [number, number] | null => {
      const el = elementsMapRef.current[pointId];
      const sc = el?.coords?.scrCoords;
      if (sc && Number.isFinite(sc[1]) && Number.isFinite(sc[2])) {
        return [sc[1], sc[2]];
      }
      return null;
    }, []);

    const snapCoord = useCallback(
      (v: number) => {
        const step = snapStep > 0 ? snapStep : 0.1;
        return Math.round(Math.round(v / step) * step * 100) / 100;
      },
      [snapStep]
    );

    const findNearestPoint = useCallback(
      (sx: number, sy: number): { id: string; scr: [number, number]; usr: [number, number] } | null => {
        let best: { id: string; scr: [number, number]; usr: [number, number]; d: number } | null = null;
        for (const id of pointIdSet) {
          const el = elementsMapRef.current[id];
          if (!el) continue;
          const scr = getPointScreen(id);
          const x = el.X?.();
          const y = el.Y?.();
          if (!scr || typeof x !== "number" || typeof y !== "number") continue;
          const d = Math.hypot(scr[0] - sx, scr[1] - sy);
          if (d <= 22 && (!best || d < best.d)) {
            best = { id, scr, usr: [x, y], d };
          }
        }
        return best ? { id: best.id, scr: best.scr, usr: best.usr } : null;
      },
      [pointIdSet, getPointScreen]
    );

    const handleOverlayPointerMove = useCallback(
      (e: React.PointerEvent<SVGSVGElement>) => {
        const rect = e.currentTarget.getBoundingClientRect();
        const sx = e.clientX - rect.left;
        const sy = e.clientY - rect.top;
        const nearest = findNearestPoint(sx, sy);
        if (nearest) {
          setHoverState({
            sx: nearest.scr[0],
            sy: nearest.scr[1],
            ux: Math.round(nearest.usr[0] * 100) / 100,
            uy: Math.round(nearest.usr[1] * 100) / 100,
            nearestPointId: nearest.id,
            nearestScr: nearest.scr,
          });
          return;
        }
        const rawUsr = screenToUser(sx, sy);
        if (!rawUsr) return;
        const ux = snapCoord(rawUsr[0]);
        const uy = snapCoord(rawUsr[1]);
        const board = boardRef.current;
        const ox = board?.origin?.scrCoords?.[1] ?? 0;
        const oy = board?.origin?.scrCoords?.[2] ?? 0;
        const snappedSx = ox + ux * (board?.unitX ?? 1);
        const snappedSy = oy - uy * (board?.unitY ?? 1);
        setHoverState({ sx: snappedSx, sy: snappedSy, ux, uy });
      },
      [findNearestPoint, screenToUser, snapCoord]
    );

    const handleOverlayClick = useCallback(
      (e: React.MouseEvent<SVGSVGElement>) => {
        e.stopPropagation();
        if (!onCanvasClick) return;
        const rect = e.currentTarget.getBoundingClientRect();
        const sx = e.clientX - rect.left;
        const sy = e.clientY - rect.top;
        const nearest = findNearestPoint(sx, sy);
        if (nearest) {
          onCanvasClick({
            x: Math.round(nearest.usr[0] * 100) / 100,
            y: Math.round(nearest.usr[1] * 100) / 100,
            nearestPointId: nearest.id,
          });
          return;
        }
        const rawUsr = screenToUser(sx, sy);
        if (!rawUsr) return;
        onCanvasClick({
          x: snapCoord(rawUsr[0]),
          y: snapCoord(rawUsr[1]),
        });
      },
      [onCanvasClick, findNearestPoint, screenToUser, snapCoord]
    );

    const renderDrawOverlay = () => {
      if (drawTool === "select" || spec.mode !== "2d" || loading) return null;

      const lastTraceId = traceDraftIds[traceDraftIds.length - 1];
      const lastTraceScr = lastTraceId ? getPointScreen(lastTraceId) : null;

      const angleA = angleDraftIds[0] ? getPointScreen(angleDraftIds[0]) : null;
      const angleV = angleDraftIds[1] ? getPointScreen(angleDraftIds[1]) : null;

      const circCenterScr = circleCenterId ? getPointScreen(circleCenterId) : null;
      const circCenterEl = circleCenterId ? elementsMapRef.current[circleCenterId] : null;
      const circCenterUsr: [number, number] | null =
        circCenterEl && typeof circCenterEl.X === "function" && typeof circCenterEl.Y === "function"
          ? [circCenterEl.X(), circCenterEl.Y()]
          : null;
      const circRadiusPx =
        drawTool === "circle" && circCenterScr && hoverState
          ? Math.hypot(hoverState.sx - circCenterScr[0], hoverState.sy - circCenterScr[1])
          : 0;
      const circRadiusUsr =
        drawTool === "circle" && circCenterUsr && hoverState
          ? Math.hypot(hoverState.ux - circCenterUsr[0], hoverState.uy - circCenterUsr[1])
          : 0;

      let angleArcPath = "";
      let angleDegText = "";
      if (drawTool === "angle" && angleA && angleV && hoverState) {
        const vx = angleV[0];
        const vy = angleV[1];
        const ax = angleA[0] - vx;
        const ay = angleA[1] - vy;
        const bx = hoverState.sx - vx;
        const by = hoverState.sy - vy;
        const lenA = Math.hypot(ax, ay);
        const lenB = Math.hypot(bx, by);
        if (lenA > 4 && lenB > 4) {
          const r = Math.min(34, lenA * 0.6, lenB * 0.6);
          const a1 = Math.atan2(ay, ax);
          const a2 = Math.atan2(by, bx);
          let diff = a2 - a1;
          while (diff > Math.PI) diff -= Math.PI * 2;
          while (diff < -Math.PI) diff += Math.PI * 2;
          const sweep = diff >= 0 ? 1 : 0;
          const x1 = vx + r * Math.cos(a1);
          const y1 = vy + r * Math.sin(a1);
          const x2 = vx + r * Math.cos(a2);
          const y2 = vy + r * Math.sin(a2);
          angleArcPath = `M ${vx} ${vy} L ${x1} ${y1} A ${r} ${r} 0 0 ${sweep} ${x2} ${y2} Z`;
          const deg = (Math.abs(diff) * 180) / Math.PI;
          angleDegText = `${deg.toFixed(1)}°`;
        }
      }

      return (
        <svg
          className="absolute inset-0 z-20 h-full w-full cursor-crosshair select-none"
          onPointerMove={handleOverlayPointerMove}
          onPointerLeave={() => setHoverState(null)}
          onClick={handleOverlayClick}
        >
          {/* Highlight already-picked points in Trace, Angle, or Circle mode */}
          {(drawTool === "trace"
            ? traceDraftIds
            : drawTool === "angle"
            ? angleDraftIds
            : drawTool === "circle" && circleCenterId
            ? [circleCenterId]
            : []
          ).map(
            (id, i) => {
              const scr = getPointScreen(id);
              if (!scr) return null;
              return (
                <circle
                  key={`pick-${id}-${i}`}
                  cx={scr[0]}
                  cy={scr[1]}
                  r={10}
                  fill="none"
                  stroke={drawTool === "angle" ? "#d97706" : "#1B5E4B"}
                  strokeWidth={2}
                  strokeDasharray="3 2"
                />
              );
            }
          )}

          {/* Circle tool live dashed preview & radius readout */}
          {drawTool === "circle" && circCenterScr && hoverState && circRadiusPx > 2 && (
            <g pointerEvents="none">
              <circle
                cx={circCenterScr[0]}
                cy={circCenterScr[1]}
                r={circRadiusPx}
                fill="#1B5E4B"
                fillOpacity={0.12}
                stroke="#1B5E4B"
                strokeWidth={2}
                strokeDasharray="5 4"
              />
              <line
                x1={circCenterScr[0]}
                y1={circCenterScr[1]}
                x2={hoverState.sx}
                y2={hoverState.sy}
                stroke="#1B5E4B"
                strokeWidth={1.5}
                strokeDasharray="3 3"
              />
              <text
                x={(circCenterScr[0] + hoverState.sx) / 2 + 6}
                y={(circCenterScr[1] + hoverState.sy) / 2 - 6}
                fill="#14532d"
                fontSize={11}
                fontWeight={700}
              >
                r = {circRadiusUsr.toFixed(2)}
              </text>
            </g>
          )}

          {/* Trace Path live rubber-band preview line */}
          {drawTool === "trace" && lastTraceScr && hoverState && (
            <line
              x1={lastTraceScr[0]}
              y1={lastTraceScr[1]}
              x2={hoverState.sx}
              y2={hoverState.sy}
              stroke="#1B5E4B"
              strokeWidth={2}
              strokeDasharray="5 4"
            />
          )}

          {/* Angle tool live arms, shaded sector & degree readout */}
          {drawTool === "angle" && angleA && angleV && hoverState && (
            <g pointerEvents="none">
              <line
                x1={angleV[0]}
                y1={angleV[1]}
                x2={angleA[0]}
                y2={angleA[1]}
                stroke="#d97706"
                strokeWidth={2}
                strokeDasharray="4 3"
              />
              <line
                x1={angleV[0]}
                y1={angleV[1]}
                x2={hoverState.sx}
                y2={hoverState.sy}
                stroke="#d97706"
                strokeWidth={2}
                strokeDasharray="4 3"
              />
              {angleArcPath && (
                <path
                  d={angleArcPath}
                  fill="#d97706"
                  fillOpacity={0.22}
                  stroke="#d97706"
                  strokeWidth={1.5}
                />
              )}
              {angleDegText && (
                <text
                  x={angleV[0] + 10}
                  y={angleV[1] - 12}
                  fill="#b45309"
                  fontSize={12}
                  fontWeight={700}
                >
                  θ = {angleDegText}
                </text>
              )}
            </g>
          )}

          {/* Hover snap ring & live coordinate badge */}
          {hoverState && (
            <g pointerEvents="none">
              <circle
                cx={hoverState.sx}
                cy={hoverState.sy}
                r={hoverState.nearestPointId ? 11 : 5}
                fill={hoverState.nearestPointId ? "rgba(27, 94, 75, 0.14)" : "#be123c"}
                stroke={drawTool === "angle" ? "#d97706" : "#1B5E4B"}
                strokeWidth={hoverState.nearestPointId ? 2 : 1.5}
              />
              <rect
                x={hoverState.sx + 12}
                y={Math.max(4, hoverState.sy - 22)}
                width={hoverState.nearestPointId ? 82 : 76}
                height={18}
                rx={4}
                fill="rgba(15, 23, 42, 0.85)"
              />
              <text
                x={hoverState.sx + 17}
                y={Math.max(16, hoverState.sy - 9)}
                fill="#ffffff"
                fontSize={10}
                fontFamily="ui-monospace, monospace"
              >
                {hoverState.nearestPointId
                  ? `${hoverState.nearestPointId} (${hoverState.ux},${hoverState.uy})`
                  : `(${hoverState.ux}, ${hoverState.uy})`}
              </text>
            </g>
          )}
        </svg>
      );
    };

    const getStateSnapshot = useCallback((): JsxGraphStateSnapshot => {
      const snap: JsxGraphStateSnapshot = {};
      for (const [id, el] of Object.entries(elementsMapRef.current)) {
        if (!el) continue;
        const entry: { x?: number; y?: number; z?: number; value?: number } = {};
        if (typeof el.Value === "function" && el.elType === "slider") {
          const v = el.Value();
          if (Number.isFinite(v)) entry.value = v;
        }
        if (typeof el.X === "function") {
          const x = el.X();
          if (Number.isFinite(x)) entry.x = x;
        }
        if (typeof el.Y === "function") {
          const y = el.Y();
          if (Number.isFinite(y)) entry.y = y;
        }
        if (typeof el.Z === "function") {
          const z = el.Z();
          if (Number.isFinite(z)) entry.z = z;
        }
        if (Object.keys(entry).length > 0) snap[id] = entry;
      }
      return snap;
    }, []);

    const exportSvg = useCallback((): string => {
      const box = boxRef.current;
      const w = box?.clientWidth || 640;
      const h = box?.clientHeight || 400;
      if (displayMode === "print") {
        return serializeBoardVariantSvg(boardRef.current?.renderer?.svgRoot, w, h, "print");
      }
      if (displayMode === "question" || displayMode === "assessment") {
        return serializeBoardVariantSvg(boardRef.current?.renderer?.svgRoot, w, h, "question");
      }
      if (displayMode === "solution") {
        return serializeBoardVariantSvg(boardRef.current?.renderer?.svgRoot, w, h, "solution");
      }
      return serializeCleanBoardSvg(boardRef.current?.renderer?.svgRoot, w, h);
    }, [displayMode]);

    const exportQuestionAndSolutionSvgs = useCallback(() => {
      const box = boxRef.current;
      const w = box?.clientWidth || 640;
      const h = box?.clientHeight || 400;
      const root = boardRef.current?.renderer?.svgRoot;
      return {
        questionSvg: serializeBoardVariantSvg(root, w, h, "question"),
        solutionSvg: serializeBoardVariantSvg(root, w, h, "solution"),
      };
    }, []);

    const exportPngDataUrl = useCallback(
      async (scale = 2): Promise<string> => {
        const svg = exportSvg();
        const box = boxRef.current;
        const w = Math.max(100, Math.round((box?.clientWidth || 640) * scale));
        const h = Math.max(100, Math.round((box?.clientHeight || 400) * scale));
        const blob = new Blob([svg], { type: "image/svg+xml;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        try {
          const img = await new Promise<HTMLImageElement>((resolve, reject) => {
            const el = new Image();
            el.onload = () => resolve(el);
            el.onerror = () => reject(new Error("Failed to rasterize JSXGraph SVG"));
            el.src = url;
          });
          const canvas = document.createElement("canvas");
          canvas.width = w;
          canvas.height = h;
          const ctx = canvas.getContext("2d");
          if (!ctx) throw new Error("Canvas 2D context unavailable");
          ctx.fillStyle = "#ffffff";
          ctx.fillRect(0, 0, w, h);
          ctx.drawImage(img, 0, 0, w, h);
          return canvas.toDataURL("image/png");
        } finally {
          URL.revokeObjectURL(url);
        }
      },
      [exportSvg]
    );

    const resetBoard = useCallback(() => {
      setGradeResult(null);
      setResetTick((t) => t + 1);
    }, []);

    useImperativeHandle(
      ref,
      () => ({
        exportSvg,
        exportQuestionAndSolutionSvgs,
        exportPngDataUrl,
        resetBoard,
        getStateSnapshot,
      }),
      [exportSvg, exportQuestionAndSolutionSvgs, exportPngDataUrl, resetBoard, getStateSnapshot]
    );

    useEffect(() => {
      let disposed = false;
      let resizeObserver: ResizeObserver | null = null;
      const box = boxRef.current;
      if (!box) return;

      setLoading(true);
      setErrorMsg(null);
      setGradeResult(null);

      (async () => {
        try {
          // Lazily load JSXGraph, local MIT CSS & KaTeX CSS into lazy chunks
          await Promise.all([
            import("./jsxgraph.css"),
            import("katex/dist/katex.min.css"),
          ]);
          const rawMod = (await import("jsxgraph")) as unknown as {
            default?: JxgModuleLike;
          } & Partial<JxgModuleLike>;
          const JXG: JxgModuleLike = (rawMod.default ?? rawMod) as JxgModuleLike;
          jxgModRef.current = JXG;

          if (disposed || !boxRef.current) return;

          // Clear any leftover SVG DOM before re-initializing (avoids stale elements on mode switches)
          boxRef.current.innerHTML = "";

          // Keep plain JSXGraph labels crisp (no doubled KaTeX MathML/HTML fallback);
          // render explicit `\(...\)` / `$$...$$` text elements directly via KaTeX HTML output.
          (window as unknown as { katex?: typeof katex }).katex = katex;
          if (JXG.Options?.text) {
            JXG.Options.text.useKatex = false;
          }

          const board = JXG.JSXGraph.initBoard(containerId, {
            boundingbox: spec.boundingBox ?? [-6, 6, 6, -6],
            axis: spec.mode === "3d" ? false : Boolean(spec.axis),
            grid: spec.mode === "3d" ? false : Boolean(spec.grid),
            keepaspectratio: Boolean(spec.keepAspectRatio),
            showCopyright: false,
            showNavigation: Boolean(spec.showNavigation),
            renderer: "svg",
            resize: { enabled: false },
            pan: { enabled: interactive },
            zoom: { enabled: interactive, wheel: interactive, factorX: 1.15, factorY: 1.15 },
          });

          boardRef.current = board;
          elementsMapRef.current = {};
          slidersMapRef.current = {};

          const created = elementsMapRef.current;
          const sliders = slidersMapRef.current;

          const getSliderVars = (): Record<string, number> => {
            const out: Record<string, number> = {};
            for (const item of Object.values(sliders)) {
              const v = typeof item.el.Value === "function" ? item.el.Value() : NaN;
              if (Number.isFinite(v)) out[item.name] = v;
            }
            return out;
          };

          const isPrint = displayMode === "print";
          const isQuestion = displayMode === "question" || displayMode === "assessment";
          const isSolution = displayMode === "solution";

          const colorFor = (el: JsxGraphElementSpec, fallback: string): string => {
            if (isPrint) return "#111827";
            if ("answer_only" in el && el.answer_only && isSolution) return "#059669";
            if ("color" in el && typeof el.color === "string" && el.color) return el.color;
            return fallback;
          };

          const dashFor = (el: JsxGraphElementSpec, fallback = 0): number => {
            if ("answer_only" in el && el.answer_only && isPrint) return 2;
            if ("dash" in el && typeof el.dash === "number") return el.dash;
            return fallback;
          };

          // Initialize optional 3D view box
          let view3d: JxgElementLike | null = null;
          if (spec.mode === "3d") {
            const bounds = spec.view3dBounds ?? {
              xRange: [-4, 4],
              yRange: [-4, 4],
              zRange: [-4, 4],
              az: 1.0,
              el: 0.5,
            };
            view3d = board.create(
              "view3d",
              [
                [-6, -3.5],
                [12, 10],
                [bounds.xRange, bounds.yRange, bounds.zRange],
              ],
              {
                xPlaneRear: { visible: false },
                yPlaneRear: { visible: false },
                zPlaneRear: { fillOpacity: 0.08, fillColor: isPrint ? "#f1f5f9" : "#e2e8f0" },
                az: { slider: { visible: false } },
                el: { slider: { visible: false } },
              }
            );
          }

          const answerOnlyEls: JxgElementLike[] = [];
          for (const el of spec.elements) {
            const isAnswerOnly = Boolean("answer_only" in el && el.answer_only);
            const hideForQuestion = isAnswerOnly && isQuestion;
            const col = colorFor(el, "#1B5E4B");
            const dash = dashFor(el, 0);

            try {
              const prevIds = new Set(Object.keys(created));
              switch (el.type) {
                case "slider": {
                  const s = board.create("slider", [el.from, el.to, el.range], {
                    name: el.name,
                    snapWidth: el.snapWidth,
                    precision: el.precision ?? 2,
                    strokeColor: col,
                    fillColor: col,
                    fixed: !interactive,
                    baseline: { strokeColor: isPrint ? "#475569" : "#94a3b8" },
                  });
                  created[el.id] = s;
                  sliders[el.id] = { name: el.name, el: s };
                  break;
                }
                case "point": {
                  const fx = makeScalarFn(el.coords[0], getSliderVars, 0);
                  const fy = makeScalarFn(el.coords[1], getSliderVars, 0);
                  const isDynamic =
                    typeof el.coords[0] === "string" || typeof el.coords[1] === "string";
                  const pt = board.create("point", [isDynamic ? fx : el.coords[0], isDynamic ? fy : el.coords[1]], {
                    name: el.name ?? "",
                    fixed: !interactive || Boolean(el.fixed) || isDynamic,
                    snapToGrid: Boolean(el.snapToGrid),
                    strokeColor: col,
                    fillColor: col,
                    size: el.size ?? 3,
                  });
                  created[el.id] = pt;
                  break;
                }
                case "glider": {
                  const parent = created[el.on];
                  if (!parent) break;
                  const gl = board.create("glider", [el.coords[0], el.coords[1], parent], {
                    name: el.name ?? "",
                    fixed: !interactive,
                    strokeColor: col,
                    fillColor: col,
                  });
                  created[el.id] = gl;
                  break;
                }
                case "segment":
                case "line":
                case "ray":
                case "arrow": {
                  const p1 = created[el.from];
                  const p2 = created[el.to];
                  if (!p1 || !p2) break;
                  created[el.id] = board.create(el.type, [p1, p2], {
                    name: el.name ?? "",
                    withLabel: Boolean(el.name),
                    strokeColor: col,
                    strokeWidth: el.strokeWidth ?? 2,
                    dash,
                  });
                  break;
                }
                case "circle": {
                  const center = created[el.center];
                  if (!center) break;
                  let radiusArg: unknown = el.radius;
                  if (typeof el.radius === "string") {
                    if (created[el.radius]) {
                      radiusArg = created[el.radius];
                    } else {
                      radiusArg = makeScalarFn(el.radius, getSliderVars, 1);
                    }
                  }
                  created[el.id] = board.create("circle", [center, radiusArg], {
                    strokeColor: col,
                    fillColor: isPrint ? "none" : el.fillColor ?? "none",
                    fillOpacity: isPrint ? 0 : el.fillOpacity ?? 0,
                    dash,
                    strokeWidth: 2,
                  });
                  break;
                }
                case "polygon": {
                  const verts = el.vertices.map((vid) => created[vid]).filter(Boolean);
                  if (verts.length < 3) break;
                  created[el.id] = board.create("polygon", verts, {
                    fillColor: isPrint ? "#f1f5f9" : el.fillColor ?? "#dcfce7",
                    fillOpacity: isPrint ? 0.4 : el.fillOpacity ?? 0.3,
                    borders: {
                      strokeColor: isPrint ? "#111827" : el.strokeColor ?? "#1B5E4B",
                      strokeWidth: 1.8,
                      dash,
                    },
                    vertices: { visible: false },
                  });
                  break;
                }
                case "angle": {
                  const [a, v, b] = el.points.map((id) => created[id]);
                  if (!a || !v || !b) break;
                  const mode = el.angleMode ?? "inner";
                  const jxgAngleType =
                    mode === "reflex"
                      ? "reflexangle"
                      : mode === "ccw"
                      ? "angle"
                      : "nonreflexangle";
                  created[el.id] = board.create(jxgAngleType, [a, v, b], {
                    radius: el.radius ?? 0.8,
                    name: () => {
                      if (el.showValue === false) return el.name ?? "";
                      const p1x = a.X?.() ?? 0;
                      const p1y = a.Y?.() ?? 0;
                      const vx = v.X?.() ?? 0;
                      const vy = v.Y?.() ?? 0;
                      const p2x = b.X?.() ?? 0;
                      const p2y = b.Y?.() ?? 0;
                      const ax = p1x - vx;
                      const ay = p1y - vy;
                      const bx = p2x - vx;
                      const by = p2y - vy;
                      const d = Math.hypot(ax, ay) * Math.hypot(bx, by);
                      if (d < 1e-9) return el.name ?? "";
                      let deg: number;
                      if (mode === "ccw") {
                        const a1 = Math.atan2(ay, ax);
                        const a2 = Math.atan2(by, bx);
                        let diff = a2 - a1;
                        while (diff < 0) diff += Math.PI * 2;
                        while (diff >= Math.PI * 2) diff -= Math.PI * 2;
                        deg = (diff * 180) / Math.PI;
                      } else {
                        const cosT = Math.max(-1, Math.min(1, (ax * bx + ay * by) / d));
                        const innerDeg = (Math.acos(cosT) * 180) / Math.PI;
                        deg = mode === "reflex" ? 360 - innerDeg : innerDeg;
                      }
                      return el.name ? `${el.name} ${deg.toFixed(1)}°` : `${deg.toFixed(1)}°`;
                    },
                    color: col,
                    fillOpacity: isPrint ? 0.15 : 0.2,
                  });
                  break;
                }
                case "midpoint":
                case "perpendicular":
                case "parallel":
                case "bisector":
                case "tangent": {
                  const parents = el.parents.map((pid) => created[pid]).filter(Boolean);
                  if (parents.length < 1) break;
                  created[el.id] = board.create(el.type, parents, {
                    name: el.name ?? "",
                    withLabel: Boolean(el.name),
                    strokeColor: col,
                    fillColor: col,
                    dash,
                  });
                  break;
                }
                case "functiongraph": {
                  const compiled = compileMathExpr(el.expr);
                  if (!compiled.ok) break;
                  const fn = (x: number) => {
                    const y = compiled.fn({ ...getSliderVars(), x });
                    return Number.isFinite(y) ? y : NaN;
                  };
                  const args: unknown[] = [fn];
                  if (el.domain) {
                    args.push(makeScalarFn(el.domain[0], getSliderVars, spec.boundingBox[0]));
                    args.push(makeScalarFn(el.domain[1], getSliderVars, spec.boundingBox[2]));
                  }
                  created[el.id] = board.create("functiongraph", args, {
                    name: el.name ?? "",
                    withLabel: Boolean(el.name),
                    strokeColor: col,
                    strokeWidth: el.strokeWidth ?? 2.2,
                    dash,
                  });
                  break;
                }
                case "curve": {
                  const cx = compileMathExpr(el.xExpr);
                  const cy = compileMathExpr(el.yExpr);
                  if (!cx.ok || !cy.ok) break;
                  const tMin = makeScalarFn(el.tRange[0], getSliderVars, -3.14);
                  const tMax = makeScalarFn(el.tRange[1], getSliderVars, 3.14);
                  created[el.id] = board.create(
                    "curve",
                    [
                      (t: number) => cx.fn({ ...getSliderVars(), t }),
                      (t: number) => cy.fn({ ...getSliderVars(), t }),
                      tMin,
                      tMax,
                    ],
                    {
                      name: el.name ?? "",
                      strokeColor: col,
                      strokeWidth: el.strokeWidth ?? 2.2,
                      dash,
                    }
                  );
                  break;
                }
                case "integral": {
                  const curve = created[el.curveId];
                  if (!curve) break;
                  created[el.id] = board.create(
                    "integral",
                    [
                      [
                        makeScalarFn(el.from, getSliderVars, 0),
                        makeScalarFn(el.to, getSliderVars, 2),
                      ],
                      curve,
                    ],
                    {
                      color: col,
                      fillOpacity: isPrint ? 0.15 : el.fillOpacity ?? 0.25,
                      curveLeft: { visible: false },
                      curveRight: { visible: false },
                    }
                  );
                  break;
                }
                case "riemannsum": {
                  const srcSpec = spec.elements.find((e) => e.id === el.curveId);
                  if (!srcSpec || srcSpec.type !== "functiongraph") break;
                  const compiled = compileMathExpr(srcSpec.expr);
                  if (!compiled.ok) break;
                  const fn = (x: number) => compiled.fn({ ...getSliderVars(), x });
                  created[el.id] = board.create(
                    "riemannsum",
                    [
                      fn,
                      makeScalarFn(el.bins ?? 8, getSliderVars, 8),
                      el.riemannType ?? "middle",
                      makeScalarFn(el.from, getSliderVars, 0),
                      makeScalarFn(el.to, getSliderVars, 4),
                    ],
                    {
                      color: col,
                      fillOpacity: isPrint ? 0.15 : el.fillOpacity ?? 0.35,
                    }
                  );
                  break;
                }
                case "slopefield": {
                  const dyCompiled = compileMathExpr(el.dyExpr);
                  if (!dyCompiled.ok) break;
                  const xB = el.xBounds ?? [-4, 11, 4];
                  const yB = el.yBounds ?? [-4, 11, 4];
                  created[el.id] = board.create(
                    "slopefield",
                    [
                      (x: number, y: number) => dyCompiled.fn({ ...getSliderVars(), x, y }),
                      xB,
                      yB,
                    ],
                    { strokeColor: col, strokeWidth: 1.4 }
                  );
                  break;
                }
                case "vectorfield": {
                  const dxCompiled = compileMathExpr(el.dxExpr ?? "1");
                  const dyCompiled = compileMathExpr(el.dyExpr);
                  if (!dxCompiled.ok || !dyCompiled.ok) break;
                  const xB = el.xBounds ?? [-4, 9, 4];
                  const yB = el.yBounds ?? [-4, 9, 4];
                  created[el.id] = board.create(
                    "vectorfield",
                    [
                      [
                        (x: number, y: number) => dxCompiled.fn({ ...getSliderVars(), x, y }),
                        (x: number, y: number) => dyCompiled.fn({ ...getSliderVars(), x, y }),
                      ],
                      xB,
                      yB,
                    ],
                    { strokeColor: col, strokeWidth: 1.3 }
                  );
                  break;
                }
                case "tapemeasure": {
                  created[el.id] = board.create("tapemeasure", [el.from, el.to], {
                    name: el.name ?? "d",
                    precision: el.precision ?? 2,
                    fixed: !interactive,
                    strokeColor: isPrint ? "#111827" : "#475569",
                  });
                  break;
                }
                case "text": {
                  const fx = makeScalarFn(el.coords[0], getSliderVars, 0);
                  const fy = makeScalarFn(el.coords[1], getSliderVars, 0);
                  const hasDynamicTokens = el.text.includes("{{");
                  const renderTemplate = () => {
                    const vars = getSliderVars();
                    return el.text.replace(/\{\{([^}]+)\}\}/g, (_, expr: string) => {
                      const c = compileMathExpr(expr);
                      if (!c.ok) return "—";
                      const val = c.fn(vars);
                      return Number.isFinite(val) ? Number(val.toFixed(2)).toString() : "undef";
                    });
                  };
                  const hasMathDelims =
                    !hasDynamicTokens &&
                    (el.useKatex || el.text.includes("\\(") || el.text.includes("$$"));
                  const content: string | (() => string) = hasDynamicTokens
                    ? renderTemplate
                    : hasMathDelims
                    ? renderMixedKatexHtml(el.text)
                    : el.text;
                  created[el.id] = board.create(
                    "text",
                    [
                      typeof el.coords[0] === "string" ? fx : el.coords[0],
                      typeof el.coords[1] === "string" ? fy : el.coords[1],
                      content,
                    ],
                    {
                      fontSize: el.fontSize ?? 13,
                      color: isPrint ? "#111827" : el.color ?? "#0f172a",
                      fixed: !interactive || (el.fixed ?? true),
                      display: hasMathDelims ? "html" : "internal",
                      parse: false,
                    }
                  );
                  break;
                }
                // ── 3D Elements (require view3d) ──
                case "point3d": {
                  if (!view3d?.create) break;
                  const c0 = makeScalarFn(el.coords[0], getSliderVars, 0);
                  const c1 = makeScalarFn(el.coords[1], getSliderVars, 0);
                  const c2 = makeScalarFn(el.coords[2], getSliderVars, 0);
                  created[el.id] = view3d.create("point3d", [c0, c1, c2], {
                    name: el.name ?? "",
                    color: col,
                  });
                  break;
                }
                case "line3d": {
                  if (!view3d?.create) break;
                  created[el.id] = view3d.create(
                    "line3d",
                    [
                      [
                        makeScalarFn(el.point[0], getSliderVars, 0)(),
                        makeScalarFn(el.point[1], getSliderVars, 0)(),
                        makeScalarFn(el.point[2], getSliderVars, 0)(),
                      ],
                      [
                        makeScalarFn(el.dir1[0], getSliderVars, 1)(),
                        makeScalarFn(el.dir1[1], getSliderVars, 0)(),
                        makeScalarFn(el.dir1[2], getSliderVars, 0)(),
                      ],
                      [-4, 4],
                    ],
                    { strokeColor: col, strokeWidth: 2.2 }
                  );
                  break;
                }
                case "plane3d": {
                  if (!view3d?.create || !el.dir2) break;
                  created[el.id] = view3d.create(
                    "plane3d",
                    [
                      [
                        makeScalarFn(el.point[0], getSliderVars, 0)(),
                        makeScalarFn(el.point[1], getSliderVars, 0)(),
                        makeScalarFn(el.point[2], getSliderVars, 0)(),
                      ],
                      [
                        makeScalarFn(el.dir1[0], getSliderVars, 1)(),
                        makeScalarFn(el.dir1[1], getSliderVars, 0)(),
                        makeScalarFn(el.dir1[2], getSliderVars, 0)(),
                      ],
                      [
                        makeScalarFn(el.dir2[0], getSliderVars, 0)(),
                        makeScalarFn(el.dir2[1], getSliderVars, 1)(),
                        makeScalarFn(el.dir2[2], getSliderVars, 0)(),
                      ],
                      [-3, 3],
                      [-3, 3],
                    ],
                    { fillColor: isPrint ? "#f1f5f9" : col, fillOpacity: el.fillOpacity ?? 0.35 }
                  );
                  break;
                }
                case "sphere3d": {
                  if (!view3d?.create) break;
                  created[el.id] = view3d.create(
                    "sphere3d",
                    [
                      [
                        makeScalarFn(el.center[0], getSliderVars, 0),
                        makeScalarFn(el.center[1], getSliderVars, 0),
                        makeScalarFn(el.center[2], getSliderVars, 0),
                      ],
                      makeScalarFn(el.radius, getSliderVars, 1),
                    ],
                    {
                      strokeColor: isPrint ? "#111827" : col,
                      fillColor: isPrint ? "#e2e8f0" : col,
                      fillOpacity: el.fillOpacity ?? 0.3,
                    }
                  );
                  break;
                }
                case "functiongraph3d": {
                  if (!view3d?.create) break;
                  const zc = compileMathExpr(el.zExpr);
                  if (!zc.ok) break;
                  created[el.id] = view3d.create(
                    "functiongraph3d",
                    [
                      (x: number, y: number) => zc.fn({ ...getSliderVars(), x, y }),
                      el.xRange,
                      el.yRange,
                    ],
                    {
                      stepsU: el.stepsU ?? 18,
                      stepsV: el.stepsV ?? 18,
                      strokeColor: isPrint ? "#111827" : col,
                      fillColor: isPrint ? "#f1f5f9" : col,
                      fillOpacity: 0.45,
                    }
                  );
                  break;
                }
                case "curve3d": {
                  if (!view3d?.create) break;
                  const xc = compileMathExpr(el.xExpr);
                  const yc = compileMathExpr(el.yExpr);
                  const zc = compileMathExpr(el.zExpr);
                  if (!xc.ok || !yc.ok || !zc.ok) break;
                  created[el.id] = view3d.create(
                    "curve3d",
                    [
                      (t: number) => xc.fn({ ...getSliderVars(), t }),
                      (t: number) => yc.fn({ ...getSliderVars(), t }),
                      (t: number) => zc.fn({ ...getSliderVars(), t }),
                      el.tRange,
                    ],
                    { strokeColor: col, strokeWidth: el.strokeWidth ?? 2.4 }
                  );
                  break;
                }
              }

              // Tag any newly created element that is marked `answer_only` so exportQuestionAndSolutionSvgs()
              // and Question/Solution previews reliably toggle visibility & solution highlighting.
              if (isAnswerOnly) {
                const newEl = created[el.id];
                if (newEl && !prevIds.has(el.id)) {
                  tagAnswerOnlyNode(newEl);
                  answerOnlyEls.push(newEl);
                  if (hideForQuestion) {
                    hideAnswerOnlyNode(newEl);
                  }
                }
              }
            } catch {
              // Skip individual malformed element without crashing the board
            }
          }

          board.update();
          if (isQuestion && answerOnlyEls.length > 0) {
            for (const ael of answerOnlyEls) hideAnswerOnlyNode(ael);
          }

          if (onStateChange || (isQuestion && answerOnlyEls.length > 0)) {
            board.on("update", () => {
              if (isQuestion && answerOnlyEls.length > 0) {
                for (const ael of answerOnlyEls) hideAnswerOnlyNode(ael);
              }
              onStateChange?.(getStateSnapshot());
            });
          }

          if (typeof ResizeObserver !== "undefined" && boxRef.current) {
            resizeObserver = new ResizeObserver((entries) => {
              if (disposed) return;
              const board = boardRef.current;
              const elBox = boxRef.current;
              const rect = entries[0]?.contentRect;
              if (
                rect &&
                rect.width > 10 &&
                rect.height > 10 &&
                elBox?.isConnected &&
                board?.renderer
              ) {
                try {
                  board.resizeContainer(Math.floor(rect.width), Math.floor(rect.height));
                } catch {
                  // Ignore resize race while JSXGraph is re-initializing or tearing down
                }
              }
            });
            resizeObserver.observe(boxRef.current);
          }

          setLoading(false);
        } catch (err) {
          if (!disposed) {
            setErrorMsg(err instanceof Error ? err.message : String(err));
            setLoading(false);
          }
        }
      })();

      return () => {
        disposed = true;
        resizeObserver?.disconnect();
        resizeObserver = null;
        if (boardRef.current && jxgModRef.current) {
          const b = boardRef.current;
          boardRef.current = null;
          try {
            b.stopResizeObserver?.();
          } catch {
            // ignore
          }
          try {
            jxgModRef.current.JSXGraph.freeBoard(b);
          } catch {
            // ignore freeBoard errors
          }
        }
      };
    }, [containerId, specKey, displayMode, interactive, resetTick]);

    const handleDownloadSvg = () => {
      const svg = exportSvg();
      const blob = new Blob([svg], { type: "image/svg+xml" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${(spec.title || "jsxgraph").replace(/[^a-z0-9_-]/gi, "_")}.svg`;
      a.click();
      URL.revokeObjectURL(url);
    };

    const handleDownloadPng = async () => {
      const dataUrl = await exportPngDataUrl(2);
      const a = document.createElement("a");
      a.href = dataUrl;
      a.download = `${(spec.title || "jsxgraph").replace(/[^a-z0-9_-]/gi, "_")}.png`;
      a.click();
    };

    const handleCheckAnswer = () => {
      const res = evaluateJsxGraphResponse(spec, getStateSnapshot());
      setGradeResult(res);
      onGradeResult?.(res);
    };

    const toggleFullscreen = () => {
      const target = wrapperRef.current;
      if (!target) return;
      if (!document.fullscreenElement) {
        target.requestFullscreen?.().catch(() => {});
        setIsFullscreen(true);
      } else {
        document.exitFullscreen?.().catch(() => {});
        setIsFullscreen(false);
      }
    };

    const stopEvt = stopPropagation
      ? {
          onPointerDown: (e: React.PointerEvent) => e.stopPropagation(),
          onMouseDown: (e: React.MouseEvent) => e.stopPropagation(),
          onTouchStart: (e: React.TouchEvent) => e.stopPropagation(),
          onWheel: (e: React.WheelEvent) => e.stopPropagation(),
        }
      : {};

    return (
      <div
        ref={wrapperRef}
        className={`relative flex flex-col overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white text-slate-900 ${className}`}
        {...stopEvt}
      >
        {showToolbar && (
          <div className="flex flex-wrap items-center justify-between gap-1.5 border-b border-slate-200 bg-slate-50 px-2.5 py-1.5 text-[11px]">
            <div className="flex min-w-0 items-center gap-1.5">
              <span className="truncate font-semibold text-slate-800">{spec.title}</span>
              <span className="rounded bg-emerald-50 px-1.5 py-0.5 text-[10px] font-semibold uppercase text-emerald-700">
                {spec.mode.toUpperCase()}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-1">
              {spec.grading_checks &&
                spec.grading_checks.length > 0 &&
                (displayMode === "assessment" || displayMode === "interactive") && (
                  <button
                    type="button"
                    onClick={handleCheckAnswer}
                    className="inline-flex h-6 items-center gap-1 rounded bg-[var(--accent-primary)] px-2 text-[10px] font-semibold text-white hover:bg-[var(--accent-primary-hover)]"
                  >
                    <CheckCircle2 className="h-3 w-3" /> Check Answer
                  </button>
                )}
              <button
                type="button"
                onClick={() => boardRef.current?.zoomIn()}
                title="Zoom in"
                className="inline-flex h-6 w-6 items-center justify-center rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
              >
                <ZoomIn className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={() => boardRef.current?.zoomOut()}
                title="Zoom out"
                className="inline-flex h-6 w-6 items-center justify-center rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
              >
                <ZoomOut className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={resetBoard}
                title="Reset construction"
                className="inline-flex h-6 w-6 items-center justify-center rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
              >
                <RotateCcw className="h-3 w-3" />
              </button>
              <button
                type="button"
                onClick={handleDownloadSvg}
                title="Export SVG"
                className="inline-flex h-6 items-center gap-1 rounded border border-slate-200 bg-white px-1.5 text-[10px] font-medium text-slate-700 hover:bg-slate-100"
              >
                <Download className="h-3 w-3" /> SVG
              </button>
              <button
                type="button"
                onClick={() => void handleDownloadPng()}
                title="Export 2x PNG"
                className="inline-flex h-6 items-center gap-1 rounded border border-slate-200 bg-white px-1.5 text-[10px] font-medium text-slate-700 hover:bg-slate-100"
              >
                <ImageIcon className="h-3 w-3" /> PNG
              </button>
              <button
                type="button"
                onClick={toggleFullscreen}
                title="Fullscreen"
                className="inline-flex h-6 w-6 items-center justify-center rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-100"
              >
                {isFullscreen ? <Minimize2 className="h-3 w-3" /> : <Maximize2 className="h-3 w-3" />}
              </button>
            </div>
          </div>
        )}

        <div className="relative w-full" style={{ height: typeof height === "number" ? `${height}px` : height }}>
          <div
            id={containerId}
            ref={boxRef}
            className="jxgbox relative h-full w-full bg-white"
            style={{
              border: "none",
              borderRadius: 0,
            }}
          />
          {renderDrawOverlay()}
        </div>

        {loading && (
          <div className="pointer-events-none absolute inset-0 flex items-center justify-center bg-white/80 text-xs text-slate-500">
            Loading interactive JSXGraph board...
          </div>
        )}

        {errorMsg && (
          <div className="absolute inset-x-2 bottom-2 rounded border border-rose-200 bg-rose-50 px-2.5 py-1.5 text-[11px] text-rose-700">
            JSXGraph error: {errorMsg}
          </div>
        )}

        {gradeResult && (
          <div
            className={`border-t px-3 py-2 text-xs ${
              gradeResult.passed
                ? "border-emerald-200 bg-emerald-50 text-emerald-800"
                : "border-amber-200 bg-amber-50 text-amber-900"
            }`}
          >
            <div className="mb-1 flex items-center gap-1.5 font-semibold">
              {gradeResult.passed ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-600" />
              ) : (
                <XCircle className="h-4 w-4 text-amber-600" />
              )}
              Score: {gradeResult.scorePct}% ({gradeResult.passed ? "Correct" : "Keep adjusting"})
            </div>
            <div className="space-y-0.5 text-[11px]">
              {gradeResult.results.map((r) => (
                <div key={r.id} className="flex items-center justify-between gap-2">
                  <span>
                    {r.passed ? "✓" : "✗"} {r.label}
                  </span>
                  <span className="font-mono text-[10px] opacity-80">{r.actual}</span>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    );
  }
);

JsxGraphBoard.displayName = "JsxGraphBoard";
