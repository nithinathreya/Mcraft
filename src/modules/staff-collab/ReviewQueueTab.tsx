import React, { useEffect, useState } from "react";
import { CheckCircle2, FileCheck2, MessageSquareWarning, XCircle } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import { canReviewSourcedAssets, isAdminRole } from "@/lib/rbac";
import { useAppStore } from "@/store/appStore";
import type { JsonDocument, SourcingReviewPayload } from "@/lib/types";

export const ReviewQueueTab: React.FC = () => {
  const session = useAppStore((s) => s.activeSession);
  const canReview = canReviewSourcedAssets(session);
  const canPublish = isAdminRole(session);
  const [items, setItems] = useState<JsonDocument<SourcingReviewPayload>[]>([]);
  const [comments, setComments] = useState<Record<string, string>>({});
  const [notice, setNotice] = useState<string | null>(null);

  const load = async () => {
    try {
      const list = await tauriApi.listSourcingReviews();
      setItems(list);
    } catch {
      // ignore if locked
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const act = async (reviewId: string, nextStage: string) => {
    try {
      await tauriApi.transitionSourcingReview(
        reviewId,
        nextStage,
        comments[reviewId]?.trim() || `Transitioned to ${nextStage}`
      );
      setNotice(`Updated review item to "${nextStage}".`);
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

      {items.length === 0 ? (
        <SurfaceCard className="p-8 text-center text-xs text-[var(--text-secondary)]">
          <FileCheck2 className="mx-auto mb-2 h-6 w-6 text-[var(--text-tertiary)]" />
          No content submissions awaiting review. Teachers can submit Collections for 2-level department → admin approval.
        </SurfaceCard>
      ) : (
        <div className="space-y-3">
          {items.map((doc) => {
            const p = doc.payload;
            return (
              <SurfaceCard key={doc.id} className="space-y-2.5 p-4 text-xs">
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <div className="text-sm font-semibold text-[var(--text-primary)]">{p.title}</div>
                    <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">
                      {p.entity_type} · Contributor: {p.contributor_name || p.contributor_id}
                      {p.department ? ` · ${p.department}` : ""}
                    </div>
                  </div>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2.5 py-0.5 text-[10px] font-semibold uppercase text-[var(--accent-primary)]">
                    {p.stage.replace("_", " ")}
                  </span>
                </div>

                {p.history && p.history.length > 0 && (
                  <div className="space-y-1 rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
                    {p.history.map((h, idx) => (
                      <div key={idx} className="flex flex-wrap items-baseline justify-between gap-2 text-[11px]">
                        <span>
                          <strong className="text-[var(--text-primary)]">{h.actor_name || h.actor_id}</strong>{" "}
                          <span className="text-[var(--text-muted)]">
                            ({h.from_stage.replace("_", " ")} → {h.to_stage.replace("_", " ")})
                          </span>
                          {h.comment ? `: ${h.comment}` : ""}
                        </span>
                        <span className="text-[10px] text-[var(--text-tertiary)]">
                          {h.at ? h.at.slice(0, 16).replace("T", " ") : ""}
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                {canReview && p.stage !== "published" && p.stage !== "rejected" && (
                  <div className="flex flex-col gap-2 pt-1 sm:flex-row sm:items-center">
                    <input
                      value={comments[doc.id] ?? ""}
                      onChange={(e) => setComments((c) => ({ ...c, [doc.id]: e.target.value }))}
                      placeholder="Review note / feedback…"
                      className="flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                    />
                    <div className="flex flex-wrap gap-1.5">
                      {p.stage === "submitted" && (
                        <button
                          type="button"
                          onClick={() => void act(doc.id, "dept_review")}
                          className="rounded border border-[var(--border-default)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
                        >
                          Approve L1 (HOD)
                        </button>
                      )}
                      {(p.stage === "dept_review" || p.stage === "submitted") && (
                        <button
                          type="button"
                          onClick={() => void act(doc.id, "changes_requested")}
                          className="inline-flex items-center gap-1 rounded border border-amber-300 bg-amber-50 px-2.5 py-1 font-medium text-amber-800"
                        >
                          <MessageSquareWarning className="h-3 w-3" /> Request Changes
                        </button>
                      )}
                      {canPublish && (
                        <button
                          type="button"
                          onClick={() => void act(doc.id, "published")}
                          className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-2.5 py-1 font-semibold text-white"
                        >
                          <CheckCircle2 className="h-3 w-3" /> Publish (L2)
                        </button>
                      )}
                      {canPublish && (
                        <button
                          type="button"
                          onClick={() => void act(doc.id, "rejected")}
                          className="inline-flex items-center gap-1 rounded border border-red-300 px-2 py-1 text-red-700"
                        >
                          <XCircle className="h-3 w-3" /> Reject
                        </button>
                      )}
                    </div>
                  </div>
                )}
              </SurfaceCard>
            );
          })}
        </div>
      )}
    </div>
  );
};
