import React, { useEffect, useState } from "react";
import { Compass, Maximize2, Pencil, X } from "lucide-react";
import { JsxGraphBoard } from "@/components/jsxgraph/JsxGraphBoard";
import { tauriApi } from "@/lib/tauriApi";
import type { QuestionDiagram } from "@/lib/types";

interface QuestionDiagramRendererProps {
  diagram: QuestionDiagram;
  mode: "question" | "solution" | "print";
  langCode?: string;
  onEdit?: () => void;
  className?: string;
  compact?: boolean;
}

/**
 * Lightweight, zero-Excalidraw-runtime SVG diagram display card.
 * Always uses a clean paper-white background so Chemistry bond colors,
 * Biology organelles, and B&W print previews remain crisp across light & dark themes.
 */
export const QuestionDiagramRenderer: React.FC<QuestionDiagramRendererProps> = ({
  diagram,
  mode,
  langCode = "en",
  onEdit,
  className = "",
  compact = false,
}) => {
  const [svgMarkup, setSvgMarkup] = useState<string>("");
  const [zoomOpen, setZoomOpen] = useState(false);
  const [liveInteract, setLiveInteract] = useState(
    diagram.kind === "jsxgraph" && Boolean(diagram.interactive_in_quiz) && mode !== "print"
  );

  useEffect(() => {
    setLiveInteract(
      diagram.kind === "jsxgraph" && Boolean(diagram.interactive_in_quiz) && mode !== "print"
    );
  }, [diagram, mode]);

  useEffect(() => {
    let cancelled = false;
    // Fast path for pre-rendered Excalidraw or JSXGraph SVGs when not in print mode
    if ((diagram.kind === "excalidraw" || diagram.kind === "jsxgraph") && mode !== "print") {
      const fast =
        mode === "solution" && diagram.solution_svg
          ? diagram.solution_svg
          : diagram.question_svg;
      setSvgMarkup(fast || "");
      return;
    }
    tauriApi
      .renderQuestionDiagramSvg(diagram, mode, langCode)
      .then((svg) => {
        if (!cancelled) setSvgMarkup(svg);
      })
      .catch(() => {
        if (!cancelled && (diagram.kind === "excalidraw" || diagram.kind === "jsxgraph")) {
          setSvgMarkup(diagram.question_svg);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [diagram, mode, langCode]);

  const subjectBadge =
    diagram.kind === "excalidraw"
      ? `${diagram.subject} • Excalidraw`
      : diagram.kind === "jsxgraph"
      ? `${diagram.subject} • JSXGraph Interactive`
      : diagram.kind === "geometry"
      ? "Math Geometry"
      : diagram.kind === "biology"
      ? "Biology Callouts"
      : diagram.kind === "svg"
      ? "Vector SVG"
      : "Vault Image";

  return (
    <>
      <div
        className={`group relative overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white text-slate-900 ${
          compact ? "p-2" : "p-3"
        } ${className}`}
      >
        <div className="mb-1.5 flex items-center justify-between gap-2 text-[10px]">
          <span className="inline-flex items-center gap-1 rounded bg-slate-100 px-1.5 py-0.5 font-semibold uppercase tracking-wide text-slate-600">
            {subjectBadge}
            {mode === "solution" ? " • Solution" : mode === "print" ? " • Print B&W" : ""}
          </span>
          <div className="flex items-center gap-1">
            {diagram.kind === "jsxgraph" && mode !== "print" && (
              <button
                type="button"
                onClick={() => setLiveInteract((v) => !v)}
                className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10px] font-semibold ${
                  liveInteract
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "border-slate-200 bg-white text-slate-700 hover:bg-slate-50"
                }`}
              >
                <Compass className="h-2.5 w-2.5" />
                {liveInteract ? "Static SVG" : "Interact Live"}
              </button>
            )}
            {onEdit && (
              <button
                type="button"
                onClick={onEdit}
                className="inline-flex items-center gap-1 rounded border border-slate-200 bg-white px-2 py-0.5 text-[10px] font-medium text-slate-700 hover:bg-slate-50"
              >
                <Pencil className="h-2.5 w-2.5" />
                {diagram.kind === "jsxgraph"
                  ? "Edit Graph"
                  : diagram.kind === "excalidraw"
                  ? "Edit in Excalidraw"
                  : "Customize in Excalidraw"}
              </button>
            )}
            <button
              type="button"
              onClick={() => setZoomOpen(true)}
              aria-label="Zoom diagram"
              className="inline-flex h-5 w-5 items-center justify-center rounded border border-slate-200 bg-white text-slate-600 hover:bg-slate-50"
            >
              <Maximize2 className="h-3 w-3" />
            </button>
          </div>
        </div>

        {diagram.kind === "jsxgraph" && liveInteract && mode !== "print" ? (
          <JsxGraphBoard
            spec={diagram.jsxgraph_spec}
            displayMode={mode === "solution" ? "solution" : "assessment"}
            interactive
            showToolbar
            height={compact ? 240 : 340}
          />
        ) : svgMarkup ? (
          <div
            onClick={() => setZoomOpen(true)}
            role="img"
            aria-label={diagram.alt_text}
            className={`flex cursor-zoom-in items-center justify-center [&_svg]:h-auto [&_svg]:max-w-full ${
              compact ? "[&_svg]:max-h-36" : "[&_svg]:max-h-72"
            }`}
            dangerouslySetInnerHTML={{ __html: svgMarkup }}
          />
        ) : (
          <div className="flex h-24 items-center justify-center text-xs text-slate-500">
            {diagram.alt_text}
          </div>
        )}

        {diagram.caption && (
          <p className="mt-1.5 text-center text-[11px] font-medium text-slate-600">
            {diagram.caption}
          </p>
        )}
      </div>

      {zoomOpen && (
        <div
          className="fixed inset-0 z-[70] flex items-center justify-center bg-black/70 p-4"
          onClick={() => setZoomOpen(false)}
          role="dialog"
          aria-modal="true"
          aria-label={diagram.alt_text}
        >
          <div
            className="relative max-h-[90vh] w-full max-w-4xl overflow-auto rounded-[var(--radius-xl)] bg-white p-5 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-3 flex items-center justify-between gap-2">
              <div>
                <p className="text-sm font-semibold text-slate-900">
                  {diagram.caption || diagram.alt_text}
                </p>
                <p className="text-[11px] text-slate-500">{diagram.alt_text}</p>
              </div>
              <button
                type="button"
                onClick={() => setZoomOpen(false)}
                aria-label="Close zoom preview"
                className="inline-flex h-8 w-8 items-center justify-center rounded-md border border-slate-200 text-slate-600 hover:bg-slate-100"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <div
              className="flex items-center justify-center [&_svg]:max-h-[70vh] [&_svg]:w-auto [&_svg]:max-w-full"
              dangerouslySetInnerHTML={{ __html: svgMarkup }}
            />
          </div>
        </div>
      )}
    </>
  );
};
