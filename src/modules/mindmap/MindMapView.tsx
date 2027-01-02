import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Excalidraw,
  MainMenu,
  WelcomeScreen,
  Sidebar,
  convertToExcalidrawElements,
  restoreElements,
  restoreLibraryItems,
  exportToBlob,
  exportToSvg,
  getSceneVersion,
} from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import { parseMermaidToExcalidraw } from "@excalidraw/mermaid-to-excalidraw";
import {
  Plus,
  Trash2,
  Save,
  Workflow,
  Presentation,
  BookOpen,
  Compass,
  Microscope,
  Printer,
  ChevronDown,
  Check,
} from "lucide-react";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { BioiconsSidebarPanel } from "@/components/common/BioiconsSidebarPanel";
import { ConfirmDeleteModal } from "@/components/common/ConfirmDeleteModal";
import { isTauriRuntime, tauriApi } from "@/lib/tauriApi";
import type { JsonDocument, MindMapPayload, StudyPlanPayload } from "@/lib/types";
import { useAppStore } from "@/store/appStore";
import {
  hydrateBioiconFilesForElements,
  insertBioiconIntoCanvas,
  svgTextToDataUrl,
} from "./bioiconsExcalidraw";
import { JsxGraphStudioModal } from "@/components/jsxgraph/JsxGraphStudioModal";
import {
  loadOrSeedCurriculumLibrary,
  MINDMAP_LIBRARY_SETTING_KEY,
  type McraftLibraryItem,
} from "./indianCurriculumLibrary";
import { CurriculumLinkSidebar } from "./CurriculumLinkSidebar";
import { MermaidImportModal } from "./MermaidImportModal";
import { FramePresenterBar } from "./FramePresenterBar";
import "./mindmapTheme.css";

type ExcalidrawProps = React.ComponentProps<typeof Excalidraw>;
type ExcalidrawAPI = Parameters<NonNullable<ExcalidrawProps["excalidrawAPI"]>>[0];
type BinaryFilesMap = Record<
  string,
  { id: string; mimeType: string; dataURL: string; created: number }
>;

interface CanvasElementLike {
  id: string;
  type: string;
  x: number;
  y: number;
  isDeleted?: boolean;
  name?: string;
}

const LOCALE_MAP: Record<string, string> = {
  en: "en",
  hi: "hi-IN",
  ta: "ta-IN",
  te: "te-IN",
  kn: "en",
  ml: "en",
  mr: "mr-IN",
  bn: "bn-IN",
  gu: "en",
  pa: "pa-IN",
  ur: "ar-SA",
  ks: "ar-SA",
  sd: "ar-SA",
};

function mapToCanvasLocale(lang: string): string {
  return LOCALE_MAP[lang] ?? "en";
}

function normalizeLinearSkeletons<T>(skeletons: T[]): T[] {
  return skeletons.map((raw) => {
    if (!raw || typeof raw !== "object") return raw;
    const item = raw as Record<string, unknown>;
    if (item.type !== "arrow" && item.type !== "line") return raw;
    const next: Record<string, unknown> = { ...item };
    if (typeof next.width === "number") next.width = Math.abs(next.width);
    if (typeof next.height === "number") next.height = Math.abs(next.height);
    if (
      next.label &&
      typeof next.label === "object" &&
      String((next.label as Record<string, unknown>).text ?? "").trim() === ""
    ) {
      delete next.label;
    }
    return next as T;
  });
}

function repairSceneElements(elements: unknown[]): unknown[] {
  try {
    return restoreElements(
      elements as Parameters<typeof restoreElements>[0],
      null,
      { repairBindings: true }
    ) as unknown[];
  } catch {
    return elements;
  }
}

