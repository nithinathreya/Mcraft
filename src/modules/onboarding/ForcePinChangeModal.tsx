import React, { useState } from "react";
import { KeyRound } from "lucide-react";
import { tauriApi } from "@/lib/tauriApi";
import type { ActiveUserSession } from "@/lib/types";

interface ForcePinChangeModalProps {
  session: ActiveUserSession;
  onUpdated: (session: ActiveUserSession) => void;
}

export const ForcePinChangeModal: React.FC<ForcePinChangeModalProps> = ({ session, onUpdated }) => {
  const [currentPin, setCurrentPin] = useState("");
  const [newPin, setNewPin] = useState("");
  const [confirmPin, setConfirmPin] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    if (!/^\d{4,6}$/.test(newPin)) {
      setError("New PIN must be 4 to 6 numeric digits.");
      return;
    }
    if (newPin !== confirmPin) {
      setError("New PIN confirmation does not match.");
      return;
    }
    setSaving(true);
    try {
      const next = await tauriApi.updateMyPin(currentPin, newPin);
      onUpdated(next);
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setError(msg || "Could not update PIN.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-sm">
      <div className="w-full max-w-sm rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-6 shadow-[var(--shadow-float)]">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-full bg-[var(--bg-active)] text-[var(--accent-primary)]">
            <KeyRound className="h-4 w-4" />
          </div>
          <div>
            <h2 className="text-sm font-semibold">Set Your Personal PIN</h2>
            <p className="text-[11px] text-[var(--text-muted)]">
              Welcome, {session.display_name}. Replace your temporary PIN to continue.
            </p>
          </div>
        </div>

        {error && (
          <div className="mt-3 rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
            {error}
          </div>
        )}

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          <div>
            <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
              Current Temporary PIN
            </label>
            <input
              type="password"
              inputMode="numeric"
              maxLength={6}
              value={currentPin}
              onChange={(e) => setCurrentPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
              className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.2em]"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
              New PIN (4–6 digits)
            </label>
            <input
              type="password"
              inputMode="numeric"
              maxLength={6}
              value={newPin}
              onChange={(e) => setNewPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
              className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.2em]"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-[var(--text-secondary)]">
              Confirm New PIN
            </label>
            <input
              type="password"
              inputMode="numeric"
              maxLength={6}
              value={confirmPin}
              onChange={(e) => setConfirmPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
              className="h-9 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-mono text-sm tracking-[0.2em]"
            />
          </div>
          <button
            type="submit"
            disabled={saving}
            className="w-full rounded-[var(--radius-md)] bg-[var(--accent-primary)] py-2 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            {saving ? "Saving…" : "Update PIN & Continue"}
          </button>
        </form>
      </div>
    </div>
  );
};
