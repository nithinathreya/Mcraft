import { convertToExcalidrawElements } from "@excalidraw/excalidraw";
import { tauriApi } from "@/lib/tauriApi";

export const MINDMAP_LIBRARY_SETTING_KEY = "mindmap_shape_library";

export interface McraftLibraryItem {
  id: string;
  status: "published" | "unpublished";
  name: string;
  created: number;
  elements: unknown[];
}

function makeItem(id: string, name: string, skeletons: Record<string, unknown>[]): McraftLibraryItem {
  let elements: unknown[] = [];
  try {
    elements = convertToExcalidrawElements(
      skeletons as Parameters<typeof convertToExcalidrawElements>[0]
    );
  } catch {
    elements = [];
  }
  return {
    id,
    status: "published",
    name,
    created: 1734400000000,
    elements,
  };
}

export function buildDefaultIndianCurriculumLibrary(): McraftLibraryItem[] {
  return [
    makeItem("mcraft_lib_hub", "Central Mind Map Hub", [
      {
        type: "ellipse",
        id: "hub_center",
        x: 160,
        y: 120,
        width: 180,
        height: 84,
        backgroundColor: "#e0e7ff",
        strokeColor: "#1B5E4B",
        fillStyle: "solid",
        label: { text: "Core Topic", fontSize: 18 },
      },
      {
        type: "rectangle",
        id: "hub_b1",
        x: 0,
        y: 0,
        width: 140,
        height: 54,
        backgroundColor: "#fef3c7",
        strokeColor: "#b45309",
        fillStyle: "solid",
        label: { text: "Definition", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "hub_b2",
        x: 360,
        y: 0,
        width: 140,
        height: 54,
        backgroundColor: "#dcfce7",
        strokeColor: "#15803d",
        fillStyle: "solid",
        label: { text: "Formula / Rule", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "hub_b3",
        x: 0,
        y: 250,
        width: 140,
        height: 54,
        backgroundColor: "#fce7f3",
        strokeColor: "#be185d",
        fillStyle: "solid",
        label: { text: "Examples", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "hub_b4",
        x: 360,
        y: 250,
        width: 140,
        height: 54,
        backgroundColor: "#e0f2fe",
        strokeColor: "#0369a1",
        fillStyle: "solid",
        label: { text: "NCERT Qs", fontSize: 14 },
      },
      { type: "arrow", x: 0, y: 0, start: { id: "hub_center" }, end: { id: "hub_b1" } },
      { type: "arrow", x: 0, y: 0, start: { id: "hub_center" }, end: { id: "hub_b2" } },
      { type: "arrow", x: 0, y: 0, start: { id: "hub_center" }, end: { id: "hub_b3" } },
      { type: "arrow", x: 0, y: 0, start: { id: "hub_center" }, end: { id: "hub_b4" } },
    ]),
    makeItem("mcraft_lib_ncert_card", "NCERT Chapter Summary Card", [
      {
        type: "rectangle",
        x: 0,
        y: 0,
        width: 300,
        height: 200,
        backgroundColor: "#f8fafc",
        strokeColor: "#1e293b",
        fillStyle: "solid",
        label: { text: "NCERT Chapter Summary\n\n• Key Formula:\n• Important Dates:\n• Exam Tip:", fontSize: 15 },
      },
    ]),
    makeItem("mcraft_lib_venn2", "2-Circle Venn Diagram", [
      {
        type: "ellipse",
        x: 0,
        y: 0,
        width: 180,
        height: 180,
        backgroundColor: "#dbeafe",
        strokeColor: "#2563eb",
        fillStyle: "hachure",
        opacity: 75,
        label: { text: "Set A", fontSize: 16 },
      },
      {
        type: "ellipse",
        x: 110,
        y: 0,
        width: 180,
        height: 180,
        backgroundColor: "#fef3c7",
        strokeColor: "#d97706",
        fillStyle: "hachure",
        opacity: 75,
        label: { text: "Set B", fontSize: 16 },
      },
    ]),
    makeItem("mcraft_lib_axes", "Cartesian Coordinate Axes (X/Y)", [
      {
        type: "arrow",
        x: 0,
        y: 120,
        width: 240,
        height: 0,
        points: [
          [0, 0],
          [240, 0],
        ],
        strokeColor: "#0f172a",
        strokeWidth: 2,
      },
      {
        type: "arrow",
        x: 120,
        y: 240,
        width: 0,
        height: 240,
        points: [
          [0, 0],
          [0, -240],
        ],
        strokeColor: "#0f172a",
        strokeWidth: 2,
      },
      { type: "text", x: 246, y: 112, text: "X", fontSize: 16 },
      { type: "text", x: 114, y: -24, text: "Y", fontSize: 16 },
      { type: "text", x: 126, y: 124, text: "O (0,0)", fontSize: 13 },
    ]),
    makeItem("mcraft_lib_cycle", "4-Step Process Cycle", [
      {
        type: "rectangle",
        id: "cyc_1",
        x: 100,
        y: 0,
        width: 130,
        height: 50,
        backgroundColor: "#dcfce7",
        strokeColor: "#15803d",
        fillStyle: "solid",
        label: { text: "1. Stage", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "cyc_2",
        x: 220,
        y: 90,
        width: 130,
        height: 50,
        backgroundColor: "#e0f2fe",
        strokeColor: "#0369a1",
        fillStyle: "solid",
        label: { text: "2. Stage", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "cyc_3",
        x: 100,
        y: 180,
        width: 130,
        height: 50,
        backgroundColor: "#fef3c7",
        strokeColor: "#b45309",
        fillStyle: "solid",
        label: { text: "3. Stage", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "cyc_4",
        x: -20,
        y: 90,
        width: 130,
        height: 50,
        backgroundColor: "#fce7f3",
        strokeColor: "#be185d",
        fillStyle: "solid",
        label: { text: "4. Stage", fontSize: 14 },
      },
      { type: "arrow", x: 0, y: 0, start: { id: "cyc_1" }, end: { id: "cyc_2" } },
      { type: "arrow", x: 0, y: 0, start: { id: "cyc_2" }, end: { id: "cyc_3" } },
      { type: "arrow", x: 0, y: 0, start: { id: "cyc_3" }, end: { id: "cyc_4" } },
      { type: "arrow", x: 0, y: 0, start: { id: "cyc_4" }, end: { id: "cyc_1" } },
    ]),
    makeItem("mcraft_lib_timeline", "History / Polity Timeline Strip", [
      {
        type: "rectangle",
        id: "tl_1",
        x: 0,
        y: 0,
        width: 120,
        height: 56,
        backgroundColor: "#fef3c7",
        strokeColor: "#92400e",
        fillStyle: "solid",
        label: { text: "Event 1", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "tl_2",
        x: 160,
        y: 0,
        width: 120,
        height: 56,
        backgroundColor: "#fed7aa",
        strokeColor: "#9a3412",
        fillStyle: "solid",
        label: { text: "Event 2", fontSize: 14 },
      },
      {
        type: "rectangle",
        id: "tl_3",
        x: 320,
        y: 0,
        width: 120,
        height: 56,
        backgroundColor: "#fecaca",
        strokeColor: "#991b1b",
        fillStyle: "solid",
        label: { text: "Event 3", fontSize: 14 },
      },
      { type: "arrow", x: 0, y: 0, start: { id: "tl_1" }, end: { id: "tl_2" } },
      { type: "arrow", x: 0, y: 0, start: { id: "tl_2" }, end: { id: "tl_3" } },
    ]),
  ];
}

import { buildAllStemDiagramLibrary } from "./stemDiagramLibrary";

export async function loadOrSeedCurriculumLibrary(): Promise<McraftLibraryItem[]> {
  const stemDefaults = buildAllStemDiagramLibrary();
  try {
    const rustItems = (await tauriApi.getOrSeedMindmapLibrary()) as McraftLibraryItem[];
    if (Array.isArray(rustItems) && rustItems.length > 0) {
      const existingIds = new Set(rustItems.map((it) => it.id));
      const missingStem = stemDefaults.filter((it) => !existingIds.has(it.id));
      if (missingStem.length > 0) {
        return [...rustItems, ...missingStem];
      }
      return rustItems;
    }
  } catch {
    // Fall back to local defaults in non-Tauri preview
  }
  const defaults = [...buildDefaultIndianCurriculumLibrary(), ...stemDefaults];
  try {
    await tauriApi.setAppSetting(MINDMAP_LIBRARY_SETTING_KEY, defaults);
  } catch {
    // Non-fatal in preview mode
  }
  return defaults;
}
