import React, { useCallback, useEffect, useState } from "react";
import { AlertTriangle, Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";

interface SatGroup {
  group: string;
  response_count: number;
  mean_rating: number;
  missing_responses: boolean;
}

export const EomsAuditTab: React.FC<{
  academicYear: string;
  onRaiseCapa: (clauseRef: string, title: string) => void;
}> = ({ academicYear, onRaiseCapa }) => {
  const [audits, setAudits] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [satGroups, setSatGroups] = useState<SatGroup[]>([]);
  const [missingGroups, setMissingGroups] = useState<string[]>([]);

  const [clauseRef, setClauseRef] = useState("Clause 7.2");
  const [auditorId, setAuditorId] = useState("auditor_1");
  const [findingType, setFindingType] = useState("conforming");
  const [auditNotes, setAuditNotes] = useState("");
  const [indWarning, setIndWarning] = useState<string | null>(null);

  const [surveyGroup, setSurveyGroup] = useState("learner");
  const [surveyRating, setSurveyRating] = useState(4.5);

  const load = useCallback(async () => {
    const [a, s] = await Promise.all([
      tauriApi.eomsListInternalAudits(),
      tauriApi.eomsGetSatisfactionSummary(academicYear),
    ]);
    setAudits(a);
    setSatGroups((s.groups as SatGroup[]) ?? []);
    setMissingGroups((s.missing_groups as string[]) ?? []);
  }, [academicYear]);

  useEffect(() => {
    load();
  }, [load]);

  const submitAudit = async () => {
    setIndWarning(null);
    const check = await tauriApi.eomsValidateAuditorIndependence(auditorId, clauseRef);
    if (!check.independent) {
      setIndWarning(check.reason ?? "Auditor independence check failed");
      return;
    }
    await tauriApi.eomsUpsertInternalAudit({
      audit_cycle: `${academicYear}-H1`,
      clause_ref: clauseRef,
      auditor_id: auditorId,
      finding_type: findingType,
      status: findingType === "conforming" ? "closed" : "open",
      notes: auditNotes.trim(),
    });
    setAuditNotes("");
    load();
  };

  const submitSurvey = async () => {
    await tauriApi.eomsSubmitSatisfactionSurvey({
      respondent_group: surveyGroup,
      academic_year: academicYear,
      term_code: "T1",
      overall_rating: surveyRating,
    });
    load();
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-sm font-semibold">Clause 9.1.2 — Three-Group Satisfaction Monitoring</h3>
          {missingGroups.length > 0 && (
            <span className="inline-flex items-center gap-1 rounded bg-red-100 px-2 py-0.5 text-xs font-medium text-red-800 dark:bg-red-950 dark:text-red-300">
              <AlertTriangle className="h-3.5 w-3.5" />
              Missing groups: {missingGroups.join(", ")}
            </span>
          )}
        </div>

        <div className="grid gap-3 md:grid-cols-3">
          {satGroups.map((g) => (
            <div key={g.group} className="rounded border border-[var(--border-subtle)] p-3 text-xs">
              <div className="capitalize font-semibold">{g.group}</div>
              <div className="mt-1 text-2xl font-semibold">
                {g.response_count > 0 ? `${g.mean_rating}/5` : "—"}
              </div>
              <div className="text-[var(--text-muted)]">{g.response_count} response(s)</div>
            </div>
          ))}
        </div>

        <div className="flex flex-wrap items-center gap-2 pt-1">
          <select
            value={surveyGroup}
            onChange={(e) => setSurveyGroup(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            <option value="learner">Learner</option>
            <option value="beneficiary">Beneficiary (Parent/Employer)</option>
            <option value="staff">Staff / Educator</option>
          </select>
          <input
            type="number"
            min={1}
            max={5}
            step={0.1}
            value={surveyRating}
            onChange={(e) => setSurveyRating(Number(e.target.value) || 1)}
            className="w-24 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <button
            type="button"
            onClick={submitSurvey}
            className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            <Plus className="h-3.5 w-3.5" /> Record Survey Response
          </button>
        </div>
      </SurfaceCard>

      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 9.2 — Internal Audit Runner (Clauses 4–10)</h3>
        {indWarning && (
          <div className="rounded border border-amber-400 bg-amber-50 px-3 py-2 text-xs text-amber-900 dark:bg-amber-950 dark:text-amber-200">
            {indWarning}
          </div>
        )}
        <div className="grid gap-2 sm:grid-cols-4">
          <select
            value={clauseRef}
            onChange={(e) => setClauseRef(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            {["Clause 4", "Clause 5", "Clause 6", "Clause 7.2", "Clause 7.5", "Clause 8.5.1.2", "Clause 8.5.5", "Clause 9.1.2", "Clause 10"].map((c) => (
              <option key={c} value={c}>{c}</option>
            ))}
          </select>
          <input
            value={auditorId}
            onChange={(e) => setAuditorId(e.target.value)}
            placeholder="Auditor ID"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <select
            value={findingType}
            onChange={(e) => setFindingType(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            <option value="conforming">Conforming</option>
            <option value="ofi">OFI (Opportunity)</option>
            <option value="minor_nc">Minor NC</option>
            <option value="major_nc">Major NC</option>
          </select>
          <button
            type="button"
            onClick={submitAudit}
            className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
          >
            Save Finding
          </button>
        </div>
        <input
          value={auditNotes}
          onChange={(e) => setAuditNotes(e.target.value)}
          placeholder="Objective evidence notes..."
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
        />

        <div className="space-y-2 pt-2">
          {audits.map((a) => {
            const ft = String(a.payload.finding_type ?? "conforming");
            const isNc = ft === "minor_nc" || ft === "major_nc";
            return (
              <div key={a.id} className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-subtle)] p-2.5 text-xs">
                <div>
                  <span className="font-semibold">{String(a.payload.clause_ref ?? "")}</span> •{" "}
                  <span>{ft}</span> •{" "}
                  <span className="text-[var(--text-muted)]">Auditor: {String(a.payload.auditor_id ?? "")}</span>
                  {Boolean(a.payload.notes) && (
                    <div className="mt-1 text-[var(--text-secondary)]">{String(a.payload.notes)}</div>
                  )}
                </div>
                {isNc && (
                  <button
                    type="button"
                    onClick={() =>
                      onRaiseCapa(
                        String(a.payload.clause_ref ?? "Clause 9.2"),
                        String(a.payload.notes ?? `Audit finding (${ft})`)
                      )
                    }
                    className="rounded border border-[var(--border-default)] px-2.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)]"
                  >
                    Raise CAPA
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </SurfaceCard>
    </div>
  );
};
