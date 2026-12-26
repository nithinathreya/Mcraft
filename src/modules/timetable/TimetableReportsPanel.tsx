import React, { useEffect, useState } from "react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { writeTextFile } from "@tauri-apps/plugin-fs";
import { Download } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { TimetableAnalyticsBundle } from "@/lib/types";

interface TimetableReportsPanelProps {
  timetableId: string;
  scheduleStatus: "draft" | "published";
  selectedClassId?: string;
  onNotice: (msg: string) => void;
}

export const TimetableReportsPanel: React.FC<TimetableReportsPanelProps> = ({
  timetableId,
  scheduleStatus,
  selectedClassId,
  onNotice,
}) => {
  const [bundle, setBundle] = useState<TimetableAnalyticsBundle | null>(null);

  useEffect(() => {
    tauriApi
      .getTimetableReports(timetableId, scheduleStatus)
      .then(setBundle)
      .catch(() => setBundle(null));
  }, [timetableId, scheduleStatus]);

  const downloadCsv = async (reportKind: string, filename: string) => {
    const csv = await tauriApi.exportTimetableReportCsv({
      timetableId,
      reportKind,
      status: scheduleStatus,
      classId: reportKind === "selected_class" ? selectedClassId : null,
    });
    if (isTauriRuntime()) {
      const dest = await saveDialog({
        defaultPath: filename,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (dest) {
        await writeTextFile(dest, csv);
        onNotice(`Exported ${filename} → ${dest}`);
      }
    } else {
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = filename;
      a.click();
      URL.revokeObjectURL(url);
      onNotice(`Downloaded ${filename}`);
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-3 p-4">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">CSV Reports</h3>
          <span className="rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold uppercase text-[var(--accent-primary)]">
            {scheduleStatus}
          </span>
        </div>
        <div className="grid grid-cols-2 gap-2 text-xs sm:grid-cols-3">
          {[
            ["all_classes", "All Classes", "timetable_all_classes.csv"],
            ["selected_class", "Selected Class", "timetable_class.csv"],
            ["all_teachers", "Teacher Workload", "timetable_teachers.csv"],
            ["room_utilization", "Room Utilization", "timetable_rooms.csv"],
            ["subject_allocation", "Subject Audit", "timetable_subject_audit.csv"],
            ["conflicts", "Conflicts", "timetable_conflicts.csv"],
          ].map(([kind, label, fn]) => (
            <button
              key={kind}
              type="button"
              onClick={() => downloadCsv(kind, fn)}
              className="inline-flex h-8 w-full items-center justify-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
            >
              <Download className="h-3.5 w-3.5 shrink-0 text-[var(--text-muted)]" />
              <span className="truncate">{label}</span>
            </button>
          ))}
        </div>
      </SurfaceCard>

      {bundle && (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          <SurfaceCard className="p-4 space-y-2.5">
            <h4 className="text-sm font-semibold">Teacher Workload &amp; Utilization</h4>
            <div className="space-y-2 text-xs">
              {bundle.teacher_workload.map((t) => (
                <div key={t.teacher_id} className="space-y-1">
                  <div className="flex justify-between">
                    <span className="font-medium">{t.teacher_name}</span>
                    <span className="font-mono">
                      {t.total_periods}/{t.max_periods_per_week} ({t.utilization_pct.toFixed(0)}%)
                    </span>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/10">
                    <div
                      className={`h-full rounded-full ${
                        t.utilization_pct > 100 ? "bg-rose-500" : "bg-[var(--accent-primary)]"
                      }`}
                      style={{ width: `${Math.min(100, t.utilization_pct)}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </SurfaceCard>

          <SurfaceCard className="p-4 space-y-2.5">
            <h4 className="text-sm font-semibold">Subject Allocation Audit (Planned vs Actual)</h4>
            <div className="max-h-72 overflow-y-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-[var(--border-subtle)] text-[10px] uppercase text-[var(--text-muted)]">
                  <tr>
                    <th className="py-1.5">Class</th>
                    <th className="py-1.5">Subject</th>
                    <th className="py-1.5 text-right">Plan</th>
                    <th className="py-1.5 text-right">Sched</th>
                    <th className="py-1.5 text-right">Delta</th>
                  </tr>
                </thead>
                <tbody>
                  {bundle.subject_allocation.map((r, i) => (
                    <tr key={i} className="border-b border-[var(--border-subtle)]">
                      <td className="py-1.5">{r.class_name}</td>
                      <td className="py-1.5 font-mono">{r.subject_code}</td>
                      <td className="py-1.5 text-right">{r.planned_periods}</td>
                      <td className="py-1.5 text-right">{r.scheduled_periods}</td>
                      <td
                        className={`py-1.5 text-right font-mono font-bold ${
                          r.delta < 0 ? "text-rose-600" : r.delta > 0 ? "text-amber-600" : "text-emerald-600"
                        }`}
                      >
                        {r.delta > 0 ? `+${r.delta}` : r.delta}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </SurfaceCard>
        </div>
      )}
    </div>
  );
};
