import React, { useEffect, useState } from "react";
import { X, Wifi, WifiOff, Users } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type { ClassroomLanSessionStatus } from "@/lib/types";

interface ClassroomLanModalProps {
  open: boolean;
  onClose: () => void;
  classId: string;
  activeTestId?: string;
}

export const ClassroomLanModal: React.FC<ClassroomLanModalProps> = ({
  open,
  onClose,
  classId,
  activeTestId,
}) => {
  const [status, setStatus] = useState<ClassroomLanSessionStatus>({
    running: false,
    allow_forum: true,
    connected_students: 0,
  });
  const [allowForum, setAllowForum] = useState(true);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    tauriApi
      .getClassroomLanStatus()
      .then(setStatus)
      .catch(() => {});
  }, [open]);

  if (!open) return null;

  const handleToggle = async () => {
    setBusy(true);
    setErr(null);
    try {
      if (status.running) {
        const s = await tauriApi.stopClassroomLanSession();
        setStatus(s);
      } else {
        const s = await tauriApi.startClassroomLanSession(classId, activeTestId, allowForum);
        setStatus(s);
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[2px]">
      <div className="w-full max-w-md rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3.5">
          <div className="flex items-center gap-2">
            {status.running ? (
              <Wifi className="h-4 w-4 text-[var(--accent-primary)]" />
            ) : (
              <WifiOff className="h-4 w-4 text-[var(--text-muted)]" />
            )}
            <h2 className="text-sm font-semibold">Zero-Cloud Classroom LAN Session</h2>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5 text-xs">
          {err && (
            <div className="rounded-[var(--radius-sm)] bg-[var(--status-danger-bg)] px-3 py-2 text-[var(--status-danger)]">
              {err}
            </div>
          )}

          {status.running ? (
            <div className="space-y-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4 text-center">
              <div className="text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
                Session PIN (DPDP no-store active)
              </div>
              <div className="font-mono text-3xl font-bold tracking-[0.25em] tabular-nums text-[var(--accent-primary)]">
                {status.session_pin}
              </div>
              <div className="font-mono text-[11px] text-[var(--text-secondary)]">
                {status.join_url}
              </div>
              <div className="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                <Users className="h-3.5 w-3.5" />
                <span className="tabular-nums">{status.connected_students}</span> student(s) connected
              </div>
            </div>
          ) : (
            <label className="flex cursor-pointer items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3.5 py-2.5">
              <span>Allow moderated Q&amp;A forum during session</span>
              <input
                type="checkbox"
                checked={allowForum}
                onChange={(e) => setAllowForum(e.target.checked)}
                className="accent-[var(--accent-primary)]"
              />
            </label>
          )}

          <button
            type="button"
            disabled={busy}
            onClick={handleToggle}
            className={`w-full rounded-[var(--radius-sm)] px-4 py-2 text-xs font-semibold ${
              status.running
                ? "bg-[var(--status-danger)] text-white"
                : "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
            } disabled:opacity-50`}
          >
            {status.running ? "End Classroom Session" : "Start Classroom Wi-Fi Session"}
          </button>
        </div>
      </div>
    </div>
  );
};
