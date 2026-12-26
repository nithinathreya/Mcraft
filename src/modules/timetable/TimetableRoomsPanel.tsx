import React, { useState } from "react";
import { DoorOpen, Plus, Trash2, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, RoomPayload, TimetableEntry } from "@/lib/types";

interface TimetableRoomsPanelProps {
  rooms: JsonDocument<RoomPayload>[];
  entries: TimetableEntry[];
  totalWeeklySlots: number;
  onRefresh: () => Promise<void>;
}

export const TimetableRoomsPanel: React.FC<TimetableRoomsPanelProps> = ({
  rooms,
  entries,
  totalWeeklySlots,
  onRefresh,
}) => {
  const [form, setForm] = useState<RoomPayload>({
    room_code: "",
    name: "",
    room_type: "classroom",
    capacity: 40,
  });
  const [busy, setBusy] = useState(false);
  const [typeMenuOpen, setTypeMenuOpen] = useState(false);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!form.room_code.trim() || !form.name.trim()) return;
    setBusy(true);
    try {
      await tauriApi.saveTimetableRoom({
        ...form,
        room_code: form.room_code.trim().toUpperCase(),
        name: form.name.trim(),
      });
      setForm({ room_code: "", name: "", room_type: "classroom", capacity: 40 });
      await onRefresh();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
      <SurfaceCard className="space-y-3 p-4 lg:col-span-4">
        <h3 className="flex items-center gap-1.5 text-sm font-semibold">
          <Plus className="h-4 w-4 text-[var(--accent-primary)]" /> Add Room / Lab
        </h3>
        <form onSubmit={handleSave} className="space-y-2.5 text-xs">
          <label className="block space-y-1">
            <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Room Code
            </span>
            <input
              value={form.room_code}
              onChange={(e) => setForm((f) => ({ ...f, room_code: e.target.value }))}
              placeholder="e.g. LAB-1, R204"
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 placeholder:text-[var(--text-muted)]"
            />
          </label>
          <label className="block space-y-1">
            <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Room Name
            </span>
            <input
              value={form.name}
              onChange={(e) => setForm((f) => ({ ...f, name: e.target.value }))}
              placeholder="e.g. Physics Lab"
              className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 placeholder:text-[var(--text-muted)]"
            />
          </label>
          <div className="grid grid-cols-2 gap-2">
            <div className="space-y-1">
              <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Type
              </span>
              <div className="relative">
                <button
                  type="button"
                  aria-label="Room Type"
                  aria-haspopup="listbox"
                  aria-expanded={typeMenuOpen}
                  onClick={() => setTypeMenuOpen((o) => !o)}
                  className="flex h-8 w-full items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs capitalize text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <span>{form.room_type}</span>
                  <ChevronDown
                    className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                      typeMenuOpen ? "rotate-180" : ""
                    }`}
                  />
                </button>
                {typeMenuOpen && (
                  <>
                    <div className="fixed inset-0 z-20" onClick={() => setTypeMenuOpen(false)} />
                    <div
                      role="listbox"
                      className="absolute start-0 z-30 mt-1 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                    >
                      {(["classroom", "lab", "auditorium", "library"] as const).map((rt) => (
                        <button
                          key={rt}
                          type="button"
                          role="option"
                          aria-selected={form.room_type === rt}
                          onClick={() => {
                            setForm((f) => ({ ...f, room_type: rt }));
                            setTypeMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs capitalize transition ${
                            form.room_type === rt
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span>{rt}</span>
                          {form.room_type === rt && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      ))}
                    </div>
                  </>
                )}
              </div>
            </div>
            <label className="block space-y-1">
              <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Capacity
              </span>
              <input
                type="number"
                min={1}
                value={form.capacity}
                onChange={(e) => setForm((f) => ({ ...f, capacity: Number(e.target.value) || 40 }))}
                className="h-8 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 tabular-nums"
              />
            </label>
          </div>
          <button
            type="submit"
            disabled={busy || !form.room_code.trim() || !form.name.trim()}
            className="inline-flex h-8 w-full items-center justify-center rounded-[var(--radius-sm)] bg-[var(--accent-primary)] font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            Save Room
          </button>
        </form>
      </SurfaceCard>

      <SurfaceCard className="p-4 space-y-3 lg:col-span-8">
        <h3 className="flex items-center gap-1.5 text-sm font-semibold">
          <DoorOpen className="h-4 w-4 text-[var(--accent-primary)]" />
          Rooms &amp; Labs ({rooms.length})
        </h3>
        {rooms.length === 0 ? (
          <p className="text-xs text-[var(--text-muted)]">
            No rooms added yet. Add classrooms and labs to enable clash-free room allocation.
          </p>
        ) : (
          <div className="space-y-2">
            {rooms.map((r) => {
              const used = entries.filter(
                (e) =>
                  e.room_id === r.id ||
                  e.room_id.toUpperCase() === r.payload.room_code.toUpperCase()
              ).length;
              const pct = Math.min(100, Math.round((used / Math.max(1, totalWeeklySlots)) * 100));
              return (
                <div
                  key={r.id}
                  className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 text-xs space-y-1.5"
                >
                  <div className="flex items-center justify-between">
                    <div>
                      <span className="font-mono font-bold">{r.payload.room_code}</span>{" "}
                      <span className="font-medium">{r.payload.name}</span>{" "}
                      <span className="rounded bg-black/5 px-1.5 py-0.5 text-[10px] capitalize">
                        {r.payload.room_type}
                      </span>
                    </div>
                    <div className="flex items-center gap-3">
                      <span className="text-[11px] text-[var(--text-muted)]">
                        Cap {r.payload.capacity} • {used}/{totalWeeklySlots} ({pct}%)
                      </span>
                      <button
                        type="button"
                        onClick={async () => {
                          await tauriApi.deleteTimetableRoom(r.id);
                          await onRefresh();
                        }}
                        className="text-rose-500 hover:text-rose-700"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-black/10">
                    <div
                      className="h-full rounded-full bg-[var(--accent-primary)]"
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </SurfaceCard>
    </div>
  );
};
