import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  Check,
  ChevronDown,
  Copy,
  Download,
  ExternalLink,
  Globe,
  Laptop,
  Loader2,
  MonitorSmartphone,
  Power,
  RefreshCw,
  ShieldAlert,
  UserX,
  Wifi,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { buildQrSvgPath, generateQrMatrix } from "@/lib/localQrSvg";
import { ROLE_META } from "@/lib/rbac";
import { tauriApi, isTauriRuntime, openExternalUrl } from "@/lib/tauriApi";
import { useAppStore } from "@/store/appStore";
import type { CloudflareTunnelStatus, RoleKey, SchoolLanHostStatus } from "@/lib/types";

const IDLE_OPTIONS = [
  { value: 15, label: "15 min idle timeout" },
  { value: 30, label: "30 min idle timeout" },
  { value: 60, label: "60 min idle timeout" },
];

export const SchoolLanHostPanel: React.FC = () => {
  const { lanHost, setLanHostStatus, transportMode } = useAppStore();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [copiedCode, setCopiedCode] = useState(false);
  const [copiedTunnelUrl, setCopiedTunnelUrl] = useState(false);
  const [copiedInstallCmd, setCopiedInstallCmd] = useState(false);
  const [tunnelBusy, setTunnelBusy] = useState(false);
  const [installingCloudflared, setInstallingCloudflared] = useState(false);
  const [installProgress, setInstallProgress] = useState<{
    message: string;
    percent: number;
  } | null>(null);
  const [tunnelError, setTunnelError] = useState<string | null>(null);
  const [tunnel, setTunnel] = useState<CloudflareTunnelStatus | null>(null);
  const [idleMins, setIdleMins] = useState<number>(lanHost?.idle_timeout_mins ?? 30);
  const [idleMenuOpen, setIdleMenuOpen] = useState(false);

  const isLocalHost = isTauriRuntime() && transportMode === "local_tauri";

  const refreshStatus = useCallback(async () => {
    if (!isLocalHost) return;
    try {
      const [status, tStatus] = await Promise.all([
        tauriApi.schoolLanGetStatus(),
        tauriApi.schoolLanTunnelGetStatus().catch(() => null),
      ]);
      setLanHostStatus(status);
      if (tStatus) setTunnel(tStatus);
      if (status.running) setIdleMins(status.idle_timeout_mins);
    } catch {
      // Ignore polling error
    }
  }, [isLocalHost, setLanHostStatus]);

  useEffect(() => {
    refreshStatus();
    if (!isLocalHost) return;
    const timer = window.setInterval(refreshStatus, 4000);
    return () => window.clearInterval(timer);
  }, [isLocalHost, refreshStatus]);

  useEffect(() => {
    if (!isLocalHost) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<{ stage: string; message: string; percent: number }>(
          "cloudflared-install:progress",
          (ev) => {
            setInstallProgress({
              message: ev.payload.message,
              percent: ev.payload.percent,
            });
          }
        )
      )
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [isLocalHost]);

  const handleInstallCloudflared = async () => {
    setTunnelError(null);
    setInstallingCloudflared(true);
    setInstallProgress({ message: "Preparing official cloudflared download…", percent: 10 });
    try {
      const next = await tauriApi.schoolLanTunnelInstallCloudflared();
      setTunnel(next);
      setInstallProgress(null);
    } catch (err) {
      setTunnelError(err instanceof Error ? err.message : String(err));
      setInstallProgress(null);
    } finally {
      setInstallingCloudflared(false);
    }
  };

  const status: SchoolLanHostStatus = lanHost ?? {
    running: false,
    host_ip: "127.0.0.1",
    port: 8421,
    join_code: "",
    school_name: "",
    url: "",
    idle_timeout_mins: idleMins,
    allow_teachers_start_student_lan: false,
    active_sessions: [],
  };

  const formattedJoinCode = useMemo(() => {
    if (!status.join_code || status.join_code.length !== 6) return status.join_code;
    return `${status.join_code.slice(0, 3)}-${status.join_code.slice(3)}`;
  }, [status.join_code]);

  const qrSvg = useMemo(() => {
    if (!status.running || !status.url) return null;
    const matrix = generateQrMatrix(status.url);
    return { size: matrix.length, path: buildQrSvgPath(matrix) };
  }, [status.running, status.url]);

  const tunnelQrSvg = useMemo(() => {
    if (!tunnel?.running || !tunnel.public_url) return null;
    const matrix = generateQrMatrix(tunnel.public_url);
    return { size: matrix.length, path: buildQrSvgPath(matrix) };
  }, [tunnel?.running, tunnel?.public_url]);

  const handleToggleTunnel = async () => {
    setTunnelError(null);
    setTunnelBusy(true);
    try {
      const next =
        tunnel?.running || tunnel?.starting
          ? await tauriApi.schoolLanTunnelStop()
          : await tauriApi.schoolLanTunnelStart(status.port || 8421);
      setTunnel(next);
      if (next.last_error) setTunnelError(next.last_error);
    } catch (err) {
      setTunnelError(err instanceof Error ? err.message : String(err));
    } finally {
      setTunnelBusy(false);
    }
  };

  const handleToggleServer = async () => {
    setError(null);
    setBusy(true);
    try {
      const next = status.running
        ? await tauriApi.schoolLanStop()
        : await tauriApi.schoolLanStart(8421, idleMins);
      setLanHostStatus(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRegenerateCode = async () => {
    setError(null);
    setBusy(true);
    try {
      const next = await tauriApi.schoolLanRegenerateJoinCode();
      setLanHostStatus(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRevoke = async (sessionId: string) => {
    setError(null);
    try {
      const next = await tauriApi.schoolLanRevokeSession(sessionId);
      setLanHostStatus(next);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const copyText = (text: string, which: "url" | "code" | "tunnel" | "install") => {
    navigator.clipboard?.writeText(text).catch(() => {});
    if (which === "url") {
      setCopiedUrl(true);
      window.setTimeout(() => setCopiedUrl(false), 1600);
    } else if (which === "tunnel") {
      setCopiedTunnelUrl(true);
      window.setTimeout(() => setCopiedTunnelUrl(false), 1600);
    } else if (which === "install") {
      setCopiedInstallCmd(true);
      window.setTimeout(() => setCopiedInstallCmd(false), 1600);
    } else {
      setCopiedCode(true);
      window.setTimeout(() => setCopiedCode(false), 1600);
    }
  };

  if (!isLocalHost) return null;

  return (
    <SurfaceCard className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex items-center gap-2">
            <Wifi className="h-4 w-4 text-[var(--accent-primary)]" />
            <h2 className="text-sm font-semibold">School LAN Wi-Fi Multi-Teacher Access</h2>
            <span
              className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                status.running
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "bg-[var(--bg-hover)] text-[var(--text-muted)]"
              }`}
            >
              {status.running
                ? `Live · ${status.active_sessions.length} online`
                : "Stopped"}
            </span>
          </div>
          <p className="text-xs text-[var(--text-secondary)]">
            Allow teachers on your trusted school Wi-Fi to sign in with their own staff PIN via the
            MCraft app or any browser — 100% local, zero cloud servers.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <div className="relative">
            <button
              type="button"
              disabled={status.running}
              onClick={() => setIdleMenuOpen((o) => !o)}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] disabled:opacity-60"
            >
              <span>{idleMins} min timeout</span>
              <ChevronDown className="h-3.5 w-3.5 text-[var(--text-muted)]" />
            </button>
            {idleMenuOpen && (
              <>
                <div className="fixed inset-0 z-30" onClick={() => setIdleMenuOpen(false)} />
                <div className="absolute end-0 z-40 mt-1 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                  {IDLE_OPTIONS.map((opt) => (
                    <button
                      key={opt.value}
                      type="button"
                      onClick={() => {
                        setIdleMins(opt.value);
                        setIdleMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs ${
                        opt.value === idleMins
                          ? "bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                          : "hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{opt.label}</span>
                      {opt.value === idleMins && <Check className="h-3 w-3" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>

          <button
            type="button"
            disabled={busy}
            onClick={handleToggleServer}
            className={`inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-md)] px-3 text-xs font-semibold transition disabled:opacity-60 ${
              status.running
                ? "border border-[var(--status-danger)] text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                : "bg-[var(--accent-primary)] text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            }`}
          >
            <Power className="h-3.5 w-3.5" />
            {status.running ? "Stop School LAN Server" : "Start School LAN Server"}
          </button>
        </div>
      </div>

      <div className="flex items-center gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-[11px] text-[var(--text-secondary)]">
        <ShieldAlert className="h-3.5 w-3.5 shrink-0 text-[var(--status-warning)]" />
        <span>
          Ensure your PC is connected to your trusted school Wi-Fi, not public Wi-Fi. Staff LAN uses
          port <strong className="font-mono">8421</strong> (isolated from Student Classroom LAN port{" "}
          <strong className="font-mono">8420</strong>).
        </span>
      </div>

      {error && (
        <div className="rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
          {error}
        </div>
      )}

      {status.running && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-[1fr_auto]">
          <div className="space-y-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  School Wi-Fi Address (Zero-Install Browser or Desktop App)
                </div>
                <div className="mt-0.5 font-mono text-base font-bold text-[var(--text-primary)]">
                  {status.url}
                </div>
              </div>
              <button
                type="button"
                onClick={() => copyText(status.url, "url")}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                {copiedUrl ? <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> : <Copy className="h-3.5 w-3.5" />}
                {copiedUrl ? "Copied" : "Copy URL"}
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-3 border-t border-[var(--border-subtle)] pt-3">
              <div>
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                  6-Digit School Join Code
                </div>
                <div className="mt-0.5 font-mono text-2xl font-bold tracking-[0.22em] text-[var(--accent-primary)]">
                  {formattedJoinCode}
                </div>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => copyText(status.join_code, "code")}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  {copiedCode ? <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> : <Copy className="h-3.5 w-3.5" />}
                  {copiedCode ? "Copied" : "Copy Code"}
                </button>
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleRegenerateCode}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  Regenerate Code
                </button>
              </div>
            </div>
          </div>

          {qrSvg && (
            <div className="flex flex-col items-center justify-center rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-white p-3">
              <svg
                width="116"
                height="116"
                viewBox={`-2 -2 ${qrSvg.size + 4} ${qrSvg.size + 4}`}
                aria-label="QR code for School LAN URL"
                shapeRendering="crispEdges"
              >
                <rect x="-2" y="-2" width={qrSvg.size + 4} height={qrSvg.size + 4} fill="#ffffff" />
                <path d={qrSvg.path} fill="#121514" />
              </svg>
              <span className="mt-1.5 text-[10px] font-medium text-[#57534E]">
                Scan on tablet / laptop
              </span>
            </div>
          )}
        </div>
      )}

      {/* Temporary Internet Access — Cloudflare Quick Tunnel (ephemeral trycloudflare.com) */}
      <div className="space-y-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <Globe className="h-4 w-4 text-[var(--accent-primary)]" />
              <h3 className="text-xs font-semibold">
                Temporary Internet Access (Cloudflare Quick Tunnel)
              </h3>
              <span
                className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                  tunnel?.running
                    ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : tunnel?.starting
                    ? "bg-[var(--status-warning-bg)] text-[var(--status-warning)]"
                    : "bg-[var(--bg-hover)] text-[var(--text-muted)]"
                }`}
              >
                {tunnel?.running ? "Live HTTPS" : tunnel?.starting ? "Connecting…" : "Off"}
              </span>
            </div>
            <p className="text-[11px] text-[var(--text-secondary)]">
              Optional zero-account temporary <code className="font-mono">trycloudflare.com</code>{" "}
              link so teachers outside school Wi-Fi can connect over the internet. Protected by your
              6-digit Join Code + Staff PIN, and stops automatically when you stop the server or
              close MCraft.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            {!tunnel?.cloudflared_available && (
              <>
                <button
                  type="button"
                  disabled={installingCloudflared}
                  onClick={handleInstallCloudflared}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 text-xs font-semibold text-[var(--text-on-accent)] transition hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
                >
                  {installingCloudflared ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  ) : (
                    <Download className="h-3.5 w-3.5" />
                  )}
                  {installingCloudflared ? "Installing…" : "1-Click Install cloudflared"}
                </button>
                <button
                  type="button"
                  disabled={installingCloudflared}
                  onClick={refreshStatus}
                  className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
                >
                  <RefreshCw className="h-3.5 w-3.5" />
                  Recheck
                </button>
              </>
            )}
            <button
              type="button"
              disabled={
                tunnelBusy ||
                installingCloudflared ||
                (!tunnel?.running && !tunnel?.starting && (!status.running || !tunnel?.cloudflared_available))
              }
              onClick={handleToggleTunnel}
              className={`inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-md)] px-3 text-xs font-semibold transition disabled:opacity-50 ${
                tunnel?.running || tunnel?.starting
                  ? "border border-[var(--status-danger)] text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                  : "bg-[var(--accent-primary)] text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
              }`}
            >
              {(tunnelBusy || tunnel?.starting) && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              {tunnel?.running || tunnel?.starting ? "Stop Temp Tunnel" : "Start Temp Tunnel"}
            </button>
          </div>
        </div>

        {installProgress && (
          <div className="space-y-1.5 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-[11px]">
            <div className="flex items-center justify-between gap-2">
              <span className="truncate font-medium text-[var(--text-primary)]">
                {installProgress.message}
              </span>
              <span className="shrink-0 font-mono text-[var(--text-muted)]">
                {installProgress.percent}%
              </span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-hover)]">
              <div
                className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
                style={{ width: `${Math.max(5, Math.min(100, installProgress.percent))}%` }}
              />
            </div>
          </div>
        )}

        {!tunnel?.cloudflared_available && tunnel?.install_hint && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-[11px]">
            <div className="min-w-0">
              <span className="font-medium text-[var(--text-primary)]">
                Or install manually:
              </span>{" "}
              <code className="break-all font-mono text-[var(--text-secondary)]">
                {tunnel.install_hint}
              </code>
            </div>
            <button
              type="button"
              onClick={() => copyText(tunnel.install_hint, "install")}
              className="inline-flex h-7 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
            >
              {copiedInstallCmd ? <Check className="h-3 w-3 text-[var(--accent-primary)]" /> : <Copy className="h-3 w-3" />}
              {copiedInstallCmd ? "Copied" : "Copy"}
            </button>
          </div>
        )}

        {!status.running && tunnel?.cloudflared_available && (
          <p className="text-[11px] text-[var(--text-muted)]">
            Start the School LAN Server above first to enable a temporary internet tunnel.
          </p>
        )}

        {(tunnelError || tunnel?.last_error) && (
          <div className="rounded-[var(--radius-sm)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
            {tunnelError || tunnel?.last_error}
          </div>
        )}

        {tunnel?.running && tunnel.public_url && (
          <div className="grid grid-cols-1 gap-3 border-t border-[var(--border-subtle)] pt-3 sm:grid-cols-[1fr_auto]">
            <div className="space-y-2">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                Temporary Public HTTPS URL (share with Join Code {formattedJoinCode})
              </div>
              <div className="break-all font-mono text-sm font-bold text-[var(--accent-primary)]">
                {tunnel.public_url}
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() => copyText(tunnel.public_url!, "tunnel")}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  {copiedTunnelUrl ? (
                    <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" />
                  )}
                  {copiedTunnelUrl ? "Copied" : "Copy Public URL"}
                </button>
                <button
                  type="button"
                  onClick={() => openExternalUrl(tunnel.public_url!)}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <ExternalLink className="h-3.5 w-3.5" />
                  Open
                </button>
              </div>
              <p className="text-[10px] text-[var(--text-muted)]">
                Ephemeral URL rotates every time you restart the tunnel. Regenerate the Join Code
                after sharing externally.
              </p>
            </div>
            {tunnelQrSvg && (
              <div className="flex flex-col items-center justify-center rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white p-2.5">
                <svg
                  width="104"
                  height="104"
                  viewBox={`-2 -2 ${tunnelQrSvg.size + 4} ${tunnelQrSvg.size + 4}`}
                  aria-label="QR code for temporary internet tunnel URL"
                  shapeRendering="crispEdges"
                >
                  <rect
                    x="-2"
                    y="-2"
                    width={tunnelQrSvg.size + 4}
                    height={tunnelQrSvg.size + 4}
                    fill="#ffffff"
                  />
                  <path d={tunnelQrSvg.path} fill="#121514" />
                </svg>
                <span className="mt-1 text-[10px] font-medium text-[#57534E]">
                  Scan from anywhere
                </span>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Live Connected Teachers Table */}
      <div className="overflow-hidden rounded-[var(--radius-lg)] border border-[var(--border-subtle)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3.5 py-2">
          <span className="text-xs font-semibold">Connected Teachers</span>
          <span className="text-[11px] text-[var(--text-muted)]">
            {status.active_sessions.length} active session
            {status.active_sessions.length === 1 ? "" : "s"}
          </span>
        </div>

        {status.active_sessions.length === 0 ? (
          <div className="px-4 py-6 text-center text-xs text-[var(--text-muted)]">
            {status.running
              ? "No teachers connected yet. Share the Wi-Fi address and Join Code above."
              : "Start the School LAN Server to allow teachers on your Wi-Fi to connect."}
          </div>
        ) : (
          <>
            {/* Mobile stacked cards (< md) */}
            <div className="divide-y divide-[var(--border-subtle)] md:hidden">
              {status.active_sessions.map((sess) => {
                const meta = ROLE_META[sess.role as RoleKey] ?? ROLE_META.subject_teacher;
                return (
                  <div key={`card_${sess.session_id}`} className="space-y-2 p-3 text-xs">
                    <div className="flex items-start justify-between gap-2">
                      <div>
                        <div className="font-semibold">{sess.display_name}</div>
                        <span className="mt-0.5 inline-block rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                          {meta.shortLabel}
                        </span>
                      </div>
                      <span className="font-mono text-[11px] text-[var(--text-muted)]">
                        {sess.peer_ip}
                      </span>
                    </div>
                    <div className="flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
                      <span>
                        {sess.device_label} ·{" "}
                        {sess.client_kind === "desktop_app" ? "MCraft App" : "Web"}
                      </span>
                      <span>
                        {new Date(sess.last_seen_at).toLocaleTimeString([], {
                          hour: "2-digit",
                          minute: "2-digit",
                        })}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={() => handleRevoke(sess.session_id)}
                      className="inline-flex min-h-[40px] w-full items-center justify-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--status-danger)]/40 px-2.5 text-xs font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                    >
                      <UserX className="h-3.5 w-3.5" />
                      Revoke Session
                    </button>
                  </div>
                );
              })}
            </div>

            {/* Desktop table (>= md) */}
            <div className="hidden overflow-x-auto md:block">
              <table className="w-full text-left text-xs">
              <thead>
                <tr className="border-b border-[var(--border-subtle)] bg-[var(--bg-canvas)]/50 text-[10px] uppercase tracking-wider text-[var(--text-muted)]">
                  <th className="px-3.5 py-2 font-semibold">Teacher & Role</th>
                  <th className="px-3.5 py-2 font-semibold">Device</th>
                  <th className="px-3.5 py-2 font-semibold">Local IP</th>
                  <th className="px-3.5 py-2 font-semibold">Last Active</th>
                  <th className="px-3.5 py-2 text-right font-semibold">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {status.active_sessions.map((sess) => {
                  const meta = ROLE_META[sess.role as RoleKey] ?? ROLE_META.subject_teacher;
                  return (
                    <tr key={sess.session_id} className="hover:bg-[var(--bg-hover)]/40">
                      <td className="px-3.5 py-2.5">
                        <div className="font-semibold">{sess.display_name}</div>
                        <span className="mt-0.5 inline-block rounded-full bg-[var(--bg-active)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                          {meta.shortLabel}
                        </span>
                      </td>
                      <td className="px-3.5 py-2.5 text-[var(--text-secondary)]">
                        <span className="inline-flex items-center gap-1.5">
                          {sess.client_kind === "desktop_app" ? (
                            <Laptop className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                          ) : (
                            <MonitorSmartphone className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                          )}
                          <span>
                            {sess.device_label} ·{" "}
                            {sess.client_kind === "desktop_app" ? "MCraft App" : "Web"}
                          </span>
                        </span>
                      </td>
                      <td className="px-3.5 py-2.5 font-mono text-[11px] text-[var(--text-secondary)]">
                        {sess.peer_ip}
                      </td>
                      <td className="px-3.5 py-2.5 text-[11px] text-[var(--text-muted)]">
                        {new Date(sess.last_seen_at).toLocaleTimeString([], {
                          hour: "2-digit",
                          minute: "2-digit",
                          second: "2-digit",
                        })}
                      </td>
                      <td className="px-3.5 py-2.5 text-right">
                        <button
                          type="button"
                          onClick={() => handleRevoke(sess.session_id)}
                          className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--status-danger)]/40 px-2 py-1 text-[11px] font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                        >
                          <UserX className="h-3 w-3" />
                          Revoke
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          </>
        )}
      </div>
    </SurfaceCard>
  );
};
