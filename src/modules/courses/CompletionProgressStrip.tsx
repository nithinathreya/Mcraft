import React, { useEffect, useState } from "react";
import { tauriApi } from "@/lib/tauriApi";
import type { ClassCompletionMatrix } from "@/lib/types";

interface CompletionProgressStripProps {
  classId: string;
}

export const CompletionProgressStrip: React.FC<CompletionProgressStripProps> = ({ classId }) => {
  const [matrix, setMatrix] = useState<ClassCompletionMatrix | null>(null);

  useEffect(() => {
    if (!classId) return;
    tauriApi
      .getClassCompletionMatrix(classId)
      .then(setMatrix)
      .catch(() => {});
  }, [classId]);

  if (!matrix || matrix.total_modules === 0) return null;

  return (
    <div className="flex flex-wrap items-center gap-4 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5 text-xs">
      <span className="font-medium text-[var(--text-secondary)]">Module Completion</span>
      <div className="h-2 min-w-[140px] flex-1 overflow-hidden rounded-[var(--radius-sm)] bg-[var(--bg-hover)]">
        <div
          className="h-full bg-[var(--accent-primary)] transition-all duration-300"
          style={{ width: `${Math.min(100, Math.max(0, matrix.overall_completion_pct))}%` }}
        />
      </div>
      <span className="font-semibold tabular-nums text-[var(--text-primary)]">
        {matrix.overall_completion_pct}%
      </span>
      <span className="tabular-nums text-[var(--text-muted)]">
        {matrix.total_modules} modules • {matrix.total_students} students
      </span>
    </div>
  );
};
