import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  ChevronDown,
  Download,
  FilePlus2,
  Languages,
  Maximize2,
  PanelLeft,
  PanelRight,
  Plus,
  QrCode,
  Users,
  X,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { IndicDictionaryModal } from "@/components/indic/IndicDictionaryModal";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { EdgeCollabProvider, type CollabPeer } from "@/lib/yjsEdgeProvider";
import { getInitials } from "@/lib/rbac";
import type {
  NoteFilterRecord,
  NoteFolderRecord,
  NoteMetaPatch,
  NotePlannerPayload,
  NotesEngineStatus,
  NoteWorkspaceRecord,
  PreparedNoteRecord,
} from "@/lib/types";
import { useAppStore } from "@/store/appStore";
import { NoteExportModal } from "./NoteExportModal";
import { NoteGeneratorModal } from "./NoteGeneratorModal";
import { NoteInspector, type InspectorTab } from "./NoteInspector";
import type { LibrarySelection } from "./NoteLibrarySidebar";
import type { NoteSortKey } from "./NoteListPane";
import { NoteNavigatorDrawer } from "./NoteNavigatorDrawer";
import { FullScreenOverlayBar } from "./FullScreenOverlayBar";
import { StudioOverflowMenu } from "./StudioOverflowMenu";
import { NotePlannerViews, type PlannerMode } from "./NotePlannerViews";
import {
  BackupsAndFoldersModal,
  NewWorkspaceModal,
  QuickOpenModal,
} from "./NoteStudioModals";
import {
  EDITOR_THEMES,
  loadEditorTypography,
  saveEditorTypography,
  type EditorTypographySettings,
} from "./noteThemes";
import { formatNoteError, INDIC_NATIVE_LANGUAGES } from "./notesBridge";
import { WordCraftHost, type WordCraftHostHandle } from "./WordCraftHost";

type StudioMode = "write" | PlannerMode;

const DEFAULT_PLANNER: NotePlannerPayload = {
  board_columns: [
    { id: "col_foundations", title: "Unit 1 — Foundations" },
    { id: "col_applications", title: "Unit 2 — Applications" },
    { id: "col_revision", title: "Revision & Assessment" },
  ],
  board_cards: [],
  grid_planner: {
    rows: ["Unit 1", "Unit 2", "Unit 3"],
    cols: ["Core Concepts", "Learning Outcomes", "Activities", "Assessments"],
    cells: {},
  },
  snowflake_nodes: [
    {
      id: "sn_root",
      parent_id: null,
      level: "PREMISE",
      title: "Core Learning Objective",
      summary: "Summarize the central theme and competency goals for this unit.",
    },
  ],
  timeline_events: [],
};

