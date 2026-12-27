import React, { useCallback, useEffect, useState } from "react";
import { Calculator, CheckCircle2, AlertTriangle, RefreshCw } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { ClassGradebookMatrix } from "@/lib/types";

interface WeightedGradebookTabProps {
  classId: string;
  subjectCode: string;
  academicYear?: string;
  onSyncHpc?: () => void;
}

const BOARD_PRESETS = [
  { id: "cbse_class_9_to_10", label: "CBSE 9–10 (80 + 20, Best 2 of 3 PT)" },
  { id: "cbse_class_11_to_12_science", label: "CBSE 11–12 Science (70 Th + 30 Pr)" },
  { id: "cbse_class_11_to_12_general", label: "CBSE 11–12 General (80 Th + 20 Proj)" },
  { id: "icse_class_9_to_10", label: "ICSE 9–10 (80 Ext + 20 Int, 1–9 Scale)" },
  { id: "state_board_cce", label: "State Board CCE (FA1–FA4 + SA1–SA2)" },
];

export const WeightedGradebookTab: React.FC<WeightedGradebookTabProps> = ({
  classId,
  subjectCode,
  academicYear = "2026-2027",
  onSyncHpc,
}) => {
  const [scheme, setScheme] = useState("cbse_class_9_to_10");
  const [matrix, setMatrix] = useState<ClassGradebookMatrix | null>(null);
  const [loading, setLoading] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const load = useCallback(async () => {
    if (!classId || !subjectCode) return;
    setLoading(true);
    try {
      const m = await tauriApi.computeWeightedGradebook(classId, subjectCode, academicYear);
      setMatrix(m);
    } catch (err) {
      setToast(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [classId, subjectCode, academicYear]);

  useEffect(() => {
    load();
  }, [load]);

  const handleSeedPreset = async () => {
    setLoading(true);
    try {
      await tauriApi.seedIndianBoardGradebook(classId, subjectCode, academicYear, scheme);
      await load();
      setToast("Applied Indian board assessment scheme.");
      setTimeout(() => setToast(null), 3500);
    } catch (err) {
      setToast(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <Calculator className="h-4 w-4 text-[var(--accent-primary)]" />
          <select
            value={scheme}
            onChange={(e) => setScheme(e.target.value)}
            className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
          >
            {BOARD_PRESETS.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label}
              </option>
            ))}
          </select>
          <button
            type="button"
            disabled={loading}
            onClick={handleSeedPreset}
            className="rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            Apply Scheme
          </button>
          <button
            type="button"
            onClick={load}
            className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 py-1.5 font-medium hover:bg-[var(--bg-hover)]"
          >
            <RefreshCw className="h-3.5 w-3.5" /> Refresh
          </button>
        </div>

        <div className="flex items-center gap-3 text-xs text-[var(--text-muted)]">
          {matrix && (
            <span className="tabular-nums">
              Total Weight: <strong className="text-[var(--text-primary)]">{matrix.total_weight_pct}%</strong> • Avg:{" "}
              <strong className="text-[var(--text-primary)]">{matrix.class_average_pct}%</strong>
            </span>
          )}
          {onSyncHpc && (
            <button
              type="button"
              onClick={onSyncHpc}
              className="rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 py-1.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              Sync to HPC
            </button>
          )}
        </div>
      </SurfaceCard>

      {toast && (
        <div className="rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-3 py-2 text-xs text-[var(--status-success)]">
          {toast}
        </div>
      )}

      {!matrix || matrix.categories.length === 0 ? (
        <SurfaceCard className="p-8 text-center text-xs text-[var(--text-muted)]">
          No grading categories configured for {subjectCode}. Pick a board preset above and click Apply Scheme.
        </SurfaceCard>
      ) : (
        <SurfaceCard className="overflow-x-auto">
          <table className="w-full border-collapse text-left text-[13px]">
            <thead>
              <tr className="border-b border-[var(--border-default)] text-[11px] font-medium text-[var(--text-muted)]">
                <th className="sticky-col px-4 py-2.5">Roll</th>
                <th className="px-4 py-2.5">Student</th>
                {matrix.categories.map((cat) => (
                  <th key={cat.category_code} className="px-3 py-2.5 text-right">
                    <div>{cat.name}</div>
                    <div className="tabular-nums text-[10px]">
                      {cat.weight_pct}%{cat.require_separate_pass ? " • sep. pass" : ""}
                    </div>
                  </th>
                ))}
                <th className="px-3 py-2.5 text-right">Total %</th>
                <th className="px-3 py-2.5 text-center">Grade</th>
                <th className="px-4 py-2.5 text-center">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {matrix.rows.map((row) => (
                <tr key={row.student_id} className="hover:bg-[var(--bg-hover)]">
                  <td className="px-4 py-2.5 tabular-nums text-[var(--text-muted)]">{row.roll_no}</td>
                  <td className="px-4 py-2.5 font-medium">{row.student_name}</td>
                  {row.category_scores.map((cs) => (
                    <td
                      key={cs.category_code}
                      className={`px-3 py-2.5 text-right tabular-nums ${
                        cs.require_separate_pass && !cs.passed
                          ? "font-semibold text-[var(--status-danger)]"
                          : "text-[var(--text-secondary)]"
                      }`}
                    >
                      {cs.raw_pct !== null ? `${cs.weighted_score}` : "—"}
                    </td>
                  ))}
                  <td className="px-3 py-2.5 text-right font-semibold tabular-nums">
                    {row.total_weighted_pct}%
                  </td>
                  <td className="px-3 py-2.5 text-center font-semibold tabular-nums">
                    {row.letter_grade}
                  </td>
                  <td className="px-4 py-2.5 text-center">
                    {row.passed ? (
                      <span className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--status-success)]">
                        <CheckCircle2 className="h-3 w-3" /> Pass
                      </span>
                    ) : (
                      <span
                        title={row.failed_components.join(", ")}
                        className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--status-danger-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--status-danger)]"
                      >
                        <AlertTriangle className="h-3 w-3" /> Essential Repeat
                      </span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </SurfaceCard>
      )}
    </div>
  );
};
