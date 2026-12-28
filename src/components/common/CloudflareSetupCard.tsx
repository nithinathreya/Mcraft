import React, { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Cloud,
  KeyRound,
  Link2,
  Loader2,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { formatIpcError, isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { CfDeployProgress, CfHealthReport, CloudflareEdgeStatus } from "@/lib/types";

interface CloudflareSetupCardProps {
  defaultSchoolName?: string;
  defaultTab?: "join" | "deploy";
  defaultExpanded?: boolean;
}

function defaultPrefixFromSchool(name: string): string {
  const cleaned = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32);
  return cleaned ? `mcraft-${cleaned}` : "mcraft-school";
}

export const CloudflareSetupCard: React.FC<CloudflareSetupCardProps> = ({
  defaultSchoolName = "",
  defaultTab = "deploy",
  defaultExpanded = false,
}) => {
  const isDesktop = isTauriRuntime();
  const [expanded, setExpanded] = useState(defaultExpanded);
  const [mode, setMode] = useState<"join" | "deploy">(defaultTab);
  const [edgeStatus, setEdgeStatus] = useState<CloudflareEdgeStatus | null>(null);

  // Deploy mode (Admin / Solo with Cloudflare API token)
  const [accountId, setAccountId] = useState("");
  const [apiToken, setApiToken] = useState("");
  const [workerPrefix, setWorkerPrefix] = useState(() =>
    defaultPrefixFromSchool(defaultSchoolName)
  );
  const [prefixTouched, setPrefixTouched] = useState(false);
  const [regionHint, setRegionHint] = useState("apac");
  const [showGuide, setShowGuide] = useState(false);

  // Join mode (Teacher connecting to school's already-deployed Worker)
  const [joinWorkerUrl, setJoinWorkerUrl] = useState("");
  const [joinSyncSecret, setJoinSyncSecret] = useState("");

  const [deploying, setDeploying] = useState(false);
  const [joining, setJoining] = useState(false);
  const [testing, setTesting] = useState(false);
  const [progress, setProgress] = useState<CfDeployProgress | null>(null);
  const [health, setHealth] = useState<CfHealthReport | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [noticeMsg, setNoticeMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!prefixTouched && !edgeStatus?.config) {
      setWorkerPrefix(defaultPrefixFromSchool(defaultSchoolName));
    }
  }, [defaultSchoolName, prefixTouched, edgeStatus?.config]);

  const refresh = useCallback(async () => {
    if (!isDesktop) return;
    try {
      const cf = await tauriApi.cfGetEdgeStatus();
      setEdgeStatus(cf);
      if (cf.config) {
        if (cf.config.account_id) setAccountId(cf.config.account_id);
        setRegionHint(cf.config.region_hint || "apac");
        setWorkerPrefix(cf.config.worker_name.replace(/-edge$/, ""));
        setJoinWorkerUrl(cf.config.worker_url);
      }
    } catch {
      // ignore initial status fetch errors during onboarding
    }
  }, [isDesktop]);

  useEffect(() => {
    refresh();
  }, [refresh]);

  useEffect(() => {
    if (!isDesktop) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<CfDeployProgress>("cloudflare-deploy:progress", (evt) => {
          setProgress(evt.payload);
        })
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
  }, [isDesktop]);

  if (!isDesktop) return null;

  const isConnected = Boolean(edgeStatus?.configured && edgeStatus.config);

  const handleJoin = async () => {
    if (!joinWorkerUrl.trim()) {
      setErrorMsg("Enter your school's Cloudflare Worker URL (e.g., https://mcraft.zerni.xyz).");
      return;
    }
    if (!joinSyncSecret.trim()) {
      setErrorMsg("Enter the School Sync Secret provided by your school administrator.");
      return;
    }
    setJoining(true);
    setErrorMsg(null);
    setNoticeMsg(null);
    try {
      const updated = await tauriApi.cfConnectExistingEdge(
        joinWorkerUrl.trim(),
        joinSyncSecret.trim()
      );
      setEdgeStatus(updated);
      setJoinSyncSecret("");
      const rep = await tauriApi.cfTestEdgeConnection();
      setHealth(rep);
      setNoticeMsg(
        rep.ok
          ? `Joined school edge & verified in ${rep.latency_ms}ms · D1 ${rep.d1_ok ? "healthy" : "degraded"}.`
          : "Joined school edge and saved sync secret."
      );
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setJoining(false);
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
      setApiToken("");
      setNoticeMsg("Cloudflare Worker & D1 database connected cleanly.");
      const rep = await tauriApi.cfTestEdgeConnection();
      setHealth(rep);
      if (rep.ok) {
        setNoticeMsg(
          `Connected & verified in ${rep.latency_ms}ms · D1 ${rep.d1_ok ? "healthy" : "degraded"}.`
        );
      }
    } catch (err) {
      setErrorMsg(formatIpcError(err));
      setProgress(null);
    } finally {
      setDeploying(false);
    }
  };

  const handleTest = async () => {
    setTesting(true);
    setErrorMsg(null);
    setNoticeMsg(null);
    try {
      const rep = await tauriApi.cfTestEdgeConnection();
      setHealth(rep);
      if (rep.ok) {
        setNoticeMsg(
          `Edge reachable in ${rep.latency_ms}ms · D1 ${rep.d1_ok ? "healthy" : "degraded"}.`
        );
      } else {
        setErrorMsg(rep.error || "Edge health check failed.");
      }
    } catch (err) {
      setErrorMsg(formatIpcError(err));
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-start gap-2">
          <div className="mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-[var(--radius-sm)] bg-[var(--accent-soft)] text-[var(--accent-primary)]">
            <Cloud className="h-3.5 w-3.5" />
          </div>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="font-semibold text-[var(--text-primary)]">
                Cloudflare Edge Sync (Optional)
              </span>
              {isConnected ? (
                <span className="inline-flex items-center gap-1 rounded-full bg-[var(--status-success-bg)] px-2 py-0.5 text-[10px] font-medium text-[var(--status-success)]">
                  <CheckCircle2 className="h-2.5 w-2.5" />
                  Connected · {(edgeStatus?.config?.region_hint || "apac").toUpperCase()}
                </span>
              ) : (
                <span className="rounded-full border border-[var(--border-default)] px-2 py-0.5 text-[10px] text-[var(--text-muted)]">
                  Skip or connect now
                </span>
              )}
            </div>
            <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
              Staff Chat, Stickies Board, live note co-editing, and published `.ics` calendars.
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1.5">
          {isConnected && (
            <button
              type="button"
              disabled={testing}
              onClick={handleTest}
              className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-[11px] font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
            >
              <RefreshCw className={`h-3 w-3 ${testing ? "animate-spin" : ""}`} />
              {testing ? "Testing…" : "Test"}
            </button>
          )}
          <button
            type="button"
            onClick={() => setExpanded((v) => !v)}
            className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-hover)]"
          >
            {expanded ? (
              <>
                Hide <ChevronUp className="h-3 w-3" />
              </>
            ) : (
              <>
                {isConnected ? "Manage" : "Connect"} <ChevronDown className="h-3 w-3" />
              </>
            )}
          </button>
        </div>
      </div>

      {!expanded && noticeMsg && (
        <div className="mt-2 flex items-center gap-1.5 rounded bg-[var(--status-success-bg)] px-2 py-1 text-[11px] text-[var(--status-success)]">
          <CheckCircle2 className="h-3 w-3 shrink-0" />
          <span>{noticeMsg}</span>
        </div>
      )}
      {!expanded && errorMsg && (
        <div className="mt-2 flex items-center gap-1.5 rounded bg-[var(--status-danger-bg)] px-2 py-1 text-[11px] text-[var(--status-danger)]">
          <AlertCircle className="h-3 w-3 shrink-0" />
          <span>{errorMsg}</span>
        </div>
      )}

      {expanded && (
        <div className="mt-3 space-y-2.5 border-t border-[var(--border-subtle)] pt-3">
          {/* Mode Switcher: Join Existing vs Deploy New */}
          <div className="grid grid-cols-2 gap-1 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-0.5">
            <button
              type="button"
              onClick={() => {
                setMode("join");
                setErrorMsg(null);
              }}
              className={`inline-flex h-7 items-center justify-center gap-1 rounded-[calc(var(--radius-sm)-2px)] text-[11px] font-medium transition-colors ${
                mode === "join"
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <Link2 className="h-3 w-3" />
              Join School Edge
            </button>
            <button
              type="button"
              onClick={() => {
                setMode("deploy");
                setErrorMsg(null);
              }}
              className={`inline-flex h-7 items-center justify-center gap-1 rounded-[calc(var(--radius-sm)-2px)] text-[11px] font-medium transition-colors ${
                mode === "deploy"
                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                  : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              }`}
            >
              <Cloud className="h-3 w-3" />
              Deploy New Edge
            </button>
          </div>

          <div className="flex items-start gap-1.5 rounded bg-[var(--bg-surface)] px-2.5 py-1.5 text-[10px] text-[var(--text-secondary)]">
            <ShieldCheck className="mt-0.5 h-3 w-3 shrink-0 text-[var(--accent-primary)]" />
            <span>
              Student PII stays 100% local in SQLCipher (DPDP Act 2023). Secrets are stored only in the OS Keychain after live verification.
            </span>
          </div>

          {errorMsg && (
            <div className="flex items-start gap-1.5 rounded bg-[var(--status-danger-bg)] px-2.5 py-1.5 text-[11px] text-[var(--status-danger)]">
              <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{errorMsg}</span>
            </div>
          )}
          {noticeMsg && (
            <div className="flex items-start gap-1.5 rounded bg-[var(--status-success-bg)] px-2.5 py-1.5 text-[11px] text-[var(--status-success)]">
              <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{noticeMsg}</span>
            </div>
          )}

          {mode === "join" ? (
            <div className="space-y-2.5">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <label className="space-y-1">
                  <span className="text-[10px] font-medium text-[var(--text-secondary)]">
                    School Worker URL
                  </span>
                  <input
                    type="url"
                    value={joinWorkerUrl}
                    onChange={(e) => setJoinWorkerUrl(e.target.value)}
                    placeholder="https://mcraft.school.edu"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-[11px] text-[var(--text-primary)]"
                  />
                </label>

                <label className="space-y-1">
                  <span className="flex items-center justify-between text-[10px] font-medium text-[var(--text-secondary)]">
                    <span className="inline-flex items-center gap-1">
                      <KeyRound className="h-2.5 w-2.5" />
                      School Sync Secret
                    </span>
                    {edgeStatus?.has_sync_secret && (
                      <span className="text-[var(--status-success)]">Saved</span>
                    )}
                  </span>
                  <input
                    type="password"
                    value={joinSyncSecret}
                    onChange={(e) => setJoinSyncSecret(e.target.value)}
                    placeholder="Paste secret from your school admin"
                    autoComplete="off"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-[11px] text-[var(--text-primary)]"
                  />
                </label>
              </div>
              <p className="text-[10px] text-[var(--text-muted)]">
                No Cloudflare account or API token needed — ask your school admin for the Worker URL and Sync Secret from <strong>Settings → Cloudflare Edge</strong>.
              </p>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  disabled={joining}
                  onClick={handleJoin}
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-[11px] font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
                >
                  {joining ? (
                    <>
                      <Loader2 className="h-3 w-3 animate-spin" />
                      Verifying…
                    </>
                  ) : (
                    <>
                      <Link2 className="h-3 w-3" />
                      Connect &amp; Verify
                    </>
                  )}
                </button>
                {isConnected && (
                  <button
                    type="button"
                    disabled={testing}
                    onClick={handleTest}
                    className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
                  >
                    <RefreshCw className={`h-3 w-3 ${testing ? "animate-spin" : ""}`} />
                    {testing ? "Testing…" : "Test Connection"}
                  </button>
                )}
              </div>
            </div>
          ) : (
            <div className="space-y-2.5">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <label className="space-y-1">
                  <span className="text-[10px] font-medium text-[var(--text-secondary)]">
                    Cloudflare Account ID
                  </span>
                  <input
                    type="text"
                    value={accountId}
                    onChange={(e) => setAccountId(e.target.value)}
                    placeholder="32-char Account ID"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-[11px] text-[var(--text-primary)]"
                  />
                </label>

                <label className="space-y-1">
                  <span className="flex items-center justify-between text-[10px] font-medium text-[var(--text-secondary)]">
                    <span className="inline-flex items-center gap-1">
                      <KeyRound className="h-2.5 w-2.5" />
                      API Token
                    </span>
                    {edgeStatus?.has_api_token && (
                      <span className="text-[var(--status-success)]">Saved</span>
                    )}
                  </span>
                  <input
                    type="password"
                    value={apiToken}
                    onChange={(e) => setApiToken(e.target.value)}
                    placeholder={
                      edgeStatus?.has_api_token
                        ? "Leave blank to reuse saved token"
                        : "Paste secret API token"
                    }
                    autoComplete="off"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-[11px] text-[var(--text-primary)]"
                  />
                </label>

                <label className="space-y-1">
                  <span className="text-[10px] font-medium text-[var(--text-secondary)]">
                    Worker &amp; D1 Prefix
                  </span>
                  <input
                    type="text"
                    value={workerPrefix}
                    onChange={(e) => {
                      setPrefixTouched(true);
                      setWorkerPrefix(e.target.value);
                    }}
                    placeholder="mcraft-school"
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-[11px] text-[var(--text-primary)]"
                  />
                </label>

                <label className="space-y-1">
                  <span className="text-[10px] font-medium text-[var(--text-secondary)]">
                    Primary D1 Region
                  </span>
                  <select
                    value={regionHint}
                    onChange={(e) => setRegionHint(e.target.value)}
                    className="h-8 w-full rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 text-[11px] text-[var(--text-primary)]"
                  >
                    <option value="apac">APAC — India / Asia-Pacific</option>
                    <option value="weur">WEUR — Western Europe</option>
                    <option value="enam">ENAM — Eastern North America</option>
                    <option value="wnam">WNAM — Western North America</option>
                  </select>
                </label>
              </div>

              <button
                type="button"
                onClick={() => setShowGuide((v) => !v)}
                className="inline-flex items-center gap-1 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
              >
                {showGuide ? <ChevronUp className="h-3 w-3" /> : <ChevronDown className="h-3 w-3" />}
                Required token permissions
              </button>
              {showGuide && (
                <ol className="list-decimal space-y-0.5 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] py-1.5 pl-6 pr-2.5 text-[10px] text-[var(--text-secondary)]">
                  <li>Create a Custom Token (User or <code className="font-mono">cfat_…</code> Account token) in Cloudflare Dashboard.</li>
                  <li>Grant <strong>Account → Workers Scripts → Edit</strong> (All Workers) and <strong>Account → D1 → Edit</strong>.</li>
                  <li>Paste the secret token value shown once after creation (not the Token ID).</li>
                </ol>
              )}

              {progress && (
                <div className="space-y-1 rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-2">
                  <div className="flex items-center justify-between text-[10px]">
                    <span className="font-medium text-[var(--text-primary)]">
                      Step {progress.step}/{progress.total_steps}: {progress.message}
                    </span>
                    <span className="tabular-nums text-[var(--text-muted)]">{progress.percent}%</span>
                  </div>
                  <div className="h-1 w-full overflow-hidden rounded-full bg-[var(--border-subtle)]">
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
                  className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-[11px] font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
                >
                  {deploying ? (
                    <>
                      <Loader2 className="h-3 w-3 animate-spin" />
                      Connecting…
                    </>
                  ) : (
                    <>
                      <Cloud className="h-3 w-3" />
                      {isConnected ? "Re-Deploy & Verify" : "Deploy & Connect"}
                    </>
                  )}
                </button>

                {isConnected && (
                  <button
                    type="button"
                    disabled={testing}
                    onClick={handleTest}
                    className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)] disabled:opacity-60"
                  >
                    <RefreshCw className={`h-3 w-3 ${testing ? "animate-spin" : ""}`} />
                    {testing ? "Testing…" : "Test Connection"}
                  </button>
                )}
              </div>
            </div>
          )}

          {isConnected && edgeStatus?.config && (
            <div className="rounded border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[10px] text-[var(--text-secondary)]">
              <div className="truncate">
                Worker:{" "}
                <code className="font-mono text-[var(--text-primary)]">
                  {edgeStatus.config.worker_url}
                </code>
              </div>
              {health && (
                <div className={health.ok ? "text-[var(--status-success)]" : "text-[var(--status-danger)]"}>
                  {health.ok
                    ? `Verified live in ${health.latency_ms}ms · D1 ${health.d1_ok ? "healthy" : "degraded"}`
                    : health.error || "Health check failed"}
                </div>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
};
