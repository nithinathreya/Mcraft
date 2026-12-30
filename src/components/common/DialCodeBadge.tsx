import React, { useMemo, useState } from "react";
import { Check, Copy, QrCode, Trash2, X } from "lucide-react";
import { generateLocalQrSvg } from "@/lib/localQrSvg";
import { ResponsiveModal } from "./ResponsiveModal";

interface DialCodeBadgeProps {
  code: string;
  label: string;
  lanBaseUrl?: string;
  scanCount?: number;
  onRemove?: () => void;
}

export const DialCodeBadge: React.FC<DialCodeBadgeProps> = ({
  code,
  label,
  lanBaseUrl,
  scanCount,
  onRemove,
}) => {
  const [copied, setCopied] = useState(false);
  const [showQr, setShowQr] = useState(false);

  const qrTarget = lanBaseUrl
    ? `${lanBaseUrl.replace(/\/$/, "")}/dial/${code}`
    : `mcraft://dial/${code}`;

  const { qrSvg, qrErr } = useMemo(() => {
    if (!showQr) return { qrSvg: "", qrErr: null as string | null };
    try {
      return { qrSvg: generateLocalQrSvg(qrTarget, 180), qrErr: null as string | null };
    } catch (e) {
      return { qrSvg: "", qrErr: e instanceof Error ? e.message : String(e) };
    }
  }, [showQr, qrTarget]);

  const copyCode = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // ignore clipboard errors in restricted webviews
    }
  };

  return (
    <>
      <span className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 font-mono text-[10px] font-semibold text-[var(--text-primary)]">
        <button
          type="button"
          onClick={() => setShowQr(true)}
          className="inline-flex items-center gap-1 hover:text-[var(--accent-primary)]"
          title="View offline DIAL QR code"
        >
          <QrCode className="h-3 w-3 text-[var(--accent-primary)]" />
          {code}
        </button>
        <button
          type="button"
          onClick={copyCode}
          className="ml-0.5 text-[var(--text-tertiary)] hover:text-[var(--text-primary)]"
          title="Copy DIAL code"
          aria-label="Copy DIAL code"
        >
          {copied ? <Check className="h-2.5 w-2.5 text-emerald-700" /> : <Copy className="h-2.5 w-2.5" />}
        </button>
        {onRemove && (
          <button
            type="button"
            onClick={onRemove}
            className="text-[var(--text-tertiary)] hover:text-[var(--status-danger)]"
            title="Remove QR code from this item"
            aria-label={`Remove DIAL code ${code}`}
          >
            <X className="h-2.5 w-2.5" />
          </button>
        )}
      </span>

      <ResponsiveModal
        open={showQr}
        onClose={() => setShowQr(false)}
        title={`DIAL Code: ${code}`}
        subtitle={label}
        maxWidthClass="sm:max-w-sm"
        footer={
          <>
            {onRemove && (
              <button
                type="button"
                onClick={() => {
                  setShowQr(false);
                  onRemove();
                }}
                className="mr-auto inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--status-danger)]/40 px-3 py-1.5 text-xs font-medium text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
              >
                <Trash2 className="h-3.5 w-3.5" /> Remove QR
              </button>
            )}
            <button
              type="button"
              onClick={() => setShowQr(false)}
              className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              Cancel / Close
            </button>
          </>
        }
      >
        <div className="flex flex-col items-center gap-3 text-center">
          {qrSvg ? (
            <div
              className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-white p-3 [&>svg]:block [&>svg]:h-[180px] [&>svg]:w-[180px]"
              dangerouslySetInnerHTML={{ __html: qrSvg }}
            />
          ) : (
            <div className="rounded-[var(--radius-md)] border border-[var(--status-danger)]/30 bg-[var(--status-danger-bg)] px-3 py-2 text-xs text-[var(--status-danger)]">
              {qrErr ?? "QR preview unavailable for this URL."}
            </div>
          )}
          <div className="font-mono text-sm font-bold tracking-wider text-[var(--text-primary)]">{code}</div>
          <div className="break-all text-[11px] text-[var(--text-secondary)]">{qrTarget}</div>
          {!lanBaseUrl && (
            <div className="text-[10px] text-[var(--text-tertiary)]">
              Start Classroom Wi-Fi or School LAN Host to encode a scannable phone URL. You can look up this code in Command Palette or Study Bot offline.
            </div>
          )}
          {typeof scanCount === "number" && (
            <div className="text-[11px] text-[var(--text-tertiary)]">Offline scans recorded: {scanCount}</div>
          )}
        </div>
      </ResponsiveModal>
    </>
  );
};
