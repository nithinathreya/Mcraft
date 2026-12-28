import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  CalendarCheck,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cloud,
  Copy,
  Eye,
  EyeOff,
  FolderSync,
  KeyRound,
  Loader2,
  QrCode,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Users,
  AlertCircle,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { buildQrSvgPath, generateQrMatrix } from "@/lib/localQrSvg";
import { formatIpcError, isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type {
  CfDeployProgress,
  CfHealthReport,
  CloudBridgeStatus,
  CloudflareEdgeStatus,
  DetectedCloudFolder,
} from "@/lib/types";
import { useAppStore } from "@/store/appStore";

function defaultPrefixFromSchool(name: string): string {
  const cleaned = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32);
  return cleaned ? `mcraft-${cleaned}` : "mcraft-school";
}

export const CloudflareEdgePanel: React.FC = () => {
  const organizationProfile = useAppStore((s) => s.organizationProfile);
  const activeSession = useAppStore((s) => s.activeSession);
  const transportMode = useAppStore((s) => s.transportMode);

  const isLocalHost = isTauriRuntime() && transportMode === "local_tauri";
  const canManage =
    isLocalHost && (!activeSession || activeSession.role === "principal" || activeSession.role === "hod");

  const [edgeStatus, setEdgeStatus] = useState<CloudflareEdgeStatus | null>(null);
  const [accountId, setAccountId] = useState("");
  const [apiToken, setApiToken] = useState("");
  const [workerPrefix, setWorkerPrefix] = useState(() =>
    defaultPrefixFromSchool(organizationProfile?.school_name || "school")
  );
  const [regionHint, setRegionHint] = useState("apac");
  const [showTokenGuide, setShowTokenGuide] = useState(false);

  const [deploying, setDeploying] = useState(false);
  const [progress, setProgress] = useState<CfDeployProgress | null>(null);
  const [health, setHealth] = useState<CfHealthReport | null>(null);
  const [testingHealth, setTestingHealth] = useState(false);
  const [publishingIcs, setPublishingIcs] = useState(false);
  const [showJoinQr, setShowJoinQr] = useState(false);
  const [syncSecret, setSyncSecret] = useState<string | null>(null);
  const [showSyncSecret, setShowSyncSecret] = useState(false);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [noticeMsg, setNoticeMsg] = useState<string | null>(null);

  // Local Cloud-Folder Bridge state
  const [detectedFolders, setDetectedFolders] = useState<DetectedCloudFolder[]>([]);
  const [bridgeStatus, setBridgeStatus] = useState<CloudBridgeStatus | null>(null);
  const [customFolder, setCustomFolder] = useState("");
  const [autoBackup, setAutoBackup] = useState(true);
  const [savingBridge, setSavingBridge] = useState(false);

  const refresh = useCallback(async () => {
    if (!isLocalHost) return;
    try {
      const [cf, bridge, folders] = await Promise.all([
        tauriApi.cfGetEdgeStatus(),
        tauriApi.cloudBridgeGetStatus(),
        tauriApi.cloudBridgeDetectFolders(),
      ]);
      setEdgeStatus(cf);
      if (cf.config) {
        setAccountId(cf.config.account_id);
        setRegionHint(cf.config.region_hint || "apac");
        setWorkerPrefix(cf.config.worker_name.replace(/-edge$/, ""));
        try {
          const wsInfo = await tauriApi.cfGetWsConnectInfo();
          setSyncSecret(wsInfo.sync_secret || null);
        } catch {
          setSyncSecret(null);
        }
      } else {
        setSyncSecret(null);
      }
      setBridgeStatus(bridge);
      if (bridge.config) {
        setCustomFolder(bridge.config.folder_path);
        setAutoBackup(bridge.config.auto_backup);
      }
      setDetectedFolders(folders);
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    }
  }, [isLocalHost]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<CfDeployProgress>("cloudflare-deploy:progress", (evt) => {
          setProgress(evt.payload);
        })
      )
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      unlisten?.();
    };
  }, []);

  const flashNotice = (msg: string) => {
    setErrorMsg(null);
    setNoticeMsg(msg);
    setTimeout(() => setNoticeMsg(null), 5000);
  };

  const copyText = async (key: string, value: string) => {
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey(null), 2000);
    } catch {
      // ignore clipboard errors
    }
  };

  const handleDeploy = async () => {
    if (!accountId.trim()) {
      setErrorMsg("Enter your 32-character Cloudflare Account ID.");
      return;
    }
    if (!apiToken.trim() && !edgeStatus?.has_api_token) {
      setErrorMsg("Enter a scoped Cloudflare API Token (stored in OS Keychain).");
      return;
    }
    setDeploying(true);
    setErrorMsg(null);
    setNoticeMsg(null);
    setProgress({
      step: 1,
      total_steps: 6,
      percent: 5,
      stage: "init",
      message: "Preparing 1-click Cloudflare deployment…",
    });
    try {
      const updated = await tauriApi.cfDeployOneClick({
        account_id: accountId.trim(),
        api_token: apiToken.trim(),
        worker_prefix: workerPrefix.trim() || "mcraft-school",
        region_hint: regionHint,
      });
      setEdgeStatus(updated);
      setApiToken(""); // Never keep raw token in React state after saving to Keychain
      try {
        const wsInfo = await tauriApi.cfGetWsConnectInfo();
        setSyncSecret(wsInfo.sync_secret || null);
      } catch {
        setSyncSecret(null);
      }
      flashNotice("Cloudflare Worker & D1 database deployed cleanly.");
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setDeploying(false);
    }
  };

  const handleTestHealth = async () => {
    setTestingHealth(true);
    setErrorMsg(null);
    try {
      const rep = await tauriApi.cfTestEdgeConnection();
      setHealth(rep);
      if (rep.ok) {
        flashNotice(`Edge reachable in ${rep.latency_ms}ms · D1 ${rep.d1_ok ? "healthy" : "degraded"}.`);
      } else {
        setErrorMsg(rep.error || "Edge health check failed.");
      }
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setTestingHealth(false);
    }
  };

  const handlePublishIcs = async () => {
    setPublishingIcs(true);
    setErrorMsg(null);
    try {
      const feedUrl = await tauriApi.cfPublishCalendarIcs(null);
      await refresh();
      flashNotice(`Published non-PII Academic Calendar feed: ${feedUrl}`);
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setPublishingIcs(false);
    }
  };

  const handleDisconnect = async () => {
    try {
      await tauriApi.cfDisconnectEdge(false);
      setEdgeStatus(null);
      setHealth(null);
      setProgress(null);
      setApiToken("");
      setSyncSecret(null);
      setShowSyncSecret(false);
      flashNotice("Disconnected Cloudflare Edge and wiped Keychain secrets.");
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    }
  };

  const handlePickBridgeFolder = async () => {
    if (!isTauriRuntime()) return;
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked === "string" && picked.trim()) {
        setCustomFolder(picked);
      }
    } catch {
      // ignore cancel
    }
  };

  const handleSaveBridge = async (folderPath?: string) => {
    const target = (folderPath ?? customFolder).trim();
    if (!target) {
      setErrorMsg("Select or enter a local cloud-sync folder path.");
      return;
    }
    setSavingBridge(true);
    setErrorMsg(null);
    try {
      const st = await tauriApi.cloudBridgeSetFolder(target, autoBackup);
      setBridgeStatus(st);
      setCustomFolder(target);
      flashNotice("Cloud-Folder Bridge connected and watching subfolders.");
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setSavingBridge(false);
    }
  };

  const joinQr = useMemo(() => {
    const url = edgeStatus?.ics_feed_url || "";
    if (!url || !showJoinQr) return null;
    try {
      const matrix = generateQrMatrix(url);
      return { size: matrix.length, path: buildQrSvgPath(matrix) };
    } catch {
      return null;
    }
  }, [edgeStatus, showJoinQr]);

  if (!canManage) {
    return null;
  }

  const isConnected = Boolean(edgeStatus?.configured && edgeStatus.config);

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-4 p-4 text-xs">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="flex items-start gap-2.5">
            <div className="mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-sm)] bg-[var(--accent-soft)] text-[var(--accent-primary)]">
              <Cloud className="h-4 w-4" />
            </div>
            <div>
              <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                Cloudflare Edge &amp; Remote Database (Optional Hybrid Sync)
              </h3>
              <p className="text-[11px] text-[var(--text-secondary)]">
                Zero-CLI 1-click deploy for Staff Chat, Stickies Board, Yjs live note co-editing, and published `.ics` calendars.
              </p>
            </div>
          </div>

          <span
            className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-[11px] font-medium ${
              isConnected
                ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                : "bg-[var(--bg-canvas)] text-[var(--text-secondary)] border border-[var(--border-subtle)]"
            }`}
          >
            <span
              className={`h-1.5 w-1.5 rounded-full ${
                isConnected ? "bg-[var(--status-success)]" : "bg-[var(--text-muted)]"
              }`}
            />
            {isConnected
              ? `Connected · ${(edgeStatus?.config?.region_hint || "apac").toUpperCase()} D1`
              : "Not Configured"}
          </span>
        </div>

        <div className="flex items-start gap-2 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3 py-2 text-[11px] text-[var(--text-secondary)]">
          <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]" />
          <span>
            <strong>DPDP Act 2023 Local-First Guarantee:</strong> Student PII (names, roll numbers, guardian contacts, Aadhaar/APAAR, report cards) stays 100% local in SQLCipher. Only Staff Chat, Stickies, Shared Lesson Plans, and Published Calendars sync to your school&apos;s own Cloudflare account.
          </span>
        </div>

        {errorMsg && (
          <div className="flex items-start gap-2 rounded-[var(--radius-sm)] border border-[var(--status-danger)]/30 bg-[var(--status-danger-bg)] px-3 py-2 text-[11px] text-[var(--status-danger)]">
            <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{errorMsg}</span>
          </div>
        )}
        {noticeMsg && (
          <div className="flex items-start gap-2 rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-3 py-2 text-[11px] text-[var(--status-success)]">
            <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
            <span>{noticeMsg}</span>
          </div>
        )}

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <label className="space-y-1">
            <span className="text-[11px] font-medium text-[var(--text-secondary)]">
              Cloudflare Account ID
            </span>
            <input
              type="text"
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
              placeholder="e.g. a1b2c3d4e5f6..."
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>

          <label className="space-y-1">
            <span className="flex items-center justify-between text-[11px] font-medium text-[var(--text-secondary)]">
              <span className="inline-flex items-center gap-1">
                <KeyRound className="h-3 w-3" />
                API Token (OS Keychain)
              </span>
              {edgeStatus?.has_api_token && (
                <span className="text-[10px] text-[var(--status-success)]">Saved securely</span>
              )}
            </span>
            <input
              type="password"
              value={apiToken}
              onChange={(e) => setApiToken(e.target.value)}
              placeholder={
                edgeStatus?.has_api_token
                  ? "•••••••••••• (leave blank to reuse Keychain token)"
                  : "Paste scoped Cloudflare API token"
              }
              autoComplete="off"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>

          <label className="space-y-1">
            <span className="text-[11px] font-medium text-[var(--text-secondary)]">
              Worker &amp; Database Prefix
            </span>
            <input
              type="text"
              value={workerPrefix}
              onChange={(e) => setWorkerPrefix(e.target.value)}
              placeholder="mcraft-vidya-bharati"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono text-xs text-[var(--text-primary)]"
            />
          </label>

          <label className="space-y-1">
            <span className="text-[11px] font-medium text-[var(--text-secondary)]">
              Primary D1 Region Hint
            </span>
            <select
              value={regionHint}
              onChange={(e) => setRegionHint(e.target.value)}
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs text-[var(--text-primary)]"
            >
              <option value="apac">APAC — India / Asia-Pacific (Recommended)</option>
              <option value="weur">WEUR — Western Europe</option>
              <option value="enam">ENAM — Eastern North America</option>
              <option value="wnam">WNAM — Western North America</option>
            </select>
          </label>
        </div>

        <button
          type="button"
          onClick={() => setShowTokenGuide((v) => !v)}
          className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--accent-primary)] hover:underline"
        >
          {showTokenGuide ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
          How to create a scoped Cloudflare API Token (30 sec)
        </button>

        {showTokenGuide && (
          <ol className="list-decimal space-y-1 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] py-2 pl-7 pr-3 text-[11px] text-[var(--text-secondary)]">
            <li>Open <strong>Cloudflare Dashboard → My Profile → API Tokens → Create Custom Token</strong> (or <strong>Manage Account → Account API Tokens</strong>; both User tokens and <code className="font-mono">cfat_…</code> Account tokens work).</li>
            <li>Grant <strong>Account → Workers Scripts → Edit</strong> (for <strong>All Workers</strong>, not a single existing Worker) and <strong>Account → D1 → Edit</strong>.</li>
            <li>Copy the <strong>secret API Token value</strong> shown once after creation (not the Token ID or Global API Key) and paste it above — MCraft stores it securely only after verification succeeds.</li>
          </ol>
        )}

        {progress && (
          <div className="space-y-1.5 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
            <div className="flex items-center justify-between text-[11px]">
              <span className="font-medium text-[var(--text-primary)]">
                Step {progress.step}/{progress.total_steps}: {progress.message}
              </span>
              <span className="tabular-nums text-[var(--text-muted)]">{progress.percent}%</span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--border-subtle)]">
              <div
                className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
                style={{ width: `${Math.max(4, Math.min(100, progress.percent))}%` }}
              />
            </div>
          </div>
        )}

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={deploying}
            onClick={handleDeploy}
            className="touch-target inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            {deploying ? (
              <>
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
                Deploying…
              </>
            ) : (
              <>
                <Cloud className="h-3.5 w-3.5" />
                {isConnected
                  ? "Re-Deploy / Update Schema"
                  : "Deploy Cloudflare Worker & D1 Database"}
              </>
            )}
          </button>

          {isConnected && (
            <>
              <button
                type="button"
                disabled={testingHealth}
                onClick={handleTestHealth}
                className="touch-target inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${testingHealth ? "animate-spin" : ""}`} />
                Test Connection
              </button>
              <button
                type="button"
                disabled={publishingIcs}
                onClick={handlePublishIcs}
                className="touch-target inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
              >
                <CalendarCheck className="h-3.5 w-3.5" />
                {publishingIcs ? "Publishing…" : "Publish Live .ics Feed"}
              </button>
              <button
                type="button"
                onClick={() => setShowJoinQr((v) => !v)}
                className="touch-target inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <QrCode className="h-3.5 w-3.5" />
                {showJoinQr ? "Hide QR" : "Show QR"}
              </button>
              <button
                type="button"
                onClick={handleDisconnect}
                className="touch-target inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-3 text-xs font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
              >
                <Trash2 className="h-3.5 w-3.5" />
                Disconnect
              </button>
            </>
          )}
        </div>

        {isConnected && edgeStatus?.config && (
          <div className="space-y-3 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-[11px]">
            {/* Share With Teachers: Sync URL + Sync Key */}
            <div className="space-y-2 rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/25 bg-[var(--bg-surface)] p-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
                  <Users className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Teacher Join Details (Sync URL &amp; Sync Key)
                </div>
                {syncSecret && (
                  <button
                    type="button"
                    onClick={() =>
                      copyText(
                        "invite_bundle",
                        `School Worker URL: ${edgeStatus.config!.worker_url}\nSync Key: ${syncSecret}`
                      )
                    }
                    className="inline-flex h-6 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2 text-[10px] font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
                  >
                    <Copy className="h-2.5 w-2.5" />
                    {copiedKey === "invite_bundle" ? "Copied Both!" : "Copy Both for Teacher"}
                  </button>
                )}
              </div>
              <p className="text-[10px] text-[var(--text-secondary)]">
                Share these with teachers so they can connect in <strong>Teacher-Only Setup → Join School Edge</strong> without needing your Cloudflare Account ID or API token.
              </p>

              <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5">
                <div className="min-w-0 flex-1">
                  <div className="text-[9px] font-medium uppercase tracking-wide text-[var(--text-muted)]">
                    Sync URL (Worker Endpoint)
                  </div>
                  <code className="block truncate font-mono text-[11px] text-[var(--text-primary)]">
                    {edgeStatus.config.worker_url}
                  </code>
                </div>
                <button
                  type="button"
                  onClick={() => copyText("worker", edgeStatus.config!.worker_url)}
                  className="inline-flex shrink-0 items-center gap-1 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
                >
                  <Copy className="h-3 w-3" />
                  {copiedKey === "worker" ? "Copied" : "Copy"}
                </button>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-1.5">
                <div className="min-w-0 flex-1">
                  <div className="text-[9px] font-medium uppercase tracking-wide text-[var(--text-muted)]">
                    Sync Key (School Sync Secret)
                  </div>
                  {syncSecret ? (
                    <code className="block break-all font-mono text-[11px] text-[var(--text-primary)]">
                      {showSyncSecret
                        ? syncSecret
                        : `${"•".repeat(20)}${syncSecret.slice(-6)}`}
                    </code>
                  ) : (
                    <span className="text-[10px] text-[var(--status-warning)]">
                      Sync Key missing from OS Keychain — re-deploy to regenerate.
                    </span>
                  )}
                </div>
                {syncSecret && (
                  <div className="flex shrink-0 items-center gap-2.5">
                    <button
                      type="button"
                      onClick={() => setShowSyncSecret((v) => !v)}
                      className="inline-flex items-center gap-1 text-[10px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    >
                      {showSyncSecret ? (
                        <>
                          <EyeOff className="h-3 w-3" /> Hide
                        </>
                      ) : (
                        <>
                          <Eye className="h-3 w-3" /> Show
                        </>
                      )}
                    </button>
                    <button
                      type="button"
                      onClick={() => copyText("sync_secret", syncSecret)}
                      className="inline-flex items-center gap-1 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
                    >
                      <Copy className="h-3 w-3" />
                      {copiedKey === "sync_secret" ? "Copied" : "Copy"}
                    </button>
                  </div>
                )}
              </div>
            </div>
            {edgeStatus.config.d1_database_id && (
              <div className="text-[var(--text-secondary)]">
                D1 Database ID:{" "}
                <code className="font-mono text-[var(--text-primary)]">{edgeStatus.config.d1_database_id}</code>
                {health && (
                  <span className="ml-2 text-[var(--status-success)]">
                    · {health.latency_ms}ms
                  </span>
                )}
              </div>
            )}
            {edgeStatus.ics_feed_url && (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="truncate text-[var(--text-secondary)]">
                  .ics Feed:{" "}
                  <code className="font-mono text-[var(--text-primary)]">{edgeStatus.ics_feed_url}</code>
                </span>
                <button
                  type="button"
                  onClick={() => copyText("ics", edgeStatus.ics_feed_url!)}
                  className="inline-flex shrink-0 items-center gap-1 text-[var(--accent-primary)] hover:underline"
                >
                  <Copy className="h-3 w-3" />
                  {copiedKey === "ics" ? "Copied" : "Copy"}
                </button>
              </div>
            )}
            {showJoinQr && (
              <div className="flex items-center gap-3 pt-2">
                {joinQr ? (
                  <svg
                    viewBox={`-4 -4 ${joinQr.size + 8} ${joinQr.size + 8}`}
                    className="h-40 w-40 shrink-0 rounded border border-[var(--border-subtle)] bg-white"
                    shapeRendering="crispEdges"
                    aria-label="Edge Subscription QR Code"
                  >
                    <path d={joinQr.path} fill="#121514" />
                  </svg>
                ) : (
                  <div className="flex h-40 w-40 shrink-0 items-center justify-center rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-3 text-center text-[11px] text-[var(--text-secondary)]">
                    {edgeStatus?.ics_feed_url
                      ? "Calendar URL is too long for a QR code — copy the link above instead."
                      : "Click Publish Live .ics Feed first to generate a calendar QR code."}
                  </div>
                )}
                <p className="max-w-xs text-[11px] text-[var(--text-secondary)]">
                  Scan on a staff phone or tablet to subscribe to the live published school calendar without storing any student PII.
                </p>
              </div>
            )}
          </div>
        )}
      </SurfaceCard>

      {/* Local Cloud-Folder Bridge Card */}
      <SurfaceCard className="space-y-3 p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <FolderSync className="h-4 w-4 text-[var(--accent-primary)]" />
            <div>
              <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                Local Cloud-Folder Bridge
              </h3>
              <p className="text-[11px] text-[var(--text-secondary)]">
                Sync shared lesson notes, NCERT packs, and AES-256-GCM encrypted backups through iCloud Drive, Google Drive, or OneDrive.
              </p>
            </div>
          </div>
          {bridgeStatus?.configured && (
            <span className="rounded-full bg-[var(--status-success-bg)] px-2.5 py-0.5 text-[10px] font-medium text-[var(--status-success)]">
              Watching · {bridgeStatus.file_count} files
            </span>
          )}
        </div>

        {detectedFolders.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {detectedFolders.map((f) => (
              <button
                key={f.path}
                type="button"
                onClick={() => handleSaveBridge(f.path)}
                className="touch-target inline-flex h-8 items-center gap-1.5 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                <FolderSync className="h-3 w-3 text-[var(--accent-primary)]" />
                Use {f.label}
              </button>
            ))}
          </div>
        )}

        <div className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            value={customFolder}
            onChange={(e) => setCustomFolder(e.target.value)}
            placeholder="Choose a folder inside iCloud Drive, Google Drive, or OneDrive…"
            className="h-9 min-w-[220px] flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-mono text-xs"
          />
          <button
            type="button"
            onClick={handlePickBridgeFolder}
            className="touch-target h-9 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Browse…
          </button>
          <button
            type="button"
            disabled={savingBridge}
            onClick={() => handleSaveBridge()}
            className="touch-target h-9 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            {savingBridge ? "Connecting…" : "Connect Folder"}
          </button>
        </div>

        <label className="inline-flex items-center gap-2 text-[11px] text-[var(--text-secondary)]">
          <input
            type="checkbox"
            checked={autoBackup}
            onChange={(e) => setAutoBackup(e.target.checked)}
            className="h-3.5 w-3.5 rounded accent-[var(--accent-primary)]"
          />
          Auto-sync AES-256-GCM encrypted vault backups &amp; shared lesson assets
        </label>
      </SurfaceCard>
    </div>
  );
};
