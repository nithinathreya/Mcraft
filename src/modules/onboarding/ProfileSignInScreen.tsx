import React, { useState } from "react";
import { ArrowLeft, KeyRound, Lock, ShieldCheck } from "lucide-react";
import { getInitials, ROLE_META } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import type { ActiveUserSession, OrganizationProfile, UserProfilePublic } from "@/lib/types";

interface ProfileSignInScreenProps {
  organization: OrganizationProfile | null;
  profiles: UserProfilePublic[];
  onSignedIn: (session: ActiveUserSession) => void;
  onLockVault: () => void;
}

export const ProfileSignInScreen: React.FC<ProfileSignInScreenProps> = ({
  organization,
  profiles,
  onSignedIn,
  onLockVault,
}) => {
  const [selected, setSelected] = useState<UserProfilePublic | null>(null);
  const [pin, setPin] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selected) return;
    setError(null);
    setSubmitting(true);
    try {
      const sess = await tauriApi.signInProfile(selected.id, pin);
      onSignedIn(sess);
    } catch (err) {
      const msg =
        typeof err === "object" && err !== null && "message" in err
          ? String((err as { message: unknown }).message)
          : String(err);
      setError(msg || "Incorrect PIN. Please try again.");
      setPin("");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      data-tauri-drag-region
      className="flex min-h-[100dvh] w-full flex-col items-center justify-center bg-[var(--bg-canvas)] p-3 text-[var(--text-primary)] sm:p-6"
    >
      <div className="w-full max-w-2xl rounded-[var(--radius-xl)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-4 shadow-[var(--shadow-float)] sm:p-7">
        <div className="flex flex-col items-center text-center">
          <div className="flex h-11 w-11 items-center justify-center rounded-full bg-[var(--bg-active)] text-[var(--accent-primary)]">
            <ShieldCheck className="h-5 w-5" />
          </div>
          <h1 className="mt-3 text-lg font-semibold tracking-tight">
            {organization?.school_name || "MCraft Workspace"}
          </h1>
          <div className="mt-1 flex items-center gap-2 text-xs text-[var(--text-secondary)]">
            {organization?.board_code && (
              <span className="rounded-full border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-semibold">
                {organization.board_code}
              </span>
            )}
            <span>Select your profile to sign in</span>
          </div>
        </div>

        {!selected ? (
          <div className="mt-6 grid grid-cols-1 gap-3 sm:grid-cols-2">
            {profiles.map((p) => {
              const meta = ROLE_META[p.role] ?? ROLE_META.subject_teacher;
              const isAdmin = meta.tier === "admin";
              return (
                <button
                  key={p.id}
                  type="button"
                  onClick={() => {
                    setSelected(p);
                    setPin("");
                    setError(null);
                  }}
                  className="flex min-h-[56px] items-center gap-3 rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3.5 text-left transition hover:border-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
                >
                  <div
                    className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-xs font-bold ${
                      isAdmin
                        ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                        : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)]"
                    }`}
                  >
                    {getInitials(p.display_name)}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-sm font-semibold">{p.display_name}</div>
                    <div className="mt-0.5 flex items-center gap-1.5">
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                          isAdmin
                            ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                            : "bg-[var(--bg-hover)] text-[var(--text-secondary)]"
                        }`}
                      >
                        {meta.shortLabel}
                      </span>
                      {p.designation && (
                        <span className="truncate text-[10px] text-[var(--text-muted)]">
                          {p.designation}
                        </span>
                      )}
                    </div>
                  </div>
                </button>
              );
            })}
          </div>
        ) : (
          <form onSubmit={handleSubmit} className="mx-auto mt-6 max-w-xs space-y-4">
            <button
              type="button"
              onClick={() => {
                setSelected(null);
                setPin("");
                setError(null);
              }}
              className="inline-flex items-center gap-1 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              <ArrowLeft className="h-3.5 w-3.5" /> Choose another profile
            </button>

            <div className="flex items-center gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
              <div className="flex h-9 w-9 items-center justify-center rounded-full bg-[var(--accent-primary)] text-xs font-bold text-[var(--text-on-accent)]">
                {getInitials(selected.display_name)}
              </div>
              <div className="min-w-0">
                <div className="truncate text-sm font-semibold">{selected.display_name}</div>
                <div className="text-[10px] text-[var(--text-muted)]">
                  {ROLE_META[selected.role]?.label ?? selected.role}
                </div>
              </div>
            </div>

            {error && (
              <div className="rounded-[var(--radius-md)] bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
                {error}
              </div>
            )}

            {selected.has_pin && (
              <div>
                <label className="mb-1 flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)]">
                  <KeyRound className="h-3.5 w-3.5" /> Enter 4–6 digit PIN
                </label>
                <input
                  autoFocus
                  type="password"
                  inputMode="numeric"
                  maxLength={6}
                  value={pin}
                  onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
                  placeholder="••••"
                  className="h-10 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-center font-mono text-base tracking-[0.35em] focus:border-[var(--border-focus)] focus:outline-none"
                />
              </div>
            )}

            <button
              type="submit"
              disabled={submitting || (selected.has_pin && pin.length < 4)}
              className="w-full rounded-[var(--radius-md)] bg-[var(--accent-primary)] py-2 text-sm font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
            >
              {submitting ? "Signing in…" : "Sign In"}
            </button>
          </form>
        )}

        <div className="mt-6 flex items-center justify-center border-t border-[var(--border-subtle)] pt-4">
          <button
            type="button"
            onClick={onLockVault}
            className="inline-flex items-center gap-1.5 text-xs font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          >
            <Lock className="h-3.5 w-3.5" /> Lock Encrypted Vault
          </button>
        </div>
      </div>
    </div>
  );
};
