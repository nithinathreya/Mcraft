import React from "react";
import { CheckCircle2, Loader2, AlertCircle, Clock } from "lucide-react";

export type SaveStatus = "idle" | "saving" | "saved" | "unsaved" | "error";

interface SaveStatusBadgeProps {
  status: SaveStatus;
  lastSavedAt?: Date | null;
  errorMsg?: string | null;
  onRetry?: () => void;
}

export const SaveStatusBadge: React.FC<SaveStatusBadgeProps> = ({
  status,
  lastSavedAt,
  errorMsg,
  onRetry,
}) => {
  if (status === "saving") {
    return (
      <span className="inline-flex items-center gap-1.5 rounded-full border border-amber-500/25 bg-[var(--status-warning-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-warning)]">
        <Loader2 className="h-3 w-3 animate-spin" />
        Saving…
      </span>
    );
  }
  if (status === "error") {
    return (
      <button
        onClick={onRetry}
        title={errorMsg ?? "Save failed"}
        className="inline-flex items-center gap-1.5 rounded-full border border-rose-500/25 bg-[var(--status-danger-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-danger)] hover:opacity-90"
      >
        <AlertCircle className="h-3 w-3" />
        Save Failed — Retry
      </button>
    );
  }
  if (status === "unsaved") {
    return (
      <span className="inline-flex items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
        <Clock className="h-3 w-3" />
        Unsaved Changes
      </span>
    );
  }
  const timeLabel = lastSavedAt
    ? lastSavedAt.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })
    : null;
  return (
    <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/20 bg-[var(--status-success-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-success)]">
      <CheckCircle2 className="h-3 w-3" />
      Saved to Vault{timeLabel ? ` • ${timeLabel}` : ""}
    </span>
  );
};
