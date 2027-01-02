import React, { useEffect, useState } from "react";
import {
  ArrowDown,
  ChevronLeft,
  ChevronRight,
  Copy,
  Loader2,
  Maximize2,
  Minimize2,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Trash2,
  Undo2,
  Redo2,
  Code2,
  Eye,
  ScrollText,
} from "lucide-react";
import { InteractiveSlideCanvas } from "./InteractiveSlideCanvas";
import { SlideStageRenderer } from "./SlideStageRenderer";
import { useViewport } from "@/hooks/useViewport";
import {
  flattenIrSlides,
  irToMarkdownDraft,
  type AutoAnimatePair,
  type SlideDeckIr,
  type SlideElement,
  type SlideMetaPatch,
} from "./slideBridge";

interface DeckEngineHostProps {
  deckId: string;
  ir: SlideDeckIr | null;
  activeH: number;
  activeV: number;
  busy: boolean;
  canUndo: boolean;
  canRedo: boolean;
  isFullscreenEdit?: boolean;
  onToggleFullscreenEdit?: () => void;
  showDecksRail?: boolean;
  onToggleDecksRail?: () => void;
  autoAnimatePairs?: AutoAnimatePair[];
  onSelectHV: (h: number, v: number) => void;
  onAddSlide: (direction: "horizontal" | "vertical") => void;
  onDeleteSlide: (h: number, v: number) => void;
  onDuplicateSlide: (h: number, v: number) => void;
  onReorderSlides: (fromH: number, fromV: number, toH: number, toV: number) => void;
  onUpsertElement: (el: SlideElement) => void;
  onDeleteElement: (elementId: string) => void;
  onEditJsxGraph?: (el: SlideElement) => void;
  onSelectionChange?: (elementId: string | null) => void;
  onUpdateSlideMeta: (patch: SlideMetaPatch) => void;
  onCompileMarkdown: (markdown: string) => void;
  onUndo: () => void;
  onRedo: () => void;
}

/**
 * Zero-redundancy Slide Host driven directly by native Rust `SlideDeckIr`:
 * - No dead WASM iframe branch
 * - No static PNG cache-busting flicker
 * - 2D Reveal.js horizontal chapter + vertical sub-slide rail
 * - Direct-manipulation InteractiveSlideCanvas + optional live Markdown compiler mode
 */
