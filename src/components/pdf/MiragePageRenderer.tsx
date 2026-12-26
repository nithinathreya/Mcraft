import React, { useState } from "react";
import { Check, Copy, Eye, EyeOff, Layers } from "lucide-react";
import type { MirageLayoutBlock, MiragePageDocument } from "./mirageTypes";
import { renderMirageBlockToHtml } from "./pdfMathFormat";
import { computeMirageFontSizePx, resolveMirageLayoutBlocks } from "./layoutGeometry";

interface MiragePageRendererProps {
  doc: MiragePageDocument;
  mode: "flow" | "layout";
  zoom?: number;
  /** Actual CSS page height in px (at zoom=1) so text does not double-scale against 200-DPI PNG dimensions. */
  cssPageHeightPx?: number;
}

const EquationCard: React.FC<{ block: MirageLayoutBlock }> = ({ block }) => {
  const [copied, setCopied] = useState(false);
  const html = renderMirageBlockToHtml(block);
  const latexText = (block.katex_markdown || block.plain_clean_text).trim();

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(latexText);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  };

  return (
    <div className="group relative my-3 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-subtle)] px-4 py-3 text-center">
      <div
        className="overflow-x-auto text-slate-900"
        dangerouslySetInnerHTML={{ __html: html }}
      />
      <button
        type="button"
        onClick={handleCopy}
        className="absolute right-2 top-2 inline-flex h-6 items-center gap-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-2 text-[10px] font-medium text-[var(--text-secondary)] opacity-80 hover:opacity-100"
        title="Copy LaTeX"
      >
        {copied ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
        {copied ? "Copied" : "Copy LaTeX"}
      </button>
    </div>
  );
};

export const MiragePageRenderer: React.FC<MiragePageRendererProps> = ({
  doc,
  mode,
  zoom = 1,
  cssPageHeightPx,
}) => {
  const [showSuppressed, setShowSuppressed] = useState(false);
  const [showBoxes, setShowBoxes] = useState(false);

  const sorted = [...doc.blocks].sort((a, b) => a.reading_order - b.reading_order);
  const visible = sorted.filter((b) => showSuppressed || !b.suppressed);

  if (mode === "flow") {
    return (
      <div className="space-y-3 text-slate-900">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 pb-2 text-[11px] text-slate-600">
          <span className="font-medium">
            Mirage 22MB • {doc.elapsed_ms} ms • {doc.column_count}-col • {doc.math_block_count} KaTeX eqs •{" "}
            {doc.figure_count} figures • {doc.suppressed_watermark_count} watermark(s) stripped
          </span>
          {doc.suppressed_watermark_count > 0 && (
            <button
              type="button"
              onClick={() => setShowSuppressed((s) => !s)}
              className="inline-flex h-6 items-center gap-1 rounded border border-slate-300 bg-white px-2 text-[10px] font-medium text-slate-700 hover:bg-slate-50"
            >
              {showSuppressed ? <EyeOff className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
              {showSuppressed ? "Hide Stripped" : "Show Stripped"}
            </button>
          )}
        </div>

        {visible.map((block) => {
          if (block.block_type === "figure" && block.figure_crop_data_url) {
            return (
              <figure
                key={block.id}
                className="my-3 flex flex-col items-center rounded-lg border border-slate-200 bg-slate-50 p-3"
              >
                <img
                  src={block.figure_crop_data_url}
                  alt={block.plain_clean_text || "Figure"}
                  className="max-h-72 max-w-full rounded object-contain"
                />
                {block.plain_clean_text && (
                  <figcaption className="mt-1.5 text-xs text-slate-600">
                    {block.plain_clean_text}
                  </figcaption>
                )}
              </figure>
            );
          }

          if (block.block_type === "equation_display") {
            return <EquationCard key={block.id} block={block} />;
          }

          const html = renderMirageBlockToHtml(block);
          if (block.block_type === "heading") {
            return (
              <h3
                key={block.id}
                className={`mt-4 font-bold text-slate-950 ${block.suppressed ? "opacity-45 line-through" : ""}`}
                style={{ fontSize: `${Math.round(18 * zoom)}px` }}
                dangerouslySetInnerHTML={{ __html: html }}
              />
            );
          }

          return (
            <p
              key={block.id}
              dir="auto"
              className={`leading-[1.85] text-slate-800 ${block.suppressed ? "opacity-45 line-through" : ""}`}
              style={{ fontSize: `${Math.max(13, Math.round(15 * zoom))}px` }}
              dangerouslySetInnerHTML={{ __html: html }}
            />
          );
        })}
      </div>
    );
  }

  // mode === "layout": non-overlapping clamped geometry with proportional text & inline KaTeX
  const layoutBlocks = resolveMirageLayoutBlocks(visible);
  const effectivePageHeight =
    cssPageHeightPx && cssPageHeightPx > 0
      ? cssPageHeightPx
      : doc.page_height_px > 0
      ? doc.page_height_px
      : 980;
  return (
    <div className="relative h-full w-full overflow-hidden bg-white">
      <div className="absolute right-2 top-2 z-20 flex items-center gap-1.5">
        <button
          type="button"
          onClick={() => setShowBoxes((b) => !b)}
          className="inline-flex h-6 items-center gap-1 rounded border border-slate-300 bg-white/95 px-2 text-[10px] font-medium text-slate-700 shadow-sm hover:bg-slate-50"
        >
          <Layers className="h-3 w-3" />
          {showBoxes ? "Hide Boxes" : "Show Boxes"}
        </button>
        {doc.suppressed_watermark_count > 0 && (
          <button
            type="button"
            onClick={() => setShowSuppressed((s) => !s)}
            className="inline-flex h-6 items-center gap-1 rounded border border-slate-300 bg-white/95 px-2 text-[10px] font-medium text-slate-700 shadow-sm hover:bg-slate-50"
          >
            {showSuppressed ? <EyeOff className="h-3 w-3" /> : <Eye className="h-3 w-3" />}
            {showSuppressed ? "Hide Stripped" : "Show Stripped"}
          </button>
        )}
      </div>

      {layoutBlocks.map((block) => {
        const html = renderMirageBlockToHtml(block);
        const fontSizePx = computeMirageFontSizePx(block.bbox.height, effectivePageHeight, zoom);
        return (
          <div
            key={block.id}
            data-mirage-block={block.id}
            style={{
              left: `${block.bbox.x * 100}%`,
              top: `${block.bbox.y * 100}%`,
              width: `${block.bbox.width * 100}%`,
              maxWidth: `${Math.max(1, (1 - block.bbox.x) * 100)}%`,
              height: `${block.bbox.height * 100}%`,
            }}
            className={`absolute overflow-hidden text-slate-900 selection:bg-yellow-300/45 ${
              showBoxes ? "border border-emerald-600/60 bg-emerald-500/5" : ""
            } ${block.suppressed ? "opacity-35" : ""}`}
          >
            {block.block_type === "figure" && block.figure_crop_data_url ? (
              <img
                src={block.figure_crop_data_url}
                alt={block.plain_clean_text || "Figure"}
                className="h-full w-full object-contain"
              />
            ) : (
              <span
                dir="auto"
                style={{ fontSize: `${fontSizePx}px`, lineHeight: 1.25 }}
                className="block max-w-full break-words"
                dangerouslySetInnerHTML={{ __html: html }}
              />
            )}
          </div>
        );
      })}
    </div>
  );
};
