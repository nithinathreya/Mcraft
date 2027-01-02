import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Excalidraw,
  Sidebar,
  exportToSvg,
  restoreElements,
  restoreLibraryItems,
} from "@excalidraw/excalidraw";
import "@excalidraw/excalidraw/index.css";
import {
  Compass,
  Eye,
  EyeOff,
  FileImage,
  FlaskConical,
  Layers,
  Leaf,
  Microscope,
  Printer,
  Save,
  Shapes,
  Tag,
  Triangle,
} from "lucide-react";
import { BioiconsSidebarPanel } from "@/components/common/BioiconsSidebarPanel";
import { ResponsiveModal } from "@/components/common/ResponsiveModal";
import {
  JsxGraphStudioModal,
  type JsxGraphStudioSaveResult,
} from "@/components/jsxgraph/JsxGraphStudioModal";
import { svgTextToDataUrl } from "@/modules/mindmap/bioiconsExcalidraw";
import { tauriApi } from "@/lib/tauriApi";
import type {
  ExcalidrawDiagramSpec,
  JsonDocument,
  McraftExcalidrawCustomData,
  MindMapPayload,
  QuestionDiagram,
} from "@/lib/types";
import {
  hydrateBioiconFilesForElements,
  insertBioiconIntoCanvas,
} from "@/modules/mindmap/bioiconsExcalidraw";
import {
  getStemLibraryBySubject,
  type StemLibrarySubject,
} from "@/modules/mindmap/stemDiagramLibrary";
import "@/modules/mindmap/mindmapTheme.css";

import bioPlantCellUrl from "@/assets/diagrams/biology/bio_plant_cell.svg?raw";
import bioAnimalCellUrl from "@/assets/diagrams/biology/bio_animal_cell.svg?raw";
import bioStomataUrl from "@/assets/diagrams/biology/bio_stomata_open_closed.svg?raw";
import bioHeartUrl from "@/assets/diagrams/biology/bio_human_heart.svg?raw";
import bioNephronUrl from "@/assets/diagrams/biology/bio_nephron.svg?raw";
import bioReflexUrl from "@/assets/diagrams/biology/bio_reflex_arc.svg?raw";
import bioMitoUrl from "@/assets/diagrams/biology/bio_mitochondria.svg?raw";
import bioFlowerUrl from "@/assets/diagrams/biology/bio_flower_ls.svg?raw";
import bioDnaUrl from "@/assets/diagrams/biology/bio_transcription_unit.svg?raw";

const BIOLOGY_UNDERLAYS = [
  { id: "bio_plant_cell", label: "Plant Cell", svg: bioPlantCellUrl },
  { id: "bio_animal_cell", label: "Animal Cell", svg: bioAnimalCellUrl },
  { id: "bio_stomata_open_closed", label: "Open Stomata", svg: bioStomataUrl },
  { id: "bio_human_heart", label: "Human Heart", svg: bioHeartUrl },
  { id: "bio_nephron", label: "Nephron", svg: bioNephronUrl },
  { id: "bio_reflex_arc", label: "Reflex Arc", svg: bioReflexUrl },
  { id: "bio_mitochondria", label: "Mitochondrion", svg: bioMitoUrl },
  { id: "bio_flower_ls", label: "Flower L.S.", svg: bioFlowerUrl },
  { id: "bio_transcription_unit", label: "DNA Transcription Unit", svg: bioDnaUrl },
];

type ExcalidrawProps = React.ComponentProps<typeof Excalidraw>;
type ExcalidrawAPI = Parameters<NonNullable<ExcalidrawProps["excalidrawAPI"]>>[0];

interface DiagramEditorModalProps {
  open: boolean;
  onClose: () => void;
  initialDiagram?: QuestionDiagram | null;
  defaultSubject?: "math" | "chemistry" | "biology" | "physics";
  langCode?: string;
  onSave: (diagram: ExcalidrawDiagramSpec) => void;
}

type PreviewMode = "edit" | "question" | "solution" | "print";

const PIN_LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";

