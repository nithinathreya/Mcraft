import React, { useCallback, useEffect, useState } from "react";
import { Download, Search, Trash2, BarChart3 } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import { getCurrentMonthRange } from "@/utils/localDate";
import type { AttendanceRecordPayload, ClassAttendanceSummary, JsonDocument } from "@/lib/types";

interface AttendanceSummaryTabProps {
  selectedClass: string;
  ledger: JsonDocument<AttendanceRecordPayload>[];
  onDeleteRecord: (id: string) => Promise<void>;
}

export const AttendanceSummaryTab: React.FC<AttendanceSummaryTabProps> = ({
  selectedClass,
  ledger,
  onDeleteRecord,
}) => {
  const [fromDate, setFromDate] = useState(() => getCurrentMonthRange().start);
  const [toDate, setToDate] = useState(() => getCurrentMonthRange().end);
  const [search, setSearch] = useState("");
  const [summary, setSummary] = useState<ClassAttendanceSummary | null>(null);

  const loadSummary = useCallback(async () => {
    const res = await tauriApi.getClassAttendanceSummary(selectedClass, fromDate, toDate);
    setSummary(res);
  }, [selectedClass, fromDate, toDate]);

  useEffect(() => {
    loadSummary();
  }, [loadSummary]);

  const handleExportCsv = async () => {
    const month = fromDate.slice(0, 7);
    const csv = await tauriApi.exportAttendanceMusterCsv(selectedClass, month);
    if (!csv) return;
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `attendance_muster_${selectedClass}_${month}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const filteredLedger = ledger.filter((r) => {
    if (!search.trim()) return true;
    const q = search.toLowerCase();
    return r.payload.date.includes(q) || r.payload.session_slot.toLowerCase().includes(q);
  });

  return (
    <div className="space-y-4">
      <SurfaceCard className="p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <BarChart3 className="w-4 h-4 text-[var(--accent-primary)]" />
            <h3 className="text-sm font-semibold">Class Attendance Summary Matrix</h3>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-xs">
            <input
              type="date"
              value={fromDate}
              onChange={(e) => setFromDate(e.target.value)}
              className="rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
            />
            <span className="text-[var(--text-muted)]">to</span>
            <input
              type="date"
              value={toDate}
              onChange={(e) => setToDate(e.target.value)}
              className="rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
            />
            <button
              type="button"
              onClick={handleExportCsv}
              className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-emerald-700"
            >
              <Download className="w-3.5 h-3.5" />
              Muster CSV
            </button>
          </div>
        </div>

        {summary && (
          <div className="flex flex-wrap gap-3 text-xs text-[var(--text-secondary)]">
            <span>Sessions: <strong>{summary.total_sessions}</strong></span>
            <span>Class Average: <strong>{summary.average_attendance_pct.toFixed(1)}%</strong></span>
            <span>Holidays Excluded: <strong>{summary.holiday_count}</strong></span>
          </div>
        )}

        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-[var(--border-subtle)] text-left text-[11px] text-[var(--text-muted)]">
                <th className="py-2 pr-2">Roll</th>
                <th className="py-2 px-2">Student</th>
                <th className="py-2 px-2">Sessions</th>
                <th className="py-2 px-2">P</th>
                <th className="py-2 px-2">A</th>
                <th className="py-2 px-2">L</th>
                <th className="py-2 px-2">E</th>
                <th className="py-2 px-2">Streak</th>
                <th className="py-2 px-2">Effective %</th>
                <th className="py-2 pl-2">Status</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {!summary || summary.rows.length === 0 ? (
                <tr>
                  <td colSpan={10} className="py-6 text-center text-[var(--text-muted)]">
                    No attendance records in this date range.
                  </td>
                </tr>
              ) : (
                summary.rows.map((r) => (
                  <tr key={r.student_id}>
                    <td className="py-2 pr-2 font-mono text-[11px]">{r.roll_no}</td>
                    <td className="py-2 px-2 font-medium">{r.full_name}</td>
                    <td className="py-2 px-2">{r.total_sessions}</td>
                    <td className="py-2 px-2 text-emerald-600">{r.present}</td>
                    <td className="py-2 px-2 text-rose-600">{r.absent}</td>
                    <td className="py-2 px-2 text-amber-600">{r.late}</td>
                    <td className="py-2 px-2 text-sky-600">{r.excused}</td>
                    <td className="py-2 px-2">{r.current_absent_streak > 0 ? `${r.current_absent_streak}d` : "-"}</td>
                    <td className="py-2 px-2 font-semibold">{r.effective_pct.toFixed(1)}%</td>
                    <td className="py-2 pl-2">
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-semibold uppercase ${
                          r.eligibility_status === "eligible"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : r.eligibility_status === "condonation_needed"
                            ? "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                            : "bg-rose-500/15 text-rose-700 dark:text-rose-300"
                        }`}
                      >
                        {r.eligibility_status.replace("_", " ")}
                      </span>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </SurfaceCard>

      <SurfaceCard className="p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">Historical Register ({filteredLedger.length})</h3>
          <div className="relative">
            <Search className="absolute left-2.5 top-1/2 -translate-y-1/2 w-3.5 h-3.5 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Filter date or slot..."
              className="rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] pl-8 pr-2.5 py-1 text-xs"
            />
          </div>
        </div>
        <div className="divide-y divide-[var(--border-subtle)] max-h-64 overflow-y-auto">
          {filteredLedger.map((rec) => (
            <div key={rec.id} className="flex items-center justify-between py-2 text-xs">
              <div>
                <span className="font-semibold">{rec.payload.date}</span>
                <span className="ml-2 text-[var(--text-muted)]">{rec.payload.session_slot}</span>
              </div>
              <div className="flex items-center gap-3">
                <span className="text-emerald-600">P:{rec.payload.summary.present}</span>
                <span className="text-rose-600">A:{rec.payload.summary.absent}</span>
                <span className="text-amber-600">L:{rec.payload.summary.late}</span>
                <button
                  type="button"
                  onClick={() => onDeleteRecord(rec.id)}
                  className="p-1 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/30 rounded"
                  title="Delete record"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>
      </SurfaceCard>
    </div>
  );
};
