import React, { useCallback, useEffect, useState } from "react";
import { FileBarChart2, Plus, ChevronDown, Check, Activity } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { InterventionLogPayload, JsonDocument, TelemetrySummary } from "@/lib/types";

interface CustomReportBuilderViewProps {
  studentId?: string;
  classId?: string;
}

export const CustomReportBuilderView: React.FC<CustomReportBuilderViewProps> = ({
  studentId = "",
  classId = "",
}) => {
  const [logs, setLogs] = useState<JsonDocument<InterventionLogPayload>[]>([]);
  const [note, setNote] = useState("");
  const [actionType, setActionType] = useState<"parent_call" | "remedial_plan" | "counseling">(
    "parent_call"
  );
  const [followUp, setFollowUp] = useState("");
  const [typeMenuOpen, setTypeMenuOpen] = useState(false);
  const [tel, setTel] = useState<TelemetrySummary | null>(null);

  const load = useCallback(async () => {
    const [list, summary] = await Promise.all([
      tauriApi.listInterventionLogs(studentId || undefined),
      tauriApi.getTelemetrySummary(30).catch(() => null),
    ]);
    setLogs(list);
    setTel(summary);
  }, [studentId]);

  useEffect(() => {
    load();
  }, [load]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!note.trim()) return;
    await tauriApi.upsertInterventionLog({
      student_id: studentId || "general",
      class_id: classId || "general",
      note: note.trim(),
      action_type: actionType,
      follow_up_date: followUp || null,
      logged_at: new Date().toISOString(),
    });
    setNote("");
    setFollowUp("");
    await load();
  };

  return (
    <div className="space-y-4 text-xs">
      {/* Local DPDP-Compliant Engagement & Item Analysis Report */}
      <SurfaceCard className="space-y-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Activity className="h-4 w-4 text-[var(--accent-primary)]" />
            <span>Engagement &amp; Item Analysis (Local Telemetry — 30d)</span>
          </div>
          <span className="rounded-full bg-[var(--accent-subtle)] px-2.5 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
            Zero Cloud Egress
          </span>
        </div>
        <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
            <div className="text-[10px] uppercase text-[var(--text-muted)]">Total Events</div>
            <div className="mt-0.5 text-lg font-bold tabular-nums">{tel?.total_events ?? 0}</div>
          </div>
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
            <div className="text-[10px] uppercase text-[var(--text-muted)]">Quiz Assessments</div>
            <div className="mt-0.5 text-lg font-bold tabular-nums">{tel?.assess_count ?? 0}</div>
          </div>
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
            <div className="text-[10px] uppercase text-[var(--text-muted)]">DIAL QR Scans</div>
            <div className="mt-0.5 text-lg font-bold tabular-nums">{tel?.dial_scans ?? 0}</div>
          </div>
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
            <div className="text-[10px] uppercase text-[var(--text-muted)]">Teacher CPD Hours</div>
            <div className="mt-0.5 text-lg font-bold tabular-nums">{tel?.cpd_hours_total ?? 0}h</div>
          </div>
        </div>
        {tel && tel.by_module.length > 0 && (
          <div className="flex flex-wrap gap-1.5 pt-1">
            {tel.by_module.map((m) => (
              <span
                key={m.module_id}
                className="rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-0.5 text-[11px]"
              >
                {m.module_id}: <strong>{m.event_count}</strong>
              </span>
            ))}
          </div>
        )}
      </SurfaceCard>

      <SurfaceCard className="space-y-3 p-4">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <FileBarChart2 className="h-4 w-4 text-[var(--accent-primary)]" />
            <span>At-Risk Student Intervention Log</span>
          </div>
          <span className="text-[11px] text-[var(--text-muted)] tabular-nums">
            {logs.length} logged
          </span>
        </div>
        <form onSubmit={handleAdd} className="flex flex-wrap items-center gap-2">
          <div className="relative min-w-[140px]">
            <button
              type="button"
              aria-label="Action Type"
              aria-haspopup="listbox"
              aria-expanded={typeMenuOpen}
              onClick={() => setTypeMenuOpen((o) => !o)}
              className="flex h-8 w-full items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span>
                {actionType === "parent_call"
                  ? "Parent Call"
                  : actionType === "remedial_plan"
                  ? "Remedial Plan"
                  : "Counseling"}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  typeMenuOpen ? "rotate-180" : ""
                }`}
              />
            </button>
            {typeMenuOpen && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setTypeMenuOpen(false)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                >
                  {(
                    [
                      ["parent_call", "Parent Call"],
                      ["remedial_plan", "Remedial Plan"],
                      ["counseling", "Counseling"],
                    ] as const
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      role="option"
                      aria-selected={actionType === val}
                      onClick={() => {
                        setActionType(val);
                        setTypeMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        actionType === val
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{label}</span>
                      {actionType === val && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
          <input
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="Record intervention note…"
            className="h-8 w-full flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs placeholder:text-[var(--text-muted)] focus:border-[var(--border-focus)] focus:outline-none sm:w-auto sm:min-w-[180px]"
          />
          <button
            type="submit"
            className="inline-flex h-8 shrink-0 items-center justify-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <Plus className="h-3.5 w-3.5" /> Log Action
          </button>
        </form>
      </SurfaceCard>

      <SurfaceCard className="divide-y divide-[var(--border-subtle)]">
        {logs.length === 0 ? (
          <div className="p-6 text-center text-[var(--text-muted)]">No intervention logs yet.</div>
        ) : (
          logs.map((l) => (
            <div key={l.id} className="flex items-center justify-between gap-4 px-4 py-2.5">
              <div>
                <div className="font-medium">{l.payload.note}</div>
                <div className="text-[11px] text-[var(--text-muted)] capitalize">
                  {l.payload.action_type.replace("_", " ")}
                  {l.payload.follow_up_date ? ` • Follow-up: ${l.payload.follow_up_date}` : ""}
                </div>
              </div>
              <span className="font-mono text-[11px] tabular-nums text-[var(--text-muted)]">
                {l.payload.logged_at.slice(0, 10)}
              </span>
            </div>
          ))
        )}
      </SurfaceCard>
    </div>
  );
};