function getCustomData(el: Record<string, unknown>): McraftExcalidrawCustomData {
  return (el.customData as McraftExcalidrawCustomData | undefined) ?? {};
}

async function generateExamSvgSnapshots(
  rawElements: readonly Record<string, unknown>[],
  appState: Record<string, unknown>,
  files: Record<string, unknown>,
  langCode: string
): Promise<{ questionSvg: string; solutionSvg: string }> {
  const active = rawElements.filter((el) => !el.isDeleted);
  if (active.length === 0) {
    const empty =
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 80"><rect width="240" height="80" fill="#ffffff"/></svg>';
    return { questionSvg: empty, solutionSvg: empty };
  }

  // Question mode: drop answer_only, mask callout_label text to (A), (B), (C)...
  const questionEls = active
    .filter((el) => getCustomData(el).mcraftRole !== "answer_only")
    .map((el) => {
      const cd = getCustomData(el);
      if (cd.mcraftRole === "callout_label" && el.type === "text" && cd.pin) {
        const pinText = `(${cd.pin})`;
        return { ...el, text: pinText, originalText: pinText };
      }
      return { ...el };
    });

  // Solution mode: reveal answer_only in emerald accent, reveal localized callout labels with pin prefix
  const solutionEls = active.map((el) => {
    const cd = getCustomData(el);
    const next: Record<string, unknown> = { ...el };
    if (cd.mcraftRole === "answer_only") {
      next.strokeColor = "#059669";
    }
    if (cd.mcraftRole === "callout_label" && el.type === "text" && cd.pin) {
      const base =
        cd.label_i18n?.[langCode] ?? String(el.originalText ?? el.text ?? "").trim();
      const labeled = base.startsWith(`${cd.pin}:`) ? base : `${cd.pin}: ${base}`;
      next.text = labeled;
      next.originalText = labeled;
      next.strokeColor = "#059669";
    }
    return next;
  });

  const exportOpts = {
    viewBackgroundColor: "#ffffff",
    exportBackground: false,
    exportWithDarkMode: false,
    exportPadding: 16,
  };

  const qSvgEl = await exportToSvg({
    elements: questionEls as Parameters<typeof exportToSvg>[0]["elements"],
    appState: { ...appState, ...exportOpts } as Parameters<typeof exportToSvg>[0]["appState"],
    files: files as Parameters<typeof exportToSvg>[0]["files"],
  });
  const sSvgEl = await exportToSvg({
    elements: solutionEls as Parameters<typeof exportToSvg>[0]["elements"],
    appState: { ...appState, ...exportOpts } as Parameters<typeof exportToSvg>[0]["appState"],
    files: files as Parameters<typeof exportToSvg>[0]["files"],
  });

  return {
    questionSvg: qSvgEl.outerHTML,
    solutionSvg: sSvgEl.outerHTML,
  };
}

