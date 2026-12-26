import { Suspense, lazy, useCallback, useEffect, useState } from "react";
import { Lock, ShieldCheck, Loader2 } from "lucide-react";
import { AppShell } from "@/components/layout/AppShell";
import { StartupSplash, type StartupPhase } from "@/components/layout/StartupSplash";
import { DashboardView } from "@/modules/dashboard/DashboardView";
import { useAppStore } from "@/store/appStore";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";

const CoursesView = lazy(() =>
  import("@/modules/courses/CoursesView").then((m) => ({ default: m.CoursesView }))
);
const AttendanceView = lazy(() =>
  import("@/modules/attendance/AttendanceView").then((m) => ({ default: m.AttendanceView }))
);
const TimetableView = lazy(() =>
  import("@/modules/timetable/TimetableView").then((m) => ({ default: m.TimetableView }))
);
const AcademicCalendarView = lazy(() =>
  import("@/modules/calendar/AcademicCalendarView").then((m) => ({
    default: m.AcademicCalendarView,
  }))
);
const StudyPlanView = lazy(() =>
  import("@/modules/study-plan/StudyPlanView").then((m) => ({ default: m.StudyPlanView }))
);
const PrepareNotesView = lazy(() =>
  import("@/modules/prepare-notes/PrepareNotesView").then((m) => ({ default: m.PrepareNotesView }))
);
const MindMapView = lazy(() =>
  import("@/modules/mindmap/MindMapView").then((m) => ({ default: m.MindMapView }))
);
const SlideStudioView = lazy(() =>
  import("@/modules/slideshow/SlideStudioView").then((m) => ({ default: m.SlideStudioView }))
);
const PresenterViewWindow = lazy(() =>
  import("@/modules/slideshow/PresenterViewWindow").then((m) => ({ default: m.PresenterViewWindow }))
);
const NcertHubView = lazy(() =>
  import("@/modules/ncert-hub/NcertHubView").then((m) => ({ default: m.NcertHubView }))
);
const ExamPrepStudioView = lazy(() =>
  import("@/modules/exam-prep/ExamPrepStudioView").then((m) => ({ default: m.ExamPrepStudioView }))
);
const NewsFeedView = lazy(() =>
  import("@/modules/news-feed/NewsFeedView").then((m) => ({ default: m.NewsFeedView }))
);
const TestsView = lazy(() =>
  import("@/modules/tests/TestsView").then((m) => ({ default: m.TestsView }))
);
const OcrGradingView = lazy(() =>
  import("@/modules/ocr-grading/OcrGradingView").then((m) => ({ default: m.OcrGradingView }))
);
const CustomReportBuilderView = lazy(() =>
  import("@/modules/reports/CustomReportBuilderView").then((m) => ({
    default: m.CustomReportBuilderView,
  }))
);
const EomsQualityHubView = lazy(() =>
  import("@/modules/eoms/EomsQualityHubView").then((m) => ({
    default: m.EomsQualityHubView,
  }))
);
const SettingsView = lazy(() =>
  import("@/modules/settings/SettingsView").then((m) => ({ default: m.SettingsView }))
);

