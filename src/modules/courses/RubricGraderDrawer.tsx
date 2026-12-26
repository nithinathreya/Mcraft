import React, { useState } from "react";
import { X, Check } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, RubricPayload, RubricScoreResult } from "@/lib/types";

interface RubricGraderDrawerProps {
  open: boolean;
  onClose: () => void;
  rubric: JsonDocument<RubricPayload>;
  submissionId: string;
  onGraded: (result: RubricScoreResult) => void;
}

export const RubricGraderDrawer: React.FC<RubricGraderDrawerProps> = ({
  open,
  onClose,
  rubric,
  submissionId,
  onGraded,
}) => {
  const [selections, setSelections] = useState<Record<string, number>>({});
  const [saving, setSaving] = useState(false);

  if (!open) return null;

  const liveTotal = rubric.payload.criteria.reduce((sum, c) => {
    const idx = selections[c.name];
    return sum + (idx !== undefined && c.levels[idx] ? c.levels[idx].points : 0);
  }, 0);
  const maxTotal = rubric.payload.criteria.reduce((sum, c) => sum + c.max_marks, 0);

  const handleApply = async () => {
    setSaving(true);
    try {
      const res = await tauriApi.applyRubricGrade(submissionId, rubric.id, selections);
      onGraded(res);
      onClose();
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/35 backdrop-blur-[2px]">
      <div className="flex h-full w-full max-w-xl flex-col border-l border-[var(--border-default)] bg-[var(--bg-surface)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold">{rubric.payload.title}</h2>
            <p className="text-[11px] text-[var(--text-muted)]">
              {rubric.payload.nep_stage} • {rubric.payload.domain}
              {rubric.payload.ncert_lo_codes.length > 0
                ? ` • LO: ${rubric.payload.ncert_lo_codes.join(", ")}`
                : ""}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            aria-label="Close rubric grader"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-5 overflow-y-auto p-5">
          {rubric.payload.criteria.map((c) => (
            <div key={c.name} className="space-y-2">
              <div className="flex items-center justify-between text-xs font-semibold">
                <span>{c.name}</span>
                <span className="tabular-nums text-[var(--text-muted)]">Max {c.max_marks}</span>
              </div>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {c.levels.map((lvl, idx) => {
                  const active = selections[c.name] === idx;
                  return (
                    <button
                      key={lvl.label}
                      type="button"
                      onClick={() => setSelections((prev) => ({ ...prev, [c.name]: idx }))}
                      className={`rounded-[var(--radius-sm)] border p-2.5 text-left text-xs transition-colors duration-150 ${
                        active
                          ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-default)]"
                      }`}
                    >
                      <div className="flex items-center justify-between font-semibold">
                        <span>{lvl.label}</span>
                        <span className="tabular-nums">{lvl.points}</span>
                      </div>
                      <p className="mt-1 text-[11px] text-[var(--text-muted)]">{lvl.description}</p>
                    </button>
                  );
                })}
              </div>
            </div>
          ))}
        </div>

        <div className="flex items-center justify-between border-t border-[var(--border-subtle)] px-5 py-3.5">
          <div className="text-xs font-semibold tabular-nums">
            Total: {liveTotal} / {maxTotal}
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-[var(--radius-sm)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium"
            >
              Cancel
            </button>
            <button
              type="button"
              disabled={saving}
              onClick={handleApply}
              className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
            >
              <Check className="h-3.5 w-3.5" /> {saving ? "Saving..." : "Apply Rubric Score"}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
