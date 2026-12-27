import React, { useCallback, useEffect, useState } from "react";
import {
  ArrowLeft,
  ChevronDown,
  ChevronUp,
  KeyRound,
  Loader2,
  RefreshCw,
  Server,
  ShieldCheck,
  Wifi,
} from "lucide-react";
import { getInitials, ROLE_META } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import { useAppStore } from "@/store/appStore";
import type {
  ActiveUserSession,
  DiscoveredLanHost,
  LanStaffProfilePublic,
} from "@/lib/types";

const LAST_HOST_STORAGE_KEY = "mcraft_lan_last_host_v1";

interface SavedHostPrefs {
  lastHostIp: string;
  lastHostPort: number;
  deviceLabel: string;
}

function readSavedHostPrefs(): SavedHostPrefs {
  try {
    const raw = localStorage.getItem(LAST_HOST_STORAGE_KEY);
    if (!raw) return { lastHostIp: "", lastHostPort: 8421, deviceLabel: defaultDeviceLabel() };
    const parsed = JSON.parse(raw) as Partial<SavedHostPrefs>;
    return {
      lastHostIp: typeof parsed.lastHostIp === "string" ? parsed.lastHostIp : "",
      lastHostPort: typeof parsed.lastHostPort === "number" ? parsed.lastHostPort : 8421,
      deviceLabel:
        typeof parsed.deviceLabel === "string" && parsed.deviceLabel.trim()
          ? parsed.deviceLabel
          : defaultDeviceLabel(),
    };
  } catch {
    return { lastHostIp: "", lastHostPort: 8421, deviceLabel: defaultDeviceLabel() };
  }
}

