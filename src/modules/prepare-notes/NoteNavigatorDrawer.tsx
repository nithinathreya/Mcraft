import React, { useState } from "react";
import { ArrowLeft, FolderTree, FileText } from "lucide-react";
import type { EditorThemePalette } from "./noteThemes";
import { NoteLibrarySidebar, type LibrarySelection } from "./NoteLibrarySidebar";
import { NoteListPane, type NoteSortKey } from "./NoteListPane";
import type {
  NoteFilterRecord,
  NoteFolderRecord,
  NoteWorkspaceRecord,
  PreparedNoteRecord,
} from "@/lib/types";

interface NoteNavigatorDrawerProps {
  theme: EditorThemePalette;
  workspaces: NoteWorkspaceRecord[];
  activeWorkspaceId: string;
  folders: NoteFolderRecord[];
  filters: NoteFilterRecord[];
  notes: PreparedNoteRecord[];
  filteredNotes: PreparedNoteRecord[];
  selection: LibrarySelection;
  sortBy: NoteSortKey;
  searchQuery: string;
  activeNoteId: string | null;
  previewLines: number;
  titleLabel: string;
  canGoBack: boolean;
  canGoForward: boolean;
  onBack: () => void;
  onForward: () => void;
  onSelectWorkspace: (id: string) => void;
  onOpenNewWorkspace: () => void;
  onSelect: (sel: LibrarySelection) => void;
  onCreateFolder: (name: string, parentId: string | null) => Promise<void>;
  onDeleteFolder: (id: string) => Promise<void>;
  onCreateFilter: (name: string, keyword: string) => Promise<void>;
  onDeleteFilter: (id: string) => Promise<void>;
  onOpenBackupsModal: () => void;
  onSearchChange: (q: string) => void;
  onSortChange: (sort: NoteSortKey) => void;
  onSelectNote: (id: string) => void;
  onNewNote: () => void;
  onToggleFavorite: (note: PreparedNoteRecord) => void;
  onDuplicate: (id: string) => void;
  onGlueNext: (primaryId: string, secondaryId: string) => void;
  onTrashOrRestore: (note: PreparedNoteRecord) => void;
  onDeleteForever: (note: PreparedNoteRecord) => void;
  overlay?: boolean;
}

/**
 * Unified 272px 2-level Left Navigator replacing the permanent dual-sidebar stack
 * (Library ↔ Notes List) while reusing both existing components with zero feature loss.
 */
export const NoteNavigatorDrawer: React.FC<NoteNavigatorDrawerProps> = (props) => {
  const [pane, setPane] = useState<"notes" | "library">("notes");
  const { theme, overlay = false } = props;

  return (
    <div
      style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border }}
      className={`flex h-full w-[272px] shrink-0 flex-col overflow-hidden border-r ${
        overlay ? "shadow-2xl" : ""
      }`}
    >
      {/* 2-Level Switcher Header */}
      <div
        style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
        className="flex items-center justify-between gap-2 border-b px-2.5 py-1.5 text-[11px]"
      >
        {pane === "notes" ? (
          <button
            type="button"
            onClick={() => setPane("library")}
            style={{ color: theme.muted }}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-medium hover:bg-black/5"
            title="Switch to Workspaces, Folders & Smart Filters"
          >
            <ArrowLeft className="h-3 w-3" />
            <FolderTree className="h-3 w-3" />
            Folders
          </button>
        ) : (
          <button
            type="button"
            onClick={() => setPane("notes")}
            style={{ color: theme.accent }}
            className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 font-semibold hover:bg-black/5"
            title="Back to Notes List"
          >
            <FileText className="h-3 w-3" />
            Back to Notes
          </button>
        )}
        <span className="truncate text-[10px] font-medium opacity-70">
          {pane === "notes" ? props.titleLabel : "Library"}
        </span>
      </div>

      {/* Active Sub-View */}
      <div className="min-h-0 flex-1 overflow-hidden [&>*]:!w-full [&>*]:!border-r-0">
        {pane === "library" ? (
          <NoteLibrarySidebar
            theme={theme}
            workspaces={props.workspaces}
            activeWorkspaceId={props.activeWorkspaceId}
            folders={props.folders}
            filters={props.filters}
            notes={props.notes}
            selection={props.selection}
            onSelectWorkspace={(id) => {
              props.onSelectWorkspace(id);
              setPane("notes");
            }}
            onOpenNewWorkspace={props.onOpenNewWorkspace}
            onSelect={(sel) => {
              props.onSelect(sel);
              setPane("notes");
            }}
            onCreateFolder={props.onCreateFolder}
            onDeleteFolder={props.onDeleteFolder}
            onCreateFilter={props.onCreateFilter}
            onDeleteFilter={props.onDeleteFilter}
            onOpenBackupsModal={props.onOpenBackupsModal}
          />
        ) : (
          <NoteListPane
            theme={theme}
            title={props.titleLabel}
            notes={props.filteredNotes}
            activeNoteId={props.activeNoteId}
            searchQuery={props.searchQuery}
            sortBy={props.sortBy}
            previewLines={props.previewLines}
            canGoBack={props.canGoBack}
            canGoForward={props.canGoForward}
            isTrashView={props.selection.kind === "smart" && props.selection.id === "trash"}
            onBack={props.onBack}
            onForward={props.onForward}
            onSearchChange={props.onSearchChange}
            onSortChange={props.onSortChange}
            onSelectNote={props.onSelectNote}
            onNewNote={props.onNewNote}
            onToggleFavorite={props.onToggleFavorite}
            onDuplicate={props.onDuplicate}
            onGlueNext={props.onGlueNext}
            onTrashOrRestore={props.onTrashOrRestore}
            onDeleteForever={props.onDeleteForever}
          />
        )}
      </div>
    </div>
  );
};
