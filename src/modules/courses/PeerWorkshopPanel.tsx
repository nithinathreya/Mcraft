import React, { useCallback, useEffect, useState } from "react";
import { Users, Shuffle, CheckCircle2 } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, PeerReviewPayload, StudentPayload } from "@/lib/types";

interface PeerWorkshopPanelProps {
  assignmentId: string;
  students: JsonDocument<StudentPayload>[];
}

export const PeerWorkshopPanel: React.FC<PeerWorkshopPanelProps> = ({
  assignmentId,
  students,
}) => {
  const [reviews, setReviews] = useState<JsonDocument<PeerReviewPayload>[]>([]);
  const [perStudent, setPerStudent] = useState(2);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    if (!assignmentId) return;
    const list = await tauriApi.listPeerReviews(assignmentId);
    setReviews(list);
  }, [assignmentId]);

  useEffect(() => {
    load();
  }, [load]);

  const studentName = (id: string) =>
    students.find((s) => s.id === id)?.payload.full_name ?? id;

  const handleAllocate = async () => {
    if (students.length < 2) return;
    setBusy(true);
    try {
      const created = await tauriApi.createPeerWorkshop(
        assignmentId,
        students.map((s) => s.id),
        perStudent
      );
      setReviews(created);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="flex flex-wrap items-center justify-between gap-3 p-4 text-xs">
        <div className="flex items-center gap-2">
          <Users className="h-4 w-4 text-[var(--accent-primary)]" />
          <span className="font-semibold">NEP 2020 Peer Assessment Workshop</span>
        </div>
        <div className="flex items-center gap-2">
          <label className="text-[var(--text-muted)]">
            Reviewers / student:
            <input
              type="number"
              min={1}
              max={5}
              value={perStudent}
              onChange={(e) => setPerStudent(Math.max(1, Number(e.target.value)))}
              className="ml-1.5 w-14 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 tabular-nums"
            />
          </label>
          <button
            type="button"
            disabled={busy || students.length < 2}
            onClick={handleAllocate}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)] disabled:opacity-50"
          >
            <Shuffle className="h-3.5 w-3.5" /> Allocate Peers
          </button>
        </div>
      </SurfaceCard>

      <SurfaceCard className="divide-y divide-[var(--border-subtle)] text-xs">
        {reviews.length === 0 ? (
          <div className="p-6 text-center text-[var(--text-muted)]">
            No peer review pairs allocated yet. Click Allocate Peers to assign round-robin reviews.
          </div>
        ) : (
          reviews.map((r) => (
            <div key={r.id} className="flex items-center justify-between gap-3 px-4 py-2.5">
              <div>
                <span className="font-medium">{studentName(r.payload.reviewer_id)}</span>
                <span className="text-[var(--text-muted)]"> reviews </span>
                <span className="font-medium">{studentName(r.payload.author_id)}</span>
              </div>
              <div className="flex items-center gap-2">
                {r.payload.score !== null && r.payload.score !== undefined && (
                  <span className="font-semibold tabular-nums">
                    {r.payload.score} / {r.payload.max_score ?? 10}
                  </span>
                )}
                <span
                  className={`inline-flex items-center gap-1 rounded-[var(--radius-sm)] px-2 py-0.5 text-[11px] font-medium capitalize ${
                    r.payload.status === "submitted"
                      ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                      : "bg-[var(--bg-hover)] text-[var(--text-secondary)]"
                  }`}
                >
                  {r.payload.status === "submitted" && <CheckCircle2 className="h-3 w-3" />}
                  {r.payload.status}
                </span>
              </div>
            </div>
          ))
        )}
      </SurfaceCard>
    </div>
  );
};
