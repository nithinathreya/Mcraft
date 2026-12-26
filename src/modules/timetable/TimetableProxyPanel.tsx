import React, { useEffect, useState } from "react";
import { UserCheck, X, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type {
  JsonDocument,
  ProxyCandidate,
  TeacherPayload,
  TimetableEntry,
  TimetablePayload,
} from "@/lib/types";

interface TimetableProxyPanelProps {
  activeDoc: JsonDocument<TimetablePayload>;
  teachers: JsonDocument<TeacherPayload>[];
  onUpdated: (doc: JsonDocument<TimetablePayload>, notice: string) => void;
}

export const TimetableProxyPanel: React.FC<TimetableProxyPanelProps> = ({
  activeDoc,
  teachers,
  onUpdated,
}) => {
  const [absentTeacherId, setAbsentTeacherId] = useState(teachers[0]?.id ?? "");
  const [day, setDay] = useState(activeDoc.payload.working_days[0] ?? "Mon");
  const [proxyDate, setProxyDate] = useState(new Date().toISOString().slice(0, 10));
  const [suggestions, setSuggestions] = useState<Record<string, ProxyCandidate[]>>({});
  const [openMenu, setOpenMenu] = useState<"teacher" | "day" | null>(null);

  const absentTeacher = teachers.find((t) => t.id === absentTeacherId);
  const affected = activeDoc.payload.entries
    .filter(
      (e) =>
        e.day === day &&
        (e.teacher_id === absentTeacherId ||
          (absentTeacher &&
            e.teacher_id.toLowerCase() === absentTeacher.payload.full_name.toLowerCase()))
    )
    .sort((a, b) => a.period_index - b.period_index);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      const map: Record<string, ProxyCandidate[]> = {};
      for (const e of affected) {
        try {
          map[e.id] = await tauriApi.suggestProxyTeacher({
            timetableId: activeDoc.id,
            day: e.day,
            periodIndex: e.period_index,
            absentTeacherId,
            subjectCode: e.subject_code,
          });
        } catch {
          map[e.id] = [];
        }
      }
      if (!cancelled) setSuggestions(map);
    })();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeDoc.id, absentTeacherId, day, activeDoc.payload.entries.length]);

  const handleAssign = async (entry: TimetableEntry, proxyId: string, proxyName: string) => {
    const updated = await tauriApi.assignProxySlot({
      timetableId: activeDoc.id,
      entryId: entry.id,
      proxyTeacherId: proxyId,
      proxyDate,
    });
    onUpdated(updated, `Assigned ${proxyName} as proxy for Period ${entry.period_index}.`);
  };

  return (
    <SurfaceCard className="space-y-4 p-4">
      <div className="grid grid-cols-1 gap-3 text-xs sm:grid-cols-3">
        <div className="space-y-1">
          <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Absent Teacher
          </span>
          <div className="relative">
            <button
              type="button"
              aria-label="Absent Teacher"
              aria-haspopup="listbox"
              aria-expanded={openMenu === "teacher"}
              onClick={() => setOpenMenu(openMenu === "teacher" ? null : "teacher")}
              className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <span className="truncate">
                {teachers.find((t) => t.id === absentTeacherId)?.payload.full_name ??
                  (teachers.length === 0 ? "No teachers added" : "Select teacher")}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  openMenu === "teacher" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openMenu === "teacher" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1 max-h-60 w-full min-w-[180px] overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                >
                  {teachers.length === 0 && (
                    <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No teachers added</div>
                  )}
                  {teachers.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      role="option"
                      aria-selected={absentTeacherId === t.id}
                      onClick={() => {
                        setAbsentTeacherId(t.id);
                        setOpenMenu(null);
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        absentTeacherId === t.id
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">{t.payload.full_name}</span>
                      {absentTeacherId === t.id && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>
        <div className="space-y-1">
          <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Day
          </span>
          <div className="relative">
            <button
              type="button"
              aria-label="Day"
              aria-haspopup="listbox"
              aria-expanded={openMenu === "day"}
              onClick={() => setOpenMenu(openMenu === "day" ? null : "day")}
              className="flex h-8 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <span>{day}</span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  openMenu === "day" ? "rotate-180" : ""
                }`}
              />
            </button>
            {openMenu === "day" && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                >
                  {activeDoc.payload.working_days.map((d) => (
                    <button
                      key={d}
                      type="button"
                      role="option"
                      aria-selected={day === d}
                      onClick={() => {
                        setDay(d);
                        setOpenMenu(null);
                      }}
                      className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                        day === d
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span>{d}</span>
                      {day === d && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>
        <label className="block space-y-1">
          <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Date
          </span>
          <input
            type="date"
            value={proxyDate}
            onChange={(e) => setProxyDate(e.target.value)}
            className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs tabular-nums"
          />
        </label>
      </div>

      {affected.length === 0 ? (
        <p className="rounded-[var(--radius-sm)] bg-[var(--bg-canvas)] px-3 py-4 text-center text-xs text-[var(--text-muted)]">
          No scheduled periods for this teacher on {day}.
        </p>
      ) : (
        <div className="space-y-3">
          {affected.map((e) => {
            const cands = suggestions[e.id] || [];
            return (
              <div
                key={e.id}
                className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 text-xs space-y-2"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <span className="font-mono font-bold">Period {e.period_index}</span> •{" "}
                    <span className="font-semibold">{e.subject_code}</span> • {e.class_id} • Room{" "}
                    {e.room_id}
                  </div>
                  {e.proxy_teacher_id && (
                    <span className="inline-flex items-center gap-1 rounded bg-amber-500/15 px-2 py-0.5 text-[10px] font-bold text-amber-700 dark:text-amber-300">
                      <UserCheck className="h-3 w-3" /> PROXY SET
                      <button
                        type="button"
                        onClick={async () => {
                          const updated = await tauriApi.clearProxySlot(activeDoc.id, e.id);
                          onUpdated(updated, `Cleared proxy for Period ${e.period_index}.`);
                        }}
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </span>
                  )}
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {cands.length === 0 ? (
                    <span className="text-[11px] text-[var(--text-muted)]">
                      No free teachers found for this slot.
                    </span>
                  ) : (
                    cands.slice(0, 5).map((c) => (
                      <button
                        key={c.teacher_id}
                        type="button"
                        onClick={() => handleAssign(e, c.teacher_id, c.full_name)}
                        className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-[11px] hover:border-[var(--accent-primary)]"
                      >
                        {c.full_name}{" "}
                        {c.teaches_subject && (
                          <span className="text-emerald-600 font-semibold">★ subj</span>
                        )}{" "}
                        <span className="opacity-60">({c.periods_today} today)</span>
                      </button>
                    ))
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </SurfaceCard>
  );
};
