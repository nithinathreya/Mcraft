import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { emit, listen } from "@tauri-apps/api/event";
import {
  BarChart3,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  Compass,
  CopyPlus,
  Download,
  Image as ImageIcon,
  Layers,
  Loader2,
  MonitorPlay,
  Palette,
  Play,
  Plus,
  Presentation,
  QrCode,
  Search,
  Shapes,
  Table2,
  Terminal,
  Trash2,
  Type,
  Upload,
  Wand2,
  X,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { DialCodeBadge } from "@/components/common/DialCodeBadge";
import { JsxGraphStudioModal } from "@/components/jsxgraph/JsxGraphStudioModal";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import { uploadFileForLan } from "@/lib/lanFileTransfer";
import { useViewport } from "@/hooks/useViewport";
import type { SlideDeckRecord, SlideEngineStatus } from "@/lib/types";
import { useAppStore } from "@/store/appStore";
import { ClassroomGeneratorModal } from "./ClassroomGeneratorModal";
import { CommandPaletteDrawer } from "./CommandPaletteDrawer";
import { DeckEngineHost } from "./DeckEngineHost";
import { SlideStageRenderer } from "./SlideStageRenderer";
import { ReuseSlidesModal } from "./ReuseSlidesModal";
import { SlideExportModal } from "./SlideExportModal";
import {
  bytesToBase64,
  flattenIrSlides,
  formatSlideError,
  getMaxFragmentStep,
  type AutoAnimatePair,
  type SlideDeckIr,
  type SlideElement,
  type SlideIrEnvelope,
  type SlideMetaPatch,
  QUICK_ANIMATIONS,
  QUICK_CHARTS,
  QUICK_LAYOUTS,
  QUICK_SHAPES,
  QUICK_TRANSITIONS,
  rasterizeImageToPngBytes,
  SLIDE_THEMES,
  STARTER_DECKS,
} from "./slideBridge";

export const SlideStudioView: React.FC = () => {
  const { activeClassId } = useAppStore();
  const notesRevision = useAppStore((s) => s.lanSyncRevisions.notes ?? 0);
  const { isPhone, isDesktop } = useViewport();
  const [engineStatus, setEngineStatus] = useState<SlideEngineStatus | null>(null);
  const [decks, setDecks] = useState<SlideDeckRecord[]>([]);
  const [activeDeckId, setActiveDeckId] = useState<string | null>(null);
  const [ir, setIr] = useState<SlideDeckIr | null>(null);
  const [selectedElementId, setSelectedElementId] = useState<string | null>(null);
  const [canUndo, setCanUndo] = useState(false);
  const [canRedo, setCanRedo] = useState(false);
  const [activeH, setActiveH] = useState(0);
  const [activeV, setActiveV] = useState(0);
  const [activeFragment, setActiveFragment] = useState(0);
  const [autoAnimatePairs, setAutoAnimatePairs] = useState<AutoAnimatePair[]>([]);
  const [showOverview, setShowOverview] = useState(false);
  const [showJumpModal, setShowJumpModal] = useState(false);
  const [jumpInput, setJumpInput] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [subjectFilter, setSubjectFilter] = useState("all");
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("saved");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [deckDial, setDeckDial] = useState<import("@/lib/types").JsonDocument<import("@/lib/types").DialCodePayload> | null>(null);

  useEffect(() => {
    if (!activeDeckId) {
      setDeckDial(null);
      return;
    }
    tauriApi
      .listDialCodes("slide_deck")
      .then((list) => {
        const hit = list.find((d) => d.payload.target_entity_id === activeDeckId && d.payload.status === "active") ?? null;
        setDeckDial(hit);
      })
      .catch(() => {});
  }, [activeDeckId]);

  // Modals & drawers
  const [showNewModal, setShowNewModal] = useState(false);
  const [showGenerator, setShowGenerator] = useState(false);
  const [showJsxGraphModal, setShowJsxGraphModal] = useState(false);
  const [editingJsxGraphEl, setEditingJsxGraphEl] = useState<SlideElement | null>(null);
  const [headerMenuOpen, setHeaderMenuOpen] = useState(false);
  const [showExport, setShowExport] = useState(false);
  const [showReuse, setShowReuse] = useState(false);
  const [showCmdPalette, setShowCmdPalette] = useState(false);
  const [showMcpInfo, setShowMcpInfo] = useState(false);
  const [mcpConfigJson, setMcpConfigJson] = useState<string>("");
  const [deleteTarget, setDeleteTarget] = useState<SlideDeckRecord | null>(null);
  const [openRibbonMenu, setOpenRibbonMenu] = useState<
    null | "layout" | "shape" | "chart" | "theme" | "transition" | "animate"
  >(null);
  const [showDecksRail, setShowDecksRail] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= 1024 : true
  );
  const [fullscreenEdit, setFullscreenEdit] = useState(false);

  // New deck modal fields
  const [newTitle, setNewTitle] = useState("New Classroom Lesson");
  const [newSubject, setNewSubject] = useState("SCI");
  const [newTemplate, setNewTemplate] = useState("ncert_lesson");
  const [newTheme, setNewTheme] = useState("deckcraft");
  const [newError, setNewError] = useState<string | null>(null);

  // Fullscreen in-app classroom projection overlay
  const [showMode, setShowMode] = useState<"off" | "speaker" | "kiosk">("off");
  const [showBlackout, setShowBlackout] = useState<"none" | "black" | "white">("none");
  const picInputRef = useRef<HTMLInputElement | null>(null);
  const importInputRef = useRef<HTMLInputElement | null>(null);
  const swipeStartRef = useRef<{ x: number; y: number } | null>(null);
  const saveTimerRef = useRef<number | null>(null);

  const showNotice = useCallback((msg: string) => {
    setNotice(msg);
    setTimeout(() => setNotice((cur) => (cur === msg ? null : cur)), 5000);
  }, []);

  const refreshDecks = useCallback(async () => {
    try {
      const list = await tauriApi.listSlideDecks();
      setDecks(list);
      setActiveDeckId((prev) => (prev && list.some((d) => d.id === prev) ? prev : list[0]?.id ?? null));
    } catch (err) {
      showNotice(`Failed to load presentations: ${formatSlideError(err)}`);
    }
  }, [showNotice]);

  useEffect(() => {
    tauriApi.getSlideEngineStatus().then(setEngineStatus).catch(() => {});
    refreshDecks();
  }, [refreshDecks, notesRevision]);

  // Keep active deck synced when another teacher or Host PC saves over School LAN
  useEffect(() => {
    if (notesRevision === 0 || !activeDeckId || busy || saveStatus === "saving") return;
    loadActiveDeckContent(activeDeckId);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [notesRevision]);

  const activeDeck = useMemo(
    () => decks.find((d) => d.id === activeDeckId) ?? null,
    [decks, activeDeckId]
  );

  const applyIrEnvelope = useCallback(
    (env: SlideIrEnvelope) => {
      setIr(env.ir);
      setCanUndo(Boolean(env.can_undo));
      setCanRedo(Boolean(env.can_redo));
      if (isTauriRuntime() && activeDeckId) {
        emit("slideshow:ir-updated", { deckId: activeDeckId }).catch(() => {});
      }
    },
    [activeDeckId]
  );

  const loadActiveDeckContent = useCallback(
    async (deckId: string) => {
      setBusy(true);
      try {
        const env = (await tauriApi.slideIrLoad(deckId)) as unknown as SlideIrEnvelope;
        setIr(env.ir);
        setCanUndo(Boolean(env.can_undo));
        setCanRedo(Boolean(env.can_redo));
      } catch (err) {
        showNotice(`Could not open deck: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [showNotice]
  );

  useEffect(() => {
    if (saveTimerRef.current) {
      window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = null;
    }
    if (!activeDeckId) {
      setIr(null);
      setSelectedElementId(null);
      setCanUndo(false);
      setCanRedo(false);
      return;
    }
    setActiveH(0);
    setActiveV(0);
    setActiveFragment(0);
    setSelectedElementId(null);
    loadActiveDeckContent(activeDeckId);
    return () => {
      if (saveTimerRef.current) {
        window.clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }
    };
  }, [activeDeckId, loadActiveDeckContent]);

  const flatSlides = useMemo(() => flattenIrSlides(ir), [ir]);
  const currentSlideNode = ir?.columns[activeH]?.slides[activeV] ?? null;
  const activeFlatIndex = useMemo(() => {
    const idx = flatSlides.findIndex((s) => s.h === activeH && s.v === activeV);
    return idx >= 0 ? idx : 0;
  }, [flatSlides, activeH, activeV]);

  const selectHV = useCallback(
    async (nextH: number, nextV: number) => {
      const prevH = activeH;
      const prevV = activeV;
      setActiveH(nextH);
      setActiveV(nextV);
      setActiveFragment(0);
      const targetSlide = ir?.columns[nextH]?.slides[nextV];
      if (activeDeckId && targetSlide?.auto_animate && (prevH !== nextH || prevV !== nextV)) {
        try {
          const pairs = (await tauriApi.slideIrComputeAutoAnimate(
            activeDeckId,
            prevH,
            prevV,
            nextH,
            nextV
          )) as unknown as AutoAnimatePair[];
          setAutoAnimatePairs(pairs);
        } catch {
          setAutoAnimatePairs([]);
        }
      } else {
        setAutoAnimatePairs([]);
      }
    },
    [activeDeckId, activeH, activeV, flatSlides, ir]
  );

  const handleUpsertElement = useCallback(
    async (el: SlideElement) => {
      if (!activeDeckId) return;
      try {
        setSaveStatus("saving");
        const env = (await tauriApi.slideIrUpsertElement(
          activeDeckId,
          activeH,
          activeV,
          el as unknown as Record<string, unknown>
        )) as unknown as SlideIrEnvelope;
        applyIrEnvelope(env);
        setSaveStatus("saved");
      } catch (err) {
        setSaveStatus("error");
        showNotice(`Edit failed: ${formatSlideError(err)}`);
      }
    },
    [activeDeckId, activeH, activeV, applyIrEnvelope, showNotice]
  );

  const handleDeleteElement = useCallback(
    async (elementId: string) => {
      if (!activeDeckId) return;
      try {
        setSaveStatus("saving");
        const env = (await tauriApi.slideIrDeleteElement(
          activeDeckId,
          activeH,
          activeV,
          elementId
        )) as unknown as SlideIrEnvelope;
        applyIrEnvelope(env);
        setSaveStatus("saved");
      } catch (err) {
        setSaveStatus("error");
        showNotice(`Delete failed: ${formatSlideError(err)}`);
      }
    },
    [activeDeckId, activeH, activeV, applyIrEnvelope, showNotice]
  );

  const handleAddIrSlide = useCallback(
    async (direction: "horizontal" | "vertical", layout = "titleAndContent", title?: string) => {
      if (!activeDeckId) return;
      setBusy(true);
      try {
        const res = (await tauriApi.slideIrAddSlide(
          activeDeckId,
          activeH,
          activeV,
          direction,
          layout,
          title ?? (direction === "vertical" ? "Deep Dive" : "New Slide")
        )) as unknown as SlideIrEnvelope & { h: number; v: number };
        applyIrEnvelope(res);
        setActiveH(res.h);
        setActiveV(res.v);
        setActiveFragment(0);
        setSaveStatus("saved");
        refreshDecks();
      } catch (err) {
        showNotice(`Add slide failed: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeDeckId, activeH, activeV, applyIrEnvelope, refreshDecks, showNotice]
  );

  const handleReorderIrSlides = useCallback(
    async (fromH: number, fromV: number, toH: number, toV: number) => {
      if (!activeDeckId) return;
      setBusy(true);
      try {
        const res = (await tauriApi.slideIrReorderSlides(
          activeDeckId,
          fromH,
          fromV,
          toH,
          toV
        )) as unknown as SlideIrEnvelope & { h: number; v: number };
        applyIrEnvelope(res);
        setActiveH(res.h);
        setActiveV(res.v);
        setSaveStatus("saved");
        refreshDecks();
      } catch (err) {
        showNotice(`Reorder failed: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeDeckId, applyIrEnvelope, refreshDecks, showNotice]
  );

  const handleDeleteIrSlide = useCallback(
    async (h: number, v: number) => {
      if (!activeDeckId) return;
      setBusy(true);
      try {
        const res = (await tauriApi.slideIrDeleteSlide(
          activeDeckId,
          h,
          v
        )) as unknown as SlideIrEnvelope & { h: number; v: number };
        applyIrEnvelope(res);
        setActiveH(res.h);
        setActiveV(res.v);
        setSaveStatus("saved");
        refreshDecks();
      } catch (err) {
        showNotice(`Delete slide failed: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeDeckId, applyIrEnvelope, refreshDecks, showNotice]
  );

  const handleDuplicateIrSlide = useCallback(
    async (h: number, v: number) => {
      if (!activeDeckId) return;
      setBusy(true);
      try {
        const res = (await tauriApi.slideIrDuplicateSlide(
          activeDeckId,
          h,
          v
        )) as unknown as SlideIrEnvelope & { h: number; v: number };
        applyIrEnvelope(res);
        setActiveH(res.h);
        setActiveV(res.v);
        setSaveStatus("saved");
        refreshDecks();
      } catch (err) {
        showNotice(`Duplicate slide failed: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeDeckId, applyIrEnvelope, refreshDecks, showNotice]
  );

  const handleUpdateSlideMeta = useCallback(
    async (patch: SlideMetaPatch) => {
      if (!activeDeckId) return;
      try {
        setSaveStatus("saving");
        const env = (await tauriApi.slideIrUpdateSlideMeta(
          activeDeckId,
          activeH,
          activeV,
          patch as unknown as Record<string, unknown>
        )) as unknown as SlideIrEnvelope;
        applyIrEnvelope(env);
        setSaveStatus("saved");
      } catch (err) {
        setSaveStatus("error");
        showNotice(`Update failed: ${formatSlideError(err)}`);
      }
    },
    [activeDeckId, activeH, activeV, applyIrEnvelope, showNotice]
  );

  const handleCompileMarkdown = useCallback(
    async (markdown: string) => {
      if (!activeDeckId) return;
      setBusy(true);
      try {
        const env = (await tauriApi.slideIrCompileMarkdown(
          activeDeckId,
          markdown
        )) as unknown as SlideIrEnvelope;
        applyIrEnvelope(env);
        setActiveH(0);
        setActiveV(0);
        setActiveFragment(0);
        setSaveStatus("saved");
        showNotice("Compiled Markdown into 2D slide deck.");
        refreshDecks();
      } catch (err) {
        showNotice(`Markdown compile failed: ${formatSlideError(err)}`);
      } finally {
        setBusy(false);
      }
    },
    [activeDeckId, applyIrEnvelope, refreshDecks, showNotice]
  );

  const handleUndoIr = useCallback(async () => {
    if (!activeDeckId) return;
    try {
      const env = (await tauriApi.slideIrUndo(activeDeckId)) as unknown as SlideIrEnvelope;
      applyIrEnvelope(env);
      setSaveStatus("saved");
    } catch {}
  }, [activeDeckId, applyIrEnvelope]);

  const handleRedoIr = useCallback(async () => {
    if (!activeDeckId) return;
    try {
      const env = (await tauriApi.slideIrRedo(activeDeckId)) as unknown as SlideIrEnvelope;
      applyIrEnvelope(env);
      setSaveStatus("saved");
    } catch {}
  }, [activeDeckId, applyIrEnvelope]);

  // Global keyboard shortcut Cmd/Ctrl+Shift+P + Fullscreen Reveal navigation
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if ((e.metaKey || e.ctrlKey) && e.shiftKey && e.key.toLowerCase() === "p" && activeDeckId) {
        e.preventDefault();
        setShowCmdPalette((v) => !v);
        return;
      }
      if (showMode === "off") {
        if (e.key === "Escape" && fullscreenEdit && tag !== "INPUT" && tag !== "TEXTAREA") {
          setFullscreenEdit(false);
        }
        return;
      }
      if (tag === "INPUT" || tag === "TEXTAREA") return;

      const maxF = getMaxFragmentStep(currentSlideNode);
      if (e.key === "Escape") {
        if (showJumpModal) setShowJumpModal(false);
        else if (showOverview) setShowOverview(false);
        else setShowMode("off");
      } else if (e.key === "ArrowRight" || e.key === " " || e.key === "PageDown") {
        e.preventDefault();
        if (activeFragment < maxF) {
          setActiveFragment((f) => f + 1);
        } else {
          const next = flatSlides[Math.min(flatSlides.length - 1, activeFlatIndex + 1)];
          if (next) selectHV(next.h, next.v);
        }
      } else if (e.key === "ArrowLeft" || e.key === "PageUp") {
        e.preventDefault();
        if (activeFragment > 0) {
          setActiveFragment((f) => f - 1);
        } else {
          const prev = flatSlides[Math.max(0, activeFlatIndex - 1)];
          if (prev) {
            selectHV(prev.h, prev.v);
            setActiveFragment(getMaxFragmentStep(prev.slide));
          }
        }
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        const col = ir?.columns[activeH];
        if (col && activeV < col.slides.length - 1) selectHV(activeH, activeV + 1);
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        if (activeV > 0) selectHV(activeH, activeV - 1);
      } else if (e.key === "Home" && flatSlides[0]) {
        e.preventDefault();
        selectHV(flatSlides[0].h, flatSlides[0].v);
      } else if (e.key === "End" && flatSlides.length > 0) {
        e.preventDefault();
        const last = flatSlides[flatSlides.length - 1];
        selectHV(last.h, last.v);
      } else if (e.key.toLowerCase() === "o") {
        setShowOverview((o) => !o);
      } else if (e.key.toLowerCase() === "g") {
        e.preventDefault();
        setShowJumpModal((j) => !j);
      } else if (e.key.toLowerCase() === "b") {
        setShowBlackout((p) => (p === "black" ? "none" : "black"));
      } else if (e.key.toLowerCase() === "w") {
        setShowBlackout((p) => (p === "white" ? "none" : "white"));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [
    activeDeckId,
    showMode,
    fullscreenEdit,
    showOverview,
    showJumpModal,
    activeFragment,
    activeFlatIndex,
    activeH,
    activeV,
    currentSlideNode,
    flatSlides,
    ir,
    selectHV,
  ]);

  // Sync Presenter View window navigation back to main studio
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;
    listen<{
      deckId: string;
      slideIndex: number;
      h?: number;
      v?: number;
      fragment?: number;
      blackout?: "none" | "black" | "white";
    }>("slideshow:navigate", (ev) => {
      if (ev.payload.deckId !== activeDeckId) return;
      const entry =
        typeof ev.payload.h === "number" && typeof ev.payload.v === "number"
          ? { h: ev.payload.h, v: ev.payload.v }
          : flatSlides[ev.payload.slideIndex];
      if (entry) {
        setActiveH(entry.h);
        setActiveV(entry.v);
      }
      if (typeof ev.payload.fragment === "number") setActiveFragment(ev.payload.fragment);
      if (ev.payload.blackout) setShowBlackout(ev.payload.blackout);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => unlisten?.();
  }, [activeDeckId, flatSlides]);

  useEffect(() => {
    if (!isTauriRuntime() || !activeDeckId) return;
    emit("slideshow:sync-state", {
      deckId: activeDeckId,
      slideIndex: activeFlatIndex,
      h: activeH,
      v: activeV,
      fragment: activeFragment,
      totalSlides: Math.max(1, flatSlides.length),
      title: currentSlideNode?.title ?? "",
      notes: currentSlideNode?.notes ?? "",
      blackout: showBlackout,
    }).catch(() => {});
  }, [
    activeDeckId,
    activeFlatIndex,
    activeH,
    activeV,
    activeFragment,
    flatSlides.length,
    currentSlideNode,
    showBlackout,
  ]);

  // Kiosk auto-advance loop respecting per-slide auto_slide_ms & fragments
  useEffect(() => {
    if (showMode !== "kiosk" || flatSlides.length === 0) return;
    const ms =
      currentSlideNode?.auto_slide_ms ||
      ir?.auto_slide_ms ||
      5000;
    const id = setTimeout(() => {
      const maxF = getMaxFragmentStep(currentSlideNode);
      if (activeFragment < maxF) {
        setActiveFragment((f) => f + 1);
      } else {
        const nextIdx = (activeFlatIndex + 1) % flatSlides.length;
        const next = flatSlides[nextIdx];
        if (next) selectHV(next.h, next.v);
      }
    }, Math.max(1500, ms));
    return () => clearTimeout(id);
  }, [showMode, flatSlides, activeFlatIndex, activeFragment, currentSlideNode, ir?.auto_slide_ms, selectHV]);

  const handleCreateDeck = async () => {
    setBusy(true);
    setNewError(null);
    try {
      const created = await tauriApi.createSlideDeck({
        title: newTitle.trim() || "Untitled Presentation",
        classId: activeClassId || "",
        subjectCode: newSubject || "SCI",
        template: newTemplate,
        themeId: newTheme,
      });
      await refreshDecks();
      setActiveDeckId(created.id);
      setShowNewModal(false);
      showNotice(`Created "${created.payload.title}" in encrypted local vault.`);
    } catch (err) {
      const msg = formatSlideError(err);
      setNewError(msg);
      showNotice(`Create failed: ${msg}`);
    } finally {
      setBusy(false);
    }
  };

  const handleImportFile = async () => {
    try {
      if (!isTauriRuntime()) {
        if (useAppStore.getState().transportMode === "lan_browser_client") {
          importInputRef.current?.click();
          return;
        }
        showNotice("File import requires the desktop app or a School LAN connection.");
        return;
      }
      const selected = await openDialog({
        multiple: false,
        filters: [
          {
            name: "Presentations & Outlines",
            extensions: ["pptx", "potx", "ppsx", "ppt", "pot", "pps", "deckcraft", "slidecraft", "md", "txt", "rtf", "odp", "pptm"],
          },
        ],
      });
      if (!selected || typeof selected !== "string") return;
      setBusy(true);
      const res = await tauriApi.importPresentationFile(
        selected,
        activeClassId || "",
        subjectFilter === "all" ? "GEN" : subjectFilter
      );
      await refreshDecks();
      setActiveDeckId(res.deck.id);
      if (!isDesktop) setShowDecksRail(false);
      const warnText = res.warnings.length > 0 ? ` (${res.warnings.join(" ")})` : "";
      showNotice(`Imported "${res.deck.payload.title}"${warnText}`);
    } catch (err) {
      showNotice(`Import error: ${formatSlideError(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleImportBrowserFile = async (file: File) => {
    setBusy(true);
    try {
      const uploaded = await uploadFileForLan(file);
      const res = await tauriApi.importPresentationFile(
        uploaded.file_ref,
        activeClassId || "",
        subjectFilter === "all" ? "GEN" : subjectFilter
      );
      await refreshDecks();
      setActiveDeckId(res.deck.id);
      if (!isDesktop) setShowDecksRail(false);
      const warnText = res.warnings.length > 0 ? ` (${res.warnings.join(" ")})` : "";
      showNotice(`Imported "${res.deck.payload.title}"${warnText}`);
    } catch (err) {
      showNotice(`Import error: ${formatSlideError(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const handleInsertPicture = async (file: File) => {
    if (!activeDeckId) return;
    setBusy(true);
    try {
      const lower = file.name.toLowerCase();
      let payloadBytes: Uint8Array;
      let mimeName = file.name;
      if (lower.endsWith(".svg") || lower.endsWith(".heic") || lower.endsWith(".heif")) {
        const { pngBytes } = await rasterizeImageToPngBytes(file, 2);
        payloadBytes = pngBytes;
        mimeName = file.name.replace(/\.(svg|heic|heif)$/i, ".png");
        showNotice(`Converted ${file.name} to crisp 2x PNG for slide compatibility.`);
      } else {
        payloadBytes = new Uint8Array(await file.arrayBuffer());
      }
      const b64 = bytesToBase64(payloadBytes);
      const relpath = await tauriApi.slideIrSaveMedia(activeDeckId, mimeName, b64);
      await handleUpsertElement({
        id: `el_${Date.now().toString(36)}`,
        kind: "picture",
        rect: [180, 120, 560, 320],
        z_index: (currentSlideNode?.elements.length ?? 0) + 1,
        text: mimeName,
        image_relpath: relpath,
        bold: false,
        italic: false,
        underline: false,
        align: "center",
      });
      showNotice(`Inserted picture "${mimeName}".`);
    } catch (err) {
      showNotice(`Picture insert failed: ${formatSlideError(err)}`);
    } finally {
      setBusy(false);
    }
  };

  const filteredDecks = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return decks.filter((d) => {
      if (subjectFilter !== "all" && d.payload.subject_code.toUpperCase() !== subjectFilter) {
        return false;
      }
      if (!q) return true;
      return (
        d.payload.title.toLowerCase().includes(q) ||
        d.payload.subject_code.toLowerCase().includes(q) ||
        d.payload.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  }, [decks, searchQuery, subjectFilter]);

  const openPresenterDualWindow = async () => {
    if (!activeDeckId) return;
    if (!isTauriRuntime()) {
      const url = `/?presenter=1&deck=${encodeURIComponent(activeDeckId)}&slide=${activeFlatIndex}`;
      const opened = window.open(url, "_blank", "noopener");
      if (!opened) {
        setShowMode("speaker");
        showNotice("Popup blocked — opened in-app Slide Show instead.");
      }
      return;
    }
    try {
      await tauriApi.openPresenterWindow(activeDeckId, activeFlatIndex);
      setShowMode("speaker");
    } catch (err) {
      showNotice(`Presenter View error: ${formatSlideError(err)}`);
    }
  };

  const handleOpenMcpConfig = async () => {
    try {
      const cfg = await tauriApi.getSlideMcpConfig();
      setMcpConfigJson(JSON.stringify(cfg, null, 2));
      setShowMcpInfo(true);
    } catch (err) {
      showNotice(`MCP config error: ${formatSlideError(err)}`);
    }
  };

  return (
    <div className="flex min-h-[calc(100dvh-7.5rem)] flex-col gap-2.5 sm:gap-3 lg:h-[calc(100dvh-4rem)] lg:min-h-0">
      <input
        ref={importInputRef}
        type="file"
        accept=".pptx,.potx,.ppsx,.ppt,.pot,.pps,.deckcraft,.slidecraft,.md,.txt,.rtf,.pptm"
        className="hidden"
        onChange={(e) => {
          const f = e.target.files?.[0];
          if (f) handleImportBrowserFile(f);
          e.target.value = "";
        }}
      />
      {/* Studio Header Bar */}
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2.5 shadow-sm">
        {/* Row 1: Title + Primary Actions */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2.5">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-[var(--radius-sm)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]">
              <Presentation className="h-4 w-4" />
            </div>
            <div className="min-w-0">
              <h1 className="truncate whitespace-nowrap text-base font-semibold tracking-tight">
                Slide Studio
              </h1>
              <p className="hidden truncate text-[11px] text-[var(--text-secondary)] lg:block">
                Local-first slide authoring, PPTX/PDF/GIF exchange &amp; dual-screen projection
              </p>
            </div>
          </div>

          <div className="flex shrink-0 items-center gap-1.5 text-xs">
            <button
              type="button"
              onClick={() => setShowGenerator(true)}
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/40 bg-[var(--accent-subtle)] px-2.5 font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
            >
              <Wand2 className="h-3.5 w-3.5" />
              <span className="hidden xl:inline">1-Click Generate</span>
              <span className="xl:hidden">Generate</span>
            </button>

            <button
              type="button"
              onClick={handleImportFile}
              title="Import PPTX / PDF / file"
              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
            >
              <Upload className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">Import</span>
            </button>

            {/* Wide-screen secondary actions */}
            <div className="hidden items-center gap-1.5 xl:flex">
              {activeDeck && (
                <>
                  <button
                    type="button"
                    onClick={() => setShowExport(true)}
                    className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                  >
                    <Download className="h-3.5 w-3.5" /> Export
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowCmdPalette(true)}
                    className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                    title="Run any of the 331 engine commands (⌘⇧P)"
                  >
                    <Terminal className="h-3.5 w-3.5" /> Commands
                  </button>
                  <button
                    type="button"
                    onClick={openPresenterDualWindow}
                    className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                    title="Open Dual-Window Presenter View"
                  >
                    <MonitorPlay className="h-3.5 w-3.5" /> Presenter
                  </button>
                  <button
                    type="button"
                    onClick={() => setShowMode("kiosk")}
                    className="inline-flex h-8 items-center rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium hover:bg-[var(--bg-hover)]"
                    title="Auto-advancing Kiosk Loop"
                  >
                    Kiosk
                  </button>
                </>
              )}
              {isTauriRuntime() && (
              <button
                type="button"
                onClick={handleOpenMcpConfig}
                className="inline-flex h-8 items-center rounded-[var(--radius-sm)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-2 text-[10px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                title="Vault-sandboxed MCP server config"
              >
                MCP
              </button>
              )}
            </div>

            {/* Compact More menu on narrow windows */}
            <div className="relative xl:hidden">
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={headerMenuOpen}
                onClick={() => setHeaderMenuOpen((o) => !o)}
                className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 font-medium hover:bg-[var(--bg-hover)]"
              >
                <span>More</span>
                <ChevronDown className={`h-3.5 w-3.5 transition-transform ${headerMenuOpen ? "rotate-180" : ""}`} />
              </button>
              {headerMenuOpen && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setHeaderMenuOpen(false)} />
                  <div
                    role="menu"
                    className="absolute end-0 z-30 mt-1.5 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    {activeDeck && (
                      <>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            setShowExport(true);
                            setHeaderMenuOpen(false);
                          }}
                          className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                        >
                          <Download className="h-3.5 w-3.5" /> Export
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            setShowCmdPalette(true);
                            setHeaderMenuOpen(false);
                          }}
                          className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                        >
                          <Terminal className="h-3.5 w-3.5" /> Commands
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            openPresenterDualWindow();
                            setHeaderMenuOpen(false);
                          }}
                          className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                        >
                          <MonitorPlay className="h-3.5 w-3.5" /> Presenter Window
                        </button>
                        <button
                          type="button"
                          role="menuitem"
                          onClick={() => {
                            setShowMode("kiosk");
                            setHeaderMenuOpen(false);
                          }}
                          className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                        >
                          <Play className="h-3.5 w-3.5" /> Kiosk Loop
                        </button>
                        <div className="my-1 border-t border-[var(--border-subtle)]" />
                      </>
                    )}
                    {isTauriRuntime() && (
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        handleOpenMcpConfig();
                        setHeaderMenuOpen(false);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    >
                      MCP Server Config
                    </button>
                    )}
                  </div>
                </>
              )}
            </div>

            {activeDeck && (
              <button
                type="button"
                onClick={() => setShowMode("speaker")}
                className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 font-medium text-[var(--text-on-accent)] hover:opacity-90"
              >
                <Play className="h-3.5 w-3.5" />
                <span>Present</span>
              </button>
            )}
          </div>
        </div>

        {/* Row 2: Compact single-line save & engine status */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-1.5 text-[11px]">
          <div className="flex flex-wrap items-center gap-2">
            <SaveStatusBadge status={saveStatus} />
            {activeDeck &&
              (deckDial && deckDial.payload.target_entity_id === activeDeck.id ? (
                <DialCodeBadge
                  code={deckDial.payload.code}
                  label={activeDeck.payload.title}
                  scanCount={deckDial.payload.scan_count}
                  onRemove={async () => {
                    await tauriApi.revokeDialCode(deckDial.id).catch(() => {});
                    setDeckDial(null);
                  }}
                />
              ) : (
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      const created = await tauriApi.generateDialCode({
                        target_entity_type: "slide_deck",
                        target_entity_id: activeDeck.id,
                        label: activeDeck.payload.title,
                        subject_code: activeDeck.payload.subject_code || "GEN",
                      });
                      setDeckDial(created);
                    } catch {
                      // ignore
                    }
                  }}
                  className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)] hover:border-[var(--accent-primary)] hover:text-[var(--accent-primary)]"
                >
                  <QrCode className="h-3 w-3" /> DIAL QR
                </button>
              ))}
          </div>
          {engineStatus && (
            <span
              className={`whitespace-nowrap rounded-full border px-2.5 py-0.5 text-[10px] font-medium ${
                engineStatus.available
                  ? "border-emerald-300 bg-emerald-50 text-emerald-700 dark:border-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-300"
                  : "border-amber-300 bg-amber-50 text-amber-800 dark:border-amber-800 dark:bg-amber-950/50 dark:text-amber-300"
              }`}
            >
              {engineStatus.available
                ? `${engineStatus.command_count || 331} cmds ready`
                : "Engine unavailable"}
            </span>
          )}
        </div>
      </div>

      {notice && (
        <div className="flex items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2 text-xs text-[var(--text-primary)] shadow-sm">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)} className="text-[var(--text-muted)] hover:text-[var(--text-primary)]">
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Main Split Workspace */}
      <div className="grid flex-1 min-h-0 grid-cols-1 gap-3 lg:grid-cols-12">
        {/* Left: Deck Library Rail (collapsible for wider editing canvas) */}
        {showDecksRail && !fullscreenEdit && (
        <SurfaceCard className="flex flex-col min-h-0 p-3 lg:col-span-3">
          <div className="mb-2 flex items-center justify-between">
            <span className="text-xs font-semibold text-[var(--text-secondary)]">
              Decks ({filteredDecks.length})
            </span>
            <button
              type="button"
              onClick={() => setShowNewModal(true)}
              className="inline-flex items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-on-accent)]"
            >
              <Plus className="h-3 w-3" /> New Deck
            </button>
          </div>

          <div className="mb-2 flex items-center gap-1.5">
            <div className="flex flex-1 items-center gap-1.5 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1">
              <Search className="h-3 w-3 text-[var(--text-muted)]" />
              <input
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Search decks…"
                className="w-full bg-transparent text-[11px] outline-none"
              />
            </div>
            <select
              value={subjectFilter}
              onChange={(e) => setSubjectFilter(e.target.value)}
              className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-1.5 py-1 text-[11px]"
            >
              <option value="all">All</option>
              <option value="SCI">SCI</option>
              <option value="MATH">MATH</option>
              <option value="ENG">ENG</option>
              <option value="SST">SST</option>
              <option value="KAN">KAN</option>
              <option value="HIN">HIN</option>
            </select>
          </div>

          <div className="flex-1 space-y-1.5 overflow-y-auto pr-1">
            {filteredDecks.length === 0 ? (
              <div className="rounded border border-dashed border-[var(--border-default)] p-4 text-center text-xs text-[var(--text-muted)] space-y-2">
                <p>No presentations yet.</p>
                <button
                  type="button"
                  onClick={() => setShowNewModal(true)}
                  className="text-[11px] font-medium text-[var(--accent-primary)] underline"
                >
                  Create from a starter deck
                </button>
              </div>
            ) : (
              filteredDecks.map((d) => {
                const selected = d.id === activeDeckId;
                return (
                  <div
                    key={d.id}
                    onClick={() => {
                      setActiveDeckId(d.id);
                      if (!isDesktop) setShowDecksRail(false);
                    }}
                    className={`group flex cursor-pointer items-start justify-between gap-2 rounded-[var(--radius-sm)] border p-2.5 text-xs transition ${
                      selected
                        ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                        : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-strong)]"
                    }`}
                  >
                    <div className="min-w-0">
                      <p className="truncate font-semibold">{d.payload.title}</p>
                      <p className="mt-0.5 text-[10px] text-[var(--text-muted)]">
                        {d.payload.subject_code} • {d.payload.slide_count} slide(s) • {d.payload.theme_id}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        setDeleteTarget(d);
                      }}
                      className="rounded p-1 text-rose-500 opacity-100 transition hover:bg-rose-50 sm:opacity-0 sm:group-hover:opacity-100 dark:hover:bg-rose-950/40"
                      title="Delete deck"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        </SurfaceCard>
        )}

        {/* Right: MCraft Ribbon Bar + Slide Host (expands to full viewport in Fullscreen Edit) */}
        <div
          className={
            fullscreenEdit && activeDeck
              ? "fixed inset-0 z-40 flex min-h-0 flex-col gap-2 bg-[var(--bg-canvas)] px-2 pb-[max(0.75rem,var(--safe-bottom))] pt-[max(3rem,calc(var(--safe-top)+3rem))] sm:px-3"
              : `flex min-h-0 flex-col gap-2 ${
                  showDecksRail ? "lg:col-span-9" : "lg:col-span-12"
                }`
          }
        >
          {fullscreenEdit && activeDeck && (
            <div
              data-tauri-drag-region
              className="fixed inset-x-0 top-0 z-40 flex h-12 items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-sidebar)] pl-3 pr-3 pt-[var(--safe-top)] text-xs sm:pl-20 sm:pr-4"
            >
              <span className="truncate font-semibold text-[var(--text-primary)]">
                {activeDeck.payload.title} — Fullscreen Edit
              </span>
              <button
                type="button"
                onClick={() => setFullscreenEdit(false)}
                className="inline-flex h-7 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-[11px] font-medium hover:bg-[var(--bg-hover)]"
              >
                Exit{isPhone ? "" : " Fullscreen (Esc)"}
              </button>
            </div>
          )}
          {!activeDeck ? (
            <SurfaceCard className="flex flex-1 flex-col items-center justify-center p-8 text-center space-y-4">
              <Presentation className="h-10 w-10 text-[var(--accent-primary)]" />
              <div>
                <h2 className="text-lg font-semibold">Start a Classroom Presentation</h2>
                <p className="mt-1 max-w-md text-xs text-[var(--text-secondary)]">
                  Pick from 9 starter templates, import a `.pptx`/`.ppt`/`.md`/`.rtf` file, or
                  auto-generate from your Study Plan, NCERT highlights, or Question Bank.
                </p>
              </div>
              <div className="grid w-full max-w-2xl grid-cols-1 gap-2 sm:grid-cols-3 text-left">
                {STARTER_DECKS.slice(0, 6).map((tpl) => (
                  <button
                    key={tpl.id}
                    type="button"
                    disabled={busy}
                    onClick={async () => {
                      setNewTitle(tpl.label);
                      setNewTemplate(tpl.id);
                      setNewTheme(tpl.defaultTheme);
                      setShowNewModal(true);
                    }}
                    className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3 hover:border-[var(--accent-primary)] transition"
                  >
                    <div className="flex items-center justify-between text-[10px]">
                      <span className="font-semibold text-[var(--accent-primary)]">{tpl.badge}</span>
                    </div>
                    <p className="mt-1 text-xs font-semibold">{tpl.label}</p>
                    <p className="mt-0.5 text-[10px] text-[var(--text-muted)] line-clamp-2">
                      {tpl.description}
                    </p>
                  </button>
                ))}
              </div>
            </SurfaceCard>
          ) : (
            <>
              {/* Clean, Legible Grouped Ribbon Toolbar (custom vertically centered dropdowns) */}
              <SurfaceCard className="flex flex-wrap items-end justify-between gap-3 px-3 py-2.5 text-xs">
                <div className="flex flex-wrap items-end gap-3">
                  {/* Group 1: Insert */}
                  <div className="flex flex-col gap-1">
                    <span className="px-0.5 text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                      Insert
                    </span>
                    <div className="flex flex-wrap items-center gap-1.5">
                      {/* Layout Dropdown */}
                      <div className="relative">
                        <button
                          type="button"
                          onClick={() =>
                            setOpenRibbonMenu((m) => (m === "layout" ? null : "layout"))
                          }
                          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        >
                          <Plus className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                          <span>Layout</span>
                          <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                        </button>
                        {openRibbonMenu === "layout" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {QUICK_LAYOUTS.map((l) => (
                                <button
                                  key={l.id}
                                  type="button"
                                  role="menuitem"
                                  onClick={() => {
                                    setOpenRibbonMenu(null);
                                    handleAddIrSlide("horizontal", l.id, l.label);
                                  }}
                                  className="flex w-full items-center rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                                >
                                  {l.label}
                                </button>
                              ))}
                            </div>
                          </>
                        )}
                      </div>

                      <button
                        type="button"
                        onClick={() => {
                          const offset = ((currentSlideNode?.elements.length ?? 0) % 5) * 20;
                          handleUpsertElement({
                            id: `el_${Date.now().toString(36)}`,
                            kind: "textbox",
                            rect: [120 + offset, 180 + offset, 480, 88],
                            z_index: (currentSlideNode?.elements.length ?? 0) + 1,
                            text: "New text box",
                            font_size: 24,
                            bold: false,
                            italic: false,
                            underline: false,
                            align: "left",
                          });
                        }}
                        className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      >
                        <Type className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                        <span>Text</span>
                      </button>

                      {/* Shape Dropdown */}
                      <div className="relative">
                        <button
                          type="button"
                          onClick={() =>
                            setOpenRibbonMenu((m) => (m === "shape" ? null : "shape"))
                          }
                          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        >
                          <Shapes className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                          <span>Shape</span>
                          <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                        </button>
                        {openRibbonMenu === "shape" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {QUICK_SHAPES.map((s) => (
                                <button
                                  key={s.preset}
                                  type="button"
                                  role="menuitem"
                                  onClick={() => {
                                    setOpenRibbonMenu(null);
                                    const offset =
                                      ((currentSlideNode?.elements.length ?? 0) % 5) * 20;
                                    handleUpsertElement({
                                      id: `el_${Date.now().toString(36)}`,
                                      kind: "shape",
                                      shape_preset: s.preset,
                                      rect: [220 + offset, 170 + offset, 220, 120],
                                      z_index: (currentSlideNode?.elements.length ?? 0) + 1,
                                      text: s.label,
                                      font_size: 20,
                                      bold: false,
                                      italic: false,
                                      underline: false,
                                      align: "center",
                                      fill_color: "#1B4D3E",
                                      text_color: "#FFFFFF",
                                    });
                                  }}
                                  className="flex w-full items-center rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                                >
                                  {s.label}
                                </button>
                              ))}
                            </div>
                          </>
                        )}
                      </div>

                      <button
                        type="button"
                        onClick={() => {
                          const offset = ((currentSlideNode?.elements.length ?? 0) % 4) * 16;
                          handleUpsertElement({
                            id: `el_${Date.now().toString(36)}`,
                            kind: "table",
                            rect: [120 + offset, 160 + offset, 560, 190],
                            z_index: (currentSlideNode?.elements.length ?? 0) + 1,
                            table_cells: [
                              ["Topic", "Key Idea", "Example"],
                              ["Concept 1", "Summary", "Case A"],
                              ["Concept 2", "Summary", "Case B"],
                            ],
                            font_size: 16,
                            bold: false,
                            italic: false,
                            underline: false,
                            align: "left",
                          });
                        }}
                        className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      >
                        <Table2 className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                        <span>Table</span>
                      </button>

                      {/* Chart Dropdown */}
                      <div className="relative">
                        <button
                          type="button"
                          onClick={() =>
                            setOpenRibbonMenu((m) => (m === "chart" ? null : "chart"))
                          }
                          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        >
                          <BarChart3 className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                          <span>Chart</span>
                          <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                        </button>
                        {openRibbonMenu === "chart" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 max-h-64 w-44 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {QUICK_CHARTS.map((c) => (
                                <button
                                  key={c.type}
                                  type="button"
                                  role="menuitem"
                                  onClick={() => {
                                    setOpenRibbonMenu(null);
                                    handleUpsertElement({
                                      id: `el_${Date.now().toString(36)}`,
                                      kind: "chart",
                                      rect: [160, 140, 560, 300],
                                      z_index: (currentSlideNode?.elements.length ?? 0) + 1,
                                      bold: false,
                                      italic: false,
                                      underline: false,
                                      align: "center",
                                      chart_data: {
                                        chart_type: c.type,
                                        title: `${c.label} Chart`,
                                        categories: ["Q1", "Q2", "Q3", "Q4"],
                                        series: [{ name: "Series 1", values: [42, 68, 54, 86] }],
                                      },
                                    });
                                    showNotice(`Inserted ${c.label} chart.`);
                                  }}
                                  className="flex w-full items-center rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                                >
                                  {c.label}
                                </button>
                              ))}
                            </div>
                          </>
                        )}
                      </div>

                      <button
                        type="button"
                        onClick={() => {
                          setEditingJsxGraphEl(null);
                          setShowJsxGraphModal(true);
                        }}
                        className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                        title="Insert Interactive 2D/3D Graph (JSXGraph)"
                      >
                        <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                        <span>JSXGraph</span>
                      </button>

                      <button
                        type="button"
                        onClick={() => picInputRef.current?.click()}
                        className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      >
                        <ImageIcon className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                        <span>Picture</span>
                      </button>
                      <input
                        ref={picInputRef}
                        type="file"
                        accept="image/*,.svg,.heic,.heif"
                        className="hidden"
                        onChange={(e) => {
                          const f = e.target.files?.[0];
                          if (f) handleInsertPicture(f);
                          e.target.value = "";
                        }}
                      />
                    </div>
                  </div>

                  <div className="hidden h-8 w-px self-end bg-[var(--border-subtle)] xl:block" />

                  {/* Group 2: Design & Motion */}
                  <div className="flex flex-col gap-1">
                    <span className="px-0.5 text-[10px] font-semibold uppercase tracking-wider text-[var(--text-muted)]">
                      Design &amp; Motion
                    </span>
                    <div className="flex flex-wrap items-center gap-1.5">
                      {/* Theme Dropdown */}
                      <div className="relative">
                        {(() => {
                          const activeTh =
                            SLIDE_THEMES.find((t) => t.id === (ir?.theme_id || "deckcraft")) ??
                            SLIDE_THEMES[0];
                          return (
                            <button
                              type="button"
                              onClick={() =>
                                setOpenRibbonMenu((m) => (m === "theme" ? null : "theme"))
                              }
                              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                              title="Presentation Theme"
                            >
                              <Palette className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                              <span
                                className="h-2.5 w-2.5 shrink-0 rounded-full border border-black/15"
                                style={{ backgroundColor: activeTh.accent }}
                              />
                              <span>{activeTh.label}</span>
                              <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                            </button>
                          );
                        })()}
                        {openRibbonMenu === "theme" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 w-48 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {SLIDE_THEMES.map((th) => {
                                const selected = th.id === (ir?.theme_id || "deckcraft");
                                return (
                                  <button
                                    key={th.id}
                                    type="button"
                                    role="menuitem"
                                    onClick={() => {
                                      setOpenRibbonMenu(null);
                                      handleUpdateSlideMeta({ theme_id: th.id });
                                      showNotice(`Applied theme "${th.label}".`);
                                    }}
                                    className={`flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)] ${
                                      selected ? "bg-[var(--accent-subtle)] font-semibold" : ""
                                    }`}
                                  >
                                    <span
                                      className="h-3 w-3 shrink-0 rounded-full border border-black/15"
                                      style={{ backgroundColor: th.accent }}
                                    />
                                    <span>{th.label}</span>
                                  </button>
                                );
                              })}
                            </div>
                          </>
                        )}
                      </div>

                      {/* Transition Dropdown */}
                      <div className="relative">
                        {(() => {
                          const curTr =
                            QUICK_TRANSITIONS.find(
                              (tr) => tr.id === (currentSlideNode?.transition || "none")
                            ) ?? QUICK_TRANSITIONS[0];
                          return (
                            <button
                              type="button"
                              onClick={() =>
                                setOpenRibbonMenu((m) =>
                                  m === "transition" ? null : "transition"
                                )
                              }
                              className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                              title="Slide Transition"
                            >
                              <Layers className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                              <span>{curTr.id === "none" ? "Transition" : curTr.label}</span>
                              <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                            </button>
                          );
                        })()}
                        {openRibbonMenu === "transition" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 max-h-64 w-44 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {QUICK_TRANSITIONS.map((tr) => {
                                const selected =
                                  tr.id === (currentSlideNode?.transition || "none");
                                return (
                                  <button
                                    key={tr.id}
                                    type="button"
                                    role="menuitem"
                                    onClick={() => {
                                      setOpenRibbonMenu(null);
                                      handleUpdateSlideMeta({ transition: tr.id });
                                      showNotice(
                                        `Set "${tr.label}" transition on slide ${activeH + 1}.${activeV + 1}.`
                                      );
                                    }}
                                    className={`flex w-full items-center rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)] ${
                                      selected ? "bg-[var(--accent-subtle)] font-semibold" : ""
                                    }`}
                                  >
                                    {tr.label}
                                  </button>
                                );
                              })}
                            </div>
                          </>
                        )}
                      </div>

                      {/* Animate Dropdown */}
                      <div className="relative">
                        <button
                          type="button"
                          onClick={() =>
                            setOpenRibbonMenu((m) => (m === "animate" ? null : "animate"))
                          }
                          className="inline-flex h-8 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          title="Animate selected element"
                        >
                          <Wand2 className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                          <span>Animate</span>
                          <ChevronDown className="h-3 w-3 text-[var(--text-muted)]" />
                        </button>
                        {openRibbonMenu === "animate" && (
                          <>
                            <div
                              className="fixed inset-0 z-20"
                              onClick={() => setOpenRibbonMenu(null)}
                            />
                            <div
                              role="menu"
                              className="absolute start-0 z-30 mt-1.5 w-44 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                            >
                              {QUICK_ANIMATIONS.map((an) => (
                                <button
                                  key={an.label}
                                  type="button"
                                  role="menuitem"
                                  onClick={() => {
                                    setOpenRibbonMenu(null);
                                    const targetEl = currentSlideNode?.elements.find(
                                      (el) => el.id === selectedElementId
                                    );
                                    if (!targetEl) {
                                      showNotice(
                                        "Select an element on the slide first to animate it."
                                      );
                                      return;
                                    }
                                    const nextStep = getMaxFragmentStep(currentSlideNode) + 1;
                                    const effectMap: Record<string, string> = {
                                      fade: "fade-in",
                                      fly: "fade-up",
                                      zoom: "grow",
                                      wipe: "fade-up",
                                      appear: "fade-in",
                                      pulse: "highlight",
                                      spin: "grow",
                                      fadeOut: "strike",
                                    };
                                    handleUpsertElement({
                                      ...targetEl,
                                      fragment_order: nextStep,
                                      fragment_effect: effectMap[an.effect] || "fade-up",
                                    });
                                    showNotice(
                                      `Animated "${targetEl.kind}" with ${an.label} (Step ${nextStep}).`
                                    );
                                  }}
                                  className="flex w-full items-center rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs hover:bg-[var(--bg-hover)]"
                                >
                                  {an.label}
                                </button>
                              ))}
                            </div>
                          </>
                        )}
                      </div>
                    </div>
                  </div>
                </div>

                {/* Right: Library Reuse */}
                <button
                  type="button"
                  onClick={() => setShowReuse(true)}
                  className="inline-flex h-8 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <CopyPlus className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  <span>Reuse Slides</span>
                </button>
              </SurfaceCard>

              {/* Unified Native Rust Slide IR Host */}
              <div className="flex-1 min-h-0">
                <DeckEngineHost
                  deckId={activeDeck.id}
                  ir={ir}
                  activeH={activeH}
                  activeV={activeV}
                  busy={busy}
                  canUndo={canUndo}
                  canRedo={canRedo}
                  isFullscreenEdit={fullscreenEdit}
                  onToggleFullscreenEdit={() => setFullscreenEdit((f) => !f)}
                  showDecksRail={showDecksRail}
                  onToggleDecksRail={() => setShowDecksRail((s) => !s)}
                  autoAnimatePairs={autoAnimatePairs}
                  onSelectHV={selectHV}
                  onAddSlide={handleAddIrSlide}
                  onDeleteSlide={handleDeleteIrSlide}
                  onDuplicateSlide={handleDuplicateIrSlide}
                  onReorderSlides={handleReorderIrSlides}
                  onUpsertElement={handleUpsertElement}
                  onDeleteElement={handleDeleteElement}
                  onEditJsxGraph={(el) => {
                    setEditingJsxGraphEl(el);
                    setShowJsxGraphModal(true);
                  }}
                  onSelectionChange={setSelectedElementId}
                  onUpdateSlideMeta={handleUpdateSlideMeta}
                  onCompileMarkdown={handleCompileMarkdown}
                  onUndo={handleUndoIr}
                  onRedo={handleRedoIr}
                />
              </div>
            </>
          )}
        </div>
      </div>

      {/* Fullscreen Unified Reveal-Style Slide Show Projection */}
      {showMode !== "off" && activeDeck && (
        <div
          className="fixed inset-0 z-50 flex flex-col items-center justify-center bg-black px-2 pb-[max(4.75rem,calc(var(--safe-bottom)+4.75rem))] pt-[max(0.75rem,var(--safe-top))] sm:px-4 sm:pt-11"
          onTouchStart={(e) => {
            const t = e.touches[0];
            if (t) swipeStartRef.current = { x: t.clientX, y: t.clientY };
          }}
          onTouchEnd={(e) => {
            if (!swipeStartRef.current || showOverview) return;
            const t = e.changedTouches[0];
            if (!t) return;
            const dx = t.clientX - swipeStartRef.current.x;
            const dy = t.clientY - swipeStartRef.current.y;
            swipeStartRef.current = null;
            if (Math.abs(dx) > 48 && Math.abs(dx) > Math.abs(dy) * 1.2) {
              if (dx < 0) {
                const maxF = getMaxFragmentStep(currentSlideNode);
                if (activeFragment < maxF) setActiveFragment((f) => f + 1);
                else {
                  const next = flatSlides[Math.min(flatSlides.length - 1, activeFlatIndex + 1)];
                  if (next) selectHV(next.h, next.v);
                }
              } else if (activeFragment > 0) {
                setActiveFragment((f) => f - 1);
              } else {
                const prev = flatSlides[Math.max(0, activeFlatIndex - 1)];
                if (prev) {
                  selectHV(prev.h, prev.v);
                  setActiveFragment(getMaxFragmentStep(prev.slide));
                }
              }
            }
          }}
          onClick={(e) => {
            if (showOverview) return;
            const isLeftEdge = e.clientX < window.innerWidth * 0.28;
            if (isLeftEdge) {
              if (activeFragment > 0) {
                setActiveFragment((f) => f - 1);
              } else {
                const prev = flatSlides[Math.max(0, activeFlatIndex - 1)];
                if (prev) {
                  selectHV(prev.h, prev.v);
                  setActiveFragment(getMaxFragmentStep(prev.slide));
                }
              }
              return;
            }
            const maxF = getMaxFragmentStep(currentSlideNode);
            if (activeFragment < maxF) {
              setActiveFragment((f) => f + 1);
            } else {
              const next = flatSlides[Math.min(flatSlides.length - 1, activeFlatIndex + 1)];
              if (next) selectHV(next.h, next.v);
            }
          }}
        >
          {showOverview ? (
            <div
              className="grid h-full w-full max-w-6xl grid-cols-2 gap-4 overflow-y-auto p-6 md:grid-cols-4"
              onClick={(e) => e.stopPropagation()}
            >
              {flatSlides.map((entry) => (
                <button
                  key={entry.slide.id}
                  type="button"
                  onClick={() => {
                    selectHV(entry.h, entry.v);
                    setShowOverview(false);
                  }}
                  className={`rounded-lg border p-2 text-left transition ${
                    entry.h === activeH && entry.v === activeV
                      ? "border-sky-400 bg-slate-800"
                      : "border-slate-700 bg-slate-900 hover:border-slate-500"
                  }`}
                >
                  <SlideStageRenderer
                    deckId={activeDeck.id}
                    slide={entry.slide}
                    themeId={ir?.theme_id}
                    mode="thumbnail"
                  />
                  <p className="mt-1 truncate text-[11px] text-slate-300">
                    {entry.h + 1}.{entry.v + 1} {entry.slide.title}
                  </p>
                </button>
              ))}
            </div>
          ) : (
            <div className="w-full max-w-6xl">
              <SlideStageRenderer
                deckId={activeDeck.id}
                slide={currentSlideNode}
                themeId={ir?.theme_id}
                mode={showMode === "kiosk" ? "kiosk" : "present"}
                activeFragment={activeFragment}
                blackout={showBlackout}
                autoAnimatePairs={autoAnimatePairs}
              />
            </div>
          )}

          {showJumpModal && (
            <div
              className="fixed inset-0 z-60 flex items-center justify-center bg-black/60 p-4"
              onClick={(e) => {
                e.stopPropagation();
                setShowJumpModal(false);
              }}
            >
              <form
                onClick={(e) => e.stopPropagation()}
                onSubmit={(e) => {
                  e.preventDefault();
                  const val = jumpInput.trim();
                  if (val.includes("/")) {
                    const [hStr, vStr] = val.split("/");
                    const h = Math.max(0, (parseInt(hStr, 10) || 1) - 1);
                    const v = Math.max(0, (parseInt(vStr, 10) || 1) - 1);
                    if (ir?.columns[h]?.slides[v]) selectHV(h, v);
                  } else {
                    const n = parseInt(val, 10);
                    if (!Number.isNaN(n) && flatSlides[n - 1]) {
                      selectHV(flatSlides[n - 1].h, flatSlides[n - 1].v);
                    }
                  }
                  setJumpInput("");
                  setShowJumpModal(false);
                }}
                className="flex gap-2 rounded-lg border border-slate-700 bg-slate-900 p-4 shadow-2xl"
              >
                <input
                  autoFocus
                  value={jumpInput}
                  onChange={(e) => setJumpInput(e.target.value)}
                  placeholder="Slide # or h/v (e.g. 2/1)"
                  className="rounded border border-slate-600 bg-slate-800 px-3 py-1.5 text-xs text-white focus:outline-none"
                />
                <button
                  type="submit"
                  className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-white"
                >
                  Jump
                </button>
              </form>
            </div>
          )}

          <div
            className="fixed bottom-[max(0.75rem,var(--safe-bottom))] left-1/2 flex max-w-[calc(100vw-1rem)] -translate-x-1/2 items-center gap-1 overflow-x-auto no-scrollbar whitespace-nowrap rounded-full bg-slate-900/90 px-2.5 py-1.5 text-xs text-white shadow-xl backdrop-blur sm:gap-2 sm:px-4"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={() => {
                if (activeFragment > 0) setActiveFragment((f) => f - 1);
                else {
                  const prev = flatSlides[Math.max(0, activeFlatIndex - 1)];
                  if (prev) {
                    selectHV(prev.h, prev.v);
                    setActiveFragment(getMaxFragmentStep(prev.slide));
                  }
                }
              }}
              aria-label="Previous slide"
              className="rounded-full p-1 hover:bg-slate-700"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <span className="font-mono text-[11px] sm:text-xs">
              {activeH + 1}.{activeV + 1}/{flatSlides.length}
              {getMaxFragmentStep(currentSlideNode) > 0
                ? ` • ${activeFragment}/${getMaxFragmentStep(currentSlideNode)}`
                : ""}
            </span>
            <button
              type="button"
              onClick={() => {
                const maxF = getMaxFragmentStep(currentSlideNode);
                if (activeFragment < maxF) setActiveFragment((f) => f + 1);
                else {
                  const next = flatSlides[Math.min(flatSlides.length - 1, activeFlatIndex + 1)];
                  if (next) selectHV(next.h, next.v);
                }
              }}
              aria-label="Next slide"
              className="rounded-full p-1 hover:bg-slate-700"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
            {showMode === "kiosk" && <span className="hidden text-sky-300 sm:inline">Kiosk Auto</span>}
            <button
              type="button"
              onClick={() => setShowOverview((o) => !o)}
              className="rounded px-2 py-1 hover:bg-slate-700"
            >
              {isPhone ? "Grid" : "Overview (O)"}
            </button>
            <button
              type="button"
              onClick={() => setShowJumpModal(true)}
              className="hidden rounded px-2 py-1 hover:bg-slate-700 sm:inline-flex"
            >
              Jump (G)
            </button>
            <button
              type="button"
              onClick={() => setShowBlackout((b) => (b === "black" ? "none" : "black"))}
              className="rounded px-2 py-1 hover:bg-slate-700"
            >
              {isPhone ? "Black" : "Black (B)"}
            </button>
            <button
              type="button"
              onClick={() => setShowMode("off")}
              className="rounded bg-rose-600 px-2.5 py-1 hover:bg-rose-500"
            >
              {isPhone ? "Exit" : "Exit (Esc)"}
            </button>
          </div>
        </div>
      )}

      {/* New Deck Modal */}
      {showNewModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
          <div className="w-full max-w-2xl rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-4">
            <div className="flex items-center justify-between">
              <h2 className="text-base font-semibold">Create New Presentation</h2>
              <button type="button" onClick={() => setShowNewModal(false)} className="rounded p-1 hover:bg-[var(--bg-hover)]">
                <X className="h-4 w-4" />
              </button>
            </div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 text-xs">
              <label className="sm:col-span-2 space-y-1">
                <span className="font-medium">Title</span>
                <input
                  value={newTitle}
                  onChange={(e) => setNewTitle(e.target.value)}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                />
              </label>
              <label className="space-y-1">
                <span className="font-medium">Subject</span>
                <input
                  value={newSubject}
                  onChange={(e) => setNewSubject(e.target.value.toUpperCase())}
                  className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
                />
              </label>
            </div>
            <div className="space-y-1.5 text-xs">
              <span className="font-medium">Starter Template (6 built-in + 3 Indian Classroom)</span>
              <div className="grid max-h-56 grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-3">
                {STARTER_DECKS.map((tpl) => (
                  <button
                    key={tpl.id}
                    type="button"
                    onClick={() => {
                      setNewTemplate(tpl.id);
                      setNewTheme(tpl.defaultTheme);
                    }}
                    className={`rounded border p-2.5 text-left transition ${
                      newTemplate === tpl.id
                        ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                        : "border-[var(--border-subtle)] bg-[var(--bg-canvas)] hover:border-[var(--border-strong)]"
                    }`}
                  >
                    <span className="text-[9px] font-bold uppercase text-[var(--accent-primary)]">
                      {tpl.badge}
                    </span>
                    <p className="mt-0.5 font-semibold">{tpl.label}</p>
                    <p className="mt-0.5 text-[10px] text-[var(--text-muted)]">{tpl.description}</p>
                  </button>
                ))}
              </div>
            </div>
            <div className="space-y-1.5 text-xs">
              <span className="font-medium">Theme (8 themes × 4 color variants)</span>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                {SLIDE_THEMES.map((th) => (
                  <button
                    key={th.id}
                    type="button"
                    onClick={() => setNewTheme(th.id)}
                    className={`flex items-center gap-2 rounded border px-2 py-1.5 text-[11px] ${
                      newTheme === th.id
                        ? "border-[var(--accent-primary)] bg-[var(--accent-subtle)]"
                        : "border-[var(--border-subtle)]"
                    }`}
                  >
                    <span
                      className="h-3.5 w-3.5 rounded-full border border-black/15"
                      style={{ backgroundColor: th.accent }}
                    />
                    {th.label}
                  </button>
                ))}
              </div>
            </div>
            {newError && (
              <div className="rounded border border-rose-300 bg-rose-50 px-3 py-2 text-xs text-rose-800 dark:border-rose-900 dark:bg-rose-950/40 dark:text-rose-200">
                {newError}
              </div>
            )}
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => {
                  setNewError(null);
                  setShowNewModal(false);
                }}
                className="rounded border border-[var(--border-default)] px-3 py-1.5 text-xs"
              >
                Cancel
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={handleCreateDeck}
                className="inline-flex items-center gap-1.5 rounded bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-[var(--text-on-accent)] disabled:opacity-60"
              >
                {busy && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                Create Presentation
              </button>
            </div>
          </div>
        </div>
      )}

      {showGenerator && (
        <ClassroomGeneratorModal
          classId={activeClassId || ""}
          subjectCode={subjectFilter === "all" ? "SCI" : subjectFilter}
          onClose={() => setShowGenerator(false)}
          onGenerated={async (deck) => {
            await refreshDecks();
            setActiveDeckId(deck.id);
            showNotice(`Generated "${deck.payload.title}" (${deck.payload.slide_count} slides).`);
          }}
        />
      )}

      {showExport && activeDeck && (
        <SlideExportModal
          deck={activeDeck}
          onClose={() => setShowExport(false)}
          onSuccess={showNotice}
        />
      )}

      {showReuse && activeDeck && (
        <ReuseSlidesModal
          activeDeckId={activeDeck.id}
          allDecks={decks}
          onClose={() => setShowReuse(false)}
          onReuseCompleted={async (msg, env) => {
            if (env) applyIrEnvelope(env);
            else await loadActiveDeckContent(activeDeck.id);
            await refreshDecks();
            showNotice(msg);
          }}
        />
      )}

      {showCmdPalette && activeDeck && (
        <CommandPaletteDrawer
          deckId={activeDeck.id}
          onClose={() => setShowCmdPalette(false)}
          onExecuted={async (cmdId, _out, env) => {
            if (env) applyIrEnvelope(env);
            else await loadActiveDeckContent(activeDeck.id);
            await refreshDecks();
            showNotice(`Executed command "${cmdId}".`);
          }}
        />
      )}

      {showMcpInfo && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4">
          <div className="w-full max-w-lg rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-5 shadow-2xl space-y-3">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold flex items-center gap-1.5">
                <BarChart3 className="h-4 w-4 text-[var(--accent-primary)]" />
                Sandboxed MCP Server Configuration
              </h2>
              <button type="button" onClick={() => setShowMcpInfo(false)} className="rounded p-1 hover:bg-[var(--bg-hover)]">
                <X className="h-4 w-4" />
              </button>
            </div>
            <p className="text-xs text-[var(--text-secondary)]">
              Strictly pinned to your local encrypted slides vault (`--automation-read-root` & `--automation-write-root`).
            </p>
            <pre className="max-h-64 overflow-auto rounded border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 font-mono text-[11px]">
              {mcpConfigJson}
            </pre>
            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => setShowMcpInfo(false)}
                className="rounded bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-[var(--text-on-accent)]"
              >
                Close
              </button>
            </div>
          </div>
        </div>
      )}

      <JsxGraphStudioModal
        open={showJsxGraphModal}
        onClose={() => {
          setShowJsxGraphModal(false);
          setEditingJsxGraphEl(null);
        }}
        initialSpec={editingJsxGraphEl?.jsxgraph_spec ?? null}
        onSave={(result) => {
          if (editingJsxGraphEl) {
            handleUpsertElement({
              ...editingJsxGraphEl,
              jsxgraph_spec: result.spec,
              jsxgraph_fallback_svg: result.questionSvg,
            });
            showNotice(`Updated interactive JSXGraph: ${result.spec.title}`);
            setEditingJsxGraphEl(null);
            return;
          }
          handleUpsertElement({
            id: `el_jxg_${Date.now().toString(36)}`,
            kind: "jsxgraph",
            rect: [140, 120, 680, 380],
            z_index: (currentSlideNode?.elements.length ?? 0) + 1,
            bold: false,
            italic: false,
            underline: false,
            align: "center",
            jsxgraph_spec: result.spec,
            jsxgraph_fallback_svg: result.questionSvg,
          });
          showNotice(`Inserted interactive JSXGraph: ${result.spec.title}`);
        }}
      />

      <ConfirmDeleteModal
        open={Boolean(deleteTarget)}
        title="Delete Presentation"
        description={`Permanently delete "${deleteTarget?.payload.title ?? ""}" and its local .deckcraft archive?`}
        onCancel={() => setDeleteTarget(null)}
        onConfirm={async () => {
          if (!deleteTarget) return;
          const id = deleteTarget.id;
          setDeleteTarget(null);
          await tauriApi.deleteSlideDeck(id);
          await refreshDecks();
          if (activeDeckId === id) setActiveDeckId(null);
          showNotice("Presentation deleted.");
        }}
      />
    </div>
  );
};
