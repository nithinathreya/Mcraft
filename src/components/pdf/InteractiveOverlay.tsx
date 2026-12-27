import React, { useState } from "react";
import { Copy, RotateCcw, RotateCw, StickyNote, Trash2 } from "lucide-react";
import type { NcertAnnotation, NcertHighlight, NcertMarkup } from "@/lib/types";

export type PdfToolId =
  | "select"
  | "highlight"
  | "area_highlight"
  | "pen"
  | "highlighter_stroke"
  | "box"
  | "circle"
  | "arrow"
  | "underline"
  | "strikethrough"
  | "text"
  | "note"
  | "eraser";

export function buildSmoothSvgPath(points: [number, number][]): string {
  if (points.length === 0) return "";
  if (points.length === 1) {
    return `M ${points[0][0]} ${points[0][1]} L ${points[0][0] + 0.01} ${points[0][1] + 0.01}`;
  }
  let d = `M ${points[0][0].toFixed(2)} ${points[0][1].toFixed(2)}`;
  for (let i = 1; i < points.length - 1; i += 1) {
    const midX = (points[i][0] + points[i + 1][0]) / 2;
    const midY = (points[i][1] + points[i + 1][1]) / 2;
    d += ` Q ${points[i][0].toFixed(2)} ${points[i][1].toFixed(2)} ${midX.toFixed(2)} ${midY.toFixed(2)}`;
  }
  const last = points[points.length - 1];
  d += ` L ${last[0].toFixed(2)} ${last[1].toFixed(2)}`;
  return d;
}

function getMarkupBbox(m: NcertMarkup): [number, number, number, number] | null {
  if (m.bbox) return m.bbox;
  if (m.points.length < 2) return null;
  const xs = m.points.map((p) => p[0]);
  const ys = m.points.map((p) => p[1]);
  const minX = Math.min(...xs);
  const maxX = Math.max(...xs);
  const minY = Math.min(...ys);
  const maxY = Math.max(...ys);
  return [minX, minY, Math.max(2, maxX - minX), Math.max(2, maxY - minY)];
}

interface InteractiveOverlayProps {
  surfaceRef: React.RefObject<HTMLDivElement>;
  tool: PdfToolId;
  highlights: NcertHighlight[];
  markups: NcertMarkup[];
  annotations: NcertAnnotation[];
  draftMarkup: NcertMarkup | null;
  draftAreaRect: { x: number; y: number; w: number; h: number; color: string } | null;
  selectedId: string | null;
  focusedItemId?: string | null;
  onSelect: (id: string | null) => void;
  onPreviewMarkupChange: (updated: NcertMarkup) => void;
  onCommitMarkupChange: (updated: NcertMarkup) => void;
  onDeleteMarkup: (id: string) => void;
  onDeleteHighlight: (id: string) => void;
  onDuplicateMarkup: (m: NcertMarkup) => void;
  onClickPinnedNote?: (note: NcertAnnotation) => void;
}

type DragMode =
  | { kind: "move"; startX: number; startY: number; origBbox: [number, number, number, number] }
  | {
      kind: "resize";
      handle: "nw" | "ne" | "sw" | "se" | "n" | "s" | "e" | "w";
      startX: number;
      startY: number;
      origBbox: [number, number, number, number];
    };

