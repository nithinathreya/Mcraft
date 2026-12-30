import React, { useCallback, useEffect, useState } from "react";
import { FileCheck2, Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";

export const EomsImprovementTab: React.FC<{
  academicYear: string;
  prefillCapa: { clauseRef: string; title: string } | null;
  onClearPrefill: () => void;
}> = ({ academicYear, prefillCapa, onClearPrefill }) => {
  const [capas, setCapas] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [packet, setPacket] = useState<Record<string, unknown> | null>(null);
  const [mrms, setMrms] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);

  const [title, setTitle] = useState("");
  const [clauseRef, setClauseRef] = useState("Clause 10");
  const [rootCause, setRootCause] = useState("");
  const [action, setAction] = useState("");

  useEffect(() => {
    if (prefillCapa) {
      setClauseRef(prefillCapa.clauseRef);
      setTitle(prefillCapa.title);
    }
  }, [prefillCapa]);

  const load = useCallback(async () => {
    const [c, m] = await Promise.all([
      tauriApi.eomsListCapas(),
      tauriApi.eomsListManagementReviews(),
    ]);
    setCapas(c);
    setMrms(m);
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const addCapa = async () => {
    if (!title.trim()) return;
    await tauriApi.eomsUpsertCapa({
      source_kind: "internal_audit",
      clause_ref: clauseRef,
      title: title.trim(),
      root_cause: rootCause.trim(),
      corrective_action: action.trim(),
      severity: "minor",
      status: rootCause.trim() ? "action_planned" : "open",
    });
    setTitle("");
    setRootCause("");
    setAction("");
    onClearPrefill();
    load();
  };

  const generatePacket = async () => {
    const res = await tauriApi.eomsGenerateManagementReviewPacket(academicYear);
    setPacket(res);
  };

  const saveMrm = async () => {
    if (!packet) return;
    await tauriApi.eomsSaveManagementReview({
      academic_year: academicYear,
      review_date: new Date().toISOString().slice(0, 10),
      status: "approved",
      summary: `Readiness ${String(packet.readiness_score_pct ?? 0)}%, Open CAPAs ${String(packet.open_capas ?? 0)}`,
    });
    load();
  };

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 10 — Nonconformity &amp; CAPA (5-Whys)</h3>
        <div className="grid gap-2 sm:grid-cols-3">
          <input
            value={clauseRef}
            onChange={(e) => setClauseRef(e.target.value)}
            placeholder="Clause"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Nonconformity title"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs sm:col-span-2"
          />
        </div>
        <input
          value={rootCause}
          onChange={(e) => setRootCause(e.target.value)}
          placeholder="5-Whys root cause..."
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
        />
        <input
          value={action}
          onChange={(e) => setAction(e.target.value)}
          placeholder="Corrective action plan..."
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
        />
        <button
          type="button"
          onClick={addCapa}
          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
        >
          <Plus className="h-3.5 w-3.5" /> Save CAPA
        </button>

        <div className="space-y-2 pt-2">
          {capas.map((c) => {
            const isFromObs = c.payload.source_kind === "manage_learn_observation";
            return (
              <div key={c.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2 font-medium">
                  <span className="flex flex-wrap items-center gap-1.5">
                    <span>{String(c.payload.title ?? c.id)}</span>
                    {isFromObs && (
                      <span className="rounded-full border border-amber-400/50 bg-amber-50 px-2 py-0.5 text-[10px] font-semibold text-amber-800 dark:bg-amber-950/40 dark:text-amber-300">
                        Manage Learn Observation
                      </span>
                    )}
                  </span>
                  <span className="text-[var(--accent-primary)]">{String(c.payload.status ?? "open")}</span>
                </div>
                {isFromObs && Boolean(c.payload.source_observation_id) && (
                  <div className="mt-1 font-mono text-[10px] text-[var(--text-muted)]">
                    Linked Observation ID: {String(c.payload.source_observation_id)}
                  </div>
                )}
                {Boolean(c.payload.description) && (
                  <div className="mt-1 text-[var(--text-secondary)]">{String(c.payload.description)}</div>
                )}
                {Boolean(c.payload.root_cause) && (
                  <div className="mt-1 text-[var(--text-secondary)]">RCA: {String(c.payload.root_cause)}</div>
                )}
              </div>
            );
          })}
        </div>
      </SurfaceCard>

      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 9.3 — Management Review Packet</h3>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={generatePacket}
            className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            <FileCheck2 className="h-3.5 w-3.5" /> Generate Live Review Packet
          </button>
          {packet && (
            <button
              type="button"
              onClick={saveMrm}
              className="rounded border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              Approve &amp; Save Minutes
            </button>
          )}
        </div>

        {packet && (
          <div className="rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs space-y-1">
            <div><strong>Readiness:</strong> {String(packet.readiness_score_pct ?? 0)}%</div>
            <div><strong>Educator CPD:</strong> {String(packet.educator_cpd_compliant_count ?? 0)} / {String(packet.educator_total_count ?? 0)} compliant</div>
            <div><strong>Active IEPs:</strong> {String(packet.active_ieps_count ?? 0)} • <strong>Open Appeals:</strong> {String(packet.grade_appeals_open ?? 0)}</div>
            <div><strong>Open Major NCs:</strong> {String(packet.open_major_ncs ?? 0)} • <strong>Open CAPAs:</strong> {String(packet.open_capas ?? 0)}</div>
          </div>
        )}

        <div className="space-y-2 pt-2">
          {mrms.map((m) => (
            <div key={m.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div className="flex justify-between font-medium">
                <span>MRM {String(m.payload.review_date ?? "")}</span>
                <span className="text-[var(--accent-primary)]">{String(m.payload.status ?? "")}</span>
              </div>
              <div className="text-[var(--text-secondary)]">{String(m.payload.summary ?? "")}</div>
            </div>
          ))}
        </div>
      </SurfaceCard>
    </div>
  );
};
