import React from "react";
import {
  MousePointer2,
  Hand,
  Square,
  Circle,
  Diamond,
  ArrowRight,
  Minus,
  Pencil,
  Type,
  Frame,
  Eraser,
  Undo2,
  Redo2,
  Maximize2,
  Trash2,
} from "lucide-react";

export type RustCanvasTool =
  | "select"
  | "hand"
  | "rectangle"
  | "ellipse"
  | "diamond"
  | "arrow"
  | "line"
  | "freedraw"
  | "text"
  | "frame"
  | "eraser";

interface CanvasToolbarProps {
  tool: RustCanvasTool;
  onToolChange: (tool: RustCanvasTool) => void;
  strokeColor: string;
  onStrokeColorChange: (c: string) => void;
  bgColor: string;
  onBgColorChange: (c: string) => void;
  strokeWidth: number;
  onStrokeWidthChange: (w: number) => void;
  roughness: number;
  onRoughnessChange: (r: number) => void;
  onUndo: () => void;
  onRedo: () => void;
  onFit: () => void;
  onDelete: () => void;
}

const TOOLS: { id: RustCanvasTool; label: string; icon: React.ComponentType<{ className?: string }>; key: string }[] = [
  { id: "select", label: "Select (V)", icon: MousePointer2, key: "V" },
  { id: "hand", label: "Pan (H)", icon: Hand, key: "H" },
  { id: "rectangle", label: "Rectangle (R)", icon: Square, key: "R" },
  { id: "ellipse", label: "Ellipse (O)", icon: Circle, key: "O" },
  { id: "diamond", label: "Diamond (D)", icon: Diamond, key: "D" },
  { id: "arrow", label: "Arrow (A)", icon: ArrowRight, key: "A" },
  { id: "line", label: "Line (L)", icon: Minus, key: "L" },
  { id: "freedraw", label: "Draw (P)", icon: Pencil, key: "P" },
  { id: "text", label: "Text (T)", icon: Type, key: "T" },
  { id: "frame", label: "Frame (F)", icon: Frame, key: "F" },
  { id: "eraser", label: "Eraser (E)", icon: Eraser, key: "E" },
];

const STROKE_SWATCHES = ["#1e293b", "#4338ca", "#0369a1", "#15803d", "#b45309", "#be123c"];
const FILL_SWATCHES = ["transparent", "#e0e7ff", "#fef3c7", "#dcfce7", "#e0f2fe", "#fce7f3"];

export const CanvasToolbar: React.FC<CanvasToolbarProps> = ({
  tool,
  onToolChange,
  strokeColor,
  onStrokeColorChange,
  bgColor,
  onBgColorChange,
  strokeWidth,
  onStrokeWidthChange,
  roughness,
  onRoughnessChange,
  onUndo,
  onRedo,
  onFit,
  onDelete,
}) => {
  return (
    <div className="pointer-events-none absolute inset-x-0 top-3 z-20 flex flex-col items-center gap-2 px-3">
      <div className="pointer-events-auto flex items-center gap-1 rounded-xl border border-slate-200 dark:border-slate-700 bg-white/95 dark:bg-slate-900/95 px-2 py-1.5 shadow-lg backdrop-blur-md">
        {TOOLS.map((t) => {
          const Icon = t.icon;
          const active = tool === t.id;
          return (
            <button
              key={t.id}
              onClick={() => onToolChange(t.id)}
              title={t.label}
              className={`p-1.5 rounded-lg transition ${
                active
                  ? "bg-indigo-600 text-white shadow-sm"
                  : "text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800"
              }`}
            >
              <Icon className="w-4 h-4" />
            </button>
          );
        })}
        <div className="mx-1 h-5 w-px bg-slate-200 dark:bg-slate-700" />
        <button onClick={onUndo} title="Undo (Cmd/Ctrl+Z)" className="p-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800">
          <Undo2 className="w-4 h-4" />
        </button>
        <button onClick={onRedo} title="Redo (Cmd/Ctrl+Shift+Z)" className="p-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800">
          <Redo2 className="w-4 h-4" />
        </button>
        <button onClick={onFit} title="Fit to Viewport" className="p-1.5 rounded-lg text-slate-600 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800">
          <Maximize2 className="w-4 h-4" />
        </button>
        <button onClick={onDelete} title="Delete Selected" className="p-1.5 rounded-lg text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40">
          <Trash2 className="w-4 h-4" />
        </button>
      </div>

      <div className="pointer-events-auto flex items-center gap-3 rounded-lg border border-slate-200 dark:border-slate-700 bg-white/90 dark:bg-slate-900/90 px-3 py-1 text-[11px] shadow backdrop-blur-md">
        <div className="flex items-center gap-1">
          <span className="text-slate-500 mr-1">Stroke</span>
          {STROKE_SWATCHES.map((c) => (
            <button
              key={c}
              onClick={() => onStrokeColorChange(c)}
              className={`w-4 h-4 rounded-full border ${strokeColor === c ? "ring-2 ring-indigo-500 scale-110" : "border-slate-300"}`}
              style={{ backgroundColor: c }}
              title={c}
            />
          ))}
        </div>
        <div className="flex items-center gap-1">
          <span className="text-slate-500 mr-1">Fill</span>
          {FILL_SWATCHES.map((c) => (
            <button
              key={c}
              onClick={() => onBgColorChange(c)}
              className={`w-4 h-4 rounded-full border ${bgColor === c ? "ring-2 ring-indigo-500 scale-110" : "border-slate-300"}`}
              style={{ backgroundColor: c === "transparent" ? undefined : c }}
              title={c}
            >
              {c === "transparent" && <span className="block text-[9px] leading-none text-rose-500">/</span>}
            </button>
          ))}
        </div>
        <label className="flex items-center gap-1 text-slate-500">
          Width
          <input
            type="range"
            min={1}
            max={6}
            step={1}
            value={strokeWidth}
            onChange={(e) => onStrokeWidthChange(Number(e.target.value))}
            className="w-14 accent-indigo-600"
          />
        </label>
        <label className="flex items-center gap-1 text-slate-500">
          Style
          <select
            value={roughness}
            onChange={(e) => onRoughnessChange(Number(e.target.value))}
            className="rounded border border-slate-200 dark:border-slate-700 bg-transparent px-1 py-0.5 text-[11px]"
          >
            <option value={0}>Crisp</option>
            <option value={1}>Hand-drawn</option>
            <option value={2}>Sketch</option>
          </select>
        </label>
      </div>
    </div>
  );
};
