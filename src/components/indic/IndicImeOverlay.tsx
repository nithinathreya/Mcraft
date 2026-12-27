import React from "react";
import { Languages } from "lucide-react";
import type { IndicCandidate } from "@/lib/types";

interface IndicImeOverlayProps {
  langCode: string;
  buffer: string;
  candidates: IndicCandidate[];
  activeIndex: number;
  onPick: (word: string) => void;
  onCancel: () => void;
}

export const IndicImeOverlay: React.FC<IndicImeOverlayProps> = ({
  langCode,
  buffer,
  candidates,
  activeIndex,
  onPick,
  onCancel,
}) => {
  if (!buffer || langCode === "en") return null;

  return (
    <div className="flex flex-wrap items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--accent-primary)] bg-[var(--bg-surface)] px-3 py-1.5 shadow-lg text-xs">
      <span className="inline-flex items-center gap-1 rounded bg-[var(--accent-subtle)] px-1.5 py-0.5 font-mono text-[10px] font-semibold text-[var(--accent-primary)]">
        <Languages className="h-3 w-3" /> {langCode.toUpperCase()}: {buffer}
      </span>
      {candidates.length === 0 ? (
        <span className="text-[11px] text-[var(--text-muted)]">Transliterating…</span>
      ) : (
        candidates.slice(0, 9).map((c, idx) => (
          <button
            key={`${c.word}_${idx}`}
            type="button"
            onPointerDown={(e) => {
              e.preventDefault();
              onPick(c.word);
            }}
            className={`inline-flex items-center gap-1 rounded px-2 py-0.5 transition ${
              idx === activeIndex
                ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)] font-semibold"
                : "bg-[var(--bg-canvas)] hover:bg-[var(--bg-hover)] text-[var(--text-primary)]"
            }`}
          >
            <span className="font-mono text-[9px] opacity-75">{idx + 1}</span>
            <span className="text-sm">{c.word}</span>
            {c.source === "dictionary" && (
              <span className="text-[8px] uppercase opacity-75">saved</span>
            )}
            {c.source === "greedy" && (
              <span className="text-[8px] uppercase opacity-70">exact</span>
            )}
          </button>
        ))
      )}
      <button
        type="button"
        onPointerDown={(e) => {
          e.preventDefault();
          onCancel();
        }}
        className="ml-auto text-[10px] text-[var(--text-muted)] hover:text-[var(--text-primary)]"
        title="Keep English text (Esc)"
      >
        Esc: keep "{buffer}"
      </button>
    </div>
  );
};
