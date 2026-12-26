import React, { useCallback, useEffect, useState } from "react";
import { Plus } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";

export const EomsOperationsTab: React.FC<{ academicYear: string }> = ({ academicYear }) => {
  const [ieps, setIeps] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);
  const [govs, setGovs] = useState<Array<{ id: string; payload: Record<string, unknown> }>>([]);

  const [studentId, setStudentId] = useState("");
  const [extraPct, setExtraPct] = useState(33);
  const [scribe, setScribe] = useState(false);
  const [tts, setTts] = useState(false);

  const [govKind, setGovKind] = useState("moderation");
  const [entityId, setEntityId] = useState("");
  const [notes, setNotes] = useState("");

  const load = useCallback(async () => {
    const [i, g] = await Promise.all([
      tauriApi.eomsListStudentIeps(undefined, academicYear),
      tauriApi.eomsListAssessmentGovernance(),
    ]);
    setIeps(i);
    setGovs(g);
  }, [academicYear]);

  useEffect(() => {
    load();
  }, [load]);

  const addIep = async () => {
    if (!studentId.trim()) return;
    await tauriApi.eomsUpsertStudentIep({
      student_id: studentId.trim(),
      academic_year: academicYear,
      extra_time_percent: extraPct,
      requires_scribe: scribe ? 1 : 0,
      indic_tts_enabled: tts,
      status: "active",
    });
    setStudentId("");
    load();
  };

  const addGov = async () => {
    if (!entityId.trim()) return;
    await tauriApi.eomsUpsertAssessmentGovernance({
      gov_kind: govKind,
      target_entity_id: entityId.trim(),
      notes: notes.trim(),
      status: govKind === "grade_appeal" ? "open" : "approved",
    });
    setEntityId("");
    setNotes("");
    load();
  };

  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clause 8.5.1.2 — Inclusive Education (IEP / RPwD Act 2016)</h3>
        <div className="grid gap-2 sm:grid-cols-2">
          <input
            value={studentId}
            onChange={(e) => setStudentId(e.target.value)}
            placeholder="Student ID"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
          <input
            type="number"
            min={0}
            max={100}
            value={extraPct}
            onChange={(e) => setExtraPct(Number(e.target.value) || 0)}
            placeholder="Extra time %"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
        </div>
        <div className="flex flex-wrap gap-4 text-xs">
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={scribe} onChange={(e) => setScribe(e.target.checked)} />
            Requires Scribe
          </label>
          <label className="flex items-center gap-1.5">
            <input type="checkbox" checked={tts} onChange={(e) => setTts(e.target.checked)} />
            Indic TTS / Reader
          </label>
        </div>
        <button
          type="button"
          onClick={addIep}
          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
        >
          <Plus className="h-3.5 w-3.5" /> Save IEP Accommodation
        </button>

        <div className="space-y-2 pt-2">
          {ieps.map((r) => (
            <div key={r.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div className="flex justify-between font-medium">
                <span>{String(r.payload.student_id ?? r.id)}</span>
                <span className="rounded bg-[var(--bg-hover)] px-1.5 py-0.5 text-[11px]">
                  IEP: +{String(r.payload.extra_time_percent ?? 0)}% Time
                  {r.payload.requires_scribe ? " / Scribe" : ""}
                </span>
              </div>
              {Boolean(r.payload.accommodation_notes) && (
                <p className="mt-1 text-[var(--text-secondary)]">{String(r.payload.accommodation_notes)}</p>
              )}
            </div>
          ))}
        </div>
      </SurfaceCard>

      <SurfaceCard className="space-y-3 p-4">
        <h3 className="text-sm font-semibold">Clauses 8.3, 8.5.5 &amp; 8.6 — Assessment Integrity &amp; Appeals</h3>
        <div className="grid gap-2 sm:grid-cols-2">
          <select
            value={govKind}
            onChange={(e) => setGovKind(e.target.value)}
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          >
            <option value="curriculum_gate">Curriculum Design Gate</option>
            <option value="coi_declaration">COI Declaration</option>
            <option value="moderation">Moderation Sign-Off</option>
            <option value="result_release">Result Release Auth</option>
            <option value="grade_appeal">Learner Grade Appeal</option>
          </select>
          <input
            value={entityId}
            onChange={(e) => setEntityId(e.target.value)}
            placeholder="Target Test / Plan / Teacher ID"
            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
        </div>
        <input
          value={notes}
          onChange={(e) => setNotes(e.target.value)}
          placeholder="Notes / moderation decision / COI reason"
          className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
        />
        <button
          type="button"
          onClick={addGov}
          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
        >
          <Plus className="h-3.5 w-3.5" /> Record Governance Action
        </button>

        <div className="space-y-2 pt-2">
          {govs.map((g) => (
            <div key={g.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div className="flex justify-between font-medium">
                <span>{String(g.payload.gov_kind ?? "")} — {String(g.payload.target_entity_id ?? g.id)}</span>
                <span className="text-[var(--accent-primary)]">{String(g.payload.status ?? "")}</span>
              </div>
              {Boolean(g.payload.notes) && (
                <p className="mt-1 text-[var(--text-secondary)]">{String(g.payload.notes)}</p>
              )}
            </div>
          ))}
        </div>
      </SurfaceCard>
    </div>
  );
};
