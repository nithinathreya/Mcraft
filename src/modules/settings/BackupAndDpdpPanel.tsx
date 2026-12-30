import React, { useEffect, useState } from "react";
import { ShieldCheck, Download, Trash2, ChevronDown, Check, KeyRound, Activity } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { tauriApi } from "@/lib/tauriApi";
import type { IssuerKeySummary, JsonDocument, StudentPayload, TelemetrySettings, TelemetrySummary } from "@/lib/types";

export const BackupAndDpdpPanel: React.FC = () => {
  const [students, setStudents] = useState<JsonDocument<StudentPayload>[]>([]);
  const [studentId, setStudentId] = useState("");
  const [reason, setReason] = useState("Parent DPDP erasure request");
  const [toast, setToast] = useState<string | null>(null);
  const [studentMenuOpen, setStudentMenuOpen] = useState(false);
  const [telSettings, setTelSettings] = useState<TelemetrySettings>({ enabled: true, retention_days: 180 });
  const [telSummary, setTelSummary] = useState<TelemetrySummary | null>(null);
  const [signingKey, setSigningKey] = useState<IssuerKeySummary | null>(null);
  const [confirmPurge, setConfirmPurge] = useState(false);

  useEffect(() => {
    tauriApi
      .listStudents()
      .then(setStudents)
      .catch(() => {});
    tauriApi.getTelemetrySettings().then(setTelSettings).catch(() => {});
    tauriApi.getTelemetrySummary(30).then(setTelSummary).catch(() => {});
    tauriApi.ensureSchoolSigningKey().then(setSigningKey).catch(() => {});
  }, []);

  const saveTelemetry = async (next: TelemetrySettings) => {
    try {
      const saved = await tauriApi.updateTelemetrySettings(next);
      setTelSettings(saved);
      setToast("Updated local telemetry preferences.");
    } catch (e) {
      setToast(e instanceof Error ? e.message : String(e));
    }
  };

  const handlePurgeTelemetry = async () => {
    const deleted = await tauriApi.purgeAllTelemetry();
    setConfirmPurge(false);
    setTelSummary(await tauriApi.getTelemetrySummary(30).catch(() => null));
    setToast(`Purged ${deleted} local telemetry event(s).`);
  };

  const handleExportPublicKey = async () => {
    const doc = await tauriApi.exportIssuerPublicKey();
    const blob = new Blob([JSON.stringify(doc, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "mcraft-issuer-public-key.json";
    a.click();
    URL.revokeObjectURL(url);
    setToast("Exported school Ed25519 issuer public key JSON.");
  };

  const handleExport = async () => {
    if (!studentId) return;
    const dossier = await tauriApi.dpdpExportStudentData(studentId);
    const blob = new Blob([JSON.stringify(dossier, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `dpdp-dossier-${studentId}.json`;
    a.click();
    URL.revokeObjectURL(url);
    setToast("Exported DPDP Act 2023 student data dossier.");
  };

  const handleErase = async () => {
    if (!studentId || !reason.trim()) return;
    await tauriApi.dpdpEraseStudentData(studentId, reason.trim());
    setToast("Student PII anonymized and recorded in audit_logs (aggregate stats preserved).");
    const updated = await tauriApi.listStudents();
    setStudents(updated);
  };

  const selectedStudent = students.find((s) => s.id === studentId);

  return (
    <SurfaceCard className="space-y-3.5 p-4 text-xs">
      <div className="flex items-center gap-2 text-sm font-semibold">
        <ShieldCheck className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
        <span>DPDP Act 2023 — Student Data Export &amp; Erasure</span>
      </div>

      {toast && (
        <div className="rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-3 py-2 text-[var(--status-success)]">
          {toast}
        </div>
      )}

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
        <div className="space-y-1">
          <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Student
          </span>
          <div className="relative">
            <button
              type="button"
              aria-label="Student"
              aria-haspopup="listbox"
              aria-expanded={studentMenuOpen}
              onClick={() => setStudentMenuOpen((prev) => !prev)}
              className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
            >
              <span className={`truncate ${selectedStudent ? "" : "text-[var(--text-muted)]"}`}>
                {selectedStudent
                  ? `${selectedStudent.payload.full_name} (${selectedStudent.payload.roll_no})`
                  : "Select student…"}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                  studentMenuOpen ? "rotate-180" : ""
                }`}
              />
            </button>
            {studentMenuOpen && (
              <>
                <div className="fixed inset-0 z-20" onClick={() => setStudentMenuOpen(false)} />
                <div
                  role="listbox"
                  className="absolute start-0 z-30 mt-1.5 max-h-60 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                >
                  {students.length === 0 ? (
                    <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">
                      No students found
                    </div>
                  ) : (
                    students.map((s) => {
                      const isSelected = s.id === studentId;
                      return (
                        <button
                          key={s.id}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={() => {
                            setStudentId(s.id);
                            setStudentMenuOpen(false);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">
                            {s.payload.full_name} ({s.payload.roll_no})
                          </span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })
                  )}
                </div>
              </>
            )}
          </div>
        </div>
        <label className="block space-y-1">
          <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
            Erasure Reason
          </span>
          <input
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            placeholder="Erasure reason (logged to audit)"
            className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium"
          />
        </label>
      </div>

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          disabled={!studentId}
          onClick={handleExport}
          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
        >
          <Download className="h-3.5 w-3.5 shrink-0" /> Export Dossier (JSON)
        </button>
        <button
          type="button"
          disabled={!studentId}
          onClick={handleErase}
          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--status-danger)] px-3.5 text-xs font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)] disabled:opacity-50"
        >
          <Trash2 className="h-3.5 w-3.5 shrink-0" /> Anonymize PII
        </button>
      </div>

      {/* School Ed25519 Signing Key */}
      <div className="border-t border-[var(--border-subtle)] pt-3.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 font-semibold text-[var(--text-primary)]">
            <KeyRound className="h-4 w-4 text-[var(--accent-primary)]" />
            <span>School Ed25519 Signing Key (Offline Verifiable Credentials)</span>
          </div>
          <button
            type="button"
            onClick={() => void handleExportPublicKey()}
            className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
          >
            <Download className="h-3 w-3" /> Export Public Key JSON
          </button>
        </div>
        {signingKey && (
          <div className="mt-1.5 font-mono text-[11px] text-[var(--text-secondary)]">
            Fingerprint: {signingKey.fingerprint} · Algorithm: {signingKey.algorithm} · Stored inside SQLCipher vault
          </div>
        )}
      </div>

      {/* Local DPDP-Compliant Telemetry Ring Buffer */}
      <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3.5">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 font-semibold text-[var(--text-primary)]">
            <Activity className="h-4 w-4 text-[var(--accent-primary)]" />
            <span>Local Telemetry (Zero Cloud Egress · Salted Pseudonyms)</span>
          </div>
          <label className="inline-flex cursor-pointer items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={telSettings.enabled}
              onChange={(e) => void saveTelemetry({ ...telSettings, enabled: e.target.checked })}
              className="accent-[var(--accent-primary)]"
            />
            Enabled
          </label>
        </div>
        <div className="flex flex-wrap items-center gap-3 text-[11px] text-[var(--text-secondary)]">
          <label className="inline-flex items-center gap-1.5">
            Retention:
            <select
              value={telSettings.retention_days}
              onChange={(e) =>
                void saveTelemetry({ ...telSettings, retention_days: Number(e.target.value) })
              }
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5"
            >
              <option value={30}>30 days</option>
              <option value={90}>90 days</option>
              <option value={180}>180 days</option>
              <option value={365}>365 days</option>
            </select>
          </label>
          {telSummary && (
            <span>
              30d events: <strong>{telSummary.total_events}</strong> · DIAL scans:{" "}
              <strong>{telSummary.dial_scans}</strong> · CPD hrs:{" "}
              <strong>{telSummary.cpd_hours_total}</strong>
            </span>
          )}
          <button
            type="button"
            onClick={() => setConfirmPurge(true)}
            className="ms-auto rounded border border-[var(--status-danger)]/50 px-2.5 py-0.5 text-[11px] font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
          >
            Purge Telemetry History
          </button>
        </div>
      </div>

      <ConfirmDeleteModal
        open={confirmPurge}
        onCancel={() => setConfirmPurge(false)}
        onConfirm={() => void handlePurgeTelemetry()}
        title="Purge Local Telemetry History"
        description="This permanently removes all pseudonymized local telemetry events from SQLCipher. Academic records and grades are untouched."
      />
    </SurfaceCard>
  );
};
