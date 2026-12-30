import React from "react";
import { Tag } from "lucide-react";
import type { TaxonomyMappingPayload } from "@/lib/types";

interface TaxonomyChipBarProps {
  mapping: TaxonomyMappingPayload | null | undefined;
  onEdit?: () => void;
  compact?: boolean;
}

export const TaxonomyChipBar: React.FC<TaxonomyChipBarProps> = ({
  mapping,
  onEdit,
  compact = false,
}) => {
  if (!mapping) {
    if (!onEdit) return null;
    return (
      <button
        type="button"
        onClick={onEdit}
        className="inline-flex items-center gap-1 rounded-full border border-dashed border-[var(--border-default)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--text-primary)]"
      >
        <Tag className="h-3 w-3" />
        Tag Boards
      </button>
    );
  }

  const org = mapping.organisational_framework;
  const targets = mapping.target_frameworks ?? [];

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <span className="inline-flex items-center gap-1 rounded-full bg-[var(--accent-subtle)] px-2 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
        <Tag className="h-2.5 w-2.5" />
        {org.board}
        {org.grade ? ` · G${org.grade}` : ""}
        {org.subject && !compact ? ` · ${org.subject}` : ""}
      </span>

      {targets.slice(0, compact ? 2 : 5).map((tf, idx) => (
        <span
          key={`${tf.board}-${tf.grade}-${idx}`}
          className="rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]"
          title={`${tf.board} / ${tf.medium} / Grade ${tf.grade} / ${tf.subject}`}
        >
          → {tf.board}
        </span>
      ))}
      {compact && targets.length > 2 && (
        <span className="text-[10px] text-[var(--text-tertiary)]">+{targets.length - 2}</span>
      )}

      {!compact && mapping.primary_category && (
        <span className="rounded-full bg-[var(--bg-hover)] px-2 py-0.5 text-[10px] text-[var(--text-secondary)]">
          {mapping.primary_category}
        </span>
      )}

      {!compact &&
        mapping.program_tags?.slice(0, 3).map((tag) => (
          <span
            key={tag}
            className="rounded-full border border-[var(--border-subtle)] px-1.5 py-0.5 text-[10px] text-[var(--text-tertiary)]"
          >
            #{tag}
          </span>
        ))}

      {onEdit && (
        <button
          type="button"
          onClick={onEdit}
          className="rounded-full px-1.5 py-0.5 text-[10px] font-medium text-[var(--accent-primary)] hover:underline"
        >
          Edit
        </button>
      )}
    </div>
  );
};
