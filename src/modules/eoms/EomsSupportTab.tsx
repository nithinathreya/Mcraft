import React, { useCallback, useEffect, useState } from "react";
import { Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";

export const EomsSupportTab: React.FC<{ academicYear: string }> = ({ academicYear }) => {
  const [cpd, setCpd] = useState<Array<Record<string, unknown>>>([]);
  const [docs, setDocs] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [providers, setProviders] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);

  const [teacherId, setTeacherId] = useState("");
  const [cpdHours, setCpdHours] = useState(10);
  const [cpdTitle, setCpdTitle] = useState("NISHTHA Training Module");

  const [docCode, setDocCode] = useState("");
  const [docClause, setDocClause] = useState("Clause 7.5");
  const [docTitle, setDocTitle] = useState("");

  const load = useCallback(async () => {
    const [c, d, p] = await Promise.all([
      tauriApi.eomsGetEducatorCpdSummary(academicYear),
      tauriApi.eomsListDocumentedInfo(),
      tauriApi.eomsListExternalProviders(),
    ]);
    setCpd(c);
    setDocs(d);
    setProviders(p);
  }, [academicYear]);

  useEffect(() => {
    load();
  }, [load]);

  const addCpd = async () => {
    if (!teacherId.trim()) return;
    await tauriApi.eomsUpsertEducatorCompetency({
      teacher_id: teacherId.trim(),
      record_type: "cpd_training",
      academic_year: academicYear,
      cpd_hours: cpdHours,
      title: cpdTitle.trim(),
      verification_status: "verified",
    });
    setTeacherId("");
    load();
  };

  const addDoc = async () => {
    if (!docCode.trim() || !docTitle.trim()) return;
    await tauriApi.eomsUpsertDocumentedInfo({
      doc_code: docCode.trim(),
      clause_ref: docClause.trim(),
      doc_category: "sop",
      title: docTitle.trim(),
      lifecycle_status: "active",
      version_label: "1.0",
    });
    setDocCode("");
    setDocTitle("");
    load();
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 7.2 — Educator Competence &amp; NEP 2020 50-Hour CPD</h3>
        <div className="grid gap-2 sm:grid-cols-4">
          <input
            value={teacherId}
            onChange={(e) => setTeacherId(e.target.value)}
            placeholder="Teacher ID"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <input
            value={cpdTitle}
            onChange={(e) => setCpdTitle(e.target.value)}
            placeholder="CPD Title"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <input
            type="number"
            min={0.5}
            step={0.5}
            value={cpdHours}
            onChange={(e) => setCpdHours(Number(e.target.value) || 0)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <button
            type="button"
            onClick={addCpd}
            className="inline-flex items-center justify-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            <Plus className="h-3.5 w-3.5" /> Log CPD
          </button>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-[var(--border-subtle)] text-[var(--text-muted)]">
              <tr>
                <th className="py-1.5 pr-3">Educator</th>
                <th className="py-1.5 pr-3">CPD Hours</th>
                <th className="py-1.5 pr-3">Status</th>
                <th className="py-1.5">Flag</th>
              </tr>
            </thead>
            <tbody>
              {cpd.map((t) => (
                <tr key={String(t.teacher_id)} className="border-b border-[var(--border-subtle)]">
                  <td className="py-2 pr-3 font-medium">{String(t.teacher_name ?? t.teacher_id)}</td>
                  <td className="py-2 pr-3 font-mono">
                    {String(t.total_cpd_hours ?? 0)} / 50.0 hrs
                  </td>
                  <td className="py-2 pr-3">
                    {t.compliant_50hr ? (
                      <span className="rounded bg-emerald-100 px-1.5 py-0.5 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300">
                        Compliant
                      </span>
                    ) : (
                      <span className="rounded bg-amber-100 px-1.5 py-0.5 text-amber-800 dark:bg-amber-950 dark:text-amber-300">
                        Shortfall
                      </span>
                    )}
                  </td>
                  <td className="py-2 text-[var(--text-secondary)]">{String(t.flagged_reason ?? "—")}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </SurfaceCard>

      <div className="grid gap-4 lg:grid-cols-2">
        <SurfaceCard className="space-y-3 p-4">
          <h3 className="text-sm font-semibold">Clause 7.5 — Documented Information Register</h3>
          <div className="grid gap-2 sm:grid-cols-3">
            <input
              value={docCode}
              onChange={(e) => setDocCode(e.target.value)}
              placeholder="EOMS-SOP-05"
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
            />
            <input
              value={docClause}
              onChange={(e) => setDocClause(e.target.value)}
              placeholder="Clause 7.5"
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
            />
            <input
              value={docTitle}
              onChange={(e) => setDocTitle(e.target.value)}
              placeholder="Document Title"
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
            />
          </div>
          <button
            type="button"
            onClick={addDoc}
            className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            <Plus className="h-3.5 w-3.5" /> Register Document
          </button>
          <div className="space-y-1.5 pt-2">
            {docs.map((d) => (
              <div key={d.id} className="flex items-center justify-between rounded border border-[var(--border-subtle)] p-2 text-xs">
                <div>
                  <span className="font-mono font-medium">{String(d.payload.doc_code ?? "")}</span>{" "}
                  <span>{String(d.payload.title ?? "")}</span>
                </div>
                <span className="text-[var(--text-muted)]">{String(d.payload.clause_ref ?? "")}</span>
              </div>
            ))}
          </div>
        </SurfaceCard>

        <SurfaceCard className="space-y-3 p-4">
          <h3 className="text-sm font-semibold">Clause 8.4 — External Providers Register</h3>
          <div className="space-y-1.5">
            {providers.map((p) => (
              <div key={p.id} className="flex items-center justify-between rounded border border-[var(--border-subtle)] p-2 text-xs">
                <div>
                  <div className="font-medium">{String(p.payload.name ?? p.id)}</div>
                  <div className="text-[var(--text-muted)]">{String(p.payload.provider_type ?? "")}</div>
                </div>
                <span className="font-mono">Score {String(p.payload.evaluation_score ?? 0)}/5</span>
              </div>
            ))}
            {providers.length === 0 && (
              <p className="text-xs text-[var(--text-muted)]">No external providers recorded yet.</p>
            )}
          </div>
        </SurfaceCard>
      </div>
    </div>
  );
};
