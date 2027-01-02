import React from "react";
import {
  ClipboardPaste,
  Compass,
  Link2,
  List,
  MessageSquare,
  Quote,
  Sigma,
  Table2,
} from "lucide-react";
import type { EditorThemePalette } from "./noteThemes";

export interface SlashCommandItem {
  id: string;
  label: string;
  hint: string;
  icon?: React.ComponentType<{ className?: string }>;
}

export const SLASH_COMMANDS: SlashCommandItem[] = [
  { id: "h1", label: "Heading 1", hint: "# Title" },
  { id: "h2", label: "Heading 2", hint: "## Section" },
  { id: "bullet", label: "Bullet List", hint: "- Item", icon: List },
  { id: "quote", label: "Blockquote", hint: "> Quote", icon: Quote },
  { id: "latex", label: "LaTeX Equation", hint: "$$ ... $$", icon: Sigma },
  { id: "jsxgraph", label: "Interactive Graph", hint: "2D/3D JSXGraph", icon: Compass },
  { id: "table", label: "Table Builder", hint: "Insert table", icon: Table2 },
  { id: "comment", label: "Inline Comment", hint: "%% note %%", icon: MessageSquare },
  { id: "paste", label: "Smart Paste", hint: "Clean format", icon: ClipboardPaste },
  { id: "wikilink", label: "Wiki-Link", hint: "[[Note]]", icon: Link2 },
];

interface SlashInsertMenuProps {
  theme: EditorThemePalette;
  open: boolean;
  activeIndex: number;
  onSelect: (id: string) => void;
  onClose: () => void;
}

export const SlashInsertMenu: React.FC<SlashInsertMenuProps> = ({
  theme,
  open,
  activeIndex,
  onSelect,
  onClose,
}) => {
  if (!open) return null;
  return (
    <>
      <div className="fixed inset-0 z-30" onClick={onClose} />
      <div
        style={{ backgroundColor: theme.paneBg, borderColor: theme.border, color: theme.text }}
        className="absolute bottom-14 left-6 z-40 w-60 rounded-xl border p-1.5 shadow-2xl text-xs"
      >
        <div className="px-2 py-1 text-[10px] font-semibold uppercase tracking-wide opacity-60">
          Insert Block (/)
        </div>
        {SLASH_COMMANDS.map((cmd, idx) => {
          const Icon = cmd.icon;
          const active = idx === activeIndex;
          return (
            <button
              key={cmd.id}
              type="button"
              onPointerDown={(e) => {
                e.preventDefault();
                onSelect(cmd.id);
              }}
              style={{
                backgroundColor: active ? theme.accentSoft : "transparent",
                color: active ? theme.accent : theme.text,
              }}
              className="flex w-full items-center justify-between rounded-lg px-2 py-1.5 text-left transition"
            >
              <span className="inline-flex items-center gap-2 font-medium">
                {Icon ? <Icon className="h-3.5 w-3.5" /> : <span className="w-3.5 text-center font-bold">#</span>}
                {cmd.label}
              </span>
              <span className="text-[10px] opacity-60">{cmd.hint}</span>
            </button>
          );
        })}
      </div>
    </>
  );
};
