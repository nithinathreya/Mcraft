import type { MindMapPayload } from "@/lib/types";

interface LegacyNode {
  id?: string;
  position?: { x?: number; y?: number };
  data?: { label?: string; nodeType?: string };
}

interface LegacyEdge {
  id?: string;
  source?: string;
  target?: string;
}

/**
 * Converts legacy React Flow nodes/edges into MCraft Canvas v2 elements
 * with facing anchors and bidirectional arrow bindings.
 */
export function convertLegacyFlowToSceneElements(payload: MindMapPayload): unknown[] {
  const nodes = (payload.nodes || []) as LegacyNode[];
  const edges = (payload.edges || []) as LegacyEdge[];
  if (nodes.length === 0) return [];

  const elements: Record<string, unknown>[] = [];
  const boxes = new Map<string, { x: number; y: number; w: number; h: number; idx: number }>();

  for (let i = 0; i < nodes.length; i += 1) {
    const n = nodes[i];
    const id = String(n.id ?? `legacy_node_${i}`);
    const x = typeof n.position?.x === "number" ? n.position.x : 120 + (i % 4) * 260;
    const y = typeof n.position?.y === "number" ? n.position.y : 80 + Math.floor(i / 4) * 140;
    const labelText = String(n.data?.label ?? "Concept");
    const isRoot = n.data?.nodeType === "root_topic" || i === 0;
    const w = Math.max(200, Math.min(340, labelText.length * 8 + 48));
    const h = 68;
    const textId = `${id}_txt`;

    boxes.set(id, { x, y, w, h, idx: elements.length });
    elements.push({
      id,
      type: "rectangle",
      x,
      y,
      width: w,
      height: h,
      angle: 0,
      backgroundColor: isRoot ? "#e0e7ff" : "#f8fafc",
      strokeColor: isRoot ? "#1B5E4B" : "#57534E",
      fillStyle: "solid",
      strokeWidth: 2,
      strokeStyle: "solid",
      roughness: 1,
      opacity: 100,
      seed: (i + 1) * 131,
      version: 1,
      versionNonce: (i + 1) * 997,
      isDeleted: false,
      groupIds: [],
      frameId: null,
      roundness: { type: 3 },
      boundElements: [{ id: textId, type: "text" }],
    });
    elements.push({
      id: textId,
      type: "text",
      x: x + 12,
      y: y + 22,
      width: w - 24,
      height: 24,
      angle: 0,
      strokeColor: "#1e293b",
      backgroundColor: "transparent",
      fillStyle: "solid",
      strokeWidth: 1,
      strokeStyle: "solid",
      roughness: 1,
      opacity: 100,
      seed: (i + 1) * 173,
      version: 1,
      versionNonce: (i + 1) * 773,
      isDeleted: false,
      groupIds: [],
      frameId: null,
      text: labelText,
      originalText: labelText,
      fontSize: isRoot ? 18 : 15,
      fontFamily: 1,
      textAlign: "center",
      verticalAlign: "middle",
      containerId: id,
      lineHeight: 1.25,
    });
  }

  for (let i = 0; i < edges.length; i += 1) {
    const e = edges[i];
    if (!e.source || !e.target) continue;
    const s = boxes.get(e.source);
    const d = boxes.get(e.target);
    if (!s || !d) continue;
    const edgeId = String(e.id ?? `legacy_edge_${i}`);
    const scx = s.x + s.w / 2;
    const scy = s.y + s.h / 2;
    const dcx = d.x + d.w / 2;
    const dcy = d.y + d.h / 2;
    const vx = dcx - scx;
    const vy = dcy - scy;
    const [sx, sy, ex, ey] =
      Math.abs(vx) > Math.abs(vy)
        ? vx >= 0
          ? [s.x + s.w, scy, d.x, dcy]
          : [s.x, scy, d.x + d.w, dcy]
        : vy >= 0
          ? [scx, s.y + s.h, dcx, d.y]
          : [scx, s.y, dcx, d.y + d.h];

    (elements[s.idx].boundElements as { id: string; type: string }[]).push({ id: edgeId, type: "arrow" });
    (elements[d.idx].boundElements as { id: string; type: string }[]).push({ id: edgeId, type: "arrow" });

    elements.push({
      id: edgeId,
      type: "arrow",
      x: sx,
      y: sy,
      width: Math.max(1, Math.abs(ex - sx)),
      height: Math.max(1, Math.abs(ey - sy)),
      angle: 0,
      strokeColor: "#1B5E4B",
      backgroundColor: "transparent",
      fillStyle: "solid",
      strokeWidth: 2,
      strokeStyle: "solid",
      roughness: 1,
      opacity: 100,
      seed: (i + 1) * 313,
      version: 1,
      versionNonce: (i + 1) * 557,
      isDeleted: false,
      groupIds: [],
      frameId: null,
      points: [
        [0, 0],
        [ex - sx, ey - sy],
      ],
      startBinding: { elementId: e.source, focus: 0, gap: 4 },
      endBinding: { elementId: e.target, focus: 0, gap: 4 },
      startArrowhead: null,
      endArrowhead: "arrow",
      elbowed: false,
    });
  }

  return elements;
}
