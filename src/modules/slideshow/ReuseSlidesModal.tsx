import React, { useEffect, useState } from "react";
import { CopyPlus, Loader2, X } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type { SlideDeckRecord } from "@/lib/types";
import { SlideStageRenderer } from "./SlideStageRenderer";
import {
  flattenIrSlides,
  formatSlideError,
  type SlideDeckIr,
  type SlideIrEnvelope,
} from "./slideBridge";

interface ReuseSlidesModalProps {
  activeDeckId: string;
  allDecks: SlideDeckRecord[];
  onClose: () => void;
  onReuseCompleted: (msg: string, env?: SlideIrEnvelope) => void;
}

export const ReuseSlidesModal: React.FC<ReuseSlidesModalProps> = ({
  activeDeckId,
  allDecks,
  onClose,
  onReuseCompleted,
}) => {
  const candidates = allDecks.filter((d) => d.id !== activeDeckId);
  const [sourceDeckId, setSourceDeckId] = useState(candidates[0]?.id ?? "");
  const [sourceIr, setSourceIr] = useState<SlideDeckIr | null>(null);
  const [selectedIndices, setSelectedIndices] = useState<number[]>([]);
  const [keepSourceTheme, setKeepSourceTheme] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!sourceDeckId) {
      setSourceIr(null);
      setSelectedIndices([]);
      return;
    }
    setLoading(true);
    setError(null);
    tauriApi
      .slideIrLoad(sourceDeckId)
      .then((res) => {
        const env = res as unknown as SlideIrEnvelope;
        setSourceIr(env.ir);
        const flat = flattenIrSlides(env.ir);
        setSelectedIndices(flat.length > 0 ? [0] : []);
      })
      .catch((err) => setError(formatSlideError(err)))
      .finally(() => setLoading(false));
  }, [sourceDeckId]);

  const flatSlides = flattenIrSlides(sourceIr);

  const handleImport = async () => {
    if (!sourceDeckId || selectedIndices.length === 0) return;
    setLoading(true);
    setError(null);
    try {
      const env = (await tauriApi.slideIrCloneSlides(
        activeDeckId,
        sourceDeckId,
        selectedIndices,
        keepSourceTheme
      )) as unknown as SlideIrEnvelope;
      onReuseCompleted(
        `Cloned ${selectedIndices.length} slide(s) with full content and media.`,
        env
      );
      onClose();
    } catch (err) {
      setError(formatSlideError(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
      <div className="w-full max-w-2xl space-y-4 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-1.5 text-base font-semibold">
            <CopyPlus className="h-4 w-4 text-[var(--accent-primary)]" />
            Reuse Slides from Library
          </h2>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <label className="block space-y-1 text-xs">
          <span className="font-medium text-[var(--text-secondary)]">Source Presentation</span>
          <select
            value={sourceDeckId}
            onChange={(e) => setSourceDeckId(e.target.value)}
            className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2"
          >
            {candidates.length === 0 && <option value="">No other presentations in library</option>}
            {candidates.map((d) => (
              <option key={d.id} value={d.id}>
                {d.payload.title} ({d.payload.slide_count} slides)
              </option>
            ))}
          </select>
        </label>

        <div className="grid max-h-72 grid-cols-2 gap-2.5 overflow-y-auto rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5 sm:grid-cols-3">
          {flatSlides.map((entry, idx) => {
            const checked = selectedIndices.includes(idx);
            return (
              <button
                key={entry.slide.id}
                type="button"
                onClick={() =>
                  setSelectedIndices((prev) =>
                    checked ? prev.filter((x) => x !== idx) : [...prev, idx].sort((a, b) => a - b)
                  )
                }
                className={`space-y-1 rounded border p-1.5 text-left transition ${
                  checked
                    ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                    : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:border-[var(--border-strong)]"
                }`}
              >
                <SlideStageRenderer
                  deckId={sourceDeckId}
                  slide={entry.slide}
                  themeId={sourceIr?.theme_id}
                  mode="thumbnail"
                />
                <div className="flex items-center gap-1.5 text-[10px]">
                  <input type="checkbox" readOnly checked={checked} />
                  <span className="truncate font-medium">
                    #{idx + 1} {entry.slide.title || "Untitled"}
                  </span>
                </div>
              </button>
            );
          })}
          {!loading && flatSlides.length === 0 && (
            <div className="col-span-full py-6 text-center text-xs text-[var(--text-muted)]">
              Select a presentation above to browse slides.
            </div>
          )}
        </div>

        <label className="flex items-center gap-2 text-xs">
          <input
            type="checkbox"
            checked={keepSourceTheme}
            onChange={(e) => setKeepSourceTheme(e.target.checked)}
          />
          Apply source presentation theme to active deck
        </label>

        {error && (
          <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800">
            {error}
          </div>
        )}

        <div className="flex justify-end gap-2">
          <button
            type="button"
            onClick={onClose}
            className="rounded border border-[var(--border-default)] px-3 py-1.5 text-xs"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={loading || selectedIndices.length === 0}
            onClick={handleImport}
            className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            {loading && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
            Insert Selected ({selectedIndices.length})
          </button>
        </div>
      </div>
    </div>
  );
};
