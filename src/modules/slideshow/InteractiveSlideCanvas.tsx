import React, { useEffect, useRef, useState } from "react";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  ArrowDown,
  ArrowUp,
  BarChart3,
  Bold,
  Check,
  Compass,
  Copy,
  Italic,
  Pencil,
  Plus,
  Trash2,
  Underline,
  X,
} from "lucide-react";
import { SlideStageRenderer } from "./SlideStageRenderer";
import {
  QUICK_SHAPES,
  type AutoAnimatePair,
  type ChartDataSpec,
  type SlideElement,
  type SlideNode,
} from "./slideBridge";

interface InteractiveSlideCanvasProps {
  deckId?: string;
  slide: SlideNode | null;
  themeId?: string;
  autoAnimatePairs?: AutoAnimatePair[];
  onUpsertElement: (el: SlideElement) => void;
  onDeleteElement: (elementId: string) => void;
  onEditJsxGraph?: (el: SlideElement) => void;
  onSelectionChange?: (elementId: string | null) => void;
  onUndo?: () => void;
  onRedo?: () => void;
}

type HandleMode = "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se";

interface DragState {
  elementId: string;
  mode: HandleMode;
  startX: number;
  startY: number;
  origin: [number, number, number, number];
  draft: [number, number, number, number];
  moved: boolean;
  snapX: boolean;
  snapY: boolean;
}

const LOGICAL_W = 960;
const LOGICAL_H = 540;
const SNAP_THRESHOLD = 8;
const DRAG_DEADZONE_PX = 4;

const HANDLE_SPECS: Array<{ mode: HandleMode; cls: string }> = [
  { mode: "nw", cls: "-left-2.5 -top-2.5 sm:-left-1.5 sm:-top-1.5 cursor-nwse-resize" },
  { mode: "n", cls: "left-1/2 -top-2.5 sm:-top-1.5 -translate-x-1/2 cursor-ns-resize" },
  { mode: "ne", cls: "-right-2.5 -top-2.5 sm:-right-1.5 sm:-top-1.5 cursor-nesw-resize" },
  { mode: "e", cls: "-right-2.5 sm:-right-1.5 top-1/2 -translate-y-1/2 cursor-ew-resize" },
  { mode: "se", cls: "-bottom-2.5 -right-2.5 sm:-bottom-1.5 sm:-right-1.5 cursor-nwse-resize" },
  { mode: "s", cls: "left-1/2 -bottom-2.5 sm:-bottom-1.5 -translate-x-1/2 cursor-ns-resize" },
  { mode: "sw", cls: "-bottom-2.5 -left-2.5 sm:-bottom-1.5 sm:-left-1.5 cursor-nesw-resize" },
  { mode: "w", cls: "-left-2.5 sm:-left-1.5 top-1/2 -translate-y-1/2 cursor-ew-resize" },
];

