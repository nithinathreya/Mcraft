import React, { useState } from "react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { Download, Loader2, X } from "lucide-react";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { downloadTicketForCurrentMode } from "@/lib/lanFileTransfer";
import { formatSlideError } from "./slideBridge";
import type { LanDownloadTicket, SlideDeckRecord, SlideExportRequest } from "@/lib/types";

interface SlideExportModalProps {
  deck: SlideDeckRecord;
  onClose: () => void;
  onSuccess: (msg: string) => void;
}

const FORMAT_OPTIONS: { id: SlideExportRequest["format"] | "html"; label: string; ext: string; note: string }[] = [
  { id: "html", label: "Interactive HTML5 (.html)", ext: "html", note: "Single-file offline Reveal-style deck (0 external URLs)" },
  { id: "pptx", label: "PowerPoint (.pptx)", ext: "pptx", note: "Editable PresentationML round-trip" },
  { id: "potx", label: "PowerPoint Template (.potx)", ext: "potx", note: "Reusable template archive" },
  { id: "ppsx", label: "PowerPoint Show (.ppsx)", ext: "ppsx", note: "Opens straight into Slide Show" },
  { id: "deckcraft", label: "Native Lossless (.deckcraft)", ext: "deckcraft", note: "Lossless MCraft Slide Studio archive" },
  { id: "pdf", label: "PDF Document (.pdf)", ext: "pdf", note: "High-DPI slide artwork + selectable text layer" },
  { id: "png", label: "PNG Image (.png)", ext: "png", note: "Crisp raster slide (supports transparent bg)" },
  { id: "jpeg", label: "JPEG Image (.jpg)", ext: "jpg", note: "Compact raster slide image" },
  { id: "gif", label: "Animated GIF (.gif)", ext: "gif", note: "256-color slideshow loop across slides" },
  { id: "md", label: "Markdown Outline (.md)", ext: "md", note: "Headings & bullets outline export" },
  { id: "txt", label: "Plain Text Outline (.txt)", ext: "txt", note: "Tab-indented plain text outline" },
  { id: "rtf", label: "Rich Text Outline (.rtf)", ext: "rtf", note: "PowerPoint-compatible outline RTF" },
];