export const DiagramEditorModal: React.FC<DiagramEditorModalProps> = ({
  open,
  onClose,
  initialDiagram,
  defaultSubject = "math",
  langCode = "en",
  onSave,
}) => {
  const [excalidrawApi, setExcalidrawApi] = useState<ExcalidrawAPI | null>(null);
  const [subject, setSubject] = useState<"math" | "chemistry" | "biology" | "physics">(
    initialDiagram?.kind === "excalidraw" ? initialDiagram.subject : defaultSubject
  );
  const [libraryTab, setLibraryTab] = useState<StemLibrarySubject>(
    initialDiagram?.kind === "excalidraw"
      ? initialDiagram.subject === "physics"
        ? "all"
        : initialDiagram.subject
      : defaultSubject === "physics"
      ? "all"
      : defaultSubject
  );
  const [altText, setAltText] = useState(initialDiagram?.alt_text ?? "");
  const [caption, setCaption] = useState(initialDiagram?.caption ?? "");
  const [previewMode, setPreviewMode] = useState<PreviewMode>("edit");
  const [previewSvg, setPreviewSvg] = useState<string>("");
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [mindMaps, setMindMaps] = useState<JsonDocument<MindMapPayload>[]>([]);
  const [showUnderlayMenu, setShowUnderlayMenu] = useState(false);
  const [showMindMapMenu, setShowMindMapMenu] = useState(false);
  const [jsxGraphOpen, setJsxGraphOpen] = useState(false);
  const [editingJxgTarget, setEditingJxgTarget] = useState<{
    elementId: string;
    spec: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec;
  } | null>(null);
  const hydratedRef = useRef(false);

  const initialElements = useMemo(() => {
    if (initialDiagram?.kind === "excalidraw" && Array.isArray(initialDiagram.scene_elements)) {
      try {
        return restoreElements(
          initialDiagram.scene_elements as Parameters<typeof restoreElements>[0],
          null,
          { repairBindings: true }
        );
      } catch {
        return initialDiagram.scene_elements;
      }
    }
    return [];
  }, [initialDiagram]);

  useEffect(() => {
    if (!open) {
      hydratedRef.current = false;
      setPreviewMode("edit");
      setStatusMsg(null);
      return;
    }
    setAltText(initialDiagram?.alt_text ?? "");
    setCaption(initialDiagram?.caption ?? "");
    const nextSubj =
      initialDiagram?.kind === "excalidraw" ? initialDiagram.subject : defaultSubject;
    setSubject(nextSubj);
    setLibraryTab(nextSubj === "physics" ? "all" : nextSubj);
    tauriApi
      .listMindMaps()
      .then(setMindMaps)
      .catch(() => setMindMaps([]));
  }, [open, initialDiagram, defaultSubject]);

  const applySubjectLibrary = useCallback(
    (api: ExcalidrawAPI, tab: StemLibrarySubject) => {
      const items = getStemLibraryBySubject(tab);
      try {
        const restored = restoreLibraryItems(
          items as Parameters<typeof restoreLibraryItems>[0],
          "published"
        );
        api.updateLibrary({
          libraryItems: restored,
          merge: false,
          openLibraryMenu: true,
        });
      } catch {
        // Non-fatal
      }
    },
    []
  );

  useEffect(() => {
    if (!open || !excalidrawApi) return;
    if (!hydratedRef.current) {
      hydratedRef.current = true;
      applySubjectLibrary(excalidrawApi, libraryTab);
    }
    void hydrateBioiconFilesForElements(
      excalidrawApi as unknown as Parameters<typeof hydrateBioiconFilesForElements>[0],
      initialElements as Record<string, unknown>[]
    );
  }, [open, excalidrawApi, libraryTab, applySubjectLibrary, initialElements]);

  const handleSwitchLibrary = (tab: StemLibrarySubject) => {
    setLibraryTab(tab);
    if (tab !== "all") setSubject(tab);
    if (excalidrawApi) applySubjectLibrary(excalidrawApi, tab);
  };

  const tagSelectedElements = (role: "answer_only" | "callout_label") => {
    if (!excalidrawApi) return;
    const appState = excalidrawApi.getAppState() as { selectedElementIds?: Record<string, boolean> };
    const selectedIds = appState.selectedElementIds ?? {};
    const ids = Object.keys(selectedIds).filter((k) => selectedIds[k]);
    if (ids.length === 0) {
      setStatusMsg("Select one or more elements on the canvas first.");
      return;
    }
    const elements = excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[];
    const usedPins = new Set(
      elements
        .map((e) => getCustomData(e).pin)
        .filter((p): p is string => Boolean(p))
    );
    const nextFreePin = () => {
      for (const ch of PIN_LETTERS) {
        if (!usedPins.has(ch)) {
          usedPins.add(ch);
          return ch;
        }
      }
      return `P${usedPins.size + 1}`;
    };

    const updated = elements.map((el) => {
      if (!selectedIds[String(el.id)]) return el;
      const curCd = getCustomData(el);
      if (role === "answer_only") {
        return {
          ...el,
          strokeStyle: "dashed",
          customData: { ...curCd, mcraftRole: "answer_only" },
        };
      }
      const pin = curCd.pin ?? nextFreePin();
      return {
        ...el,
        customData: { ...curCd, mcraftRole: "callout_label", pin },
      };
    });
    excalidrawApi.updateScene({
      elements: updated as unknown as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
    });
    setStatusMsg(
      role === "answer_only"
        ? `Tagged ${ids.length} element(s) as Answer-Only (hidden in Question Mode).`
        : `Tagged ${ids.length} element(s) as Blank Pin (masked to A/B/C in Question Mode).`
    );
  };

  const handleInsertBiologyUnderlay = async (templateId: string, svgRaw: string) => {
    setShowUnderlayMenu(false);
    if (!excalidrawApi) return;
    const encoded = btoa(unescape(encodeURIComponent(svgRaw)));
    const fileId = `underlay_${templateId}`;
    excalidrawApi.addFiles([
      {
        id: fileId as never,
        mimeType: "image/svg+xml" as never,
        dataURL: `data:image/svg+xml;base64,${encoded}` as never,
        created: Date.now(),
      },
    ]);
    const current = excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[];
    const imageEl = {
      id: `el_${fileId}_${Date.now()}`,
      type: "image",
      x: 100,
      y: 80,
      width: 360,
      height: 220,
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
      locked: true,
      fileId,
      index: null,
      status: "saved",
      scale: [1, 1],
      customData: { mcraftRole: "locked_underlay" },
    };
    excalidrawApi.updateScene({
      elements: [imageEl, ...current] as unknown as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
    });
    setSubject("biology");
    setStatusMsg(`Inserted locked underlay: ${templateId}. Drag Exam Callout Pins on top.`);
  };

  const handleImportFromMindMap = (mm: JsonDocument<MindMapPayload>) => {
    setShowMindMapMenu(false);
    if (!excalidrawApi) return;
    const raw = Array.isArray(mm.payload.scene_elements) ? mm.payload.scene_elements : [];
    const repaired = restoreElements(
      raw as Parameters<typeof restoreElements>[0],
      null,
      { repairBindings: true }
    );
    excalidrawApi.updateScene({
      elements: repaired as Parameters<ExcalidrawAPI["updateScene"]>[0]["elements"],
    });
    setStatusMsg(`Imported ${raw.length} element(s) from "${mm.payload.title}".`);
  };

  const handlePreview = async (mode: PreviewMode) => {
    setPreviewMode(mode);
    if (mode === "edit" || !excalidrawApi) return;
    try {
      const snaps = await generateExamSvgSnapshots(
        excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[],
        excalidrawApi.getAppState() as unknown as Record<string, unknown>,
        excalidrawApi.getFiles() as unknown as Record<string, unknown>,
        langCode
      );
      if (mode === "print") {
        const mono = await tauriApi.renderQuestionDiagramSvg(
          {
            kind: "excalidraw",
            subject,
            diagram_version: 1,
            alt_text: altText || "Diagram preview",
            scene_elements: [],
            question_svg: snaps.questionSvg,
            solution_svg: snaps.solutionSvg,
          },
          "print",
          langCode
        );
        setPreviewSvg(mono);
      } else {
        setPreviewSvg(mode === "solution" ? snaps.solutionSvg : snaps.questionSvg);
      }
    } catch (err) {
      setStatusMsg(`Preview failed: ${err instanceof Error ? err.message : String(err)}`);
    }
  };

  const handleSave = async () => {
    if (!excalidrawApi) return;
    setSaving(true);
    setStatusMsg(null);
    try {
      const rawEls = excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[];
      const appState = excalidrawApi.getAppState() as unknown as Record<string, unknown>;
      const files = excalidrawApi.getFiles() as unknown as Record<string, unknown>;
      const { questionSvg, solutionSvg } = await generateExamSvgSnapshots(
        rawEls,
        appState,
        files,
        langCode
      );
      const sanitized = await tauriApi.sanitizeExcalidrawDiagramSvgs(questionSvg, solutionSvg);
      const spec: ExcalidrawDiagramSpec = {
        kind: "excalidraw",
        subject,
        diagram_version: 1,
        alt_text: altText.trim() || `${subject.toUpperCase()} question diagram`,
        caption: caption.trim() || null,
        scene_elements: rawEls.filter((e) => !e.isDeleted),
        app_state: {
          viewBackgroundColor: "#ffffff",
          gridSize: typeof appState.gridSize === "number" ? appState.gridSize : null,
        },
        files_manifest: {},
        question_svg: sanitized.question_svg,
        solution_svg: sanitized.solution_svg ?? sanitized.question_svg,
      };
      onSave(spec);
      onClose();
    } catch (err) {
      setStatusMsg(`Save failed: ${err instanceof Error ? err.message : String(err)}`);
    } finally {
      setSaving(false);
    }
  };

  return (
    <ResponsiveModal
      open={open}
      onClose={onClose}
      title="Excalidraw STEM Diagram Studio"
      subtitle="Draw Math, Chemistry & Biology diagrams once — auto-generates Question (blank pins) & Solution SVGs"
      maxWidthClass="sm:max-w-[94vw]"
      zIndexClass="z-[60]"
      footer={
        <div className="flex w-full flex-wrap items-center justify-between gap-2">
          <div className="flex flex-1 flex-wrap items-center gap-2 text-xs">
            <input
              value={altText}
              onChange={(e) => setAltText(e.target.value)}
              placeholder="Alt text (required for accessibility / CWSN)..."
              className="h-8 min-w-[200px] flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
            <input
              value={caption}
              onChange={(e) => setCaption(e.target.value)}
              placeholder="Caption (optional)..."
              className="h-8 w-52 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onClose}
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
            >
              Cancel
            </button>
            <button
              type="button"
              onClick={handleSave}
              disabled={saving}
              className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3.5 text-xs font-semibold text-white hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" />
              {saving ? "Saving..." : "Save to Question"}
            </button>
          </div>
        </div>
      }
    >
      <div className="flex flex-col gap-2.5">
        {/* Top Studio Toolbar */}
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2">
          {/* Subject Stencil Switcher */}
          <div className="flex flex-wrap items-center gap-1 text-xs">
            {(
              [
                { id: "math", label: "Math", Icon: Triangle },
                { id: "chemistry", label: "Chemistry", Icon: FlaskConical },
                { id: "biology", label: "Biology", Icon: Leaf },
                { id: "all", label: "All STEM", Icon: Shapes },
              ] as const
            ).map(({ id, label, Icon }) => (
              <button
                key={id}
                type="button"
                onClick={() => handleSwitchLibrary(id)}
                className={`inline-flex h-7 items-center gap-1 rounded px-2.5 font-medium transition ${
                  libraryTab === id
                    ? "bg-[var(--accent-primary)] text-white"
                    : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>

          {/* Exam Layer Tag Actions */}
          <div className="flex flex-wrap items-center gap-1.5 text-xs">
            <button
              type="button"
              onClick={() => tagSelectedElements("answer_only")}
              className="inline-flex h-7 items-center gap-1 rounded border border-emerald-600/40 bg-emerald-500/10 px-2 font-medium text-emerald-700 hover:bg-emerald-500/20"
              title="Hide selected elements in Question Mode; show in Solution Mode"
            >
              <EyeOff className="h-3 w-3" /> Mark Answer-Only
            </button>
            <button
              type="button"
              onClick={() => tagSelectedElements("callout_label")}
              className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-medium hover:bg-[var(--bg-hover)]"
              title="Mask selected text label as (A), (B), (C) in Question Mode"
            >
              <Tag className="h-3 w-3" /> Mark Blank Pin
            </button>

            <div className="relative">
              <button
                type="button"
                onClick={() => {
                  setShowUnderlayMenu((v) => !v);
                  setShowMindMapMenu(false);
                }}
                className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-medium hover:bg-[var(--bg-hover)]"
              >
                <FileImage className="h-3 w-3" /> Base SVG
              </button>
              {showUnderlayMenu && (
                <div className="absolute right-0 z-30 mt-1 w-52 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                  {BIOLOGY_UNDERLAYS.map((u) => (
                    <button
                      key={u.id}
                      type="button"
                      onClick={() => handleInsertBiologyUnderlay(u.id, u.svg)}
                      className="flex w-full items-center rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
                    >
                      {u.label}
                    </button>
                  ))}
                </div>
              )}
            </div>

            <button
              type="button"
              onClick={() => excalidrawApi?.toggleSidebar({ name: "mcraft-bioicons" })}
              className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-medium hover:bg-[var(--bg-hover)]"
              title="Open Bioicons Science Library"
            >
              <Microscope className="h-3 w-3 text-[var(--accent-primary)]" /> Bioicons
            </button>

            <button
              type="button"
              onClick={() => {
                if (excalidrawApi) {
                  const appState = excalidrawApi.getAppState() as {
                    selectedElementIds?: Record<string, boolean>;
                  };
                  const selIds = appState.selectedElementIds ?? {};
                  const els = excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[];
                  const hit = els.find(
                    (el) => selIds[String(el.id)] && getCustomData(el).jsxgraphSpec
                  );
                  const hitSpec = hit ? getCustomData(hit).jsxgraphSpec : undefined;
                  if (hit && hitSpec) {
                    setEditingJxgTarget({ elementId: String(hit.id), spec: hitSpec });
                    setJsxGraphOpen(true);
                    return;
                  }
                }
                setEditingJxgTarget(null);
                setJsxGraphOpen(true);
              }}
              className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-medium hover:bg-[var(--bg-hover)]"
              title="Insert or edit selected interactive 2D/3D JSXGraph plot"
            >
              <Compass className="h-3 w-3 text-[var(--accent-primary)]" /> JSXGraph Plot
            </button>

            {mindMaps.length > 0 && (
              <div className="relative">
                <button
                  type="button"
                  onClick={() => {
                    setShowMindMapMenu((v) => !v);
                    setShowUnderlayMenu(false);
                  }}
                  className="inline-flex h-7 items-center gap-1 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Layers className="h-3 w-3" /> Mind Map
                </button>
                {showMindMapMenu && (
                  <div className="absolute right-0 z-30 mt-1 max-h-52 w-56 overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg">
                    {mindMaps.map((m) => (
                      <button
                        key={m.id}
                        type="button"
                        onClick={() => handleImportFromMindMap(m)}
                        className="flex w-full items-center truncate rounded px-2.5 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
                      >
                        {m.payload.title}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>

          {/* Preview Modes */}
          <div className="inline-flex rounded border border-[var(--border-default)] bg-[var(--bg-surface)] p-0.5 text-[11px]">
            {(
              [
                { id: "edit", label: "Edit Canvas", Icon: Shapes },
                { id: "question", label: "Question", Icon: EyeOff },
                { id: "solution", label: "Solution", Icon: Eye },
                { id: "print", label: "Print B&W", Icon: Printer },
              ] as const
            ).map(({ id, label, Icon }) => (
              <button
                key={id}
                type="button"
                onClick={() => handlePreview(id)}
                className={`inline-flex items-center gap-1 rounded px-2 py-1 font-medium ${
                  previewMode === id
                    ? "bg-[var(--accent-subtle)] text-[var(--accent-primary)]"
                    : "text-[var(--text-muted)] hover:text-[var(--text-primary)]"
                }`}
              >
                <Icon className="h-3 w-3" />
                {label}
              </button>
            ))}
          </div>
        </div>

        {statusMsg && (
          <div className="rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/25 bg-[var(--accent-subtle)] px-3 py-1.5 text-xs text-[var(--accent-primary)]">
            {statusMsg}
          </div>
        )}

        {/* Canvas or Snapshot Preview */}
        <div className="mcraft-canvas-host relative h-[64vh] min-h-[420px] w-full overflow-hidden rounded-[var(--radius-md)] border border-[var(--border-default)] bg-white">
          <div className={previewMode === "edit" ? "h-full w-full" : "hidden"}>
            <Excalidraw
              excalidrawAPI={(api) => setExcalidrawApi(api)}
              initialData={{
                elements: initialElements as never,
                appState: { viewBackgroundColor: "#ffffff", gridSize: 20 },
              }}
              UIOptions={{
                canvasActions: {
                  loadScene: false,
                  export: false,
                  saveToActiveFile: false,
                },
              }}
            >
              <Sidebar name="mcraft-bioicons">
                <Sidebar.Header>
                  <span className="text-xs font-semibold">Bioicons Science Library</span>
                </Sidebar.Header>
                <BioiconsSidebarPanel
                  allowLockedUnderlay={true}
                  defaultCategory={subject === "chemistry" ? "Chemistry" : undefined}
                  onInsertIcon={(icon, options) => {
                    if (excalidrawApi) {
                      return insertBioiconIntoCanvas(
                        excalidrawApi as unknown as Parameters<typeof insertBioiconIntoCanvas>[0],
                        icon,
                        { locked: options.locked }
                      );
                    }
                  }}
                />
              </Sidebar>
            </Excalidraw>
          </div>
          {previewMode !== "edit" && (
            <div className="flex h-full w-full flex-col items-center justify-center bg-white p-6">
              <p className="mb-3 text-xs font-semibold uppercase tracking-wide text-slate-500">
                {previewMode === "question"
                  ? "Question Mode Preview (answer_only hidden, pins masked)"
                  : previewMode === "solution"
                  ? "Solution Mode Preview (answers & localized labels revealed)"
                  : "Print B&W Preview (high-contrast monochrome strokes)"}
              </p>
              <div
                className="flex max-h-[52vh] max-w-full items-center justify-center overflow-auto [&_svg]:max-h-[48vh] [&_svg]:w-auto"
                dangerouslySetInnerHTML={{ __html: previewSvg }}
              />
            </div>
          )}
        </div>
      </div>

      <JsxGraphStudioModal
        open={jsxGraphOpen}
        onClose={() => {
          setJsxGraphOpen(false);
          setEditingJxgTarget(null);
        }}
        initialSpec={editingJxgTarget?.spec ?? null}
        onSave={(result: JsxGraphStudioSaveResult) => {
          if (!excalidrawApi) return;
          const dataURL = svgTextToDataUrl(result.questionSvg);
          const fileId = `jxg_${Date.now()}`;
          excalidrawApi.addFiles([
            {
              id: fileId as never,
              mimeType: "image/svg+xml" as never,
              dataURL: dataURL as never,
              created: Date.now(),
            },
          ]);
          const current = excalidrawApi.getSceneElements() as unknown as Record<string, unknown>[];
          if (editingJxgTarget) {
            const updated = current.map((curEl) =>
              String(curEl.id) === editingJxgTarget.elementId
                ? {
                    ...curEl,
                    fileId,
                    status: "saved",
                    updated: Date.now(),
                    version: Number(curEl.version ?? 1) + 1,
                    versionNonce: Math.floor(Math.random() * 100000),
                    customData: {
                      ...getCustomData(curEl),
                      jsxgraphSpec: result.spec,
                    },
                  }
                : curEl
            );
            excalidrawApi.updateScene({
              elements: updated as unknown as Parameters<
                ExcalidrawAPI["updateScene"]
              >[0]["elements"],
            });
            setEditingJxgTarget(null);
            setStatusMsg(`Updated JSXGraph plot: ${result.spec.title}`);
            return;
          }
          const el = {
            id: `el_${fileId}`,
            type: "image",
            x: 120,
            y: 90,
            width: 360,
            height: 240,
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
          excalidrawApi.updateScene({
            elements: [...current, el] as unknown as Parameters<
              ExcalidrawAPI["updateScene"]
            >[0]["elements"],
          });
          setStatusMsg(`Inserted JSXGraph plot: ${result.spec.title}`);
        }}
      />
    </ResponsiveModal>
  );
};