export default function App() {
  const { activeModule, vaultUnlocked, setVaultUnlocked } = useAppStore();
  const urlParams =
    typeof window !== "undefined" ? new URLSearchParams(window.location.search) : null;
  const isPresenterWindow = urlParams?.get("presenter") === "1";
  const [checkingVault, setCheckingVault] = useState(isTauriRuntime());
  const [vaultInitialized, setVaultInitialized] = useState(true);
  const [passInput, setPassInput] = useState("");
  const [useKeychain, setUseKeychain] = useState(true);
  const [vaultError, setVaultError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const [dashboardReady, setDashboardReady] = useState(false);
  const [minSplashElapsed, setMinSplashElapsed] = useState(isPresenterWindow);
  const [splashReadyToExit, setSplashReadyToExit] = useState(isPresenterWindow);
  const [splashDismissed, setSplashDismissed] = useState(isPresenterWindow);
  const [enterRevealed, setEnterRevealed] = useState(isPresenterWindow);

  const handleDashboardReady = useCallback(() => {
    setDashboardReady(true);
  }, []);

  useEffect(() => {
    if (isPresenterWindow) return;
    const minTimer = window.setTimeout(() => setMinSplashElapsed(true), 650);
    return () => window.clearTimeout(minTimer);
  }, [isPresenterWindow]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    (async () => {
      try {
        const status = await tauriApi.autoUnlockVault();
        setVaultInitialized(status.initialized);
        if (status.unlocked) {
          setVaultUnlocked(true);
        }
      } catch (err) {
        setVaultError(err instanceof Error ? err.message : String(err));
      } finally {
        setCheckingVault(false);
      }
    })();
  }, [setVaultUnlocked]);

  // If the vault needs manual unlock after checking, smoothly reveal the lock screen
  useEffect(() => {
    if (isPresenterWindow || splashDismissed) return;
    if (!checkingVault && !vaultUnlocked && minSplashElapsed) {
      setSplashDismissed(true);
    }
  }, [isPresenterWindow, splashDismissed, checkingVault, vaultUnlocked, minSplashElapsed]);

  // Safety timeout so the startup splash can never hang on an unexpected dashboard error
  useEffect(() => {
    if (isPresenterWindow || splashDismissed || checkingVault || !vaultUnlocked) return;
    const safety = window.setTimeout(() => setDashboardReady(true), 2500);
    return () => window.clearTimeout(safety);
  }, [isPresenterWindow, splashDismissed, checkingVault, vaultUnlocked]);

  // Once vault is unlocked and dashboard is hydrated (and minimum display elapsed), animate bar to 100% and fade out
  useEffect(() => {
    if (isPresenterWindow || splashDismissed || checkingVault || !vaultUnlocked) return;
    if (!minSplashElapsed) return;
    if (!dashboardReady && activeModule === "dashboard") return;
    setSplashReadyToExit(true);
    const exitTimer = window.setTimeout(() => {
      setSplashDismissed(true);
      setEnterRevealed(true);
    }, 180);
    return () => window.clearTimeout(exitTimer);
  }, [
    isPresenterWindow,
    splashDismissed,
    checkingVault,
    vaultUnlocked,
    minSplashElapsed,
    dashboardReady,
    activeModule,
  ]);

  const splashPhase: StartupPhase = checkingVault
    ? "vault"
    : splashReadyToExit
    ? "ready"
    : vaultUnlocked
    ? "workspace"
    : "booting";
  const splashVisible = !isPresenterWindow && !splashDismissed;

  const handleVaultSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setVaultError(null);
    setSubmitting(true);
    try {
      if (!vaultInitialized) {
        if (passInput.length < 8) {
          setVaultError("Master passphrase must be at least 8 characters.");
          setSubmitting(false);
          return;
        }
        const res = await tauriApi.initVault(passInput, useKeychain);
        if (res.unlocked) {
          setVaultInitialized(true);
          setVaultUnlocked(true);
          setPassInput("");
        }
      } else {
        const res = await tauriApi.unlockVault(passInput || undefined);
        if (res.unlocked) {
          setVaultUnlocked(true);
          setPassInput("");
        }
      }
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: string }).message)
          : String(err);
      setVaultError(msg || "Failed to unlock vault");
    } finally {
      setSubmitting(false);
    }
  };

  const handleQuickStart = async () => {
    setVaultError(null);
    setSubmitting(true);
    try {
      const res = await tauriApi.initVault("mcraft-local-vault", true);
      if (res.unlocked) {
        setVaultInitialized(true);
        setVaultUnlocked(true);
      }
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: string }).message)
          : String(err);
      setVaultError(msg);
    } finally {
      setSubmitting(false);
    }
  };

  const renderContent = () => {
    if (isPresenterWindow) {
      return (
        <Suspense
          fallback={
            <div className="flex h-screen items-center justify-center bg-slate-950 text-xs text-slate-300">
              <Loader2 className="mr-2 h-4 w-4 animate-spin" />
              Launching Presenter View…
            </div>
          }
        >
          <PresenterViewWindow
            deckId={urlParams?.get("deck") ?? ""}
            initialSlide={Number(urlParams?.get("slide") ?? "0") || 0}
          />
        </Suspense>
      );
    }

    if (checkingVault) {
      return <div className="h-screen w-screen bg-[var(--bg-canvas)]" />;
    }

    if (!vaultUnlocked) {
      return (
        <div className="flex min-h-screen items-center justify-center bg-[var(--bg-canvas)] p-6">
          <div className="glass-panel w-full max-w-md rounded-[var(--radius-xl)] p-7 shadow-[var(--shadow-float)]">
            <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-[var(--bg-active)] text-[var(--accent-primary)]">
              {vaultInitialized ? <Lock className="h-5 w-5" /> : <ShieldCheck className="h-5 w-5" />}
            </div>
            <h1 className="mt-4 text-center text-lg font-semibold">
              {vaultInitialized ? "MCraft Vault Locked" : "Create MCraft Encrypted Vault"}
            </h1>
            <p className="mt-1 text-center text-xs text-[var(--text-secondary)]">
              SQLCipher AES-256 Encrypted Teacher Workspace • 100% Local
            </p>

            {vaultError && (
              <div className="mt-4 rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
                {vaultError}
              </div>
            )}

            <form onSubmit={handleVaultSubmit} className="mt-5 space-y-3">
              <input
                type="password"
                value={passInput}
                onChange={(e) => setPassInput(e.target.value)}
                placeholder={
                  vaultInitialized
                    ? "Enter Master Passphrase"
                    : "Create Master Passphrase (min 8 chars)"
                }
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2 text-sm focus:border-[var(--border-focus)] focus:outline-none"
              />

              {!vaultInitialized && (
                <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
                  <input
                    type="checkbox"
                    checked={useKeychain}
                    onChange={(e) => setUseKeychain(e.target.checked)}
                  />
                  Remember key in macOS Keychain for 1-click unlock
                </label>
              )}

              <button
                type="submit"
                disabled={submitting}
                className="w-full rounded-[var(--radius-md)] bg-[var(--accent-primary)] py-2 text-sm font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
              >
                {submitting
                  ? "Opening Vault…"
                  : vaultInitialized
                  ? "Unlock Vault"
                  : "Initialize & Open Vault"}
              </button>
            </form>

            {!vaultInitialized ? (
              <div className="mt-3 border-t border-[var(--border-subtle)] pt-3">
                <button
                  type="button"
                  disabled={submitting}
                  onClick={handleQuickStart}
                  className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] py-2 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  Quick Start (Auto-Setup with OS Keychain)
                </button>
              </div>
            ) : (
              <div className="mt-3 border-t border-[var(--border-subtle)] pt-3 text-center">
                {!confirmReset ? (
                  <button
                    type="button"
                    disabled={submitting}
                    onClick={() => setConfirmReset(true)}
                    className="text-xs text-[var(--text-secondary)] underline hover:text-[var(--text-primary)]"
                  >
                    Forgot passphrase or Keychain changed? Reset Local Vault
                  </button>
                ) : (
                  <div className="space-y-2 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-2.5 text-left">
                    <p className="text-xs text-[var(--status-danger)]">
                      This clears the local encrypted vault database so you can start fresh.
                    </p>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        disabled={submitting}
                        onClick={async () => {
                          setSubmitting(true);
                          setVaultError(null);
                          try {
                            await tauriApi.resetVault();
                            setVaultInitialized(false);
                            setConfirmReset(false);
                            setPassInput("");
                          } catch (err) {
                            setVaultError(err instanceof Error ? err.message : String(err));
                          } finally {
                            setSubmitting(false);
                          }
                        }}
                        className="flex-1 rounded-[var(--radius-sm)] bg-[var(--status-danger)] px-2.5 py-1.5 text-xs font-medium text-white hover:opacity-90"
                      >
                        Confirm Reset
                      </button>
                      <button
                        type="button"
                        disabled={submitting}
                        onClick={() => setConfirmReset(false)}
                        className="flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      );
    }

    return (
      <AppShell>
        <div className={enterRevealed && activeModule === "dashboard" ? "mcraft-dashboard-enter" : ""}>
          <Suspense
            fallback={
              <div className="flex h-64 items-center justify-center text-xs text-[var(--text-secondary)]">
                <Loader2 className="mr-2 h-4 w-4 animate-spin text-[var(--accent-primary)]" />
                Loading module…
              </div>
            }
          >
            {renderModule()}
          </Suspense>
        </div>
      </AppShell>
    );
  };

  const renderModule = () => {
    switch (activeModule) {
      case "dashboard":
        return <DashboardView onReady={handleDashboardReady} />;
      case "courses":
        return <CoursesView />;
      case "attendance":
        return <AttendanceView />;
      case "timetable":
        return <TimetableView />;
      case "calendar":
        return <AcademicCalendarView />;
      case "study-plan":
        return <StudyPlanView />;
      case "prepare-notes":
        return <PrepareNotesView />;
      case "mindmap":
        return <MindMapView />;
      case "slideshow":
        return <SlideStudioView />;
      case "ncert-hub":
        return <NcertHubView />;
      case "exam-prep":
        return <ExamPrepStudioView />;
      case "news-feed":
        return <NewsFeedView />;
      case "tests":
        return <TestsView />;
      case "ocr-grading":
        return <OcrGradingView />;
      case "reports":
        return <CustomReportBuilderView />;
      case "eoms":
        return <EomsQualityHubView />;
      case "settings":
        return <SettingsView />;
      default:
        return <DashboardView onReady={handleDashboardReady} />;
    }
  };

  return (
    <>
      {renderContent()}
      {!isPresenterWindow && <StartupSplash visible={splashVisible} phase={splashPhase} />}
    </>
  );
}
