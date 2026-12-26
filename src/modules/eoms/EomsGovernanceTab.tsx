import React, { useCallback, useEffect, useState } from "react";
import { Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";

export const EomsGovernanceTab: React.FC<{ academicYear: string }> = ({ academicYear }) => {
  const [records, setRecords] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [plans, setPlans] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [govKind, setGovKind] = useState("scope");
  const [govTitle, setGovTitle] = useState("");
  const [govDesc, setGovDesc] = useState("");
  const [planKind, setPlanKind] = useState("risk");
  const [planTitle, setPlanTitle] = useState("");
  const [severity, setSeverity] = useState(9);

  const load = useCallback(async () => {
    const [g, p] = await Promise.all([
      tauriApi.eomsListGovernanceRecords(undefined, academicYear),
      tauriApi.eomsListPlanningItems(),
    ]);
    setRecords(g);
    setPlans(p);
  }, [academicYear]);

  useEffect(() => {
    load();
  }, [load]);

  const addGov = async () => {
    if (!govTitle.trim()) return;
    await tauriApi.eomsUpsertGovernanceRecord({
      record_kind: govKind,
      title: govTitle.trim(),
      description: govDesc.trim(),
      status: "active",
      academic_year: academicYear,
      version_label: "1.0",
    });
    setGovTitle("");
    setGovDesc("");
    load();
  };

  const addPlan = async () => {
    if (!planTitle.trim()) return;
    await tauriApi.eomsUpsertPlanningItem({
      item_kind: planKind,
      title: planTitle.trim(),
      severity_score: severity,
      status: "open",
    });
    setPlanTitle("");
    load();
  };

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clauses 4 &amp; 5 — Scope, Policy &amp; Context</h3>
        <div className="grid gap-2 sm:grid-cols-3">
          <select
            value={govKind}
            onChange={(e) => setGovKind(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            <option value="scope">EOMS Scope</option>
            <option value="policy">Educational Policy</option>
            <option value="context_issue">Context / Climate Issue</option>
            <option value="interested_party">Interested Party</option>
            <option value="raci_role">RACI Authority</option>
          </select>
          <input
            value={govTitle}
            onChange={(e) => setGovTitle(e.target.value)}
            placeholder="Title"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs sm:col-span-2"
          />
        </div>
        <textarea
          value={govDesc}
          onChange={(e) => setGovDesc(e.target.value)}
          placeholder="Statement / climate impact / beneficiary requirements"
          rows={2}
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
        />
        <button
          type="button"
          onClick={addGov}
          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
        >
          <Plus className="h-3.5 w-3.5" /> Save Governance Record
        </button>

        <div className="space-y-2 pt-2">
          {records.map((r) => (
            <div key={r.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div className="flex justify-between font-medium">
                <span>{String(r.payload.title ?? r.id)}</span>
                <span className="text-[var(--accent-primary)]">{String(r.payload.record_kind ?? "")}</span>
              </div>
              {Boolean(r.payload.description) && (
                <p className="mt-1 text-[var(--text-secondary)]">{String(r.payload.description)}</p>
              )}
            </div>
          ))}
        </div>
      </SurfaceCard>

      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 6 — Risks, Opportunities &amp; Objectives</h3>
        <div className="grid gap-2 sm:grid-cols-4">
          <select
            value={planKind}
            onChange={(e) => setPlanKind(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            <option value="risk">Risk</option>
            <option value="opportunity">Opportunity</option>
            <option value="objective">SMART Objective</option>
            <option value="change_request">Change Request</option>
          </select>
          <input
            value={planTitle}
            onChange={(e) => setPlanTitle(e.target.value)}
            placeholder="Risk or objective title"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs sm:col-span-2"
          />
          <input
            type="number"
            min={1}
            max={25}
            value={severity}
            onChange={(e) => setSeverity(Number(e.target.value) || 1)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
        </div>
        <button
          type="button"
          onClick={addPlan}
          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
        >
          <Plus className="h-3.5 w-3.5" /> Add Planning Item
        </button>

        <div className="space-y-2 pt-2">
          {plans.map((p) => (
            <div key={p.id} className="flex items-center justify-between rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div>
                <div className="font-medium">{String(p.payload.title ?? p.id)}</div>
                <div className="text-[var(--text-muted)]">
                  {String(p.payload.item_kind ?? "")} • {String(p.payload.status ?? "open")}
                </div>
              </div>
              <span className="rounded bg-[var(--bg-hover)] px-2 py-0.5 font-mono text-[11px]">
                Score {String(p.payload.severity_score ?? 0)}
              </span>
            </div>
          ))}
        </div>
      </SurfaceCard>
    </div>
  );
};
