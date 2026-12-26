import React, { useState } from "react";
import { AlertTriangle, CheckCircle2, DoorOpen, MapPin } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, TimetableConflict, TimetablePayload } from "@/lib/types";

interface TimetableConflictsPanelProps {
  timetableId: string;
  scheduleStatus: "draft" | "published";
  conflicts: TimetableConflict[];
  onJumpToSlot: (day: string, periodIndex: number) => void;
  onUpdated: (doc: JsonDocument<TimetablePayload>, notice: string) => void;
}

export const TimetableConflictsPanel: React.FC<TimetableConflictsPanelProps> = ({
  timetableId,
  scheduleStatus,
  conflicts,
  onJumpToSlot,
  onUpdated,
}) => {
  const [typeFilter, setTypeFilter] = useState<string>("ALL");
  const [error, setError] = useState<string | null>(null);

  const countBy = (t: string) => conflicts.filter((c) => c.conflict_type === t).length;
  const filtered =
    typeFilter === "ALL" ? conflicts : conflicts.filter((c) => c.conflict_type === typeFilter);

  const handleAutoRoom = async (entryId: string) => {
    setError(null);
    try {
      const updated = await tauriApi.autoAssignFreeRoom(timetableId, entryId);
      onUpdated(updated, "Assigned a free room to resolve the room clash.");
    } catch (err) {
      setError(
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err)
      );
    }
  };

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
        {[
          ["Total", conflicts.length, "ALL"],
          ["Teacher", countBy("TEACHER"), "TEACHER"],
          ["Room", countBy("ROOM"), "ROOM"],
          ["Class", countBy("CLASS"), "CLASS"],
          ["Workload", countBy("WORKLOAD") + countBy("UNAVAILABLE"), "WORKLOAD"],
        ].map(([label, val, key]) => (
          <button
            key={String(key)}
            type="button"
            onClick={() => setTypeFilter(String(key))}
            className={`rounded-[var(--radius-lg)] border p-3 text-left transition ${
              typeFilter === key
                ? "border-[var(--accent-primary)] bg-[var(--bg-active)]"
                : "border-[var(--border-default)] bg-[var(--bg-surface)]"
            }`}
          >
            <p className="text-[11px] text-[var(--text-muted)]">{label}</p>
            <p className="text-xl font-bold">{val}</p>
          </button>
        ))}
      </div>

      {error && (
        <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800">
          {error}
        </div>
      )}

      <SurfaceCard className="p-4 space-y-2">
        <div className="flex items-center justify-between text-xs">
          <span className="font-semibold">
            {scheduleStatus === "published" ? "Published" : "Draft"} Diagnostics ({filtered.length})
          </span>
        </div>

        {filtered.length === 0 ? (
          <div className="flex items-center gap-2 rounded border border-emerald-500/30 bg-emerald-500/10 p-4 text-xs text-emerald-700 dark:text-emerald-300">
            <CheckCircle2 className="h-4 w-4 shrink-0" />
            Zero conflicts found in this view! Ready to publish.
          </div>
        ) : (
          <div className="space-y-2">
            {filtered.map((c, idx) => (
              <div
                key={`${c.conflict_type}_${c.day}_${c.period_index}_${idx}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 text-xs"
              >
                <div className="space-y-0.5">
                  <div className="flex items-center gap-2">
                    <AlertTriangle
                      className={`h-3.5 w-3.5 ${
                        c.severity === "hard" ? "text-rose-600" : "text-amber-600"
                      }`}
                    />
                    <span className="rounded bg-black/5 px-1.5 py-0.5 font-mono text-[10px] font-bold">
                      {c.conflict_type}
                    </span>
                    <span className="text-[10px] uppercase opacity-70">{c.severity}</span>
                  </div>
                  <p>{c.details}</p>
                </div>
                <div className="flex gap-1.5">
                  {c.period_index > 0 && (
                    <button
                      type="button"
                      onClick={() => onJumpToSlot(c.day, c.period_index)}
                      className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-[11px] hover:bg-[var(--bg-hover)]"
                    >
                      <MapPin className="h-3 w-3" /> Jump to Slot
                    </button>
                  )}
                  {c.conflict_type === "ROOM" && scheduleStatus === "draft" && c.entry_ids[0] && (
                    <button
                      type="button"
                      onClick={() => handleAutoRoom(c.entry_ids[0])}
                      className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-on-accent)]"
                    >
                      <DoorOpen className="h-3 w-3" /> Auto-Assign Free Room
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </SurfaceCard>
    </div>
  );
};
