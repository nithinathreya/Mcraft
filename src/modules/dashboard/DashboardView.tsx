import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AlertTriangle,
  BookOpen,
  BookOpenText,
  Calendar,
  Camera,
  Check,
  ChevronDown,
  Clock,
  FileQuestion,
  FileText,
  Network,
  Newspaper,
  Presentation,
  RefreshCw,
  ScanText,
  Star,
  Users,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { useAppStore, type ModuleId } from "@/store/appStore";
import { canAccessModule, filterClassesForSession, isCoordinatorRole, isTeacherView } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import type { DashboardBootstrap } from "@/lib/types";

function getGreeting(): string {
  const h = new Date().getHours();
  if (h < 12) return "Good morning";
  if (h < 17) return "Good afternoon";
  return "Good evening";
}

function formatShortDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

interface DashboardViewProps {
  onReady?: () => void;
}

export const DashboardView: React.FC<DashboardViewProps> = ({ onReady }) => {
  const { t } = useTranslation();
  const {
    setActiveModule,
    activeClassId,
    setActiveClassId,
    setLanguage,
    toggleTheme,
    activeSession,
    organizationProfile,
  } = useAppStore();
  const [classMenuOpen, setClassMenuOpen] = useState(false);
  const teacherView = isTeacherView(activeSession);
  const coordinatorView = isCoordinatorRole(activeSession);

  const [data, setData] = useState<DashboardBootstrap | null>(null);
  const [telSummary, setTelSummary] = useState<import("@/lib/types").TelemetrySummary | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    tauriApi
      .getTelemetrySummary(30)
      .then(setTelSummary)
      .catch(() => setTelSummary(null));
  }, []);
  const [error, setError] = useState<string | null>(null);
  const appliedPrefsRef = useRef(false);
  const notifiedReadyRef = useRef(false);
  const onReadyRef = useRef(onReady);
  onReadyRef.current = onReady;

  const hydrate = useCallback(
    async (forceRefresh = false) => {
      setLoading(true);
      setError(null);
      try {
        const boot = await tauriApi.getDashboardBootstrap(activeClassId, forceRefresh);
        setData(boot);
        if (boot.active_class_id && boot.active_class_id !== activeClassId && boot.classes.length > 0) {
          setActiveClassId(boot.active_class_id);
        }
        if (!appliedPrefsRef.current && boot.ui_preferences) {
          appliedPrefsRef.current = true;
          if (boot.ui_preferences.language) {
            setLanguage(boot.ui_preferences.language);
          }
          const currentTheme = useAppStore.getState().theme;
          if (boot.ui_preferences.theme && boot.ui_preferences.theme !== currentTheme) {
            toggleTheme();
          }
        }
      } catch (err) {
        setError(
          typeof err === "object" && err !== null && "message" in err
            ? String((err as { message: unknown }).message)
            : String(err)
        );
      } finally {
        setLoading(false);
        if (!notifiedReadyRef.current) {
          notifiedReadyRef.current = true;
          onReadyRef.current?.();
        }
      }
    },
    [activeClassId, setActiveClassId, setLanguage, toggleTheme]
  );

  useEffect(() => {
    hydrate();
  }, [hydrate]);

  const classes = filterClassesForSession(data?.classes ?? [], activeSession);
  const activeTimetableName = data?.active_timetable_name ?? null;
  const timetableStatus = data?.timetable_status ?? "draft";
  const draftSlotsCount = data?.scheduled_slots_count ?? 0;
  const publishedSlotsCount = data?.published_slots_count ?? 0;
  const displaySlotsCount = timetableStatus === "published" ? publishedSlotsCount : draftSlotsCount;
  const todayDay = data?.today_day ?? new Date().toLocaleDateString("en-US", { weekday: "short" });
  const rawTodaySlots = data?.today_slots ?? [];
  const todaySlots = teacherView
    ? rawTodaySlots.filter((s) => {
        if (
          activeSession?.display_name &&
          (s.teacher_name ?? "").toLowerCase().includes(activeSession.display_name.toLowerCase())
        ) {
          return true;
        }
        return activeSession?.assigned_class_ids.length
          ? activeSession.assigned_class_ids.includes(s.class_id)
          : true;
      })
    : rawTodaySlots;
  const pendingOcrCount = data?.pending_ocr_count ?? 0;
  const studentsCount = data?.students_count ?? 0;
  const teachersCount = data?.teachers_count ?? 0;
  const roomsCount = data?.rooms_count ?? 0;
  const notesCount = data?.notes_count ?? 0;
  const decksCount = data?.decks_count ?? 0;
  const circulars = data?.circulars ?? [];
  const studyPlans = data?.study_plans ?? [];
  const recentNotes = data?.recent_notes ?? [];
  const atRisk = data?.at_risk ?? [];
  const showSkeleton = loading && !data;

  const todayFormatted = new Date().toLocaleDateString(undefined, {
    weekday: "long",
    month: "long",
    day: "numeric",
  });

  const allQuickLaunch: { id: ModuleId; label: string; hint: string; icon: React.ReactNode }[] = [
    {
      id: "prepare-notes",
      label: "Prepare Notes",
      hint: showSkeleton ? "—" : `${notesCount} note${notesCount === 1 ? "" : "s"}`,
      icon: <FileText className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
    {
      id: "slideshow",
      label: "Slide Studio",
      hint: showSkeleton ? "—" : `${decksCount} deck${decksCount === 1 ? "" : "s"}`,
      icon: <Presentation className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
    {
      id: "timetable",
      label: "Timetable",
      hint: showSkeleton ? "—" : timetableStatus === "published" ? "Published" : "Draft",
      icon: <Calendar className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
    {
      id: "tests",
      label: "Question Bank",
      hint: "Blueprints & papers",
      icon: <FileQuestion className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
    {
      id: "ncert-hub",
      label: "NCERT Hub",
      hint: "Books & reader",
      icon: <BookOpen className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
    {
      id: "mindmap",
      label: "Mind Map",
      hint: "Visual whiteboard",
      icon: <Network className="h-4 w-4 text-[var(--accent-primary)]" />,
    },
  ];
  const quickLaunch = allQuickLaunch.filter(
    (q) => !activeSession || canAccessModule(activeSession, q.id)
  );

  return (
    <div className="space-y-4">
      {/* Compact Header Card */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm sm:flex-row sm:items-center sm:justify-between">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="truncate text-base font-semibold tracking-tight">
              {activeSession
                ? `${getGreeting()}, ${activeSession.display_name}`
                : `${getGreeting()} • ${t("nav.dashboard")}`}
            </h1>
            {teacherView && (
              <span className="shrink-0 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-semibold text-[var(--text-secondary)]">
                Teacher View
              </span>
            )}
          </div>
          <p className="truncate text-[11px] text-[var(--text-secondary)]">
            {todayFormatted}
            {organizationProfile?.school_name ? ` • ${organizationProfile.school_name}` : " • Offline Classroom Workspace"}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1.5">
          <div className="relative">
            <button
              type="button"
              aria-label="Select Active Class"
              aria-haspopup="listbox"
              aria-expanded={classMenuOpen}
              onClick={() => setClassMenuOpen((o) => !o)}
              className="inline-flex h-8 max-w-[200px] items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span className="truncate">
                {(() => {
                  const id = data?.active_class_id ?? activeClassId;
                  const c = classes.find((x) => x.id === id);
                  return c ? `${c.payload.name} (${c.payload.board_code})` : "No classes yet";
                })()}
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
                  className="absolute end-0 z-30 mt-1.5 max-h-64 w-56 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  {classes.length === 0 ? (
                    <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No classes yet</div>
                  ) : (
                    classes.map((c) => {
                      const isSelected = c.id === (data?.active_class_id ?? activeClassId);
                      return (
                        <button
                          key={c.id}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={async () => {
                            setActiveClassId(c.id);
                            setClassMenuOpen(false);
                            await tauriApi.setAppSetting("active_class_id", c.id);
                            try {
                              const boot = await tauriApi.getDashboardBootstrap(c.id, true);
                              setData(boot);
                            } catch {
                              // hydrate effect will retry
                            }
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">
                            {c.payload.name} ({c.payload.board_code})
                          </span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })
                  )}
                </div>
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => hydrate(true)}
            disabled={loading}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
            title="Refresh dashboard stats"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            <span className="hidden sm:inline">Refresh</span>
          </button>
        </div>
      </div>

      {error && (
        <div className="flex items-center justify-between rounded-[var(--radius-md)] border border-rose-500/30 bg-[var(--status-danger-bg)] px-4 py-2.5 text-xs text-[var(--status-danger)]">
          <span>Unable to load live dashboard data: {error}</span>
          <button
            type="button"
            onClick={() => hydrate(true)}
            className="font-semibold underline"
          >
            Retry
          </button>
        </div>
      )}

      {/* Top Row: KPI Tiles */}
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        <SurfaceCard interactive onClick={() => setActiveModule("timetable")} className="cursor-pointer p-4">
          <div className="flex items-center justify-between text-xs font-medium text-[var(--text-muted)]">
            <span>Scheduled Slots</span>
            <Calendar className="h-4 w-4 text-[var(--accent-primary)]" />
          </div>
          <div className="mt-2 flex items-baseline gap-2">
            <span className="text-2xl font-bold tabular-nums">
              {showSkeleton ? "—" : displaySlotsCount}
            </span>
            {!showSkeleton && (
              <span
                className={`rounded-full px-1.5 py-0.5 text-[10px] font-semibold capitalize ${
                  timetableStatus === "published"
                    ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                    : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                }`}
              >
                {timetableStatus}
              </span>
            )}
          </div>
          <div className="mt-1 text-xs text-[var(--text-secondary)]">
            {showSkeleton ? "Syncing…" : `${todaySlots.length} class(es) today (${todayDay})`}
          </div>
        </SurfaceCard>

        <SurfaceCard interactive onClick={() => setActiveModule("courses")} className="cursor-pointer p-4">
          <div className="flex items-center justify-between text-xs font-medium text-[var(--text-muted)]">
            <span>{coordinatorView ? "Students Enrolled" : "My Classes"}</span>
            <Users className="h-4 w-4 text-[var(--accent-primary)]" />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums">
            {showSkeleton ? "—" : coordinatorView ? studentsCount : classes.length}
          </div>
          <div className="mt-1 text-xs text-[var(--text-secondary)]">
            {showSkeleton
              ? "Counting…"
              : coordinatorView
              ? `${teachersCount} teacher(s) • ${roomsCount} room(s)`
              : `${studentsCount} student(s) in active class`}
          </div>
        </SurfaceCard>

        <SurfaceCard interactive onClick={() => setActiveModule("ocr-grading")} className="cursor-pointer p-4">
          <div className="flex items-center justify-between text-xs font-medium text-[var(--text-muted)]">
            <span>OCR Pending</span>
            <ScanText className="h-4 w-4 text-[var(--status-warning)]" />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums text-[var(--status-warning)]">
            {showSkeleton ? "—" : pendingOcrCount}
          </div>
          <div className="mt-1 text-xs text-[var(--text-secondary)]">
            {pendingOcrCount === 0 ? "All caught up" : "Click to verify & grade"}
          </div>
        </SurfaceCard>

        <SurfaceCard interactive onClick={() => setActiveModule("attendance")} className="cursor-pointer p-4">
          <div className="flex items-center justify-between text-xs font-medium text-[var(--text-muted)]">
            <span>At-Risk (&lt;75%)</span>
            <AlertTriangle className="h-4 w-4 text-[var(--status-danger)]" />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums text-[var(--status-danger)]">
            {showSkeleton ? "—" : atRisk.length}
          </div>
          <div className="mt-1 text-xs text-[var(--text-secondary)]">
            {atRisk.length === 0 ? "All students ≥75%" : "CBSE condonation alert"}
          </div>
        </SurfaceCard>
      </div>

      {/* Main Grid */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* Active Timetable + Today's Schedule */}
        <SurfaceCard elevated className="flex flex-col justify-between p-5 lg:col-span-7">
          <div>
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div>
                <div className="flex flex-wrap items-center gap-2">
                  <span className="inline-flex items-center gap-1.5 rounded-full bg-[var(--bg-active)] px-2.5 py-0.5 text-xs font-medium text-[var(--accent-primary)]">
                    <Clock className="h-3.5 w-3.5" /> Today&apos;s Schedule ({todayDay})
                  </span>
                  {!showSkeleton && activeTimetableName && (
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold capitalize ${
                        timetableStatus === "published"
                          ? "bg-emerald-500/15 text-emerald-700 dark:text-emerald-300"
                          : "bg-amber-500/15 text-amber-700 dark:text-amber-300"
                      }`}
                    >
                      {timetableStatus}
                    </span>
                  )}
                </div>
                <h2 className="mt-2.5 text-lg font-semibold">
                  {showSkeleton ? "Loading timetable…" : activeTimetableName ?? "No Timetable Created Yet"}
                </h2>
              </div>
              <button
                type="button"
                onClick={() => setActiveModule("timetable")}
                className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
              >
                Open Timetable
              </button>
            </div>

            {showSkeleton ? (
              <p className="mt-3 text-xs text-[var(--text-muted)]">Syncing encrypted schedule…</p>
            ) : todaySlots.length === 0 ? (
              <div className="mt-4 rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] bg-[var(--bg-canvas)] p-4 text-xs text-[var(--text-secondary)]">
                No classes scheduled for <strong>{todayDay}</strong>. Use the Timetable Generator to build and publish your weekly schedule.
              </div>
            ) : (
              <div className="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-2">
                {todaySlots.map((slot) => (
                  <div
                    key={slot.id}
                    className="flex items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-semibold text-[var(--text-primary)]">
                        {slot.subject_code} • {slot.class_id}
                        {slot.is_proxy && (
                          <span className="ml-1.5 rounded bg-amber-500/20 px-1 py-0.5 text-[9px] font-bold text-amber-700 dark:text-amber-300">
                            PROXY
                          </span>
                        )}
                      </div>
                      <div className="truncate text-[11px] text-[var(--text-secondary)]">
                        {slot.teacher_name} • {slot.room_id}
                      </div>
                    </div>
                    <div className="shrink-0 text-right font-mono text-[11px] text-[var(--text-muted)]">
                      <div className="font-semibold text-[var(--accent-primary)]">P{slot.period_index}</div>
                      {slot.start_time && <div>{slot.start_time}</div>}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="mt-5 flex flex-wrap gap-3">
            <button
              onClick={() => setActiveModule("attendance")}
              className="inline-flex items-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-2 text-sm font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <Camera className="h-4 w-4" />
              {t("actions.snapAttendance")}
            </button>
            <button
              onClick={() => setActiveModule("study-plan")}
              className="inline-flex items-center gap-2 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-4 py-2 text-sm font-medium hover:bg-[var(--bg-hover)]"
            >
              <BookOpenText className="h-4 w-4" />
              {t("actions.openStudyPlan")}
            </button>
          </div>
        </SurfaceCard>

        {/* Quick Launch Studio */}
        <SurfaceCard className="p-5 lg:col-span-5">
          <h3 className="mb-3 text-sm font-semibold">Quick Launch Studio</h3>
          <div className="grid grid-cols-2 gap-2.5">
            {quickLaunch.map((item) => (
              <button
                key={item.id}
                type="button"
                onClick={() => setActiveModule(item.id)}
                className="flex flex-col items-start gap-1 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-left transition hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
              >
                <div className="flex w-full items-center justify-between">
                  {item.icon}
                </div>
                <span className="mt-1 text-xs font-semibold text-[var(--text-primary)]">
                  {item.label}
                </span>
                <span className="text-[11px] text-[var(--text-muted)]">{item.hint}</span>
              </button>
            ))}
          </div>
        </SurfaceCard>

        {/* Recent Notes */}
        <SurfaceCard className="p-5 lg:col-span-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="flex items-center gap-2 text-sm font-semibold">
              <FileText className="h-4 w-4 text-[var(--accent-primary)]" />
              Recent Notes ({notesCount})
            </h3>
            <button
              onClick={() => setActiveModule("prepare-notes")}
              className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              Open Studio
            </button>
          </div>
          {recentNotes.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">
              No lesson notes yet. Open Prepare Notes to start drafting offline.
            </p>
          ) : (
            <div className="space-y-2.5">
              {recentNotes.map((n) => (
                <button
                  key={n.id}
                  type="button"
                  onClick={() => setActiveModule("prepare-notes")}
                  className="flex w-full items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-left text-xs transition hover:border-[var(--accent-primary)]"
                >
                  <div className="min-w-0">
                    <div className="truncate font-medium text-[var(--text-primary)]">{n.title}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {n.word_count.toLocaleString()} words
                    </div>
                  </div>
                  <span className="shrink-0 text-[10px] text-[var(--text-muted)]">
                    {formatShortDate(n.updated_at)}
                  </span>
                </button>
              ))}
            </div>
          )}
        </SurfaceCard>

        {/* Study Plan Momentum */}
        <SurfaceCard className="p-5 lg:col-span-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="text-sm font-semibold">Study Plan Momentum ({studyPlans.length})</h3>
            <button
              onClick={() => setActiveModule("study-plan")}
              className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              Open Editor
            </button>
          </div>
          {studyPlans.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">
              No study plans saved yet. Create one in Study Plans.
            </p>
          ) : (
            <div className="space-y-3.5">
              {studyPlans.map((sp) => (
                <div key={sp.id}>
                  <div className="mb-1 flex justify-between text-xs font-medium">
                    <span className="truncate pr-2">{sp.title}</span>
                    <span className="tabular-nums text-[var(--text-secondary)]">
                      {sp.avg_completion_pct}%
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
                    <div
                      className="h-full rounded-full bg-[var(--accent-primary)] transition-all"
                      style={{ width: `${sp.avg_completion_pct}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          )}
        </SurfaceCard>

        {/* Indian Board Circulars */}
        <SurfaceCard className="p-5 lg:col-span-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="flex items-center gap-2 text-sm font-semibold">
              <Newspaper className="h-4 w-4 text-[var(--accent-primary)]" />
              Board Circulars ({circulars.length})
            </h3>
            <button
              onClick={() => setActiveModule("news-feed")}
              className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              View all
            </button>
          </div>
          {circulars.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">
              No cached circulars yet. Open Board News and click Refresh Feeds.
            </p>
          ) : (
            <div className="space-y-2.5">
              {circulars.map((c) => (
                <div
                  key={c.id}
                  className="flex items-start justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] p-2.5"
                >
                  <div className="min-w-0">
                    <span className="rounded bg-[var(--bg-active)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                      {c.payload.board_code}
                    </span>
                    <div className="mt-1 line-clamp-2 text-xs font-medium">{c.payload.title}</div>
                  </div>
                  <button
                    onClick={async () => {
                      const next = c.payload.is_bookmarked ? 0 : 1;
                      await tauriApi.toggleBookmarkNews(c.id, next);
                      setData((prev) =>
                        prev
                          ? {
                              ...prev,
                              circulars: prev.circulars.map((x) =>
                                x.id === c.id
                                  ? { ...x, payload: { ...x.payload, is_bookmarked: next } }
                                  : x
                              ),
                            }
                          : prev
                      );
                    }}
                    className="shrink-0 text-[var(--status-warning)]"
                    title={c.payload.is_bookmarked ? "Remove bookmark" : "Bookmark circular"}
                  >
                    <Star className={`h-4 w-4 ${c.payload.is_bookmarked ? "fill-current" : ""}`} />
                  </button>
                </div>
              ))}
            </div>
          )}
        </SurfaceCard>

        {/* Sunbird ED Indian Education Standards Quick Strip */}
        <SurfaceCard className="p-4 lg:col-span-12">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-0.5">
              <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                Education Standards &amp; Offline Telemetry (30d)
              </h3>
              <p className="text-[11px] text-[var(--text-secondary)]">
                DIAL QR Scans: <strong className="tabular-nums text-[var(--text-primary)]">{telSummary?.dial_scans ?? 0}</strong>
                {" • "}
                QuML Assessments: <strong className="tabular-nums text-[var(--text-primary)]">{telSummary?.assess_count ?? 0}</strong>
                {" • "}
                NEP 2020 CPD Hours: <strong className="tabular-nums text-[var(--text-primary)]">{telSummary?.cpd_hours_total ?? 0}h</strong>
                {" • "}
                Local Events: <strong className="tabular-nums text-[var(--text-primary)]">{telSummary?.total_events ?? 0}</strong>
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-1.5 text-xs">
              <button
                type="button"
                onClick={() => setActiveModule("courses")}
                className="rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-2.5 py-1 font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-[var(--text-on-accent)]"
              >
                Collections &amp; Batches
              </button>
              <button
                type="button"
                onClick={() => setActiveModule("ncert-hub")}
                className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
              >
                DIAL QR &amp; Boards
              </button>
              <button
                type="button"
                onClick={() => setActiveModule("staff-collab")}
                className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
              >
                Content Review
              </button>
              {canAccessModule(activeSession, "eoms") && (
                <button
                  type="button"
                  onClick={() => {
                    useAppStore.getState().setEomsActiveTab("programs");
                    setActiveModule("eoms");
                  }}
                  className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
                >
                  School Programs
                </button>
              )}
              <button
                type="button"
                onClick={() => setActiveModule("reports")}
                className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
              >
                Telemetry Report
              </button>
            </div>
          </div>
        </SurfaceCard>

        {/* At-Risk Radar */}
        <SurfaceCard className="p-5 lg:col-span-12">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="flex items-center gap-2 text-sm font-semibold">
              <AlertTriangle className="h-4 w-4 text-[var(--status-warning)]" />
              At-Risk &amp; 75% Board Attendance Condonation Radar
            </h3>
            <button
              onClick={() => setActiveModule("attendance")}
              className="text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              Open Attendance
            </button>
          </div>
          {atRisk.length === 0 ? (
            <p className="text-xs text-[var(--text-muted)]">
              All enrolled students are currently at &ge;75% attendance.
            </p>
          ) : (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
              {atRisk.map((r) => (
                <div
                  key={r.student_id}
                  className={`flex items-center justify-between rounded-[var(--radius-md)] border p-3 text-xs ${
                    r.risk_level === "high"
                      ? "border-rose-500/25 bg-[var(--status-danger-bg)]"
                      : "border-amber-500/25 bg-[var(--status-warning-bg)]"
                  }`}
                >
                  <div>
                    <div className="font-semibold">
                      Roll {r.roll_no} • {r.full_name} ({r.attendance_pct.toFixed(1)}%)
                    </div>
                    <div className="mt-0.5 text-[var(--text-secondary)]">
                      {r.reasons.join(" • ")}
                    </div>
                  </div>
                  <span className="rounded-full bg-[var(--bg-surface)] px-2.5 py-0.5 font-semibold capitalize">
                    {r.risk_level} Risk
                  </span>
                </div>
              ))}
            </div>
          )}
        </SurfaceCard>
      </div>
    </div>
  );
};