export const InteractiveOverlay: React.FC<InteractiveOverlayProps> = ({
  surfaceRef,
  tool,
  highlights,
  markups,
  annotations,
  draftMarkup,
  draftAreaRect,
  selectedId,
  focusedItemId,
  onSelect,
  onPreviewMarkupChange,
  onCommitMarkupChange,
  onDeleteMarkup,
  onDeleteHighlight,
  onDuplicateMarkup,
  onClickPinnedNote,
}) => {
  const [dragState, setDragState] = useState<{ markup: NcertMarkup; mode: DragMode } | null>(null);

  const toPct = (clientX: number, clientY: number): [number, number] => {
    const rect = surfaceRef.current?.getBoundingClientRect();
    if (!rect || rect.width === 0 || rect.height === 0) return [0, 0];
    return [
      Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100)),
      Math.max(0, Math.min(100, ((clientY - rect.top) / rect.height) * 100)),
    ];
  };

  const startDrag = (
    e: React.PointerEvent,
    markup: NcertMarkup,
    mode: DragMode
  ) => {
    e.stopPropagation();
    e.preventDefault();
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    onSelect(markup.id);
    setDragState({ markup, mode });
  };

  const handleDragMove = (e: React.PointerEvent) => {
    if (!dragState) return;
    e.stopPropagation();
    const [cx, cy] = toPct(e.clientX, e.clientY);
    const dx = cx - dragState.mode.startX;
    const dy = cy - dragState.mode.startY;
    const [ox, oy, ow, oh] = dragState.mode.origBbox;

    let nx = ox;
    let ny = oy;
    let nw = ow;
    let nh = oh;

    if (dragState.mode.kind === "move") {
      nx = Math.max(0, Math.min(100 - ow, ox + dx));
      ny = Math.max(0, Math.min(100 - oh, oy + dy));
    } else {
      const h = dragState.mode.handle;
      if (h.includes("e")) nw = Math.max(3, Math.min(100 - ox, ow + dx));
      if (h.includes("s")) nh = Math.max(2, Math.min(100 - oy, oh + dy));
      if (h.includes("w")) {
        const right = ox + ow;
        nx = Math.max(0, Math.min(right - 3, ox + dx));
        nw = right - nx;
      }
      if (h.includes("n")) {
        const bottom = oy + oh;
        ny = Math.max(0, Math.min(bottom - 2, oy + dy));
        nh = bottom - ny;
      }
    }

    const updated: NcertMarkup = { ...dragState.markup, bbox: [nx, ny, nw, nh] };
    setDragState((prev) => (prev ? { ...prev, markup: updated } : null));
    onPreviewMarkupChange(updated);
  };

  const handleDragEnd = (e: React.PointerEvent) => {
    if (!dragState) return;
    e.stopPropagation();
    const finalMarkup = dragState.markup;
    setDragState(null);
    onCommitMarkupChange(finalMarkup);
  };

  const allMarkups = draftMarkup ? [...markups, draftMarkup] : markups;
  const selectedMarkup = markups.find((m) => m.id === selectedId) ?? null;
  const selectedBbox = selectedMarkup ? getMarkupBbox(selectedMarkup) : null;

  return (
    <div
      className="pointer-events-none absolute inset-0 z-20 select-none"
      onPointerMove={handleDragMove}
      onPointerUp={handleDragEnd}
    >
      {/* 1. Highlights (single highlight record may span multiple tight per-line word rects) */}
      {highlights.flatMap((h) => {
        const rects = h.rects && h.rects.length > 0 ? h.rects : [{ x: h.x, y: h.y, w: h.w, h: h.h }];
        return rects.map((r, idx) => (
          <div
            key={`${h.id}_${idx}`}
            onClick={(e) => {
              if (tool === "eraser") {
                e.stopPropagation();
                onDeleteHighlight(h.id);
              }
            }}
            style={{
              left: `${r.x}%`,
              top: `${r.y}%`,
              width: `${r.w}%`,
              height: `${r.h}%`,
              backgroundColor: h.color || "#fde047",
            }}
            className={`absolute rounded-[2px] opacity-35 mix-blend-multiply transition-opacity ${
              tool === "eraser" ? "pointer-events-auto cursor-pointer hover:opacity-60" : ""
            } ${focusedItemId === h.id ? "ring-2 ring-[var(--accent-primary)] ring-offset-1 opacity-55" : ""}`}
            title={h.text}
          />
        ));
      })}

      {/* Draft free-area highlight rectangle */}
      {draftAreaRect && (
        <div
          style={{
            left: `${draftAreaRect.x}%`,
            top: `${draftAreaRect.y}%`,
            width: `${draftAreaRect.w}%`,
            height: `${draftAreaRect.h}%`,
            backgroundColor: draftAreaRect.color,
          }}
          className="absolute rounded-[2px] opacity-35 mix-blend-multiply"
        />
      )}

      {/* 2. Vector SVG Layer (Pen, Highlighter Stroke, Box, Circle, Arrow, Underline, Strikethrough) */}
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        className="absolute inset-0 h-full w-full overflow-visible"
      >
        <defs>
          <marker
            id="mcraft-arrow"
            viewBox="0 0 10 10"
            refX="7"
            refY="5"
            markerWidth="4"
            markerHeight="4"
            orient="auto-start-reverse"
          >
            <path d="M 0 1 L 10 5 L 0 9 z" fill="context-stroke" />
          </marker>
        </defs>
        {allMarkups.map((m) => {
          const sw = (m.stroke_width ?? 2) * 0.18;
          const opacity = m.opacity ?? 1;
          const interactiveCls =
            tool === "select" || tool === "eraser"
              ? "pointer-events-auto cursor-pointer"
              : "pointer-events-none";

          const handleClick = (e: React.MouseEvent) => {
            if (tool === "eraser") {
              e.stopPropagation();
              onDeleteMarkup(m.id);
            } else if (tool === "select") {
              e.stopPropagation();
              onSelect(m.id);
            }
          };

          if ((m.kind === "pen" || m.kind === "highlighter_stroke") && m.points.length >= 1) {
            return (
              <path
                key={m.id}
                d={buildSmoothSvgPath(m.points)}
                fill="none"
                stroke={m.color}
                strokeWidth={m.kind === "highlighter_stroke" ? sw * 3.4 : sw}
                strokeOpacity={m.kind === "highlighter_stroke" ? Math.min(opacity, 0.35) : opacity}
                strokeLinecap="round"
                strokeLinejoin="round"
                className={interactiveCls}
                onClick={handleClick}
              />
            );
          }

          if ((m.kind === "underline" || m.kind === "strikethrough") && m.points.length >= 2) {
            const [p1, p2] = [m.points[0], m.points[m.points.length - 1]];
            return (
              <line
                key={m.id}
                x1={p1[0]}
                y1={p1[1]}
                x2={p2[0]}
                y2={p2[1]}
                stroke={m.color}
                strokeWidth={Math.max(0.35, sw)}
                strokeOpacity={opacity}
                strokeLinecap="round"
                className={interactiveCls}
                onClick={handleClick}
              />
            );
          }

          if (m.kind === "arrow" && m.points.length >= 2) {
            const [p1, p2] = [m.points[0], m.points[m.points.length - 1]];
            return (
              <line
                key={m.id}
                x1={p1[0]}
                y1={p1[1]}
                x2={p2[0]}
                y2={p2[1]}
                stroke={m.color}
                strokeWidth={Math.max(0.35, sw)}
                strokeOpacity={opacity}
                strokeLinecap="round"
                markerEnd="url(#mcraft-arrow)"
                className={interactiveCls}
                onClick={handleClick}
              />
            );
          }

          const bbox = getMarkupBbox(m);
          if (!bbox) return null;
          const [bx, by, bw, bh] = bbox;

          if (m.kind === "box") {
            return (
              <rect
                key={m.id}
                x={bx}
                y={by}
                width={bw}
                height={bh}
                fill="none"
                stroke={m.color}
                strokeWidth={Math.max(0.3, sw)}
                strokeOpacity={opacity}
                className={interactiveCls}
                onClick={handleClick}
              />
            );
          }

          if (m.kind === "circle") {
            return (
              <ellipse
                key={m.id}
                cx={bx + bw / 2}
                cy={by + bh / 2}
                rx={bw / 2}
                ry={bh / 2}
                fill="none"
                stroke={m.color}
                strokeWidth={Math.max(0.3, sw)}
                strokeOpacity={opacity}
                className={interactiveCls}
                onClick={handleClick}
              />
            );
          }

          return null;
        })}
      </svg>

      {/* 3. Placed Asset / Text Layer (Signatures, Stamps, Equations, Text Callouts) */}
      {allMarkups.map((m) => {
        if (!["signature", "stamp", "equation", "text"].includes(m.kind)) return null;
        const bbox = getMarkupBbox(m);
        if (!bbox) return null;
        const [bx, by, bw, bh] = bbox;
        const isInteractive = tool === "select" || tool === "eraser";
        const isFocused = focusedItemId === m.id;

        return (
          <div
            key={m.id}
            style={{
              left: `${bx}%`,
              top: `${by}%`,
              width: `${bw}%`,
              height: `${bh}%`,
              opacity: m.opacity ?? 1,
              transform: m.rotation_deg ? `rotate(${m.rotation_deg}deg)` : undefined,
            }}
            onPointerDown={(e) => {
              if (tool === "select") {
                const [sx, sy] = toPct(e.clientX, e.clientY);
                startDrag(e, m, { kind: "move", startX: sx, startY: sy, origBbox: bbox });
              }
            }}
            onClick={(e) => {
              if (tool === "eraser") {
                e.stopPropagation();
                onDeleteMarkup(m.id);
              }
            }}
            className={`absolute ${
              isInteractive ? "pointer-events-auto cursor-move" : "pointer-events-none"
            } ${isFocused ? "ring-2 ring-[var(--accent-primary)] ring-offset-2" : ""}`}
          >
            {m.asset_data_url ? (
              <img
                src={m.asset_data_url}
                alt={m.text_content ?? m.kind}
                draggable={false}
                className="h-full w-full object-contain"
              />
            ) : m.kind === "text" ? (
              <div
                style={{ borderColor: m.color, color: m.color }}
                className="h-full w-full overflow-hidden rounded border bg-white/95 px-2 py-1 text-xs font-semibold shadow-sm"
              >
                {m.text_content}
              </div>
            ) : null}
          </div>
        );
      })}

      {/* 4. Pinned Sticky Notes */}
      {annotations
        .filter((a) => a.x != null && a.y != null)
        .map((a) => (
          <button
            key={a.id}
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onClickPinnedNote?.(a);
            }}
            style={{ left: `${a.x}%`, top: `${a.y}%` }}
            title={a.note_text}
            className={`pointer-events-auto absolute -translate-x-1/2 -translate-y-1/2 rounded-full border border-amber-500 bg-amber-100 p-1.5 text-amber-800 shadow-md transition hover:scale-110 ${
              focusedItemId === a.id ? "ring-2 ring-[var(--accent-primary)] ring-offset-1" : ""
            }`}
          >
            <StickyNote className="h-3.5 w-3.5" />
          </button>
        ))}

      {/* 5. Interactive Selection & 8-Handle Resize Frame */}
      {tool === "select" && selectedMarkup && selectedBbox && (
        <div
          style={{
            left: `${selectedBbox[0]}%`,
            top: `${selectedBbox[1]}%`,
            width: `${selectedBbox[2]}%`,
            height: `${selectedBbox[3]}%`,
          }}
          onPointerDown={(e) => {
            const [sx, sy] = toPct(e.clientX, e.clientY);
            startDrag(e, selectedMarkup, {
              kind: "move",
              startX: sx,
              startY: sy,
              origBbox: selectedBbox,
            });
          }}
          className="pointer-events-auto absolute cursor-move border-2 border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
        >
          {/* Floating Action Bar */}
          <div
            onPointerDown={(e) => e.stopPropagation()}
            className="absolute -top-8 left-0 flex items-center gap-1 rounded-md border border-slate-200 bg-white px-1.5 py-0.5 text-[10px] text-slate-700 shadow-md"
          >
            <button
              type="button"
              onClick={() =>
                onCommitMarkupChange({
                  ...selectedMarkup,
                  rotation_deg: (selectedMarkup.rotation_deg ?? 0) - 15,
                })
              }
              title="Rotate -15°"
              className="rounded p-1 hover:bg-slate-100"
            >
              <RotateCcw className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={() =>
                onCommitMarkupChange({
                  ...selectedMarkup,
                  rotation_deg: (selectedMarkup.rotation_deg ?? 0) + 15,
                })
              }
              title="Rotate +15°"
              className="rounded p-1 hover:bg-slate-100"
            >
              <RotateCw className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={() => onDuplicateMarkup(selectedMarkup)}
              title="Duplicate"
              className="rounded p-1 hover:bg-slate-100"
            >
              <Copy className="h-3 w-3" />
            </button>
            <button
              type="button"
              onClick={() => {
                onDeleteMarkup(selectedMarkup.id);
                onSelect(null);
              }}
              title="Delete"
              className="rounded p-1 text-rose-600 hover:bg-rose-50"
            >
              <Trash2 className="h-3 w-3" />
            </button>
          </div>

          {/* Corner Resize Handles */}
          {(
            [
              ["nw", "-left-1.5 -top-1.5 cursor-nwse-resize"],
              ["ne", "-right-1.5 -top-1.5 cursor-nesw-resize"],
              ["sw", "-bottom-1.5 -left-1.5 cursor-nesw-resize"],
              ["se", "-bottom-1.5 -right-1.5 cursor-nwse-resize"],
            ] as const
          ).map(([handle, posCls]) => (
            <div
              key={handle}
              onPointerDown={(e) => {
                const [sx, sy] = toPct(e.clientX, e.clientY);
                startDrag(e, selectedMarkup, {
                  kind: "resize",
                  handle,
                  startX: sx,
                  startY: sy,
                  origBbox: selectedBbox,
                });
              }}
              className={`absolute h-3 w-3 rounded-full border-2 border-[var(--accent-primary)] bg-white ${posCls}`}
            />
          ))}
        </div>
      )}
    </div>
  );
};
