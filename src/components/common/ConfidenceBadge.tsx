import React from "react";

interface ConfidenceBadgeProps {
  score: number; // 0.0 to 1.0
}

export const ConfidenceBadge: React.FC<ConfidenceBadgeProps> = ({ score }) => {
  const pct = Math.round(score * 100);
  const style =
    pct >= 90
      ? "bg-[var(--status-success-bg)] text-[var(--status-success)] border-emerald-500/20"
      : pct >= 75
      ? "bg-[var(--status-warning-bg)] text-[var(--status-warning)] border-amber-500/25"
      : "bg-[var(--status-danger-bg)] text-[var(--status-danger)] border-rose-500/25";

  return (
    <span
      className={`inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium tabular-nums ${style}`}
      title={`OCR Confidence: ${pct}%`}
    >
      <span className="h-1.5 w-1.5 rounded-full bg-current" />
      {pct}%
    </span>
  );
};
