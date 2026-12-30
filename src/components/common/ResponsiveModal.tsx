import React, { useEffect } from "react";
import { createPortal } from "react-dom";
import { X } from "lucide-react";

interface ResponsiveModalProps {
  open: boolean;
  onClose: () => void;
  title?: React.ReactNode;
  subtitle?: React.ReactNode;
  maxWidthClass?: string;
  children: React.ReactNode;
  footer?: React.ReactNode;
  zIndexClass?: string;
}

/**
 * Renders as a bottom sheet on phones (< sm) with safe-area bottom inset & drag-handle pill,
 * and as a centered dialog on tablets/desktops (>= sm).
 */
export const ResponsiveModal: React.FC<ResponsiveModalProps> = ({
  open,
  onClose,
  title,
  subtitle,
  maxWidthClass = "sm:max-w-lg",
  children,
  footer,
  zIndexClass = "z-50",
}) => {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const content = (
    <div
      className={`fixed inset-0 ${zIndexClass} flex items-end justify-center bg-black/45 p-0 sm:items-center sm:p-4`}
      role="dialog"
      aria-modal="true"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className={`flex max-h-[92dvh] w-full flex-col overflow-hidden rounded-t-[var(--radius-xl)] rounded-b-none border border-[var(--border-default)] bg-[var(--bg-surface)] pb-[var(--safe-bottom)] shadow-[var(--shadow-float)] sm:rounded-[var(--radius-xl)] sm:pb-0 ${maxWidthClass}`}
      >
        {/* Mobile bottom-sheet drag handle indicator */}
        <div className="flex shrink-0 justify-center pt-2 sm:hidden" aria-hidden="true">
          <div className="h-1 w-10 rounded-full bg-[var(--border-strong)]" />
        </div>

        {(title || subtitle) && (
          <div className="flex shrink-0 items-start justify-between gap-3 border-b border-[var(--border-subtle)] px-4 py-3 sm:px-5">
            <div className="min-w-0">
              {title && (
                <h2 className="truncate text-sm font-semibold text-[var(--text-primary)] sm:text-base">
                  {title}
                </h2>
              )}
              {subtitle && (
                <p className="mt-0.5 text-[11px] text-[var(--text-secondary)]">{subtitle}</p>
              )}
            </div>
            <button
              type="button"
              onClick={onClose}
              aria-label="Close modal"
              className="touch-target inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-sm)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        )}

        <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3.5 sm:px-5 sm:py-4">
          {children}
        </div>

        {footer && (
          <div className="flex shrink-0 flex-wrap items-center justify-end gap-2 border-t border-[var(--border-subtle)] bg-[var(--bg-canvas)]/60 px-4 py-3 sm:px-5">
            {footer}
          </div>
        )}
      </div>
    </div>
  );

  return typeof document !== "undefined" ? createPortal(content, document.body) : content;
};
