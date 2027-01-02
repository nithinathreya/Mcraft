import React, { Suspense, lazy, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  LayoutDashboard,
  GraduationCap,
  Camera,
  CalendarDays,
  BookOpenText,
  NotebookPen,
  Network,
  Compass,
  Presentation,
  Library,
  Newspaper,
  FileSpreadsheet,
  ScanText,
  FileBarChart2,
  ClipboardCheck,
  ShieldCheck,
  CalendarRange,
  Zap,
  MessageSquare,
  Settings,
  Search,
  Sun,
  Moon,
  Lock,
  PanelLeftClose,
  PanelLeftOpen,
  ChevronDown,
  Check,
  UserCheck,
  LogOut,
  Wifi,
  Menu,
  X,
  MoreHorizontal,
  Bot,
} from "lucide-react";
import { useAppStore, ModuleId } from "@/store/appStore";
import { SUPPORTED_LANGUAGES } from "@/i18n/languages";
import {
  canAccessModule,
  getInitials,
  hasPermission,
  isTeacherView,
  ROLE_META,
} from "@/lib/rbac";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { startLanSyncListener } from "@/lib/lanSyncEvents";
import { useViewport } from "@/hooks/useViewport";
import { StudyBotDrawer } from "@/components/common/StudyBotDrawer";

const CommandPalette = lazy(() =>
  import("./CommandPalette").then((m) => ({ default: m.CommandPalette }))
);

const MODULE_PREFETCHERS: Partial<Record<ModuleId, () => Promise<unknown>>> = {
  courses: () => import("@/modules/courses/CoursesView"),
  attendance: () => import("@/modules/attendance/AttendanceView"),
  timetable: () => import("@/modules/timetable/TimetableView"),
  calendar: () => import("@/modules/calendar/AcademicCalendarView"),
  "staff-collab": () => import("@/modules/staff-collab/StaffCollabView"),
  "study-plan": () => import("@/modules/study-plan/StudyPlanView"),
  "prepare-notes": () => import("@/modules/prepare-notes/PrepareNotesView"),
  mindmap: () => import("@/modules/mindmap/MindMapView"),
  "stem-lab": () => import("@/modules/stem-lab/StemLabView"),
  slideshow: () => import("@/modules/slideshow/SlideStudioView"),
  "ncert-hub": () => import("@/modules/ncert-hub/NcertHubView"),
  "exam-prep": () => import("@/modules/exam-prep/ExamPrepStudioView"),
  "news-feed": () => import("@/modules/news-feed/NewsFeedView"),
  tests: () => import("@/modules/tests/TestsView"),
  "ocr-grading": () => import("@/modules/ocr-grading/OcrGradingView"),
  reports: () => import("@/modules/reports/CustomReportBuilderView"),
  eoms: () => import("@/modules/eoms/EomsQualityHubView"),
  settings: () => import("@/modules/settings/SettingsView"),
};

function prefetchModule(id: ModuleId) {
  MODULE_PREFETCHERS[id]?.().catch(() => {});
}

interface AppShellProps {
  children: React.ReactNode;
}

