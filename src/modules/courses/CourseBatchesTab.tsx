import React, { useEffect, useState } from "react";
import { Award, CheckCircle2, Plus, Users } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ResponsiveScrollTable } from "@/components/common/ResponsiveScrollTable";
import { tauriApi } from "@/lib/tauriApi";
import type { ContentCollectionPayload, CourseBatchPayload, JsonDocument } from "@/lib/types";

export const CourseBatchesTab: React.FC = () => {
  const [collections, setCollections] = useState<JsonDocument<ContentCollectionPayload>[]>([]);
  const [batches, setBatches] = useState<JsonDocument<CourseBatchPayload>[]>([]);
  const [name, setName] = useState("");
  const [collectionId, setCollectionId] = useState("");
  const [startDate, setStartDate] = useState("2026-06-01");
  const [endDate, setEndDate] = useState("2026-09-30");
  const [meritPct, setMeritPct] = useState("70");
  const [autoIssue, setAutoIssue] = useState(true);
  const [notice, setNotice] = useState<string | null>(null);

  const load = async () => {
    try {
      const [cols, bats] = await Promise.all([
        tauriApi.listContentCollections(),
        tauriApi.listCourseBatches(),
      ]);
      const trackable = cols.filter((c) => c.payload.is_trackable);
      setCollections(trackable);
      if (!collectionId && trackable[0]) setCollectionId(trackable[0].id);
      setBatches(bats);
    } catch {
      // ignore if locked
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const createBatch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim() || !collectionId) return;
    await tauriApi.upsertCourseBatch({
      collection_id: collectionId,
      name: name.trim(),
      enrollment_type: "open",
      status: "open",
      start_date: startDate,
      end_date: endDate,
      mentor_ids: [],
      academic_year: "2026-2027",
      completion_rule: {
        min_progress_percent: 100,
        min_score_percent: null,
        auto_issue_credential: autoIssue,
      },
      merit_rule: {
        min_progress_percent: 100,
        min_score_percent: Number(meritPct) || 70,
        auto_issue_credential: autoIssue,
      },
      learners: [],
    });
    setName("");
    setNotice("Course batch created.");
    await load();
  };

  const evaluateBatch = async (batchId: string) => {
    try {
      const res = await tauriApi.evaluateBatchCompletion(batchId);
      setNotice(
        `Evaluated: ${res.completed_count} completed, ${res.merit_count} merit, ${res.cpd_entries_logged} CPD hours auto-logged, ${res.credentials_issued} certificates issued.`
      );
      await load();
    } catch (e) {
      setNotice(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="space-y-4">
      {notice && (
        <div className="rounded-[var(--radius-md)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-3 py-2 text-xs text-[var(--accent-primary)]">
          {notice}
        </div>
      )}

      <SurfaceCard className="p-4">
        <div className="mb-3 flex items-center gap-2 text-sm font-semibold text-[var(--text-primary)]">
          <Users className="h-4 w-4 text-[var(--accent-primary)]" />
          Create Trackable Course Batch / NEP CPD Cohort
        </div>
        <form onSubmit={createBatch} className="grid grid-cols-1 gap-2.5 text-xs sm:grid-cols-6">
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Batch name (e.g. Term 1 Science Cohort)"
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:col-span-2"
          />
          <select
            value={collectionId}
            onChange={(e) => setCollectionId(e.target.value)}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 sm:col-span-2"
          >
            <option value="">Select trackable collection…</option>
            {collections.map((c) => (
              <option key={c.id} value={c.id}>
                {c.payload.title}
              </option>
            ))}
          </select>
          <input
            type="date"
            value={startDate}
            onChange={(e) => setStartDate(e.target.value)}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
          />
          <input
            type="date"
            value={endDate}
            onChange={(e) => setEndDate(e.target.value)}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5"
          />
          <div className="flex items-center gap-2 sm:col-span-2">
            <span className="text-[var(--text-secondary)]">Merit ≥</span>
            <input
              type="number"
              min="40"
              max="100"
              value={meritPct}
              onChange={(e) => setMeritPct(e.target.value)}
              className="w-16 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
            />
            <span className="text-[var(--text-secondary)]">%</span>
          </div>
          <label className="flex items-center gap-2 text-[var(--text-secondary)] sm:col-span-3">
            <input
              type="checkbox"
              checked={autoIssue}
              onChange={(e) => setAutoIssue(e.target.checked)}
              className="accent-[var(--accent-primary)]"
            />
            Auto-issue signed Ed25519 Completion / Merit / CPD certificates
          </label>
          <button
            type="submit"
            disabled={!name.trim() || !collectionId}
            className="inline-flex items-center justify-center gap-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 font-semibold text-white disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" /> Add Batch
          </button>
        </form>
      </SurfaceCard>

      <SurfaceCard className="p-4">
        <ResponsiveScrollTable>
          <table className="w-full min-w-[600px] text-left text-xs">
            <thead>
              <tr className="border-b border-[var(--border-subtle)] text-[10px] uppercase text-[var(--text-tertiary)]">
                <th className="py-2 pe-3">Batch</th>
                <th className="py-2 pe-3">Window</th>
                <th className="py-2 pe-3">Learners</th>
                <th className="py-2 pe-3">Completed</th>
                <th className="py-2 pe-3">Status</th>
                <th className="py-2 text-end">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {batches.length === 0 ? (
                <tr>
                  <td colSpan={6} className="py-6 text-center text-[var(--text-secondary)]">
                    No batches yet. Create a trackable collection first, then launch a cohort here.
                  </td>
                </tr>
              ) : (
                batches.map((b) => {
                  const completed = b.payload.learners.filter((l) => l.completed).length;
                  return (
                    <tr key={b.id}>
                      <td className="py-2.5 pe-3 font-medium text-[var(--text-primary)]">{b.payload.name}</td>
                      <td className="py-2.5 pe-3 text-[var(--text-secondary)]">
                        {b.payload.start_date} → {b.payload.end_date}
                      </td>
                      <td className="py-2.5 pe-3">{b.payload.learners.length}</td>
                      <td className="py-2.5 pe-3">
                        <span className="inline-flex items-center gap-1 text-[var(--accent-primary)]">
                          <CheckCircle2 className="h-3.5 w-3.5" /> {completed}
                        </span>
                      </td>
                      <td className="py-2.5 pe-3 uppercase text-[10px] text-[var(--text-secondary)]">
                        {b.payload.status}
                      </td>
                      <td className="py-2.5 text-end">
                        <button
                          type="button"
                          onClick={() => void evaluateBatch(b.id)}
                          className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 py-1 text-[11px] font-medium text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-white"
                        >
                          <Award className="h-3 w-3" /> Evaluate & Issue
                        </button>
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </ResponsiveScrollTable>
      </SurfaceCard>
    </div>
  );
};
