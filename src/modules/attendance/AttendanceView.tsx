import React, { useCallback, useEffect, useState } from "react";
import { CheckCircle2, Plus, ClipboardCheck, Users, BarChart3, IdCard, Settings2, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { useAppStore } from "@/store/appStore";
import { filterClassesForSession, hasPermission, isCoordinatorRole } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import { getLocalIsoDate } from "@/utils/localDate";
import type {
  AdminAttendanceOverview,
  AttendanceEntry,
  AttendancePolicy,
  AttendanceRecordPayload,
  CourseClassPayload,
  JsonDocument,
  LowAttendanceAlert,
  StudentPayload,
} from "@/lib/types";
import { DailyRollCallTab } from "./DailyRollCallTab";
import { FacultyAttendanceTab } from "./FacultyAttendanceTab";
import { AttendanceSummaryTab } from "./AttendanceSummaryTab";
import { StudentReportCardTab } from "./StudentReportCardTab";
import { AttendancePolicyRosterTab } from "./AttendancePolicyRosterTab";

type AttendanceTab = "rollcall" | "faculty" | "summary" | "student" | "policy";

export const AttendanceView: React.FC = () => {
  const { activeSession } = useAppStore();
  const canManageClasses = hasPermission(activeSession, "manage_classes");
  const canManageFaculty = hasPermission(activeSession, "manage_faculty_attendance");
  const canManagePolicy = hasPermission(activeSession, "manage_attendance_policy");
  const canDeleteRecord = hasPermission(activeSession, "delete_attendance_record");
  const showAdminBanner = isCoordinatorRole(activeSession);
  const [tab, setTab] = useState<AttendanceTab>("rollcall");
  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [selectedClass, setSelectedClass] = useState("");
  const [classMenuOpen, setClassMenuOpen] = useState(false);
  const [sessionSlot, setSessionSlot] = useState("morning");
  const [date, setDate] = useState(() => getLocalIsoDate());
  const [photoPreview, setPhotoPreview] = useState<string | null>(null);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);

  const [students, setStudents] = useState<JsonDocument<StudentPayload>[]>([]);
  const [entries, setEntries] = useState<AttendanceEntry[]>([]);
  const [ledger, setLedger] = useState<JsonDocument<AttendanceRecordPayload>[]>([]);
  const [alerts, setAlerts] = useState<LowAttendanceAlert[]>([]);
  const [overview, setOverview] = useState<AdminAttendanceOverview | null>(null);
  const [policy, setPolicy] = useState<AttendancePolicy>({
    min_required_pct: 75,
    condonation_floor_pct: 60,
    late_policy: "count_present",
    lates_per_absent: 3,
    excused_counts_as_present: true,
    consecutive_absent_alert_days: 3,
    academic_year: "2026-2027",
  });

  const [showAddClass, setShowAddClass] = useState(false);
  const [newClassName, setNewClassName] = useState("");
  const [newClassGrade, setNewClassGrade] = useState(10);
  const [newClassBoard, setNewClassBoard] = useState("CBSE");

  const hydrateOverviewAndPolicy = useCallback(async () => {
    const [pol, ov] = await Promise.all([
      tauriApi.getAttendancePolicy(),
      tauriApi.getAdminAttendanceOverview(date),
    ]);
    setPolicy(pol);
    setOverview(ov);
    return pol;
  }, [date]);

  const hydrateClassData = useCallback(
    async (cid: string, minPct = policy.min_required_pct) => {
      const [stuList, hist, lowAlerts] = await Promise.all([
        tauriApi.listStudents(cid),
        tauriApi.getClassAttendanceLedger(cid),
        tauriApi.getLowAttendanceAlerts(cid, minPct),
      ]);
      setStudents(stuList);
      setLedger(hist);
      setAlerts(lowAlerts);

      const existingForSlot = hist.find(
        (r) => r.payload.date === date && r.payload.session_slot === sessionSlot
      );
      if (existingForSlot) {
        setEntries(existingForSlot.payload.entries);
      } else {
        setEntries(
          stuList.map((s) => ({
            student_id: s.id,
            roll_no: s.payload.roll_no,
            student_name: s.payload.full_name,
            status: "present",
            raw_ocr_token: "P",
            confidence: 1.0,
            manually_overridden: false,
          }))
        );
      }
    },
    [date, sessionSlot, policy.min_required_pct]
  );

  useEffect(() => {
    tauriApi.listClasses().then((rawList) => {
      const clsList = filterClassesForSession(rawList, activeSession);
      setClasses(clsList);
      if (clsList.length > 0 && !clsList.some((c) => c.id === selectedClass)) {
        setSelectedClass(clsList[0].id);
      }
    });
  }, [selectedClass, activeSession]);

  useEffect(() => {
    hydrateOverviewAndPolicy().then((pol) => hydrateClassData(selectedClass, pol.min_required_pct));
  }, [selectedClass, hydrateOverviewAndPolicy, hydrateClassData]);

  const handleCreateClass = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newClassName.trim()) return;
    const sectionMatch = newClassName.trim().match(/[-\s]([A-Za-z0-9]+)$/);
    const section = sectionMatch ? sectionMatch[1].toUpperCase() : "A";
    const created = await tauriApi.upsertClass({
      name: newClassName.trim(),
      grade_level: newClassGrade,
      section,
      board_code: newClassBoard,
      academic_year: policy.academic_year,
      subjects: [{ subject_code: "GEN", subject_name: "General", periods_per_week: 6 }],
      is_archived: 0,
    });
    setClasses((prev) => [...prev, created]);
    setSelectedClass(created.id);
    setNewClassName("");
    setShowAddClass(false);
  };

  const handleDeposit = async () => {
    setSaveStatus("saving");
    try {
      await tauriApi.commitAttendanceRecord({
        classId: selectedClass,
        date,
        sessionSlot,
        sourceType: photoPreview ? "photo_ocr" : "manual",
        takenByTeacherId:
          activeSession?.linked_teacher_id ?? activeSession?.profile_id ?? "system",
        entries,
      });
      await hydrateOverviewAndPolicy();
      await hydrateClassData(selectedClass);
      setSaveStatus("saved");
      setLastSavedAt(new Date());
    } catch {
      setSaveStatus("error");
    }
  };

  const handleDeleteRecord = async (id: string) => {
    if (!canDeleteRecord) return;
    await tauriApi.deleteRecord("attendance_records", id);
    await hydrateOverviewAndPolicy();
    await hydrateClassData(selectedClass);
  };

  const TABS: { id: AttendanceTab; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
    { id: "rollcall", label: "Daily Roll Call", icon: ClipboardCheck },
    ...(canManageFaculty
      ? [{ id: "faculty" as const, label: "Faculty Register", icon: Users }]
      : []),
    { id: "summary", label: "Summary & Analytics", icon: BarChart3 },
    { id: "student", label: "Student Report Card", icon: IdCard },
    ...(canManagePolicy
      ? [{ id: "policy" as const, label: "Policies & Roster", icon: Settings2 }]
      : []),
  ];

  return (
    <div className="space-y-4">
      {/* Compact Header Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="min-w-0">
            <h1 className="truncate whitespace-nowrap text-base font-semibold tracking-tight">
              Attendance Studio
            </h1>
            <p className="hidden truncate text-[11px] text-[var(--text-secondary)] md:block">
              Daily roll call • Photo OCR • Faculty register • Condonation &amp; policy
            </p>
          </div>
          <div className="shrink-0">
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} onRetry={handleDeposit} />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            <div className="relative min-w-[140px]">
              <button
                type="button"
                aria-label="Select Class"
                aria-haspopup="listbox"
                aria-expanded={classMenuOpen}
                onClick={() => setClassMenuOpen((o) => !o)}
                className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                <span className="truncate">
                  {classes.find((c) => c.id === selectedClass)?.payload.name ??
                    (classes.length === 0 ? "No classes yet" : "Select class")}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    classMenuOpen ? "rotate-180" : ""
                  }`}
                />
              </button>
              {classMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setClassMenuOpen(false)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-60 w-52 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                  >
                    {classes.length === 0 && (
                      <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No classes yet</div>
                    )}
                    {classes.map((c) => (
                      <button
                        key={c.id}
                        type="button"
                        role="option"
                        aria-selected={selectedClass === c.id}
                        onClick={() => {
                          setSelectedClass(c.id);
                          setClassMenuOpen(false);
                        }}
                        className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                          selectedClass === c.id
                            ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <span className="truncate">{c.payload.name}</span>
                        {selectedClass === c.id && <Check className="h-3.5 w-3.5 shrink-0" />}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>

            {canManageClasses && (
              <button
                type="button"
                onClick={() => setShowAddClass((v) => !v)}
                className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <Plus className="h-3.5 w-3.5" />
                <span className="hidden sm:inline">Add Class</span>
              </button>
            )}

            <input
              type="date"
              value={date}
              onChange={(e) => setDate(e.target.value)}
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
            />
          </div>

          {tab === "rollcall" && (
            <button
              onClick={handleDeposit}
              className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--status-success)] px-3 text-xs font-semibold text-white shadow-sm hover:opacity-95"
            >
              <CheckCircle2 className="h-3.5 w-3.5" />
              <span>Deposit</span>
            </button>
          )}
        </div>
      </div>

      {/* Principal / Admin KPI Banner */}
      {showAdminBanner && overview && (
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
          <SurfaceCard className="p-3">
            <div className="text-[11px] text-[var(--text-muted)]">Classes Marked Today</div>
            <div className="text-lg font-semibold">
              {overview.classes_marked_today} / {overview.total_classes}
            </div>
          </SurfaceCard>
          <SurfaceCard className="p-3">
            <div className="text-[11px] text-[var(--text-muted)]">Student Attendance Today</div>
            <div className="text-lg font-semibold text-emerald-600">
              {overview.student_attendance_pct_today.toFixed(1)}%
            </div>
          </SurfaceCard>
          <SurfaceCard className="p-3">
            <div className="text-[11px] text-[var(--text-muted)]">Faculty Present</div>
            <div className="text-lg font-semibold tabular-nums text-[var(--accent-primary)]">
              {overview.faculty_present_today} / {overview.total_faculty}
            </div>
          </SurfaceCard>
          <SurfaceCard className="p-3">
            <div className="text-[11px] text-[var(--text-muted)]">Low-Attendance / Streak Alerts</div>
            <div className="text-lg font-semibold text-rose-600">
              {overview.low_attendance_student_count} / {overview.consecutive_absent_alerts.length}
            </div>
          </SurfaceCard>
        </div>
      )}

      {showAddClass && (
        <SurfaceCard className="p-4">
          <form onSubmit={handleCreateClass} className="flex flex-wrap items-end gap-3 text-xs">
            <label className="w-full flex-1 space-y-1 sm:w-auto sm:min-w-[180px]">
              <span className="text-[var(--text-secondary)]">Class Name</span>
              <input
                value={newClassName}
                onChange={(e) => setNewClassName(e.target.value)}
                placeholder="e.g. Class 10-B"
                className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              />
            </label>
            <label className="w-24 space-y-1">
              <span className="text-[var(--text-secondary)]">Grade</span>
              <input
                type="number"
                min={1}
                max={12}
                value={newClassGrade}
                onChange={(e) => setNewClassGrade(Number(e.target.value))}
                className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              />
            </label>
            <label className="w-28 space-y-1">
              <span className="text-[var(--text-secondary)]">Board</span>
              <select
                value={newClassBoard}
                onChange={(e) => setNewClassBoard(e.target.value)}
                className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              >
                <option value="CBSE">CBSE</option>
                <option value="ICSE">ICSE</option>
                <option value="STATE">STATE</option>
              </select>
            </label>
            <button type="submit" className="rounded-md bg-[var(--accent-primary)] px-3 py-1.5 font-semibold text-[var(--text-on-accent)]">
              Create
            </button>
          </form>
        </SurfaceCard>
      )}

      {/* 5-Tab Studio Bar */}
      <div className="flex flex-wrap gap-1 rounded-xl border border-[var(--border-default)] bg-[var(--bg-surface)] p-1">
        {TABS.map((t) => {
          const Icon = t.icon;
          const active = tab === t.id;
          return (
            <button
              key={t.id}
              type="button"
              onClick={() => setTab(t.id)}
              className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                active
                  ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {tab === "rollcall" && (
        <DailyRollCallTab
          selectedClass={selectedClass}
          date={date}
          sessionSlot={sessionSlot}
          onSessionSlotChange={setSessionSlot}
          entries={entries}
          onEntriesChange={(next) => {
            setEntries(next);
            setSaveStatus("unsaved");
          }}
          alerts={alerts}
          minRequiredPct={policy.min_required_pct}
          photoPreview={photoPreview}
          onPhotoPreviewChange={setPhotoPreview}
          onSave={handleDeposit}
          onStudentAdded={() => hydrateClassData(selectedClass)}
        />
      )}

      {tab === "faculty" && (
        <FacultyAttendanceTab date={date} onSaved={() => hydrateOverviewAndPolicy()} />
      )}

      {tab === "summary" && (
        <AttendanceSummaryTab
          selectedClass={selectedClass}
          ledger={ledger}
          onDeleteRecord={handleDeleteRecord}
        />
      )}

      {tab === "student" && (
        <StudentReportCardTab
          selectedClass={selectedClass}
          students={students}
          academicYear={policy.academic_year}
          minRequiredPct={policy.min_required_pct}
        />
      )}

      {tab === "policy" && (
        <AttendancePolicyRosterTab
          selectedClass={selectedClass}
          policy={policy}
          onPolicySaved={(next) => {
            setPolicy(next);
            hydrateClassData(selectedClass, next.min_required_pct);
          }}
          onRosterImported={async () => {
            await hydrateOverviewAndPolicy();
            await hydrateClassData(selectedClass);
          }}
        />
      )}
    </div>
  );
};