export const AppShell: React.FC<AppShellProps> = ({ children }) => {
  const { t } = useTranslation();
  const {
    activeModule,
    setActiveModule,
    sidebarCollapsed,
    toggleSidebar,
    theme,
    toggleTheme,
    language,
    setLanguage,
    commandPaletteOpen,
    setCommandPaletteOpen,
    setVaultUnlocked,
    setEomsActiveTab,
    activeSession,
    setActiveSession,
    organizationProfile,
    transportMode,
    lanHost,
    lanClient,
    disconnectLanClient,
  } = useAppStore();
  const [langMenuOpen, setLangMenuOpen] = useState(false);
  const [profileMenuOpen, setProfileMenuOpen] = useState(false);
  const [mobileDrawerOpen, setMobileDrawerOpen] = useState(false);
  const [tabletRailExpanded, setTabletRailExpanded] = useState(false);
  const [studyBotOpen, setStudyBotOpen] = useState(false);
  const { isMobile, isTablet } = useViewport();
  const isLanClient = transportMode !== "local_tauri";
  const canViewEoms = hasPermission(activeSession, "view_eoms");
  const isTeacher = isTeacherView(activeSession) || isLanClient;
  const settingsLabel = isTeacher ? "My Preferences" : t("nav.settings");
  const needsMacTrafficLightInset =
    isTauriRuntime() &&
    typeof navigator !== "undefined" &&
    /Macintosh/i.test(navigator.userAgent);

  // Primary 4 phone bottom-nav tabs (filtered by RBAC) + "More" drawer trigger
  const bottomNavItems: {
    id: ModuleId;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }[] = [
    { id: "dashboard", label: "Home", icon: LayoutDashboard },
    { id: "courses", label: "Classes", icon: GraduationCap },
    { id: "attendance", label: "Roll Call", icon: Camera },
    { id: "timetable", label: "Timetable", icon: CalendarDays },
  ].filter((item) => !activeSession || canAccessModule(activeSession, item.id as ModuleId)) as {
    id: ModuleId;
    label: string;
    icon: React.ComponentType<{ className?: string }>;
  }[];
  const isMoreTabActive = !bottomNavItems.some((item) => item.id === activeModule);

  useEffect(() => {
    if (!isLanClient) return;
    return startLanSyncListener();
  }, [isLanClient]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCommandPaletteOpen(!commandPaletteOpen);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [commandPaletteOpen, setCommandPaletteOpen]);

  const rawSections: {
    title: string;
    items: { id: ModuleId; label: string; icon: React.ComponentType<{ className?: string }> }[];
  }[] = [
    {
      title: t("sections.workspace"),
      items: [
        { id: "dashboard", label: t("nav.dashboard"), icon: LayoutDashboard },
        { id: "courses", label: t("nav.courses"), icon: GraduationCap },
        { id: "attendance", label: t("nav.attendance"), icon: Camera },
        { id: "timetable", label: t("nav.timetable"), icon: CalendarDays },
        { id: "calendar", label: t("nav.calendar", "Academic Calendar"), icon: CalendarRange },
        { id: "staff-collab", label: t("nav.staffCollab", "Staff Chat"), icon: MessageSquare },
      ],
    },
    {
      title: t("sections.curriculum"),
      items: [
        { id: "study-plan", label: t("nav.studyPlan"), icon: BookOpenText },
        { id: "prepare-notes", label: t("nav.prepareNotes", "Prepare Notes"), icon: NotebookPen },
        { id: "mindmap", label: t("nav.mindmap"), icon: Network },
        { id: "stem-lab", label: t("nav.stemLab", "STEM Lab (2D/3D)"), icon: Compass },
        { id: "slideshow", label: t("nav.slideshow", "Slide Show"), icon: Presentation },
        { id: "ncert-hub", label: t("nav.ncert"), icon: Library },
        { id: "exam-prep", label: t("nav.examPrep", "Exam Prep Studio"), icon: Zap },
        { id: "news-feed", label: t("nav.news"), icon: Newspaper },
      ],
    },
    {
      title: t("sections.assessment"),
      items: [
        { id: "tests", label: t("nav.tests"), icon: FileSpreadsheet },
        { id: "ocr-grading", label: t("nav.ocrGrading"), icon: ScanText },
        { id: "reports", label: t("nav.reports", "Reports & Logs"), icon: FileBarChart2 },
        { id: "eoms", label: t("nav.eomsAudit", "ISO 21001 Audit"), icon: ClipboardCheck },
      ],
    },
  ];
  const sections = rawSections
    .map((sec) => ({
      ...sec,
      items: sec.items.filter((item) => !activeSession || canAccessModule(activeSession, item.id)),
    }))
    .filter((sec) => sec.items.length > 0);

  return (
    <div className="flex h-[100dvh] w-full flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      {/* 48px Adaptive Titlebar (macOS traffic-light pl-20 ONLY in macOS Tauri desktop) */}
      <header
        data-tauri-drag-region
        className={`flex h-12 shrink-0 items-center justify-between gap-2 border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] pt-[var(--safe-top)] sm:gap-3 ${
          needsMacTrafficLightInset ? "pl-20 pr-3" : "px-2.5 sm:px-3"
        }`}
      >
        <div className="flex shrink-0 items-center gap-1.5 sm:gap-2">
          <button
            onClick={() => {
              if (isMobile) {
                setMobileDrawerOpen(true);
              } else if (isTablet) {
                setTabletRailExpanded((o) => !o);
              } else {
                toggleSidebar();
              }
            }}
            className="touch-target inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title="Toggle Navigation"
            aria-label="Toggle Navigation"
          >
            {isMobile ? (
              <Menu className="h-4 w-4" />
            ) : isTablet ? (
              tabletRailExpanded ? (
                <PanelLeftClose className="h-4 w-4" />
              ) : (
                <PanelLeftOpen className="h-4 w-4" />
              )
            ) : sidebarCollapsed ? (
              <PanelLeftOpen className="h-4 w-4" />
            ) : (
              <PanelLeftClose className="h-4 w-4" />
            )}
          </button>
          <div className="flex items-center gap-2">
            <div className="flex h-6 w-6 items-center justify-center rounded-[var(--radius-sm)] bg-[var(--accent-primary)] text-xs font-bold text-[var(--text-on-accent)]">
              M
            </div>
            <span className="whitespace-nowrap text-sm font-semibold tracking-tight">
              {t("appName")}
            </span>
            {organizationProfile?.school_name && (
              <span
                className="hidden max-w-[160px] truncate border-l border-[var(--border-default)] pl-2 text-xs text-[var(--text-secondary)] lg:inline"
                title={organizationProfile.school_name}
              >
                {organizationProfile.school_name}
              </span>
            )}
          </div>
        </div>

        {/* Center Command Palette Trigger (compact icon on phone, search bar on >= sm) */}
        <button
          onClick={() => setCommandPaletteOpen(true)}
          aria-label="Search"
          className="touch-target inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] text-xs text-[var(--text-muted)] transition-colors duration-150 hover:border-[var(--border-strong)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] sm:w-auto sm:min-w-[120px] sm:max-w-[260px] sm:flex-1 sm:justify-between sm:px-2.5"
        >
          <span className="flex min-w-0 items-center gap-2 truncate">
            <Search className="h-3.5 w-3.5 shrink-0" />
            <span className="hidden truncate sm:inline">
              {t("searchPlaceholder").replace(/\s*\(⌘K\)/i, "")}
            </span>
          </span>
          <kbd className="ml-2 hidden shrink-0 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)] md:inline">
            ⌘K
          </kbd>
        </button>

        {/* Right Controls: School Wi-Fi Pill, Audit, Language (22+ English), Theme, Profile Switcher, Lock */}
        <div className="flex shrink-0 items-center gap-1 sm:gap-1.5">
          {!isLanClient && lanHost?.running && (
            <button
              type="button"
              onClick={() => setActiveModule("settings")}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-full border border-[var(--accent-primary)]/30 bg-[var(--bg-active)] px-2.5 text-[11px] font-semibold text-[var(--accent-primary)] hover:opacity-90"
              title="Open School LAN Wi-Fi Panel"
            >
              <span className="h-2 w-2 rounded-full bg-[var(--accent-primary)]" />
              <Wifi className="h-3 w-3" />
              <span className="hidden xl:inline">
                School Wi-Fi · {lanHost.active_sessions.length} online
              </span>
              <span className="xl:hidden">{lanHost.active_sessions.length}</span>
            </button>
          )}

          {isLanClient && (
            <div className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-full border border-[var(--accent-primary)]/30 bg-[var(--bg-active)] px-2.5 text-[11px] font-medium text-[var(--accent-primary)]">
              <span className="h-2 w-2 rounded-full bg-[var(--accent-primary)]" />
              <span className="hidden max-w-[160px] truncate lg:inline">
                {organizationProfile?.school_name || lanClient?.school_name || "School Wi-Fi"}
                {lanClient?.host_ip ? ` (${lanClient.host_ip})` : ""}
              </span>
              <button
                type="button"
                onClick={async () => {
                  if (transportMode === "lan_desktop_client") {
                    await tauriApi.lanClientLogout().catch(() => {});
                  } else {
                    await tauriApi.browserLanLogout().catch(() => {});
                  }
                  disconnectLanClient();
                }}
                className="ml-1 rounded px-1.5 py-0.5 text-[10px] font-semibold text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                title="Disconnect from School Wi-Fi"
              >
                Disconnect
              </button>
            </div>
          )}

          {canViewEoms && (
            <button
              onClick={() => {
                setEomsActiveTab("audit");
                setActiveModule("eoms");
              }}
              className="hidden h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] sm:inline-flex"
              title="Open ISO 21001 Audit & Compliance Center"
            >
              <ShieldCheck className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              <span>Audit</span>
            </button>
          )}

          <div className="relative">
            <button
              type="button"
              aria-label="Language"
              aria-haspopup="listbox"
              aria-expanded={langMenuOpen}
              onClick={() => setLangMenuOpen((o) => !o)}
              className="inline-flex h-8 items-center gap-1 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] sm:gap-1.5 sm:px-2.5"
            >
              <span className="hidden md:inline">
                {SUPPORTED_LANGUAGES.find((l) => l.code === language)?.nativeName ?? language.toUpperCase()}
              </span>
              <span className="font-mono text-[11px] uppercase text-[var(--text-muted)] md:hidden">
                {language.toUpperCase()}
              </span>
              <ChevronDown
                className={`hidden h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform sm:inline ${
                  langMenuOpen ? "rotate-180" : ""
                }`}
              />
            </button>
            {langMenuOpen && (
              <>
                <div className="fixed inset-0 z-30" onClick={() => setLangMenuOpen(false)} />
                <div
                  role="listbox"
                  className="absolute end-0 z-40 mt-1.5 max-h-72 w-56 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                >
                  {SUPPORTED_LANGUAGES.map((l) => {
                    const isSelected = l.code === language;
                    return (
                      <button
                        key={l.code}
                        type="button"
                        role="option"
                        aria-selected={isSelected}
                        onClick={() => {
                          setLanguage(l.code);
                          setLangMenuOpen(false);
                        }}
                        className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                          isSelected
                            ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                            : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        }`}
                      >
                        <span className="truncate">
                          {l.nativeName}{" "}
                          <span className="text-[10px] text-[var(--text-muted)]">
                            ({l.code.toUpperCase()})
                          </span>
                        </span>
                        {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                      </button>
                    );
                  })}
                </div>
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => setStudyBotOpen(true)}
            className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)]/40 hover:bg-[var(--accent-subtle)] hover:text-[var(--accent-primary)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] sm:px-2.5"
            title="Offline Study & FAQ Bot"
            aria-label="Open Study Bot"
          >
            <Bot className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <span className="hidden sm:inline">Study Bot</span>
          </button>

          <button
            onClick={toggleTheme}
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title="Toggle Light / Dark Mode"
          >
            {theme === "light" ? <Moon className="h-4 w-4" /> : <Sun className="h-4 w-4" />}
          </button>

          {activeSession && (
            <div className="relative">
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={profileMenuOpen}
                onClick={() => setProfileMenuOpen((o) => !o)}
                className="inline-flex h-8 items-center gap-1 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] sm:gap-1.5 sm:px-2"
              >
                <span className="flex h-5 w-5 items-center justify-center rounded-full bg-[var(--accent-primary)] text-[9px] font-bold text-[var(--text-on-accent)]">
                  {getInitials(activeSession.display_name)}
                </span>
                <span className="hidden max-w-[110px] truncate md:inline">
                  {activeSession.display_name}
                </span>
                <span
                  className={`hidden rounded px-1.5 py-0.5 text-[10px] font-semibold lg:inline ${
                    activeSession.role === "principal"
                      ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                      : "bg-[var(--bg-hover)] text-[var(--text-secondary)]"
                  }`}
                >
                  {ROLE_META[activeSession.role]?.shortLabel ?? activeSession.role}
                </span>
                <ChevronDown className="hidden h-3 w-3 shrink-0 text-[var(--text-muted)] sm:inline" />
              </button>
              {profileMenuOpen && (
                <>
                  <div className="fixed inset-0 z-30" onClick={() => setProfileMenuOpen(false)} />
                  <div
                    role="menu"
                    className="absolute end-0 z-40 mt-1.5 w-56 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    <div className="border-b border-[var(--border-subtle)] px-2.5 py-2">
                      <div className="truncate text-xs font-semibold">
                        {activeSession.display_name}
                      </div>
                      <div className="text-[10px] text-[var(--text-muted)]">
                        {activeSession.designation || ROLE_META[activeSession.role]?.label}
                      </div>
                    </div>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={async () => {
                        setProfileMenuOpen(false);
                        if (isLanClient) {
                          if (transportMode === "lan_desktop_client") {
                            await tauriApi.lanClientLogout().catch(() => {});
                          } else {
                            await tauriApi.browserLanLogout().catch(() => {});
                          }
                          disconnectLanClient();
                          return;
                        }
                        await tauriApi.signOutProfile().catch(() => {});
                        setActiveSession(null);
                      }}
                      className="mt-1 flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    >
                      <UserCheck className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                      {isLanClient ? "Disconnect from School Wi-Fi" : "Switch Profile…"}
                    </button>
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setProfileMenuOpen(false);
                        setActiveModule("settings");
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    >
                      <Settings className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                      {settingsLabel}
                    </button>
                    {!isLanClient && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={async () => {
                          setProfileMenuOpen(false);
                          await tauriApi.lockVault().catch(() => {});
                          setActiveSession(null);
                          setVaultUnlocked(false);
                        }}
                        className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                      >
                        <LogOut className="h-3.5 w-3.5" />
                        {t("actions.lockVault")}
                      </button>
                    )}
                  </div>
                </>
              )}
            </div>
          )}

          {!isLanClient && (
            <button
              onClick={async () => {
                await tauriApi.lockVault().catch(() => {});
                setActiveSession(null);
                setVaultUnlocked(false);
              }}
              className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              title={t("actions.lockVault")}
            >
              <Lock className="h-4 w-4" />
            </button>
          )}
        </div>
      </header>

      {/* Main 2-column Body (tablet auto-collapses rail, phone uses drawer + bottom nav) */}
      <div className="relative flex min-h-0 flex-1">
        {/* Desktop (>= lg) & Tablet Icon Rail (md) */}
        <aside
          className={`hidden shrink-0 flex-col justify-between border-e border-[var(--border-subtle)] bg-[var(--bg-sidebar)] transition-[width] duration-200 md:flex ${
            isTablet || sidebarCollapsed ? "w-14 p-2" : "w-56 p-2.5"
          }`}
        >
          <nav className="space-y-3 overflow-y-auto pr-0.5">
            {sections.map((sec, idx) => (
              <div
                key={sec.title}
                className={idx > 0 ? "border-t border-[var(--border-subtle)] pt-3" : ""}
              >
                {!isTablet && !sidebarCollapsed && (
                  <div className="mb-1 px-2.5 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
                    {sec.title}
                  </div>
                )}
                <div className="space-y-0.5">
                  {sec.items.map((item) => {
                    const Icon = item.icon;
                    const active = activeModule === item.id;
                    const compact = isTablet || sidebarCollapsed;
                    return (
                      <button
                        key={item.id}
                        onClick={() => setActiveModule(item.id)}
                        onMouseEnter={() => prefetchModule(item.id)}
                        onFocus={() => prefetchModule(item.id)}
                        className={`flex w-full items-center rounded-[var(--radius-sm)] border-l-2 py-1.5 text-start text-[13px] transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
                          compact ? "justify-center px-0" : "gap-2.5 px-2.5"
                        } ${
                          active
                            ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                            : "border-transparent font-medium text-[var(--text-primary)]/80 hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                        }`}
                        title={compact ? item.label : undefined}
                      >
                        <Icon className="h-4 w-4 shrink-0" />
                        {!compact && <span className="truncate">{item.label}</span>}
                      </button>
                    );
                  })}
                </div>
              </div>
            ))}
          </nav>

          <div className="border-t border-[var(--border-subtle)] pt-2">
            <button
              onClick={() => setActiveModule("settings")}
              onMouseEnter={() => prefetchModule("settings")}
              onFocus={() => prefetchModule("settings")}
              title={isTablet || sidebarCollapsed ? settingsLabel : undefined}
              className={`flex w-full items-center rounded-[var(--radius-sm)] border-l-2 py-1.5 text-start text-[13px] transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
                isTablet || sidebarCollapsed ? "justify-center px-0" : "gap-2.5 px-2.5"
              } ${
                activeModule === "settings"
                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                  : "border-transparent font-medium text-[var(--text-primary)]/80 hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              <Settings className="h-4 w-4 shrink-0" />
              {!isTablet && !sidebarCollapsed && <span>{settingsLabel}</span>}
            </button>
          </div>
        </aside>

        {/* Tablet Overlay Drawer (opens over content without shifting layout) */}
        {isTablet && tabletRailExpanded && (
          <div className="fixed inset-0 z-40 hidden md:block lg:hidden">
            <div
              className="fixed inset-0 bg-black/35"
              onClick={() => setTabletRailExpanded(false)}
            />
            <aside className="fixed inset-y-0 left-0 z-50 flex w-64 flex-col justify-between border-e border-[var(--border-default)] bg-[var(--bg-sidebar)] p-3 shadow-xl">
              <div className="min-h-0 flex-1 overflow-y-auto">
                <div className="mb-3 flex items-center justify-between border-b border-[var(--border-subtle)] pb-2.5">
                  <div className="min-w-0">
                    <div className="truncate text-sm font-semibold">
                      {organizationProfile?.school_name || t("appName")}
                    </div>
                    {activeSession && (
                      <div className="text-[10px] text-[var(--text-muted)]">
                        {ROLE_META[activeSession.role]?.label ?? activeSession.role}
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={() => setTabletRailExpanded(false)}
                    className="touch-target inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] hover:bg-[var(--bg-hover)]"
                    aria-label="Close sidebar"
                  >
                    <X className="h-4 w-4" />
                  </button>
                </div>
                <nav className="space-y-3">
                  {sections.map((sec, idx) => (
                    <div
                      key={sec.title}
                      className={idx > 0 ? "border-t border-[var(--border-subtle)] pt-3" : ""}
                    >
                      <div className="mb-1 px-2.5 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
                        {sec.title}
                      </div>
                      <div className="space-y-0.5">
                        {sec.items.map((item) => {
                          const Icon = item.icon;
                          const active = activeModule === item.id;
                          return (
                            <button
                              key={item.id}
                              onClick={() => {
                                setActiveModule(item.id);
                                setTabletRailExpanded(false);
                              }}
                              className={`flex min-h-[40px] w-full items-center gap-2.5 rounded-[var(--radius-sm)] border-l-2 px-2.5 text-start text-[13px] ${
                                active
                                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                                  : "border-transparent font-medium text-[var(--text-primary)]/80 hover:bg-[var(--bg-hover)]"
                              }`}
                            >
                              <Icon className="h-4 w-4 shrink-0" />
                              <span className="truncate">{item.label}</span>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  ))}
                </nav>
              </div>
              <div className="border-t border-[var(--border-subtle)] pt-2">
                <button
                  onClick={() => {
                    setActiveModule("settings");
                    setTabletRailExpanded(false);
                  }}
                  className="flex min-h-[40px] w-full items-center gap-2.5 rounded-[var(--radius-sm)] px-2.5 text-start text-[13px] font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Settings className="h-4 w-4 shrink-0" />
                  <span>{settingsLabel}</span>
                </button>
              </div>
            </aside>
          </div>
        )}

        <main className="min-w-0 flex-1 overflow-y-auto p-3 pb-20 [scrollbar-gutter:stable] sm:p-4 sm:pb-20 md:p-5 md:pb-5 lg:p-6">
          <div className="mx-auto max-w-[1440px]">{children}</div>
        </main>
      </div>

      {/* Phone Slide-Over Mobile Drawer (< md) */}
      {mobileDrawerOpen && (
        <div className="fixed inset-0 z-50 md:hidden" role="dialog" aria-modal="true">
          <div
            className="fixed inset-0 bg-black/45"
            onClick={() => setMobileDrawerOpen(false)}
          />
          <aside className="fixed inset-y-0 left-0 z-50 flex w-[min(85vw,300px)] flex-col justify-between border-e border-[var(--border-default)] bg-[var(--bg-sidebar)] pb-[var(--safe-bottom)] pt-[var(--safe-top)] shadow-2xl">
            <div className="min-h-0 flex-1 overflow-y-auto p-3">
              <div className="mb-3 flex items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-3">
                <div className="min-w-0">
                  <div className="truncate text-sm font-bold tracking-tight">
                    {organizationProfile?.school_name || t("appName")}
                  </div>
                  {activeSession && (
                    <div className="mt-0.5 flex items-center gap-1.5">
                      <span className="truncate text-[11px] text-[var(--text-secondary)]">
                        {activeSession.display_name}
                      </span>
                      <span className="shrink-0 rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                        {ROLE_META[activeSession.role]?.shortLabel ?? activeSession.role}
                      </span>
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  onClick={() => setMobileDrawerOpen(false)}
                  aria-label="Close menu"
                  className="touch-target inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-[var(--radius-sm)] hover:bg-[var(--bg-hover)]"
                >
                  <X className="h-5 w-5" />
                </button>
              </div>
              <nav className="space-y-3">
                {sections.map((sec, idx) => (
                  <div
                    key={sec.title}
                    className={idx > 0 ? "border-t border-[var(--border-subtle)] pt-3" : ""}
                  >
                    <div className="mb-1 px-2.5 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
                      {sec.title}
                    </div>
                    <div className="space-y-0.5">
                      {sec.items.map((item) => {
                        const Icon = item.icon;
                        const active = activeModule === item.id;
                        return (
                          <button
                            key={item.id}
                            onClick={() => {
                              setActiveModule(item.id);
                              setMobileDrawerOpen(false);
                            }}
                            className={`flex min-h-[44px] w-full items-center gap-3 rounded-[var(--radius-sm)] border-l-2 px-3 text-start text-sm ${
                              active
                                ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                                : "border-transparent font-medium text-[var(--text-primary)]/85 hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            <Icon className="h-4 w-4 shrink-0" />
                            <span className="truncate">{item.label}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))}
              </nav>
            </div>
            <div className="border-t border-[var(--border-subtle)] p-2">
              <button
                onClick={() => {
                  setActiveModule("settings");
                  setMobileDrawerOpen(false);
                }}
                className={`flex min-h-[44px] w-full items-center gap-3 rounded-[var(--radius-sm)] px-3 text-start text-sm font-medium ${
                  activeModule === "settings"
                    ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "hover:bg-[var(--bg-hover)]"
                }`}
              >
                <Settings className="h-4 w-4 shrink-0" />
                <span>{settingsLabel}</span>
              </button>
            </div>
          </aside>
        </div>
      )}

      {/* Sticky Mobile Bottom Navigation Bar (5 role-aware tabs, clears iOS home indicator) */}
      <nav
        aria-label="Primary mobile navigation"
        className="fixed inset-x-0 bottom-0 z-30 flex border-t border-[var(--border-subtle)] bg-[var(--bg-sidebar)] pb-[var(--safe-bottom)] md:hidden"
      >
        {bottomNavItems.map((item) => {
          const Icon = item.icon;
          const active = activeModule === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => setActiveModule(item.id)}
              className={`flex min-h-[56px] flex-1 flex-col items-center justify-center gap-0.5 text-[10px] font-medium transition-colors ${
                active ? "text-[var(--accent-primary)]" : "text-[var(--text-secondary)]"
              }`}
            >
              <Icon className="h-5 w-5" />
              <span className="truncate">{item.label}</span>
            </button>
          );
        })}
        <button
          type="button"
          onClick={() => setMobileDrawerOpen(true)}
          className={`flex min-h-[56px] flex-1 flex-col items-center justify-center gap-0.5 text-[10px] font-medium transition-colors ${
            isMoreTabActive ? "text-[var(--accent-primary)]" : "text-[var(--text-secondary)]"
          }`}
        >
          <MoreHorizontal className="h-5 w-5" />
          <span>More</span>
        </button>
      </nav>

      {commandPaletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette />
        </Suspense>
      )}

      <StudyBotDrawer
        open={studyBotOpen}
        onClose={() => setStudyBotOpen(false)}
        onOpenDialResult={(entityType) => {
          if (entityType.includes("ncert")) setActiveModule("ncert-hub");
          else if (entityType === "exam_paper") setActiveModule("exam-prep");
          else if (entityType === "note") setActiveModule("prepare-notes");
          else if (entityType === "slide_deck") setActiveModule("slideshow");
          else if (entityType === "collection") setActiveModule("courses");
          setStudyBotOpen(false);
        }}
      />
    </div>
  );
};