function buildStarterConceptTree(): unknown[] {
  try {
    return convertToExcalidrawElements([
      {
        type: "rectangle",
        id: "starter_root",
        x: 240,
        y: 60,
        width: 280,
        height: 70,
        backgroundColor: "#e0e7ff",
        strokeColor: "#1B5E4B",
        fillStyle: "solid",
        label: { text: "Quadratic Equations (NCERT Ch 4)", fontSize: 17 },
      },
      {
        type: "rectangle",
        id: "starter_std",
        x: 60,
        y: 200,
        width: 240,
        height: 60,
        backgroundColor: "#fef3c7",
        strokeColor: "#b45309",
        fillStyle: "solid",
        label: { text: "Standard Form: ax² + bx + c = 0", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "starter_disc",
        x: 420,
        y: 200,
        width: 240,
        height: 60,
        backgroundColor: "#dcfce7",
        strokeColor: "#15803d",
        fillStyle: "solid",
        label: { text: "Discriminant: D = b² - 4ac", fontSize: 14 },
      },
      { type: "arrow", x: 0, y: 0, start: { id: "starter_root" }, end: { id: "starter_std" } },
      { type: "arrow", x: 0, y: 0, start: { id: "starter_root" }, end: { id: "starter_disc" } },
    ] as Parameters<typeof convertToExcalidrawElements>[0]);
  } catch {
    return [];
  }
}

export const MindMapView: React.FC = () => {
  const theme = useAppStore((s) => s.theme);
  const language = useAppStore((s) => s.language);
  const activeClassId = useAppStore((s) => s.activeClassId);

  const [maps, setMaps] = useState<JsonDocument<MindMapPayload>[]>([]);
  const [activeId, setActiveId] = useState<string>("");
  const [mapTitle, setMapTitle] = useState("Mind Map");
  const [canvasApi, setCanvasApi] = useState<ExcalidrawAPI | null>(null);
  const [hydratedDocId, setHydratedDocId] = useState<string | null>(null);
  const [hydratedFiles, setHydratedFiles] = useState<BinaryFilesMap>({});
  const [hydratedElements, setHydratedElements] = useState<unknown[]>([]);
  const [libraryItems, setLibraryItems] = useState<McraftLibraryItem[]>([]);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = useState(false);
  const [toolsMenuOpen, setToolsMenuOpen] = useState(false);
  const [mapMenuOpen, setMapMenuOpen] = useState(false);
  const toolsMenuRef = useRef<HTMLDivElement | null>(null);
  const mapMenuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!toolsMenuOpen && !mapMenuOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      if (toolsMenuRef.current && !toolsMenuRef.current.contains(e.target as Node)) {
        setToolsMenuOpen(false);
      }
      if (mapMenuRef.current && !mapMenuRef.current.contains(e.target as Node)) {
        setMapMenuOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setToolsMenuOpen(false);
        setMapMenuOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [toolsMenuOpen, mapMenuOpen]);
  const [mermaidModalOpen, setMermaidModalOpen] = useState(false);
  const [jsxGraphModalOpen, setJsxGraphModalOpen] = useState(false);
  const [editingJxgTarget, setEditingJxgTarget] = useState<{
    elementId: string;
    spec: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec;
  } | null>(null);

  const openJsxGraphStudio = () => {
    if (canvasApi) {
      const appState = canvasApi.getAppState() as {
        selectedElementIds?: Record<string, boolean>;
      };
      const selIds = appState.selectedElementIds ?? {};
      const els = canvasApi.getSceneElements() as unknown as Record<string, unknown>[];
      const hit = els.find((el) => {
        if (!selIds[String(el.id)]) return false;
        const cd = el.customData as { jsxgraphSpec?: unknown } | undefined;
        return Boolean(cd?.jsxgraphSpec);
      });
      const hitSpec = (hit?.customData as { jsxgraphSpec?: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec } | undefined)
        ?.jsxgraphSpec;
      if (hit && hitSpec) {
        setEditingJxgTarget({ elementId: String(hit.id), spec: hitSpec });
        setJsxGraphModalOpen(true);
        return;
      }
    }
    setEditingJxgTarget(null);
    setJsxGraphModalOpen(true);
  };

  // Frame-by-frame classroom presentation mode
  const [presentMode, setPresentMode] = useState(false);
  const [frames, setFrames] = useState<CanvasElementLike[]>([]);
  const [frameIndex, setFrameIndex] = useState(0);

  const saveTimerRef = useRef<number | null>(null);
  const lastSceneHashRef = useRef<string>("");
  const pendingSceneRef = useRef<{
    elements: unknown[];
    appState: Record<string, unknown>;
    files: BinaryFilesMap;
  } | null>(null);
  const persistCurrentMapRef = useRef<(() => Promise<void>) | null>(null);
  const hasUnsavedRef = useRef(false);

  const activeDoc = useMemo(
    () => maps.find((m) => m.id === activeId),
    [maps, activeId]
  );

  const hydrate = useCallback(async () => {
    const [list, lib] = await Promise.all([
      tauriApi.listMindMaps(),
      loadOrSeedCurriculumLibrary(),
    ]);
    setLibraryItems(
      restoreLibraryItems(
        lib as Parameters<typeof restoreLibraryItems>[0],
        "published"
      ) as unknown as McraftLibraryItem[]
    );

    if (list.length === 0) {
      const starterElements = buildStarterConceptTree();
      const created = await tauriApi.upsertMindMap({
        title: "Class 10 Maths — Quadratic Equations",
        class_id: activeClassId || "",
        subject_code: "MATH",
        engine_mode: "whiteboard",
        scene_elements: starterElements,
        app_state: {},
        files_manifest: {},
        nodes: [],
        edges: [],
        viewport: { x: 0, y: 0, zoom: 1 },
      });
      setMaps([created]);
      setActiveId(created.id);
    } else {
      setMaps(list);
      setActiveId((prev) => (list.some((m) => m.id === prev) ? prev : list[0].id));
    }
  }, [activeClassId]);

  useEffect(() => {
    hydrate();
  }, [hydrate]);

  useEffect(() => {
    if (!activeDoc) return;
    let cancelled = false;
    setHydratedDocId(null);
    pendingSceneRef.current = null;
    hasUnsavedRef.current = false;
    setMapTitle(activeDoc.payload.title);
    setPresentMode(false);

    const runHydration = async () => {
      const hydrated = await tauriApi.hydrateMindmapScene(activeDoc.id);
      if (cancelled) return;

      let elements = Array.isArray(hydrated.doc.payload.scene_elements)
        ? hydrated.doc.payload.scene_elements
        : [];
      let autoMigrated = false;

      if (elements.length === 0 && hydrated.doc.payload.mermaid_source) {
        try {
          const parsed = await parseMermaidToExcalidraw(hydrated.doc.payload.mermaid_source);
          elements = convertToExcalidrawElements(
            normalizeLinearSkeletons(parsed.elements as unknown[]) as Parameters<
              typeof convertToExcalidrawElements
            >[0]
          );
          if (elements.length > 0) autoMigrated = true;
        } catch {
          // Non-fatal
        }
      }

      elements = repairSceneElements(elements);

      if (autoMigrated) {
        try {
          const upgraded = await tauriApi.saveMindmapBundle(
            {
              ...hydrated.doc.payload,
              engine_mode: "whiteboard",
              scene_elements: elements,
            },
            {},
            hydrated.doc.id
          );
          if (!cancelled) {
            setMaps((prev) => prev.map((m) => (m.id === upgraded.id ? upgraded : m)));
          }
        } catch {
          // Will persist on next edit
        }
      } else {
        setMaps((prev) => prev.map((m) => (m.id === hydrated.doc.id ? hydrated.doc : m)));
      }

      if (cancelled) return;
      const loadedFiles = hydrated.files_data_urls;
      const appSt = (hydrated.doc.payload.app_state ?? {}) as Record<string, unknown>;
      const initialVersion = getSceneVersion(
        elements as Parameters<typeof getSceneVersion>[0]
      );
      lastSceneHashRef.current = `${initialVersion}|${String(
        appSt.viewBackgroundColor ?? ""
      )}|${String(appSt.gridSize ?? "")}|${Object.keys(loadedFiles).length}`;

      setHydratedElements(elements);
      setHydratedFiles(loadedFiles);
      setHydratedDocId(hydrated.doc.id);
    };

    runHydration();
    return () => {
      cancelled = true;
      if (saveTimerRef.current) {
        window.clearTimeout(saveTimerRef.current);
        saveTimerRef.current = null;
      }
      if (hasUnsavedRef.current && persistCurrentMapRef.current) {
        persistCurrentMapRef.current();
      }
    };
  }, [activeDoc?.id]);

  const persistCurrentMap = useCallback(
    async (overridePatch?: Partial<MindMapPayload>) => {
      if (!activeDoc) return;
      setSaveStatus("saving");
      try {
        const currentEls =
          pendingSceneRef.current?.elements ??
          (canvasApi ? (canvasApi.getSceneElements() as unknown[]) : hydratedElements);
        const currentAppState =
          pendingSceneRef.current?.appState ??
          (canvasApi
            ? (canvasApi.getAppState() as unknown as Record<string, unknown>)
            : activeDoc.payload.app_state ?? {});
        const currentFiles =
          pendingSceneRef.current?.files ??
          (canvasApi ? ((canvasApi.getFiles() as unknown as BinaryFilesMap) ?? {}) : hydratedFiles);

        const existingManifest = activeDoc.payload.files_manifest ?? {};
        const newFiles: Record<string, { mimeType: string; dataURL: string }> = {};

        for (const [fileId, fileObj] of Object.entries(currentFiles)) {
          if (!existingManifest[fileId] && fileObj?.dataURL) {
            newFiles[fileId] = {
              mimeType: fileObj.mimeType || "image/png",
              dataURL: fileObj.dataURL,
            };
          }
        }

        const compactAppState = {
          viewBackgroundColor: currentAppState.viewBackgroundColor,
          gridSize: currentAppState.gridSize,
          zoom: currentAppState.zoom,
          scrollX: currentAppState.scrollX,
          scrollY: currentAppState.scrollY,
        };

        const payload: MindMapPayload = {
          ...activeDoc.payload,
          title: mapTitle.trim() || "Untitled Mind Map",
          engine_mode: "whiteboard",
          scene_elements: currentEls,
          app_state: compactAppState,
          files_manifest: existingManifest,
          ...overridePatch,
        };

        const saved = await tauriApi.saveMindmapBundle(payload, newFiles, activeDoc.id);
        hasUnsavedRef.current = false;
        pendingSceneRef.current = null;
        setMaps((prev) => prev.map((m) => (m.id === saved.id ? saved : m)));
        setSaveStatus("saved");
        setLastSavedAt(new Date());
      } catch {
        setSaveStatus("error");
      }
    },
    [activeDoc, canvasApi, hydratedElements, hydratedFiles, mapTitle]
  );

  useEffect(() => {
    persistCurrentMapRef.current = () => persistCurrentMap();
  }, [persistCurrentMap]);

  useEffect(() => {
    if (!canvasApi || !hydratedDocId || hydratedElements.length === 0) return;
    void hydrateBioiconFilesForElements(
      canvasApi as unknown as Parameters<typeof hydrateBioiconFilesForElements>[0],
      hydratedElements as Record<string, unknown>[]
    );
  }, [canvasApi, hydratedDocId, hydratedElements]);

  const scheduleDebouncedSave = useCallback(
    (elements: readonly unknown[], appState: Record<string, unknown>, files: BinaryFilesMap) => {
      const version = getSceneVersion(elements as Parameters<typeof getSceneVersion>[0]);
      const hash = `${version}|${String(appState.viewBackgroundColor ?? "")}|${String(
        appState.gridSize ?? ""
      )}|${Object.keys(files ?? {}).length}`;

      if (hash === lastSceneHashRef.current) return;
      lastSceneHashRef.current = hash;

      pendingSceneRef.current = {
        elements: elements as unknown[],
        appState,
        files,
      };
      hasUnsavedRef.current = true;
      setSaveStatus("unsaved");
      if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
      saveTimerRef.current = window.setTimeout(() => {
        persistCurrentMap();
      }, 600);
    },
    [persistCurrentMap]
  );

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
        persistCurrentMap();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [persistCurrentMap]);

  useEffect(() => {
    if (!presentMode || !canvasApi || frames.length === 0) return;
    const goToFrame = (idx: number) => {
      const clamped = Math.max(0, Math.min(frames.length - 1, idx));
      setFrameIndex(clamped);
      const target = frames[clamped];
      canvasApi.scrollToContent(target as Parameters<ExcalidrawAPI["scrollToContent"]>[0], {
        fitToViewport: true,
        animate: true,
      });
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "ArrowRight" || e.key === "PageDown") {
        e.preventDefault();
        goToFrame(frameIndex + 1);
      } else if (e.key === "ArrowLeft" || e.key === "PageUp") {
        e.preventDefault();
        goToFrame(frameIndex - 1);
      } else if (e.key.toLowerCase() === "k") {
        canvasApi.setActiveTool({ type: "laser" });
      } else if (e.key === "Escape") {
        setPresentMode(false);
        canvasApi.updateScene({
          appState: { viewModeEnabled: false, zenModeEnabled: false },
        });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [presentMode, canvasApi, frames, frameIndex]);

  const handleStartPresentation = () => {
    if (!canvasApi) return;
    const allEls = (canvasApi.getSceneElements() as unknown as CanvasElementLike[]).filter(
      (el) => el.type === "frame" && !el.isDeleted
    );
    const sorted = [...allEls].sort((a, b) =>
      Math.abs(a.y - b.y) > 80 ? a.y - b.y : a.x - b.x
    );
    if (sorted.length === 0) {
      canvasApi.updateScene({
        appState: { viewModeEnabled: true, zenModeEnabled: true },
      });
      canvasApi.scrollToContent(undefined, { fitToViewport: true, animate: true });
      setFrames([]);
      setPresentMode(true);
      return;
    }
    setFrames(sorted);
    setFrameIndex(0);
    setPresentMode(true);
    canvasApi.updateScene({
      appState: { viewModeEnabled: true, zenModeEnabled: true },
    });
    canvasApi.scrollToContent(sorted[0] as Parameters<ExcalidrawAPI["scrollToContent"]>[0], {
      fitToViewport: true,
      animate: true,
    });
  };

  const handleExitPresentation = () => {
    setPresentMode(false);
    if (canvasApi) {
      canvasApi.updateScene({
        appState: { viewModeEnabled: false, zenModeEnabled: false },
      });
    }
  };

  const handleNewMap = async () => {
    const created = await tauriApi.upsertMindMap({
      title: `New Mind Map ${maps.length + 1}`,
      class_id: activeClassId || "",
      subject_code: "GEN",
      engine_mode: "whiteboard",
      scene_elements: [],
      app_state: {},
      files_manifest: {},
      nodes: [],
      edges: [],
      viewport: { x: 0, y: 0, zoom: 1 },
    });
    setMaps((prev) => [created, ...prev]);
    setActiveId(created.id);
  };

  const handleDeleteMap = async () => {
    if (!activeDoc) return;
    await tauriApi.deleteRecord("mind_maps", activeDoc.id);
    const remaining = maps.filter((m) => m.id !== activeDoc.id);
    setDeleteConfirmOpen(false);
    if (remaining.length === 0) {
      await hydrate();
    } else {
      setMaps(remaining);
      setActiveId(remaining[0].id);
    }
  };

  const handleInsertMermaid = async (
    mermaidText: string,
    linkedPlan?: JsonDocument<StudyPlanPayload>
  ) => {
    if (!canvasApi) return;
    const { elements: skeletons } = await parseMermaidToExcalidraw(mermaidText);
    const newElements = repairSceneElements(
      convertToExcalidrawElements(
        normalizeLinearSkeletons(skeletons as unknown[]) as Parameters<
          typeof convertToExcalidrawElements
        >[0]
      )
    );
    const existing = canvasApi.getSceneElements();
    const merged = [...existing, ...newElements];
    canvasApi.updateScene({
      elements: merged as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
    });
    canvasApi.scrollToContent(newElements as Parameters<ExcalidrawAPI["scrollToContent"]>[0], {
      fitToViewport: true,
      animate: true,
    });
    await persistCurrentMap({
      mermaid_source: mermaidText,
      linked_study_plan_id: linkedPlan?.id ?? activeDoc?.payload.linked_study_plan_id ?? null,
    });
  };

  const handleInsertCurriculumCard = (title: string, subtitle?: string) => {
    if (!canvasApi) return;
    const text = subtitle ? `${title}\n${subtitle}` : title;
    const card = convertToExcalidrawElements([
      {
        type: "rectangle",
        x: 160,
        y: 160,
        width: 280,
        height: 82,
        backgroundColor: "#ecfdf5",
        strokeColor: "#059669",
        fillStyle: "solid",
        label: { text, fontSize: 14 },
      },
    ] as Parameters<typeof convertToExcalidrawElements>[0]);
    const merged = [...canvasApi.getSceneElements(), ...card];
    canvasApi.updateScene({ elements: merged });
    canvasApi.scrollToContent(card as Parameters<ExcalidrawAPI["scrollToContent"]>[0], {
      fitToViewport: true,
      animate: true,
    });
  };

  const saveBlobOrDownload = async (
    blob: Blob,
    defaultFilename: string,
    filterName: string,
    extensions: string[]
  ) => {
    if (isTauriRuntime()) {
      try {
        const { save } = await import("@tauri-apps/plugin-dialog");
        const { writeFile } = await import("@tauri-apps/plugin-fs");
        const filePath = await save({
          defaultPath: defaultFilename,
          filters: [{ name: filterName, extensions }],
        });
        if (!filePath) return;
        const buf = new Uint8Array(await blob.arrayBuffer());
        await writeFile(filePath, buf);
        return;
      } catch {
        // Fallback to browser download
      }
    }
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = defaultFilename;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleExportPng = async () => {
    if (!canvasApi) return;
    const blob = await exportToBlob({
      elements: canvasApi.getSceneElements(),
      appState: { ...canvasApi.getAppState(), exportWithDarkMode: theme === "dark" },
      files: canvasApi.getFiles(),
      mimeType: "image/png",
      exportPadding: 24,
    });
    const safeName = (mapTitle || "mcraft-mindmap").replace(/[^a-z0-9_-]/gi, "_");
    await saveBlobOrDownload(blob, `${safeName}.png`, "PNG Image", ["png"]);
  };

  const handleExportSvg = async () => {
    if (!canvasApi) return;
    const svg = await exportToSvg({
      elements: canvasApi.getSceneElements(),
      appState: { ...canvasApi.getAppState(), exportWithDarkMode: theme === "dark" },
      files: canvasApi.getFiles(),
      exportPadding: 24,
    });
    const xml = new XMLSerializer().serializeToString(svg);
    const blob = new Blob([xml], { type: "image/svg+xml" });
    const safeName = (mapTitle || "mcraft-mindmap").replace(/[^a-z0-9_-]/gi, "_");
    await saveBlobOrDownload(blob, `${safeName}.svg`, "SVG Vector", ["svg"]);
  };

  const handleExportJson = async () => {
    if (!canvasApi) return;
    const payload = {
      type: "mcraftmap",
      version: 1,
      title: mapTitle,
      elements: canvasApi.getSceneElements(),
      appState: {
        viewBackgroundColor: canvasApi.getAppState().viewBackgroundColor,
        gridSize: canvasApi.getAppState().gridSize,
      },
      files: canvasApi.getFiles(),
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], {
      type: "application/json",
    });
    const safeName = (mapTitle || "mcraft-mindmap").replace(/[^a-z0-9_-]/gi, "_");
    await saveBlobOrDownload(blob, `${safeName}.mcraftmap.json`, "MCraft Mind Map", [
      "json",
    ]);
  };

  const handleImportJson = () => {
    if (!canvasApi) return;
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,.mcraftmap.json,.excalidraw";
    input.onchange = async () => {
      const file = input.files?.[0];
      if (!file) return;
      try {
        const text = await file.text();
        const parsed = JSON.parse(text) as {
          elements?: unknown[];
          appState?: Record<string, unknown>;
          files?: BinaryFilesMap;
        };
        if (Array.isArray(parsed.elements)) {
          if (parsed.files) {
            canvasApi.addFiles(
              Object.values(parsed.files) as Parameters<ExcalidrawAPI["addFiles"]>[0]
            );
          }
          const repaired = repairSceneElements(parsed.elements);
          canvasApi.updateScene({
            elements: repaired as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
            appState: parsed.appState as Parameters<ExcalidrawAPI["updateScene"]>[0]["appState"],
          });
          await persistCurrentMap();
        }
      } catch {
        // Invalid JSON ignored
      }
    };
    input.click();
  };

  return (
    <div className="flex h-[calc(100dvh-8.5rem)] flex-col gap-2 md:h-[calc(100dvh-5.5rem)]">
      {/* MCraft Streamlined Responsive Top Studio Toolbar */}
      <div className="flex min-h-11 shrink-0 items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 shadow-sm">
        {/* Left: Map switcher + New + Inline Title */}
        <div className="flex min-w-0 flex-1 items-center gap-1.5">
          <div ref={mapMenuRef} className="relative shrink-0">
            <button
              type="button"
              aria-label="Select Mind Map"
              aria-haspopup="listbox"
              aria-expanded={mapMenuOpen}
              onClick={() => setMapMenuOpen((o) => !o)}
              className="inline-flex h-8 max-w-[150px] items-center justify-between gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              title={maps.find((m) => m.id === activeId)?.payload.title ?? "Select Mind Map"}
            >
              <span className="truncate">
                Maps{maps.length > 0 ? ` (${maps.length})` : ""}
              </span>
              <ChevronDown
                className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${mapMenuOpen ? "rotate-180" : ""}`}
              />
            </button>

            {mapMenuOpen && (
              <div
                role="listbox"
                className="absolute start-0 z-30 mt-1.5 max-h-72 w-72 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
              >
                {maps.map((m) => {
                  const isSelected = m.id === activeId;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      role="option"
                      aria-selected={isSelected}
                      onClick={() => {
                        setActiveId(m.id);
                        setMapMenuOpen(false);
                      }}
                      className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs transition ${
                        isSelected
                          ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                          : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      <span className="truncate">{m.payload.title}</span>
                      {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                    </button>
                  );
                })}
                {maps.length === 0 && (
                  <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No mind maps yet</div>
                )}
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={handleNewMap}
            title="New Mind Map"
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
          >
            <Plus className="h-3.5 w-3.5" />
            <span className="hidden lg:inline">New</span>
          </button>

          <input
            value={mapTitle}
            onChange={(e) => {
              setMapTitle(e.target.value);
              hasUnsavedRef.current = true;
              setSaveStatus("unsaved");
              if (saveTimerRef.current) window.clearTimeout(saveTimerRef.current);
              saveTimerRef.current = window.setTimeout(() => {
                persistCurrentMapRef.current?.();
              }, 600);
            }}
            onBlur={() => {
              if (saveStatus === "unsaved") persistCurrentMap();
            }}
            className="h-8 min-w-0 flex-1 rounded-[var(--radius-sm)] border border-transparent bg-transparent px-2 text-xs font-medium text-[var(--text-primary)] placeholder:text-[var(--text-muted)] hover:border-[var(--border-subtle)] focus:border-[var(--border-focus)] focus:bg-[var(--bg-canvas)] focus:outline-none"
            placeholder="Untitled Mind Map..."
          />
        </div>

        {/* Right: Status + Tools (inline on xl, dropdown on narrow) + Save */}
        <div className="flex shrink-0 items-center gap-1.5">
          <div className="hidden xl:flex">
            <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
          </div>

          <div className="hidden items-center gap-1.5 lg:flex">
            <button
              type="button"
              onClick={() => setMermaidModalOpen(true)}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-2.5 text-xs font-medium text-[var(--accent-primary)] hover:bg-[var(--bg-active)]"
            >
              <Workflow className="h-3.5 w-3.5" />
              <span className="hidden xl:inline">Mermaid / Study Plan</span>
              <span className="xl:hidden">Mermaid</span>
            </button>

            <button
              type="button"
              onClick={() => canvasApi?.toggleSidebar({ name: "mcraft-curriculum" })}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              title="Curriculum Links"
            >
              <BookOpen className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              <span className="hidden xl:inline">Curriculum Links</span>
            </button>

            <button
              type="button"
              onClick={() => canvasApi?.toggleSidebar({ name: "mcraft-bioicons" })}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              title="Bioicons Science Library"
            >
              <Microscope className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              <span className="hidden xl:inline">Bioicons</span>
            </button>

            <button
              type="button"
              onClick={openJsxGraphStudio}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              title="Insert or edit selected Interactive Math Plot (JSXGraph)"
            >
              <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              <span className="hidden xl:inline">Math Plot</span>
            </button>

            <button
              type="button"
              onClick={handleStartPresentation}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              title="Present Frames"
            >
              <Presentation className="h-3.5 w-3.5 text-amber-600" />
              <span className="hidden xl:inline">Present Frames</span>
            </button>

            <button
              type="button"
              onClick={() => window.print()}
              className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] border border-[var(--border-default)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
              title="Print A4 Handout"
            >
              <Printer className="h-3.5 w-3.5" />
            </button>

            <button
              type="button"
              onClick={() => setDeleteConfirmOpen(true)}
              className="inline-flex h-8 w-8 items-center justify-center rounded-[var(--radius-sm)] border border-rose-200 text-rose-600 hover:bg-rose-50 dark:border-rose-900 dark:hover:bg-rose-950/40"
              title="Delete Mind Map"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          </div>

          {/* Narrow-window Tools dropdown */}
          <div ref={toolsMenuRef} className="relative lg:hidden">
            <button
              type="button"
              aria-haspopup="menu"
              aria-expanded={toolsMenuOpen}
              onClick={() => setToolsMenuOpen((o) => !o)}
              className="inline-flex h-8 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
            >
              <span>Tools</span>
              <ChevronDown className={`h-3.5 w-3.5 transition-transform ${toolsMenuOpen ? "rotate-180" : ""}`} />
            </button>

            {toolsMenuOpen && (
              <div
                role="menu"
                className="absolute end-0 z-30 mt-1.5 w-56 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
              >
                <div className="mb-1 border-b border-[var(--border-subtle)] px-2 pb-1.5">
                  <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
                </div>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMermaidModalOpen(true);
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <Workflow className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Mermaid / Study Plan
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    canvasApi?.toggleSidebar({ name: "mcraft-curriculum" });
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <BookOpen className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Curriculum Links
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    canvasApi?.toggleSidebar({ name: "mcraft-bioicons" });
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <Microscope className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Bioicons
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    openJsxGraphStudio();
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <Compass className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Math Plot (JSXGraph)
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    handleStartPresentation();
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <Presentation className="h-3.5 w-3.5 text-amber-600" />
                  Present Frames
                </button>
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    window.print();
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <Printer className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                  Print A4 Handout
                </button>
                <div className="my-1 border-t border-[var(--border-subtle)]" />
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setDeleteConfirmOpen(true);
                    setToolsMenuOpen(false);
                  }}
                  className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-xs text-rose-600 hover:bg-rose-50 dark:hover:bg-rose-950/40"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Delete Mind Map
                </button>
              </div>
            )}
          </div>

          <button
            type="button"
            onClick={() => persistCurrentMap()}
            className="inline-flex h-8 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 text-xs font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <Save className="h-3.5 w-3.5" />
            <span className="hidden sm:inline">Save</span>
          </button>
        </div>
      </div>

      {/* Infinite Hand-Drawn Canvas */}
      <div className="relative flex-1 min-h-0 rounded-xl border border-slate-200 dark:border-slate-800 overflow-hidden mcraft-canvas-host">
        {(!activeDoc || hydratedDocId !== activeDoc.id) && (
          <div className="flex h-full items-center justify-center text-xs text-slate-500">
            Loading mind map from encrypted vault...
          </div>
        )}
        {activeDoc && hydratedDocId === activeDoc.id && (
          <Excalidraw
            key={activeDoc.id}
            excalidrawAPI={(api) => setCanvasApi(api)}
            theme={theme === "dark" ? "dark" : "light"}
            langCode={mapToCanvasLocale(language)}
            initialData={{
              elements: hydratedElements as NonNullable<ExcalidrawProps["initialData"]> extends infer D
                ? D extends { elements?: infer E }
                  ? E
                  : never
                : never,
              appState: (activeDoc.payload.app_state ?? {}) as Record<string, unknown>,
              files: hydratedFiles as unknown as Record<string, never>,
              libraryItems: libraryItems as unknown as never,
            }}
            onChange={(elements, appState, files) =>
              scheduleDebouncedSave(
                elements,
                appState as unknown as Record<string, unknown>,
                files as unknown as BinaryFilesMap
              )
            }
            onLibraryChange={(items) => {
              tauriApi
                .setAppSetting(MINDMAP_LIBRARY_SETTING_KEY, items)
                .catch(() => {});
            }}
            UIOptions={{
              canvasActions: {
                changeViewBackgroundColor: true,
                clearCanvas: true,
                loadScene: false,
                saveToActiveFile: false,
                saveAsImage: true,
                export: false,
                toggleTheme: false,
              },
              tools: { image: true },
            }}
          >
            <MainMenu>
              <MainMenu.Item onSelect={handleExportPng}>
                Export PNG (High-DPI)
              </MainMenu.Item>
              <MainMenu.Item onSelect={handleExportSvg}>
                Export SVG Vector
              </MainMenu.Item>
              <MainMenu.Item onSelect={handleExportJson}>
                Export .mcraftmap.json
              </MainMenu.Item>
              <MainMenu.Item onSelect={handleImportJson}>
                Import .mcraftmap.json
              </MainMenu.Item>
              <MainMenu.Separator />
              <MainMenu.Item onSelect={() => setMermaidModalOpen(true)}>
                Insert from Mermaid / Study Plan
              </MainMenu.Item>
              <MainMenu.DefaultItems.ClearCanvas />
              <MainMenu.DefaultItems.ChangeCanvasBackground />
            </MainMenu>

            <WelcomeScreen>
              <WelcomeScreen.Center>
                <WelcomeScreen.Center.Heading>
                  MCraft Mind Map &amp; Whiteboard Studio
                </WelcomeScreen.Center.Heading>
                <WelcomeScreen.Center.Menu>
                  <WelcomeScreen.Center.MenuItem
                    onSelect={() => setMermaidModalOpen(true)}
                  >
                    Generate Mind Map from Study Plan
                  </WelcomeScreen.Center.MenuItem>
                  <WelcomeScreen.Center.MenuItem
                    onSelect={() => {
                      if (!canvasApi) return;
                      const starter = buildStarterConceptTree();
                      canvasApi.updateScene({
                        elements: starter as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
                      });
                    }}
                  >
                    Start with Concept Tree Template
                  </WelcomeScreen.Center.MenuItem>
                </WelcomeScreen.Center.Menu>
              </WelcomeScreen.Center>
            </WelcomeScreen>

            <Sidebar name="mcraft-curriculum">
              <Sidebar.Header>
                <span className="text-xs font-semibold">
                  MCraft NCERT &amp; Curriculum Links
                </span>
              </Sidebar.Header>
              <CurriculumLinkSidebar
                activeDoc={activeDoc}
                onInsertCard={handleInsertCurriculumCard}
                onUpdateLinks={(patch) => persistCurrentMap(patch)}
              />
            </Sidebar>

            <Sidebar name="mcraft-bioicons">
              <Sidebar.Header>
                <span className="text-xs font-semibold">Bioicons Science Library</span>
              </Sidebar.Header>
              <BioiconsSidebarPanel
                onInsertIcon={(icon) => {
                  if (canvasApi) {
                    return insertBioiconIntoCanvas(
                      canvasApi as unknown as Parameters<typeof insertBioiconIntoCanvas>[0],
                      icon,
                      { locked: false }
                    );
                  }
                }}
              />
            </Sidebar>
          </Excalidraw>
        )}

        {presentMode && (
          <FramePresenterBar
            frameCount={frames.length}
            frameIndex={frameIndex}
            onPrev={() => {
              const prev = Math.max(0, frameIndex - 1);
              setFrameIndex(prev);
              canvasApi?.scrollToContent(
                frames[prev] as Parameters<ExcalidrawAPI["scrollToContent"]>[0],
                { fitToViewport: true, animate: true }
              );
            }}
            onNext={() => {
              const next = Math.min(frames.length - 1, frameIndex + 1);
              setFrameIndex(next);
              canvasApi?.scrollToContent(
                frames[next] as Parameters<ExcalidrawAPI["scrollToContent"]>[0],
                { fitToViewport: true, animate: true }
              );
            }}
            onLaser={() => canvasApi?.setActiveTool({ type: "laser" })}
            onExit={handleExitPresentation}
          />
        )}
      </div>

      <MermaidImportModal
        open={mermaidModalOpen}
        onClose={() => setMermaidModalOpen(false)}
        onInsertMermaid={handleInsertMermaid}
      />

      <JsxGraphStudioModal
        open={jsxGraphModalOpen}
        onClose={() => {
          setJsxGraphModalOpen(false);
          setEditingJxgTarget(null);
        }}
        initialSpec={editingJxgTarget?.spec ?? null}
        onSave={(result) => {
          if (!canvasApi) return;
          const dataURL = svgTextToDataUrl(result.questionSvg);
          const fileId = `jxg_${Date.now()}`;
          canvasApi.addFiles([
            {
              id: fileId as never,
              mimeType: "image/svg+xml" as never,
              dataURL: dataURL as never,
              created: Date.now(),
            },
          ]);
          const current = canvasApi.getSceneElements() as unknown as Record<string, unknown>[];
          if (editingJxgTarget) {
            const updated = current.map((curEl) => {
              if (String(curEl.id) !== editingJxgTarget.elementId) return curEl;
              const prevCd = (curEl.customData as Record<string, unknown> | undefined) ?? {};
              return {
                ...curEl,
                fileId,
                status: "saved",
                updated: Date.now(),
                version: Number(curEl.version ?? 1) + 1,
                versionNonce: Math.floor(Math.random() * 100000),
                customData: { ...prevCd, jsxgraphSpec: result.spec },
              };
            });
            canvasApi.updateScene({
              elements: updated as unknown as Parameters<
                ExcalidrawAPI["updateScene"]
              >[0]["elements"],
            });
            setEditingJxgTarget(null);
            void persistCurrentMap();
            return;
          }
          const appState = canvasApi.getAppState() as {
            zoom?: { value?: number };
            scrollX?: number;
            scrollY?: number;
            width?: number;
            height?: number;
          };
          const zoom = appState.zoom?.value || 1;
          const cx = -(appState.scrollX ?? 0) + (appState.width || 800) / (2 * zoom);
          const cy = -(appState.scrollY ?? 0) + (appState.height || 600) / (2 * zoom);
          const imgEl = {
            id: `el_${fileId}`,
            type: "image",
            x: Math.round(cx - 210),
            y: Math.round(cy - 140),
            width: 420,
            height: 280,
            angle: 0,
            strokeColor: "transparent",
            backgroundColor: "transparent",
            fillStyle: "solid",
            strokeWidth: 1,
            strokeStyle: "solid",
            roughness: 0,
            opacity: 100,
            groupIds: [],
            frameId: null,
            roundness: null,
            seed: Math.floor(Math.random() * 100000),
            version: 1,
            versionNonce: Math.floor(Math.random() * 100000),
            isDeleted: false,
            boundElements: null,
            updated: Date.now(),
            link: null,
            locked: false,
            fileId,
            index: null,
            status: "saved",
            scale: [1, 1],
            customData: { jsxgraphSpec: result.spec },
          };
          canvasApi.updateScene({
            elements: [...current, imgEl] as unknown as Parameters<
              ExcalidrawAPI["updateScene"]
            >[0]["elements"],
          });
          void persistCurrentMap();
        }}
      />

      <ConfirmDeleteModal
        open={deleteConfirmOpen}
        title="Delete Mind Map"
        description={`Are you sure you want to delete "${mapTitle}"? This action cannot be undone.`}
        onCancel={() => setDeleteConfirmOpen(false)}
        onConfirm={handleDeleteMap}
      />
    </div>
  );
};
