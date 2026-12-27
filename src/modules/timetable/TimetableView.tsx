import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Calendar,
  Check,
  CheckCircle2,
  ChevronDown,
  Download,
  GripVertical,
  Plus,
  Printer,
  Trash2,
  X,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { useAppStore } from "@/store/appStore";
import { hasPermission } from "@/lib/rbac";
import { shouldUseRemoteOrTauri, tauriApi } from "@/lib/tauriApi";
import type {
  CourseClassPayload,
  JsonDocument,
  PeriodSlotDef,
  RoomPayload,
  TeacherPayload,
  TimetableConflict,
  TimetableEntry,
  TimetablePayload,
} from "@/lib/types";
import { TimetableConflictsPanel } from "./TimetableConflictsPanel";
import { TimetableGeneratorPanel } from "./TimetableGeneratorPanel";
import { TimetableProxyPanel } from "./TimetableProxyPanel";
import { TimetableReportsPanel } from "./TimetableReportsPanel";
import { TimetableRoomsPanel } from "./TimetableRoomsPanel";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

function parseMinutes(hhmm: string): number {
  const [h, m] = hhmm.split(":").map(Number);
  return (Number.isFinite(h) ? h : 7) * 60 + (Number.isFinite(m) ? m : 30);
}

function formatMinutes(total: number): string {
  const clamped = ((total % 1440) + 1440) % 1440;
  const h = String(Math.floor(clamped / 60)).padStart(2, "0");
  const m = String(clamped % 60).padStart(2, "0");
  return `${h}:${m}`;
}

function generateEightPeriodsSchedule(opts: {
  startTime: string;
  periodMinutes: number;
  assemblyMinutes: number;
  tiffinMinutes: number;
  lunchMinutes: number;
}): PeriodSlotDef[] {
  const dur = Math.max(15, Math.min(120, opts.periodMinutes || 40));
  let cursor = parseMinutes(opts.startTime || "07:30");
  const slots: PeriodSlotDef[] = [];

  if (opts.assemblyMinutes > 0) {
    const end = cursor + opts.assemblyMinutes;
    slots.push({ index: 0, start: formatMinutes(cursor), end: formatMinutes(end), kind: "assembly" });
    cursor = end;
  }

  for (let p = 1; p <= 8; p++) {
    const end = cursor + dur;
    slots.push({ index: p, start: formatMinutes(cursor), end: formatMinutes(end), kind: "class" });
    cursor = end;
    if (p === 2 && opts.tiffinMinutes > 0) {
      const bEnd = cursor + opts.tiffinMinutes;
      slots.push({ index: 91, start: formatMinutes(cursor), end: formatMinutes(bEnd), kind: "break" });
      cursor = bEnd;
    }
    if (p === 4 && opts.lunchMinutes > 0) {
      const lEnd = cursor + opts.lunchMinutes;
      slots.push({ index: 92, start: formatMinutes(cursor), end: formatMinutes(lEnd), kind: "break" });
      cursor = lEnd;
    }
  }
  return slots;
}

// Official Indian Government (KVS / CBSE) 8-Period Single-Shift School Standard
const DEFAULT_PERIODS: PeriodSlotDef[] = generateEightPeriodsSchedule({
  startTime: "07:30",
  periodMinutes: 40,
  assemblyMinutes: 20,
  tiffinMinutes: 10,
  lunchMinutes: 20,
});

