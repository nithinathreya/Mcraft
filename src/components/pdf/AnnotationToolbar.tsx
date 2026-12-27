import React, { useState } from "react";
import {
  ArrowUpRight,
  ChevronDown,
  Circle,
  Download,
  Eraser,
  Highlighter,
  MousePointer2,
  Pen,
  PenTool,
  Redo2,
  Sigma,
  Square,
  SquareDashed,
  StickyNote,
  Strikethrough,
  Type,
  Underline,
  Undo2,
} from "lucide-react";
import type { PdfToolId } from "./InteractiveOverlay";

const COLORS = [
  { hex: "#E11D48", name: "Red" },
  { hex: "#4F46E5", name: "Indigo" },
  { hex: "#059669", name: "Emerald" },
  { hex: "#D97706", name: "Amber" },
  { hex: "#0F172A", name: "Ink" },
  { hex: "#FDE047", name: "Yellow" },
];

interface AnnotationToolbarProps {
  tool: PdfToolId;
  onSelectTool: (t: PdfToolId) => void;
  color: string;
  onChangeColor: (c: string) => void;
  strokeWidth: number;
  onChangeStrokeWidth: (w: number) => void;
  canUndo: boolean;
  canRedo: boolean;
  onUndo: () => void;
  onRedo: () => void;
  onOpenSignPad: () => void;
  onOpenEquationModal: () => void;
  onExportFullPdf: () => void;
  onExportAnnotatedPagesPdf: () => void;
  onExportPagePng: () => void;
  onOpenWatermarkModal: () => void;
  exporting?: boolean;
  compactGrading?: boolean;
}

