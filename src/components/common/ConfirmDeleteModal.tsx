import React from "react";
import { Trash2, X } from "lucide-react";
import { SurfaceCard } from "./SurfaceCard";

interface ConfirmDeleteModalProps {
  open: boolean;
  title: string;
  description: string;
  onCancel: () => void;
  onConfirm: () => void;
}

export const ConfirmDeleteModal: React.FC<ConfirmDeleteModalProps> = ({
  open,
  title,
  description,
  onCancel,
  onConfirm,
}) => {
  if (!open) return null;
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-sm">
      <SurfaceCard elevated className="w-full max-w-sm p-5">
        <div className="flex items-center justify-between">
          <h3 className="flex items-center gap-2 text-sm font-semibold text-[var(--status-danger)]">
            <Trash2 className="h-4 w-4" />
            {title}
          </h3>
          <button onClick={onCancel}>
            <X className="h-4 w-4 text-[var(--text-muted)]" />
          </button>
        </div>
        <p className="mt-2 text-xs text-[var(--text-secondary)]">{description}</p>
        <div className="mt-4 flex justify-end gap-2">
          <button
            onClick={onCancel}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            Cancel
          </button>
          <button
            onClick={onConfirm}
            className="rounded-[var(--radius-md)] bg-[var(--status-danger)] px-3.5 py-1.5 text-xs font-medium text-white hover:opacity-95"
          >
            Delete
          </button>
        </div>
      </SurfaceCard>
    </div>
  );
};
