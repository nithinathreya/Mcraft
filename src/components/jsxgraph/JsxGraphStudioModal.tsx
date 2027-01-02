import React, { useMemo, useRef, useState } from "react";
import {
  CheckCircle2,
  Circle,
  CircleDot,
  Code2,
  Compass,
  Eye,
  EyeOff,
  FilePlus2,
  FileQuestion,
  MousePointer2,
  Plus,
  Printer,
  RefreshCw,
  Save,
  Settings2,
  Spline,
  Trash2,
} from "lucide-react";
import { ResponsiveModal } from "@/components/common/ResponsiveModal";
import { tauriApi } from "@/lib/tauriApi";
import type { JsxGraphDiagramSpec, QuestionPayload } from "@/lib/types";
import {
  JsxGraphBoard,
  type JsxGraphBoardHandle,
  type JsxGraphCanvasClickInfo,
  type JsxGraphDisplayMode,
  type JsxGraphDrawTool,
} from "./JsxGraphBoard";
import { compileMathExpr } from "./safeMathEval";
import { NCERT_JSXGRAPH_PRESETS, PRESET_TIERS } from "./ncertPresets";
import type { JsxGraphElementSpec, JsxGraphGradingCheck, JsxGraphSpec } from "./jsxgraphSpec";

export interface JsxGraphStudioSaveResult {
  spec: JsxGraphSpec;
  questionSvg: string;
  solutionSvg: string;
  altText: string;
  caption?: string;
  interactiveInQuiz?: boolean;
}

interface JsxGraphStudioModalProps {
  open: boolean;
  onClose: () => void;
  initialSpec?: JsxGraphSpec | null;
  initialAltText?: string;
  initialCaption?: string;
  initialTab?: "graph" | "question";
  allowSaveToQuestionBank?: boolean;
  onSave: (result: JsxGraphStudioSaveResult) => void;
  onQuestionSaved?: (title: string) => void;
}

const BLANK_2D_SPEC: JsxGraphSpec = {
  version: 1,
  title: "Custom 2D Graph",
  subject: "math",
  grade_range: "Class 9–10",
  mode: "2d",
  boundingBox: [-6, 6, 6, -6],
  axis: true,
  grid: true,
  keepAspectRatio: true,
  elements: [],
  grading_checks: [],
};

const BLANK_3D_SPEC: JsxGraphSpec = {
  version: 1,
  title: "Custom 3D Graph",
  subject: "math",
  grade_range: "Class 11–12",
  mode: "3d",
  boundingBox: [-8, 8, 8, -8],
  axis: false,
  grid: false,
  keepAspectRatio: true,
  view3dBounds: { xRange: [-4, 4], yRange: [-4, 4], zRange: [-4, 4], az: 1.0, el: 0.5 },
  elements: [],
  grading_checks: [],
};

function uniqueId(prefix: string, elements: JsxGraphElementSpec[]): string {
  let n = 1;
  const used = new Set(elements.map((e) => e.id));
  while (used.has(`${prefix}${n}`)) n += 1;
  return `${prefix}${n}`;
}

function uniqueSliderName(elements: JsxGraphElementSpec[]): string {
  const used = new Set(
    elements.filter((e) => e.type === "slider").map((e) => e.name)
  );
  for (const ch of ["k", "m", "n", "a", "b", "c", "d", "p", "q"]) {
    if (!used.has(ch)) return ch;
  }
  let idx = 1;
  while (used.has(`k${idx}`)) idx += 1;
  return `k${idx}`;
}

const POINT_OFFSETS: Array<[number, number]> = [
  [-2, -1],
  [2.5, -1],
  [0.25, 2.5],
  [-3, 2],
  [3, 2],
  [-0.5, -2.5],
  [1.5, 1.2],
  [-1.5, 1.0],
];

function pickNextPointCoords(
  bbox: [number, number, number, number],
  existingPointCount: number
): [number, number] {
  const [xMin, yMax, xMax, yMin] = bbox;
  const cx = (xMin + xMax) / 2;
  const cy = (yMin + yMax) / 2;
  const spanX = Math.max(2, xMax - xMin);
  const spanY = Math.max(2, yMax - yMin);
  const [ox, oy] = POINT_OFFSETS[existingPointCount % POINT_OFFSETS.length];
  const scaleX = spanX / 12;
  const scaleY = spanY / 12;
  const round1 = (v: number) => Math.round(v * 10) / 10;
  return [round1(cx + ox * scaleX), round1(cy + oy * scaleY)];
}

function buildElementsToAdd(
  kind: string,
  spec: JsxGraphSpec,
  preferredPointId?: string
): { added: JsxGraphElementSpec[]; helperNote: string | null } {
  const working: JsxGraphElementSpec[] = [...spec.elements];
  const added: JsxGraphElementSpec[] = [];
  const helpers: string[] = [];

  const pushEl = (el: JsxGraphElementSpec, isHelper = false) => {
    working.push(el);
    added.push(el);
    if (isHelper) helpers.push(el.id);
  };

  const ensurePoints = (count: number): string[] => {
    const existing = working.filter((e) => e.type === "point");
    const ids = existing.map((e) => e.id);
    while (ids.length < count) {
      const id = uniqueId("P", working);
      const coords = pickNextPointCoords(spec.boundingBox, working.filter((e) => e.type === "point").length);
      pushEl(
        {
          id,
          type: "point",
          coords,
          name: id,
          fixed: false,
          snapToGrid: true,
          color: "#1B5E4B",
          size: 4,
        },
        true
      );
      ids.push(id);
    }
    return ids;
  };

  const ensureCurve = (): string => {
    const existing = working.find((e) => e.type === "functiongraph");
    if (existing) return existing.id;
    const id = uniqueId("f", working);
    pushEl(
      {
        id,
        type: "functiongraph",
        expr: "0.25*x^2 + 1",
        name: id,
        color: "#0284c7",
        strokeWidth: 2.4,
      },
      true
    );
    return id;
  };

  const [xMin, yMax, xMax, yMin] = spec.boundingBox;
  const spanX = Math.max(2, xMax - xMin);
  const spanY = Math.max(2, yMax - yMin);
  const round2 = (v: number) => Math.round(v * 100) / 100;

  switch (kind) {
    case "slider": {
      const sliderCount = working.filter((e) => e.type === "slider").length;
      const y = round2(Math.max(yMin + 0.8, yMax - 0.9 - sliderCount * Math.max(0.75, spanY * 0.08)));
      const x1 = round2(xMin + spanX * 0.07);
      const x2 = round2(xMin + spanX * 0.34);
      pushEl({
        id: uniqueId("s", working),
        type: "slider",
        from: [x1, y],
        to: [x2, y],
        range: [-5, 1, 5],
        name: uniqueSliderName(working),
        snapWidth: 0.25,
        precision: 2,
        color: "#1B5E4B",
      });
      break;
    }
    case "point": {
      const id = uniqueId("P", working);
      const coords = pickNextPointCoords(
        spec.boundingBox,
        working.filter((e) => e.type === "point").length
      );
      pushEl({
        id,
        type: "point",
        coords,
        name: id,
        fixed: false,
        snapToGrid: true,
        color: "#be123c",
        size: 4,
      });
      break;
    }
    case "functiongraph": {
      const fnCount = working.filter((e) => e.type === "functiongraph").length;
      const defaultExprs = ["x^2 - 2", "sin(x)", "0.5*x + 1", "-0.25*x^2 + 3"];
      const id = uniqueId("f", working);
      pushEl({
        id,
        type: "functiongraph",
        expr: defaultExprs[fnCount % defaultExprs.length],
        name: id,
        color: fnCount % 2 === 0 ? "#0284c7" : "#be123c",
        strokeWidth: 2.4,
      });
      break;
    }
    case "curve": {
      const id = uniqueId("c", working);
      pushEl({
        id,
        type: "curve",
        xExpr: "2*cos(t)",
        yExpr: "2*sin(t)",
        tRange: [0, 6.283],
        name: id,
        color: "#1B5E4B",
        strokeWidth: 2.4,
      });
      break;
    }
    case "segment":
    case "line":
    case "ray":
    case "arrow": {
      const pts = ensurePoints(2);
      pushEl({
        id: uniqueId(kind === "segment" ? "seg" : kind, working),
        type: kind,
        from: pts[pts.length - 2],
        to: pts[pts.length - 1],
        name: "",
        color: "#1B5E4B",
        strokeWidth: 2.2,
      });
      break;
    }
    case "circle": {
      const pts = ensurePoints(1);
      const centerId =
        preferredPointId && working.some((e) => e.id === preferredPointId && e.type === "point")
          ? preferredPointId
          : pts[0];
      pushEl({
        id: uniqueId("circ", working),
        type: "circle",
        center: centerId,
        radius: round2(Math.max(1, Math.min(2.5, spanX * 0.18))),
        color: "#1B5E4B",
        fillColor: "#dcfce7",
        fillOpacity: 0.2,
      });
      break;
    }
    case "polygon": {
      const pts = ensurePoints(3);
      pushEl({
        id: uniqueId("poly", working),
        type: "polygon",
        vertices: pts.slice(0, 3),
        fillColor: "#dcfce7",
        fillOpacity: 0.35,
        strokeColor: "#1B5E4B",
      });
      break;
    }
    case "angle": {
      const pts = ensurePoints(3);
      pushEl({
        id: uniqueId("ang", working),
        type: "angle",
        points: [pts[0], pts[1], pts[2]],
        name: "θ",
        radius: 0.85,
        color: "#d97706",
        showValue: true,
        angleMode: "inner",
      });
      break;
    }
    case "integral": {
      const curveId = ensureCurve();
      pushEl({
        id: uniqueId("int", working),
        type: "integral",
        curveId,
        from: 0,
        to: 2,
        color: "#34A885",
        fillOpacity: 0.25,
      });
      break;
    }
    case "riemannsum": {
      const curveId = ensureCurve();
      pushEl({
        id: uniqueId("rs", working),
        type: "riemannsum",
        curveId,
        from: 0,
        to: 3,
        bins: 6,
        riemannType: "middle",
        color: "#34A885",
        fillOpacity: 0.35,
      });
      break;
    }
    case "slopefield": {
      pushEl({
        id: uniqueId("sf", working),
        type: "slopefield",
        dyExpr: "x - y",
        xBounds: [-4, 9, 4],
        yBounds: [-4, 9, 4],
        color: "#1B5E4B",
      });
      break;
    }
    case "text": {
      const textCount = working.filter((e) => e.type === "text").length;
      const tx = round2(xMin + spanX * 0.12);
      const ty = round2(Math.max(yMin + 0.8, yMax - spanY * 0.2 - textCount * spanY * 0.09));
      pushEl({
        id: uniqueId("txt", working),
        type: "text",
        coords: [tx, ty],
        text: "\\(y = x^2 - 2\\)",
        useKatex: true,
        fontSize: 13,
        fixed: true,
        color: "#0f172a",
      });
      break;
    }
    case "point3d": {
      const count3d = working.filter((e) => e.type === "point3d").length;
      const offsets: Array<[number, number, number]> = [
        [1, 1, 2],
        [-1.5, 1.5, 1],
        [1.5, -1.5, -1],
        [0, 0, 2.5],
      ];
      const id = uniqueId("Q", working);
      pushEl({
        id,
        type: "point3d",
        coords: offsets[count3d % offsets.length],
        name: id,
        color: "#be123c",
      });
      break;
    }
    case "sphere3d": {
      pushEl({
        id: uniqueId("sph", working),
        type: "sphere3d",
        center: [0, 0, 0],
        radius: 1.4,
        color: "#0284c7",
        fillOpacity: 0.35,
      });
      break;
    }
    case "plane3d": {
      pushEl({
        id: uniqueId("pl", working),
        type: "plane3d",
        point: [0, 0, 0],
        dir1: [1, 0, 0.2],
        dir2: [0, 1, -0.2],
        color: "#34A885",
        fillOpacity: 0.35,
      });
      break;
    }
    case "functiongraph3d": {
      pushEl({
        id: uniqueId("surf", working),
        type: "functiongraph3d",
        zExpr: "sin(x)*cos(y)",
        xRange: [-3, 3],
        yRange: [-3, 3],
        stepsU: 18,
        stepsV: 18,
        color: "#1B5E4B",
      });
      break;
    }
    default: {
      const id = uniqueId("P", working);
      pushEl({
        id,
        type: "point",
        coords: pickNextPointCoords(spec.boundingBox, 0),
        name: id,
        color: "#1B5E4B",
      });
      break;
    }
  }

  const mainEl = added[added.length - 1];
  const helperNote =
    helpers.length > 0 && mainEl
      ? `Added ${mainEl.id} (with ${helpers.join(", ")})`
      : mainEl
      ? `Added ${mainEl.id}`
      : null;
  return { added, helperNote };
}