export const DeckEngineHost: React.FC<DeckEngineHostProps> = ({
  deckId,
  ir,
  activeH,
  activeV,
  busy,
  canUndo,
  canRedo,
  isFullscreenEdit = false,
  onToggleFullscreenEdit,
  showDecksRail = true,
  onToggleDecksRail,
  autoAnimatePairs,
  onSelectHV,
  onAddSlide,
  onDeleteSlide,
  onDuplicateSlide,
  onReorderSlides,
  onUpsertElement,
  onDeleteElement,
  onEditJsxGraph,
  onSelectionChange,
  onUpdateSlideMeta,
  onCompileMarkdown,
  onUndo,
  onRedo,
}) => {
  const { isPhone } = useViewport();
  const [editorMode, setEditorMode] = useState<"visual" | "markdown" | "scroll">("visual");
  const [mdDraft, setMdDraft] = useState("");
  const [notesDraft, setNotesDraft] = useState("");
  const [showNotes, setShowNotes] = useState(!isPhone);
  const [showThumbs, setShowThumbs] = useState(!isPhone);
  const [dragFrom, setDragFrom] = useState<{ h: number; v: number } | null>(null);

  const columns = ir?.columns ?? [];
  const currentCol = columns[activeH];
  const currentSlide = currentCol?.slides[activeV] ?? null;
  const totalSlides = columns.reduce((acc, c) => acc + c.slides.length, 0);
  const flatSlides = flattenIrSlides(ir);

  useEffect(() => {
    setNotesDraft(currentSlide?.notes ?? "");
  }, [deckId, activeH, activeV, currentSlide?.notes]);

  useEffect(() => {
    if (editorMode === "markdown" && ir) {
      setMdDraft(irToMarkdownDraft(ir));
    }
  }, [editorMode, deckId]);

  const handlePrev = () => {
    if (activeV > 0) {
      onSelectHV(activeH, activeV - 1);
    } else if (activeH > 0) {
      const prevCol = columns[activeH - 1];
      onSelectHV(activeH - 1, Math.max(0, (prevCol?.slides.length ?? 1) - 1));
    }
  };

  const handleNext = () => {
    if (currentCol && activeV < currentCol.slides.length - 1) {
      onSelectHV(activeH, activeV + 1);
    } else if (activeH < columns.length - 1) {
      onSelectHV(activeH + 1, 0);
    }
  };

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] md:flex-row">
      {/* 2D Slide Thumbnail Rail (horizontal strip on phone, side rail on tablet/desktop) */}
      {showThumbs && (
      <aside className="flex max-h-40 w-full shrink-0 flex-col border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] md:max-h-none md:w-44 md:border-b-0 md:border-r">
        <div className="flex items-center justify-between gap-1 border-b border-[var(--border-subtle)] px-2.5 py-2 text-[11px] font-semibold text-[var(--text-secondary)]">
          <span className="truncate">Slides ({totalSlides})</span>
          <div className="flex items-center gap-0.5">
            <button
              type="button"
              onClick={() => onAddSlide("horizontal")}
              disabled={busy}
              className="rounded p-1 hover:bg-[var(--bg-hover)] disabled:opacity-40"
              title="Add horizontal chapter slide"
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              onClick={() => onAddSlide("vertical")}
              disabled={busy}
              className="rounded p-1 hover:bg-[var(--bg-hover)] disabled:opacity-40"
              title="Add vertical sub-slide below"
            >
              <ArrowDown className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="flex flex-1 gap-2 overflow-x-auto p-2 md:flex-col md:gap-2.5 md:overflow-x-hidden md:overflow-y-auto">
          {columns.map((col, hIdx) => (
            <div key={col.id} className="flex shrink-0 gap-2 md:flex-col md:gap-1.5">
              {col.slides.map((sl, vIdx) => {
                const isActive = hIdx === activeH && vIdx === activeV;
                return (
                  <div
                    key={sl.id}
                    draggable
                    onDragStart={() => setDragFrom({ h: hIdx, v: vIdx })}
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={() => {
                      if (dragFrom && (dragFrom.h !== hIdx || dragFrom.v !== vIdx)) {
                        onReorderSlides(dragFrom.h, dragFrom.v, hIdx, vIdx);
                      }
                      setDragFrom(null);
                    }}
                    onDragEnd={() => setDragFrom(null)}
                    onClick={() => onSelectHV(hIdx, vIdx)}
                    className={`group relative w-32 shrink-0 cursor-pointer rounded-[var(--radius-sm)] border p-1 transition md:w-auto ${
                      vIdx > 0 ? "md:ml-3 md:border-l-2 md:border-l-[var(--accent-primary)]/50" : ""
                    } ${
                      isActive
                        ? "border-[var(--accent-primary)] bg-[var(--bg-surface)] shadow-sm"
                        : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-strong)]"
                    }`}
                  >
                    <div className="mb-1 flex items-center justify-between px-0.5 text-[10px] text-[var(--text-muted)]">
                      <span className="font-mono font-semibold">
                        {hIdx + 1}.{vIdx + 1}
                      </span>
                      <div
                        className={`flex items-center gap-0.5 transition ${
                          isActive ? "opacity-100" : "opacity-100 md:opacity-0 md:group-hover:opacity-100"
                        }`}
                      >
                        <button
                          type="button"
                          onClick={(e) => {
                            e.stopPropagation();
                            onDuplicateSlide(hIdx, vIdx);
                          }}
                          className="rounded p-0.5 hover:bg-[var(--bg-hover)]"
                          title="Duplicate slide"
                        >
                          <Copy className="h-2.5 w-2.5" />
                        </button>
                        {totalSlides > 1 && (
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onDeleteSlide(hIdx, vIdx);
                            }}
                            className="rounded p-0.5 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                            title="Delete slide"
                          >
                            <Trash2 className="h-2.5 w-2.5" />
                          </button>
                        )}
                      </div>
                    </div>
                    <SlideStageRenderer
                      deckId={deckId}
                      slide={sl}
                      themeId={ir?.theme_id}
                      mode="thumbnail"
                    />
                  </div>
                );
              })}
            </div>
          ))}
        </div>
      </aside>
      )}

      {/* Center Stage & Controls */}
      <div className="flex min-w-0 flex-1 flex-col bg-[var(--bg-canvas)]">
        {/* Compact Mode / Undo-Redo Sub-bar (horizontally scrollable on phone) */}
        <div className="flex flex-nowrap items-center justify-between gap-2 overflow-x-auto no-scrollbar border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px] md:flex-wrap md:px-3">
          <div className="flex shrink-0 items-center gap-1">
            {onToggleDecksRail && !isFullscreenEdit && (
              <button
                type="button"
                onClick={onToggleDecksRail}
                className="inline-flex h-7 items-center gap-1 rounded px-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                title={showDecksRail ? "Hide decks library" : "Show decks library"}
              >
                {showDecksRail ? (
                  <PanelLeftClose className="h-3.5 w-3.5" />
                ) : (
                  <PanelLeftOpen className="h-3.5 w-3.5" />
                )}
                <span className="hidden sm:inline">{showDecksRail ? "Hide Decks" : "Decks"}</span>
              </button>
            )}
            <button
              type="button"
              onClick={() => setShowThumbs((t) => !t)}
              className="inline-flex h-7 items-center gap-1 rounded px-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              title={showThumbs ? "Hide slide strip" : "Show slide strip"}
            >
              <span>{showThumbs ? "Hide Slides" : "Slides"}</span>
            </button>
            <div className="mx-0.5 h-4 w-px bg-[var(--border-subtle)]" />
            <button
              type="button"
              onClick={() => setEditorMode("visual")}
              className={`inline-flex h-7 items-center gap-1 rounded px-2.5 font-medium ${
                editorMode === "visual"
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <Eye className="h-3.5 w-3.5" /> Visual
            </button>
            <button
              type="button"
              onClick={() => setEditorMode("markdown")}
              className={`inline-flex h-7 items-center gap-1 rounded px-2.5 font-medium ${
                editorMode === "markdown"
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <Code2 className="h-3.5 w-3.5" /> Markdown
            </button>
            <button
              type="button"
              onClick={() => setEditorMode("scroll")}
              className={`inline-flex h-7 items-center gap-1 rounded px-2.5 font-medium ${
                editorMode === "scroll"
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <ScrollText className="h-3.5 w-3.5" /> Scroll
            </button>
            <div className="mx-1 h-4 w-px bg-[var(--border-subtle)]" />
            <button
              type="button"
              disabled={!canUndo || busy}
              onClick={onUndo}
              className="inline-flex h-7 items-center gap-1 rounded px-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-35"
              title="Undo (⌘Z)"
            >
              <Undo2 className="h-3.5 w-3.5" />
            </button>
            <button
              type="button"
              disabled={!canRedo || busy}
              onClick={onRedo}
              className="inline-flex h-7 items-center gap-1 rounded px-2 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-35"
              title="Redo (⌘⇧Z)"
            >
              <Redo2 className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="flex items-center gap-2 text-[10px] text-[var(--text-muted)]">
            {busy && (
              <span className="inline-flex items-center gap-1 text-[var(--accent-primary)]">
                <Loader2 className="h-3 w-3 animate-spin" /> Saving…
              </span>
            )}
            <label className="inline-flex items-center gap-1" title="Slide background color">
              BG
              <input
                type="color"
                value={currentSlide?.background_color || "#FFFFFF"}
                onChange={(e) => onUpdateSlideMeta({ background_color: e.target.value })}
                className="h-5 w-5 cursor-pointer rounded border border-[var(--border-default)] bg-transparent p-0"
              />
            </label>
            {currentSlide?.background_color && (
              <button
                type="button"
                onClick={() => onUpdateSlideMeta({ background_color: "" })}
                className="rounded border border-[var(--border-default)] px-1 py-0.5 text-[9px] hover:bg-[var(--bg-hover)]"
                title="Reset background to theme"
              >
                Reset
              </button>
            )}
            <select
              value={String(currentSlide?.auto_slide_ms ?? 0)}
              onChange={(e) => onUpdateSlideMeta({ auto_slide_ms: Number(e.target.value) })}
              className="h-6 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1 text-[10px]"
              title="Auto-advance timer (Kiosk)"
            >
              <option value="0">Manual</option>
              <option value="5000">5s</option>
              <option value="10000">10s</option>
              <option value="15000">15s</option>
            </select>
            <label className="inline-flex items-center gap-1">
              <input
                type="checkbox"
                checked={Boolean(currentSlide?.auto_animate)}
                onChange={(e) => onUpdateSlideMeta({ auto_animate: e.target.checked })}
              />
              Auto-Animate
            </label>
            <span className="font-mono">
              ({activeH + 1}.{activeV + 1})
            </span>
            {onToggleFullscreenEdit && (
              <button
                type="button"
                onClick={onToggleFullscreenEdit}
                className={`inline-flex h-7 items-center gap-1 rounded border px-2 font-medium transition ${
                  isFullscreenEdit
                    ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                }`}
                title={isFullscreenEdit ? "Exit Fullscreen Edit (Esc)" : "Fullscreen Edit Canvas"}
              >
                {isFullscreenEdit ? (
                  <>
                    <Minimize2 className="h-3.5 w-3.5" /> Exit Fullscreen
                  </>
                ) : (
                  <>
                    <Maximize2 className="h-3.5 w-3.5" /> Fullscreen Edit
                  </>
                )}
              </button>
            )}
          </div>
        </div>

        {/* Main Workspace */}
        <div className={`flex-1 overflow-auto ${isFullscreenEdit ? "p-3 sm:p-5" : "p-3"}`}>
          {editorMode === "scroll" ? (
            <div className={`mx-auto w-full space-y-6 pb-8 ${isFullscreenEdit ? "max-w-[1400px]" : "max-w-5xl"}`}>
              {flatSlides.map((entry, idx) => (
                <div key={entry.slide.id} className="space-y-1.5">
                  <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                    <span className="font-mono font-semibold">
                      Slide {idx + 1} ({entry.h + 1}.{entry.v + 1}) — {entry.slide.title || "Untitled"}
                    </span>
                    <button
                      type="button"
                      onClick={() => {
                        onSelectHV(entry.h, entry.v);
                        setEditorMode("visual");
                      }}
                      className="text-[var(--accent-primary)] underline"
                    >
                      Edit
                    </button>
                  </div>
                  <SlideStageRenderer
                    deckId={deckId}
                    slide={entry.slide}
                    themeId={ir?.theme_id}
                    mode="scroll"
                  />
                </div>
              ))}
            </div>
          ) : editorMode === "markdown" ? (
            <div className="mx-auto flex h-full max-w-4xl flex-col gap-2">
              <p className="text-[11px] text-[var(--text-secondary)]">
                Use <code>---</code> for horizontal chapters, <code>--</code> for vertical sub-slides,{" "}
                <code>$$...$$</code> for LaTeX math, and <code>Note:</code> for speaker notes.
              </p>
              <textarea
                dir="auto"
                value={mdDraft}
                onChange={(e) => setMdDraft(e.target.value)}
                className="min-h-[320px] flex-1 resize-none rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-3 font-mono text-xs leading-relaxed focus:border-[var(--border-focus)] focus:outline-none"
              />
              <div className="flex justify-end gap-2">
                <button
                  type="button"
                  onClick={() => setEditorMode("visual")}
                  className="h-8 rounded border border-[var(--border-default)] px-3 text-xs hover:bg-[var(--bg-hover)]"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={() => {
                    onCompileMarkdown(mdDraft);
                    setEditorMode("visual");
                  }}
                  className="h-8 rounded bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)]"
                >
                  Compile Markdown → Slides
                </button>
              </div>
            </div>
          ) : (
            <div
              className={`mx-auto w-full space-y-2.5 ${
                isFullscreenEdit ? "max-w-[min(96vw,160vh)]" : "max-w-6xl"
              }`}
            >
              <InteractiveSlideCanvas
                deckId={deckId}
                slide={currentSlide}
                themeId={ir?.theme_id}
                autoAnimatePairs={autoAnimatePairs}
                onUpsertElement={onUpsertElement}
                onDeleteElement={onDeleteElement}
                onEditJsxGraph={onEditJsxGraph}
                onSelectionChange={onSelectionChange}
                onUndo={onUndo}
                onRedo={onRedo}
              />
              <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-[var(--text-secondary)]">
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={handlePrev}
                    className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 hover:bg-[var(--bg-hover)]"
                    aria-label="Previous slide"
                  >
                    <ChevronLeft className="h-3.5 w-3.5" />
                  </button>
                  <span className="font-mono">
                    Chapter {activeH + 1}/{Math.max(1, columns.length)} • Sub {activeV + 1}/
                    {Math.max(1, currentCol?.slides.length ?? 1)}
                  </span>
                  <button
                    type="button"
                    onClick={handleNext}
                    className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 hover:bg-[var(--bg-hover)]"
                    aria-label="Next slide"
                  >
                    <ChevronRight className="h-3.5 w-3.5" />
                  </button>
                </div>
                <span className="text-[10px] text-[var(--text-muted)]">
                  {isPhone
                    ? "Tap to select • Double-tap text to edit • Drag to move"
                    : "Click to select • Drag to move • Drag handles to resize • Double-click text to edit"}
                </span>
              </div>
            </div>
          )}
        </div>

        {/* Bottom Speaker Notes (collapsible for maximum canvas height) */}
        <div className="border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-1.5">
          <div className="flex items-center justify-between text-[11px]">
            <button
              type="button"
              onClick={() => setShowNotes((n) => !n)}
              className="font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              {showNotes ? "▾" : "▸"} Speaker Notes — Slide {activeH + 1}.{activeV + 1}
            </button>
            {showNotes && (
              <button
                type="button"
                disabled={busy}
                onClick={() => onUpdateSlideMeta({ notes: notesDraft })}
                className="rounded bg-[var(--accent-primary)] px-2.5 py-0.5 text-[10px] font-medium text-[var(--text-on-accent)] disabled:opacity-50"
              >
                Save Notes
              </button>
            )}
          </div>
          {showNotes && (
            <textarea
              rows={2}
              dir="auto"
              value={notesDraft}
              onChange={(e) => setNotesDraft(e.target.value)}
              placeholder="Add teacher talking points, NCERT references, or timing cues…"
              className="mt-1 w-full resize-none rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs focus:border-[var(--border-focus)] focus:outline-none"
            />
          )}
        </div>
      </div>
    </div>
  );
};
