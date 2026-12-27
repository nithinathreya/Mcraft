import React, { useEffect, useState } from "react";
import { Camera, Upload, CheckCheck, Plus, Keyboard, AlertTriangle } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ConfidenceBadge } from "@/components/common/ConfidenceBadge";
import { tauriApi } from "@/lib/tauriApi";
import type { AttendanceEntry, LowAttendanceAlert } from "@/lib/types";

interface DailyRollCallTabProps {
  selectedClass: string;
  date: string;
  sessionSlot: string;
  onSessionSlotChange: (slot: string) => void;
  entries: AttendanceEntry[];
  onEntriesChange: (next: AttendanceEntry[]) => void;
  alerts: LowAttendanceAlert[];
  minRequiredPct: number;
  photoPreview: string | null;
  onPhotoPreviewChange: (url: string | null) => void;
  onSave: () => Promise<void>;
  onStudentAdded: () => Promise<void>;
}

export const DailyRollCallTab: React.FC<DailyRollCallTabProps> = ({
  selectedClass,
  sessionSlot,
  onSessionSlotChange,
  entries,
  onEntriesChange,
  alerts,
  minRequiredPct,
  photoPreview,
  onPhotoPreviewChange,
  onSave,
  onStudentAdded,
}) => {
  const [focusedIdx, setFocusedIdx] = useState(0);
  const [newName, setNewName] = useState("");
  const [newRoll, setNewRoll] = useState("");
  const [ocrBusy, setOcrBusy] = useState(false);

  const lowConfCount = entries.filter((e) => e.confidence < 0.85 && !e.manually_overridden).length;
  const presentCount = entries.filter((e) => e.status === "present").length;
  const absentCount = entries.filter((e) => e.status === "absent").length;
  const lateCount = entries.filter((e) => e.status === "late").length;
  const excusedCount = entries.filter((e) => e.status === "excused").length;

  const setStatus = (idx: number, status: AttendanceEntry["status"]) => {
    const next = entries.map((row, i) =>
      i === idx ? { ...row, status, manually_overridden: true } : row
    );
    onEntriesChange(next);
  };

  const markAll = (status: AttendanceEntry["status"]) => {
    onEntriesChange(
      entries.map((row) => ({ ...row, status, manually_overridden: true }))
    );
  };

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) {
        return;
      }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        onSave();
        return;
      }
      if (entries.length === 0) return;
      const key = e.key.toLowerCase();
      const map: Record<string, AttendanceEntry["status"]> = {
        p: "present",
        a: "absent",
        l: "late",
        e: "excused",
      };
      if (map[key]) {
        e.preventDefault();
        setStatus(focusedIdx, map[key]);
        setFocusedIdx((i) => Math.min(entries.length - 1, i + 1));
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setFocusedIdx((i) => Math.min(entries.length - 1, i + 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setFocusedIdx((i) => Math.max(0, i - 1));
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  });

  const handlePhotoUpload = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    onPhotoPreviewChange(URL.createObjectURL(file));
    setOcrBusy(true);
    try {
      const buf = Array.from(new Uint8Array(await file.arrayBuffer()));
      const scanned = await tauriApi.scanAttendancePhoto(selectedClass, buf, ["eng"]);
      if (scanned.length > 0) {
        onEntriesChange(scanned);
      }
    } catch {
      // Fallback: keep photo preview for manual verification
    } finally {
      setOcrBusy(false);
    }
  };

  const handleAddStudent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newName.trim() || !newRoll.trim()) return;
    await tauriApi.upsertStudent({
      class_id: selectedClass,
      roll_no: newRoll.trim(),
      full_name: newName.trim(),
    });
    setNewName("");
    setNewRoll("");
    await onStudentAdded();
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
      {/* Left: Period quick-select + Photo OCR + Low-Attendance Alerts */}
      <div className="space-y-4 lg:col-span-4">
        <SurfaceCard className="p-4 space-y-3">
          <div className="text-xs font-semibold text-[var(--text-secondary)]">Quick Period Slot</div>
          <div className="flex flex-wrap gap-1.5">
            {[
              ["morning", "AM Roll"],
              ["afternoon", "PM Roll"],
              ...Array.from({ length: 8 }, (_, i) => [`period_${i + 1}`, `P${i + 1}`]),
            ].map(([val, label]) => (
              <button
                key={val}
                type="button"
                onClick={() => onSessionSlotChange(val)}
                className={`rounded-md px-2.5 py-1 text-[11px] font-medium border transition ${
                  sessionSlot === val
                    ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)] border-[var(--accent-primary)]"
                    : "border-[var(--border-default)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
        </SurfaceCard>

        <SurfaceCard className="p-4 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold flex items-center gap-2">
              <Camera className="w-4 h-4 text-[var(--accent-primary)]" />
              Photo OCR Scanner
            </h3>
            {ocrBusy && <span className="text-[11px] text-[var(--accent-primary)]">Scanning…</span>}
          </div>
          <label className="flex cursor-pointer flex-col items-center justify-center rounded-xl border border-dashed border-[var(--border-strong)] bg-[var(--bg-canvas)] px-4 py-6 text-center hover:bg-[var(--bg-hover)]">
            <Upload className="w-6 h-6 text-[var(--text-muted)] mb-1" />
            <span className="text-xs font-medium">Upload Register Photo</span>
            <span className="text-[11px] text-[var(--text-muted)]">PNG / JPG processed 100% offline</span>
            <input type="file" accept="image/*" onChange={handlePhotoUpload} className="hidden" />
          </label>
          {photoPreview && (
            <img
              src={photoPreview}
              alt="Attendance register preview"
              className="w-full max-h-48 object-contain rounded-lg border border-[var(--border-subtle)]"
            />
          )}
        </SurfaceCard>

        {alerts.length > 0 && (
          <SurfaceCard className="p-4 space-y-2 border-amber-300/60 dark:border-amber-800/60">
            <div className="flex items-center gap-2 text-xs font-semibold text-amber-700 dark:text-amber-400">
              <AlertTriangle className="w-4 h-4" />
              Below {minRequiredPct}% ({alerts.length})
            </div>
            <div className="max-h-48 overflow-y-auto space-y-1.5 pr-1">
              {alerts.map((a) => (
                <div
                  key={a.student_id}
                  className="flex items-center justify-between rounded-lg bg-amber-50 dark:bg-amber-950/30 px-2.5 py-1.5 text-xs"
                >
                  <span className="font-medium truncate">
                    #{a.roll_no} {a.full_name}
                  </span>
                  <span className="font-semibold text-rose-600">{a.attendance_pct.toFixed(1)}%</span>
                </div>
              ))}
            </div>
          </SurfaceCard>
        )}
      </div>

      {/* Right: 15-Second Keyboard Roll Call Grid */}
      <div className="space-y-3 lg:col-span-8">
        <SurfaceCard className="p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <span className="font-semibold">Roster ({entries.length})</span>
              <span className="px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 font-medium">P: {presentCount}</span>
              <span className="px-2 py-0.5 rounded-full bg-rose-500/10 text-rose-700 dark:text-rose-300 font-medium">A: {absentCount}</span>
              <span className="px-2 py-0.5 rounded-full bg-amber-500/10 text-amber-700 dark:text-amber-300 font-medium">L: {lateCount}</span>
              <span className="px-2 py-0.5 rounded-full bg-sky-500/10 text-sky-700 dark:text-sky-300 font-medium">E: {excusedCount}</span>
              {lowConfCount > 0 && (
                <span className="px-2 py-0.5 rounded-full bg-rose-100 text-rose-700 font-medium">
                  {lowConfCount} low OCR conf
                </span>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="hidden sm:inline-flex items-center gap-1 text-[10px] text-[var(--text-muted)] mr-1">
                <Keyboard className="w-3.5 h-3.5" /> P/A/L/E + ↓
              </span>
              <button
                type="button"
                onClick={() => markAll("present")}
                className="inline-flex items-center gap-1 rounded-md border border-[var(--border-default)] px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                <CheckCheck className="w-3.5 h-3.5 text-emerald-600" /> All P
              </button>
              <button
                type="button"
                onClick={() => markAll("absent")}
                className="inline-flex items-center gap-1 rounded-md border border-[var(--border-default)] px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                All A
              </button>
            </div>
          </div>

          <div className="max-h-[420px] overflow-y-auto divide-y divide-[var(--border-subtle)] rounded-lg border border-[var(--border-subtle)]">
            {entries.length === 0 ? (
              <div className="p-8 text-center text-xs text-[var(--text-muted)]">
                No students in this class yet. Add students below or use Bulk CSV Import in Policies &amp; Roster.
              </div>
            ) : (
              entries.map((row, idx) => {
                const isFocused = idx === focusedIdx;
                return (
                  <div
                    key={row.student_id}
                    onClick={() => setFocusedIdx(idx)}
                    className={`flex flex-col gap-2 px-3 py-2.5 text-xs transition sm:flex-row sm:items-center sm:justify-between sm:py-2 ${
                      isFocused ? "bg-[var(--accent-subtle)]" : "hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      <span className="w-8 shrink-0 font-mono text-[11px] text-[var(--text-muted)]">{row.roll_no}</span>
                      <span className="truncate font-medium">{row.student_name}</span>
                      {row.confidence < 0.99 && !row.manually_overridden && (
                        <ConfidenceBadge score={row.confidence} />
                      )}
                    </div>
                    <div className="flex w-full items-center gap-1.5 sm:w-auto sm:gap-1">
                      {(["present", "absent", "late", "excused"] as const).map((st) => {
                        const active = row.status === st;
                        const activeCls =
                          st === "present"
                            ? "bg-emerald-600 text-white border-emerald-600"
                            : st === "absent"
                            ? "bg-rose-600 text-white border-rose-600"
                            : st === "late"
                            ? "bg-amber-500 text-white border-amber-500"
                            : "bg-sky-600 text-white border-sky-600";
                        return (
                          <button
                            key={st}
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              setFocusedIdx(idx);
                              setStatus(idx, st);
                            }}
                            className={`min-h-[44px] flex-1 rounded-md border px-2 py-1 text-xs font-semibold uppercase transition sm:min-h-0 sm:flex-none sm:text-[11px] ${
                              active ? activeCls : "border-[var(--border-default)] hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            {st[0]}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                );
              })
            )}
          </div>

          <form onSubmit={handleAddStudent} className="flex flex-wrap items-center gap-2 pt-1">
            <input
              value={newRoll}
              onChange={(e) => setNewRoll(e.target.value)}
              placeholder="Roll No"
              className="w-24 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-2 text-xs sm:py-1.5"
            />
            <input
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="Quick add student full name..."
              className="w-full flex-1 rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-2 text-xs sm:w-auto sm:min-w-[180px] sm:py-1.5"
            />
            <button
              type="submit"
              className="inline-flex min-h-[44px] w-full items-center justify-center gap-1 rounded-md bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] sm:min-h-0 sm:w-auto"
            >
              <Plus className="w-3.5 h-3.5" /> Add Student
            </button>
          </form>
        </SurfaceCard>
      </div>

      {/* Sticky mobile thumb-zone Save Attendance bar */}
      {entries.length > 0 && (
        <div className="fixed inset-x-0 bottom-[calc(56px+var(--safe-bottom))] z-20 border-t border-[var(--border-default)] bg-[var(--bg-surface)]/95 px-3 py-2 backdrop-blur-sm md:hidden">
          <button
            type="button"
            onClick={() => onSave()}
            className="flex min-h-[44px] w-full items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 text-xs font-semibold text-[var(--text-on-accent)] shadow-sm active:opacity-90"
          >
            <CheckCheck className="h-4 w-4" />
            Save Attendance ({presentCount}P · {absentCount}A)
          </button>
        </div>
      )}
    </div>
  );
};
