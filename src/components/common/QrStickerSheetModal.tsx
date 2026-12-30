import React, { useMemo } from "react";
import { Printer, X } from "lucide-react";
import { ResponsiveModal } from "./ResponsiveModal";
import { generateLocalQrSvg } from "@/lib/localQrSvg";
import type { DialCodePayload } from "@/lib/types";

interface QrStickerSheetModalProps {
  open: boolean;
  onClose: () => void;
  items: DialCodePayload[];
  lanBaseUrl?: string;
  onRemoveItem?: (item: DialCodePayload) => void;
}

export const QrStickerSheetModal: React.FC<QrStickerSheetModalProps> = ({
  open,
  onClose,
  items,
  lanBaseUrl,
  onRemoveItem,
}) => {
  const rendered = useMemo(() => {
    if (!open) return [];
    return items.map((item) => {
      const target = lanBaseUrl
        ? `${lanBaseUrl.replace(/\/$/, "")}/dial/${item.code}`
        : `mcraft://dial/${item.code}`;
      let svg = "";
      let err: string | null = null;
      try {
        svg = generateLocalQrSvg(target, 128);
      } catch (e) {
        err = e instanceof Error ? e.message : String(e);
      }
      return { item, svg, err, target };
    });
  }, [open, items, lanBaseUrl]);

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title="Printable A4 DIAL QR Sticker Sheet"
      subtitle={`${items.length} offline textbook / worksheet QR sticker${items.length === 1 ? "" : "s"}`}
      maxWidthClass="sm:max-w-3xl"
      footer={
        <>
          <button
            type="button"
            onClick={onClose}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3.5 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
          >
            Cancel / Close
          </button>
          <button
            type="button"
            onClick={() => window.print()}
            disabled={items.length === 0}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
          >
            <Printer className="h-3.5 w-3.5" /> Print A4 Sheet
          </button>
        </>
      }
    >
      {items.length === 0 ? (
        <div className="py-8 text-center text-xs text-[var(--text-secondary)]">
          No active DIAL codes yet. Generate a DIAL QR code on any chapter or worksheet first.
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 print:grid-cols-3">
          {rendered.map(({ item, svg, err }) => (
            <div
              key={item.code}
              className="relative flex break-inside-avoid flex-col items-center rounded-[var(--radius-md)] border border-dashed border-[var(--border-strong)] bg-white p-3 text-center text-stone-900"
            >
              {onRemoveItem && (
                <button
                  type="button"
                  onClick={() => onRemoveItem(item)}
                  className="absolute right-1.5 top-1.5 rounded-full p-1 text-stone-400 hover:bg-rose-50 hover:text-rose-600 print:hidden"
                  title="Remove QR sticker"
                  aria-label={`Remove QR code ${item.code}`}
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              )}
              {svg ? (
                <div
                  className="[&>svg]:block [&>svg]:h-32 [&>svg]:w-32"
                  dangerouslySetInnerHTML={{ __html: svg }}
                />
              ) : (
                <div className="flex h-32 w-32 items-center justify-center rounded bg-rose-50 p-2 text-[10px] text-rose-700">
                  {err ?? "QR unavailable"}
                </div>
              )}
              <div className="mt-2 font-mono text-[11px] font-bold tracking-wide">{item.code}</div>
              <div className="mt-0.5 line-clamp-2 text-[10px] text-stone-600">{item.label}</div>
            </div>
          ))}
        </div>
      )}
    </ResponsiveModal>
  );
};
