import React, { useCallback, useEffect, useState } from "react";
import { Save, Users, CalendarRange, ArrowRightLeft } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import { useAppStore } from "@/store/appStore";
import type { FacultyAttendanceEntry, FacultyAttendanceSummaryRow } from "@/lib/types";

interface FacultyAttendanceTabProps {
  date: string;
  onSaved: () => void;
}

const STATUS_OPTS: { value: FacultyAttendanceEntry["status"]; label: string; cls: string }[] = [
  { value: "present", label: "Present", cls: "bg-emerald-600 text-white" },
  { value: "absent", label: "Absent", cls: "bg-rose-600 text-white" },
  { value: "casual_leave", label: "CL", cls: "bg-amber-500 text-white" },
  { value: "medical_leave", label: "ML", cls: "bg-orange-600 text-white" },
  { value: "on_duty", label: "OD", cls: "bg-sky-600 text-white" },
  { value: "half_day", label: "HD", cls: "bg-[var(--accent-primary)] text-[var(--text-on-accent)]" },
];

export const FacultyAttendanceTab: React.FC<FacultyAttendanceTabProps> = ({ date, onSaved }) => {
  const setActiveModule = useAppStore((s) => s.setActiveModule);
  const [entries, setEntries] = useState<FacultyAttendanceEntry[]>([]);
  const [summary, setSummary] = useState<FacultyAttendanceSummaryRow[]>([]);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const monthPrefix = date.slice(0, 7);
  const fromDate = `${monthPrefix}-01`;
  const toDate = `${monthPrefix}-31`;

  const load = useCallback(async () => {
    const [daily, sum] = await Promise.all([
      tauriApi.getFacultyAttendanceByDate(date),
      tauriApi.getFacultyAttendanceSummary(fromDate, toDate),
    ]);
    setEntries(daily.entries);
    setSummary(sum);
  }, [date, fromDate, toDate]);

  useEffect(() => {
    load();
  }, [load]);

  const setStatus = (idx: number, status: FacultyAttendanceEntry["status"]) => {
    setEntries((prev) => prev.map((e, i) => (i === idx ? { ...e, status } : e)));
  };

  const handleSave = async () => {
    setSaving(true);
    setMessage(null);
    try {
      await tauriApi.commitFacultyAttendance(date, "principal", entries);
      await load();
      onSaved();
      setMessage("Faculty register saved to encrypted vault.");
    } catch (err) {
      setMessage(err instanceof Error ? err.message : "Failed to save faculty register");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Users className="w-4 h-4 text-[var(--accent-primary)]" />
            <h3 className="text-sm font-semibold">Faculty Daily Register — {date}</h3>
          </div>
          <div className="flex items-center gap-2">
            {message && <span className="text-xs text-emerald-600 font-medium">{message}</span>}
            <button
              type="button"
              onClick={handleSave}
              disabled={saving || entries.length === 0}
              className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
            >
              <Save className="w-3.5 h-3.5" />
              {saving ? "Saving..." : "Save Faculty Register"}
            </button>
          </div>
        </div>

        <div className="divide-y divide-[var(--border-subtle)] rounded-lg border border-[var(--border-subtle)]">
          {entries.length === 0 ? (
            <div className="p-6 text-center text-xs text-[var(--text-muted)]">
              No active teachers found in Timetable / Faculty roster. Add teachers in Timetable Studio first.
            </div>
          ) : (
            entries.map((e, idx) => {
              const isAbsent = ["absent", "casual_leave", "medical_leave"].includes(e.status);
              return (
                <div key={e.teacher_id} className="flex flex-wrap items-center justify-between gap-2 px-3 py-2.5 text-xs">
                  <div>
                    <div className="font-semibold">{e.teacher_name}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">{e.department || "General"}</div>
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    {STATUS_OPTS.map((opt) => (
                      <button
                        key={opt.value}
                        type="button"
                        onClick={() => setStatus(idx, opt.value)}
                        className={`rounded-md px-2 py-1 text-[11px] font-medium border transition ${
                          e.status === opt.value
                            ? `${opt.cls} border-transparent`
                            : "border-[var(--border-default)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        {opt.label}
                      </button>
                    ))}
                    {isAbsent && (
                      <button
                        type="button"
                        onClick={() => setActiveModule("timetable")}
                        className="ml-2 inline-flex items-center gap-1 rounded-md bg-amber-500/15 border border-amber-400/50 px-2 py-1 text-[11px] font-semibold text-amber-700 dark:text-amber-300 hover:bg-amber-500/25"
                        title="Open Timetable Studio to assign a proxy teacher"
                      >
                        <ArrowRightLeft className="w-3 h-3" />
                        Assign Proxy
                      </button>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </SurfaceCard>

      <SurfaceCard className="p-4 space-y-3">
        <div className="flex items-center gap-2">
          <CalendarRange className="w-4 h-4 text-emerald-500" />
          <h3 className="text-sm font-semibold">Faculty Monthly Summary ({monthPrefix})</h3>
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-[var(--border-subtle)] text-left text-[11px] text-[var(--text-muted)]">
                <th className="py-2 pr-3">Faculty</th>
                <th className="py-2 px-2">Days</th>
                <th className="py-2 px-2">Present</th>
                <th className="py-2 px-2">Absent</th>
                <th className="py-2 px-2">CL</th>
                <th className="py-2 px-2">ML</th>
                <th className="py-2 px-2">OD</th>
                <th className="py-2 px-2">HD</th>
                <th className="py-2 pl-2 text-right">Attendance %</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {summary.length === 0 ? (
                <tr>
                  <td colSpan={9} className="py-4 text-center text-[var(--text-muted)]">
                    No faculty records committed for {monthPrefix}.
                  </td>
                </tr>
              ) : (
                summary.map((row) => (
                  <tr key={row.teacher_id}>
                    <td className="py-2 pr-3 font-medium">{row.teacher_name}</td>
                    <td className="py-2 px-2">{row.total_days}</td>
                    <td className="py-2 px-2 text-emerald-600">{row.present}</td>
                    <td className="py-2 px-2 text-rose-600">{row.absent}</td>
                    <td className="py-2 px-2">{row.casual_leave}</td>
                    <td className="py-2 px-2">{row.medical_leave}</td>
                    <td className="py-2 px-2">{row.on_duty}</td>
                    <td className="py-2 px-2">{row.half_day}</td>
                    <td className="py-2 pl-2 text-right font-semibold">{row.attendance_pct.toFixed(1)}%</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </SurfaceCard>
    </div>
  );
};
