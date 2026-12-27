import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  BookOpen,
  CalendarDays,
  ChevronDown,
  Download,
  FileSpreadsheet,
  Loader2,
  Plus,
  RefreshCw,
  Search,
  Sun,
  Trash2,
  X,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { useAppStore } from "@/store/appStore";
import { hasPermission } from "@/lib/rbac";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type {
  AcademicCalendarConfig,
  AcademicCalendarEvent,
  NextHolidayInfo,
  WorkingDaysSummary,
} from "@/lib/types";
import { CalendarMonthGrid } from "./CalendarMonthGrid";
import {
  ACADEMIC_SESSIONS,
  eventCoversDate,
  INDIAN_CALENDAR_REGIONS,
  isOffSaturdayLocal,
} from "./indianRegions";

interface AcademicCalendarViewProps {
  classId?: string;
}

const DEFAULT_CONFIG: AcademicCalendarConfig = {
  academic_year: "2026-2027",
  term_start_date: "2026-06-01",
  term_end_date: "2027-04-30",
  region_code: "KA",
  include_central: true,
  include_restricted: true,
  saturday_policy: "second_fourth_off",
  target_instructional_days: 220,
  api_base_url: null,
  last_synced_at: null,
};

const SAT_POLICIES = [
  { id: "working", label: "All Sat Working" },
  { id: "second_fourth_off", label: "2nd & 4th Sat Off" },
  { id: "all_off", label: "All Sat Off" },
];

