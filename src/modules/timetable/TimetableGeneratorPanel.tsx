import React, { useState } from "react";
import { AlertTriangle, CheckCircle2, Loader2, SlidersHorizontal } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type {
  CourseClassPayload,
  GenerationReport,
  JsonDocument,
  TimetablePayload,
} from "@/lib/types";

const ALL_DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

interface TimetableGeneratorPanelProps {
  activeDoc: JsonDocument<TimetablePayload>;
  classes: JsonDocument<CourseClassPayload>[];
  onGenerated: (doc: JsonDocument<TimetablePayload>, notice: string) => void;
}

export const TimetableGeneratorPanel: React.FC<TimetableGeneratorPanelProps> = ({
  activeDoc,
  classes,
  onGenerated,
}) => {
  const [scope, setScope] = useState<"all" | "single">("all");
  const [targetClassId, setTargetClassId] = useState<string>(classes[0]?.id ?? "");
  const [workingDays, setWorkingDays] = useState<string[]>(
    activeDoc.payload.working_days.length > 0 ? activeDoc.payload.working_days : ALL_DAYS
  );
  const [periodsPerDay, setPeriodsPerDay] = useState<number>(8);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [report, setReport] = useState<GenerationReport | null>(null);

  const toggleDay = (d: string) => {
    setWorkingDays((prev) =>
      prev.includes(d) ? prev.filter((x) => x !== d) : [...prev, d]
    );
  };

  const handleGenerate = async () => {
    setBusy(true);
    setError(null);
    setReport(null);
    try {
      const res = await tauriApi.generateClassTimetableDraft({
        timetableId: activeDoc.id,
        classId: scope === "single" ? targetClassId : null,
        workingDays,
        periodsPerDay,
      });
      setReport(res);
      onGenerated(
        res.timetable,
        `Generated Draft with ${res.scheduled_count} periods (${res.conflicts.length} conflict(s), ${res.unscheduled_subjects.length} unscheduled).`
      );
    } catch (err) {
      setError(
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err)
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="space-y-4 p-4">
        <div>
          <h2 className="text-sm font-semibold">Constraint-Based Timetable Generator</h2>
          <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
            Generates a draft schedule locking existing classes&rsquo; teacher &amp; room slots and pairing lab subjects with labs.
          </p>
        </div>

        <div className="grid grid-cols-1 gap-4 text-xs lg:grid-cols-2">
          <div className="space-y-2">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Generation Scope
            </span>
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => setScope("all")}
                className={`h-9 whitespace-nowrap rounded-[var(--radius-sm)] border px-3 text-xs font-medium transition ${
                  scope === "all"
                    ? "border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                All Classes (Master)
              </button>
              <button
                type="button"
                onClick={() => setScope("single")}
                className={`h-9 whitespace-nowrap rounded-[var(--radius-sm)] border px-3 text-xs font-medium transition ${
                  scope === "single"
                    ? "border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                    : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                Single Class
              </button>
            </div>
            {scope === "single" && (
              <select
                value={targetClassId}
                onChange={(e) => setTargetClassId(e.target.value)}
                className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs"
              >
                {classes.filter((c) => c.payload.is_archived === 0).map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.payload.name} ({c.payload.subjects.length} subjects)
                  </option>
                ))}
              </select>
            )}
          </div>

          <div className="space-y-3">
            <div className="space-y-1.5">
              <label className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Periods / Day <span className="font-normal normal-case">(KVS/CBSE default: 8)</span>
              </label>
              <input
                type="number"
                min={4}
                max={10}
                value={periodsPerDay}
                onChange={(e) => setPeriodsPerDay(Math.max(4, Math.min(10, Number(e.target.value) || 8)))}
                className="h-9 w-28 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium tabular-nums"
              />
            </div>

            <div className="space-y-1.5">
              <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Working Days
              </span>
              <div className="grid grid-cols-6 gap-1.5">
                {ALL_DAYS.map((d) => (
                  <button
                    key={d}
                    type="button"
                    onClick={() => toggleDay(d)}
                    className={`h-8 rounded-[var(--radius-sm)] border text-[11px] font-medium transition ${
                      workingDays.includes(d)
                        ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                        : "border-[var(--border-default)] bg-[var(--bg-canvas)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    {d}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </div>

        {error && (
          <div className="rounded-[var(--radius-sm)] border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800 dark:border-rose-900 dark:bg-rose-950/40 dark:text-rose-200">
            {error}
          </div>
        )}

        <div className="flex justify-end border-t border-[var(--border-subtle)] pt-3">
          <button
            type="button"
            disabled={busy || workingDays.length === 0 || (scope === "single" && !targetClassId)}
            onClick={handleGenerate}
            className="inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-4 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            {busy ? <Loader2 className="h-4 w-4 animate-spin" /> : <SlidersHorizontal className="h-4 w-4" />}
            Generate Draft Schedule
          </button>
        </div>
      </SurfaceCard>

      {report && (
        <SurfaceCard className="p-5 space-y-3 text-xs">
          <div className="flex items-center gap-2 font-semibold">
            {report.conflicts.filter((c) => c.severity === "hard").length === 0 ? (
              <CheckCircle2 className="h-4 w-4 text-emerald-600" />
            ) : (
              <AlertTriangle className="h-4 w-4 text-amber-600" />
            )}
            Generation Report: {report.scheduled_count} total periods placed
          </div>
          {report.unscheduled_subjects.length > 0 && (
            <div className="space-y-1 rounded border border-amber-300 bg-amber-50 p-3 text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200">
              <p className="font-semibold">Unscheduled Subjects ({report.unscheduled_subjects.length})</p>
              <ul className="list-disc pl-5 space-y-0.5">
                {report.unscheduled_subjects.map((u, i) => (
                  <li key={i}>{u}</li>
                ))}
              </ul>
            </div>
          )}
          {report.conflicts.length > 0 && (
            <div className="space-y-1 rounded border border-rose-300 bg-rose-50 p-3 text-rose-900 dark:border-rose-800 dark:bg-rose-950/40 dark:text-rose-200">
              <p className="font-semibold">Conflicts Detected ({report.conflicts.length})</p>
              <ul className="list-disc pl-5 space-y-0.5">
                {report.conflicts.slice(0, 10).map((c, i) => (
                  <li key={i}>
                    <strong>[{c.conflict_type}]</strong> {c.details}
                  </li>
                ))}
              </ul>
            </div>
          )}
        </SurfaceCard>
      )}
    </div>
  );
};
