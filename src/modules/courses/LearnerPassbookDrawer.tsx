import React, { useEffect, useState } from "react";
import { Award, CheckCircle2, Download, FileDown, ShieldCheck, ShieldX } from "lucide-react";
import { ResponsiveModal } from "@/components/common/ResponsiveModal";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { CredentialVerificationResult, LearnerPassbookData } from "@/lib/types";

interface LearnerPassbookDrawerProps {
  open: boolean;
  onClose: () => void;
  recipientType: "student" | "teacher";
  recipientId: string;
  recipientName: string;
}

export const LearnerPassbookDrawer: React.FC<LearnerPassbookDrawerProps> = ({
  open,
  onClose,
  recipientType,
  recipientId,
  recipientName,
}) => {
  const [data, setData] = useState<LearnerPassbookData | null>(null);
  const [verifyMap, setVerifyMap] = useState<Record<string, CredentialVerificationResult>>({});
  const [svgPreview, setSvgPreview] = useState<string | null>(null);
  const [pdfNotice, setPdfNotice] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !recipientId) return;
    setSvgPreview(null);
    tauriApi
      .getLearnerPassbook(recipientType, recipientId)
      .then(setData)
      .catch(() => setData(null));
  }, [open, recipientType, recipientId]);

  const verify = async (certCode: string) => {
    const res = await tauriApi.verifyCredential(certCode);
    setVerifyMap((m) => ({ ...m, [certCode]: res }));
  };

  const previewSvg = async (certCode: string) => {
    const svg = await tauriApi.renderCredentialCertificateSvg(certCode);
    setSvgPreview(svg);
  };

  const exportPdf = async (certCode: string) => {
    if (!isTauriRuntime()) {
      setPdfNotice("PDF export requires the desktop MCraft app. Use View Certificate to preview/print.");
      return;
    }
    try {
      const { save } = await import("@tauri-apps/plugin-dialog");
      const outPath = await save({
        defaultPath: `${certCode}.pdf`,
        filters: [{ name: "PDF Document", extensions: ["pdf"] }],
      });
      if (!outPath) return;
      await tauriApi.exportCredentialCertificatePdf(certCode, outPath);
      setPdfNotice(`Saved printable certificate PDF: ${outPath}`);
    } catch (e) {
      setPdfNotice(e instanceof Error ? e.message : String(e));
    }
  };

  const exportHpcJson = () => {
    if (!data) return;
    const hpc = {
      schema: "nep2020-hpc-passbook/v1",
      exported_at: new Date().toISOString(),
      recipient_type: recipientType,
      recipient_id: recipientId,
      recipient_name: recipientName,
      credentials: data.credentials.map((d) => d.payload),
      badges: data.badges.map((d) => d.payload),
      competencies: data.competencies.map((d) => d.payload),
    };
    const blob = new Blob([JSON.stringify(hpc, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `hpc-passbook-${recipientName.toLowerCase().replace(/\s+/g, "-")}.json`;
    a.click();
    URL.revokeObjectURL(url);
    setPdfNotice("Exported NEP 2020 HPC Passbook JSON.");
  };

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title={`Learner Passbook — ${recipientName}`}
      subtitle={`Ed25519 verified credentials, badges & competencies (${recipientType})`}
      maxWidthClass="sm:max-w-2xl"
      footer={
        <div className="flex w-full items-center justify-between gap-2">
          <button
            type="button"
            disabled={!data}
            onClick={exportHpcJson}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] disabled:opacity-50"
          >
            <Download className="h-3.5 w-3.5" /> Export HPC JSON
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Close
          </button>
        </div>
      }
    >
      <div className="space-y-4 text-xs">
        {pdfNotice && (
          <div className="rounded-[var(--radius-md)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-3 py-2 text-[11px] text-[var(--accent-primary)]">
            {pdfNotice}
          </div>
        )}
        {svgPreview && (
          <div className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white p-2">
            <div className="mb-1 flex justify-end">
              <button
                type="button"
                onClick={() => setSvgPreview(null)}
                className="text-[11px] font-medium text-[var(--accent-primary)] hover:underline"
              >
                Close Preview
              </button>
            </div>
            <div
              className="overflow-x-auto [&>svg]:h-auto [&>svg]:w-full"
              dangerouslySetInnerHTML={{ __html: svgPreview }}
            />
          </div>
        )}

        <div>
          <h3 className="mb-2 flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
            <Award className="h-4 w-4 text-[var(--accent-primary)]" />
            Issued Certificates ({data?.credentials.length ?? 0})
          </h3>
          {!data || data.credentials.length === 0 ? (
            <div className="rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] p-4 text-center text-[var(--text-secondary)]">
              No certificates issued yet for this {recipientType}.
            </div>
          ) : (
            <div className="space-y-2">
              {data.credentials.map((doc) => {
                const c = doc.payload;
                const vr = verifyMap[c.cert_code];
                return (
                  <div
                    key={doc.id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3"
                  >
                    <div>
                      <div className="font-semibold text-[var(--text-primary)]">{c.title}</div>
                      <div className="mt-0.5 font-mono text-[10px] text-[var(--text-secondary)]">
                        {c.cert_code} · {c.credential_type.toUpperCase()} · {c.issued_at.slice(0, 10)}
                        {c.score_percent != null ? ` · ${c.score_percent.toFixed(1)}%` : ""}
                      </div>
                      {vr && (
                        <div
                          className={`mt-1 inline-flex items-center gap-1 text-[10px] font-semibold ${
                            vr.valid ? "text-emerald-700" : "text-red-700"
                          }`}
                        >
                          {vr.valid ? (
                            <ShieldCheck className="h-3 w-3" />
                          ) : (
                            <ShieldX className="h-3 w-3" />
                          )}
                          {vr.reason}
                        </div>
                      )}
                    </div>
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => void verify(c.cert_code)}
                        className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[10px] font-medium hover:bg-[var(--bg-hover)]"
                      >
                        Verify Offline
                      </button>
                      <button
                        type="button"
                        onClick={() => void exportPdf(c.cert_code)}
                        className="inline-flex items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1 text-[10px] font-medium hover:bg-[var(--bg-hover)]"
                      >
                        <FileDown className="h-3 w-3" /> PDF
                      </button>
                      <button
                        type="button"
                        onClick={() => void previewSvg(c.cert_code)}
                        className="rounded bg-[var(--accent-primary)] px-2.5 py-1 text-[10px] font-semibold text-white"
                      >
                        View Certificate
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
            <div className="mb-1.5 font-semibold text-[var(--text-primary)]">
              Badges ({data?.badges.length ?? 0})
            </div>
            {(data?.badges.length ?? 0) === 0 ? (
              <div className="text-[11px] text-[var(--text-tertiary)]">None earned yet.</div>
            ) : (
              <ul className="space-y-1 text-[11px]">
                {data?.badges.map((b) => (
                  <li key={b.id} className="flex items-center gap-1.5">
                    <CheckCircle2 className="h-3 w-3 text-[var(--accent-primary)]" />
                    {String((b.payload as { title?: string }).title ?? b.id)}
                  </li>
                ))}
              </ul>
            )}
          </div>
          <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
            <div className="mb-1.5 font-semibold text-[var(--text-primary)]">
              Competency Milestones ({data?.competencies.length ?? 0})
            </div>
            {(data?.competencies.length ?? 0) === 0 ? (
              <div className="text-[11px] text-[var(--text-tertiary)]">None recorded yet.</div>
            ) : (
              <ul className="space-y-1 text-[11px]">
                {data?.competencies.map((c) => (
                  <li key={c.id} className="flex items-center justify-between gap-2">
                    <span className="font-mono text-[10px]">
                      {String((c.payload as { competency_code?: string }).competency_code ?? c.id)}
                    </span>
                    <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] font-medium text-[var(--accent-primary)]">
                      {String((c.payload as { mastery_level?: string }).mastery_level ?? "")}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      </div>
    </ResponsiveModal>
  );
};