export const JsxGraphStudioModal: React.FC<JsxGraphStudioModalProps> = ({
  open,
  onClose,
  initialSpec,
  initialAltText,
  initialCaption,
  initialTab = "graph",
  allowSaveToQuestionBank = false,
  onSave,
  onQuestionSaved,
}) => {
  const defaultSpec = initialSpec ?? NCERT_JSXGRAPH_PRESETS[5].spec;
  const [studioTab, setStudioTab] = useState<"graph" | "question">(initialTab);
  const [spec, setSpec] = useState<JsxGraphSpec>(defaultSpec);
  const [altText, setAltText] = useState(initialAltText ?? defaultSpec.title);
  const [caption, setCaption] = useState(initialCaption ?? "");
  const [tierFilter, setTierFilter] = useState<string>("all");
  const [previewMode, setPreviewMode] = useState<JsxGraphDisplayMode>("interactive");
  const [selectedElIndex, setSelectedElIndex] = useState<number>(0);
  const [showBoardSettings, setShowBoardSettings] = useState(false);
  const [showJsonEditor, setShowJsonEditor] = useState(false);
  const [jsonText, setJsonText] = useState("");
  const [jsonError, setJsonError] = useState<string | null>(null);

  // Auto-grading builder state
  const [newCheckKind, setNewCheckKind] = useState<JsxGraphGradingCheck["kind"]>("point_near");

  // Teacher Question Authoring fields
  const [qGrade, setQGrade] = useState(10);
  const [qSubject, setQSubject] = useState("MATH");
  const [qType, setQType] = useState<"mcq_single" | "short_answer" | "numerical">("mcq_single");
  const [qDifficulty, setQDifficulty] = useState<"easy" | "medium" | "hard">("medium");
  const [qMarks, setQMarks] = useState(2);
  const [qStem, setQStem] = useState("");
  const [qOptions, setQOptions] = useState(["", "", "", ""]);
  const [qCorrectIdx, setQCorrectIdx] = useState(0);
  const [qAnswerKey, setQAnswerKey] = useState("");
  const [qExplanation, setQExplanation] = useState("");
  const [qInteractiveInQuiz, setQInteractiveInQuiz] = useState(true);
  const [qSaving, setQSaving] = useState(false);
  const [qStatus, setQStatus] = useState<string | null>(null);

  const boardRef = useRef<JsxGraphBoardHandle | null>(null);
  const [syncNotice, setSyncNotice] = useState<string | null>(null);
  const [drawTool, setDrawTool] = useState<JsxGraphDrawTool>("select");
  const [snapToHalf, setSnapToHalf] = useState(true);
  const [traceIds, setTraceIds] = useState<string[]>([]);
  const [anglePickIds, setAnglePickIds] = useState<string[]>([]);
  const [circleCenterId, setCircleCenterId] = useState<string | null>(null);

  const switchDrawTool = (tool: JsxGraphDrawTool) => {
    setDrawTool(tool);
    if (tool !== "trace") setTraceIds([]);
    if (tool !== "angle") setAnglePickIds([]);
    if (tool !== "circle") setCircleCenterId(null);
    if (tool !== "select" && showJsonEditor) setShowJsonEditor(false);
    if (tool !== "select" && previewMode === "print") setPreviewMode("interactive");
  };

  const handleBoardCanvasClick = (info: JsxGraphCanvasClickInfo) => {
    if (drawTool === "select") return;
    if (spec.mode !== "2d") return;

    const working: JsxGraphElementSpec[] = [...spec.elements];
    const added: JsxGraphElementSpec[] = [];

    const resolvePoint = (fallbackColor = "#be123c"): string => {
      if (info.nearestPointId && working.some((e) => e.id === info.nearestPointId)) {
        return info.nearestPointId;
      }
      const newId = uniqueId("P", working);
      const pt: JsxGraphElementSpec = {
        id: newId,
        type: "point",
        coords: [info.x, info.y],
        name: newId,
        fixed: false,
        snapToGrid: snapToHalf,
        color: fallbackColor,
        size: 4,
      };
      working.push(pt);
      added.push(pt);
      return newId;
    };

    if (drawTool === "point") {
      const ptId = resolvePoint("#be123c");
      if (added.length > 0) {
        const nextElements = [...spec.elements, ...added];
        setSpec({ ...spec, elements: nextElements });
        setSelectedElIndex(nextElements.length - 1);
        setSyncNotice(`Plotted ${ptId} at (${info.x}, ${info.y})`);
        window.setTimeout(() => setSyncNotice(null), 1800);
      }
      return;
    }

    if (drawTool === "trace") {
      const ptId = resolvePoint("#1B5E4B");
      const prevPtId = traceIds[traceIds.length - 1];
      if (prevPtId && prevPtId !== ptId) {
        const segId = uniqueId("seg", working);
        const seg: JsxGraphElementSpec = {
          id: segId,
          type: "segment",
          from: prevPtId,
          to: ptId,
          name: "",
          color: "#1B5E4B",
          strokeWidth: 2.4,
        };
        working.push(seg);
        added.push(seg);
      }
      const nextTrace = prevPtId === ptId ? traceIds : [...traceIds, ptId];
      setTraceIds(nextTrace);
      if (added.length > 0) {
        const nextElements = [...spec.elements, ...added];
        setSpec({ ...spec, elements: nextElements });
        setSelectedElIndex(nextElements.length - 1);
      }
      setSyncNotice(`Traced: ${nextTrace.join(" → ")}`);
      return;
    }

    if (drawTool === "angle") {
      const ptId = resolvePoint("#d97706");
      if (anglePickIds.includes(ptId)) return;
      const nextPicks = [...anglePickIds, ptId];
      if (nextPicks.length < 3) {
        if (added.length > 0) {
          setSpec({ ...spec, elements: [...spec.elements, ...added] });
        }
        setAnglePickIds(nextPicks);
        setSyncNotice(
          nextPicks.length === 1
            ? `Angle: ${nextPicks[0]} picked — click vertex (2/3)`
            : `Angle: ${nextPicks[0]} → vertex ${nextPicks[1]} — move & click 2nd arm (3/3)`
        );
        return;
      }
      const angId = uniqueId("ang", working);
      const angEl: JsxGraphElementSpec = {
        id: angId,
        type: "angle",
        points: [nextPicks[0], nextPicks[1], nextPicks[2]],
        name: "θ",
        radius: 0.9,
        color: "#d97706",
        showValue: true,
        angleMode: "inner",
      };
      added.push(angEl);
      const nextElements = [...spec.elements, ...added];
      setSpec({ ...spec, elements: nextElements });
      setSelectedElIndex(nextElements.length - 1);
      setAnglePickIds([]);
      setSyncNotice(`Added angle ${angId} at vertex ${nextPicks[1]}`);
      window.setTimeout(() => setSyncNotice(null), 2400);
      return;
    }

    if (drawTool === "circle") {
      if (!circleCenterId) {
        const centerId = resolvePoint("#1B5E4B");
        if (added.length > 0) {
          setSpec({ ...spec, elements: [...spec.elements, ...added] });
        }
        setCircleCenterId(centerId);
        setSyncNotice(`Circle center: ${centerId} — move across diagram & click to set radius`);
        return;
      }
      const centerEl = working.find((e) => e.id === circleCenterId && e.type === "point");
      const snap = boardRef.current?.getStateSnapshot();
      const liveCenter = snap?.[circleCenterId];
      const cx =
        typeof liveCenter?.x === "number"
          ? liveCenter.x
          : centerEl?.type === "point" && typeof centerEl.coords[0] === "number"
          ? centerEl.coords[0]
          : 0;
      const cy =
        typeof liveCenter?.y === "number"
          ? liveCenter.y
          : centerEl?.type === "point" && typeof centerEl.coords[1] === "number"
          ? centerEl.coords[1]
          : 0;
      const circId = uniqueId("circ", working);
      const usePointRadius =
        Boolean(info.nearestPointId) && info.nearestPointId !== circleCenterId;
      const dist = Math.max(0.25, Math.round(Math.hypot(info.x - cx, info.y - cy) * 100) / 100);
      const circEl: JsxGraphElementSpec = {
        id: circId,
        type: "circle",
        center: circleCenterId,
        radius: usePointRadius && info.nearestPointId ? info.nearestPointId : dist,
        color: "#1B5E4B",
        fillColor: "#dcfce7",
        fillOpacity: 0.2,
      };
      const nextElements = [...spec.elements, circEl];
      setSpec({ ...spec, elements: nextElements });
      setSelectedElIndex(nextElements.length - 1);
      setCircleCenterId(null);
      setSyncNotice(
        usePointRadius && info.nearestPointId
          ? `Added circle ${circId} centered at ${circleCenterId} through ${info.nearestPointId}`
          : `Added circle ${circId} centered at ${circleCenterId} (r = ${dist})`
      );
      window.setTimeout(() => setSyncNotice(null), 2400);
    }
  };

  const handleQuickCircleAtPoint = (pointId: string) => {
    const circId = uniqueId("circ", spec.elements);
    const [xMin, , xMax] = spec.boundingBox;
    const defaultR = Math.round(Math.max(1, Math.min(2.5, (xMax - xMin) * 0.18)) * 100) / 100;
    const circEl: JsxGraphElementSpec = {
      id: circId,
      type: "circle",
      center: pointId,
      radius: defaultR,
      color: "#1B5E4B",
      fillColor: "#dcfce7",
      fillOpacity: 0.2,
    };
    const nextElements = [...spec.elements, circEl];
    setSpec({ ...spec, elements: nextElements });
    setSelectedElIndex(nextElements.length - 1);
    setCircleCenterId(null);
    setSyncNotice(`Added circle ${circId} centered at ${pointId} (r = ${defaultR})`);
    window.setTimeout(() => setSyncNotice(null), 2400);
  };

  const handleCloseTracePolygon = () => {
    const uniqueVerts = traceIds.filter((id, i) => traceIds.indexOf(id) === i);
    if (uniqueVerts.length < 3) return;
    const working: JsxGraphElementSpec[] = [...spec.elements];
    const polyId = uniqueId("poly", working);
    const poly: JsxGraphElementSpec = {
      id: polyId,
      type: "polygon",
      vertices: uniqueVerts,
      fillColor: "#dcfce7",
      fillOpacity: 0.35,
      strokeColor: "#1B5E4B",
    };
    const nextElements = [...spec.elements, poly];
    setSpec({ ...spec, elements: nextElements });
    setSelectedElIndex(nextElements.length - 1);
    setTraceIds([]);
    setDrawTool("select");
    setSyncNotice(`Closed traced polygon (${uniqueVerts.join("–")})`);
    window.setTimeout(() => setSyncNotice(null), 2400);
  };

  const handleQuickAngleFromLastPoints = () => {
    const pts = spec.elements.filter((e) => e.type === "point");
    if (pts.length < 3) return;
    const [p1, v, p2] = pts.slice(-3);
    const angId = uniqueId("ang", spec.elements);
    const angEl: JsxGraphElementSpec = {
      id: angId,
      type: "angle",
      points: [p1.id, v.id, p2.id],
      name: "θ",
      radius: 0.9,
      color: "#d97706",
      showValue: true,
      angleMode: "inner",
    };
    const nextElements = [...spec.elements, angEl];
    setSpec({ ...spec, elements: nextElements });
    setSelectedElIndex(nextElements.length - 1);
    setAnglePickIds([]);
    setSyncNotice(`Added angle ${angId} at vertex ${v.id}`);
    window.setTimeout(() => setSyncNotice(null), 2400);
  };

  React.useEffect(() => {
    if (!open) return;
    const next = JSON.parse(JSON.stringify(initialSpec ?? NCERT_JSXGRAPH_PRESETS[5].spec)) as JsxGraphSpec;
    setStudioTab(initialTab);
    setSpec(next);
    setAltText(initialAltText ?? next.title);
    setCaption(initialCaption ?? "");
    setSelectedElIndex(0);
    setShowJsonEditor(false);
    setJsonText(JSON.stringify(next, null, 2));
    setJsonError(null);
    setPreviewMode("interactive");
    setQStatus(null);
    setSyncNotice(null);
    setDrawTool("select");
    setTraceIds([]);
    setAnglePickIds([]);
    setCircleCenterId(null);
    if (!qStem) {
      setQSubject(next.subject === "physics" ? "PHY" : next.subject === "chemistry" ? "CHEM" : "MATH");
    }
  }, [open, initialSpec, initialAltText, initialCaption, initialTab]);

  // Keep JSON Spec textarea in sync when user loads a preset, switches Blank 2D/3D, or adds elements while JSON editor is open
  React.useEffect(() => {
    if (showJsonEditor && !jsonError) {
      setJsonText(JSON.stringify(spec, null, 2));
    }
  }, [spec, showJsonEditor]);

  const applyLiveBoardSnapshotToSpec = (baseSpec: JsxGraphSpec): { nextSpec: JsxGraphSpec; changed: number } => {
    const snap = boardRef.current?.getStateSnapshot();
    if (!snap) return { nextSpec: baseSpec, changed: 0 };
    let changed = 0;
    const round2 = (n: number) => Math.round(n * 100) / 100;
    const nextElements = baseSpec.elements.map((el) => {
      const live = snap[el.id];
      if (!live) return el;
      if (el.type === "slider" && typeof live.value === "number" && Number.isFinite(live.value)) {
        const clamped = Math.max(el.range[0], Math.min(el.range[2], round2(live.value)));
        if (Math.abs(clamped - el.range[1]) > 1e-4) {
          changed += 1;
          return { ...el, range: [el.range[0], clamped, el.range[2]] as [number, number, number] };
        }
      }
      if (
        el.type === "point" &&
        !el.fixed &&
        typeof el.coords[0] === "number" &&
        typeof el.coords[1] === "number" &&
        typeof live.x === "number" &&
        typeof live.y === "number"
      ) {
        const nx = round2(live.x);
        const ny = round2(live.y);
        if (Math.abs(nx - el.coords[0]) > 1e-4 || Math.abs(ny - el.coords[1]) > 1e-4) {
          changed += 1;
          return { ...el, coords: [nx, ny] as [number, number] };
        }
      }
      return el;
    });
    if (changed === 0) return { nextSpec: baseSpec, changed: 0 };
    return { nextSpec: { ...baseSpec, elements: nextElements }, changed };
  };

  const handleSyncFromBoard = () => {
    const { nextSpec, changed } = applyLiveBoardSnapshotToSpec(spec);
    if (changed > 0) {
      setSpec(nextSpec);
      setJsonText(JSON.stringify(nextSpec, null, 2));
      setSyncNotice(`Synced ${changed} dragged element${changed === 1 ? "" : "s"}.`);
    } else {
      setSyncNotice("Positions already match.");
    }
    window.setTimeout(() => setSyncNotice(null), 2000);
  };

  const filteredPresets = useMemo(() => {
    if (tierFilter === "all") return NCERT_JSXGRAPH_PRESETS;
    return NCERT_JSXGRAPH_PRESETS.filter((p) => p.tier === tierFilter);
  }, [tierFilter]);

  const pointElements = useMemo(
    () => spec.elements.filter((e) => e.type === "point"),
    [spec.elements]
  );
  const sliderElements = useMemo(
    () => spec.elements.filter((e) => e.type === "slider"),
    [spec.elements]
  );
  const curveElements = useMemo(
    () => spec.elements.filter((e) => e.type === "functiongraph"),
    [spec.elements]
  );

  const selectedEl = spec.elements[selectedElIndex] ?? null;

  const answerOnlyCount = useMemo(
    () => spec.elements.filter((e) => "answer_only" in e && Boolean(e.answer_only)).length,
    [spec.elements]
  );

  const updateSelectedEl = (patch: Partial<JsxGraphElementSpec>) => {
    setSpec((prev) => {
      const nextEls = prev.elements.map((el, i) =>
        i === selectedElIndex ? ({ ...el, ...patch } as JsxGraphElementSpec) : el
      );
      return { ...prev, elements: nextEls };
    });
  };

  const handleLoadSpec = (nextSpec: JsxGraphSpec) => {
    const cloned = JSON.parse(JSON.stringify(nextSpec)) as JsxGraphSpec;
    setSpec(cloned);
    setAltText(cloned.title);
    setSelectedElIndex(0);
    setJsonText(JSON.stringify(cloned, null, 2));
    setJsonError(null);
    setDrawTool("select");
    setTraceIds([]);
    setAnglePickIds([]);
    setCircleCenterId(null);
  };

  const handleAddElement = (kind: string) => {
    // When clicking "Angle" on a 2D diagram that already has plotted points,
    // activate interactive Angle placement right on the plotted diagram.
    if (
      kind === "angle" &&
      spec.mode === "2d" &&
      spec.elements.some((e) => e.type === "point")
    ) {
      switchDrawTool("angle");
      setSyncNotice("Angle tool active — click 3 points (1st arm → vertex → 2nd arm)");
      return;
    }
    // When clicking "Circle" on a 2D diagram that already has plotted points,
    // switch into interactive Circle mode (pre-locking the currently selected point if it's a point!).
    if (
      kind === "circle" &&
      spec.mode === "2d" &&
      spec.elements.some((e) => e.type === "point")
    ) {
      const selPt =
        selectedEl && selectedEl.type === "point" ? selectedEl.id : null;
      switchDrawTool("circle");
      if (selPt) {
        setCircleCenterId(selPt);
        setSyncNotice(`Circle center: ${selPt} — move across diagram & click to set radius`);
      } else {
        setSyncNotice("Circle tool active — click a point for the center, then click to set radius");
      }
      return;
    }
    const is3dEl =
      kind === "point3d" ||
      kind === "sphere3d" ||
      kind === "plane3d" ||
      kind === "functiongraph3d";
    const { added, helperNote } = buildElementsToAdd(
      kind,
      spec,
      selectedEl?.type === "point" ? selectedEl.id : undefined
    );
    if (added.length === 0) return;

    const nextMode = is3dEl ? "3d" : spec.mode;
    const needsWide3dBox =
      is3dEl &&
      (spec.boundingBox[0] > -6 ||
        spec.boundingBox[1] < 6.5 ||
        spec.boundingBox[2] < 6 ||
        spec.boundingBox[3] > -4);

    const nextElements = [...spec.elements, ...added];
    const nextSpec: JsxGraphSpec = {
      ...spec,
      mode: nextMode,
      axis: is3dEl ? false : spec.axis,
      grid: is3dEl ? false : spec.grid,
      boundingBox: needsWide3dBox ? [-8, 8, 8, -8] : spec.boundingBox,
      view3dBounds:
        is3dEl && !spec.view3dBounds
          ? { xRange: [-4, 4], yRange: [-4, 4], zRange: [-4, 4], az: 1.0, el: 0.5 }
          : spec.view3dBounds,
      elements: nextElements,
    };

    setSpec(nextSpec);
    setSelectedElIndex(nextElements.length - 1);
    if (helperNote) {
      setSyncNotice(helperNote);
      window.setTimeout(() => setSyncNotice(null), 2400);
    }
  };

  const handleRemoveSelected = () => {
    setSpec((prev) => ({
      ...prev,
      elements: prev.elements.filter((_, i) => i !== selectedElIndex),
    }));
    setSelectedElIndex((i) => Math.max(0, i - 1));
  };

  const handleApplyJson = () => {
    try {
      const parsed = JSON.parse(jsonText) as JsxGraphSpec;
      if (!parsed || !Array.isArray(parsed.elements) || !Array.isArray(parsed.boundingBox)) {
        setJsonError("Spec must include boundingBox [xMin,yMax,xMax,yMin] and elements[].");
        return;
      }
      const prevTitle = spec.title;
      setSpec(parsed);
      if (parsed.title && (!altText.trim() || altText.trim() === prevTitle)) {
        setAltText(parsed.title);
      }
      setJsonError(null);
      setShowJsonEditor(false);
    } catch (err) {
      setJsonError(err instanceof Error ? err.message : "Invalid JSON");
    }
  };

  const handleAddCheck = () => {
    const p1 = pointElements[0]?.id ?? "P1";
    const p2 = pointElements[1]?.id ?? p1;
    const p3 = pointElements[2]?.id ?? p2;
    const s1 = sliderElements[0]?.id ?? "s1";
    const id = `chk_${Date.now()}`;
    let newCheck: JsxGraphGradingCheck;
    switch (newCheckKind) {
      case "slider_value":
        newCheck = { id, label: `Set ${s1} to 2`, kind: "slider_value", elementId: s1, target: 2, tolerance: 0.2 };
        break;
      case "distance_between":
        newCheck = { id, label: `Distance ${p1}–${p2} = 3`, kind: "distance_between", fromId: p1, toId: p2, target: 3, tolerance: 0.25 };
        break;
      case "angle_deg":
        newCheck = { id, label: `Angle ${p1}${p2}${p3} = 90°`, kind: "angle_deg", points: [p1, p2, p3], targetDeg: 90, toleranceDeg: 3 };
        break;
      case "point_on_function":
        newCheck = { id, label: `Place ${p1} on y = x`, kind: "point_on_function", elementId: p1, expr: "x", tolerance: 0.25 };
        break;
      default:
        newCheck = { id, label: `Place ${p1} near (2, 1)`, kind: "point_near", elementId: p1, target: [2, 1], tolerance: 0.4 };
    }
    setSpec((prev) => ({
      ...prev,
      grading_checks: [...(prev.grading_checks ?? []), newCheck],
    }));
  };

  const updateCheck = (idx: number, patch: Partial<JsxGraphGradingCheck>) => {
    setSpec((prev) => ({
      ...prev,
      grading_checks: (prev.grading_checks ?? []).map((c, i) =>
        i === idx ? ({ ...c, ...patch } as JsxGraphGradingCheck) : c
      ),
    }));
  };

  const captureDualSvgs = () => {
    const fallbackSvg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 260"><text x="20" y="130" font-size="14">${spec.title}</text></svg>`;
    const dual = boardRef.current?.exportQuestionAndSolutionSvgs();
    const questionSvg = dual?.questionSvg || fallbackSvg;
    const solutionSvg = dual?.solutionSvg || questionSvg;
    return { questionSvg, solutionSvg };
  };

  const handleSave = () => {
    const { nextSpec } = applyLiveBoardSnapshotToSpec(spec);
    const { questionSvg, solutionSvg } = captureDualSvgs();
    onSave({
      spec: nextSpec,
      questionSvg,
      solutionSvg,
      altText: altText.trim() || nextSpec.title,
      caption: caption.trim() || undefined,
      interactiveInQuiz: qInteractiveInQuiz,
    });
    onClose();
  };

  const handleSaveToQuestionBank = async () => {
    if (!qStem.trim()) {
      setQStatus("Please enter a Question Stem first.");
      return;
    }
    setQSaving(true);
    setQStatus(null);
    try {
      const { nextSpec } = applyLiveBoardSnapshotToSpec(spec);
      const { questionSvg, solutionSvg } = captureDualSvgs();
      const diagram: JsxGraphDiagramSpec = {
        kind: "jsxgraph",
        subject: nextSpec.subject,
        diagram_version: 1,
        alt_text: altText.trim() || nextSpec.title,
        caption: caption.trim() || null,
        jsxgraph_spec: nextSpec,
        question_svg: questionSvg,
        solution_svg: solutionSvg,
        interactive_in_quiz: qInteractiveInQuiz,
      };
      const cleanOptions =
        qType === "mcq_single"
          ? qOptions.map((o, i) => o.trim() || `Option ${String.fromCharCode(65 + i)}`)
          : [];
      const payload: QuestionPayload = {
        grade_level: qGrade,
        subject_code: qSubject,
        question_type: qType,
        difficulty: qDifficulty,
        blooms_level: "apply",
        language_code: "en",
        marks: qMarks,
        stem: qStem.trim(),
        options: cleanOptions,
        correct_option_indices: qType === "mcq_single" ? [qCorrectIdx] : [],
        answer_key:
          qType === "mcq_single"
            ? cleanOptions[qCorrectIdx] ?? qAnswerKey.trim()
            : qAnswerKey.trim() || "See solution diagram",
        rubric_keywords: [],
        explanation: qExplanation.trim() || null,
        numerical_answer:
          qType === "numerical" && Number.isFinite(Number(qAnswerKey))
            ? Number(qAnswerKey)
            : null,
        numerical_tolerance: qType === "numerical" ? 0.05 : null,
        diagram,
      };
      await tauriApi.upsertQuestion(payload);
      setQStatus("Saved question & interactive graph to Question Bank!");
      onQuestionSaved?.(qStem.trim());
    } catch (err) {
      setQStatus(`Save failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setQSaving(false);
    }
  };

  const exprValidation = useMemo(() => {
    if (!selectedEl) return null;
    if (selectedEl.type === "functiongraph") return compileMathExpr(selectedEl.expr);
    if (selectedEl.type === "functiongraph3d") return compileMathExpr(selectedEl.zExpr);
    if (selectedEl.type === "curve") {
      const a = compileMathExpr(selectedEl.xExpr);
      return a.ok ? compileMathExpr(selectedEl.yExpr) : a;
    }
    if (selectedEl.type === "slopefield" || selectedEl.type === "vectorfield") {
      return compileMathExpr(selectedEl.dyExpr);
    }
    return null;
  }, [selectedEl]);

  const parseScalarInput = (raw: string): number | string => {
    const t = raw.trim();
    if (t !== "" && /^-?\d+(\.\d+)?$/.test(t)) return Number(t);
    return t;
  };

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title="JSXGraph Question & Graph Studio"
      subtitle="Build custom 2D/3D graphs from scratch or presets, mark Answer-only layers, set auto-grading & save directly to Question Bank"
      maxWidthClass="sm:max-w-[96vw]"
      zIndexClass="z-[65]"
      footer={
        <div className="flex w-full flex-wrap items-center justify-between gap-2">
          <div className="flex flex-1 flex-wrap items-center gap-2 text-xs">
            <input
              value={altText}
              onChange={(e) => setAltText(e.target.value)}
              placeholder="Alt text (accessibility)..."
              className="h-8 min-w-[160px] flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
            <input
              value={caption}
              onChange={(e) => setCaption(e.target.value)}
              placeholder="Caption (optional)..."
              className="h-8 w-44 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              Cancel
            </button>
            {allowSaveToQuestionBank && (
              <button
                type="button"
                disabled={qSaving}
                onClick={() => {
                  if (studioTab !== "question") {
                    setStudioTab("question");
                  } else {
                    void handleSaveToQuestionBank();
                  }
                }}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--accent-primary)] bg-[var(--accent-subtle)] px-3 text-xs font-semibold text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white disabled:opacity-50"
              >
                <FileQuestion className="h-3.5 w-3.5" />
                {studioTab === "question"
                  ? qSaving
                    ? "Saving..."
                    : "Save to Question Bank"
                  : "Author Question..."}
              </button>
            )}
            <button
              type="button"
              onClick={handleSave}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-semibold text-white hover:bg-[var(--accent-primary-hover)]"
            >
              <Save className="h-3.5 w-3.5" />
              Save Graph
            </button>
          </div>
        </div>
      }
    >
      <div className="space-y-3">
        {/* Studio Mode Tabs */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-2">
          <div className="inline-flex rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 text-xs">
            <button
              type="button"
              onClick={() => setStudioTab("graph")}
              className={`inline-flex items-center gap-1.5 rounded px-3 py-1 font-medium transition ${
                studioTab === "graph"
                  ? "bg-[var(--accent-primary)] text-white"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <Compass className="h-3.5 w-3.5" /> 1. Graph Builder ({spec.elements.length} elements)
            </button>
            <button
              type="button"
              onClick={() => setStudioTab("question")}
              className={`inline-flex items-center gap-1.5 rounded px-3 py-1 font-medium transition ${
                studioTab === "question"
                  ? "bg-[var(--accent-primary)] text-white"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <FileQuestion className="h-3.5 w-3.5" /> 2. Write Question &amp; Answer
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-xs">
            <button
              type="button"
              onClick={() => handleLoadSpec(BLANK_2D_SPEC)}
              className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
            >
              <FilePlus2 className="h-3 w-3 text-[var(--accent-primary)]" /> Blank 2D
            </button>
            <button
              type="button"
              onClick={() => handleLoadSpec(BLANK_3D_SPEC)}
              className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
            >
              <FilePlus2 className="h-3 w-3 text-[var(--accent-primary)]" /> Blank 3D
            </button>
          </div>
        </div>

        {/* Tab 1: Full Graph Builder */}
        {studioTab === "graph" ? (
          <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
            {/* Left Pane: Presets & Add Elements */}
            <div className="flex max-h-[60vh] min-w-0 flex-col gap-2 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 md:col-span-3">
              <div className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Add Element to Canvas
              </div>
              <div className="grid grid-cols-2 gap-1">
                <button
                  type="button"
                  onClick={() => switchDrawTool(drawTool === "trace" ? "select" : "trace")}
                  className={`col-span-2 inline-flex items-center justify-center gap-1.5 rounded border px-2 py-1 text-[10px] font-semibold transition ${
                    drawTool === "trace"
                      ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                      : "border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
                  }`}
                >
                  <Spline className="h-3 w-3" /> Trace Points on Diagram
                </button>
                {[
                  ["slider", "Slider"],
                  ["point", "Point"],
                  ["functiongraph", "f(x) Plot"],
                  ["curve", "Parametric"],
                  ["segment", "Segment"],
                  ["line", "Line"],
                  ["circle", "Circle"],
                  ["polygon", "Polygon"],
                  ["angle", "Angle"],
                  ["integral", "Integral"],
                  ["riemannsum", "Riemann"],
                  ["slopefield", "Slope Field"],
                  ["text", "KaTeX Text"],
                  ["point3d", "3D Point"],
                  ["sphere3d", "3D Sphere"],
                  ["plane3d", "3D Plane"],
                  ["functiongraph3d", "3D Surface"],
                ].map(([kind, label]) => (
                  <button
                    key={kind}
                    type="button"
                    onClick={() => handleAddElement(kind)}
                    className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[10px] font-medium hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                  >
                    <Plus className="h-2.5 w-2.5 text-[var(--accent-primary)]" /> {label}
                  </button>
                ))}
              </div>

              <div className="mt-2 border-t border-[var(--border-subtle)] pt-2">
                <div className="mb-1.5 flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                  <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  NCERT Presets ({NCERT_JSXGRAPH_PRESETS.length})
                </div>
                <div className="mb-1.5 flex flex-wrap gap-1">
                  {PRESET_TIERS.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      onClick={() => setTierFilter(t.id)}
                      className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                        tierFilter === t.id
                          ? "bg-[var(--accent-primary)] text-white"
                          : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      {t.label}
                    </button>
                  ))}
                </div>
                <div className="space-y-1">
                  {filteredPresets.map((p) => (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => handleLoadSpec(p.spec)}
                      className="w-full rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-left transition hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                    >
                      <div className="flex items-center justify-between gap-1 text-[11px] font-semibold text-[var(--text-primary)]">
                        <span className="truncate">{p.spec.title}</span>
                        <span className="rounded bg-[var(--bg-canvas)] px-1 text-[9px] uppercase text-[var(--text-muted)]">
                          {p.spec.mode}
                        </span>
                      </div>
                      <div className="truncate text-[10px] text-[var(--text-muted)]">
                        {p.shortDesc}
                      </div>
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {/* Center Stage */}
            <div className="flex min-w-0 flex-col gap-2 md:col-span-6">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="inline-flex rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5 text-[11px]">
                  {(
                    [
                      { id: "interactive", label: "Interactive Edit", Icon: Compass },
                      { id: "question", label: "Question Preview", Icon: EyeOff },
                      { id: "solution", label: "Solution Preview", Icon: Eye },
                      { id: "print", label: "Print B&W", Icon: Printer },
                    ] as const
                  ).map(({ id, label, Icon }) => (
                    <button
                      key={id}
                      type="button"
                      onClick={() => setPreviewMode(id)}
                      className={`inline-flex items-center gap-1 rounded px-2 py-1 font-medium ${
                        previewMode === id
                          ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                          : "text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      <Icon className="h-3 w-3" /> {label}
                    </button>
                  ))}
                </div>

                <button
                  type="button"
                  onClick={() => {
                    const { nextSpec } = applyLiveBoardSnapshotToSpec(spec);
                    if (nextSpec !== spec) setSpec(nextSpec);
                    setJsonText(JSON.stringify(nextSpec, null, 2));
                    setJsonError(null);
                    setShowJsonEditor((v) => !v);
                  }}
                  className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Code2 className="h-3 w-3" /> {showJsonEditor ? "Hide JSON" : "JSON Spec"}
                </button>
              </div>

              {!showJsonEditor && spec.mode === "2d" && (
                <div className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5 text-[11px]">
                  <div className="inline-flex flex-wrap items-center gap-1">
                    {(
                      [
                        { id: "select", label: "Select / Drag", Icon: MousePointer2 },
                        { id: "point", label: "Plot Point", Icon: CircleDot },
                        { id: "trace", label: "Trace Path", Icon: Spline },
                        { id: "circle", label: "Circle", Icon: Circle },
                        { id: "angle", label: "Angle (3 Clicks)", Icon: Compass },
                      ] as const
                    ).map(({ id, label, Icon }) => (
                      <button
                        key={id}
                        type="button"
                        onClick={() => switchDrawTool(id)}
                        className={`inline-flex h-6 items-center gap-1 rounded px-2 text-[10px] font-semibold transition ${
                          drawTool === id
                            ? "bg-[var(--accent-primary)] text-white"
                            : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <Icon className="h-3 w-3" /> {label}
                      </button>
                    ))}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {drawTool !== "select" && (
                      <label className="flex cursor-pointer items-center gap-1 text-[10px] text-[var(--text-secondary)]">
                        <input
                          type="checkbox"
                          checked={snapToHalf}
                          onChange={(e) => setSnapToHalf(e.target.checked)}
                          className="h-3 w-3 accent-[var(--accent-primary)]"
                        />
                        Snap 0.5
                      </label>
                    )}
                    {drawTool === "trace" && traceIds.length >= 3 && (
                      <button
                        type="button"
                        onClick={handleCloseTracePolygon}
                        className="h-6 rounded bg-emerald-600 px-2 text-[10px] font-semibold text-white hover:bg-emerald-700"
                      >
                        Close Polygon
                      </button>
                    )}
                    {drawTool === "trace" && traceIds.length > 0 && (
                      <button
                        type="button"
                        onClick={() => switchDrawTool("select")}
                        className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-[10px] font-medium hover:bg-[var(--bg-hover)]"
                      >
                        Finish Trace
                      </button>
                    )}
                    {drawTool === "angle" && pointElements.length >= 3 && (
                      <button
                        type="button"
                        onClick={handleQuickAngleFromLastPoints}
                        className="h-6 rounded border border-amber-400 bg-amber-50 px-2 text-[10px] font-semibold text-amber-800 hover:bg-amber-100"
                      >
                        Quick Angle
                      </button>
                    )}
                    {drawTool === "circle" && (circleCenterId || pointElements.length > 0) && (
                      <button
                        type="button"
                        onClick={() =>
                          handleQuickCircleAtPoint(
                            circleCenterId ??
                              (selectedEl?.type === "point"
                                ? selectedEl.id
                                : pointElements[pointElements.length - 1].id)
                          )
                        }
                        className="h-6 rounded border border-[var(--accent-primary)]/50 bg-[var(--accent-subtle)] px-2 text-[10px] font-semibold text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
                      >
                        Quick Circle at{" "}
                        {circleCenterId ??
                          (selectedEl?.type === "point"
                            ? selectedEl.id
                            : pointElements[pointElements.length - 1].id)}
                      </button>
                    )}
                  </div>
                </div>
              )}

              {!showJsonEditor && drawTool !== "select" && (
                <div
                  className={`rounded-[var(--radius-sm)] border px-2.5 py-1 text-[11px] font-medium ${
                    drawTool === "angle"
                      ? "border-amber-300 bg-amber-50 text-amber-900"
                      : "border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                  }`}
                >
                  {drawTool === "point" &&
                    "Plot Point: click anywhere on the diagram to drop a point (snaps to existing points)."}
                  {drawTool === "trace" &&
                    (traceIds.length === 0
                      ? "Trace Path: click the starting point on the diagram."
                      : `Trace Path (${traceIds.join(" → ")}): click next point to connect a segment.`)}
                  {drawTool === "circle" &&
                    (!circleCenterId
                      ? "Circle tool: click the center point on the diagram (1/2)."
                      : `Circle center ${circleCenterId} selected — move across diagram to preview radius, click to place (2/2).`)}
                  {drawTool === "angle" &&
                    (anglePickIds.length === 0
                      ? "Angle tool: click 1st arm point on the diagram (1/3)."
                      : anglePickIds.length === 1
                      ? `Angle tool: ${anglePickIds[0]} selected — click the vertex corner (2/3).`
                      : `Angle tool: ${anglePickIds[0]} → ${anglePickIds[1]} — move across diagram to preview θ, click 2nd arm (3/3).`)}
                </div>
              )}

              {!showJsonEditor && (previewMode === "question" || previewMode === "solution") && (
                <div
                  className={`rounded-[var(--radius-sm)] border px-2.5 py-1.5 text-[11px] ${
                    answerOnlyCount > 0
                      ? previewMode === "question"
                        ? "border-amber-300 bg-amber-50 text-amber-900"
                        : "border-emerald-300 bg-emerald-50 text-emerald-800"
                      : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-[var(--text-secondary)]"
                  }`}
                >
                  {answerOnlyCount > 0
                    ? previewMode === "question"
                      ? `Question Preview: hiding ${answerOnlyCount} answer-only element${answerOnlyCount === 1 ? "" : "s"}.`
                      : `Solution Preview: revealing ${answerOnlyCount} answer-only element${answerOnlyCount === 1 ? "" : "s"} in emerald.`
                    : 'No elements are marked Answer-only yet — Question and Solution previews match. Select an element in Scene Inspector and check "Answer-only".'}
                </div>
              )}

              {showJsonEditor ? (
                <div className="flex flex-col gap-2">
                  <textarea
                    value={jsonText}
                    onChange={(e) => setJsonText(e.target.value)}
                    rows={16}
                    className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-3 font-mono text-[11px]"
                  />
                  {jsonError && <p className="text-xs text-rose-600">{jsonError}</p>}
                  <div className="flex justify-end">
                    <button
                      type="button"
                      onClick={handleApplyJson}
                      className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-semibold text-white hover:bg-[var(--accent-primary-hover)]"
                    >
                      Apply JSON Spec
                    </button>
                  </div>
                </div>
              ) : (
                <JsxGraphBoard
                  ref={boardRef}
                  spec={spec}
                  displayMode={previewMode}
                  interactive={previewMode !== "print"}
                  showToolbar
                  height={400}
                  drawTool={drawTool}
                  angleDraftIds={anglePickIds}
                  traceDraftIds={traceIds}
                  circleCenterId={circleCenterId}
                  snapStep={snapToHalf ? 0.5 : 0.1}
                  onCanvasClick={handleBoardCanvasClick}
                />
              )}
            </div>

            {/* Right Inspector */}
            <div className="flex max-h-[60vh] min-w-0 flex-col gap-2.5 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 text-xs md:col-span-3">
              <div className="flex flex-wrap items-center justify-between gap-1">
                <span className="font-semibold text-[var(--text-primary)]">Scene Inspector</span>
                <div className="flex items-center gap-1">
                  <button
                    type="button"
                    onClick={handleSyncFromBoard}
                    title="Pull dragged point coordinates and slider values from the live canvas into the inspector"
                    className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] font-medium hover:border-[var(--accent-primary)] hover:bg-[var(--accent-subtle)]"
                  >
                    <RefreshCw className="h-2.5 w-2.5 text-[var(--accent-primary)]" /> Sync
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowBoardSettings((v) => !v)}
                    className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5 text-[10px] font-medium hover:bg-[var(--bg-hover)]"
                  >
                    <Settings2 className="h-3 w-3" /> Board
                  </button>
                </div>
              </div>
              {syncNotice && (
                <div className="rounded bg-[var(--accent-subtle)] px-2 py-1 text-[10px] font-medium text-[var(--accent-primary)]">
                  {syncNotice}
                </div>
              )}

              {showBoardSettings && (
                <div className="space-y-1.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2 text-[11px]">
                  <div className="flex items-center gap-2">
                    <label className="flex items-center gap-1">
                      <input
                        type="checkbox"
                        checked={Boolean(spec.axis)}
                        onChange={(e) => setSpec((p) => ({ ...p, axis: e.target.checked }))}
                      />
                      Axes
                    </label>
                    <label className="flex items-center gap-1">
                      <input
                        type="checkbox"
                        checked={Boolean(spec.grid)}
                        onChange={(e) => setSpec((p) => ({ ...p, grid: e.target.checked }))}
                      />
                      Grid
                    </label>
                    <label className="flex items-center gap-1">
                      <input
                        type="checkbox"
                        checked={Boolean(spec.keepAspectRatio)}
                        onChange={(e) =>
                          setSpec((p) => ({ ...p, keepAspectRatio: e.target.checked }))
                        }
                      />
                      1:1
                    </label>
                  </div>
                  <div className="grid grid-cols-2 gap-1.5">
                    {(["xMin", "yMax", "xMax", "yMin"] as const).map((lbl, i) => (
                      <label key={lbl} className="space-y-0.5">
                        <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                        <input
                          type="number"
                          value={spec.boundingBox[i]}
                          onChange={(e) => {
                            const next = [...spec.boundingBox] as [number, number, number, number];
                            next[i] = Number(e.target.value) || 0;
                            setSpec((p) => ({ ...p, boundingBox: next }));
                          }}
                          className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-[10px]"
                        />
                      </label>
                    ))}
                  </div>
                </div>
              )}

              <input
                value={spec.title}
                onChange={(e) => setSpec((prev) => ({ ...prev, title: e.target.value }))}
                placeholder="Graph title..."
                className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs"
              />

              {/* Element list */}
              <div className="space-y-1">
                <div className="flex items-center justify-between text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                  <span>Elements ({spec.elements.length})</span>
                  {selectedEl && (
                    <button
                      type="button"
                      onClick={handleRemoveSelected}
                      className="inline-flex items-center gap-0.5 text-rose-600 hover:underline"
                    >
                      <Trash2 className="h-3 w-3" /> Delete
                    </button>
                  )}
                </div>
                <div className="max-h-28 space-y-1 overflow-y-auto pr-0.5">
                  {spec.elements.map((el, idx) => (
                    <button
                      key={`${el.id}-${idx}`}
                      type="button"
                      onClick={() => setSelectedElIndex(idx)}
                      className={`flex w-full items-center justify-between rounded px-2 py-1 text-left text-[11px] ${
                        idx === selectedElIndex
                          ? "bg-[var(--accent-subtle)] font-semibold text-[var(--accent-primary)]"
                          : "bg-[var(--bg-surface)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">
                        {el.id}
                        {"answer_only" in el && el.answer_only ? " (ans)" : ""}
                      </span>
                      <span className="text-[9px] uppercase text-[var(--text-muted)]">{el.type}</span>
                    </button>
                  ))}
                  {spec.elements.length === 0 && (
                    <p className="py-2 text-center text-[10px] text-[var(--text-muted)]">
                      Blank canvas — add elements from the left!
                    </p>
                  )}
                </div>
              </div>

              {/* Selected Element Editor */}
              {selectedEl && (
                <div className="space-y-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2">
                  <div className="text-[11px] font-semibold text-[var(--text-primary)]">
                    {selectedEl.id} ({selectedEl.type})
                  </div>

                  {selectedEl.type === "slider" && (
                    <div className="space-y-1.5 text-[11px]">
                      <label className="block space-y-0.5">
                        <span className="text-[10px] text-[var(--text-muted)]">Variable Name</span>
                        <input
                          value={selectedEl.name}
                          onChange={(e) => updateSelectedEl({ name: e.target.value })}
                          className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                        />
                      </label>
                      <div className="grid grid-cols-3 gap-1">
                        {(["Min", "Init", "Max"] as const).map((lbl, i) => (
                          <label key={lbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                            <input
                              type="number"
                              step="any"
                              value={selectedEl.range[i]}
                              onChange={(e) => {
                                const r = [...selectedEl.range] as [number, number, number];
                                r[i] = Number(e.target.value);
                                updateSelectedEl({ range: r });
                              }}
                              className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
                            />
                          </label>
                        ))}
                      </div>
                      <div className="grid grid-cols-2 gap-1">
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Step</span>
                          <input
                            type="number"
                            step="any"
                            value={selectedEl.snapWidth ?? ""}
                            placeholder="0.1"
                            onChange={(e) =>
                              updateSelectedEl({
                                snapWidth: e.target.value === "" ? undefined : Number(e.target.value),
                              })
                            }
                            className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-[10px]"
                          />
                        </label>
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Decimals</span>
                          <input
                            type="number"
                            min={0}
                            max={6}
                            value={selectedEl.precision ?? 2}
                            onChange={(e) =>
                              updateSelectedEl({ precision: Math.max(0, Number(e.target.value) || 0) })
                            }
                            className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-[10px]"
                          />
                        </label>
                      </div>
                    </div>
                  )}

                  {selectedEl.type === "point" && (
                    <div className="space-y-1.5 text-[11px]">
                      <input
                        value={selectedEl.name ?? ""}
                        onChange={(e) => updateSelectedEl({ name: e.target.value })}
                        placeholder="Label (e.g. A)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                      />
                      <div className="grid grid-cols-2 gap-1">
                        <input
                          value={String(selectedEl.coords[0])}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [parseScalarInput(e.target.value), selectedEl.coords[1]],
                            })
                          }
                          placeholder="x (or expr)"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                        />
                        <input
                          value={String(selectedEl.coords[1])}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [selectedEl.coords[0], parseScalarInput(e.target.value)],
                            })
                          }
                          placeholder="y (or expr)"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                        />
                      </div>
                      <div className="flex items-center justify-between gap-2 text-[10px]">
                        <label className="flex items-center gap-1">
                          <input
                            type="checkbox"
                            checked={Boolean(selectedEl.fixed)}
                            onChange={(e) => updateSelectedEl({ fixed: e.target.checked })}
                          />
                          Fixed
                        </label>
                        <label className="flex items-center gap-1">
                          <input
                            type="checkbox"
                            checked={Boolean(selectedEl.snapToGrid)}
                            onChange={(e) => updateSelectedEl({ snapToGrid: e.target.checked })}
                          />
                          Snap grid
                        </label>
                        <label className="flex items-center gap-1">
                          <span>Size</span>
                          <input
                            type="number"
                            min={1}
                            max={10}
                            value={selectedEl.size ?? 3}
                            onChange={(e) =>
                              updateSelectedEl({ size: Math.max(1, Number(e.target.value) || 3) })
                            }
                            className="h-6 w-10 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
                          />
                        </label>
                      </div>
                    </div>
                  )}

                  {selectedEl.type === "glider" && (
                    <div className="space-y-1.5 text-[10px]">
                      <input
                        value={selectedEl.name ?? ""}
                        onChange={(e) => updateSelectedEl({ name: e.target.value })}
                        placeholder="Label (e.g. G)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                      />
                      <select
                        value={selectedEl.on}
                        onChange={(e) => updateSelectedEl({ on: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                      >
                        {spec.elements
                          .filter((e) => e.id !== selectedEl.id)
                          .map((e) => (
                            <option key={e.id} value={e.id}>
                              On: {e.id} ({e.type})
                            </option>
                          ))}
                      </select>
                      <div className="grid grid-cols-2 gap-1">
                        <input
                          type="number"
                          step="any"
                          value={selectedEl.coords[0]}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [Number(e.target.value) || 0, selectedEl.coords[1]],
                            })
                          }
                          placeholder="x"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                        <input
                          type="number"
                          step="any"
                          value={selectedEl.coords[1]}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [selectedEl.coords[0], Number(e.target.value) || 0],
                            })
                          }
                          placeholder="y"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                      </div>
                    </div>
                  )}

                  {(selectedEl.type === "segment" ||
                    selectedEl.type === "line" ||
                    selectedEl.type === "ray" ||
                    selectedEl.type === "arrow") && (
                    <div className="space-y-1 text-[10px]">
                      <input
                        value={selectedEl.name ?? ""}
                        onChange={(e) => updateSelectedEl({ name: e.target.value })}
                        placeholder="Label (optional)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                      />
                      <div className="grid grid-cols-2 gap-1">
                        <select
                          value={selectedEl.from}
                          onChange={(e) => updateSelectedEl({ from: e.target.value })}
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              From: {p.id}
                            </option>
                          ))}
                        </select>
                        <select
                          value={selectedEl.to}
                          onChange={(e) => updateSelectedEl({ to: e.target.value })}
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              To: {p.id}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div className="grid grid-cols-2 gap-1">
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Width</span>
                          <input
                            type="number"
                            min={0.5}
                            max={10}
                            step={0.5}
                            value={selectedEl.strokeWidth ?? 2}
                            onChange={(e) =>
                              updateSelectedEl({ strokeWidth: Number(e.target.value) || 2 })
                            }
                            className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5"
                          />
                        </label>
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Dash (0–4)</span>
                          <select
                            value={selectedEl.dash ?? 0}
                            onChange={(e) => updateSelectedEl({ dash: Number(e.target.value) })}
                            className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                          >
                            <option value={0}>Solid</option>
                            <option value={1}>Dotted</option>
                            <option value={2}>Dashed</option>
                            <option value={3}>Long dash</option>
                          </select>
                        </label>
                      </div>
                    </div>
                  )}

                  {selectedEl.type === "angle" && (
                    <div className="space-y-1.5 text-[10px]">
                      <div className="grid grid-cols-2 gap-1">
                        <input
                          value={selectedEl.name ?? ""}
                          onChange={(e) => updateSelectedEl({ name: e.target.value })}
                          placeholder="Label (e.g. θ)"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                        />
                        <input
                          type="number"
                          step={0.1}
                          min={0.2}
                          value={selectedEl.radius ?? 0.8}
                          onChange={(e) =>
                            updateSelectedEl({ radius: Math.max(0.2, Number(e.target.value) || 0.8) })
                          }
                          placeholder="Radius"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                      </div>
                      <div className="grid grid-cols-3 gap-1">
                        {(["P1", "Vertex", "P2"] as const).map((lbl, idx) => (
                          <label key={lbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                            <select
                              value={selectedEl.points[idx]}
                              onChange={(e) => {
                                const pts = [...selectedEl.points] as [string, string, string];
                                pts[idx] = e.target.value;
                                updateSelectedEl({ points: pts });
                              }}
                              className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                            >
                              {pointElements.map((p) => (
                                <option key={p.id} value={p.id}>
                                  {p.id}
                                </option>
                              ))}
                            </select>
                          </label>
                        ))}
                      </div>
                      <label className="flex items-center gap-1.5">
                        <input
                          type="checkbox"
                          checked={selectedEl.showValue !== false}
                          onChange={(e) => updateSelectedEl({ showValue: e.target.checked })}
                        />
                        Show angle measure (°)
                      </label>
                      <label className="block space-y-0.5">
                        <span className="text-[9px] text-[var(--text-muted)]">Angle Mode</span>
                        <select
                          value={selectedEl.angleMode ?? "inner"}
                          onChange={(e) =>
                            updateSelectedEl({
                              angleMode: e.target.value as "inner" | "reflex" | "ccw",
                            })
                          }
                          className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          <option value="inner">Inner (≤ 180°)</option>
                          <option value="reflex">Reflex (≥ 180°)</option>
                          <option value="ccw">CCW (0–360°)</option>
                        </select>
                      </label>
                    </div>
                  )}

                  {(selectedEl.type === "midpoint" ||
                    selectedEl.type === "perpendicular" ||
                    selectedEl.type === "parallel" ||
                    selectedEl.type === "bisector" ||
                    selectedEl.type === "tangent") && (
                    <div className="space-y-1 text-[10px]">
                      <input
                        value={selectedEl.name ?? ""}
                        onChange={(e) => updateSelectedEl({ name: e.target.value })}
                        placeholder="Label (optional)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                      />
                      <label className="block space-y-0.5">
                        <span className="text-[9px] text-[var(--text-muted)]">Parent IDs (comma-separated)</span>
                        <input
                          value={selectedEl.parents.join(", ")}
                          onChange={(e) =>
                            updateSelectedEl({
                              parents: e.target.value
                                .split(",")
                                .map((s) => s.trim())
                                .filter(Boolean),
                            })
                          }
                          className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                        />
                      </label>
                    </div>
                  )}

                  {selectedEl.type === "circle" && (
                    <div className="grid grid-cols-2 gap-1 text-[10px]">
                      <select
                        value={selectedEl.center}
                        onChange={(e) => updateSelectedEl({ center: e.target.value })}
                        className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                      >
                        {pointElements.map((p) => (
                          <option key={p.id} value={p.id}>
                            Center: {p.id}
                          </option>
                        ))}
                      </select>
                      <input
                        value={String(selectedEl.radius)}
                        onChange={(e) =>
                          updateSelectedEl({ radius: parseScalarInput(e.target.value) })
                        }
                        placeholder="Radius / expr"
                        className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                      />
                    </div>
                  )}

                  {selectedEl.type === "polygon" && (
                    <input
                      value={selectedEl.vertices.join(", ")}
                      onChange={(e) =>
                        updateSelectedEl({
                          vertices: e.target.value
                            .split(",")
                            .map((s) => s.trim())
                            .filter(Boolean),
                        })
                      }
                      placeholder="Vertices (e.g. A, B, C)"
                      className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                    />
                  )}

                  {selectedEl.type === "functiongraph" && (
                    <div className="space-y-1">
                      <label className="text-[10px] text-[var(--text-muted)]">Expression f(x)</label>
                      <input
                        value={selectedEl.expr}
                        onChange={(e) => updateSelectedEl({ expr: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                      />
                    </div>
                  )}

                  {selectedEl.type === "curve" && (
                    <div className="space-y-1 text-[10px]">
                      <input
                        value={selectedEl.xExpr}
                        onChange={(e) => updateSelectedEl({ xExpr: e.target.value })}
                        placeholder="x(t)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                      />
                      <input
                        value={selectedEl.yExpr}
                        onChange={(e) => updateSelectedEl({ yExpr: e.target.value })}
                        placeholder="y(t)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                      />
                      <div className="grid grid-cols-2 gap-1">
                        <input
                          value={String(selectedEl.tRange[0])}
                          onChange={(e) =>
                            updateSelectedEl({
                              tRange: [parseScalarInput(e.target.value), selectedEl.tRange[1]],
                            })
                          }
                          placeholder="tMin"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                        <input
                          value={String(selectedEl.tRange[1])}
                          onChange={(e) =>
                            updateSelectedEl({
                              tRange: [selectedEl.tRange[0], parseScalarInput(e.target.value)],
                            })
                          }
                          placeholder="tMax"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                      </div>
                    </div>
                  )}

                  {(selectedEl.type === "integral" || selectedEl.type === "riemannsum") && (
                    <div className="space-y-1 text-[10px]">
                      <select
                        value={selectedEl.curveId}
                        onChange={(e) => updateSelectedEl({ curveId: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                      >
                        {curveElements.map((c) => (
                          <option key={c.id} value={c.id}>
                            Curve: {c.id}
                          </option>
                        ))}
                      </select>
                      <div className="grid grid-cols-2 gap-1">
                        <input
                          value={String(selectedEl.from)}
                          onChange={(e) =>
                            updateSelectedEl({ from: parseScalarInput(e.target.value) })
                          }
                          placeholder="from"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                        <input
                          value={String(selectedEl.to)}
                          onChange={(e) =>
                            updateSelectedEl({ to: parseScalarInput(e.target.value) })
                          }
                          placeholder="to"
                          className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                        />
                      </div>
                      {selectedEl.type === "riemannsum" && (
                        <div className="grid grid-cols-2 gap-1">
                          <input
                            value={String(selectedEl.bins ?? 6)}
                            onChange={(e) =>
                              updateSelectedEl({ bins: parseScalarInput(e.target.value) })
                            }
                            placeholder="bins"
                            className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                          />
                          <select
                            value={selectedEl.riemannType ?? "middle"}
                            onChange={(e) =>
                              updateSelectedEl({
                                riemannType: e.target.value as
                                  | "left"
                                  | "right"
                                  | "middle"
                                  | "upper"
                                  | "lower"
                                  | "trapezoidal",
                              })
                            }
                            className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                          >
                            <option value="left">Left</option>
                            <option value="right">Right</option>
                            <option value="middle">Middle</option>
                            <option value="upper">Upper</option>
                            <option value="lower">Lower</option>
                            <option value="trapezoidal">Trapezoidal</option>
                          </select>
                        </div>
                      )}
                    </div>
                  )}

                  {selectedEl.type === "point3d" && (
                    <div className="space-y-1.5 text-[10px]">
                      <input
                        value={selectedEl.name ?? ""}
                        onChange={(e) => updateSelectedEl({ name: e.target.value })}
                        placeholder="Label (e.g. Q)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-[11px]"
                      />
                      <div className="grid grid-cols-3 gap-1">
                        {(["x", "y", "z"] as const).map((axisLbl, i) => (
                          <label key={axisLbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{axisLbl}</span>
                            <input
                              value={String(selectedEl.coords[i])}
                              onChange={(e) => {
                                const c = [...selectedEl.coords] as [
                                  number | string,
                                  number | string,
                                  number | string,
                                ];
                                c[i] = parseScalarInput(e.target.value);
                                updateSelectedEl({ coords: c });
                              }}
                              className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono"
                            />
                          </label>
                        ))}
                      </div>
                    </div>
                  )}

                  {selectedEl.type === "functiongraph3d" && (
                    <div className="space-y-1 text-[10px]">
                      <label className="text-[10px] text-[var(--text-muted)]">Surface z(x, y)</label>
                      <input
                        value={selectedEl.zExpr}
                        onChange={(e) => updateSelectedEl({ zExpr: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                      />
                      <div className="grid grid-cols-2 gap-1">
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">xMin, xMax</span>
                          <input
                            value={selectedEl.xRange.join(", ")}
                            onChange={(e) => {
                              const [a, b] = e.target.value.split(",").map(Number);
                              if (Number.isFinite(a) && Number.isFinite(b)) {
                                updateSelectedEl({ xRange: [a, b] });
                              }
                            }}
                            className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono"
                          />
                        </label>
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">yMin, yMax</span>
                          <input
                            value={selectedEl.yRange.join(", ")}
                            onChange={(e) => {
                              const [a, b] = e.target.value.split(",").map(Number);
                              if (Number.isFinite(a) && Number.isFinite(b)) {
                                updateSelectedEl({ yRange: [a, b] });
                              }
                            }}
                            className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono"
                          />
                        </label>
                      </div>
                    </div>
                  )}

                  {selectedEl.type === "sphere3d" && (
                    <div className="space-y-1.5 text-[10px]">
                      <div className="grid grid-cols-3 gap-1">
                        {(["cx", "cy", "cz"] as const).map((axisLbl, i) => (
                          <label key={axisLbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{axisLbl}</span>
                            <input
                              value={String(selectedEl.center[i])}
                              onChange={(e) => {
                                const c = [...selectedEl.center] as [
                                  number | string,
                                  number | string,
                                  number | string,
                                ];
                                c[i] = parseScalarInput(e.target.value);
                                updateSelectedEl({ center: c });
                              }}
                              className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono"
                            />
                          </label>
                        ))}
                      </div>
                      <div className="grid grid-cols-2 gap-1">
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Radius</span>
                          <input
                            value={String(selectedEl.radius)}
                            onChange={(e) =>
                              updateSelectedEl({ radius: parseScalarInput(e.target.value) })
                            }
                            className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                          />
                        </label>
                        <label className="space-y-0.5">
                          <span className="text-[9px] text-[var(--text-muted)]">Opacity</span>
                          <input
                            type="number"
                            min={0.05}
                            max={1}
                            step={0.05}
                            value={selectedEl.fillOpacity ?? 0.3}
                            onChange={(e) =>
                              updateSelectedEl({ fillOpacity: Number(e.target.value) || 0.3 })
                            }
                            className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                          />
                        </label>
                      </div>
                    </div>
                  )}

                  {(selectedEl.type === "plane3d" || selectedEl.type === "line3d") && (
                    <div className="space-y-1.5 text-[10px]">
                      <div className="grid grid-cols-3 gap-1">
                        {(["px", "py", "pz"] as const).map((lbl, i) => (
                          <label key={lbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                            <input
                              value={String(selectedEl.point[i])}
                              onChange={(e) => {
                                const p = [...selectedEl.point] as [
                                  number | string,
                                  number | string,
                                  number | string,
                                ];
                                p[i] = parseScalarInput(e.target.value);
                                updateSelectedEl({ point: p });
                              }}
                              className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                            />
                          </label>
                        ))}
                      </div>
                      <div className="grid grid-cols-3 gap-1">
                        {(["d1x", "d1y", "d1z"] as const).map((lbl, i) => (
                          <label key={lbl} className="space-y-0.5">
                            <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                            <input
                              value={String(selectedEl.dir1[i])}
                              onChange={(e) => {
                                const d = [...selectedEl.dir1] as [
                                  number | string,
                                  number | string,
                                  number | string,
                                ];
                                d[i] = parseScalarInput(e.target.value);
                                updateSelectedEl({ dir1: d });
                              }}
                              className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                            />
                          </label>
                        ))}
                      </div>
                      {selectedEl.type === "plane3d" && selectedEl.dir2 && (
                        <div className="grid grid-cols-3 gap-1">
                          {(["d2x", "d2y", "d2z"] as const).map((lbl, i) => (
                            <label key={lbl} className="space-y-0.5">
                              <span className="text-[9px] text-[var(--text-muted)]">{lbl}</span>
                              <input
                                value={String(selectedEl.dir2![i])}
                                onChange={(e) => {
                                  const d = [...selectedEl.dir2!] as [
                                    number | string,
                                    number | string,
                                    number | string,
                                  ];
                                  d[i] = parseScalarInput(e.target.value);
                                  updateSelectedEl({ dir2: d });
                                }}
                                className="h-6 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                              />
                            </label>
                          ))}
                        </div>
                      )}
                    </div>
                  )}

                  {selectedEl.type === "curve3d" && (
                    <div className="space-y-1 text-[10px]">
                      <input
                        value={selectedEl.xExpr}
                        onChange={(e) => updateSelectedEl({ xExpr: e.target.value })}
                        placeholder="x(t)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                      />
                      <input
                        value={selectedEl.yExpr}
                        onChange={(e) => updateSelectedEl({ yExpr: e.target.value })}
                        placeholder="y(t)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                      />
                      <input
                        value={selectedEl.zExpr}
                        onChange={(e) => updateSelectedEl({ zExpr: e.target.value })}
                        placeholder="z(t)"
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono"
                      />
                    </div>
                  )}

                  {(selectedEl.type === "slopefield" || selectedEl.type === "vectorfield") && (
                    <div className="space-y-1">
                      <label className="text-[10px] text-[var(--text-muted)]">dy/dx or vy(x, y)</label>
                      <input
                        value={selectedEl.dyExpr}
                        onChange={(e) => updateSelectedEl({ dyExpr: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-mono text-[11px]"
                      />
                    </div>
                  )}

                  {selectedEl.type === "text" && (
                    <div className="space-y-1 text-[10px]">
                      <label className="text-[10px] text-[var(--text-muted)]">
                        Text / KaTeX {"\\(...\\)"} / {"{{expr}}"}
                      </label>
                      <input
                        value={selectedEl.text}
                        onChange={(e) => updateSelectedEl({ text: e.target.value })}
                        className="h-7 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
                      />
                      <div className="grid grid-cols-3 gap-1">
                        <input
                          value={String(selectedEl.coords[0])}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [parseScalarInput(e.target.value), selectedEl.coords[1]],
                            })
                          }
                          placeholder="x"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          value={String(selectedEl.coords[1])}
                          onChange={(e) =>
                            updateSelectedEl({
                              coords: [selectedEl.coords[0], parseScalarInput(e.target.value)],
                            })
                          }
                          placeholder="y"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          type="number"
                          min={9}
                          max={32}
                          value={selectedEl.fontSize ?? 13}
                          onChange={(e) =>
                            updateSelectedEl({ fontSize: Number(e.target.value) || 13 })
                          }
                          placeholder="px"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                      </div>
                    </div>
                  )}

                  {exprValidation && (
                    <div
                      className={`flex items-center gap-1 rounded px-2 py-1 text-[10px] ${
                        exprValidation.ok
                          ? "bg-emerald-50 text-emerald-700"
                          : "bg-rose-50 text-rose-700"
                      }`}
                    >
                      <CheckCircle2 className="h-3 w-3 shrink-0" />
                      {exprValidation.ok
                        ? `Valid (${exprValidation.astVars.join(", ") || "const"})`
                        : exprValidation.error}
                    </div>
                  )}

                  {selectedEl.type !== "polygon" && (
                    <label className="flex items-center justify-between text-[11px]">
                      <span>Color</span>
                      <input
                        type="color"
                        value={("color" in selectedEl && selectedEl.color) || "#1B5E4B"}
                        onChange={(e) =>
                          updateSelectedEl({ color: e.target.value } as Partial<JsxGraphElementSpec>)
                        }
                        className="h-6 w-10 cursor-pointer rounded border border-[var(--border-default)]"
                      />
                    </label>
                  )}

                  {selectedEl.type !== "slider" && selectedEl.type !== "tapemeasure" && (
                    <label className="flex cursor-pointer items-center gap-2 text-[11px]">
                      <input
                        type="checkbox"
                        checked={"answer_only" in selectedEl ? Boolean(selectedEl.answer_only) : false}
                        onChange={(e) =>
                          updateSelectedEl({ answer_only: e.target.checked } as Partial<JsxGraphElementSpec>)
                        }
                        className="h-3.5 w-3.5 accent-[var(--accent-primary)]"
                      />
                      <span>Answer-only (hidden in Question Mode)</span>
                    </label>
                  )}
                </div>
              )}

              {/* Real Auto-Grading Check Builder */}
              <div className="space-y-1.5 border-t border-[var(--border-subtle)] pt-2">
                <div className="text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                  Auto-Grading Rules ({spec.grading_checks?.length ?? 0})
                </div>
                <div className="flex items-center gap-1">
                  <select
                    value={newCheckKind}
                    onChange={(e) =>
                      setNewCheckKind(e.target.value as JsxGraphGradingCheck["kind"])
                    }
                    className="h-7 flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1 text-[10px]"
                  >
                    <option value="point_near">Point near (x,y)</option>
                    <option value="slider_value">Slider value</option>
                    <option value="distance_between">Distance P1–P2</option>
                    <option value="angle_deg">Angle (deg)</option>
                    <option value="point_on_function">Point on f(x)</option>
                  </select>
                  <button
                    type="button"
                    onClick={handleAddCheck}
                    className="h-7 rounded bg-[var(--accent-primary)] px-2 text-[10px] font-semibold text-white hover:bg-[var(--accent-primary-hover)]"
                  >
                    + Add
                  </button>
                </div>
                {(spec.grading_checks ?? []).map((chk, i) => (
                  <div
                    key={chk.id}
                    className="space-y-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5 text-[10px]"
                  >
                    <div className="flex items-center gap-1">
                      <input
                        value={chk.label}
                        onChange={(e) => updateCheck(i, { label: e.target.value })}
                        className="h-6 flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-[10px]"
                      />
                      <button
                        type="button"
                        onClick={() =>
                          setSpec((prev) => ({
                            ...prev,
                            grading_checks: (prev.grading_checks ?? []).filter((_, idx) => idx !== i),
                          }))
                        }
                        className="px-1 text-rose-600 hover:underline"
                      >
                        ×
                      </button>
                    </div>
                    {chk.kind === "point_near" && (
                      <div className="grid grid-cols-2 gap-1">
                        <select
                          value={chk.elementId}
                          onChange={(e) => updateCheck(i, { elementId: e.target.value })}
                          className="col-span-2 h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              Point: {p.id}
                            </option>
                          ))}
                        </select>
                        <input
                          type="number"
                          step="any"
                          value={chk.target[0]}
                          onChange={(e) =>
                            updateCheck(i, { target: [Number(e.target.value) || 0, chk.target[1]] })
                          }
                          placeholder="tx"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          type="number"
                          step="any"
                          value={chk.target[1]}
                          onChange={(e) =>
                            updateCheck(i, { target: [chk.target[0], Number(e.target.value) || 0] })
                          }
                          placeholder="ty"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <label className="col-span-2 flex min-w-0 items-center gap-1">
                          <span className="shrink-0 text-[9px] text-[var(--text-muted)]">Tolerance</span>
                          <input
                            type="number"
                            step="any"
                            min={0.01}
                            value={chk.tolerance}
                            onChange={(e) =>
                              updateCheck(i, { tolerance: Number(e.target.value) || 0.25 })
                            }
                            className="h-6 min-w-0 flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                          />
                        </label>
                      </div>
                    )}
                    {chk.kind === "slider_value" && (
                      <div className="grid grid-cols-3 gap-1">
                        <select
                          value={chk.elementId}
                          onChange={(e) => updateCheck(i, { elementId: e.target.value })}
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {sliderElements.map((s) => (
                            <option key={s.id} value={s.id}>
                              {s.id}
                            </option>
                          ))}
                        </select>
                        <input
                          type="number"
                          step="any"
                          value={chk.target}
                          onChange={(e) => updateCheck(i, { target: Number(e.target.value) || 0 })}
                          placeholder="target"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          type="number"
                          step="any"
                          value={chk.tolerance}
                          onChange={(e) =>
                            updateCheck(i, { tolerance: Number(e.target.value) || 0.1 })
                          }
                          placeholder="tol"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                      </div>
                    )}
                    {chk.kind === "distance_between" && (
                      <div className="grid grid-cols-2 gap-1">
                        <select
                          value={chk.fromId}
                          onChange={(e) => updateCheck(i, { fromId: e.target.value })}
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              From: {p.id}
                            </option>
                          ))}
                        </select>
                        <select
                          value={chk.toId}
                          onChange={(e) => updateCheck(i, { toId: e.target.value })}
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              To: {p.id}
                            </option>
                          ))}
                        </select>
                        <input
                          type="number"
                          step="any"
                          value={chk.target}
                          onChange={(e) => updateCheck(i, { target: Number(e.target.value) || 0 })}
                          placeholder="dist"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          type="number"
                          step="any"
                          value={chk.tolerance}
                          onChange={(e) =>
                            updateCheck(i, { tolerance: Number(e.target.value) || 0.25 })
                          }
                          placeholder="tol"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                      </div>
                    )}
                    {chk.kind === "angle_deg" && (
                      <div className="grid grid-cols-3 gap-1">
                        {([0, 1, 2] as const).map((idx) => (
                          <select
                            key={idx}
                            value={chk.points[idx]}
                            onChange={(e) => {
                              const pts = [...chk.points] as [string, string, string];
                              pts[idx] = e.target.value;
                              updateCheck(i, { points: pts });
                            }}
                            className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                          >
                            {pointElements.map((p) => (
                              <option key={p.id} value={p.id}>
                                {p.id}
                              </option>
                            ))}
                          </select>
                        ))}
                        <input
                          type="number"
                          step="any"
                          value={chk.targetDeg}
                          onChange={(e) =>
                            updateCheck(i, { targetDeg: Number(e.target.value) || 90 })
                          }
                          placeholder="deg"
                          className="col-span-2 h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          type="number"
                          step="any"
                          value={chk.toleranceDeg}
                          onChange={(e) =>
                            updateCheck(i, { toleranceDeg: Number(e.target.value) || 3 })
                          }
                          placeholder="±°"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                      </div>
                    )}
                    {chk.kind === "point_on_function" && (
                      <div className="grid grid-cols-2 gap-1">
                        <select
                          value={chk.elementId}
                          onChange={(e) => updateCheck(i, { elementId: e.target.value })}
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1"
                        >
                          {pointElements.map((p) => (
                            <option key={p.id} value={p.id}>
                              {p.id}
                            </option>
                          ))}
                        </select>
                        <input
                          type="number"
                          step="any"
                          value={chk.tolerance}
                          onChange={(e) =>
                            updateCheck(i, { tolerance: Number(e.target.value) || 0.25 })
                          }
                          placeholder="tol"
                          className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 font-mono"
                        />
                        <input
                          value={chk.expr}
                          onChange={(e) => updateCheck(i, { expr: e.target.value })}
                          placeholder="f(x)"
                          className="col-span-2 h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 font-mono"
                        />
                      </div>
                    )}
                  </div>
                ))}
              </div>
            </div>
          </div>
        ) : (
          /* Tab 2: Write Question & Save Directly to Question Bank */
          <div className="grid grid-cols-1 gap-4 md:grid-cols-12">
            <div className="space-y-3 md:col-span-6">
              <div className="grid grid-cols-2 gap-2 text-xs lg:grid-cols-4">
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold text-[var(--text-muted)]">Class</span>
                  <select
                    value={qGrade}
                    onChange={(e) => setQGrade(Number(e.target.value))}
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2"
                  >
                    {Array.from({ length: 12 }, (_, i) => i + 1).map((g) => (
                      <option key={g} value={g}>
                        Class {g}
                      </option>
                    ))}
                  </select>
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold text-[var(--text-muted)]">Subject</span>
                  <select
                    value={qSubject}
                    onChange={(e) => setQSubject(e.target.value)}
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2"
                  >
                    <option value="MATH">Mathematics</option>
                    <option value="PHY">Physics</option>
                    <option value="CHEM">Chemistry</option>
                    <option value="STAT">Statistics</option>
                    <option value="SCI">Science</option>
                  </select>
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold text-[var(--text-muted)]">Type</span>
                  <select
                    value={qType}
                    onChange={(e) =>
                      setQType(e.target.value as "mcq_single" | "short_answer" | "numerical")
                    }
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2"
                  >
                    <option value="mcq_single">MCQ Single</option>
                    <option value="short_answer">Short Answer</option>
                    <option value="numerical">Numerical</option>
                  </select>
                </label>
                <label className="space-y-1">
                  <span className="text-[10px] font-semibold text-[var(--text-muted)]">Marks</span>
                  <input
                    type="number"
                    min={0.5}
                    step={0.5}
                    value={qMarks}
                    onChange={(e) => setQMarks(Number(e.target.value) || 1)}
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2"
                  />
                </label>
              </div>

              <div className="flex flex-wrap items-center gap-3 text-xs">
                <label className="flex items-center gap-1.5">
                  <span className="text-[10px] font-semibold text-[var(--text-muted)]">Difficulty</span>
                  <select
                    value={qDifficulty}
                    onChange={(e) =>
                      setQDifficulty(e.target.value as "easy" | "medium" | "hard")
                    }
                    className="h-7 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
                  >
                    <option value="easy">Easy</option>
                    <option value="medium">Medium</option>
                    <option value="hard">Hard</option>
                  </select>
                </label>
                <label className="flex cursor-pointer items-center gap-1.5 text-[11px]">
                  <input
                    type="checkbox"
                    checked={qInteractiveInQuiz}
                    onChange={(e) => setQInteractiveInQuiz(e.target.checked)}
                    className="h-3.5 w-3.5 accent-[var(--accent-primary)]"
                  />
                  <span>Interactive live board in Quiz mode</span>
                </label>
              </div>

              <label className="block space-y-1 text-xs">
                <span className="text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                  Question Stem (supports LaTeX $...$)
                </span>
                <textarea
                  value={qStem}
                  onChange={(e) => setQStem(e.target.value)}
                  rows={3}
                  placeholder="e.g. From the parabola shown, find the vertex coordinates and discriminant $D = b^2 - 4ac$."
                  className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2.5 text-xs"
                />
              </label>

              {qType === "mcq_single" ? (
                <div className="space-y-1.5 text-xs">
                  <span className="text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                    Options (select the correct answer)
                  </span>
                  <div className="grid grid-cols-1 gap-1.5 lg:grid-cols-2">
                    {["A", "B", "C", "D"].map((letter, idx) => (
                      <div key={letter} className="flex min-w-0 items-center gap-1.5">
                        <input
                          type="radio"
                          name="jxg-correct-opt"
                          checked={qCorrectIdx === idx}
                          onChange={() => setQCorrectIdx(idx)}
                          className="shrink-0 accent-[var(--accent-primary)]"
                        />
                        <span className="w-4 shrink-0 font-semibold text-[var(--text-muted)]">{letter})</span>
                        <input
                          value={qOptions[idx]}
                          onChange={(e) =>
                            setQOptions((prev) =>
                              prev.map((v, i) => (i === idx ? e.target.value : v))
                            )
                          }
                          placeholder={`Option ${letter}`}
                          className="h-8 min-w-0 flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
                        />
                      </div>
                    ))}
                  </div>
                </div>
              ) : (
                <label className="block space-y-1 text-xs">
                  <span className="text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                    {qType === "numerical" ? "Correct Numerical Value" : "Answer Key"}
                  </span>
                  <input
                    value={qAnswerKey}
                    onChange={(e) => setQAnswerKey(e.target.value)}
                    placeholder={qType === "numerical" ? "e.g. 16" : "Expected student answer..."}
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs"
                  />
                </label>
              )}

              <label className="block space-y-1 text-xs">
                <span className="text-[10px] font-semibold uppercase text-[var(--text-muted)]">
                  Step-by-Step Explanation / Solution Note
                </span>
                <textarea
                  value={qExplanation}
                  onChange={(e) => setQExplanation(e.target.value)}
                  rows={2}
                  placeholder="Shown in Review Mistakes / Solution Mode..."
                  className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2 text-xs"
                />
              </label>

              {qStatus && (
                <div
                  className={`rounded border px-3 py-1.5 text-xs ${
                    qStatus.startsWith("Saved")
                      ? "border-emerald-300 bg-emerald-50 text-emerald-800"
                      : "border-rose-300 bg-rose-50 text-rose-700"
                  }`}
                >
                  {qStatus}
                </div>
              )}
            </div>

            <div className="flex min-w-0 flex-col gap-2 md:col-span-6">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-[var(--text-primary)]">
                  Live Graph Preview ({spec.mode.toUpperCase()})
                </span>
                <div className="inline-flex rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5 text-[10px]">
                  <button
                    type="button"
                    onClick={() => setPreviewMode("question")}
                    className={`rounded px-2 py-0.5 font-medium ${
                      previewMode === "question"
                        ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                        : "text-[var(--text-muted)]"
                    }`}
                  >
                    Question
                  </button>
                  <button
                    type="button"
                    onClick={() => setPreviewMode("solution")}
                    className={`rounded px-2 py-0.5 font-medium ${
                      previewMode === "solution"
                        ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                        : "text-[var(--text-muted)]"
                    }`}
                  >
                    Solution
                  </button>
                </div>
              </div>
              <JsxGraphBoard
                ref={boardRef}
                spec={spec}
                displayMode={previewMode === "solution" ? "solution" : "question"}
                interactive
                showToolbar
                height={360}
              />
            </div>
          </div>
        )}
      </div>
    </ResponsiveModal>
  );
};
