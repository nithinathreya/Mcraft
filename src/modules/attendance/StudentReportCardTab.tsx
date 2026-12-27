import React, { useCallback, useEffect, useState } from "react";
import { FileText, ShieldCheck, CalendarDays, TrendingUp } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type {
  AttendanceCondonationPayload,
  JsonDocument,
  StudentAttendanceReport,
  StudentPayload,
} from "@/lib/types";

interface StudentReportCardTabProps {
  selectedClass: string;
  students: JsonDocument<StudentPayload>[];
  academicYear: string;
  minRequiredPct: number;
}

export const StudentReportCardTab: React.FC<StudentReportCardTabProps> = ({
  selectedClass,
  students,
  academicYear,
  minRequiredPct,
}) => {
  const [selectedStudentId, setSelectedStudentId] = useState("");
  const [report, setReport] = useState<StudentAttendanceReport | null>(null);
  const [condonations, setCondonations] = useState<JsonDocument<AttendanceCondonationPayload>[]>([]);
  const [condReason, setCondReason] = useState("medical");
  const [condRemarks, setCondRemarks] = useState("");
  const [condStatus, setCondStatus] = useState<"pending" | "approved" | "rejected">("approved");
  const [busyPdf, setBusyPdf] = useState(false);

  useEffect(() => {
    if (students.length > 0 && !students.some((s) => s.id === selectedStudentId)) {
      setSelectedStudentId(students[0].id);
    }
  }, [students, selectedStudentId]);

  const load = useCallback(async () => {
    if (!selectedStudentId) {
      setReport(null);
      return;
    }
    try {
      const [rep, conds] = await Promise.all([
        tauriApi.getStudentAttendanceReport(selectedClass, selectedStudentId),
        tauriApi.listAttendanceCondonations(selectedClass),
      ]);
      setReport(rep);
      setCondonations(conds.filter((c) => c.payload.student_id === selectedStudentId));
    } catch {
      setReport(null);
    }
  }, [selectedClass, selectedStudentId]);

  useEffect(() => {
    load();
  }, [load]);

  const handleAddCondonation = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!report) return;
    await tauriApi.upsertAttendanceCondonation({
      class_id: selectedClass,
      student_id: report.student_id,
      academic_year: academicYear,
      recorded_attendance_pct: report.raw_pct,
      reason_category: condReason,
      approval_status: condStatus,
      principal_remarks: condRemarks.trim() || "Approved under board guidelines",
    });
    setCondRemarks("");
    await load();
  };

  const handleDownloadNoticePdf = async () => {
    if (!report) return;
    setBusyPdf(true);
    try {
      const bytes = await tauriApi.exportAttendanceNoticePdf(selectedClass, report.student_id, "MCraft School");
      if (bytes.length > 0) {
        const { saveBinaryExport } = await import("@/utils/fileExport");
        const safeName = `attendance_notice_${report.roll_no}_${report.full_name.replace(/\s+/g, "_")}.pdf`;
        await saveBinaryExport(
          new Uint8Array(bytes),
          safeName,
          "PDF Document",
          "pdf",
          "application/pdf"
        );
      }
    } finally {
      setBusyPdf(false);
    }
  };

  const dayColor = (st: string) => {
    switch (st) {
      case "present":
        return "bg-emerald-500 text-white";
      case "absent":
        return "bg-rose-500 text-white";
      case "late":
        return "bg-amber-400 text-slate-900";
      case "excused":
        return "bg-sky-500 text-white";
      case "holiday":
        return "bg-slate-300 dark:bg-slate-700 text-slate-700 dark:text-slate-200";
      default:
        return "bg-[var(--accent-primary)] text-[var(--text-on-accent)]";
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <select
          value={selectedStudentId}
          onChange={(e) => setSelectedStudentId(e.target.value)}
          className="w-full rounded-lg border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2 text-xs font-medium sm:w-auto sm:min-w-[220px] sm:py-1.5"
        >
          {students.length === 0 ? (
            <option value="">No students in class</option>
          ) : (
            students.map((s) => (
              <option key={s.id} value={s.id}>
                #{s.payload.roll_no} — {s.payload.full_name}
              </option>
            ))
          )}
        </select>

        {report && (
          <button
            type="button"
            onClick={handleDownloadNoticePdf}
            disabled={busyPdf}
            className="inline-flex items-center gap-1.5 rounded-lg bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-700 disabled:opacity-50"
          >
            <FileText className="w-3.5 h-3.5" />
            {busyPdf ? "Generating..." : "Parent Notice PDF"}
          </button>
        )}
      </div>

      {report ? (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
          <div className="space-y-4 lg:col-span-7">
            <SurfaceCard className="p-4 space-y-3">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-base font-semibold">{report.full_name}</h3>
                  <p className="text-xs text-[var(--text-muted)]">Roll No: {report.roll_no} • {report.total_sessions} sessions recorded</p>
                </div>
                <div className="text-right">
                  <div className="text-2xl font-bold tabular-nums text-[var(--accent-primary)]">
                    {report.effective_pct.toFixed(1)}%
                  </div>
                  <div className="text-[11px] text-[var(--text-muted)]">Raw: {report.raw_pct.toFixed(1)}%</div>
                </div>
              </div>

              <div className="grid grid-cols-2 sm:grid-cols-4 gap-2 text-xs">
                <div className="rounded-lg bg-emerald-500/10 p-2.5">
                  <div className="text-[10px] text-[var(--text-muted)]">Present</div>
                  <div className="text-base font-semibold text-emerald-600">{report.present}</div>
                </div>
                <div className="rounded-lg bg-rose-500/10 p-2.5">
                  <div className="text-[10px] text-[var(--text-muted)]">Absent</div>
                  <div className="text-base font-semibold text-rose-600">{report.absent}</div>
                </div>
                <div className="rounded-lg bg-amber-500/10 p-2.5">
                  <div className="text-[10px] text-[var(--text-muted)]">Late</div>
                  <div className="text-base font-semibold text-amber-600">{report.late}</div>
                </div>
                <div className="rounded-lg bg-sky-500/10 p-2.5">
                  <div className="text-[10px] text-[var(--text-muted)]">Condonation</div>
                  <div className="text-base font-semibold text-sky-600">+{report.approved_condonation_days}d</div>
                </div>
              </div>

              <div className="flex items-center gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
                <TrendingUp className="w-4 h-4 text-[var(--accent-primary)] shrink-0" />
                {report.sessions_needed_for_target > 0 ? (
                  <span>
                    Needs <strong>{report.sessions_needed_for_target}</strong> consecutive Present sessions to reach{" "}
                    <strong>{minRequiredPct}%</strong>.
                  </span>
                ) : (
                  <span>
                    Eligible under board policy — safe buffer of <strong>{report.safe_absences_remaining}</strong> sessions.
                  </span>
                )}
              </div>
            </SurfaceCard>

            <SurfaceCard className="p-4 space-y-3">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <CalendarDays className="w-4 h-4 text-[var(--accent-primary)]" />
                Attendance Calendar Heatmap
              </div>
              <div className="flex flex-wrap gap-1.5">
                {report.calendar_days.length === 0 ? (
                  <span className="text-xs text-[var(--text-muted)]">No day entries recorded yet.</span>
                ) : (
                  report.calendar_days.map((d) => (
                    <div
                      key={d.date}
                      title={`${d.date}: ${d.status} (${d.sessions_count} sessions)`}
                      className={`rounded-md px-2 py-1 text-[10px] font-semibold ${dayColor(d.status)}`}
                    >
                      {d.date.slice(5)}
                    </div>
                  ))
                )}
              </div>
            </SurfaceCard>
          </div>

          <div className="space-y-4 lg:col-span-5">
            <SurfaceCard className="p-4 space-y-3">
              <h3 className="text-sm font-semibold">Subject-wise Breakdown</h3>
              <div className="space-y-2">
                {report.subject_breakdown.length === 0 ? (
                  <p className="text-xs text-[var(--text-muted)]">No subject-tagged sessions yet.</p>
                ) : (
                  report.subject_breakdown.map((sb) => (
                    <div key={sb.subject_code} className="space-y-1 text-xs">
                      <div className="flex justify-between">
                        <span className="font-medium">{sb.subject_code}</span>
                        <span>{sb.attended_sessions}/{sb.total_sessions} ({sb.attendance_pct.toFixed(1)}%)</span>
                      </div>
                      <div className="h-1.5 rounded-full bg-[var(--bg-hover)] overflow-hidden">
                        <div
                          className="h-full bg-[var(--accent-primary)] rounded-full"
                          style={{ width: `${Math.min(100, sb.attendance_pct)}%` }}
                        />
                      </div>
                    </div>
                  ))
                )}
              </div>
            </SurfaceCard>

            <SurfaceCard className="p-4 space-y-3">
              <div className="flex items-center gap-2 text-sm font-semibold">
                <ShieldCheck className="w-4 h-4 text-emerald-500" />
                Condonation Ledger
              </div>
              <form onSubmit={handleAddCondonation} className="space-y-2 text-xs">
                <div className="flex gap-2">
                  <select
                    value={condReason}
                    onChange={(e) => setCondReason(e.target.value)}
                    className="flex-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
                  >
                    <option value="medical">Medical</option>
                    <option value="sports">Sports / NCC</option>
                    <option value="family_emergency">Family Emergency</option>
                    <option value="official_event">Official Event</option>
                  </select>
                  <select
                    value={condStatus}
                    onChange={(e) => setCondStatus(e.target.value as "pending" | "approved" | "rejected")}
                    className="rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
                  >
                    <option value="approved">Approved</option>
                    <option value="pending">Pending</option>
                    <option value="rejected">Rejected</option>
                  </select>
                </div>
                <input
                  value={condRemarks}
                  onChange={(e) => setCondRemarks(e.target.value)}
                  placeholder="Principal remarks / certificate reference..."
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
                <button
                  type="submit"
                  className="w-full rounded-md bg-emerald-600 px-3 py-1.5 font-semibold text-white hover:bg-emerald-700"
                >
                  Log Condonation Entry
                </button>
              </form>
              <div className="space-y-1.5 max-h-36 overflow-y-auto">
                {condonations.map((c) => (
                  <div key={c.id} className="rounded-md border border-[var(--border-subtle)] px-2.5 py-1.5 text-[11px] flex justify-between">
                    <span className="truncate">{c.payload.reason_category} — {c.payload.principal_remarks}</span>
                    <span className="font-semibold uppercase ml-2">{c.payload.approval_status}</span>
                  </div>
                ))}
              </div>
            </SurfaceCard>
          </div>
        </div>
      ) : (
        <SurfaceCard className="p-8 text-center text-xs text-[var(--text-muted)]">
          Select a student to inspect their attendance report card, calendar heatmap, and condonation eligibility.
        </SurfaceCard>
      )}
    </div>
  );
};
