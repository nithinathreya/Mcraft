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
  Settings,
  Search,
  Sun,
  Moon,
  Lock,
  PanelLeftClose,
  PanelLeftOpen,
  ChevronDown,
  Check,
} from "lucide-react";
import { useAppStore, ModuleId } from "@/store/appStore";
import { SUPPORTED_LANGUAGES } from "@/i18n/languages";

const CommandPalette = lazy(() =>
  import("./CommandPalette").then((m) => ({ default: m.CommandPalette }))
);

const MODULE_PREFETCHERS: Partial<Record<ModuleId, () => Promise<unknown>>> = {
  courses: () => import("@/modules/courses/CoursesView"),
  attendance: () => import("@/modules/attendance/AttendanceView"),
  timetable: () => import("@/modules/timetable/TimetableView"),
  calendar: () => import("@/modules/calendar/AcademicCalendarView"),
  "study-plan": () => import("@/modules/study-plan/StudyPlanView"),
  "prepare-notes": () => import("@/modules/prepare-notes/PrepareNotesView"),
  mindmap: () => import("@/modules/mindmap/MindMapView"),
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
  } = useAppStore();
  const [langMenuOpen, setLangMenuOpen] = useState(false);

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

  const sections: {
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
      ],
    },
    {
      title: t("sections.curriculum"),
      items: [
        { id: "study-plan", label: t("nav.studyPlan"), icon: BookOpenText },
        { id: "prepare-notes", label: t("nav.prepareNotes", "Prepare Notes"), icon: NotebookPen },
        { id: "mindmap", label: t("nav.mindmap"), icon: Network },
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

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      {/* 48px Custom Drag Titlebar (pl-20 clears macOS traffic-light buttons) */}
      <header
        data-tauri-drag-region
        className="flex h-12 shrink-0 items-center justify-between gap-3 border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] pl-20 pr-3"
      >
        <div className="flex shrink-0 items-center gap-2">
          <button
            onClick={toggleSidebar}
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title="Toggle Sidebar (⌘\)"
          >
            {sidebarCollapsed ? (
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
          </div>
        </div>

        {/* Center Command Palette Trigger */}
        <button
          onClick={() => setCommandPaletteOpen(true)}
          className="flex h-8 min-w-[120px] max-w-[260px] flex-1 items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs text-[var(--text-muted)] transition-colors duration-150 hover:border-[var(--border-strong)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
        >
          <span className="flex min-w-0 items-center gap-2 truncate">
            <Search className="h-3.5 w-3.5 shrink-0" />
            <span className="truncate">
              {t("searchPlaceholder").replace(/\s*\(⌘K\)/i, "")}
            </span>
          </span>
          <kbd className="ml-2 hidden shrink-0 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-muted)] sm:inline">
            ⌘K
          </kbd>
        </button>

        {/* Right Controls: Audit, Language (22+ English), Theme, Lock */}
        <div className="flex shrink-0 items-center gap-1.5">
          <button
            onClick={() => {
              setEomsActiveTab("audit");
              setActiveModule("eoms");
            }}
            className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title="Open ISO 21001 Audit & Compliance Center"
          >
            <ShieldCheck className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            <span className="hidden sm:inline">Audit</span>
          </button>

          <div className="relative">
            <button
              type="button"
              aria-label="Language"
              aria-haspopup="listbox"
              aria-expanded={langMenuOpen}
              onClick={() => setLangMenuOpen((o) => !o)}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span className="hidden md:inline">
                {SUPPORTED_LANGUAGES.find((l) => l.code === language)?.nativeName ?? language.toUpperCase()}
              </span>
              <span className="font-mono text-[11px] uppercase text-[var(--text-muted)] md:hidden">
                {language.toUpperCase()}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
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
            onClick={toggleTheme}
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title="Toggle Light / Dark Mode"
          >
            {theme === "light" ? <Moon className="h-4 w-4" /> : <Sun className="h-4 w-4" />}
          </button>

          <button
            onClick={() => setVaultUnlocked(false)}
            className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            title={t("actions.lockVault")}
          >
            <Lock className="h-4 w-4" />
          </button>
        </div>
      </header>

      {/* Main 2-column Desktop Body */}
      <div className="flex min-h-0 flex-1">
        <aside
          className={`flex shrink-0 flex-col justify-between border-e border-[var(--border-subtle)] bg-[var(--bg-sidebar)] transition-all duration-200 ${
            sidebarCollapsed ? "w-14 p-2" : "w-56 p-2.5"
          }`}
        >
          <nav className="space-y-3 overflow-y-auto pr-0.5">
            {sections.map((sec, idx) => (
              <div
                key={sec.title}
                className={idx > 0 ? "border-t border-[var(--border-subtle)] pt-3" : ""}
              >
                {!sidebarCollapsed && (
                  <div className="mb-1 px-2.5 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
                    {sec.title}
                  </div>
                )}
                <div className="space-y-0.5">
                  {sec.items.map((item) => {
                    const Icon = item.icon;
                    const active = activeModule === item.id;
                    return (
                      <button
                        key={item.id}
                        onClick={() => setActiveModule(item.id)}
                        onMouseEnter={() => prefetchModule(item.id)}
                        onFocus={() => prefetchModule(item.id)}
                        className={`flex w-full items-center rounded-[var(--radius-sm)] border-l-2 py-1.5 text-start text-[13px] transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
                          sidebarCollapsed ? "justify-center px-0" : "gap-2.5 px-2.5"
                        } ${
                          active
                            ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                            : "border-transparent font-medium text-[var(--text-primary)]/80 hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                        }`}
                        title={sidebarCollapsed ? item.label : undefined}
                      >
                        <Icon className="h-4 w-4 shrink-0" />
                        {!sidebarCollapsed && <span className="truncate">{item.label}</span>}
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
              title={sidebarCollapsed ? t("nav.settings") : undefined}
              className={`flex w-full items-center rounded-[var(--radius-sm)] border-l-2 py-1.5 text-start text-[13px] transition-colors duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
                sidebarCollapsed ? "justify-center px-0" : "gap-2.5 px-2.5"
              } ${
                activeModule === "settings"
                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                  : "border-transparent font-medium text-[var(--text-primary)]/80 hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
              }`}
            >
              <Settings className="h-4 w-4 shrink-0" />
              {!sidebarCollapsed && <span>{t("nav.settings")}</span>}
            </button>
          </div>
        </aside>

        <main className="min-w-0 flex-1 overflow-y-auto p-6">
          <div className="mx-auto max-w-[1440px]">{children}</div>
        </main>
      </div>

      {commandPaletteOpen && (
        <Suspense fallback={null}>
          <CommandPalette />
        </Suspense>
      )}
    </div>
  );
};