export const SlideExportModal: React.FC<SlideExportModalProps> = ({
  deck,
  onClose,
  onSuccess,
}) => {
  const [format, setFormat] = useState<SlideExportRequest["format"] | "html">("html");
  const [pdfLayout, setPdfLayout] = useState<"slides" | "notes" | "handouts">("slides");
  const [handoutsPerPage, setHandoutsPerPage] = useState<1 | 2 | 3 | 4 | 6 | 9>(4);
  const [paperSize, setPaperSize] = useState<"A4" | "Letter" | "Legal" | "A3">("A4");
  const [orientation, setOrientation] = useState<"landscape" | "portrait">("landscape");
  const [slideRange, setSlideRange] = useState("");
  const [includeHidden, setIncludeHidden] = useState(false);
  const [transparentBg, setTransparentBg] = useState(false);
  const [scale, setScale] = useState(2);
  const [gifWidth, setGifWidth] = useState(960);
  const [gifSeconds, setGifSeconds] = useState(2.5);
  const [gifLoop, setGifLoop] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const selectedMeta = FORMAT_OPTIONS.find((f) => f.id === format)!;

  const handleExport = async () => {
    setError(null);
    setBusy(true);
    try {
      const safeName = deck.payload.title.replace(/[^a-zA-Z0-9_-]+/g, "_");
      const defaultName = `${safeName}.${selectedMeta.ext}`;
      let destPath: string | null = defaultName;
      if (isTauriRuntime()) {
        destPath = await saveDialog({
          defaultPath: defaultName,
          filters: [{ name: selectedMeta.label, extensions: [selectedMeta.ext] }],
        });
      }
      if (!destPath) {
        setBusy(false);
        return;
      }
      const res =
        format === "html"
          ? await tauriApi.slideIrExportHtml(deck.id, destPath)
          : await tauriApi.exportSlideDeck({
              deck_id: deck.id,
              format,
              dest_path: destPath,
              pdf_layout: format === "pdf" ? pdfLayout : undefined,
              handouts_per_page: format === "pdf" && pdfLayout === "handouts" ? handoutsPerPage : undefined,
              paper_size: format === "pdf" ? paperSize : undefined,
              orientation: format === "pdf" ? orientation : undefined,
              slide_range: slideRange.trim() || undefined,
              include_hidden: includeHidden,
              transparent_background: format === "png" ? transparentBg : false,
              scale: format === "png" || format === "jpeg" ? scale : undefined,
              gif_width: format === "gif" ? gifWidth : undefined,
              gif_seconds_per_slide: format === "gif" ? gifSeconds : undefined,
              gif_loop: format === "gif" ? gifLoop : undefined,
            });
      const maybeTicket = res as Partial<LanDownloadTicket> & { path: string; bytes: number };
      if (maybeTicket.download_ticket && maybeTicket.filename) {
        await downloadTicketForCurrentMode({
          download_ticket: maybeTicket.download_ticket,
          filename: maybeTicket.filename,
          size_bytes: maybeTicket.size_bytes ?? res.bytes,
          expires_at: maybeTicket.expires_at ?? "",
        });
        onSuccess(
          `Downloaded ${format.toUpperCase()} (${Math.max(1, Math.round(res.bytes / 1024))} KB) — ${maybeTicket.filename}`
        );
      } else {
        onSuccess(`Exported ${format.toUpperCase()} (${Math.max(1, Math.round(res.bytes / 1024))} KB) → ${res.path}`);
      }
      onClose();
    } catch (err) {
      setError(formatSlideError(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-base font-semibold">Export Presentation</h2>
            <p className="text-xs text-[var(--text-muted)]">{deck.payload.title}</p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-2 text-xs">
          <label className="block font-medium text-[var(--text-secondary)]">Format</label>
          <select
            value={format}
            onChange={(e) => setFormat(e.target.value as SlideExportRequest["format"])}
            className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2 text-xs"
          >
            {FORMAT_OPTIONS.map((f) => (
              <option key={f.id} value={f.id}>
                {f.label}
              </option>
            ))}
          </select>
          <p className="text-[11px] text-[var(--text-muted)]">{selectedMeta.note}</p>
        </div>

        {format === "pdf" && (
          <div className="grid grid-cols-2 gap-3 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
            <label className="space-y-1">
              <span className="text-[11px] font-medium">PDF Layout</span>
              <select
                value={pdfLayout}
                onChange={(e) => setPdfLayout(e.target.value as "slides" | "notes" | "handouts")}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              >
                <option value="slides">Full Slides</option>
                <option value="notes">Notes Pages</option>
                <option value="handouts">Handouts</option>
              </select>
            </label>
            {pdfLayout === "handouts" && (
              <label className="space-y-1">
                <span className="text-[11px] font-medium">Slides / Page</span>
                <select
                  value={handoutsPerPage}
                  onChange={(e) => setHandoutsPerPage(Number(e.target.value) as 1 | 2 | 3 | 4 | 6 | 9)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
                >
                  {[1, 2, 3, 4, 6, 9].map((n) => (
                    <option key={n} value={n}>{n} per page</option>
                  ))}
                </select>
              </label>
            )}
            <label className="space-y-1">
              <span className="text-[11px] font-medium">Paper Size</span>
              <select
                value={paperSize}
                onChange={(e) => setPaperSize(e.target.value as "A4" | "Letter" | "Legal" | "A3")}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              >
                <option value="A4">A4</option>
                <option value="Letter">Letter</option>
                <option value="Legal">Legal</option>
                <option value="A3">A3</option>
              </select>
            </label>
            <label className="space-y-1">
              <span className="text-[11px] font-medium">Orientation</span>
              <select
                value={orientation}
                onChange={(e) => setOrientation(e.target.value as "landscape" | "portrait")}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              >
                <option value="landscape">Landscape</option>
                <option value="portrait">Portrait</option>
              </select>
            </label>
            <label className="col-span-2 flex items-center gap-2 text-[11px]">
              <input
                type="checkbox"
                checked={includeHidden}
                onChange={(e) => setIncludeHidden(e.target.checked)}
              />
              Include hidden slides
            </label>
          </div>
        )}

        {(format === "png" || format === "jpeg") && (
          <div className="grid grid-cols-2 gap-3 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
            <label className="space-y-1">
              <span className="text-[11px] font-medium">Scale (DPI = scale × 72)</span>
              <input
                type="number"
                min={0.5}
                max={6}
                step={0.5}
                value={scale}
                onChange={(e) => setScale(Number(e.target.value) || 2)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              />
            </label>
            {format === "png" && (
              <label className="flex items-center gap-2 self-end pb-1 text-[11px]">
                <input
                  type="checkbox"
                  checked={transparentBg}
                  onChange={(e) => setTransparentBg(e.target.checked)}
                />
                Transparent background
              </label>
            )}
          </div>
        )}

        {format === "gif" && (
          <div className="grid grid-cols-3 gap-3 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
            <label className="space-y-1">
              <span className="text-[11px] font-medium">Width (px)</span>
              <input
                type="number"
                min={16}
                max={3840}
                value={gifWidth}
                onChange={(e) => setGifWidth(Number(e.target.value) || 960)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              />
            </label>
            <label className="space-y-1">
              <span className="text-[11px] font-medium">Sec / Slide</span>
              <input
                type="number"
                min={0.1}
                max={600}
                step={0.5}
                value={gifSeconds}
                onChange={(e) => setGifSeconds(Number(e.target.value) || 2.5)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
              />
            </label>
            <label className="flex items-center gap-2 self-end pb-1 text-[11px]">
              <input
                type="checkbox"
                checked={gifLoop}
                onChange={(e) => setGifLoop(e.target.checked)}
              />
              Loop forever
            </label>
          </div>
        )}

        {(format === "pdf" || format === "gif" || format === "png" || format === "jpeg") && (
          <label className="block space-y-1 text-xs">
            <span className="font-medium text-[var(--text-secondary)]">
              Slide Range (optional, e.g. 1-3, 5)
            </span>
            <input
              value={slideRange}
              onChange={(e) => setSlideRange(e.target.value)}
              placeholder={`All (${deck.payload.slide_count} slides)`}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
            />
          </label>
        )}

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800 dark:border-rose-900 dark:bg-rose-950/40 dark:text-rose-200">
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2 pt-1">
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleExport}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-60"
          >
            {busy ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Download className="h-3.5 w-3.5" />}
            Export {format.toUpperCase()}
          </button>
        </div>
      </div>
    </div>
  );
};