export const InteractiveSlideCanvas: React.FC<InteractiveSlideCanvasProps> = ({
  deckId,
  slide,
  themeId,
  autoAnimatePairs,
  onUpsertElement,
  onDeleteElement,
  onEditJsxGraph,
  onSelectionChange,
  onUndo,
  onRedo,
}) => {
  const overlayRef = useRef<HTMLDivElement | null>(null);
  const lastTapRef = useRef<{ id: string; at: number }>({ id: "", at: 0 });
  const editingCancelRef = useRef(false);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [textDraft, setTextDraft] = useState("");
  const [tableDraft, setTableDraft] = useState<string[][] | null>(null);
  const [chartDraft, setChartDraft] = useState<ChartDataSpec | null>(null);
  const [drag, setDrag] = useState<DragState | null>(null);
  const dragRef = useRef<DragState | null>(null);
  dragRef.current = drag;

  const elements = slide?.elements ?? [];
  const selectedEl = elements.find((e) => e.id === selectedId) ?? null;

  useEffect(() => {
    onSelectionChange?.(selectedId);
  }, [selectedId, onSelectionChange]);

  useEffect(() => {
    setSelectedId(null);
    setEditingId(null);
    setTableDraft(null);
    setChartDraft(null);
    setDrag(null);
  }, [slide?.id]);

  // Keyboard shortcuts: Delete/Backspace, Arrow nudge, Cmd/Ctrl+Z/Shift+Z
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      const tag = (ev.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || editingId !== null) return;
      if ((ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === "z") {
        ev.preventDefault();
        if (ev.shiftKey) onRedo?.();
        else onUndo?.();
        return;
      }
      if (!selectedEl) return;
      if (ev.key === "Delete" || ev.key === "Backspace") {
        ev.preventDefault();
        setSelectedId(null);
        onDeleteElement(selectedEl.id);
      } else if (["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(ev.key)) {
        ev.preventDefault();
        const step = ev.shiftKey ? 10 : 2;
        const [x, y, w, h] = selectedEl.rect;
        const dx = ev.key === "ArrowLeft" ? -step : ev.key === "ArrowRight" ? step : 0;
        const dy = ev.key === "ArrowUp" ? -step : ev.key === "ArrowDown" ? step : 0;
        onUpsertElement({ ...selectedEl, rect: [x + dx, y + dy, w, h] });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [selectedEl, editingId, onDeleteElement, onUpsertElement, onUndo, onRedo]);

  // Pointer drag/resize loop with 8px center snap guides
  useEffect(() => {
    if (!drag) return;
    const onMove = (ev: PointerEvent) => {
      const box = overlayRef.current;
      const cur = dragRef.current;
      if (!box || !cur) return;
      const rect = box.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return;

      const rawDx = ev.clientX - cur.startX;
      const rawDy = ev.clientY - cur.startY;
      if (!cur.moved && cur.mode === "move" && Math.hypot(rawDx, rawDy) < DRAG_DEADZONE_PX) {
        return;
      }
      const dx = (rawDx / rect.width) * LOGICAL_W;
      const dy = (rawDy / rect.height) * LOGICAL_H;
      const [ox, oy, ow, oh] = cur.origin;
      const minSz = 24;
      let nx = ox;
      let ny = oy;
      let nw = ow;
      let nh = oh;
      let snapX = false;
      let snapY = false;

      if (cur.mode === "move") {
        nx = ox + dx;
        ny = oy + dy;
        const centerX = nx + nw / 2;
        const centerY = ny + nh / 2;
        if (Math.abs(centerX - LOGICAL_W / 2) <= SNAP_THRESHOLD) {
          nx = LOGICAL_W / 2 - nw / 2;
          snapX = true;
        }
        if (Math.abs(centerY - LOGICAL_H / 2) <= SNAP_THRESHOLD) {
          ny = LOGICAL_H / 2 - nh / 2;
          snapY = true;
        }
      } else {
        if (cur.mode.includes("e")) nw = Math.max(minSz, ow + dx);
        if (cur.mode.includes("w")) {
          const nextW = Math.max(minSz, ow - dx);
          nx = ox + (ow - nextW);
          nw = nextW;
        }
        if (cur.mode.includes("s")) nh = Math.max(minSz, oh + dy);
        if (cur.mode.includes("n")) {
          const nextH = Math.max(minSz, oh - dy);
          ny = oy + (oh - nextH);
          nh = nextH;
        }
        if (ev.shiftKey && ow > 0 && oh > 0) {
          const ratio = ow / oh;
          nh = Math.max(minSz, nw / ratio);
        }
      }

      setDrag({
        ...cur,
        moved: true,
        draft: [Math.round(nx), Math.round(ny), Math.round(nw), Math.round(nh)],
        snapX,
        snapY,
      });
    };

    const onUp = () => {
      const cur = dragRef.current;
      setDrag(null);
      if (!cur || !cur.moved) return;
      const el = elements.find((e) => e.id === cur.elementId);
      if (!el) return;
      const changed = cur.draft.some((v, i) => Math.abs(v - cur.origin[i]) >= 1);
      if (changed) {
        onUpsertElement({ ...el, rect: cur.draft });
      }
    };

    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("pointercancel", onUp);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("pointercancel", onUp);
    };
  }, [Boolean(drag), elements, onUpsertElement]);

  const startEdit = (el: SlideElement) => {
    setSelectedId(el.id);
    if (el.kind === "table") {
      setEditingId(el.id);
      setTableDraft(
        (el.table_cells && el.table_cells.length > 0
          ? el.table_cells
          : [
              ["Header 1", "Header 2"],
              ["Value 1", "Value 2"],
            ]
        ).map((r) => [...r])
      );
      return;
    }
    if (el.kind === "chart") {
      setChartDraft(
        el.chart_data
          ? {
              ...el.chart_data,
              categories: [...el.chart_data.categories],
              series: el.chart_data.series.map((s) => ({ ...s, values: [...s.values] })),
            }
          : {
              chart_type: "columnClustered",
              title: "Chart",
              categories: ["Q1", "Q2", "Q3", "Q4"],
              series: [{ name: "Series 1", values: [42, 68, 54, 86] }],
            }
      );
      return;
    }
    if (el.kind === "picture") return;
    if (el.kind === "jsxgraph") {
      onEditJsxGraph?.(el);
      return;
    }
    setEditingId(el.id);
    setTextDraft(el.text ?? "");
  };

  const commitEdit = () => {
    if (!editingId) return;
    const el = elements.find((e) => e.id === editingId);
    if (el?.kind === "table" && tableDraft) {
      setEditingId(null);
      setTableDraft(null);
      onUpsertElement({ ...el, table_cells: tableDraft });
      return;
    }
    const nextText = textDraft;
    setEditingId(null);
    if (el && (el.text ?? "") !== nextText) {
      onUpsertElement({ ...el, text: nextText });
    }
  };

  const startDrag = (ev: React.PointerEvent, el: SlideElement, mode: HandleMode) => {
    if (editingId === el.id || ev.button !== 0) return;
    ev.stopPropagation();
    // Only preventDefault on resize handles — calling preventDefault on move
    // pointerdown suppresses dblclick and textarea focus on macOS WKWebView / Android Chrome.
    if (mode !== "move") {
      ev.preventDefault();
      (ev.currentTarget as HTMLElement).setPointerCapture?.(ev.pointerId);
    }
    setSelectedId(el.id);
    setDrag({
      elementId: el.id,
      mode,
      startX: ev.clientX,
      startY: ev.clientY,
      origin: [...el.rect] as [number, number, number, number],
      draft: [...el.rect] as [number, number, number, number],
      moved: false,
      snapX: false,
      snapY: false,
    });
  };

  const duplicateSelected = () => {
    if (!selectedEl) return;
    const copy: SlideElement = {
      ...selectedEl,
      id: `el_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 6)}`,
      rect: [
        selectedEl.rect[0] + 24,
        selectedEl.rect[1] + 24,
        selectedEl.rect[2],
        selectedEl.rect[3],
      ],
      z_index: (Math.max(0, ...elements.map((e) => e.z_index)) || 0) + 1,
    };
    onUpsertElement(copy);
    setSelectedId(copy.id);
  };

  return (
    <div className="space-y-2">
      {/* Persistent Inspector Bar (horizontally scrollable on phone, wraps on desktop) */}
      <div className="flex min-h-[40px] flex-nowrap items-center gap-1.5 overflow-x-auto no-scrollbar rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px] shadow-sm sm:flex-wrap sm:overflow-visible">
        {!selectedEl ? (
          <span className="whitespace-nowrap text-[11px] text-[var(--text-muted)]">
            Tap an object to select • Double-tap text, table, or chart to edit
          </span>
        ) : (
          <>
          <span className="rounded bg-[var(--bg-canvas)] px-1.5 py-0.5 font-mono text-[10px] uppercase text-[var(--text-muted)]">
            {selectedEl.kind}
          </span>
          <button
            type="button"
            onClick={() => startEdit(selectedEl)}
            className="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-default)] px-2 hover:bg-[var(--bg-hover)]"
            title="Edit Text"
          >
            <Pencil className="h-3 w-3" /> Edit
          </button>
          <input
            type="number"
            min={10}
            max={120}
            value={Math.round(selectedEl.font_size ?? 22)}
            onChange={(e) =>
              onUpsertElement({ ...selectedEl, font_size: Number(e.target.value) || 22 })
            }
            className="h-6 w-12 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-center font-mono text-[11px]"
            title="Font Size"
          />
          <button
            type="button"
            onClick={() => onUpsertElement({ ...selectedEl, bold: !selectedEl.bold })}
            className={`rounded p-1 ${selectedEl.bold ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"}`}
            title="Bold"
          >
            <Bold className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => onUpsertElement({ ...selectedEl, italic: !selectedEl.italic })}
            className={`rounded p-1 ${selectedEl.italic ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"}`}
            title="Italic"
          >
            <Italic className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => onUpsertElement({ ...selectedEl, underline: !selectedEl.underline })}
            className={`rounded p-1 ${selectedEl.underline ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"}`}
            title="Underline"
          >
            <Underline className="h-3.5 w-3.5" />
          </button>
          {(["left", "center", "right"] as const).map((al) => {
            const Icon = al === "left" ? AlignLeft : al === "center" ? AlignCenter : AlignRight;
            return (
              <button
                key={al}
                type="button"
                onClick={() => onUpsertElement({ ...selectedEl, align: al })}
                className={`rounded p-1 ${selectedEl.align === al ? "bg-[var(--bg-active)] text-[var(--accent-primary)]" : "hover:bg-[var(--bg-hover)]"}`}
                title={`Align ${al}`}
              >
                <Icon className="h-3.5 w-3.5" />
              </button>
            );
          })}
          <input
            type="color"
            value={selectedEl.text_color || "#1A1C19"}
            onChange={(e) => onUpsertElement({ ...selectedEl, text_color: e.target.value })}
            className="h-6 w-6 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0"
            title="Text Color"
          />
          <input
            type="color"
            value={selectedEl.fill_color || "#FFFFFF"}
            onChange={(e) => onUpsertElement({ ...selectedEl, fill_color: e.target.value })}
            className="h-6 w-6 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0"
            title="Fill Color"
          />
          <button
            type="button"
            onClick={() => onUpsertElement({ ...selectedEl, fill_color: null })}
            className="rounded border border-[var(--border-default)] px-1.5 py-0.5 text-[10px] hover:bg-[var(--bg-hover)]"
            title="Transparent Fill (clear background)"
          >
            No Fill
          </button>
          <input
            type="color"
            value={selectedEl.stroke_color || "#1B4D3E"}
            onChange={(e) => onUpsertElement({ ...selectedEl, stroke_color: e.target.value })}
            className="h-6 w-6 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0"
            title="Stroke / Border Color"
          />
          {selectedEl.kind === "shape" && (
            <select
              value={selectedEl.shape_preset || "roundRect"}
              onChange={(e) => onUpsertElement({ ...selectedEl, shape_preset: e.target.value })}
              className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
              title="Shape Preset"
            >
              {QUICK_SHAPES.map((s) => (
                <option key={s.preset} value={s.preset}>
                  {s.label}
                </option>
              ))}
            </select>
          )}
          {selectedEl.kind === "code" && (
            <select
              value={selectedEl.code_lang || "python"}
              onChange={(e) => onUpsertElement({ ...selectedEl, code_lang: e.target.value })}
              className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
              title="Code Language"
            >
              {["python", "javascript", "typescript", "rust", "sql", "html", "css", "bash"].map(
                (lang) => (
                  <option key={lang} value={lang}>
                    {lang}
                  </option>
                )
              )}
            </select>
          )}
          {selectedEl.kind === "chart" && (
            <button
              type="button"
              onClick={() => startEdit(selectedEl)}
              className="inline-flex h-6 items-center gap-1 rounded border border-[var(--border-default)] px-2 hover:bg-[var(--bg-hover)]"
              title="Edit Chart Data"
            >
              <BarChart3 className="h-3 w-3" /> Chart Data
            </button>
          )}
          {selectedEl.kind === "jsxgraph" && onEditJsxGraph && (
            <button
              type="button"
              onClick={() => onEditJsxGraph(selectedEl)}
              className="inline-flex h-6 items-center gap-1 rounded border border-[var(--accent-primary)]/50 bg-[var(--accent-subtle)] px-2 font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
              title="Edit Interactive JSXGraph"
            >
              <Compass className="h-3 w-3" /> Edit Graph
            </button>
          )}
          <label className="inline-flex items-center gap-1 text-[10px] text-[var(--text-muted)]">
            Step
            <input
              type="number"
              min={0}
              max={9}
              value={selectedEl.fragment_order ?? 0}
              onChange={(e) => {
                const v = Number(e.target.value);
                onUpsertElement({
                  ...selectedEl,
                  fragment_order: v > 0 ? v : null,
                  fragment_effect: v > 0 ? selectedEl.fragment_effect || "fade-up" : null,
                });
              }}
              className="h-6 w-10 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-center font-mono text-[11px]"
              title="Fragment step (0 = always visible, 1..9 = click reveal)"
            />
          </label>
          {selectedEl.fragment_order ? (
            <select
              value={selectedEl.fragment_effect || "fade-up"}
              onChange={(e) =>
                onUpsertElement({ ...selectedEl, fragment_effect: e.target.value })
              }
              className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
              title="Fragment Effect"
            >
              <option value="fade-in">Fade In</option>
              <option value="fade-up">Fade Up</option>
              <option value="highlight">Highlight</option>
              <option value="strike">Strike</option>
              <option value="grow">Grow</option>
            </select>
          ) : null}
          <input
            value={selectedEl.auto_animate_id ?? ""}
            onChange={(e) =>
              onUpsertElement({
                ...selectedEl,
                auto_animate_id: e.target.value.trim() || null,
              })
            }
            placeholder="Morph ID"
            className="h-6 w-20 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 text-[10px]"
            title="Explicit Auto-Animate ID"
          />
          <button
            type="button"
            onClick={() => onUpsertElement({ ...selectedEl, z_index: selectedEl.z_index + 1 })}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            title="Bring Forward"
          >
            <ArrowUp className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() =>
              onUpsertElement({ ...selectedEl, z_index: Math.max(1, selectedEl.z_index - 1) })
            }
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            title="Send Backward"
          >
            <ArrowDown className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={duplicateSelected}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            title="Duplicate"
          >
            <Copy className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={() => {
              setSelectedId(null);
              onDeleteElement(selectedEl.id);
            }}
            className="ml-auto inline-flex h-6 items-center gap-1 rounded border border-[var(--status-danger)]/40 px-2 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
            title="Delete object (Delete)"
          >
            <Trash2 className="h-3 w-3" /> Delete
          </button>
          </>
        )}
      </div>

      {/* Unified Slide Stage + Direct Manipulation Overlay */}
      <SlideStageRenderer
        deckId={deckId}
        slide={slide}
        themeId={themeId}
        mode="edit"
        autoAnimatePairs={autoAnimatePairs}
      >
        <div
          ref={overlayRef}
          onClick={() => {
            if (editingId !== null) {
              commitEdit();
            } else {
              setSelectedId(null);
            }
          }}
          className="absolute inset-0 z-50"
        >
          {/* Snap Guides */}
          {drag?.snapX && (
            <div className="pointer-events-none absolute inset-y-0 left-1/2 w-[2px] -translate-x-1/2 bg-sky-500/80" />
          )}
          {drag?.snapY && (
            <div className="pointer-events-none absolute inset-x-0 top-1/2 h-[2px] -translate-y-1/2 bg-sky-500/80" />
          )}

          {elements.map((el) => {
            const isDragging = drag?.elementId === el.id;
            const [x, y, w, h] = isDragging ? drag.draft : el.rect;
            const isSelected = selectedId === el.id;
            const isEditing = editingId === el.id;

            return (
              <div
                key={el.id}
                data-element-id={el.id}
                style={{
                  left: `${x}px`,
                  top: `${y}px`,
                  width: `${w}px`,
                  height: `${h}px`,
                  zIndex: isEditing ? 90 : isSelected ? 80 : el.z_index,
                }}
                onClick={(ev) => {
                  ev.stopPropagation();
                  if (isEditing) return;
                  const now = performance.now();
                  if (lastTapRef.current.id === el.id && now - lastTapRef.current.at < 420) {
                    lastTapRef.current = { id: "", at: 0 };
                    startEdit(el);
                    return;
                  }
                  lastTapRef.current = { id: el.id, at: now };
                  setSelectedId(el.id);
                }}
                onDoubleClick={(ev) => {
                  ev.stopPropagation();
                  lastTapRef.current = { id: "", at: 0 };
                  startEdit(el);
                }}
                onPointerDown={(ev) => startDrag(ev, el, "move")}
                className={`absolute rounded-[4px] ${
                  isEditing
                    ? "cursor-text ring-2 ring-[var(--accent-primary)]"
                    : isSelected
                      ? "touch-none cursor-move ring-2 ring-[var(--accent-primary)]"
                      : "touch-none cursor-move hover:ring-1 hover:ring-[var(--accent-primary)]/60"
                }`}
              >
                {el.fragment_order ? (
                  <span className="pointer-events-none absolute -right-2 -top-2 flex h-5 w-5 items-center justify-center rounded-full bg-[var(--accent-primary)] text-[10px] font-bold text-[var(--text-on-accent)] shadow">
                    {el.fragment_order}
                  </span>
                ) : null}

                {isEditing && el.kind === "table" && tableDraft && (
                  <div
                    onPointerDown={(ev) => ev.stopPropagation()}
                    onClick={(ev) => ev.stopPropagation()}
                    className="relative flex h-full w-full flex-col rounded border border-[var(--accent-primary)] bg-white p-2 shadow-xl"
                  >
                    <div className="mb-1 flex items-center justify-between text-[10px] text-slate-600">
                      <div className="flex gap-1">
                        <button
                          type="button"
                          onClick={() =>
                            setTableDraft((prev) =>
                              prev ? [...prev, new Array(prev[0]?.length || 2).fill("")] : prev
                            )
                          }
                          className="inline-flex items-center gap-0.5 rounded border border-slate-300 px-1.5 py-0.5 hover:bg-slate-100"
                        >
                          <Plus className="h-2.5 w-2.5" /> Row
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            setTableDraft((prev) =>
                              prev && prev.length > 1 ? prev.slice(0, -1) : prev
                            )
                          }
                          className="rounded border border-slate-300 px-1.5 py-0.5 hover:bg-slate-100"
                        >
                          - Row
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            setTableDraft((prev) =>
                              prev ? prev.map((r) => [...r, ""]) : prev
                            )
                          }
                          className="inline-flex items-center gap-0.5 rounded border border-slate-300 px-1.5 py-0.5 hover:bg-slate-100"
                        >
                          <Plus className="h-2.5 w-2.5" /> Col
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            setTableDraft((prev) =>
                              prev && (prev[0]?.length ?? 0) > 1
                                ? prev.map((r) => r.slice(0, -1))
                                : prev
                            )
                          }
                          className="rounded border border-slate-300 px-1.5 py-0.5 hover:bg-slate-100"
                        >
                          - Col
                        </button>
                      </div>
                      <div className="flex gap-1">
                        <button
                          type="button"
                          onClick={commitEdit}
                          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-2 py-0.5 font-medium text-white"
                        >
                          <Check className="h-3 w-3" /> Done
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            setEditingId(null);
                            setTableDraft(null);
                          }}
                          className="rounded p-0.5 text-slate-500 hover:bg-slate-100"
                        >
                          <X className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                    <div className="flex-1 overflow-auto">
                      <table className="h-full w-full border-collapse text-xs">
                        <tbody>
                          {tableDraft.map((row, ri) => (
                            <tr key={ri}>
                              {row.map((cell, ci) => (
                                <td key={ci} className="border border-slate-300 p-0.5">
                                  <input
                                    dir="auto"
                                    value={cell}
                                    onChange={(e) => {
                                      const val = e.target.value;
                                      setTableDraft((prev) =>
                                        prev
                                          ? prev.map((r, rIdx) =>
                                              rIdx === ri
                                                ? r.map((c, cIdx) => (cIdx === ci ? val : c))
                                                : r
                                            )
                                          : prev
                                      );
                                    }}
                                    className={`w-full bg-transparent px-1.5 py-1 text-slate-900 focus:bg-sky-50 focus:outline-none ${
                                      ri === 0 ? "font-semibold" : ""
                                    }`}
                                  />
                                </td>
                              ))}
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}

                {isEditing && el.kind !== "table" && (
                  <div
                    onPointerDown={(ev) => ev.stopPropagation()}
                    onClick={(ev) => ev.stopPropagation()}
                    className="relative h-full w-full"
                  >
                    <textarea
                      autoFocus
                      dir="auto"
                      value={textDraft}
                      onChange={(ev) => setTextDraft(ev.target.value)}
                      onBlur={() => {
                        if (editingCancelRef.current) {
                          editingCancelRef.current = false;
                          return;
                        }
                        commitEdit();
                      }}
                      onKeyDown={(ev) => {
                        if (ev.key === "Escape") {
                          ev.preventDefault();
                          editingCancelRef.current = true;
                          setEditingId(null);
                        } else if ((ev.metaKey || ev.ctrlKey) && ev.key === "Enter") {
                          ev.preventDefault();
                          commitEdit();
                        }
                      }}
                      className="h-full w-full resize-none rounded border-0 bg-white px-3 py-2 leading-snug text-slate-900 shadow-lg focus:outline-none"
                      style={{
                        fontSize: `${el.font_size ?? 22}px`,
                        fontWeight: el.bold ? 700 : 400,
                        fontStyle: el.italic ? "italic" : "normal",
                        textDecoration: el.underline ? "underline" : "none",
                        textAlign: (el.align as React.CSSProperties["textAlign"]) || "left",
                      }}
                    />
                    <div
                      className={`absolute right-0 flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 py-0.5 shadow-md ${
                        y + h > LOGICAL_H - 44 ? "top-1.5 right-1.5" : "-bottom-8"
                      }`}
                    >
                      <button
                        type="button"
                        onPointerDown={(ev) => {
                          ev.preventDefault();
                          commitEdit();
                        }}
                        className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-2 py-0.5 text-[11px] font-medium text-[var(--text-on-accent)]"
                      >
                        <Check className="h-3 w-3" /> Save
                      </button>
                      <button
                        type="button"
                        onPointerDown={(ev) => {
                          ev.preventDefault();
                          editingCancelRef.current = true;
                          setEditingId(null);
                        }}
                        className="rounded p-0.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                        aria-label="Cancel edit"
                      >
                        <X className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                )}

                {isSelected &&
                  !isEditing &&
                  HANDLE_SPECS.map((hSpec) => (
                    <div
                      key={hSpec.mode}
                      onPointerDown={(ev) => startDrag(ev, el, hSpec.mode)}
                      className={`absolute h-5 w-5 touch-none rounded-full border-2 border-[var(--accent-primary)] bg-white shadow sm:h-3 sm:w-3 ${hSpec.cls}`}
                    />
                  ))}
              </div>
            );
          })}
        </div>
      </SlideStageRenderer>

      {/* Inline Chart Data Editor Modal */}
      {chartDraft && selectedEl && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
          <div className="w-full max-w-md space-y-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-4 text-xs shadow-2xl">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">Edit Chart Data</h3>
              <button
                type="button"
                onClick={() => setChartDraft(null)}
                className="rounded p-1 hover:bg-[var(--bg-hover)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <label className="block space-y-1">
              <span className="font-medium">Chart Title</span>
              <input
                value={chartDraft.title}
                onChange={(e) => setChartDraft({ ...chartDraft, title: e.target.value })}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
            <label className="block space-y-1">
              <span className="font-medium">Chart Type</span>
              <select
                value={chartDraft.chart_type}
                onChange={(e) => setChartDraft({ ...chartDraft, chart_type: e.target.value })}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              >
                {[
                  "columnClustered",
                  "barClustered",
                  "line",
                  "area",
                  "pie",
                  "doughnut",
                  "scatter",
                  "radar",
                  "funnel",
                  "treemap",
                ].map((ct) => (
                  <option key={ct} value={ct}>
                    {ct}
                  </option>
                ))}
              </select>
            </label>
            <label className="block space-y-1">
              <span className="font-medium">Categories (comma-separated)</span>
              <input
                value={chartDraft.categories.join(", ")}
                onChange={(e) =>
                  setChartDraft({
                    ...chartDraft,
                    categories: e.target.value
                      .split(",")
                      .map((s) => s.trim())
                      .filter(Boolean),
                  })
                }
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
            <label className="block space-y-1">
              <span className="font-medium">Series 1 Values (comma-separated numbers)</span>
              <input
                value={(chartDraft.series[0]?.values ?? []).join(", ")}
                onChange={(e) => {
                  const vals = e.target.value
                    .split(",")
                    .map((s) => parseFloat(s.trim()))
                    .filter((n) => !Number.isNaN(n));
                  const nextSeries = [...chartDraft.series];
                  nextSeries[0] = {
                    ...(nextSeries[0] ?? { name: "Series 1" }),
                    values: vals,
                  };
                  setChartDraft({ ...chartDraft, series: nextSeries });
                }}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setChartDraft(null)}
                className="rounded border border-[var(--border-default)] px-3 py-1.5"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => {
                  onUpsertElement({ ...selectedEl, chart_data: chartDraft });
                  setChartDraft(null);
                }}
                className="rounded bg-[var(--accent-primary)] px-3.5 py-1.5 font-medium text-[var(--text-on-accent)]"
              >
                Save Chart
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
