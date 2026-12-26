import React, { useCallback, useEffect, useState } from "react";
import { X, Search } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";

export const EomsAuditTrailDrawer: React.FC<{ open: boolean; onClose: () => void }> = ({
  open,
  onClose,
}) => {
  const [entries, setEntries] = useState<
    Array<{
      id: string;
      event_type: string;
      actor_id: string;
      target_id: string;
      created_at: string;
    }>
  >([]);
  const [search, setSearch] = useState("");
  const [eventType, setEventType] = useState("");

  const load = useCallback(async () => {
    if (!open) return;
    const rows = await tauriApi.eomsQueryAuditTrail({
      eventType: eventType || undefined,
      search: search || undefined,
      limit: 200,
    });
    setEntries(rows);
  }, [open, eventType, search]);

  useEffect(() => {
    load();
  }, [load]);

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/30">
      <div className="flex h-full w-full max-w-lg flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-xl">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
          <div>
            <h2 className="text-sm font-semibold">Immutable System Audit Trail</h2>
            <p className="text-[11px] text-[var(--text-muted)]">
              SQLCipher-backed `audit_logs` across EOMS, IEP, Assessment &amp; DPDP events
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded p-1 hover:bg-[var(--bg-hover)]"
            aria-label="Close audit trail drawer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex gap-2 border-b border-[var(--border-subtle)] p-3">
          <div className="relative flex-1">
            <Search className="absolute left-2.5 top-2 h-3.5 w-3.5 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search actor, target, keyword..."
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] py-1.5 pl-8 pr-2 text-xs"
            />
          </div>
          <input
            value={eventType}
            onChange={(e) => setEventType(e.target.value)}
            placeholder="event_type"
            className="w-36 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
          />
        </div>

        <div className="flex-1 space-y-2 overflow-y-auto p-3">
          {entries.map((e) => (
            <div key={e.id} className="rounded border border-[var(--border-subtle)] p-2.5 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="font-mono font-semibold text-[var(--accent-primary)]">
                  {e.event_type}
                </span>
                <span className="text-[10px] text-[var(--text-muted)]">
                  {e.created_at.slice(0, 19).replace("T", " ")}
                </span>
              </div>
              <div className="mt-1 text-[var(--text-secondary)]">
                Actor: <span className="font-medium">{e.actor_id}</span> • Target:{" "}
                <span className="font-mono">{e.target_id}</span>
              </div>
            </div>
          ))}
          {entries.length === 0 && (
            <div className="py-8 text-center text-xs text-[var(--text-muted)]">
              No matching audit events found.
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
