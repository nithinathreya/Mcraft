import { Suspense, lazy, useCallback, useEffect, useState } from "react";
import { Fingerprint, KeyRound, Lock, Loader2, Wifi } from "lucide-react";
import { AppShell } from "@/components/layout/AppShell";
import { StartupSplash, type StartupPhase } from "@/components/layout/StartupSplash";
import { DashboardView } from "@/modules/dashboard/DashboardView";
import { SetupWizard } from "@/modules/onboarding/SetupWizard";
import { ProfileSignInScreen } from "@/modules/onboarding/ProfileSignInScreen";
import { ForcePinChangeModal } from "@/modules/onboarding/ForcePinChangeModal";
import { LanConnectView } from "@/modules/auth/LanConnectView";
import { useAppStore } from "@/store/appStore";
import { canAccessModule } from "@/lib/rbac";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { BootstrapAuthState, UserProfilePublic } from "@/lib/types";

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
const StaffCollabView = lazy(() =>
  import("@/modules/staff-collab/StaffCollabView").then((m) => ({
    default: m.StaffCollabView,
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
const StemLabView = lazy(() =>
  import("@/modules/stem-lab/StemLabView").then((m) => ({ default: m.StemLabView }))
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
  const {
    activeModule,
    setActiveModule,
    vaultUnlocked,
    setVaultUnlocked,
    activeSession,
    setActiveSession,
    organizationProfile,
    setOrganizationProfile,
    setupCompleted,
    setSetupCompleted,
    needsLegacyMigration,
    setNeedsLegacyMigration,
    setRequireProfileLoginOnLaunch,
    transportMode,
    setTransportMode,
    lanClient,
  } = useAppStore();
  const [showLanConnect, setShowLanConnect] = useState(false);
  const [browserLanInfo, setBrowserLanInfo] = useState<{
    school_name: string;
    host_ip: string;
    port: number;
  } | null>(null);
  const urlParams =
    typeof window !== "undefined" ? new URLSearchParams(window.location.search) : null;
  const isPresenterWindow = urlParams?.get("presenter") === "1";
  const [checkingVault, setCheckingVault] = useState(isTauriRuntime());
  const [browserLanReady, setBrowserLanReady] = useState(isTauriRuntime());
  const [vaultInitialized, setVaultInitialized] = useState(true);
  const [vaultUseKeychain, setVaultUseKeychain] = useState(false);
  const [vaultTouchIdAvailable, setVaultTouchIdAvailable] = useState(false);
  const [authMethodPending, setAuthMethodPending] = useState<"biometric" | "passphrase" | null>(null);
  const [availableProfiles, setAvailableProfiles] = useState<UserProfilePublic[]>([]);
  const [passInput, setPassInput] = useState("");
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

  const applyBootstrapAuth = useCallback(
    (auth: BootstrapAuthState) => {
      setVaultInitialized(auth.vault_initialized);
      setVaultUnlocked(auth.vault_unlocked);
      setSetupCompleted(auth.setup_completed);
      setNeedsLegacyMigration(auth.needs_legacy_migration);
      setOrganizationProfile(auth.organization_profile);
      setActiveSession(auth.active_session);
      setAvailableProfiles(auth.available_profiles);
      setRequireProfileLoginOnLaunch(auth.require_profile_login_on_launch);
    },
    [
      setActiveSession,
      setNeedsLegacyMigration,
      setOrganizationProfile,
      setRequireProfileLoginOnLaunch,
      setSetupCompleted,
      setVaultUnlocked,
    ]
  );

  const refreshBootstrapAuth = useCallback(async () => {
    const auth = await tauriApi.getBootstrapAuthState();
    applyBootstrapAuth(auth);
  }, [applyBootstrapAuth]);

  useEffect(() => {
    if (isPresenterWindow) return;
    const minTimer = window.setTimeout(() => setMinSplashElapsed(true), 650);
    return () => window.clearTimeout(minTimer);
  }, [isPresenterWindow]);

  useEffect(() => {
    if (!isTauriRuntime()) {
      (async () => {
        const lanMode = await tauriApi.detectBrowserLanMode();
        if (lanMode) {
          setBrowserLanInfo({
            school_name: lanMode.school_name,
            host_ip: lanMode.host_ip,
            port: lanMode.port,
          });
          setTransportMode("lan_browser_client");
          setVaultInitialized(true);
          setVaultUnlocked(true);
          setSetupCompleted(true);
          const existing = await tauriApi.browserLanCheckSession();
          if (existing) {
            setOrganizationProfile({
              school_name: existing.school_name,
              institution_type: "school_k12",
              board_code: "CBSE",
              region_code: "CENTRAL",
              academic_calendar: "april_march",
              academic_year: "2026-2027",
              attendance_threshold: 75,
            });
            setActiveSession(existing.user);
          } else {
            setActiveSession(null);
          }
          setCheckingVault(false);
          setBrowserLanReady(true);
          return;
        }
        setBrowserLanReady(true);
        tauriApi
          .getBootstrapAuthState()
          .then(applyBootstrapAuth)
          .catch(() => {});
      })();
      return;
    }
    (async () => {
      try {
        const status = await tauriApi.autoUnlockVault();
        setVaultInitialized(status.initialized);
        setVaultUseKeychain(Boolean(status.use_keychain));
        setVaultTouchIdAvailable(Boolean(status.touch_id_available));
        if (status.unlocked) {
          setVaultUnlocked(true);
          const auth = await tauriApi.getBootstrapAuthState();
          applyBootstrapAuth(auth);
        }
      } catch (err) {
        setVaultError(err instanceof Error ? err.message : String(err));
      } finally {
        setCheckingVault(false);
      }
    })();
  }, [applyBootstrapAuth, setVaultUnlocked, setTransportMode, setOrganizationProfile, setActiveSession, setSetupCompleted]);

  // Sync OS Keychain unlock flag whenever the Vault Locked screen is visible (does not trigger a Keychain prompt)
  useEffect(() => {
    if (!isTauriRuntime() || !vaultInitialized || vaultUnlocked || lanClient?.connected) return;
    let cancelled = false;
    tauriApi
      .getVaultStatus()
      .then((status) => {
        if (!cancelled) {
          setVaultUseKeychain(Boolean(status.use_keychain));
          setVaultTouchIdAvailable(Boolean(status.touch_id_available));
        }
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [vaultInitialized, vaultUnlocked, lanClient?.connected]);

  // Refresh available profiles when user signs out to Profile Sign-In screen (local mode only)
  useEffect(() => {
    if (transportMode === "local_tauri" && vaultUnlocked && setupCompleted && !activeSession) {
      refreshBootstrapAuth().catch(() => {});
    }
  }, [transportMode, vaultUnlocked, setupCompleted, activeSession, refreshBootstrapAuth]);

  // Route guard: redirect away from forbidden modules
  useEffect(() => {
    if (activeSession && !canAccessModule(activeSession, activeModule)) {
      setActiveModule("dashboard");
    }
  }, [activeSession, activeModule, setActiveModule]);

  // Dismiss splash promptly for non-dashboard pre-workspace screens (fresh wizard, lock, profile picker)
  useEffect(() => {
    if (isPresenterWindow || splashDismissed) return;
    const needsGateScreen = !vaultUnlocked || !setupCompleted || !activeSession;
    if (!checkingVault && needsGateScreen && minSplashElapsed) {
      setSplashDismissed(true);
    }
  }, [
    isPresenterWindow,
    splashDismissed,
    checkingVault,
    vaultUnlocked,
    setupCompleted,
    activeSession,
    minSplashElapsed,
  ]);

  // Safety timeout so the startup splash can never hang on an unexpected dashboard error
  useEffect(() => {
    if (isPresenterWindow || splashDismissed || checkingVault || !vaultUnlocked) return;
    const safety = window.setTimeout(() => setDashboardReady(true), 2500);
    return () => window.clearTimeout(safety);
  }, [isPresenterWindow, splashDismissed, checkingVault, vaultUnlocked]);

  // Once unlocked, setup completed, signed in, and dashboard hydrated, animate bar to 100% and fade out
  useEffect(() => {
    if (
      isPresenterWindow ||
      splashDismissed ||
      checkingVault ||
      !vaultUnlocked ||
      !setupCompleted ||
      !activeSession
    ) {
      return;
    }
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
    setupCompleted,
    activeSession,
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

  const performVaultUnlock = async (passphrase?: string) => {
    setVaultError(null);
    setSubmitting(true);
    const normalized = passphrase && passphrase.trim().length > 0 ? passphrase : undefined;
    setAuthMethodPending(normalized ? "passphrase" : "biometric");
    try {
      const res = await tauriApi.unlockVault(normalized);
      if (res.unlocked) {
        setVaultUnlocked(true);
        setVaultUseKeychain(Boolean(res.use_keychain));
        setVaultTouchIdAvailable(Boolean(res.touch_id_available));
        setPassInput("");
        await refreshBootstrapAuth();
      }
    } catch (err: unknown) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: string }).message)
          : String(err);
      setVaultError(msg || "Failed to unlock vault");
    } finally {
      setSubmitting(false);
      setAuthMethodPending(null);
    }
  };

  const handleVaultSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    await performVaultUnlock(passInput);
  };

  const isMacClient = typeof navigator !== "undefined" && /Macintosh/i.test(navigator.userAgent);
  const keyringButtonLabel =
    isMacClient && vaultTouchIdAvailable
      ? "Unlock with Touch ID"
      : isMacClient
      ? "Unlock with Saved Key"
      : typeof navigator !== "undefined" && /Windows/i.test(navigator.userAgent)
      ? "Unlock with Windows Credential Manager"
      : "Unlock with OS Keyring";

  const renderContent = () => {
    if (isPresenterWindow) {
      if (!browserLanReady) {
        return (
          <div className="flex h-[100dvh] items-center justify-center bg-slate-950 text-xs text-slate-300">
            <Loader2 className="mr-2 h-4 w-4 animate-spin" />
            Connecting to School LAN…
          </div>
        );
      }
      return (
        <Suspense
          fallback={
            <div className="flex h-[100dvh] items-center justify-center bg-slate-950 text-xs text-slate-300">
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
      return <div className="h-[100dvh] w-full bg-[var(--bg-canvas)]" />;
    }

    // Zero-install Browser LAN Client mode (served from Host PC port 8421)
    if (transportMode === "lan_browser_client" && !activeSession) {
      return (
        <LanConnectView
          mode="browser_client"
          browserSchoolName={browserLanInfo?.school_name}
          browserHostIp={browserLanInfo?.host_ip}
          browserPort={browserLanInfo?.port}
          onConnected={(sess) => {
            setActiveSession(sess);
            setActiveModule("dashboard");
            setEnterRevealed(true);
          }}
        />
      );
    }

    // Teacher Desktop LAN Client Connect Flow (available before or after local vault init)
    if (showLanConnect && !lanClient?.connected) {
      return (
        <LanConnectView
          mode="desktop_client"
          onConnected={(sess, schoolName) => {
            setOrganizationProfile({
              school_name: schoolName,
              institution_type: "school_k12",
              board_code: "CBSE",
              region_code: "CENTRAL",
              academic_calendar: "april_march",
              academic_year: "2026-2027",
              attendance_threshold: 75,
            });
            setActiveSession(sess);
            setShowLanConnect(false);
            setActiveModule("dashboard");
            setEnterRevealed(true);
          }}
          onCancel={() => setShowLanConnect(false)}
        />
      );
    }

    if (!vaultInitialized && !lanClient?.connected) {
      return (
        <div className="relative">
          <SetupWizard
            mode="fresh"
            onOpenLanConnect={() => setShowLanConnect(true)}
            onVaultInitialized={() => {
              setVaultInitialized(true);
              setVaultUnlocked(true);
              setSetupCompleted(false);
            }}
            onCompleted={(auth) => {
              applyBootstrapAuth(auth);
              setActiveModule("dashboard");
              setEnterRevealed(true);
            }}
          />
          <button
            type="button"
            onClick={() => setShowLanConnect(true)}
            className="fixed bottom-5 right-5 z-40 inline-flex items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-3.5 py-2 text-xs font-semibold text-[var(--accent-primary)] shadow-[var(--shadow-md)] hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
          >
            <Wifi className="h-3.5 w-3.5" />
            Connect to School Wi-Fi (Teacher)
          </button>
        </div>
      );
    }

    if (!vaultUnlocked && !lanClient?.connected) {
      return (
        <div className="flex min-h-[100dvh] w-full items-center justify-center bg-[var(--bg-canvas)] p-3 sm:p-6">
          <div className="glass-panel w-full max-w-md rounded-[var(--radius-xl)] p-7 shadow-[var(--shadow-float)]">
            <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-[var(--bg-active)] text-[var(--accent-primary)]">
              <Lock className="h-5 w-5" />
            </div>
            <h1 className="mt-4 text-center text-lg font-semibold">MCraft Vault Locked</h1>
            <p className="mt-1 text-center text-xs text-[var(--text-secondary)]">
              SQLCipher AES-256 Encrypted Teacher Workspace • 100% Local
            </p>

            {vaultError && (
              <div className="mt-4 rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
                {vaultError}
              </div>
            )}

            {vaultUseKeychain && (
              <div className="mt-5 space-y-3">
                <button
                  type="button"
                  disabled={submitting}
                  onClick={() => performVaultUnlock(undefined)}
                  className="inline-flex w-full items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] py-2.5 text-sm font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
                >
                  {vaultTouchIdAvailable ? (
                    <Fingerprint className="h-4 w-4" />
                  ) : (
                    <KeyRound className="h-4 w-4" />
                  )}
                  {submitting && authMethodPending === "biometric"
                    ? vaultTouchIdAvailable
                      ? "Waiting for Touch ID…"
                      : "Fetching OS Key…"
                    : keyringButtonLabel}
                </button>
                <div className="flex items-center gap-2 text-[11px] text-[var(--text-muted)]">
                  <div className="h-px flex-1 bg-[var(--border-subtle)]" />
                  <span>or enter master passphrase</span>
                  <div className="h-px flex-1 bg-[var(--border-subtle)]" />
                </div>
              </div>
            )}

            <form
              onSubmit={handleVaultSubmit}
              className={vaultUseKeychain ? "mt-3 space-y-3" : "mt-5 space-y-3"}
            >
              <input
                type="password"
                value={passInput}
                onChange={(e) => setPassInput(e.target.value)}
                placeholder={
                  vaultUseKeychain
                    ? "Master Passphrase (or leave blank for OS Keychain)"
                    : "Enter Master Passphrase"
                }
                className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-2 text-sm focus:border-[var(--border-focus)] focus:outline-none"
              />

              <button
                type="submit"
                disabled={submitting}
                className={`w-full rounded-[var(--radius-md)] py-2 text-sm font-medium disabled:opacity-60 ${
                  vaultUseKeychain
                    ? "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                    : "bg-[var(--accent-primary)] text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
                }`}
              >
                {submitting ? "Opening Vault…" : "Unlock with Passphrase"}
              </button>
            </form>

            <div className="mt-3 border-t border-[var(--border-subtle)] pt-3 text-center">
              <button
                type="button"
                onClick={() => setShowLanConnect(true)}
                className="mb-3 inline-flex w-full items-center justify-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] py-2 text-xs font-semibold text-[var(--accent-primary)] hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
              >
                <Wifi className="h-3.5 w-3.5" />
                Connect to School Wi-Fi (Teacher)
              </button>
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
                          setSetupCompleted(false);
                          setActiveSession(null);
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
          </div>
        </div>
      );
    }

    if (!setupCompleted) {
      return (
        <SetupWizard
          mode="post_vault"
          initialOrg={organizationProfile}
          needsLegacyMigration={needsLegacyMigration}
          onCompleted={(auth) => {
            applyBootstrapAuth(auth);
            setActiveModule("dashboard");
            setEnterRevealed(true);
          }}
        />
      );
    }

    if (!activeSession) {
      return (
        <ProfileSignInScreen
          organization={organizationProfile}
          profiles={availableProfiles}
          onSignedIn={(sess) => {
            setActiveSession(sess);
            setActiveModule("dashboard");
            setEnterRevealed(true);
          }}
          onLockVault={async () => {
            await tauriApi.lockVault().catch(() => {});
            setActiveSession(null);
            setVaultUnlocked(false);
          }}
        />
      );
    }

    return (
      <>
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
        {activeSession.must_change_pin && (
          <ForcePinChangeModal
            session={activeSession}
            onUpdated={(next) => setActiveSession(next)}
          />
        )}
      </>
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
      case "staff-collab":
        return <StaffCollabView />;
      case "study-plan":
        return <StudyPlanView />;
      case "prepare-notes":
        return <PrepareNotesView />;
      case "mindmap":
        return <MindMapView />;
      case "stem-lab":
        return <StemLabView />;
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