export const PrepareNotesView: React.FC = () => {
  const { activeClassId, setActiveModule } = useAppStore();
  const hostRef = useRef<WordCraftHostHandle | null>(null);
  const saveTimerRef = useRef<number | null>(null);

  // Backend data
  const [status, setStatus] = useState<NotesEngineStatus | null>(null);
  const [workspaces, setWorkspaces] = useState<NoteWorkspaceRecord[]>([]);
  const [activeWorkspaceId, setActiveWorkspaceId] = useState("default");
  const [folders, setFolders] = useState<NoteFolderRecord[]>([]);
  const [filters, setFilters] = useState<NoteFilterRecord[]>([]);
  const [notes, setNotes] = useState<PreparedNoteRecord[]>([]);
  const [planner, setPlanner] = useState<NotePlannerPayload>(DEFAULT_PLANNER);

  // Navigation & layout
  const [mode, setMode] = useState<StudioMode>("write");
  const [selection, setSelection] = useState<LibrarySelection>({ kind: "smart", id: "all" });
  const [sortBy, setSortBy] = useState<NoteSortKey>("updated");
  const [searchQuery, setSearchQuery] = useState("");
  const [activeNoteId, setActiveNoteId] = useState<string | null>(null);
  const [openTabIds, setOpenTabIds] = useState<string[]>([]);
  const [navHistory, setNavHistory] = useState<string[]>([]);
  const [navIdx, setNavIdx] = useState(-1);

  const [showLibrary, setShowLibrary] = useState(
    () => typeof window === "undefined" || window.innerWidth >= 1024
  );
  const [showInspector, setShowInspector] = useState(false);
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>("outline");
  const [proofIssueCount, setProofIssueCount] = useState(0);
  const [proofIssues, setProofIssues] = useState<import("@/lib/types").ProofingIssue[]>([]);
  const [fullScreenMode, setFullScreenMode] = useState<"off" | "viewport" | "native">("off");
  const [fsBarVisible, setFsBarVisible] = useState(false);
  const [rightPane, setRightPane] = useState<"none" | "preview" | "split">("none");
  const [showOverflowMenu, setShowOverflowMenu] = useState(false);
  const [showLangMenu, setShowLangMenu] = useState(false);
  const [showModeMenu, setShowModeMenu] = useState(false);
  const fsHideTimerRef = useRef<number | null>(null);

  const isFullScreen = fullScreenMode !== "off";

  const scheduleFsBarHide = useCallback(() => {
    if (fsHideTimerRef.current) window.clearTimeout(fsHideTimerRef.current);
    fsHideTimerRef.current = window.setTimeout(() => setFsBarVisible(false), 2500);
  }, []);

  const enterFullScreen = useCallback(() => {
    setFullScreenMode("viewport");
    setFsBarVisible(true);
    scheduleFsBarHide();
  }, [scheduleFsBarHide]);

  const exitFullScreen = useCallback(async () => {
    if (fsHideTimerRef.current) window.clearTimeout(fsHideTimerRef.current);
    setFullScreenMode((prev) => {
      if (prev === "native" && isTauriRuntime()) {
        getCurrentWindow().setFullscreen(false).catch(() => {});
      }
      return "off";
    });
    setFsBarVisible(false);
  }, []);

  const toggleNativeFullScreen = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const next = fullScreenMode === "native" ? "viewport" : "native";
    try {
      await getCurrentWindow().setFullscreen(next === "native");
      setFullScreenMode(next);
    } catch {
      // safe fallback
    }
  }, [fullScreenMode]);

  useEffect(() => {
    return () => {
      if (fsHideTimerRef.current) window.clearTimeout(fsHideTimerRef.current);
      if (isTauriRuntime()) {
        getCurrentWindow().setFullscreen(false).catch(() => {});
      }
    };
  }, []);

  // Theme & typography
  const [typography, setTypography] = useState<EditorTypographySettings>(loadEditorTypography);
  const theme = EDITOR_THEMES[typography.themeId] ?? EDITOR_THEMES.mcraft;

  // Live CRDT Staff Co-Editing state
  const [sharedWithStaff, setSharedWithStaff] = useState(false);
  const [collabPeers, setCollabPeers] = useState<CollabPeer[]>([]);
  const collabRef = useRef<EdgeCollabProvider | null>(null);
  const activeSession = useAppStore((s) => s.activeSession);

  useEffect(() => {
    collabRef.current?.disconnect();
    collabRef.current = null;
    setCollabPeers([]);
    if (!sharedWithStaff || !activeNoteId) return;

    let cancelled = false;
    (async () => {
      try {
        const info = await tauriApi.cfGetWsConnectInfo();
        if (cancelled || !info.configured || !info.ws_base_url || !info.sync_secret) return;
        const provider = new EdgeCollabProvider({
          docId: activeNoteId,
          onPresence: (members) => {
            if (!cancelled) setCollabPeers(members);
          },
        });
        provider.connect({
          wsBaseUrl: info.ws_base_url,
          syncSecret: info.sync_secret,
          actor: activeSession?.display_name || "Teacher",
          role: activeSession?.role || "teacher",
        });
        collabRef.current = provider;
      } catch {
        // Offline / Edge not configured — stays cleanly local
      }
    })();

    return () => {
      cancelled = true;
      collabRef.current?.disconnect();
      collabRef.current = null;
    };
  }, [sharedWithStaff, activeNoteId, activeSession?.display_name, activeSession?.role]);

  const updateTypography = (patch: Partial<EditorTypographySettings>) => {
    setTypography((prev) => {
      const next = { ...prev, ...patch };
      saveEditorTypography(next);
      return next;
    });
  };

  // Document content & preview
  const [markdown, setMarkdown] = useState("");
  const [previewPath, setPreviewPath] = useState<string | null>(null);
  const [previewPage, setPreviewPage] = useState(1);
  const [activeScheme, setActiveScheme] = useState("hi");
  const [imeEnabled, setImeEnabled] = useState(false);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("saved");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const lastWordCountRef = useRef<number>(0);

  // Sprint timer
  const [sprintSecondsLeft, setSprintSecondsLeft] = useState(0);
  const [noteDial, setNoteDial] = useState<import("@/lib/types").JsonDocument<import("@/lib/types").DialCodePayload> | null>(null);

  useEffect(() => {
    const id = activeNoteId;
    if (!id) {
      setNoteDial(null);
      return;
    }
    tauriApi
      .listDialCodes("note")
      .then((list) => {
        const hit = list.find((d) => d.payload.target_entity_id === id && d.payload.status === "active") ?? null;
        setNoteDial(hit);
      })
      .catch(() => {});
  }, [activeNoteId]);
  const [sprintRunning, setSprintRunning] = useState(false);
  const [sprintStartWords, setSprintStartWords] = useState(0);

  // Modals
  const [showNewModal, setShowNewModal] = useState(false);
  const [showExport, setShowExport] = useState(false);
  const [showDict, setShowDict] = useState(false);
  const [dictModalTab, setDictModalTab] = useState<"lexicon" | "stardict">("lexicon");
  const [dictLookupQuery, setDictLookupQuery] = useState<string | null>(null);
  const [showQuickOpen, setShowQuickOpen] = useState(false);
  const [showNewWorkspace, setShowNewWorkspace] = useState(false);
  const [showBackups, setShowBackups] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<PreparedNoteRecord | null>(null);

  const showNotice = useCallback((msg: string) => {
    setNotice(msg);
    setTimeout(() => setNotice((c) => (c === msg ? null : c)), 4500);
  }, []);

  const refreshAll = useCallback(async (wsId?: string) => {
    const targetWs = wsId || activeWorkspaceId;
    try {
      const [wsList, noteList, fldList, fltList, pln] = await Promise.all([
        tauriApi.listNoteWorkspaces(),
        tauriApi.listPreparedNotes(),
        tauriApi.listNoteFolders(targetWs),
        tauriApi.listNoteFilters(targetWs),
        tauriApi.getNotePlanner(targetWs),
      ]);
      setWorkspaces(wsList);
      setNotes(noteList);
      setFolders(fldList);
      setFilters(fltList);
      setPlanner(pln);
      if (wsList.length > 0 && !wsList.some((w) => w.id === targetWs)) {
        setActiveWorkspaceId(wsList[0].id);
      }
      setActiveNoteId((prev) =>
        prev && noteList.some((n) => n.id === prev) ? prev : noteList.find((n) => !n.payload.trashed)?.id ?? null
      );
    } catch (err) {
      showNotice(`Failed to load studio: ${formatNoteError(err)}`);
    }
  }, [activeWorkspaceId, showNotice]);

  useEffect(() => {
    tauriApi.getNotesEngineStatus().then(setStatus).catch(() => {});
    refreshAll();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (!activeWorkspaceId) return;
    Promise.all([
      tauriApi.listNoteFolders(activeWorkspaceId),
      tauriApi.listNoteFilters(activeWorkspaceId),
      tauriApi.getNotePlanner(activeWorkspaceId),
    ])
      .then(([fld, flt, pln]) => {
        setFolders(fld);
        setFilters(flt);
        setPlanner(pln);
      })
      .catch(() => {});
  }, [activeWorkspaceId]);

  const activeNote = useMemo(
    () => notes.find((n) => n.id === activeNoteId) ?? null,
    [notes, activeNoteId]
  );

  // Live background spell-check & grammar analysis (red/blue underlines work even with Inspector closed)
  useEffect(() => {
    if (!activeNoteId || !markdown.trim()) {
      setProofIssues([]);
      setProofIssueCount(0);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      tauriApi
        .analyzeNoteWriting(markdown, activeScheme || "en")
        .then((res) => {
          if (cancelled) return;
          const issues = Array.isArray(res?.issues) ? res.issues : [];
          setProofIssues(issues);
          setProofIssueCount(issues.length);
        })
        .catch(() => {});
    }, 550);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [activeNoteId, markdown, activeScheme]);

  const activeFolder = useMemo(() => {
    if (selection.kind === "folder") return folders.find((f) => f.id === selection.id) ?? null;
    if (activeNote?.payload.folder_id) {
      return folders.find((f) => f.id === activeNote.payload.folder_id) ?? null;
    }
    return null;
  }, [selection, folders, activeNote]);

  const selectNote = useCallback(
    (id: string, recordHistory = true) => {
      setActiveNoteId(id);
      setOpenTabIds((tabs) => (tabs.includes(id) ? tabs : [...tabs.slice(-7), id]));
      if (recordHistory) {
        setNavHistory((prev) => {
          const next = [...prev.slice(0, navIdx + 1), id];
          setNavIdx(next.length - 1);
          return next;
        });
      }
      setMode("write");
    },
    [navIdx]
  );

  const loadNote = useCallback(
    async (noteId: string, page = 1) => {
      setBusy(true);
      try {
        const md = await tauriApi.readPreparedNoteMarkdown(noteId);
        setMarkdown(md);
        lastWordCountRef.current = md.trim() ? md.trim().split(/\s+/).length : 0;
        const png = await tauriApi.renderPreparedNotePreview(noteId, page, 1.5).catch(() => null);
        setPreviewPath(png);
        setSaveStatus("saved");
      } catch (err) {
        showNotice(`Could not open note: ${formatNoteError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [showNotice]
  );

  useEffect(() => {
    if (!activeNoteId) {
      setMarkdown("");
      setPreviewPath(null);
      return;
    }
    setOpenTabIds((tabs) => (tabs.includes(activeNoteId) ? tabs : [...tabs, activeNoteId]));
    const found = notes.find((n) => n.id === activeNoteId);
    if (found?.payload.language_code && found.payload.language_code !== "en") {
      setActiveScheme(found.payload.language_code);
    }
    setPreviewPage(1);
    loadNote(activeNoteId, 1);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeNoteId]);

  const persistMarkdownNow = useCallback(
    async (noteId: string, content: string, refreshImg = false) => {
      setSaveStatus("saving");
      try {
        const updated = await tauriApi.savePreparedNoteMarkdown(noteId, content);
        setNotes((prev) => prev.map((n) => (n.id === updated.id ? updated : n)));
        const newWords = updated.payload.word_count || 0;
        const delta = Math.max(0, newWords - lastWordCountRef.current);
        lastWordCountRef.current = newWords;
        if (delta > 0) {
          tauriApi.recordNoteWritingProgress(delta, newWords, 0).catch(() => {});
        }
        if (refreshImg) {
          const png = await tauriApi
            .renderPreparedNotePreview(noteId, previewPage, 1.5)
            .catch(() => null);
          setPreviewPath(png);
        }
        setSaveStatus("saved");
      } catch (err) {
        setSaveStatus("error");
        showNotice(`Save failed: ${formatNoteError(err)}`);
      }
    },
    [previewPage, showNotice]
  );

  const handleMarkdownChange = (next: string) => {
    setMarkdown(next);
    setSaveStatus("unsaved");
    if (!activeNoteId) return;
    if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
    saveTimerRef.current = window.setTimeout(() => {
      persistMarkdownNow(activeNoteId, next, false);
    }, 1100);
  };

  // Sprint Timer tick
  useEffect(() => {
    if (!sprintRunning || sprintSecondsLeft <= 0) return;
    const id = window.setInterval(() => {
      setSprintSecondsLeft((s) => {
        if (s <= 1) {
          setSprintRunning(false);
          showNotice("Writing sprint complete!");
          return 0;
        }
        return s - 1;
      });
    }, 1000);
    return () => window.clearInterval(id);
  }, [sprintRunning, sprintSecondsLeft, showNotice]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.shiftKey && e.key.toLowerCase() === "l") {
        e.preventDefault();
        setImeEnabled((prev) => {
          const next = !prev;
          showNotice(next ? `Indic IME ON (${activeScheme.toUpperCase()})` : "Indic IME OFF");
          return next;
        });
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "d") {
        e.preventDefault();
        const sel = hostRef.current?.getSelectedText() || window.getSelection()?.toString()?.trim() || "";
        setShowInspector(true);
        setInspectorTab("dict");
        if (sel) {
          setDictLookupQuery(sel);
        }
      } else if (mod && e.key.toLowerCase() === "o") {
        e.preventDefault();
        setShowQuickOpen(true);
      } else if (mod && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setShowLibrary((v) => !v);
      } else if (mod && e.key.toLowerCase() === "i" && !e.shiftKey) {
        e.preventDefault();
        setShowInspector((v) => !v);
      } else if (mod && e.key.toLowerCase() === "p" && !e.shiftKey) {
        e.preventDefault();
        const next: "none" | "preview" | "split" =
          rightPane === "none" ? "preview" : rightPane === "preview" ? "split" : "none";
        setRightPane(next);
        hostRef.current?.setRightPane(next);
      } else if (mod && e.key.toLowerCase() === "f" && !e.shiftKey) {
        e.preventDefault();
        hostRef.current?.toggleFind();
      } else if (e.key === "F11" || (mod && e.shiftKey && e.key === "Enter")) {
        e.preventDefault();
        if (isFullScreen) exitFullScreen();
        else enterFullScreen();
      } else if (e.key === "Escape" && isFullScreen && !showNewModal && !showExport && !showDict && !showQuickOpen && !showNewWorkspace && !showBackups) {
        e.preventDefault();
        exitFullScreen();
      } else if (mod && e.key.toLowerCase() === "s" && activeNoteId) {
        e.preventDefault();
        persistMarkdownNow(activeNoteId, markdown, true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [activeScheme, activeNoteId, markdown, persistMarkdownNow, showNotice, isFullScreen, enterFullScreen, exitFullScreen, rightPane, showNewModal, showExport, showDict, showQuickOpen, showNewWorkspace, showBackups]);

  const handlePatchMeta = async (patch: NoteMetaPatch) => {
    if (!activeNote) return;
    try {
      const updated = await tauriApi.updatePreparedNoteMeta(activeNote.id, patch);
      setNotes((prev) => prev.map((n) => (n.id === updated.id ? updated : n)));
    } catch (err) {
      showNotice(`Update failed: ${formatNoteError(err)}`);
    }
  };

  const handleImport = async () => {
    if (!isTauriRuntime()) return;
    try {
      const picked = await openDialog({
        multiple: false,
        filters: [
          {
            name: "Documents",
            extensions: ["docx", "doc", "odt", "rtf", "html", "htm", "md", "tex", "txt", "xml"],
          },
        ],
      });
      if (!picked || typeof picked !== "string") return;
      setBusy(true);
      const imported = await tauriApi.importNoteDocument(
        picked,
        activeClassId || "",
        "GEN",
        activeScheme
      );
      await refreshAll();
      selectNote(imported.id);
      showNotice(`Imported "${imported.payload.title}".`);
    } catch (err) {
      showNotice(`Import failed: ${formatNoteError(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleReverseGuide = async (selectedText: string) => {
    const scheme = activeScheme === "en" ? "hi" : activeScheme;
    try {
      const phonetic = await tauriApi.indicReverseTransliterate(scheme, selectedText);
      const addition = `${selectedText} (${phonetic})`;
      handleMarkdownChange(markdown.replace(selectedText, addition));
      showNotice(`Added phonetic guide: ${addition}`);
    } catch (err) {
      showNotice(`Phonetic guide failed: ${formatNoteError(err)}`);
    }
  };

  const filteredNotes = useMemo(() => {
    let list = notes.filter((n) => (n.payload.workspace_id || "default") === activeWorkspaceId);
    if (selection.kind === "smart") {
      if (selection.id === "trash") list = list.filter((n) => n.payload.trashed);
      else {
        list = list.filter((n) => !n.payload.trashed);
        if (selection.id === "favorites") list = list.filter((n) => n.payload.favorite);
        if (selection.id === "goals") list = list.filter((n) => n.payload.goal?.enabled);
        if (selection.id === "drafts") list = list.filter((n) => (n.payload.status ?? "draft") === "draft");
      }
    } else if (selection.kind === "folder") {
      list = list.filter((n) => !n.payload.trashed && n.payload.folder_id === selection.id);
    } else if (selection.kind === "filter") {
      const flt = filters.find((f) => f.id === selection.id);
      list = list.filter((n) => !n.payload.trashed);
      if (flt) {
        const kw = flt.payload.keyword.trim().toLowerCase();
        if (kw) {
          list = list.filter(
            (n) =>
              n.payload.title.toLowerCase().includes(kw) ||
              (n.payload.tags || []).some((t) => t.toLowerCase().includes(kw)) ||
              (n.payload.preview_snippet || "").toLowerCase().includes(kw)
          );
        }
        if (flt.payload.only_with_goal) list = list.filter((n) => n.payload.goal?.enabled);
      }
    }

    const q = searchQuery.trim().toLowerCase();
    if (q) {
      list = list.filter(
        (n) =>
          n.payload.title.toLowerCase().includes(q) ||
          (n.payload.preview_snippet || "").toLowerCase().includes(q) ||
          n.payload.subject_code.toLowerCase().includes(q)
      );
    }

    const sorted = [...list];
    if (sortBy === "title") sorted.sort((a, b) => a.payload.title.localeCompare(b.payload.title));
    else if (sortBy === "words") sorted.sort((a, b) => (b.payload.word_count || 0) - (a.payload.word_count || 0));
    else if (sortBy === "manual") sorted.sort((a, b) => (a.payload.sort_order || 0) - (b.payload.sort_order || 0));
    else sorted.sort((a, b) => b.updated_at.localeCompare(a.updated_at));
    return sorted;
  }, [notes, activeWorkspaceId, selection, filters, searchQuery, sortBy]);

  const listTitle = useMemo(() => {
    if (selection.kind === "smart") {
      return {
        all: "All Notes",
        favorites: "Favorites",
        goals: "With Goals",
        drafts: "Drafts",
        trash: "Trash",
      }[selection.id];
    }
    if (selection.kind === "folder") return folders.find((f) => f.id === selection.id)?.payload.name || "Folder";
    return filters.find((f) => f.id === selection.id)?.payload.name || "Filter";
  }, [selection, folders, filters]);

  const currentWords = markdown.trim() ? markdown.trim().split(/\s+/).length : 0;
  const sprintDelta = sprintSecondsLeft > 0 ? Math.max(0, currentWords - sprintStartWords) : 0;

  return (
    <div
      style={{
        backgroundColor: theme.canvasBg,
        color: theme.text,
        borderColor: theme.border,
      }}
      className={
        isFullScreen
          ? "fixed inset-0 z-[60] flex h-[100dvh] w-full flex-col overflow-hidden pt-12 transition-opacity duration-200"
          : "flex h-[calc(100dvh-7.5rem)] min-h-0 flex-col overflow-hidden rounded-[var(--radius-lg)] border shadow-[var(--shadow-sm)] md:h-[calc(100dvh-3.5rem)]"
      }
    >
      {/* Full-Screen Auto-Hiding Hover Bar */}
      {isFullScreen && (
        <FullScreenOverlayBar
          theme={theme}
          visible={fsBarVisible}
          noteTitle={activeNote?.payload.title ?? "Untitled Note"}
          wordCount={currentWords}
          activeScheme={activeScheme}
          imeEnabled={imeEnabled}
          isNativeFullscreen={fullScreenMode === "native"}
          canToggleNative={isTauriRuntime()}
          onExit={exitFullScreen}
          onToggleIme={() => setImeEnabled((v) => !v)}
          onToggleInspector={() => setShowInspector((v) => !v)}
          onToggleNativeFullscreen={toggleNativeFullScreen}
          onHoverEnter={() => {
            if (fsHideTimerRef.current) window.clearTimeout(fsHideTimerRef.current);
            setFsBarVisible(true);
          }}
          onHoverLeave={scheduleFsBarHide}
        />
      )}

      {/* Clean 3-Zone 44px Top Studio Header */}
      {!isFullScreen && (
        <header
          style={{ backgroundColor: theme.sidebarBg, borderColor: theme.border }}
          className="flex h-11 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs"
        >
          {/* Left Zone: Navigator Toggle + Mode Dropdown + Save Dot */}
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={() => setShowLibrary((v) => !v)}
              style={{
                backgroundColor: showLibrary ? theme.accentSoft : "transparent",
                color: showLibrary ? theme.accent : theme.text,
              }}
              className="rounded-md p-1.5 hover:bg-black/5"
              title="Toggle Navigator (⌘B)"
              aria-label="Toggle Navigator"
            >
              <PanelLeft className="h-4 w-4" />
            </button>

            <div className="relative">
              <button
                type="button"
                onClick={() => setShowModeMenu((v) => !v)}
                style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                className="inline-flex items-center gap-1 rounded-md border px-2 py-1 text-[11px] font-medium capitalize"
                title="Switch Studio Mode"
              >
                {mode}
                <ChevronDown className="h-3 w-3 opacity-60" />
              </button>
              {showModeMenu && (
                <>
                  <div className="fixed inset-0 z-30" onClick={() => setShowModeMenu(false)} />
                  <div
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="absolute left-0 top-8 z-40 w-36 rounded-lg border p-1 shadow-xl text-[11px]"
                  >
                    {(["write", "board", "grid", "snowflake", "timeline"] as StudioMode[]).map((m) => (
                      <button
                        key={m}
                        type="button"
                        onClick={() => {
                          setMode(m);
                          setShowModeMenu(false);
                        }}
                        style={{
                          backgroundColor: mode === m ? theme.accentSoft : "transparent",
                          color: mode === m ? theme.accent : theme.text,
                        }}
                        className="flex w-full rounded px-2 py-1.5 text-left capitalize font-medium hover:bg-black/5"
                      >
                        {m}
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>

            <div className="hidden xl:flex">
              <SaveStatusBadge status={saveStatus} />
            </div>
          </div>

          {/* Center Zone: Clean Inline Active Note Title (hidden when header is tight) */}
          <div className="hidden min-w-0 flex-1 truncate px-2 text-center lg:block">
            {activeNote ? (
              <span
                className="inline-block max-w-full truncate text-xs font-semibold opacity-90"
                title={activeNote.payload.title}
              >
                {activeNote.payload.title}
              </span>
            ) : (
              <span className="truncate text-xs opacity-50">Prepare Notes</span>
            )}
          </div>

          {/* Right Zone: <= 6 Primary Controls */}
          <div className="flex items-center gap-1.5 shrink-0">
            {activeNote &&
              (noteDial && noteDial.payload.target_entity_id === activeNote.id ? (
                <DialCodeBadge
                  code={noteDial.payload.code}
                  label={activeNote.payload.title}
                  scanCount={noteDial.payload.scan_count}
                  onRemove={async () => {
                    await tauriApi.revokeDialCode(noteDial.id).catch(() => {});
                    setNoteDial(null);
                  }}
                />
              ) : (
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const created = await tauriApi.generateDialCode({
                        target_entity_type: "note",
                        target_entity_id: activeNote.id,
                        label: activeNote.payload.title,
                        subject_code: activeNote.payload.subject_code || "GEN",
                      });
                      setNoteDial(created);
                    } catch {
                      // ignore
                    }
                  }}
                  className="inline-flex h-7 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2 text-[11px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                  title="Generate offline DIAL QR code for this note"
                >
                  <QrCode className="h-3.5 w-3.5" />
                  <span className="hidden xl:inline">DIAL QR</span>
                </button>
              ))}
            {sprintSecondsLeft > 0 && (
              <span
                style={{ backgroundColor: theme.accentSoft, color: theme.accent }}
                className="rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold"
              >
                {Math.floor(sprintSecondsLeft / 60)}:{String(sprintSecondsLeft % 60).padStart(2, "0")}
              </span>
            )}

            {/* Compact Indic IME Pill */}
            <div className="relative flex items-center">
              <button
                type="button"
                onClick={() => setImeEnabled((v) => !v)}
                style={{
                  backgroundColor: imeEnabled && activeScheme !== "en" ? theme.accent : theme.paneBg,
                  color: imeEnabled && activeScheme !== "en" ? "#FFFFFF" : theme.text,
                  borderColor: theme.border,
                }}
                className="inline-flex items-center gap-1 rounded-l-md border px-2 py-1 text-[10px] font-semibold"
                title="Toggle Indic Phonetic IME (⌘⇧L)"
              >
                <Languages className="h-3 w-3" />
                {imeEnabled && activeScheme !== "en" ? activeScheme.toUpperCase() : "EN"}
              </button>
              <button
                type="button"
                onClick={() => setShowLangMenu((v) => !v)}
                style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
                className="rounded-r-md border border-l-0 px-1 py-1 hover:bg-black/5"
                aria-label="Choose Indic Language"
              >
                <ChevronDown className="h-3 w-3" />
              </button>
              {showLangMenu && (
                <>
                  <div className="fixed inset-0 z-30" onClick={() => setShowLangMenu(false)} />
                  <div
                    style={{ backgroundColor: theme.paneBg, borderColor: theme.border }}
                    className="absolute right-0 top-8 z-40 max-h-64 w-52 overflow-y-auto rounded-lg border p-1 shadow-xl text-[11px]"
                  >
                    {INDIC_NATIVE_LANGUAGES.map((l) => (
                      <button
                        key={l.id}
                        type="button"
                        onClick={() => {
                          setActiveScheme(l.id);
                          if (l.id !== "en") setImeEnabled(true);
                          setShowLangMenu(false);
                        }}
                        style={{
                          backgroundColor: activeScheme === l.id ? theme.accentSoft : "transparent",
                          color: activeScheme === l.id ? theme.accent : theme.text,
                        }}
                        className="flex w-full justify-between rounded px-2 py-1 text-left hover:bg-black/5"
                      >
                        <span>{l.native}</span>
                        <span className="opacity-60">{l.label}</span>
                      </button>
                    ))}
                  </div>
                </>
              )}
            </div>

            {/* Write | Preview | Split Segmented Toggle (full on xl, compact button below) */}
            <div
              style={{ borderColor: theme.border, backgroundColor: theme.paneBg }}
              className="hidden items-center rounded-md border p-0.5 text-[10px] font-medium xl:flex"
            >
              {(["none", "preview", "split"] as const).map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => {
                    setRightPane(p);
                    hostRef.current?.setRightPane(p);
                  }}
                  style={{
                    backgroundColor: rightPane === p ? theme.accentSoft : "transparent",
                    color: rightPane === p ? theme.accent : theme.muted,
                  }}
                  className="rounded px-2 py-0.5"
                >
                  {p === "none" ? "Write" : p === "preview" ? "Preview" : "Split"}
                </button>
              ))}
            </div>

            <button
              type="button"
              onClick={() => {
                const next = rightPane === "none" ? "preview" : rightPane === "preview" ? "split" : "none";
                setRightPane(next);
                hostRef.current?.setRightPane(next);
              }}
              style={{ borderColor: theme.border, backgroundColor: theme.paneBg, color: theme.text }}
              className="inline-flex h-7 items-center rounded-md border px-2 text-[11px] font-medium capitalize xl:hidden"
              title="Cycle layout: Write / Preview / Split"
            >
              {rightPane === "none" ? "Write" : rightPane === "preview" ? "Preview" : "Split"}
            </button>

            {/* Live Co-Editing Toggle (CRDT over Cloudflare Durable Object) */}
            {activeNote && (
              <div className="hidden items-center gap-1 sm:flex">
                <button
                  type="button"
                  onClick={() => setSharedWithStaff((v) => !v)}
                  style={{
                    backgroundColor: sharedWithStaff ? theme.accentSoft : "transparent",
                    color: sharedWithStaff ? theme.accent : theme.muted,
                    borderColor: theme.border,
                  }}
                  className="inline-flex h-7 items-center gap-1 rounded-md border px-2 text-[10px] font-medium hover:bg-black/5"
                  title="Toggle real-time staff co-editing via Cloudflare Edge"
                >
                  <Users className="h-3 w-3" />
                  <span>{sharedWithStaff ? "Shared" : "Share"}</span>
                </button>
                {collabPeers.length > 0 && (
                  <div className="flex -space-x-1">
                    {collabPeers.slice(0, 3).map((peer, idx) => (
                      <span
                        key={`${peer.actor}-${idx}`}
                        title={`${peer.actor} (${peer.role})`}
                        style={{ backgroundColor: theme.accent }}
                        className="inline-flex h-6 w-6 items-center justify-center rounded-full border border-white text-[9px] font-semibold text-white"
                      >
                        {getInitials(peer.actor)}
                      </span>
                    ))}
                  </div>
                )}
              </div>
            )}

            {/* Inspector Toggle */}
            <button
              type="button"
              onClick={() => setShowInspector((v) => !v)}
              style={{
                backgroundColor: showInspector ? theme.accentSoft : "transparent",
                color: showInspector ? theme.accent : theme.text,
              }}
              className="relative rounded-md p-1.5 hover:bg-black/5"
              title="Toggle Inspector (⌘I)"
              aria-label="Toggle Inspector"
            >
              <PanelRight className="h-4 w-4" />
              {proofIssueCount > 0 && (
                <span
                  style={{ backgroundColor: theme.accent }}
                  className="absolute right-0.5 top-0.5 h-2 w-2 rounded-full"
                />
              )}
            </button>

            {/* Full Screen Button */}
            <button
              type="button"
              onClick={enterFullScreen}
              className="rounded-md p-1.5 hover:bg-black/5"
              title="Full Screen Writing (F11 / ⌘⇧Enter)"
              aria-label="Enter Full Screen"
            >
              <Maximize2 className="h-4 w-4" />
            </button>

            {/* Primary CTA */}
            {activeNote ? (
              <button
                type="button"
                onClick={() => setShowExport(true)}
                style={{ backgroundColor: theme.accent }}
                className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11px] font-medium text-white hover:opacity-95"
              >
                <Download className="h-3.5 w-3.5" />
                Export
              </button>
            ) : (
              <button
                type="button"
                onClick={() => setShowNewModal(true)}
                style={{ backgroundColor: theme.accent }}
                className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-[11px] font-medium text-white"
              >
                <Plus className="h-3.5 w-3.5" />
                New
              </button>
            )}

            {/* Overflow Menu */}
            <StudioOverflowMenu
              open={showOverflowMenu}
              onToggle={() => setShowOverflowMenu((v) => !v)}
              onClose={() => setShowOverflowMenu(false)}
              theme={theme}
              typography={typography}
              onUpdateTypography={updateTypography}
              sprintSecondsLeft={sprintSecondsLeft}
              sprintRunning={sprintRunning}
              sprintDelta={sprintDelta}
              currentWords={currentWords}
              onStartSprint={(m) => {
                setSprintSecondsLeft(m * 60);
                setSprintStartWords(currentWords);
                setSprintRunning(true);
              }}
              onToggleSprintRun={() => setSprintRunning((r) => !r)}
              onResetSprint={() => {
                setSprintRunning(false);
                setSprintSecondsLeft(0);
              }}
              onOpenDict={() => setShowDict(true)}
              onNewDraft={() => setShowNewModal(true)}
              onImport={handleImport}
              onSaveNow={() => activeNote && persistMarkdownNow(activeNote.id, markdown, true)}
              onExport={() => setShowExport(true)}
              hasActiveNote={Boolean(activeNote)}
              engineMeta={status ? `${status.indic_languages_count} Indic langs • ${status.wordcraft_command_count} cmds` : null}
            />
          </div>
        </header>
      )}

      {notice && (
        <div
          style={{ backgroundColor: theme.accentSoft, color: theme.accent, borderColor: theme.border }}
          className="flex items-center justify-between border-b px-3 py-1 text-xs font-medium"
        >
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)}>
            <X className="h-3 w-3" />
          </button>
        </div>
      )}

      {/* Main Studio Body */}
      <div className="relative flex flex-1 min-h-0 overflow-hidden">
        {!isFullScreen && showLibrary && (
          <NoteNavigatorDrawer
            theme={theme}
            workspaces={workspaces}
            activeWorkspaceId={activeWorkspaceId}
            folders={folders}
            filters={filters}
            notes={notes}
            filteredNotes={filteredNotes}
            selection={selection}
            sortBy={sortBy}
            searchQuery={searchQuery}
            activeNoteId={activeNoteId}
            previewLines={typography.previewLines}
            titleLabel={listTitle}
            canGoBack={navIdx > 0}
            canGoForward={navIdx >= 0 && navIdx < navHistory.length - 1}
            onBack={() => {
              if (navIdx > 0) {
                const nextIdx = navIdx - 1;
                setNavIdx(nextIdx);
                setActiveNoteId(navHistory[nextIdx]);
              }
            }}
            onForward={() => {
              if (navIdx < navHistory.length - 1) {
                const nextIdx = navIdx + 1;
                setNavIdx(nextIdx);
                setActiveNoteId(navHistory[nextIdx]);
              }
            }}
            onSelectWorkspace={setActiveWorkspaceId}
            onOpenNewWorkspace={() => setShowNewWorkspace(true)}
            onSelect={setSelection}
            onCreateFolder={async (name, parentId) => {
              await tauriApi.upsertNoteFolder(null, {
                workspace_id: activeWorkspaceId,
                parent_id: parentId,
                name,
                color: "neutral",
                goal: { enabled: false, target: 500, unit: "words", mode: "at_least", deadline: "" },
                expanded: true,
                sort_order: folders.length,
              });
              refreshAll();
            }}
            onDeleteFolder={async (id) => {
              await tauriApi.deleteNoteFolder(id);
              if (selection.kind === "folder" && selection.id === id) {
                setSelection({ kind: "smart", id: "all" });
              }
              refreshAll();
            }}
            onCreateFilter={async (name, keyword) => {
              await tauriApi.upsertNoteFilter(null, {
                workspace_id: activeWorkspaceId,
                name,
                color: "neutral",
                keyword,
                text_contains: "",
                only_with_goal: false,
                status_filter: null,
              });
              refreshAll();
            }}
            onDeleteFilter={async (id) => {
              await tauriApi.deleteNoteFilter(id);
              refreshAll();
            }}
            onOpenBackupsModal={() => setShowBackups(true)}
            onSearchChange={setSearchQuery}
            onSortChange={setSortBy}
            onSelectNote={(id) => selectNote(id, true)}
            onNewNote={() => setShowNewModal(true)}
            onToggleFavorite={async (n) => {
              const updated = await tauriApi.updatePreparedNoteMeta(n.id, {
                favorite: !n.payload.favorite,
              });
              setNotes((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
            }}
            onDuplicate={async (id) => {
              const dup = await tauriApi.duplicatePreparedNote(id);
              await refreshAll();
              selectNote(dup.id);
              showNotice(`Duplicated "${dup.payload.title}".`);
            }}
            onGlueNext={async (pId, sId) => {
              await tauriApi.gluePreparedNotes(pId, sId);
              await refreshAll();
              if (activeNoteId === pId) loadNote(pId, 1);
              showNotice("Merged notes (second note moved to Trash).");
            }}
            onTrashOrRestore={async (n) => {
              const updated = await tauriApi.updatePreparedNoteMeta(n.id, {
                trashed: !n.payload.trashed,
              });
              setNotes((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
              showNotice(updated.payload.trashed ? "Moved to Trash." : "Restored from Trash.");
            }}
            onDeleteForever={(n) => setDeleteTarget(n)}
          />
        )}

        {/* Center Pane: Write OR Visual Planner */}
        <main className="flex-1 min-w-0 min-h-0 overflow-hidden">
          {mode !== "write" ? (
            <NotePlannerViews
              mode={mode}
              theme={theme}
              planner={planner}
              onChange={(next) => {
                setPlanner(next);
                tauriApi.saveNotePlanner(activeWorkspaceId, next).catch(() => {});
              }}
              onDraftNote={async (title, synopsis) => {
                const created = await tauriApi.createPreparedNote({
                  title,
                  classId: activeClassId || "",
                  subjectCode: "GEN",
                  languageCode: activeScheme,
                  template: "lesson",
                });
                if (synopsis.trim()) {
                  await tauriApi.savePreparedNoteMarkdown(
                    created.id,
                    `# ${title}\n\n${synopsis}\n`
                  );
                }
                await tauriApi.updatePreparedNoteMeta(created.id, {
                  workspace_id: activeWorkspaceId,
                  folder_id: selection.kind === "folder" ? selection.id : null,
                });
                await refreshAll();
                selectNote(created.id);
              }}
              onOpenMindMap={() => setActiveModule("mindmap")}
            />
          ) : !activeNote ? (
            <div className="flex h-full flex-col items-center justify-center p-8 text-center space-y-3">
              <FilePlus2 className="h-10 w-10" style={{ color: theme.accent }} />
              <h2 className="text-lg font-semibold">Prepare Classroom Notes Offline</h2>
              <p className="max-w-md text-xs opacity-70">
                Write distraction-free bilingual lessons in all 22 Scheduled Indian languages with
                pure-Rust phonetic input, visual planners, offline proofing, and compiled export.
              </p>
              <button
                type="button"
                onClick={() => setShowNewModal(true)}
                style={{ backgroundColor: theme.accent }}
                className="rounded px-4 py-2 text-xs font-medium text-white"
              >
                Create First Note
              </button>
            </div>
          ) : (
            <WordCraftHost
              ref={hostRef}
              noteId={activeNote.id}
              noteTitle={activeNote.payload.title}
              noteUpdatedAt={activeNote.updated_at}
              allNotes={notes}
              openTabIds={openTabIds}
              theme={theme}
              typography={typography}
              webHostAvailable={Boolean(status?.web_host_available)}
              markdown={markdown}
              pageCount={activeNote.payload.page_count}
              previewPath={previewPath}
              previewPage={previewPage}
              activeScheme={activeScheme}
              imeEnabled={imeEnabled}
              busy={busy}
              proofIssueCount={proofIssueCount}
              proofIssues={proofIssues}
              onOpenProof={() => {
                if (showInspector && inspectorTab === "proof") {
                  setShowInspector(false);
                } else {
                  setShowInspector(true);
                  setInspectorTab("proof");
                }
              }}
              onLookupDict={(word) => {
                setShowInspector(true);
                setInspectorTab("dict");
                setDictLookupQuery(word);
              }}
              onRightPaneChange={setRightPane}
              onEditorTyping={() => {
                if (isFullScreen && fsBarVisible) {
                  setFsBarVisible(false);
                }
              }}
              onSelectTab={(id) => selectNote(id, true)}
              onCloseTab={(id) => {
                setOpenTabIds((tabs) => {
                  const next = tabs.filter((t) => t !== id);
                  if (activeNoteId === id && next.length > 0) {
                    setActiveNoteId(next[next.length - 1]);
                  }
                  return next;
                });
              }}
              onMarkdownChange={handleMarkdownChange}
              onChangePreviewPage={(pg) => {
                setPreviewPage(pg);
                loadNote(activeNote.id, pg);
              }}
              onRefreshPreview={() => persistMarkdownNow(activeNote.id, markdown, true)}
              onSelectionReverse={handleReverseGuide}
            />
          )}
        </main>

        {/* Right Slide-Over Drawer: 4-Tab Inspector */}
        {showInspector && activeNote && mode === "write" && (
          <div className="absolute inset-y-0 right-0 z-30 min-h-0">
            <NoteInspector
              theme={theme}
              note={activeNote}
              markdown={markdown}
              folders={folders}
              activeTab={inspectorTab}
              onTabChange={setInspectorTab}
              onIssueCountChange={setProofIssueCount}
              dictQuery={dictLookupQuery}
              onInsertAtCaret={(text) => hostRef.current?.insertAtCaret(text)}
              onInsertFootnote={(headword, meaning, bookname) => {
                const existing = markdown.match(/\[\^(\d+)\]:/g) || [];
                const nextNum = existing.length + 1;
                const refMarker = `[^${nextNum}]`;
                const defLine = `[^${nextNum}]: **${headword}** — ${meaning} *(${bookname})*`;
                hostRef.current?.insertAtCaret(refMarker, defLine);
              }}
              onOpenPackManager={() => {
                setDictModalTab("stardict");
                setShowDict(true);
              }}
              onPatchMeta={handlePatchMeta}
              onReplaceMarkdown={handleMarkdownChange}
              onJumpToLine={(ln) => hostRef.current?.jumpToLine(ln)}
              onClose={() => setShowInspector(false)}
              onOpenNoteById={(id) => selectNote(id, true)}
              onCreateSnapshot={async (label) => {
                const snap = await tauriApi.createNoteSnapshot(activeNote.id, label, markdown);
                setNotes((prev) =>
                  prev.map((n) =>
                    n.id === activeNote.id
                      ? { ...n, payload: { ...n.payload, snapshots: [snap, ...(n.payload.snapshots || [])] } }
                      : n
                  )
                );
                showNotice(`Saved snapshot "${snap.label}".`);
              }}
              onRestoreSnapshot={async (snapId) => {
                const restored = await tauriApi.restoreNoteSnapshot(activeNote.id, snapId);
                setNotes((prev) => prev.map((n) => (n.id === restored.id ? restored : n)));
                await loadNote(activeNote.id, 1);
                showNotice("Restored revision snapshot.");
              }}
              onNotice={showNotice}
            />
          </div>
        )}
      </div>

      {/* Modals */}
      {showNewModal && (
        <NoteGeneratorModal
          classId={activeClassId || ""}
          subjectCode="SCI"
          defaultLanguage={activeScheme}
          onClose={() => setShowNewModal(false)}
          onCreated={async (note) => {
            await tauriApi.updatePreparedNoteMeta(note.id, {
              workspace_id: activeWorkspaceId,
              folder_id: selection.kind === "folder" ? selection.id : null,
            });
            await refreshAll();
            selectNote(note.id);
            showNotice(`Created "${note.payload.title}".`);
          }}
        />
      )}

      {showExport && activeNote && (
        <NoteExportModal
          note={activeNote}
          markdown={markdown}
          activeFolder={activeFolder}
          onClose={() => setShowExport(false)}
          onSuccess={showNotice}
          onSentToSlideshow={() => setActiveModule("slideshow")}
        />
      )}

      {showDict && (
        <IndicDictionaryModal
          initialLang={activeScheme}
          initialTab={dictModalTab}
          onClose={() => {
            setShowDict(false);
            setDictModalTab("lexicon");
          }}
          onNotice={showNotice}
        />
      )}

      {showQuickOpen && (
        <QuickOpenModal
          notes={notes}
          onPick={(id) => selectNote(id, true)}
          onClose={() => setShowQuickOpen(false)}
        />
      )}

      {showNewWorkspace && (
        <NewWorkspaceModal
          onCreate={async (name, template) => {
            const ws = await tauriApi.createNoteWorkspace(name, template);
            setActiveWorkspaceId(ws.id);
            await refreshAll(ws.id);
            showNotice(`Created workspace "${ws.payload.name}".`);
          }}
          onClose={() => setShowNewWorkspace(false)}
        />
      )}

      {showBackups && (
        <BackupsAndFoldersModal
          workspaceId={activeWorkspaceId}
          onRefreshAll={() => refreshAll()}
          onNotice={showNotice}
          onClose={() => setShowBackups(false)}
        />
      )}

      {deleteTarget && (
        <ConfirmDeleteModal
          open={true}
          title="Delete Note Permanently"
          description={`Permanently delete "${deleteTarget.payload.title}" and its local WordCraft archive?`}
          onCancel={() => setDeleteTarget(null)}
          onConfirm={async () => {
            const id = deleteTarget.id;
            setDeleteTarget(null);
            await tauriApi.deletePreparedNote(id);
            await refreshAll();
            showNotice("Deleted note permanently.");
          }}
        />
      )}
    </div>
  );
};