export const TimetableView: React.FC = () => {
  const { activeSession } = useAppStore();
  const canManageTimetable = hasPermission(activeSession, "manage_timetable");
  const [timetables, setTimetables] = useState<JsonDocument<TimetablePayload>[]>([]);
  const [activeId, setActiveId] = useState<string>("");
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [viewMode, setViewMode] = useState<"master" | "teacher" | "class" | "room">(
    canManageTimetable ? "master" : "teacher"
  );
  const [selectedDay, setSelectedDay] = useState<string>(() => {
    const names = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const today = names[new Date().getDay()];
    return ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"].includes(today) ? today : "Mon";
  });
  const [forceWeekGrid, setForceWeekGrid] = useState(false);
  const [studioTab, setStudioTab] = useState<
    "grid" | "generate" | "conflicts" | "rooms" | "proxy" | "reports"
  >("grid");
  const [scheduleStatus, setScheduleStatus] = useState<"draft" | "published">(
    canManageTimetable ? "draft" : "published"
  );
  const [filterValue, setFilterValue] = useState<string>(
    canManageTimetable ? "All" : activeSession?.display_name || "All"
  );

  useEffect(() => {
    if (!canManageTimetable) {
      setScheduleStatus("published");
      setStudioTab("grid");
    }
  }, [canManageTimetable]);
  const [icsPreview, setIcsPreview] = useState<string | null>(null);
  const [savedTeachers, setSavedTeachers] = useState<JsonDocument<TeacherPayload>[]>([]);
  const [savedClasses, setSavedClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [savedRooms, setSavedRooms] = useState<JsonDocument<RoomPayload>[]>([]);
  const [conflicts, setConflicts] = useState<TimetableConflict[]>([]);
  const [autoGenNotice, setAutoGenNotice] = useState<string | null>(null);
  const [dragSource, setDragSource] = useState<{ day: string; periodIndex: number } | null>(null);
  const [dragOverTarget, setDragOverTarget] = useState<{ day: string; periodIndex: number } | null>(null);
  const [dragGhost, setDragGhost] = useState<{ entry: TimetableEntry; x: number; y: number } | null>(null);
  const pendingDragRef = useRef<{
    day: string;
    periodIndex: number;
    startX: number;
    startY: number;
    entry: TimetableEntry;
    active: boolean;
  } | null>(null);
  const suppressNextClickRef = useRef(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [ttMenuOpen, setTtMenuOpen] = useState(false);
  const [schedCfg, setSchedCfg] = useState({
    startTime: "07:30",
    periodMinutes: 40,
    assemblyMinutes: 20,
    tiffinMinutes: 10,
    lunchMinutes: 20,
  });

  const [editingCell, setEditingCell] = useState<{ day: string; periodIndex: number } | null>(null);
  const [draftSlot, setDraftSlot] = useState({
    subject_code: "MATH",
    class_id: "",
    teacher_id: "Meera N.",
    room_id: "R204",
  });

  const hydrate = useCallback(async () => {
    const [list, tchs, clss, rms] = await Promise.all([
      tauriApi.listTimetables(),
      tauriApi.listTeachers(),
      tauriApi.listClasses(),
      tauriApi.listTimetableRooms(),
    ]);
    setSavedTeachers(tchs);
    setSavedClasses(clss);
    setSavedRooms(rms);
    if (list.length === 0) {
      const created = await tauriApi.saveTimetable({
        name: "Term 1 Master Timetable 2026-27",
        scope_type: "master",
        academic_term: "2026-27-T1",
        is_active: 1,
        working_days: DAYS,
        periods: DEFAULT_PERIODS,
        entries: [],
        constraints_summary: { hard_violations: 0, soft_score: 100 },
      });
      setTimetables([created]);
      setActiveId(created.id);
    } else {
      // Auto-upgrade legacy 4-period timetables to Govt 8-Period Standard while preserving entries
      const upgraded = await Promise.all(
        list.map(async (tt) => {
          const classCount = tt.payload.periods.filter((p) => p.kind === "class").length;
          if (classCount < 8) {
            return tauriApi.saveTimetable(
              { ...tt.payload, periods: DEFAULT_PERIODS },
              tt.id
            );
          }
          return tt;
        })
      );
      setTimetables(upgraded);
      setActiveId((prev) => (upgraded.some((t) => t.id === prev) ? prev : upgraded[0].id));
    }
  }, []);

  useEffect(() => {
    hydrate();
  }, [hydrate]);

  const activeDoc = timetables.find((t) => t.id === activeId);

  useEffect(() => {
    if (!activeDoc || activeDoc.payload.periods.length === 0) return;
    const ps = activeDoc.payload.periods;
    const first = ps[0];
    const p1 = ps.find((p) => p.kind === "class" && p.index === 1);
    const asm = ps.find((p) => p.kind === "assembly");
    const tiffin = ps.find((p) => p.kind === "break" && p.index === 91);
    const lunch = ps.find((p) => p.kind === "break" && p.index === 92);
    setSchedCfg({
      startTime: first.start || "07:30",
      periodMinutes: p1 ? Math.max(15, parseMinutes(p1.end) - parseMinutes(p1.start)) : 40,
      assemblyMinutes: asm ? Math.max(0, parseMinutes(asm.end) - parseMinutes(asm.start)) : 0,
      tiffinMinutes: tiffin ? Math.max(0, parseMinutes(tiffin.end) - parseMinutes(tiffin.start)) : 0,
      lunchMinutes: lunch ? Math.max(0, parseMinutes(lunch.end) - parseMinutes(lunch.start)) : 0,
    });
  }, [activeDoc?.id]);

  const applyScheduleConfig = async (nextCfg: typeof schedCfg) => {
    setSchedCfg(nextCfg);
    if (!activeDoc) return;
    setSaveStatus("saving");
    try {
      if (shouldUseRemoteOrTauri()) {
        const saved = await tauriApi.buildEightPeriodSchedule({
          timetableId: activeDoc.id,
          startTime: nextCfg.startTime,
          periodMinutes: nextCfg.periodMinutes,
          assemblyMinutes: nextCfg.assemblyMinutes,
          tiffinMinutes: nextCfg.tiffinMinutes,
          lunchMinutes: nextCfg.lunchMinutes,
        });
        setTimetables((prev) => prev.map((t) => (t.id === saved.id ? saved : t)));
        setSaveStatus("saved");
        setLastSavedAt(new Date());
      } else {
        const nextPeriods = generateEightPeriodsSchedule(nextCfg);
        await persistTimetable({ ...activeDoc.payload, periods: nextPeriods });
      }
    } catch {
      setSaveStatus("error");
    }
  };

  const persistTimetable = async (updatedPayload: TimetablePayload) => {
    if (!activeDoc) return;
    setSaveStatus("saving");
    try {
      const saved = await tauriApi.saveTimetable(updatedPayload, activeDoc.id);
      setTimetables((prev) => prev.map((t) => (t.id === saved.id ? saved : t)));
      setSaveStatus("saved");
      setLastSavedAt(new Date());
    } catch {
      setSaveStatus("error");
    }
  };

  const handleCreateNew = async () => {
    const created = await tauriApi.saveTimetable({
      name: `Timetable ${timetables.length + 1}`,
      scope_type: "master",
      academic_term: "2026-27",
      is_active: 1,
      working_days: DAYS,
      periods: DEFAULT_PERIODS,
      entries: [],
      constraints_summary: { hard_violations: 0, soft_score: 100 },
    });
    setTimetables((prev) => [created, ...prev]);
    setActiveId(created.id);
  };

  const handleDeleteTimetable = async () => {
    if (!activeDoc) return;
    await tauriApi.deleteRecord("timetables", activeDoc.id);
    const remaining = timetables.filter((t) => t.id !== activeDoc.id);
    setTimetables(remaining);
    setActiveId(remaining[0]?.id ?? "");
    setDeleteConfirmOpen(false);
  };

  const saveSlot = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeDoc || !editingCell || !draftSlot.subject_code.trim()) return;
    const filtered = activeDoc.payload.entries.filter(
      (en) => !(en.day === editingCell.day && en.period_index === editingCell.periodIndex)
    );
    const newEntry: TimetableEntry = {
      id: `entry_${Date.now()}`,
      day: editingCell.day,
      period_index: editingCell.periodIndex,
      class_id: draftSlot.class_id,
      subject_code: draftSlot.subject_code,
      teacher_id: draftSlot.teacher_id,
      room_id: draftSlot.room_id,
      is_double_period: false,
    };
    await persistTimetable({ ...activeDoc.payload, entries: [...filtered, newEntry] });
    setEditingCell(null);
  };

  const clearSlot = async () => {
    if (!activeDoc || !editingCell) return;
    const filtered = activeDoc.payload.entries.filter(
      (en) => !(en.day === editingCell.day && en.period_index === editingCell.periodIndex)
    );
    await persistTimetable({ ...activeDoc.payload, entries: filtered });
    setEditingCell(null);
  };

  const handleDropOnCell = useCallback(
    async (
      source: { day: string; periodIndex: number },
      targetDay: string,
      targetPeriodIndex: number
    ) => {
      if (!activeDoc) return;
      if (source.day === targetDay && source.periodIndex === targetPeriodIndex) return;

      const sourceEntry = activeDoc.payload.entries.find(
        (e) => e.day === source.day && e.period_index === source.periodIndex
      );
      if (!sourceEntry) return;

      const targetEntry = activeDoc.payload.entries.find(
        (e) => e.day === targetDay && e.period_index === targetPeriodIndex
      );

      if (shouldUseRemoteOrTauri()) {
        setSaveStatus("saving");
        const saved = await tauriApi.swapTimetableSlots({
          timetableId: activeDoc.id,
          sourceDay: source.day,
          sourcePeriod: source.periodIndex,
          targetDay,
          targetPeriod: targetPeriodIndex,
        });
        setTimetables((prev) => prev.map((t) => (t.id === saved.id ? saved : t)));
        setSaveStatus("saved");
        setLastSavedAt(new Date());
        return;
      }

      const nextEntries = activeDoc.payload.entries.map((e) => {
        if (e.id === sourceEntry.id) {
          return { ...e, day: targetDay, period_index: targetPeriodIndex };
        }
        if (targetEntry && e.id === targetEntry.id) {
          return { ...e, day: source.day, period_index: source.periodIndex };
        }
        return e;
      });

      await persistTimetable({ ...activeDoc.payload, entries: nextEntries });
    },
    [activeDoc]
  );

  useEffect(() => {
    const onPointerMove = (e: PointerEvent) => {
      const pending = pendingDragRef.current;
      if (!pending) return;
      if (!pending.active) {
        const dist = Math.hypot(e.clientX - pending.startX, e.clientY - pending.startY);
        if (dist < 6) return;
        pending.active = true;
        suppressNextClickRef.current = true;
        setDragSource({ day: pending.day, periodIndex: pending.periodIndex });
      }
      setDragGhost({ entry: pending.entry, x: e.clientX, y: e.clientY });
      const el = document.elementFromPoint(e.clientX, e.clientY);
      const cell = el?.closest("[data-tt-day]") as HTMLElement | null;
      if (cell?.dataset.ttDay && cell?.dataset.ttPeriod) {
        setDragOverTarget({
          day: cell.dataset.ttDay,
          periodIndex: Number(cell.dataset.ttPeriod),
        });
      } else {
        setDragOverTarget(null);
      }
    };

    const onPointerUp = (e: PointerEvent) => {
      const pending = pendingDragRef.current;
      if (!pending) return;
      pendingDragRef.current = null;
      if (pending.active) {
        const el = document.elementFromPoint(e.clientX, e.clientY);
        const cell = el?.closest("[data-tt-day]") as HTMLElement | null;
        if (cell?.dataset.ttDay && cell?.dataset.ttPeriod) {
          handleDropOnCell(
            { day: pending.day, periodIndex: pending.periodIndex },
            cell.dataset.ttDay,
            Number(cell.dataset.ttPeriod)
          );
        }
        setTimeout(() => {
          suppressNextClickRef.current = false;
        }, 50);
      }
      setDragSource(null);
      setDragOverTarget(null);
      setDragGhost(null);
    };

    window.addEventListener("pointermove", onPointerMove);
    window.addEventListener("pointerup", onPointerUp);
    return () => {
      window.removeEventListener("pointermove", onPointerMove);
      window.removeEventListener("pointerup", onPointerUp);
    };
  }, [handleDropOnCell]);

  const handleExportIcs = async () => {
    if (!activeDoc) return;
    try {
      const now = new Date();
      const termStart = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, "0")}${String(
        now.getDate()
      ).padStart(2, "0")}`;
      const ics = await tauriApi.exportTimetableIcs(
        activeDoc.id,
        termStart,
        viewMode === "teacher" && filterValue !== "All" ? filterValue : undefined,
        viewMode === "class" && filterValue !== "All" ? filterValue : undefined,
        scheduleStatus
      );
      setIcsPreview(ics);
      const { saveTextExport } = await import("@/utils/fileExport");
      const safeName = (activeDoc.payload.name || "mcraft-timetable").replace(/[^a-z0-9_-]/gi, "_");
      const saved = await saveTextExport(
        ics,
        `${safeName}.ics`,
        "iCalendar",
        "ics",
        "text/calendar;charset=utf-8"
      );
      if (saved) setAutoGenNotice(`Saved .ics calendar to ${saved}`);
    } catch (err) {
      setAutoGenNotice(`ICS export failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  useEffect(() => {
    if (!activeDoc) {
      setConflicts([]);
      return;
    }
    tauriApi
      .detectTimetableConflicts(activeDoc.id, scheduleStatus)
      .then(setConflicts)
      .catch(() => setConflicts([]));
  }, [activeDoc, scheduleStatus]);

  const handlePublish = async () => {
    if (!activeDoc) return;
    try {
      const updated = await tauriApi.publishTimetable(activeDoc.id);
      setTimetables((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      setScheduleStatus("published");
      setAutoGenNotice("Timetable validated (0 hard conflicts) and published!");
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setAutoGenNotice(msg);
      setStudioTab("conflicts");
    }
  };

  const handleClonePublishedToDraft = async () => {
    if (!activeDoc) return;
    try {
      const updated = await tauriApi.clonePublishedToDraft(activeDoc.id);
      setTimetables((prev) => prev.map((t) => (t.id === updated.id ? updated : t)));
      setScheduleStatus("draft");
      setAutoGenNotice("Cloned Published schedule into Draft for editing.");
    } catch (err) {
      setAutoGenNotice(String(err));
    }
  };

  const teacherNameById = useMemo(() => {
    const map = new Map<string, string>();
    for (const t of savedTeachers) {
      map.set(t.id, t.payload.full_name);
      map.set(t.id.toLowerCase(), t.payload.full_name);
      map.set(t.payload.full_name.toLowerCase(), t.payload.full_name);
    }
    return map;
  }, [savedTeachers]);

  const resolveTeacherName = useCallback(
    (idOrName: string): string =>
      teacherNameById.get(idOrName) ?? teacherNameById.get(idOrName.toLowerCase()) ?? idOrName,
    [teacherNameById]
  );

  const entries =
    scheduleStatus === "published"
      ? activeDoc?.payload.published_entries ?? []
      : activeDoc?.payload.entries ?? [];
  const teachers = useMemo(() => {
    const seen = new Set<string>();
    const list: string[] = [];
    for (const e of entries) {
      const label = resolveTeacherName(e.teacher_id).toLowerCase();
      if (!seen.has(label)) {
        seen.add(label);
        list.push(e.teacher_id);
      }
    }
    return list;
  }, [entries, resolveTeacherName]);
  const classesList = Array.from(new Set(entries.map((e) => e.class_id)));
  const roomsList = Array.from(
    new Set([...savedRooms.map((r) => r.payload.room_code), ...entries.map((e) => e.room_id)])
  ).filter(Boolean);
  const hardConflictCount = conflicts.filter((c) => c.severity === "hard").length;
  const conflictSlotSet = new Set(
    conflicts
      .filter((c) => c.severity === "hard")
      .map((c) => `${c.day}::${c.period_index}`)
  );
  const classPeriodCount =
    (activeDoc?.payload.periods ?? []).filter((p) => p.kind === "class").length || 8;
  const totalWeeklySlots =
    ((activeDoc?.payload.working_days ?? DAYS).length || 6) * classPeriodCount;

  return (
    <div className="space-y-4">
      {/* Compact Header Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm">
        {/* Row 1: Schedule Picker + New + Delete + Inline Title + Save Status */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 flex-1 items-center gap-1.5">
            <div className="relative shrink-0">
              <button
                type="button"
                aria-label="Select Timetable"
                aria-haspopup="listbox"
                aria-expanded={ttMenuOpen}
                onClick={() => setTtMenuOpen((o) => !o)}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span>Timetables ({timetables.length})</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    ttMenuOpen ? "rotate-180" : ""
                  }`}
                />
              </button>
              {ttMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setTtMenuOpen(false)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-64 w-64 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    {timetables.map((t) => {
                      const isSelected = t.id === activeId;
                      return (
                        <button
                          key={t.id}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={() => {
                            setActiveId(t.id);
                            setTtMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">{t.payload.name}</span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })}
                  </div>
                </>
              )}
            </div>

            {activeDoc && canManageTimetable && (
              <input
                value={activeDoc.payload.name}
                onChange={(e) => {
                  const name = e.target.value;
                  setTimetables((prev) =>
                    prev.map((t) =>
                      t.id === activeDoc.id ? { ...t, payload: { ...t.payload, name } } : t
                    )
                  );
                }}
                onBlur={() => persistTimetable(activeDoc.payload)}
                className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-transparent bg-transparent px-2 text-sm font-semibold text-[var(--text-primary)] hover:border-[var(--border-subtle)] focus:border-[var(--border-focus)] focus:bg-[var(--bg-canvas)] focus:outline-none"
                placeholder="Timetable name…"
              />
            )}
            {activeDoc && !canManageTimetable && (
              <span className="truncate px-2 text-sm font-semibold text-[var(--text-primary)]">
                {activeDoc.payload.name}{" "}
                <span className="ml-1.5 rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                  Published • Read-Only
                </span>
              </span>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {canManageTimetable && (
              <>
                <div className="hidden lg:flex">
                  <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
                </div>
                <button
                  type="button"
                  onClick={handleCreateNew}
                  title="New Timetable"
                  className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Plus className="h-3.5 w-3.5" />
                  <span className="hidden sm:inline">New</span>
                </button>
                {activeDoc && (
                  <button
                    type="button"
                    onClick={() => setDeleteConfirmOpen(true)}
                    className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                    title="Delete Timetable"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                )}
              </>
            )}
          </div>
        </div>

        {/* Row 2: Status, Publish, View Mode, Print & ICS */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-2 text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            {canManageTimetable && (
              <>
                <div className="flex h-8 items-center rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 font-medium">
                  {(["draft", "published"] as const).map((st) => (
                    <button
                      key={st}
                      type="button"
                      onClick={() => setScheduleStatus(st)}
                      className={`rounded-[var(--radius-sm)] px-2.5 py-1 capitalize ${
                        scheduleStatus === st
                          ? st === "published"
                            ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                            : "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                          : "text-[var(--text-secondary)]"
                      }`}
                    >
                      {st}
                    </button>
                  ))}
                </div>

                {scheduleStatus === "draft" ? (
                  <button
                    type="button"
                    onClick={handlePublish}
                    className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] bg-emerald-600 px-2.5 font-medium text-white hover:bg-emerald-700"
                    title="Validate zero hard conflicts and publish live"
                  >
                    <CheckCircle2 className="h-3.5 w-3.5" /> Publish
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={handleClonePublishedToDraft}
                    className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                  >
                    Clone to Draft
                  </button>
                )}
              </>
            )}

            <div className="flex h-8 items-center rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-0.5 font-medium">
              {(["master", "teacher", "class", "room"] as const).map((m) => (
                <button
                  key={m}
                  onClick={() => {
                    setViewMode(m);
                    setFilterValue("All");
                  }}
                  className={`rounded-[var(--radius-sm)] px-2 py-1 capitalize ${
                    viewMode === m
                      ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                      : "text-[var(--text-secondary)]"
                  }`}
                >
                  {m}
                </button>
              ))}
            </div>

            {viewMode !== "master" && (
              <select
                value={filterValue}
                onChange={(e) => setFilterValue(e.target.value)}
                className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs"
              >
                <option value="All">All</option>
                {(viewMode === "teacher"
                  ? teachers
                  : viewMode === "room"
                  ? roomsList
                  : classesList
                ).map((opt) => (
                  <option key={opt} value={opt}>
                    {viewMode === "teacher" ? resolveTeacherName(opt) : opt}
                  </option>
                ))}
              </select>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <button
              type="button"
              onClick={() => window.print()}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
              title="Print Parent / Student Timetable Card"
            >
              <Printer className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Print</span>
            </button>

            <button
              onClick={handleExportIcs}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
            >
              <Download className="h-3.5 w-3.5" /> .ics
            </button>
          </div>
        </div>
      </div>

      {/* Single-Row Scrollable Studio Sub-Tab Navigation */}
      {canManageTimetable && (
        <div className="flex items-center gap-1 overflow-x-auto rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1 text-xs font-medium">
          {(
            [
              ["grid", "Grid", "Schedule Grid"],
              ["generate", "Generate", "Generate Wizard"],
              ["conflicts", `Conflicts${hardConflictCount > 0 ? ` (${hardConflictCount})` : ""}`, `Conflicts${hardConflictCount > 0 ? ` (${hardConflictCount})` : ""}`],
              ["rooms", "Rooms", "Rooms & Labs"],
              ["proxy", "Proxy", "Proxy / Substitutions"],
              ["reports", "Reports", "Reports & Exports"],
            ] as const
          ).map(([id, short, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setStudioTab(id)}
              className={`inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-sm)] px-3 py-1.5 transition ${
                studioTab === id
                  ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              {id === "conflicts" && hardConflictCount > 0 && (
                <AlertTriangle className="h-3.5 w-3.5" />
              )}
              <span className="hidden lg:inline">{label}</span>
              <span className="lg:hidden">{short}</span>
            </button>
          ))}
        </div>
      )}

      {studioTab === "generate" && activeDoc && (
        <TimetableGeneratorPanel
          activeDoc={activeDoc}
          classes={savedClasses}
          onGenerated={(doc, notice) => {
            setTimetables((prev) => prev.map((t) => (t.id === doc.id ? doc : t)));
            setScheduleStatus("draft");
            setAutoGenNotice(notice);
          }}
        />
      )}

      {studioTab === "conflicts" && activeDoc && (
        <TimetableConflictsPanel
          timetableId={activeDoc.id}
          scheduleStatus={scheduleStatus}
          conflicts={conflicts}
          onJumpToSlot={(day, pIdx) => {
            setStudioTab("grid");
            setEditingCell({ day, periodIndex: pIdx });
            const existing = entries.find((e) => e.day === day && e.period_index === pIdx);
            if (existing) {
              setDraftSlot({
                subject_code: existing.subject_code,
                class_id: existing.class_id,
                teacher_id: resolveTeacherName(existing.teacher_id),
                room_id: existing.room_id,
              });
            }
          }}
          onUpdated={(doc, notice) => {
            setTimetables((prev) => prev.map((t) => (t.id === doc.id ? doc : t)));
            setAutoGenNotice(notice);
          }}
        />
      )}

      {studioTab === "rooms" && (
        <TimetableRoomsPanel
          rooms={savedRooms}
          entries={entries}
          totalWeeklySlots={totalWeeklySlots}
          onRefresh={async () => {
            setSavedRooms(await tauriApi.listTimetableRooms());
          }}
        />
      )}

      {studioTab === "proxy" && activeDoc && (
        <TimetableProxyPanel
          activeDoc={activeDoc}
          teachers={savedTeachers}
          onUpdated={(doc, notice) => {
            setTimetables((prev) => prev.map((t) => (t.id === doc.id ? doc : t)));
            setAutoGenNotice(notice);
          }}
        />
      )}

      {studioTab === "reports" && activeDoc && (
        <TimetableReportsPanel
          timetableId={activeDoc.id}
          scheduleStatus={scheduleStatus}
          selectedClassId={viewMode === "class" && filterValue !== "All" ? filterValue : undefined}
          onNotice={setAutoGenNotice}
        />
      )}

      {studioTab === "grid" && (
        <>

      {/* Initial Time & Class Duration -> Auto-Generates 8 Periods */}
      {canManageTimetable && <SurfaceCard className="p-3.5">
        <div className="grid grid-cols-2 items-end gap-3 sm:grid-cols-3 lg:grid-cols-6">
          <div className="space-y-1">
            <label className="block truncate text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Start Time
            </label>
            <input
              type="time"
              value={schedCfg.startTime}
              onChange={(e) => applyScheduleConfig({ ...schedCfg, startTime: e.target.value })}
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs font-medium tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <label className="block truncate text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Period (mins)
            </label>
            <input
              type="number"
              min={15}
              max={120}
              value={schedCfg.periodMinutes}
              onChange={(e) =>
                applyScheduleConfig({
                  ...schedCfg,
                  periodMinutes: Math.max(15, Number(e.target.value) || 40),
                })
              }
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs font-medium tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <label className="block truncate text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Assembly (mins)
            </label>
            <input
              type="number"
              min={0}
              max={60}
              value={schedCfg.assemblyMinutes}
              onChange={(e) =>
                applyScheduleConfig({
                  ...schedCfg,
                  assemblyMinutes: Math.max(0, Number(e.target.value) || 0),
                })
              }
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs font-medium tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <label className="block truncate text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Tiffin / P2
            </label>
            <input
              type="number"
              min={0}
              max={30}
              value={schedCfg.tiffinMinutes}
              onChange={(e) =>
                applyScheduleConfig({
                  ...schedCfg,
                  tiffinMinutes: Math.max(0, Number(e.target.value) || 0),
                })
              }
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs font-medium tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <label className="block truncate text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Lunch / P4
            </label>
            <input
              type="number"
              min={0}
              max={60}
              value={schedCfg.lunchMinutes}
              onChange={(e) =>
                applyScheduleConfig({
                  ...schedCfg,
                  lunchMinutes: Math.max(0, Number(e.target.value) || 0),
                })
              }
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 text-xs font-medium tabular-nums"
            />
          </div>
          <button
            type="button"
            title="Reset KVS/CBSE Default (07:30, 40m, 20m, 10m, 20m)"
            onClick={() =>
              applyScheduleConfig({
                startTime: "07:30",
                periodMinutes: 40,
                assemblyMinutes: 20,
                tiffinMinutes: 10,
                lunchMinutes: 20,
              })
            }
            className="inline-flex h-8 w-full items-center justify-center whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Reset Default
          </button>
        </div>
      </SurfaceCard>}

      {autoGenNotice && (
        <div className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-2.5 text-xs font-medium text-[var(--text-primary)]">
          {autoGenNotice}
        </div>
      )}

      {/* Phone Day-Agenda View (< md) with toggle to full matrix */}
      <div className="space-y-3 md:hidden">
        <div className="flex items-center justify-between gap-2">
          <div className="no-scrollbar flex flex-1 gap-1.5 overflow-x-auto pb-0.5">
            {DAYS.map((d) => {
              const active = selectedDay === d;
              return (
                <button
                  key={d}
                  type="button"
                  onClick={() => setSelectedDay(d)}
                  className={`min-h-[38px] shrink-0 rounded-full border px-3 text-xs font-semibold transition ${
                    active
                      ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                      : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                  }`}
                >
                  {d.slice(0, 3)}
                </button>
              );
            })}
          </div>
          <button
            type="button"
            onClick={() => setForceWeekGrid((v) => !v)}
            className="shrink-0 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-2 text-[11px] font-medium"
          >
            {forceWeekGrid ? "Day View" : "Week Grid"}
          </button>
        </div>

        {!forceWeekGrid && (
          <div className="space-y-2">
            {(activeDoc?.payload.periods ?? DEFAULT_PERIODS).map((p) => {
              if (p.kind !== "class") {
                return (
                  <div
                    key={`mob_${p.kind}_${p.index}`}
                    className="rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2 text-center text-[11px] font-medium text-[var(--text-muted)]"
                  >
                    {p.start}–{p.end} ·{" "}
                    {p.kind === "assembly"
                      ? "Morning Assembly"
                      : p.index === 91
                      ? "Short Tiffin Break"
                      : "Recess / Lunch"}
                  </div>
                );
              }
              const slot = entries.find((e) => e.day === selectedDay && e.period_index === p.index);
              const visible =
                slot &&
                (viewMode === "master" ||
                  filterValue === "All" ||
                  (viewMode === "teacher" &&
                    resolveTeacherName(slot.teacher_id).toLowerCase() ===
                      resolveTeacherName(filterValue).toLowerCase()) ||
                  (viewMode === "class" && slot.class_id === filterValue) ||
                  (viewMode === "room" && slot.room_id === filterValue));
              return (
                <button
                  key={`mob_p_${p.index}`}
                  type="button"
                  disabled={!canManageTimetable}
                  onClick={() => {
                    if (!canManageTimetable) return;
                    setEditingCell({ day: selectedDay, periodIndex: p.index });
                    setDraftSlot({
                      subject_code: slot?.subject_code ?? "MATH",
                      teacher_id: slot?.teacher_id ? resolveTeacherName(slot.teacher_id) : "",
                      class_id: slot?.class_id ?? "",
                      room_id: slot?.room_id ?? "",
                    });
                  }}
                  className="flex min-h-[60px] w-full items-center gap-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-3 text-left transition active:bg-[var(--bg-hover)] disabled:opacity-95"
                >
                  <div className="w-16 shrink-0 border-r border-[var(--border-subtle)] pr-2">
                    <div className="font-mono text-xs font-bold text-[var(--accent-primary)]">
                      P{p.index}
                    </div>
                    <div className="font-mono text-[10px] text-[var(--text-muted)]">
                      {p.start}
                    </div>
                  </div>
                  {slot && visible ? (
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-semibold">{slot.subject_code}</div>
                      <div className="truncate text-[11px] text-[var(--text-secondary)]">
                        {slot.class_id} · {resolveTeacherName(slot.teacher_id)}
                        {slot.room_id ? ` · ${slot.room_id}` : ""}
                      </div>
                    </div>
                  ) : (
                    <div className="text-xs text-[var(--text-muted)]">Free Period</div>
                  )}
                </button>
              );
            })}
          </div>
        )}
      </div>

      <SurfaceCard className={`overflow-x-auto p-4 ${forceWeekGrid ? "block" : "hidden md:block"}`}>
        <table className="w-full border-collapse text-sm">
          <thead>
            <tr className="border-b border-[var(--border-subtle)] text-xs text-[var(--text-muted)]">
              <th className="sticky-col p-2.5 text-start">Period</th>
              {DAYS.map((d) => (
                <th key={d} className="p-2.5 text-start">
                  {d}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {(activeDoc?.payload.periods ?? DEFAULT_PERIODS).map((p) => {
              if (p.kind !== "class") {
                const label =
                  p.kind === "assembly"
                    ? "Morning Assembly (Prayer, Pledge, News & National Anthem)"
                    : p.index === 91
                    ? "Short Tiffin Break"
                    : "Recess / Lunch Break";
                return (
                  <tr
                    key={`${p.kind}_${p.index}`}
                    className="border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)] text-xs text-[var(--text-secondary)]"
                  >
                    <td className="p-2 font-mono text-[11px] text-[var(--text-muted)]">
                      {p.start}–{p.end}
                    </td>
                    <td colSpan={DAYS.length} className="p-2 text-center font-medium">
                      {label}
                    </td>
                  </tr>
                );
              }
              return (
              <tr key={p.index} className="border-b border-[var(--border-subtle)] last:border-0">
                <td className="sticky-col p-2.5 font-mono text-xs text-[var(--text-muted)]">
                  P{p.index} ({p.start}–{p.end})
                </td>
                {DAYS.map((d) => {
                  const slot = entries.find((e) => e.day === d && e.period_index === p.index);
                  const visible =
                    slot &&
                    (viewMode === "master" ||
                      filterValue === "All" ||
                      (viewMode === "teacher" &&
                        resolveTeacherName(slot.teacher_id).toLowerCase() ===
                          resolveTeacherName(filterValue).toLowerCase()) ||
                      (viewMode === "class" && slot.class_id === filterValue) ||
                      (viewMode === "room" && slot.room_id === filterValue));

                  const hasClash = conflictSlotSet.has(`${d}::${p.index}`);

                  const isDropTarget =
                    dragOverTarget?.day === d && dragOverTarget?.periodIndex === p.index;
                  const isBeingDragged =
                    dragSource?.day === d && dragSource?.periodIndex === p.index;

                  return (
                    <td
                      key={d}
                      data-tt-day={d}
                      data-tt-period={p.index}
                      className={`p-1.5 transition ${
                        isDropTarget
                          ? "rounded-[var(--radius-md)] ring-2 ring-[var(--accent-primary)] bg-[var(--bg-active)]/40"
                          : ""
                      }`}
                    >
                      {visible ? (
                        <div
                          role="button"
                          tabIndex={0}
                          onPointerDown={(e) => {
                            // Touch devices use tap-to-edit so scrolling never triggers accidental drag
                            if (!canManageTimetable || e.button !== 0 || e.pointerType === "touch") return;
                            pendingDragRef.current = {
                              day: d,
                              periodIndex: p.index,
                              startX: e.clientX,
                              startY: e.clientY,
                              entry: slot,
                              active: false,
                            };
                          }}
                          onClick={() => {
                            if (!canManageTimetable || suppressNextClickRef.current) return;
                            setEditingCell({ day: d, periodIndex: p.index });
                            setDraftSlot({
                              subject_code: slot.subject_code,
                              class_id: slot.class_id,
                              teacher_id: resolveTeacherName(slot.teacher_id),
                              room_id: slot.room_id,
                            });
                          }}
                          className={`w-full select-none rounded-[var(--radius-md)] border-s-4 p-2 text-start transition ${
                            canManageTimetable ? "cursor-grab hover:opacity-90 active:cursor-grabbing" : "cursor-default"
                          } ${
                            hasClash
                              ? "border-rose-600 bg-rose-500/15 ring-1 ring-rose-500"
                              : "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                          } ${isBeingDragged ? "opacity-40" : ""}`}
                          title={
                            hasClash
                              ? "Hard conflict detected! Check Conflicts tab"
                              : "Drag to move or swap period • Click to edit"
                          }
                        >
                          <div className="flex items-center justify-between gap-1 text-xs font-semibold text-[var(--accent-primary)]">
                            <span>
                              {slot.subject_code} • {slot.class_id}
                            </span>
                            <GripVertical className="h-3.5 w-3.5 shrink-0 opacity-60" />
                          </div>
                          <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                            {resolveTeacherName(slot.teacher_id)} • {slot.room_id}
                            {slot.proxy_teacher_id && (
                              <span
                                className="ml-1 rounded bg-amber-500/20 px-1 text-[9px] font-bold text-amber-700 dark:text-amber-300"
                                title={`Proxy: ${resolveTeacherName(slot.proxy_teacher_id)}`}
                              >
                                PROXY
                              </span>
                            )}
                          </div>
                        </div>
                      ) : (
                        <button
                          onClick={() => {
                            setEditingCell({ day: d, periodIndex: p.index });
                            setDraftSlot({
                              subject_code: "MATH",
                              class_id: "10-A",
                              teacher_id: "Meera N.",
                              room_id: "R204",
                            });
                          }}
                          className="h-12 w-full rounded-[var(--radius-md)] border border-dashed border-[var(--border-subtle)] text-[11px] text-transparent transition hover:border-[var(--accent-primary)] hover:text-[var(--text-muted)]"
                        >
                          + Assign
                        </button>
                      )}
                    </td>
                  );
                })}
              </tr>
              );
            })}
          </tbody>
        </table>
      </SurfaceCard>

      {icsPreview && (
        <SurfaceCard className="p-4">
          <div className="mb-2 flex items-center gap-2 text-xs font-semibold text-[var(--status-success)]">
            <Calendar className="h-4 w-4" /> Generated RFC 5545 .ics Calendar Export
          </div>
          <pre className="max-h-40 overflow-auto rounded bg-[var(--bg-canvas)] p-3 font-mono text-xs text-[var(--text-secondary)]">
            {icsPreview}
          </pre>
        </SurfaceCard>
      )}
        </>
      )}

      {editingCell && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-sm">
          <SurfaceCard elevated className="w-full max-w-md p-6">
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold">
                Edit Slot ({editingCell.day} • P{editingCell.periodIndex})
              </h3>
              <button onClick={() => setEditingCell(null)}>
                <X className="h-4 w-4 text-[var(--text-muted)]" />
              </button>
            </div>
            <form onSubmit={saveSlot} className="mt-4 space-y-3 text-xs">
              <div>
                <label className="mb-1 block font-medium">Subject Code</label>
                <input
                  value={draftSlot.subject_code}
                  onChange={(e) => setDraftSlot({ ...draftSlot, subject_code: e.target.value })}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="mb-1 block font-medium">Class</label>
                  <input
                    value={draftSlot.class_id}
                    onChange={(e) => setDraftSlot({ ...draftSlot, class_id: e.target.value })}
                    className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                  />
                </div>
                <div>
                  <label className="mb-1 block font-medium">Room</label>
                  <input
                    list="timetable-room-options"
                    value={draftSlot.room_id}
                    onChange={(e) => setDraftSlot({ ...draftSlot, room_id: e.target.value })}
                    className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                  />
                  <datalist id="timetable-room-options">
                    {savedRooms.map((r) => {
                      const busy = entries.some(
                        (e) =>
                          e.day === editingCell.day &&
                          e.period_index === editingCell.periodIndex &&
                          e.room_id === r.payload.room_code
                      );
                      return (
                        <option key={r.id} value={r.payload.room_code}>
                          {r.payload.name} ({r.payload.room_type}){busy ? " — Busy" : ""}
                        </option>
                      );
                    })}
                  </datalist>
                </div>
              </div>
              <div>
                <label className="mb-1 block font-medium">Teacher</label>
                <input
                  list="timetable-teacher-options"
                  value={draftSlot.teacher_id}
                  onChange={(e) => setDraftSlot({ ...draftSlot, teacher_id: e.target.value })}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                />
                <datalist id="timetable-teacher-options">
                  {savedTeachers
                    .filter((t) => t.payload.is_active)
                    .map((t) => (
                      <option key={t.id} value={t.payload.full_name}>
                        {t.payload.subjects.join(", ")}
                      </option>
                    ))}
                </datalist>
              </div>
              <div className="flex items-center justify-between pt-2">
                <button
                  type="button"
                  onClick={clearSlot}
                  className="inline-flex items-center gap-1 rounded border border-rose-500/30 px-3 py-1.5 text-xs font-medium text-[var(--status-danger)]"
                >
                  <Trash2 className="h-3.5 w-3.5" /> Clear Slot
                </button>
                <button
                  type="submit"
                  className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-white"
                >
                  Save to Vault
                </button>
              </div>
            </form>
          </SurfaceCard>
        </div>
      )}

      <ConfirmDeleteModal
        open={deleteConfirmOpen}
        title="Delete Timetable"
        description={`Delete "${activeDoc?.payload.name}" permanently from SQLite?`}
        onCancel={() => setDeleteConfirmOpen(false)}
        onConfirm={handleDeleteTimetable}
      />

      {dragGhost && (
        <div
          className="pointer-events-none fixed z-50 rounded-[var(--radius-md)] border-s-4 border-[var(--accent-primary)] bg-[var(--bg-surface)] px-3 py-2 shadow-xl"
          style={{ left: dragGhost.x + 12, top: dragGhost.y + 12 }}
        >
          <div className="text-xs font-semibold text-[var(--accent-primary)]">
            {dragGhost.entry.subject_code} • {dragGhost.entry.class_id}
          </div>
          <div className="text-[11px] text-[var(--text-secondary)]">
            {resolveTeacherName(dragGhost.entry.teacher_id)} • {dragGhost.entry.room_id}
          </div>
        </div>
      )}
    </div>
  );
};
