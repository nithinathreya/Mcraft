import React, { useEffect, useState } from "react";
import { tauriApi } from "@/lib/tauriApi";
import type { ClassCompletionMatrix, CourseBatchPayload, JsonDocument } from "@/lib/types";

interface CompletionProgressStripProps {
  classId: string;
}

export const CompletionProgressStrip: React.FC<CompletionProgressStripProps> = ({ classId }) => {
  const [matrix, setMatrix] = useState<ClassCompletionMatrix | null>(null);
  const [batches, setBatches] = useState<JsonDocument<CourseBatchPayload>[]>([]);

  useEffect(() => {
    if (!classId) return;
    tauriApi
      .getClassCompletionMatrix(classId)
      .then(setMatrix)
      .catch(() => {});
    tauriApi
      .listCourseBatches()
      .then((list) => setBatches(list.filter((b) => b.payload.status === "open" || b.payload.status === "ongoing")))
      .catch(() => setBatches([]));
  }, [classId]);

  const totalBatchLearners = batches.reduce((acc, b) => acc + b.payload.learners.length, 0);
  const completedBatchLearners = batches.reduce(
    (acc, b) => acc + b.payload.learners.filter((l) => l.completed).length,
    0
  );
  const batchPct =
    totalBatchLearners > 0 ? Math.round((completedBatchLearners / totalBatchLearners) * 100) : 0;

  if ((!matrix || matrix.total_modules === 0) && batches.length === 0) return null;

  return (
    <div className="flex flex-wrap items-center gap-4 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-2.5 text-xs">
      {matrix && matrix.total_modules > 0 && (
        <div className="flex flex-1 flex-wrap items-center gap-3 min-w-[240px]">
          <span className="font-medium text-[var(--text-secondary)]">Module Completion</span>
          <div className="h-2 min-w-[120px] flex-1 overflow-hidden rounded-[var(--radius-sm)] bg-[var(--bg-hover)]">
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
      )}
      {batches.length > 0 && (
        <div className="flex items-center gap-2 border-s border-[var(--border-subtle)] ps-3 text-[11px] text-[var(--text-secondary)]">
          <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 font-semibold text-[var(--accent-primary)]">
            {batches.length} Active Batch{batches.length === 1 ? "" : "es"}
          </span>
          <span className="tabular-nums">
            {completedBatchLearners}/{totalBatchLearners} learners ({batchPct}%)
          </span>
        </div>
      )}
    </div>
  );
};