function saveHostPrefs(prefs: SavedHostPrefs) {
  try {
    // Non-sensitive host metadata ONLY (zero PII, zero tokens per DPDP Act 2023)
    localStorage.setItem(LAST_HOST_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore quota errors
  }
}

function defaultDeviceLabel(): string {
  if (typeof navigator === "undefined") return "Teacher Device";
  const ua = navigator.userAgent;
  if (/Macintosh/i.test(ua)) return "MacBook";
  if (/Windows/i.test(ua)) return "Windows Laptop";
  if (/CrOS/i.test(ua)) return "Chromebook";
  if (/iPad/i.test(ua)) return "iPad";
  if (/Android/i.test(ua)) return "Android Tablet";
  if (/Linux/i.test(ua)) return "Linux Laptop";
  return "Teacher Device";
}

interface LanConnectViewProps {
  mode: "desktop_client" | "browser_client";
  browserSchoolName?: string;
  browserHostIp?: string;
  browserPort?: number;
  onConnected: (session: ActiveUserSession, schoolName: string) => void;
  onCancel?: () => void;
}

export const LanConnectView: React.FC<LanConnectViewProps> = ({
  mode,
  browserSchoolName,
  browserHostIp,
  browserPort,
  onConnected,
  onCancel,
}) => {
  const { lanNotice, setLanNotice, setLanClientStatus, setTransportMode, setOrganizationProfile } =
    useAppStore();
  const isBrowser = mode === "browser_client";
  const saved = readSavedHostPrefs();

  const [step, setStep] = useState<1 | 2 | 3>(isBrowser ? 2 : 1);
  const [discovering, setDiscovering] = useState(false);
  const [hosts, setHosts] = useState<DiscoveredLanHost[]>([]);
  const [showManual, setShowManual] = useState(false);

  const [hostIp, setHostIp] = useState(isBrowser ? browserHostIp ?? "" : saved.lastHostIp);
  const [port, setPort] = useState(isBrowser ? browserPort ?? 8421 : saved.lastHostPort);
  const [schoolName, setSchoolName] = useState(browserSchoolName ?? "");
  const [deviceLabel, setDeviceLabel] = useState(saved.deviceLabel);

  const [joinCode, setJoinCode] = useState("");
  const [profiles, setProfiles] = useState<LanStaffProfilePublic[]>([]);
  const [selectedProfile, setSelectedProfile] = useState<LanStaffProfilePublic | null>(null);
  const [pin, setPin] = useState("");

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const runDiscovery = useCallback(async () => {
    if (isBrowser) return;
    setDiscovering(true);
    setError(null);
    try {
      const found = await tauriApi.lanDiscoverHosts(1500);
      setHosts(found);
    } catch {
      setHosts([]);
    } finally {
      setDiscovering(false);
    }
  }, [isBrowser]);

  useEffect(() => {
    if (!isBrowser) {
      runDiscovery();
    }
  }, [isBrowser, runDiscovery]);

  const handleSelectHost = (h: DiscoveredLanHost) => {
    setHostIp(h.host_ip);
    setPort(h.port);
    setSchoolName(h.school_name);
    setError(null);
    setStep(2);
  };

  const handleProbeManual = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const health = await tauriApi.lanClientProbeHost(hostIp.trim(), Number(port) || 8421);
      setSchoolName(health.school_name);
      setPort(health.port);
      setStep(2);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyJoinCode = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const cleaned = joinCode.replace(/\D/g, "");
    if (cleaned.length !== 6) {
      setError("Enter the 6-digit School Join Code shown on the Principal's screen.");
      return;
    }
    setBusy(true);
    try {
      if (isBrowser) {
        const res = await tauriApi.browserLanVerifyJoinCode(cleaned);
        setSchoolName(res.school_name);
        setProfiles(res.profiles);
      } else {
        const list = await tauriApi.lanClientVerifyJoinCode(hostIp.trim(), port, cleaned);
        setProfiles(list);
      }
      setJoinCode(cleaned);
      setStep(3);
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setError(msg || "Invalid School Join Code.");
    } finally {
      setBusy(false);
    }
  };

  const handleSignIn = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedProfile) return;
    setError(null);
    setBusy(true);
    setLanNotice(null);
    try {
      if (!isBrowser) {
        saveHostPrefs({
          lastHostIp: hostIp.trim(),
          lastHostPort: port,
          deviceLabel: deviceLabel.trim() || defaultDeviceLabel(),
        });
        const status = await tauriApi.lanClientLogin({
          hostIp: hostIp.trim(),
          port,
          joinCode,
          profileId: selectedProfile.id,
          pin,
          deviceLabel: deviceLabel.trim() || defaultDeviceLabel(),
        });
        setLanClientStatus(status);
        setTransportMode("lan_desktop_client");
        if (status.signed_in_user) {
          onConnected(status.signed_in_user, status.school_name);
        }
      } else {
        const res = await tauriApi.browserLanLogin({
          joinCode,
          profileId: selectedProfile.id,
          pin,
          deviceLabel: deviceLabel.trim() || defaultDeviceLabel(),
        });
        setTransportMode("lan_browser_client");
        setOrganizationProfile({
          school_name: res.school_name,
          institution_type: "school_k12",
          board_code: "CBSE",
          region_code: "CENTRAL",
          academic_calendar: "april_march",
          academic_year: "2026-2027",
          attendance_threshold: 75,
        });
        onConnected(res.user, res.school_name);
      }
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setError(msg || "Incorrect PIN. Please try again.");
      setPin("");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      data-tauri-drag-region
      className="flex min-h-[100dvh] w-full flex-col items-center justify-center bg-[var(--bg-canvas)] p-3 text-[var(--text-primary)] sm:p-6"
    >
      <div className="w-full max-w-xl rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-4 shadow-[var(--shadow-float)] sm:p-7">
        <div className="flex flex-col items-center text-center">
          <div className="flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-active)] text-[var(--accent-primary)]">
            <Wifi className="h-5 w-5" />
          </div>
          <h1 className="mt-3 text-lg font-semibold tracking-tight">
            {schoolName || "Connect to School Wi-Fi"}
          </h1>
          <p className="mt-1 text-xs text-[var(--text-secondary)]">
            {isBrowser
              ? `Zero-install browser access${hostIp ? ` · ${hostIp}:${port}` : ""} · 100% Local`
              : "Teacher LAN Access · Zero Internet · Connect to your school's MCraft Host PC"}
          </p>
        </div>

        {lanNotice && (
          <div className="mt-4 rounded-[var(--radius-md)] border border-[var(--status-warning)]/30 bg-[var(--status-warning-bg)] px-3 py-2 text-xs text-[var(--status-warning)]">
            {lanNotice}
          </div>
        )}

        {error && (
          <div className="mt-4 rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
            {error}
          </div>
        )}

        {/* Step 1: Discover / Manual IP (Desktop Client only) */}
        {step === 1 && !isBrowser && (
          <div className="mt-6 space-y-4">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold">Discovered School Hosts</span>
              <button
                type="button"
                disabled={discovering}
                onClick={runDiscovery}
                className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2 py-1 text-[11px] font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
              >
                <RefreshCw className={`h-3 w-3 ${discovering ? "animate-spin" : ""}`} />
                {discovering ? "Scanning…" : "Refresh"}
              </button>
            </div>

            {hosts.length > 0 ? (
              <div className="space-y-2">
                {hosts.map((h) => (
                  <button
                    key={`${h.host_ip}:${h.port}`}
                    type="button"
                    onClick={() => handleSelectHost(h)}
                    className="flex w-full items-center justify-between rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3.5 text-left transition hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
                  >
                    <div className="flex items-center gap-3">
                      <Server className="h-4 w-4 text-[var(--accent-primary)]" />
                      <div>
                        <div className="text-sm font-semibold">{h.school_name}</div>
                        <div className="font-mono text-[11px] text-[var(--text-muted)]">
                          {h.host_ip}:{h.port} · MCraft v{h.app_version}
                        </div>
                      </div>
                    </div>
                    <span className="rounded-full bg-[var(--bg-active)] px-2.5 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                      Connect
                    </span>
                  </button>
                ))}
              </div>
            ) : (
              <div className="rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] bg-[var(--bg-canvas)] px-4 py-5 text-center text-xs text-[var(--text-muted)]">
                {discovering
                  ? "Searching school Wi-Fi for active MCraft hosts…"
                  : "No hosts discovered automatically. Your Wi-Fi may block broadcasts — enter the IP address manually below."}
              </div>
            )}

            <div className="border-t border-[var(--border-subtle)] pt-3">
              <button
                type="button"
                onClick={() => setShowManual((v) => !v)}
                className="flex w-full items-center justify-between text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <span>Enter IP Manually</span>
                {showManual ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
              </button>
              {showManual && (
                <form onSubmit={handleProbeManual} className="mt-3 space-y-3">
                  <div className="grid grid-cols-[1fr_92px] gap-2">
                    <input
                      type="text"
                      value={hostIp}
                      onChange={(e) => setHostIp(e.target.value)}
                      placeholder="192.168.1.10"
                      className="h-9 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                    <input
                      type="number"
                      value={port}
                      onChange={(e) => setPort(Number(e.target.value) || 8421)}
                      className="h-9 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono text-xs focus:border-[var(--border-focus)] focus:outline-none"
                    />
                  </div>
                  <button
                    type="submit"
                    disabled={busy || !hostIp.trim()}
                    className="inline-flex h-9 w-full items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
                  >
                    {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                    Connect to Host
                  </button>
                </form>
              )}
            </div>
          </div>
        )}

        {/* Step 2: 6-Digit Join Code Verification */}
        {step === 2 && (
          <form onSubmit={handleVerifyJoinCode} className="mx-auto mt-6 max-w-xs space-y-4">
            {!isBrowser && (
              <button
                type="button"
                onClick={() => {
                  setStep(1);
                  setError(null);
                }}
                className="inline-flex items-center gap-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                <ArrowLeft className="h-3.5 w-3.5" /> Change Host ({hostIp}:{port})
              </button>
            )}

            <div>
              <label className="mb-1.5 flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)]">
                <ShieldCheck className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                Enter 6-Digit School Join Code
              </label>
              <input
                autoFocus
                type="text"
                inputMode="numeric"
                autoComplete="one-time-code"
                maxLength={7}
                value={joinCode}
                onChange={(e) => setJoinCode(e.target.value.replace(/[^\d-]/g, "").slice(0, 7))}
                placeholder="482-915"
                className="h-12 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-center font-mono text-xl font-bold tracking-[0.25em] focus:border-[var(--border-focus)] focus:outline-none"
              />
            </div>

            <div>
              <label className="mb-1 block text-[11px] font-medium text-[var(--text-secondary)]">
                Device Label (shown to Principal)
              </label>
              <input
                type="text"
                value={deviceLabel}
                onChange={(e) => setDeviceLabel(e.target.value)}
                placeholder="e.g. Anita's MacBook Air"
                className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs focus:border-[var(--border-focus)] focus:outline-none"
              />
            </div>

            <button
              type="submit"
              disabled={busy || joinCode.replace(/\D/g, "").length !== 6}
              className="inline-flex h-10 w-full items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
            >
              {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              Verify School Join Code
            </button>
          </form>
        )}

        {/* Step 3: Teacher Profile & PIN Sign-In */}
        {step === 3 && !selectedProfile && (
          <div className="mt-6 space-y-4">
            <button
              type="button"
              onClick={() => {
                setStep(2);
                setError(null);
              }}
              className="inline-flex items-center gap-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              <ArrowLeft className="h-3.5 w-3.5" /> Re-enter Join Code
            </button>
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              {profiles.map((p) => {
                const meta = ROLE_META[p.role] ?? ROLE_META.subject_teacher;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => {
                      setSelectedProfile(p);
                      setPin("");
                      setError(null);
                    }}
                    className="flex items-center gap-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 text-left transition hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
                  >
                    <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-[var(--accent-primary)] text-xs font-bold text-[var(--text-on-accent)]">
                      {getInitials(p.display_name)}
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-semibold">{p.display_name}</div>
                      <span className="mt-0.5 inline-block rounded-full bg-[var(--bg-hover)] px-2 py-0.5 text-[10px] font-semibold text-[var(--text-secondary)]">
                        {meta.shortLabel}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {step === 3 && selectedProfile && (
          <form onSubmit={handleSignIn} className="mx-auto mt-6 max-w-xs space-y-4">
            <button
              type="button"
              onClick={() => {
                setSelectedProfile(null);
                setPin("");
                setError(null);
              }}
              className="inline-flex items-center gap-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              <ArrowLeft className="h-3.5 w-3.5" /> Choose another profile
            </button>

            <div className="flex items-center gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
              <div className="flex h-9 w-9 items-center justify-center rounded-full bg-[var(--accent-primary)] text-xs font-bold text-[var(--text-on-accent)]">
                {getInitials(selectedProfile.display_name)}
              </div>
              <div className="min-w-0">
                <div className="truncate text-sm font-semibold">{selectedProfile.display_name}</div>
                <div className="text-[10px] text-[var(--text-muted)]">
                  {ROLE_META[selectedProfile.role]?.label ?? selectedProfile.role}
                </div>
              </div>
            </div>

            {selectedProfile.has_pin && (
              <div>
                <label className="mb-1 flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)]">
                  <KeyRound className="h-3.5 w-3.5" /> Enter 4–6 digit PIN
                </label>
                <input
                  autoFocus
                  type="password"
                  inputMode="numeric"
                  autoComplete="one-time-code"
                  maxLength={6}
                  value={pin}
                  onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
                  placeholder="••••"
                  className="h-12 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-center font-mono text-base tracking-[0.35em] focus:border-[var(--border-focus)] focus:outline-none"
                />
              </div>
            )}

            <button
              type="submit"
              disabled={busy || (selectedProfile.has_pin && pin.length < 4)}
              className="inline-flex h-10 w-full items-center justify-center gap-2 rounded-[var(--radius-md)] bg-[var(--accent-primary)] text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
            >
              {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              Sign In to School Workspace
            </button>
          </form>
        )}

        {onCancel && !isBrowser && (
          <div className="mt-6 border-t border-[var(--border-subtle)] pt-4 text-center">
            <button
              type="button"
              onClick={onCancel}
              className="text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              Back to Local Vault
            </button>
          </div>
        )}
      </div>
    </div>
  );
};