export const AnnotationToolbar: React.FC<AnnotationToolbarProps> = ({
  tool,
  onSelectTool,
  color,
  onChangeColor,
  strokeWidth,
  onChangeStrokeWidth,
  canUndo,
  canRedo,
  onUndo,
  onRedo,
  onOpenSignPad,
  onOpenEquationModal,
  onExportFullPdf,
  onExportAnnotatedPagesPdf,
  onExportPagePng,
  onOpenWatermarkModal,
  exporting = false,
  compactGrading = false,
}) => {
  const [exportMenuOpen, setExportMenuOpen] = useState(false);

  const tools: { id: PdfToolId; label: string; icon: React.ComponentType<{ className?: string }> }[] =
    compactGrading
      ? [
          { id: "select", label: "Select / Move", icon: MousePointer2 },
          { id: "pen", label: "Red Pen", icon: Pen },
          { id: "box", label: "Box", icon: Square },
          { id: "circle", label: "Circle", icon: Circle },
          { id: "arrow", label: "Arrow", icon: ArrowUpRight },
          { id: "text", label: "Comment", icon: Type },
          { id: "eraser", label: "Erase", icon: Eraser },
        ]
      : [
          { id: "select", label: "Select / Move", icon: MousePointer2 },
          { id: "highlight", label: "Text Highlight", icon: Highlighter },
          { id: "area_highlight", label: "Area Highlight", icon: SquareDashed },
          { id: "pen", label: "Freehand Pen", icon: Pen },
          { id: "box", label: "Rectangle", icon: Square },
          { id: "circle", label: "Circle / Ellipse", icon: Circle },
          { id: "arrow", label: "Arrow", icon: ArrowUpRight },
          { id: "underline", label: "Underline", icon: Underline },
          { id: "strikethrough", label: "Strikethrough", icon: Strikethrough },
          { id: "text", label: "Text Callout", icon: Type },
          { id: "note", label: "Pin Sticky Note", icon: StickyNote },
          { id: "eraser", label: "Eraser", icon: Eraser },
        ];

  return (
    <div className="flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-xs sm:px-3 sm:py-2">
      <div className="flex min-w-0 flex-1 flex-nowrap items-center gap-1 overflow-x-auto no-scrollbar lg:flex-wrap lg:overflow-visible">
        {tools.map((item) => {
          const Icon = item.icon;
          const active = tool === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectTool(item.id)}
              title={item.label}
              className={`inline-flex shrink-0 items-center gap-1 rounded-[var(--radius-sm)] px-2 py-1.5 font-medium transition sm:py-1 ${
                active
                  ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {!compactGrading && <span className="hidden xl:inline">{item.label}</span>}
            </button>
          );
        })}

        <div className="mx-1 h-4 w-px shrink-0 bg-[var(--border-default)]" />

        {/* Sign / Stamps & Equation */}
        <button
          type="button"
          onClick={onOpenSignPad}
          title="Signature & Classroom Stamps (✓, ✗, ½, Board Imp.)"
          className="inline-flex shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] sm:py-1"
        >
          <PenTool className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
          <span className="whitespace-nowrap">Sign</span>
        </button>

        {!compactGrading && (
          <button
            type="button"
            onClick={onOpenEquationModal}
            title="Place Math / Science Equation Stamp"
            className="inline-flex shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] sm:py-1"
          >
            <Sigma className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <span className="hidden lg:inline">Equation</span>
          </button>
        )}

        <div className="mx-1 h-4 w-px shrink-0 bg-[var(--border-default)]" />

        <div className="flex shrink-0 items-center gap-1">
          {COLORS.map((c) => (
            <button
              key={c.hex}
              type="button"
              onClick={() => onChangeColor(c.hex)}
              title={c.name}
              style={{ backgroundColor: c.hex }}
              className={`h-5 w-5 rounded-full border border-black/15 sm:h-4 sm:w-4 ${
                color === c.hex ? "ring-2 ring-[var(--accent-primary)] ring-offset-1" : ""
              }`}
            />
          ))}
        </div>

        <label className="hidden shrink-0 items-center gap-1 text-[11px] text-[var(--text-muted)] sm:flex">
          <span>Size</span>
          <input
            type="range"
            min={1}
            max={8}
            value={strokeWidth}
            onChange={(e) => onChangeStrokeWidth(Number(e.target.value))}
            className="w-14"
          />
        </label>

        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            disabled={!canUndo}
            onClick={onUndo}
            title="Undo (⌘Z)"
            className="rounded p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-35 sm:p-1"
          >
            <Undo2 className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            disabled={!canRedo}
            onClick={onRedo}
            title="Redo (⌘⇧Z)"
            className="rounded p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-35 sm:p-1"
          >
            <Redo2 className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Pinned Export Dropdown (outside overflow-x-auto so menu never clips on phones) */}
      <div className="relative shrink-0">
        <button
          type="button"
          disabled={exporting}
          onClick={() => setExportMenuOpen((o) => !o)}
          className="inline-flex items-center gap-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60 sm:gap-1.5 sm:py-1"
        >
          <Download className="h-3.5 w-3.5" />
          <span className="hidden sm:inline">{exporting ? "Exporting…" : "Export PDF"}</span>
          <ChevronDown className="h-3 w-3" />
        </button>

        {exportMenuOpen && (
          <>
            <div className="fixed inset-0 z-30" onClick={() => setExportMenuOpen(false)} />
            <div
              onMouseLeave={() => setExportMenuOpen(false)}
              className="absolute right-0 top-full z-40 mt-1 w-56 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] py-1 shadow-[var(--shadow-float)]"
            >
              <button
                type="button"
                onClick={() => {
                  setExportMenuOpen(false);
                  onExportFullPdf();
                }}
                className="block w-full px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                Export Annotated PDF (All Pages)
              </button>
              <button
                type="button"
                onClick={() => {
                  setExportMenuOpen(false);
                  onExportAnnotatedPagesPdf();
                }}
                className="block w-full px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                Export Annotated Pages Only
              </button>
              <button
                type="button"
                onClick={() => {
                  setExportMenuOpen(false);
                  onExportPagePng();
                }}
                className="block w-full px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
              >
                Export Current Page as PNG (300 DPI)
              </button>
              <div className="my-1 border-t border-[var(--border-subtle)]" />
              <button
                type="button"
                onClick={() => {
                  setExportMenuOpen(false);
                  onOpenWatermarkModal();
                }}
                className="block w-full px-3 py-1.5 text-left text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
              >
                Add Watermark &amp; Export…
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
};