export const AcademicCalendarView: React.FC<AcademicCalendarViewProps> = ({ classId }) => {
  const { activeSession } = useAppStore();
  const canManageConfig = hasPermission(activeSession, "manage_calendar_config");
  const canManageEvents = hasPermission(activeSession, "manage_calendar_events");
  const [config, setConfig] = useState<AcademicCalendarConfig>(DEFAULT_CONFIG);
  const [events, setEvents] = useState<AcademicCalendarEvent[]>([]);
  const [summary, setSummary] = useState<WorkingDaysSummary | null>(null);
  const [nextHoliday, setNextHoliday] = useState<NextHolidayInfo | null>(null);
  const [viewMode, setViewMode] = useState<"month" | "agenda" | "term">("month");
  const [calYear, setCalYear] = useState(new Date().getFullYear());
  const [calMonth, setCalMonth] = useState(new Date().getMonth());
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState("");
  const [openMenu, setOpenMenu] = useState<null | "session" | "region" | "sat" | "export">(null);

  // Filters
  const [showExams, setShowExams] = useState(true);
  const [showAssignments, setShowAssignments] = useState(true);
  const [showGazetted, setShowGazetted] = useState(true);
  const [showRestricted, setShowRestricted] = useState(true);
  const [showSchoolEvents, setShowSchoolEvents] = useState(true);

  // Add School Event modal
  const [showEventModal, setShowEventModal] = useState(false);
  const [evtTitle, setEvtTitle] = useState("");
  const [evtDate, setEvtDate] = useState(() => new Date().toISOString().slice(0, 10));
  const [evtEndDate, setEvtEndDate] = useState("");
  const [evtKind, setEvtKind] = useState<"school_event" | "vacation" | "exam_prep">("school_event");
  const [evtDesc, setEvtDesc] = useState("");

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 5000);
  }, []);

  const loadAll = useCallback(
    async (cfgOverride?: AcademicCalendarConfig) => {
      try {
        const activeCfg = cfgOverride ?? (await tauriApi.getAcademicCalendarConfig());
        setConfig(activeCfg);
        setShowRestricted(activeCfg.include_restricted);
        const startYear = activeCfg.term_start_date.slice(0, 4);
        const endYear = activeCfg.term_end_date.slice(0, 4);
        const displayStart = `${startYear}-01-01`;
        const displayEnd = `${endYear}-12-31`;
        const [evList, sum, nextH] = await Promise.all([
          tauriApi.getUnifiedAcademicCalendar(
            displayStart,
            displayEnd,
            classId
          ),
          tauriApi.getWorkingDaysSummary(
            activeCfg.term_start_date,
            activeCfg.term_end_date,
            classId
          ),
          tauriApi.getNextUpcomingHoliday(false),
        ]);
        setEvents(evList);
        setSummary(sum);
        setNextHoliday(nextH);
      } catch {
        // Non-fatal in browser preview
      }
    },
    [classId]
  );

  useEffect(() => {
    loadAll();
  }, [loadAll]);

  const updateConfig = async (patch: Partial<AcademicCalendarConfig>) => {
    const next = { ...config, ...patch };
    setConfig(next);
    try {
      await tauriApi.saveAcademicCalendarConfig(next);
      await loadAll(next);
    } catch (err) {
      showToast(`Could not save calendar settings: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleSyncHolidays = async () => {
    setSyncing(true);
    try {
      const res = await tauriApi.syncIndianHolidays({
        regionCode: config.region_code,
        academicYear: config.academic_year,
        termStart: config.term_start_date,
        termEnd: config.term_end_date,
        includeCentral: config.include_central,
        includeRestricted: config.include_restricted,
      });
      await loadAll({ ...config, last_synced_at: res.last_synced_at });
      showToast(
        res.warning
          ? res.warning
          : `Synced ${res.synced_count} Indian holidays (${res.gazetted_count} Gazetted, ${res.restricted_count} Restricted).`
      );
    } catch (err) {
      showToast(`Sync failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSyncing(false);
    }
  };

  const handleSaveSchoolEvent = async () => {
    if (!evtTitle.trim() || !evtDate) return;
    try {
      await tauriApi.upsertSchoolCalendarEvent({
        date: evtDate,
        end_date: evtEndDate.trim() || null,
        name: evtTitle.trim(),
        kind: evtKind,
        academic_year: config.academic_year,
        region_code: config.region_code,
        holiday_scope: "school",
        source: "manual",
        description: evtDesc.trim() || null,
        is_optional: false,
      });
      setShowEventModal(false);
      setEvtTitle("");
      setEvtEndDate("");
      setEvtDesc("");
      await loadAll(config);
      showToast(`Saved "${evtTitle.trim()}" to calendar.`);
    } catch (err) {
      showToast(`Failed to save event: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleDeleteEvent = async (ev: AcademicCalendarEvent) => {
    try {
      await tauriApi.deleteSchoolCalendarEvent(ev.id);
      await loadAll(config);
      showToast(`Removed "${ev.title}".`);
    } catch (err) {
      showToast(`Failed to remove: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const filteredEvents = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return events.filter((ev) => {
      if (ev.event_type === "exam" && !showExams) return false;
      if (ev.event_type === "assignment" && !showAssignments) return false;
      if (ev.event_type === "holiday") {
        const hk = ev.holiday_kind || "gazetted_holiday";
        if ((hk === "restricted_holiday" || ev.is_optional) && !showRestricted) return false;
        if ((hk === "school_event" || hk === "exam_prep" || hk === "vacation") && !showSchoolEvents) {
          return false;
        }
        if (
          hk !== "restricted_holiday" &&
          !ev.is_optional &&
          hk !== "school_event" &&
          hk !== "exam_prep" &&
          hk !== "vacation" &&
          !showGazetted
        ) {
          return false;
        }
      }
      if (!q) return true;
      return (
        ev.title.toLowerCase().includes(q) ||
        ev.date.includes(q) ||
        (ev.subject_code ?? "").toLowerCase().includes(q) ||
        ev.meta.toLowerCase().includes(q)
      );
    });
  }, [events, showExams, showAssignments, showGazetted, showRestricted, showSchoolEvents, searchQuery]);

  const handleExportIcs = async () => {
    setOpenMenu(null);
    try {
      if (isTauriRuntime()) {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const dest = await save({
          defaultPath: `mcraft-calendar-${config.academic_year}-${config.region_code.toLowerCase()}.ics`,
          filters: [{ name: "iCalendar", extensions: ["ics"] }],
        });
        if (!dest) return;
        await tauriApi.exportAcademicCalendarIcs(config.term_start_date, config.term_end_date, dest, {
          classId,
          includeExams: showExams,
          includeAssignments: showAssignments,
          includeGazetted: showGazetted,
          includeRestricted: showRestricted,
          includeSchoolEvents: showSchoolEvents,
        });
        showToast(`Exported RFC 5545 calendar to ${dest}`);
      } else {
        const lines = [
          "BEGIN:VCALENDAR",
          "VERSION:2.0",
          "PRODID:-//MCraft//Academic Calendar//EN",
          `X-WR-CALNAME:MCraft Academic Calendar (${config.academic_year})`,
          "X-WR-TIMEZONE:Asia/Kolkata",
          ...filteredEvents.flatMap((ev) => {
            const d = ev.date.replace(/-/g, "");
            return [
              "BEGIN:VEVENT",
              `UID:${ev.id}@mcraft.local`,
              `DTSTART;VALUE=DATE:${d}`,
              `SUMMARY:${ev.title.replace(/[\r\n]+/g, " ")}`,
              `DESCRIPTION:${(ev.meta || "").replace(/[\r\n]+/g, " ")}`,
              "END:VEVENT",
            ];
          }),
          "END:VCALENDAR",
        ];
        const { saveTextExport } = await import("@/utils/fileExport");
        const saved = await saveTextExport(
          lines.join("\r\n"),
          `mcraft-calendar-${config.academic_year}.ics`,
          "iCalendar",
          "ics",
          "text/calendar;charset=utf-8"
        );
        if (saved) showToast(`Exported calendar to ${saved}`);
      }
    } catch (err) {
      showToast(`Export failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const selectedRegionLabel =
    INDIAN_CALENDAR_REGIONS.find((r) => r.code === config.region_code)?.label ?? config.region_code;
  const selectedSatLabel =
    SAT_POLICIES.find((p) => p.id === config.saturday_policy)?.label ?? "2nd & 4th Sat Off";

  const examAsnCount = useMemo(
    () => events.filter((e) => e.event_type === "exam" || e.event_type === "assignment").length,
    [events]
  );

  const selectedDayEvents = useMemo(
    () => (selectedDate ? filteredEvents.filter((ev) => eventCoversDate(ev, selectedDate)) : []),
    [selectedDate, filteredEvents]
  );

  const selectedDayStatus = useMemo(() => {
    if (!selectedDate) return null;
    const [y, m, d] = selectedDate.split("-").map(Number);
    const dow = new Date(y, m - 1, d).getDay();
    const isSun = dow === 0;
    const isOffSat = isOffSaturdayLocal(y, m - 1, d, config.saturday_policy);
    const hasGH = selectedDayEvents.some(
      (ev) =>
        ev.event_type === "holiday" &&
        !ev.is_optional &&
        ev.holiday_kind !== "restricted_holiday" &&
        ev.holiday_kind !== "school_event" &&
        ev.holiday_kind !== "exam_prep"
    );
    return { isSun, isOffSat, hasGH };
  }, [selectedDate, selectedDayEvents, config.saturday_policy]);

  const progressPct = summary
    ? Math.min(100, Math.round((summary.net_instructional_days / Math.max(1, summary.target_instructional_days)) * 100))
    : 0;

  return (
    <div className="space-y-4">
      {/* Top Control Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex items-center gap-2">
          <CalendarDays className="h-4 w-4 text-[var(--accent-primary)]" />
          <h2 className="text-sm font-semibold">Unified Academic Calendar</h2>
          {config.last_synced_at && (
            <span className="hidden rounded-full bg-[var(--bg-hover)] px-2 py-0.5 text-[10px] text-[var(--text-muted)] md:inline">
              Synced {config.last_synced_at.slice(0, 10)}
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-1.5 text-xs">
          {canManageConfig ? (
            <>
              {/* Academic Session Dropdown */}
              <div className="relative">
                <button
                  type="button"
                  onClick={() => setOpenMenu((m) => (m === "session" ? null : "session"))}
                  className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                >
                  <span>AY {config.academic_year}</span>
                  <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                </button>
                {openMenu === "session" && (
                  <>
                    <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                    <div className="absolute start-0 z-30 mt-1 w-40 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                      {ACADEMIC_SESSIONS.map((s) => (
                        <button
                          key={s.label}
                          type="button"
                          onClick={() => {
                            setOpenMenu(null);
                            updateConfig({
                              academic_year: s.label,
                              term_start_date: s.start,
                              term_end_date: s.end,
                            });
                          }}
                          className={`flex w-full rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] ${
                            config.academic_year === s.label ? "bg-[var(--accent-subtle)] font-semibold" : ""
                          }`}
                        >
                          AY {s.label}
                        </button>
                      ))}
                    </div>
                  </>
                )}
              </div>

              {/* State / UT Jurisdiction Dropdown */}
              <div className="relative">
                <button
                  type="button"
                  onClick={() => setOpenMenu((m) => (m === "region" ? null : "region"))}
                  className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                >
                  <span className="max-w-[160px] truncate">{selectedRegionLabel}</span>
                  <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                </button>
                {openMenu === "region" && (
                  <>
                    <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                    <div className="absolute start-0 z-30 mt-1 max-h-64 w-64 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                      {INDIAN_CALENDAR_REGIONS.map((r) => (
                        <button
                          key={r.code}
                          type="button"
                          onClick={() => {
                            setOpenMenu(null);
                            updateConfig({ region_code: r.code });
                          }}
                          className={`flex w-full items-center justify-between rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] ${
                            config.region_code === r.code ? "bg-[var(--accent-subtle)] font-semibold" : ""
                          }`}
                        >
                          <span className="truncate">{r.label}</span>
                          <span className="ml-2 text-[9px] uppercase text-[var(--text-muted)]">{r.category}</span>
                        </button>
                      ))}
                    </div>
                  </>
                )}
              </div>

              {/* Saturday Policy Dropdown */}
              <div className="relative">
                <button
                  type="button"
                  onClick={() => setOpenMenu((m) => (m === "sat" ? null : "sat"))}
                  className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                >
                  <span>{selectedSatLabel}</span>
                  <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                </button>
                {openMenu === "sat" && (
                  <>
                    <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                    <div className="absolute end-0 z-30 mt-1 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                      {SAT_POLICIES.map((p) => (
                        <button
                          key={p.id}
                          type="button"
                          onClick={() => {
                            setOpenMenu(null);
                            updateConfig({ saturday_policy: p.id });
                          }}
                          className={`flex w-full rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)] ${
                            config.saturday_policy === p.id ? "bg-[var(--accent-subtle)] font-semibold" : ""
                          }`}
                        >
                          {p.label}
                        </button>
                      ))}
                    </div>
                  </>
                )}
              </div>

              {/* Sync Button */}
              <button
                type="button"
                disabled={syncing}
                onClick={handleSyncHolidays}
                className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)] hover:opacity-90 disabled:opacity-60"
              >
                {syncing ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <RefreshCw className="h-3.5 w-3.5" />}
                Sync Holidays
              </button>
            </>
          ) : (
            <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
              <span className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1">
                AY {config.academic_year}
              </span>
              <span className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1">
                {selectedRegionLabel}
              </span>
              <span className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1">
                {selectedSatLabel}
              </span>
            </div>
          )}

          {canManageEvents && (
            <button
              type="button"
              onClick={() => {
                setEvtDate(selectedDate || new Date().toISOString().slice(0, 10));
                setShowEventModal(true);
              }}
              className="inline-flex h-8 items-center gap-1 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
            >
              <Plus className="h-3.5 w-3.5" /> Event
            </button>
          )}

          {/* Export .ics Popover */}
          <div className="relative">
            <button
              type="button"
              onClick={() => setOpenMenu((m) => (m === "export" ? null : "export"))}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
            >
              <Download className="h-3.5 w-3.5" /> .ics
            </button>
            {openMenu === "export" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                <div className="absolute end-0 z-30 mt-1 w-56 space-y-2 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-3 text-xs shadow-lg">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                    Include in Export
                  </div>
                  <label className="flex items-center gap-2"><input type="checkbox" checked={showExams} onChange={(e) => setShowExams(e.target.checked)} /> Exams</label>
                  <label className="flex items-center gap-2"><input type="checkbox" checked={showAssignments} onChange={(e) => setShowAssignments(e.target.checked)} /> Assignments</label>
                  <label className="flex items-center gap-2"><input type="checkbox" checked={showGazetted} onChange={(e) => setShowGazetted(e.target.checked)} /> Gazetted Holidays</label>
                  <label className="flex items-center gap-2"><input type="checkbox" checked={showRestricted} onChange={(e) => setShowRestricted(e.target.checked)} /> Restricted Holidays</label>
                  <label className="flex items-center gap-2"><input type="checkbox" checked={showSchoolEvents} onChange={(e) => setShowSchoolEvents(e.target.checked)} /> School Events / Vacations</label>
                  <button
                    type="button"
                    onClick={handleExportIcs}
                    className="w-full rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 py-1.5 font-medium text-[var(--text-on-accent)]"
                  >
                    Export RFC 5545 .ics
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      </div>

      {toast && (
        <div className="flex items-center justify-between rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs shadow-sm">
          <span>{toast}</span>
          <button type="button" onClick={() => setToast(null)} className="text-[var(--text-muted)]">
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Instructional-Day Compliance KPI Strip */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <SurfaceCard className="p-3">
          <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Net Instructional Days
          </div>
          <div className="mt-1 flex items-baseline gap-1.5">
            <span className="font-mono text-xl font-bold tabular-nums">
              {summary?.net_instructional_days ?? "—"}
            </span>
            <span className="text-[11px] text-[var(--text-muted)]">
              / {summary?.target_instructional_days ?? config.target_instructional_days} target
            </span>
          </div>
          <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
            <div
              className={`h-full rounded-full transition-all ${
                summary?.compliance_status === "shortfall_warning"
                  ? "bg-amber-500"
                  : "bg-emerald-600"
              }`}
              style={{ width: `${progressPct}%` }}
            />
          </div>
        </SurfaceCard>

        <SurfaceCard className="p-3">
          <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Gazetted Holidays
          </div>
          <div className="mt-1 font-mono text-xl font-bold tabular-nums">
            {summary?.gazetted_holidays_on_workdays ?? 0}
          </div>
          <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
            On working days ({summary?.restricted_holidays_count ?? 0} optional RH)
          </div>
        </SurfaceCard>

        <SurfaceCard className="p-3">
          <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Exams &amp; Assignments
          </div>
          <div className="mt-1 font-mono text-xl font-bold tabular-nums">{examAsnCount}</div>
          <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
            {summary?.vacation_days ?? 0} vacation day(s) in session
          </div>
        </SurfaceCard>

        <SurfaceCard className="p-3">
          <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
            Next Upcoming Holiday
          </div>
          {nextHoliday ? (
            <>
              <div className="mt-1 truncate text-sm font-semibold">{nextHoliday.holiday.name}</div>
              <div className="mt-0.5 text-[11px] text-[var(--text-muted)]">
                {nextHoliday.holiday.date} • in {nextHoliday.days_until} day{nextHoliday.days_until === 1 ? "" : "s"}
              </div>
            </>
          ) : (
            <div className="mt-1 text-xs text-[var(--text-muted)]">Click Sync Holidays to load</div>
          )}
        </SurfaceCard>
      </div>

      {/* View Switcher & Filter Chips */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
          <div className="inline-flex rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5">
            {(
              [
                ["month", "Month Grid"],
                ["agenda", "Agenda List"],
                ["term", "Term Overview"],
              ] as const
            ).map(([id, lbl]) => (
              <button
                key={id}
                type="button"
                onClick={() => setViewMode(id)}
                className={`rounded px-2.5 py-1 font-medium transition ${
                  viewMode === id
                    ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                {lbl}
              </button>
            ))}
          </div>

          <button
            type="button"
            onClick={() => setShowGazetted((v) => !v)}
            className={`rounded-full border px-2.5 py-0.5 font-medium ${
              showGazetted ? "border-rose-300 bg-rose-50 text-rose-800 dark:bg-rose-950/40 dark:text-rose-200" : "border-[var(--border-subtle)] text-[var(--text-muted)]"
            }`}
          >
            Gazetted
          </button>
          <button
            type="button"
            onClick={() => {
              const next = !showRestricted;
              setShowRestricted(next);
              updateConfig({ include_restricted: next });
            }}
            className={`rounded-full border px-2.5 py-0.5 font-medium ${
              showRestricted ? "border-amber-300 bg-amber-50 text-amber-800 dark:bg-amber-950/40 dark:text-amber-200" : "border-[var(--border-subtle)] text-[var(--text-muted)]"
            }`}
          >
            Restricted (RH)
          </button>
          <button
            type="button"
            onClick={() => setShowExams((v) => !v)}
            className={`rounded-full border px-2.5 py-0.5 font-medium ${
              showExams ? "border-sky-300 bg-sky-50 text-sky-800 dark:bg-sky-950/40 dark:text-sky-200" : "border-[var(--border-subtle)] text-[var(--text-muted)]"
            }`}
          >
            Exams
          </button>
          <button
            type="button"
            onClick={() => setShowAssignments((v) => !v)}
            className={`rounded-full border px-2.5 py-0.5 font-medium ${
              showAssignments ? "border-teal-300 bg-teal-50 text-teal-800 dark:bg-teal-950/40 dark:text-teal-200" : "border-[var(--border-subtle)] text-[var(--text-muted)]"
            }`}
          >
            Assignments
          </button>
          <button
            type="button"
            onClick={() => setShowSchoolEvents((v) => !v)}
            className={`rounded-full border px-2.5 py-0.5 font-medium ${
              showSchoolEvents ? "border-emerald-300 bg-emerald-50 text-emerald-800 dark:bg-emerald-950/40 dark:text-emerald-200" : "border-[var(--border-subtle)] text-[var(--text-muted)]"
            }`}
          >
            School Events
          </button>
        </div>

        <div className="flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5">
          <Search className="h-3.5 w-3.5 text-[var(--text-muted)]" />
          <input
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Filter events or dates…"
            className="w-40 bg-transparent text-xs outline-none"
          />
        </div>
      </div>

      {/* Main Content Area */}
      {viewMode === "month" && (
        <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
          <div className={selectedDate ? "xl:col-span-9" : "xl:col-span-12"}>
            <CalendarMonthGrid
              year={calYear}
              month={calMonth}
              selectedDate={selectedDate}
              saturdayPolicy={config.saturday_policy}
              events={filteredEvents}
              onPrevMonth={() => {
                if (calMonth === 0) {
                  setCalMonth(11);
                  setCalYear((y) => y - 1);
                } else setCalMonth((m) => m - 1);
              }}
              onNextMonth={() => {
                if (calMonth === 11) {
                  setCalMonth(0);
                  setCalYear((y) => y + 1);
                } else setCalMonth((m) => m + 1);
              }}
              onSelectDate={(iso) => setSelectedDate((cur) => (cur === iso ? null : iso))}
            />
          </div>

          {selectedDate && (
            <SurfaceCard className="space-y-3 p-4 xl:col-span-3">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="font-mono text-sm font-semibold">{selectedDate}</h3>
                  <p className="text-[11px] text-[var(--text-muted)]">
                    {selectedDayStatus?.hasGH
                      ? "Gazetted Holiday (Closed)"
                      : selectedDayStatus?.isSun
                        ? "Sunday (Weekend)"
                        : selectedDayStatus?.isOffSat
                          ? "Off-Saturday"
                          : "Working Instructional Day"}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setSelectedDate(null)}
                  className="rounded p-1 hover:bg-[var(--bg-hover)]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>

              {(selectedDayStatus?.hasGH || selectedDayStatus?.isSun || selectedDayStatus?.isOffSat) &&
                selectedDayEvents.some((e) => e.event_type === "exam" || e.event_type === "assignment") && (
                  <div className="flex items-start gap-2 rounded-[var(--radius-sm)] border border-amber-300 bg-amber-50 p-2 text-[11px] text-amber-900 dark:bg-amber-950/40 dark:text-amber-200">
                    <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                    <span>Exam or assignment scheduled on a non-working day.</span>
                  </div>
                )}

              <div className="space-y-2">
                {selectedDayEvents.length === 0 ? (
                  <p className="text-xs text-[var(--text-muted)]">No events scheduled on this date.</p>
                ) : (
                  selectedDayEvents.map((ev) => (
                    <div
                      key={ev.id}
                      className="flex items-start justify-between gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2 text-xs"
                    >
                      <div className="min-w-0">
                        <p className="font-medium">{ev.title}</p>
                        <p className="text-[10px] text-[var(--text-muted)]">
                          {ev.meta}
                          {ev.region_code ? ` • ${ev.region_code}` : ""}
                        </p>
                      </div>
                      {canManageEvents && ev.event_type === "holiday" && (
                        <button
                          type="button"
                          onClick={() => handleDeleteEvent(ev)}
                          className="rounded p-1 text-rose-600 hover:bg-rose-50"
                          title="Delete holiday/event"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      )}
                    </div>
                  ))
                )}
              </div>

              {canManageEvents && (
                <button
                  type="button"
                  onClick={() => {
                    setEvtDate(selectedDate);
                    setShowEventModal(true);
                  }}
                  className="inline-flex w-full items-center justify-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
                >
                  <Plus className="h-3.5 w-3.5" /> Add Event on {selectedDate}
                </button>
              )}
            </SurfaceCard>
          )}
        </div>
      )}

      {viewMode === "agenda" && (
        filteredEvents.length === 0 ? (
          <SurfaceCard className="p-8 text-center text-xs text-[var(--text-muted)]">
            No scheduled exams, assignments, or holidays match the active filters.
          </SurfaceCard>
        ) : (
          <SurfaceCard className="divide-y divide-[var(--border-subtle)]">
            {filteredEvents.map((ev) => (
              <div key={ev.id} className="flex items-center justify-between gap-4 px-4 py-3 text-[13px]">
                <div className="flex items-center gap-3">
                  <span className="w-24 shrink-0 font-mono text-xs tabular-nums text-[var(--text-muted)]">
                    {ev.date}
                  </span>
                  <span className="text-[var(--accent-primary)]">
                    {ev.event_type === "exam" ? (
                      <FileSpreadsheet className="h-4 w-4" />
                    ) : ev.event_type === "assignment" ? (
                      <BookOpen className="h-4 w-4" />
                    ) : (
                      <Sun className="h-4 w-4 text-[var(--accent-warm)]" />
                    )}
                  </span>
                  <div>
                    <div className="font-medium">{ev.title}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {ev.subject_code ? `${ev.subject_code} • ` : ""}
                      {ev.region_code ? `${ev.region_code} • ` : ""}
                      {ev.meta}
                    </div>
                  </div>
                </div>
                <span className="rounded-[var(--radius-sm)] bg-[var(--bg-hover)] px-2 py-0.5 text-[11px] font-medium capitalize text-[var(--text-secondary)]">
                  {ev.holiday_kind ? ev.holiday_kind.replace("_", " ") : ev.event_type}
                </span>
              </div>
            ))}
          </SurfaceCard>
        )
      )}

      {viewMode === "term" && (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
          {Array.from({ length: 11 }, (_, idx) => {
            const startYear = parseInt(config.term_start_date.slice(0, 4), 10) || 2026;
            const d = new Date(startYear, 5 + idx, 1);
            const prefix = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
            const monthEvs = filteredEvents.filter((e) => e.date.startsWith(prefix));
            const ghCount = monthEvs.filter((e) => e.event_type === "holiday" && !e.is_optional).length;
            const examCount = monthEvs.filter((e) => e.event_type === "exam").length;
            return (
              <SurfaceCard
                key={prefix}
                className="cursor-pointer p-3 transition hover:border-[var(--accent-primary)]"
                onClick={() => {
                  setCalYear(d.getFullYear());
                  setCalMonth(d.getMonth());
                  setViewMode("month");
                }}
              >
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">
                    {d.toLocaleString("en-IN", { month: "long", year: "numeric" })}
                  </span>
                  <span className="font-mono text-[10px] text-[var(--text-muted)]">
                    {monthEvs.length} evt
                  </span>
                </div>
                <div className="mt-2 flex flex-wrap gap-1 text-[10px]">
                  {ghCount > 0 && (
                    <span className="rounded bg-rose-100 px-1.5 py-0.5 text-rose-800 dark:bg-rose-950/50 dark:text-rose-200">
                      {ghCount} Holiday
                    </span>
                  )}
                  {examCount > 0 && (
                    <span className="rounded bg-sky-100 px-1.5 py-0.5 text-sky-800 dark:bg-sky-950/50 dark:text-sky-200">
                      {examCount} Exam
                    </span>
                  )}
                  {monthEvs.length === 0 && (
                    <span className="text-[var(--text-muted)]">No major events</span>
                  )}
                </div>
              </SurfaceCard>
            );
          })}
        </div>
      )}

      {/* Add School Event / Vacation Modal */}
      {showEventModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
          <div className="w-full max-w-md space-y-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 text-xs shadow-2xl">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">Add School Event / Vacation</h3>
              <button type="button" onClick={() => setShowEventModal(false)} className="rounded p-1 hover:bg-[var(--bg-hover)]">
                <X className="h-4 w-4" />
              </button>
            </div>
            <label className="block space-y-1">
              <span className="font-medium">Title</span>
              <input
                value={evtTitle}
                onChange={(e) => setEvtTitle(e.target.value)}
                placeholder="e.g. Summer Vacation, Annual Sports Day, PTM"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
            <div className="grid grid-cols-2 gap-2">
              <label className="block space-y-1">
                <span className="font-medium">Start Date</span>
                <input
                  type="date"
                  value={evtDate}
                  onChange={(e) => setEvtDate(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                />
              </label>
              <label className="block space-y-1">
                <span className="font-medium">End Date (optional)</span>
                <input
                  type="date"
                  value={evtEndDate}
                  onChange={(e) => setEvtEndDate(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                />
              </label>
            </div>
            <label className="block space-y-1">
              <span className="font-medium">Category</span>
              <select
                value={evtKind}
                onChange={(e) => setEvtKind(e.target.value as "school_event" | "vacation" | "exam_prep")}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              >
                <option value="school_event">School Event (Working Day)</option>
                <option value="vacation">Vacation (Non-Working Closure)</option>
                <option value="exam_prep">Exam Prep / Revision Day</option>
              </select>
            </label>
            <label className="block space-y-1">
              <span className="font-medium">Notes (optional)</span>
              <input
                value={evtDesc}
                onChange={(e) => setEvtDesc(e.target.value)}
                placeholder="Additional details…"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </label>
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setShowEventModal(false)}
                className="rounded border border-[var(--border-default)] px-3 py-1.5"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={!evtTitle.trim() || !evtDate}
                onClick={handleSaveSchoolEvent}
                className="rounded bg-[var(--accent-primary)] px-4 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
              >
                Save Event
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
