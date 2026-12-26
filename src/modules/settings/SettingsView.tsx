import React, { useCallback, useEffect, useState } from "react";
import {
  ShieldCheck,
  Lock,
  Globe,
  Sun,
  Moon,
  Cpu,
  Save,
  ChevronDown,
  Check,
  ScanEye,
  Download,
  RefreshCw,
  Trash2,
  Loader2,
  CheckCircle2,
  AlertCircle,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { useAppStore } from "@/store/appStore";
import { SUPPORTED_LANGUAGES } from "@/i18n/languages";
import { tauriApi, isTauriRuntime } from "@/lib/tauriApi";
import type { AiSettings, AuditEntry } from "@/lib/types";
import type { MirageRuntimeStatus } from "@/components/pdf/mirageTypes";
import { RbacAndRolloverPanel } from "./RbacAndRolloverPanel";
import { BackupAndDpdpPanel } from "./BackupAndDpdpPanel";

interface SchoolProfile {
  schoolName: string;
  boardCode: string;
  academicCalendar: "april_march" | "june_april";
  attendanceThreshold: number;
}

export const SettingsView: React.FC = () => {
  const { theme, toggleTheme, language, setLanguage, setVaultUnlocked } = useAppStore();
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);

  const [profile, setProfile] = useState<SchoolProfile>({
    schoolName: "MCraft Demo Vidyalaya",
    boardCode: "CBSE",
    academicCalendar: "april_march",
    attendanceThreshold: 75,
  });

  const [aiSettings, setAiSettings] = useState<AiSettings>({
    enabled: false,
    provider: "ollama_local",
    ollama_endpoint: "http://127.0.0.1:11434",
    model_name: "llama3.2",
    enabled_class_ids: [],
  });

  const [auditLogs, setAuditLogs] = useState<AuditEntry[]>([]);
  const [backupMsg, setBackupMsg] = useState<string | null>(null);
  const [openMenu, setOpenMenu] = useState<"calendar" | "language" | null>(null);

  const [mirageStatus, setMirageStatus] = useState<MirageRuntimeStatus | null>(null);
  const [mirageInstalling, setMirageInstalling] = useState(false);
  const [mirageChecking, setMirageChecking] = useState(false);
  const [mirageProgress, setMirageProgress] = useState<{ message: string; percent: number } | null>(null);
  const [mirageMsg, setMirageMsg] = useState<{ kind: "success" | "error"; text: string } | null>(null);

  const refreshMirageStatus = useCallback(async () => {
    setMirageChecking(true);
    try {
      const status = await tauriApi.checkMirageOcrStatus();
      setMirageStatus(status);
    } catch {
      setMirageStatus({
        mirage_available: false,
        model_cached: false,
        telemetry_disabled: true,
      });
    } finally {
      setMirageChecking(false);
    }
  }, []);

  const hydrate = useCallback(async () => {
    const [prof, ai, logs] = await Promise.all([
      tauriApi.getAppSetting<SchoolProfile>("school_profile"),
      tauriApi.getAiSettings(),
      tauriApi.getAuditLogs(15),
    ]);
    if (prof) setProfile(prof);
    if (ai) setAiSettings(ai);
    setAuditLogs(logs);
  }, []);

  useEffect(() => {
    hydrate();
    refreshMirageStatus();
  }, [hydrate, refreshMirageStatus]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{ stage: string; message: string; percent: number }>(
          "mirage-ocr:install-progress",
          (evt) => {
            setMirageProgress({
              message: evt.payload.message,
              percent: evt.payload.percent,
            });
          }
        )
      )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleInstallMirage = async () => {
    setMirageInstalling(true);
    setMirageMsg(null);
    setMirageProgress({ message: "Preparing local Mirage environment…", percent: 5 });
    try {
      const status = await tauriApi.installMirageVisionModel();
      setMirageStatus(status);
      setMirageProgress(null);
      if (status.mirage_available && status.pdftoppm_available !== false) {
        setMirageMsg({
          kind: "success",
          text: status.model_cached
            ? `Mirage Vision Model & Poppler (pdftoppm) ready${status.model_size_mb ? ` (${status.model_size_mb} MB)` : ""} — offline with telemetry disabled.`
            : "cactus-compute & Poppler installed. The Mirage model will finish caching on first OCR use.",
        });
      } else if (status.mirage_available && status.pdftoppm_available === false) {
        setMirageMsg({
          kind: "error",
          text: "Mirage installed, but pdftoppm (Poppler) is still missing. Install Poppler (macOS: `brew install poppler`, Windows: `winget install oschwartz10612.Poppler`, Linux: `sudo apt install poppler-utils`) for PDF page rendering.",
        });
      } else {
        setMirageMsg({
          kind: "error",
          text: "Installation completed, but Mirage runtime was not detected. Click Refresh to re-check.",
        });
      }
    } catch (err) {
      setMirageProgress(null);
      setMirageMsg({
        kind: "error",
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setMirageInstalling(false);
    }
  };

  const handleClearMirageCache = async () => {
    try {
      const removed = await tauriApi.clearMirageOcrCache();
      setMirageMsg({
        kind: "success",
        text: `Cleared ${removed} cached Mirage OCR page${removed === 1 ? "" : "s"}.`,
      });
    } catch (err) {
      setMirageMsg({
        kind: "error",
        text: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const handleSaveAll = async () => {
    setSaveStatus("saving");
    try {
      await Promise.all([
        tauriApi.setAppSetting("school_profile", profile),
        tauriApi.setAppSetting("ui_preferences", { theme, language }),
        tauriApi.updateAiSettings(aiSettings),
      ]);
      setSaveStatus("saved");
      setLastSavedAt(new Date());
    } catch {
      setSaveStatus("error");
    }
  };

  const handleLanguageChange = async (code: string) => {
    setLanguage(code);
    await tauriApi.setAppSetting("ui_preferences", { theme, language: code });
  };

  const handleThemeToggle = async () => {
    const nextTheme = theme === "light" ? "dark" : "light";
    toggleTheme();
    await tauriApi.setAppSetting("ui_preferences", { theme: nextTheme, language });
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2.5 shadow-sm sm:flex-row sm:items-center sm:justify-between">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <h1 className="truncate whitespace-nowrap text-base font-semibold tracking-tight">
              Settings &amp; Security Vault
            </h1>
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} onRetry={handleSaveAll} />
          </div>
          <p className="hidden truncate text-[11px] text-[var(--text-secondary)] md:block">
            School profile • Encryption vault • 22 Indian languages • Local AI
          </p>
        </div>
        <button
          onClick={handleSaveAll}
          className="inline-flex h-8 shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
        >
          <Save className="h-3.5 w-3.5" /> Save Settings
        </button>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <SurfaceCard className="space-y-3.5 p-4">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <ShieldCheck className="h-4 w-4 text-[var(--status-success)]" />
            School Profile &amp; Security Vault
          </div>

          <div className="space-y-2.5 text-xs">
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                School / Institution Name
              </span>
              <input
                value={profile.schoolName}
                onChange={(e) => {
                  setProfile({ ...profile, schoolName: e.target.value });
                  setSaveStatus("unsaved");
                }}
                placeholder="School / Institution Name"
                className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium"
              />
            </label>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <div className="space-y-1">
                <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Academic Calendar
                </span>
                <div className="relative">
                  <button
                    type="button"
                    aria-label="Academic Calendar"
                    aria-haspopup="listbox"
                    aria-expanded={openMenu === "calendar"}
                    onClick={() => setOpenMenu(openMenu === "calendar" ? null : "calendar")}
                    className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
                  >
                    <span className="truncate">
                      {profile.academicCalendar === "april_march"
                        ? "April – March (CBSE/CISCE)"
                        : "June – April (State Boards)"}
                    </span>
                    <ChevronDown
                      className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                        openMenu === "calendar" ? "rotate-180" : ""
                      }`}
                    />
                  </button>
                  {openMenu === "calendar" && (
                    <>
                      <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                      <div
                        role="listbox"
                        className="absolute start-0 z-30 mt-1.5 w-full min-w-[210px] rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                      >
                        {(
                          [
                            ["april_march", "April – March (CBSE/CISCE)"],
                            ["june_april", "June – April (State Boards)"],
                          ] as const
                        ).map(([val, label]) => (
                          <button
                            key={val}
                            type="button"
                            role="option"
                            aria-selected={profile.academicCalendar === val}
                            onClick={() => {
                              setProfile({ ...profile, academicCalendar: val });
                              setSaveStatus("unsaved");
                              setOpenMenu(null);
                            }}
                            className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                              profile.academicCalendar === val
                                ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                                : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            <span>{label}</span>
                            {profile.academicCalendar === val && (
                              <Check className="h-3.5 w-3.5 shrink-0" />
                            )}
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                </div>
              </div>
              <label className="block space-y-1">
                <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Min Attendance (%)
                </span>
                <input
                  type="number"
                  min={50}
                  max={95}
                  value={profile.attendanceThreshold}
                  onChange={(e) => {
                    setProfile({ ...profile, attendanceThreshold: Number(e.target.value) });
                    setSaveStatus("unsaved");
                  }}
                  className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium tabular-nums"
                  title="Attendance Alert Threshold %"
                />
              </label>
            </div>
          </div>

          <div className="flex flex-wrap gap-2 pt-1">
            <button
              onClick={async () => {
                await tauriApi.lockVault();
                setVaultUnlocked(false);
              }}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              <Lock className="h-3.5 w-3.5" /> Lock Vault Now
            </button>
            <button
              onClick={async () => {
                const path = await tauriApi.exportEncryptedBackup(
                  `mcraft_backup_${new Date().toISOString().slice(0, 10)}.db`
                );
                setBackupMsg(`Encrypted backup saved: ${path}`);
              }}
              className="inline-flex h-8 items-center rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              Create Encrypted Backup
            </button>
          </div>
          {backupMsg && <p className="text-xs text-[var(--status-success)]">{backupMsg}</p>}
        </SurfaceCard>

        <SurfaceCard className="space-y-3.5 p-4">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Globe className="h-4 w-4 text-[var(--accent-primary)]" />
            Appearance &amp; Languages
          </div>

          <div className="flex items-center justify-between gap-2">
            <span className="text-xs font-medium text-[var(--text-secondary)]">Classroom Theme</span>
            <button
              onClick={handleThemeToggle}
              className="inline-flex h-8 items-center gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              {theme === "light" ? (
                <>
                  <Sun className="h-3.5 w-3.5" /> Daylight Paper (Light)
                </>
              ) : (
                <>
                  <Moon className="h-3.5 w-3.5" /> Chalkboard Slate (Dark)
                </>
              )}
            </button>
          </div>

          <div className="space-y-1">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Interface Language (English + 22 Indian Languages)
            </span>
            <div className="relative">
              <button
                type="button"
                aria-label="Interface Language"
                aria-haspopup="listbox"
                aria-expanded={openMenu === "language"}
                onClick={() => setOpenMenu(openMenu === "language" ? null : "language")}
                className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span className="truncate">
                  {(() => {
                    const lang = SUPPORTED_LANGUAGES.find((l) => l.code === language);
                    return lang
                      ? `${lang.name} — ${lang.nativeName} (${lang.script}${lang.rtl ? ", RTL" : ""})`
                      : language;
                  })()}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    openMenu === "language" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {openMenu === "language" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-64 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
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
                            handleLanguageChange(l.code);
                            setOpenMenu(null);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">
                            {l.name} — {l.nativeName} ({l.script}
                            {l.rtl ? ", RTL" : ""})
                          </span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })}
                  </div>
                </>
              )}
            </div>
          </div>
        </SurfaceCard>

        <SurfaceCard className="space-y-3 p-4 lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 text-sm font-semibold">
              <Cpu className="h-4 w-4 text-[var(--accent-primary)]" />
              Local AI Gateway (Ollama)
            </div>
            <label className="flex items-center gap-2 whitespace-nowrap text-xs font-medium">
              <input
                type="checkbox"
                checked={aiSettings.enabled}
                onChange={(e) => {
                  setAiSettings({ ...aiSettings, enabled: e.target.checked });
                  setSaveStatus("unsaved");
                }}
              />
              Enable Local AI
            </label>
          </div>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            <input
              value={aiSettings.ollama_endpoint}
              onChange={(e) => {
                setAiSettings({ ...aiSettings, ollama_endpoint: e.target.value });
                setSaveStatus("unsaved");
              }}
              placeholder="Ollama Endpoint"
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2 font-mono text-xs"
            />
            <input
              value={aiSettings.model_name}
              onChange={(e) => {
                setAiSettings({ ...aiSettings, model_name: e.target.value });
                setSaveStatus("unsaved");
              }}
              placeholder="Model Name (e.g. llama3.2)"
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-2 font-mono text-xs"
            />
          </div>
          {auditLogs.length > 0 && (
            <div className="border-t border-[var(--border-subtle)] pt-3 text-xs">
              <div className="mb-1.5 font-semibold text-[var(--text-muted)]">Recent Vault Audit Logs</div>
              <div className="max-h-28 space-y-1 overflow-y-auto font-mono text-[11px] text-[var(--text-secondary)]">
                {auditLogs.map((l) => (
                  <div key={l.id}>
                    {l.created_at.slice(0, 19)} • {l.event_type} • {l.target_id}
                  </div>
                ))}
              </div>
            </div>
          )}
        </SurfaceCard>

        <SurfaceCard className="space-y-3 p-4 lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-2 text-sm font-semibold">
              <ScanEye className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
              <span className="truncate">Mirage Vision OCR (22 MB Local Model)</span>
            </div>
            <div className="flex items-center gap-2">
              {mirageStatus?.mirage_available &&
              mirageStatus.model_cached &&
              mirageStatus.pdftoppm_available !== false ? (
                <span className="inline-flex items-center gap-1 rounded-full border border-[var(--status-success)] bg-[var(--status-success-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-success)]">
                  <CheckCircle2 className="h-3 w-3" />
                  Ready{mirageStatus.model_size_mb ? ` • ${mirageStatus.model_size_mb} MB` : ""}
                </span>
              ) : mirageStatus?.mirage_available ? (
                <span className="inline-flex items-center gap-1 rounded-full border border-[var(--status-warning)] bg-[var(--bg-canvas)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-warning)]">
                  {mirageStatus.pdftoppm_available === false
                    ? "Missing PDF Renderer (pdftoppm)"
                    : "Package Installed • Not Cached"}
                </span>
              ) : (
                <span className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--text-muted)]">
                  Not Installed
                </span>
              )}
            </div>
          </div>

          <p className="text-[11px] text-[var(--text-secondary)]">
            One-click setup installs Poppler (<span className="font-mono">pdftoppm</span>),{" "}
            <span className="font-mono">cactus-compute</span> (Apache-2.0) into{" "}
            <span className="font-mono">~/.mcraft/venvs/mirage-ocr</span> with{" "}
            <span className="font-mono">CACTUS_TELEMETRY=0</span>, and the ~22 MB Mirage model for clean PDF reading,
            KaTeX math recovery, and watermark suppression.
          </p>

          {mirageStatus && (mirageStatus.python_path || mirageStatus.pdftoppm_available !== undefined) && (
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-[var(--text-muted)]">
              {mirageStatus.python_path && (
                <span>
                  Python: <span className="font-mono text-[var(--text-secondary)]">{mirageStatus.python_path}</span>
                </span>
              )}
              {mirageStatus.cactus_version && (
                <span>
                  Version: <span className="font-mono text-[var(--text-secondary)]">{mirageStatus.cactus_version}</span>
                </span>
              )}
              <span>
                PDF Renderer (pdftoppm):{" "}
                <span
                  className={`font-medium ${
                    mirageStatus.pdftoppm_available
                      ? "text-[var(--status-success)]"
                      : "text-[var(--status-warning)]"
                  }`}
                >
                  {mirageStatus.pdftoppm_available ? "Ready" : "Missing"}
                </span>
              </span>
              {mirageStatus.python_path && (
                <span>
                  Telemetry:{" "}
                  <span className="font-medium text-[var(--status-success)]">
                    {mirageStatus.telemetry_disabled ? "Disabled (Offline)" : "Enabled"}
                  </span>
                </span>
              )}
            </div>
          )}

          {mirageProgress && (
            <div className="space-y-1.5">
              <div className="flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
                <span className="flex items-center gap-1.5">
                  <Loader2 className="h-3 w-3 animate-spin text-[var(--accent-primary)]" />
                  {mirageProgress.message}
                </span>
                <span className="font-mono tabular-nums">{mirageProgress.percent}%</span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-canvas)]">
                <div
                  className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
                  style={{ width: `${Math.max(4, Math.min(100, mirageProgress.percent))}%` }}
                />
              </div>
            </div>
          )}

          {mirageMsg && (
            <div
              className={`flex items-start gap-2 rounded-[var(--radius-sm)] border px-3 py-2 text-xs ${
                mirageMsg.kind === "success"
                  ? "border-[var(--status-success)] bg-[var(--status-success-bg)] text-[var(--status-success)]"
                  : "border-[var(--status-danger)] bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
              }`}
            >
              {mirageMsg.kind === "success" ? (
                <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              ) : (
                <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              )}
              <span className="break-words">{mirageMsg.text}</span>
            </div>
          )}

          <div className="flex flex-wrap items-center gap-2 pt-0.5">
            <button
              type="button"
              disabled={mirageInstalling}
              onClick={handleInstallMirage}
              className={`inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] px-3.5 text-xs font-medium disabled:opacity-60 ${
                mirageStatus?.mirage_available &&
                mirageStatus.model_cached &&
                mirageStatus.pdftoppm_available !== false
                  ? "border border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                  : "bg-[var(--accent-primary)] text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              }`}
            >
              {mirageInstalling ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  Installing…
                </>
              ) : mirageStatus?.mirage_available &&
                mirageStatus.model_cached &&
                mirageStatus.pdftoppm_available !== false ? (
                <>
                  <Download className="h-3.5 w-3.5" />
                  Reinstall / Update Mirage Model
                </>
              ) : mirageStatus?.mirage_available &&
                mirageStatus.model_cached &&
                mirageStatus.pdftoppm_available === false ? (
                <>
                  <Download className="h-3.5 w-3.5" />
                  Install Missing Dependency (pdftoppm)
                </>
              ) : (
                <>
                  <Download className="h-3.5 w-3.5" />
                  Install Mirage Vision Model
                </>
              )}
            </button>

            <button
              type="button"
              disabled={mirageChecking || mirageInstalling}
              onClick={refreshMirageStatus}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-60"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${mirageChecking ? "animate-spin" : ""}`} />
              Refresh Status
            </button>

            {mirageStatus?.mirage_available && (
              <button
                type="button"
                disabled={mirageInstalling}
                onClick={handleClearMirageCache}
                className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-60"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Clear OCR Cache
              </button>
            )}
          </div>
        </SurfaceCard>

        <div className="lg:col-span-2">
          <RbacAndRolloverPanel />
        </div>

        <div className="lg:col-span-2">
          <BackupAndDpdpPanel />
        </div>

        <SurfaceCard className="space-y-3 p-4 text-xs lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="min-w-0 space-y-0.5">
              <h3 className="text-sm font-semibold">Demo &amp; QA Dataset (Vidya Bharati Public School, Mysuru)</h3>
              <p className="text-[11px] text-[var(--text-secondary)]">
                Idempotent sample data kept strictly isolated — clearing never touches real school records.
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={async () => {
                  try {
                    const rep = await tauriApi.seedFullDemoDataset();
                    setBackupMsg(`Seeded ${rep.total_rows_seeded} demo rows for ${rep.school_name}.`);
                  } catch (err) {
                    setBackupMsg(`Seed failed: ${err instanceof Error ? err.message : String(err)}`);
                  }
                }}
                className="inline-flex h-8 items-center whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              >
                Load Sample Indian School Data
              </button>
              <button
                type="button"
                onClick={async () => {
                  try {
                    const rep = await tauriApi.clearDemoDataset();
                    setBackupMsg(`Cleared ${rep.total_rows_deleted} demo rows (real data untouched).`);
                  } catch (err) {
                    setBackupMsg(`Clear failed: ${err instanceof Error ? err.message : String(err)}`);
                  }
                }}
                className="inline-flex h-8 items-center whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--status-danger)] px-3.5 text-xs font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
              >
                Clear Demo Data
              </button>
            </div>
          </div>
        </SurfaceCard>
      </div>
    </div>
  );
};
