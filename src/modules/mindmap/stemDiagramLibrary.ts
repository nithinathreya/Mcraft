import { convertToExcalidrawElements } from "@excalidraw/excalidraw";
import type { McraftLibraryItem } from "./indianCurriculumLibrary";

export type StemLibrarySubject = "math" | "chemistry" | "biology" | "all";

function makeStemItem(
  id: string,
  name: string,
  skeletons: Record<string, unknown>[],
  customDataByIndex?: Record<number, Record<string, unknown>>
): McraftLibraryItem {
  let elements: unknown[] = [];
  try {
    const built = convertToExcalidrawElements(
      skeletons as Parameters<typeof convertToExcalidrawElements>[0]
    ) as unknown as Array<Record<string, unknown>>;
    elements = built.map((el, idx) => {
      const cd = customDataByIndex?.[idx];
      if (!cd) return el;
      return {
        ...el,
        customData: { ...(el.customData as Record<string, unknown> | undefined), ...cd },
      };
    });
  } catch {
    elements = [];
  }
  return {
    id,
    status: "published",
    name,
    created: 1735500000000,
    elements,
  };
}

/** Math Geometry, Graphs, Mensuration Solids & Number Line stencils (Classes 4-12). */
export function buildMathGeometryLibrary(): McraftLibraryItem[] {
  return [
    makeStemItem("mcraft_stem_right_tri", "Right Triangle (ABC, 90°)", [
      { type: "line", x: 40, y: 20, width: 0, height: 140, points: [[0, 0], [0, 140]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 40, y: 160, width: 180, height: 0, points: [[0, 0], [180, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 40, y: 20, width: 180, height: 140, points: [[0, 0], [180, 140]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "rectangle", x: 40, y: 144, width: 16, height: 16, strokeColor: "#0f172a", strokeWidth: 1.5, backgroundColor: "transparent" },
      { type: "text", x: 20, y: 8, text: "A", fontSize: 16 },
      { type: "text", x: 20, y: 158, text: "B", fontSize: 16 },
      { type: "text", x: 226, y: 158, text: "C", fontSize: 16 },
    ]),
    makeStemItem("mcraft_stem_parallel_transversal", "Parallel Lines + Transversal", [
      { type: "arrow", x: 0, y: 40, width: 220, height: 0, points: [[0, 0], [220, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "arrow", x: 0, y: 120, width: 220, height: 0, points: [[0, 0], [220, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "arrow", x: 60, y: 160, width: 100, height: 150, points: [[0, 0], [100, -150]], strokeColor: "#1B5E4B", strokeWidth: 2 },
      { type: "text", x: 228, y: 30, text: "l", fontSize: 15 },
      { type: "text", x: 228, y: 110, text: "m", fontSize: 15 },
      { type: "text", x: 162, y: 4, text: "t", fontSize: 15 },
      { type: "text", x: 104, y: 50, text: "x", fontSize: 14 },
      { type: "text", x: 78, y: 98, text: "y", fontSize: 14 },
    ]),
    makeStemItem("mcraft_stem_circle_tangent", "Circle + Tangent + Radius", [
      { type: "ellipse", x: 20, y: 20, width: 140, height: 140, strokeColor: "#0f172a", strokeWidth: 2, backgroundColor: "#f8fafc", fillStyle: "solid" },
      { type: "line", x: 90, y: 90, width: 70, height: 0, points: [[0, 0], [70, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 160, y: 0, width: 0, height: 180, points: [[0, 0], [0, 180]], strokeColor: "#b91c1c", strokeWidth: 2 },
      { type: "rectangle", x: 148, y: 90, width: 12, height: 12, strokeColor: "#0f172a", strokeWidth: 1.5, backgroundColor: "transparent" },
      { type: "text", x: 72, y: 80, text: "O", fontSize: 15 },
      { type: "text", x: 168, y: 80, text: "T", fontSize: 15 },
      { type: "text", x: 168, y: 166, text: "P", fontSize: 15 },
    ]),
    makeStemItem("mcraft_stem_isosceles", "Isosceles Triangle (Equal Ticks)", [
      { type: "line", x: 100, y: 10, width: 90, height: 150, points: [[0, 0], [-90, 150]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 100, y: 10, width: 90, height: 150, points: [[0, 0], [90, 150]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 10, y: 160, width: 180, height: 0, points: [[0, 0], [180, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 48, y: 82, width: 14, height: 8, points: [[0, 0], [14, 8]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 138, y: 82, width: 14, height: 8, points: [[0, 8], [14, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "text", x: 94, y: -14, text: "A", fontSize: 15 },
      { type: "text", x: -8, y: 158, text: "B", fontSize: 15 },
      { type: "text", x: 196, y: 158, text: "C", fontSize: 15 },
    ]),
    makeStemItem("mcraft_stem_cylinder", "3D Cylinder (r, h)", [
      { type: "ellipse", x: 20, y: 0, width: 110, height: 32, strokeColor: "#0f172a", backgroundColor: "#e0f2fe", fillStyle: "solid" },
      { type: "line", x: 20, y: 16, width: 0, height: 120, points: [[0, 0], [0, 120]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 130, y: 16, width: 0, height: 120, points: [[0, 0], [0, 120]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "ellipse", x: 20, y: 120, width: 110, height: 32, strokeColor: "#0f172a", backgroundColor: "transparent", strokeStyle: "dashed" },
      { type: "line", x: 75, y: 16, width: 55, height: 0, points: [[0, 0], [55, 0]], strokeColor: "#1B5E4B", strokeWidth: 1.5, strokeStyle: "dashed" },
      { type: "text", x: 98, y: -6, text: "r", fontSize: 14 },
      { type: "text", x: 138, y: 70, text: "h", fontSize: 14 },
    ]),
    makeStemItem("mcraft_stem_cone", "3D Right Circular Cone (r, h, l)", [
      { type: "ellipse", x: 20, y: 120, width: 120, height: 34, strokeColor: "#0f172a", backgroundColor: "#e0f2fe", fillStyle: "solid" },
      { type: "line", x: 80, y: 0, width: 60, height: 136, points: [[0, 0], [-60, 136]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 80, y: 0, width: 60, height: 136, points: [[0, 0], [60, 136]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 80, y: 0, width: 0, height: 136, points: [[0, 0], [0, 136]], strokeColor: "#1B5E4B", strokeStyle: "dashed" },
      { type: "text", x: 64, y: 68, text: "h", fontSize: 14 },
      { type: "text", x: 106, y: 126, text: "r", fontSize: 14 },
      { type: "text", x: 120, y: 60, text: "l", fontSize: 14 },
    ]),
    makeStemItem("mcraft_stem_number_line", "Number Line (-3 to +3)", [
      { type: "arrow", x: 0, y: 20, width: 260, height: 0, points: [[0, 0], [260, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      ...[-3, -2, -1, 0, 1, 2, 3].flatMap((n, i) => [
        { type: "line", x: 25 + i * 35, y: 14, width: 0, height: 12, points: [[0, 0], [0, 12]], strokeColor: "#0f172a" },
        { type: "text", x: 19 + i * 35, y: 30, text: String(n), fontSize: 12 },
      ]),
    ]),
  ];
}

/** Chemistry Organic Rings, Bonds, Reactions, Apparatus & Bohr Model stencils (Classes 9-12). */
export function buildChemistryLibrary(): McraftLibraryItem[] {
  return [
    makeStemItem("mcraft_stem_benzene_res", "Benzene Ring (Resonance)", [
      { type: "line", x: 0, y: 0, width: 104, height: 120, points: [[52, 0], [104, 30], [104, 90], [52, 120], [0, 90], [0, 30], [52, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "ellipse", x: 20, y: 28, width: 64, height: 64, strokeColor: "#0f172a", strokeWidth: 2, backgroundColor: "transparent" },
    ]),
    makeStemItem("mcraft_stem_benzene_kekule", "Benzene Ring (Kekulé)", [
      { type: "line", x: 0, y: 0, width: 104, height: 120, points: [[52, 0], [104, 30], [104, 90], [52, 120], [0, 90], [0, 30], [52, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 52, y: 10, width: 42, height: 24, points: [[0, 0], [42, 24]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 94, y: 84, width: 42, height: 24, points: [[0, 0], [-42, 24]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "line", x: 10, y: 36, width: 0, height: 48, points: [[0, 0], [0, 48]], strokeColor: "#0f172a", strokeWidth: 2 },
    ]),
    makeStemItem("mcraft_stem_rxn_arrow", "Reaction Arrow (Δ / Catalyst)", [
      { type: "arrow", x: 0, y: 28, width: 180, height: 0, points: [[0, 0], [180, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "text", x: 36, y: 2, text: "Δ / Catalyst", fontSize: 13 },
      { type: "text", x: 46, y: 36, text: "Reagent", fontSize: 13 },
    ]),
    makeStemItem("mcraft_stem_eq_arrows", "Reversible Equilibrium (⇌)", [
      { type: "arrow", x: 0, y: 10, width: 130, height: 0, points: [[0, 0], [130, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
      { type: "arrow", x: 130, y: 26, width: 130, height: 0, points: [[0, 0], [-130, 0]], strokeColor: "#0f172a", strokeWidth: 2 },
    ]),
    makeStemItem("mcraft_stem_func_groups", "Functional Group Badges", [
      { type: "rectangle", x: 0, y: 0, width: 64, height: 34, backgroundColor: "#e0f2fe", strokeColor: "#0369a1", fillStyle: "solid", label: { text: "-OH", fontSize: 14 } },
      { type: "rectangle", x: 74, y: 0, width: 78, height: 34, backgroundColor: "#fef3c7", strokeColor: "#b45309", fillStyle: "solid", label: { text: "-COOH", fontSize: 14 } },
      { type: "rectangle", x: 162, y: 0, width: 68, height: 34, backgroundColor: "#fce7f3", strokeColor: "#be185d", fillStyle: "solid", label: { text: "-NH₂", fontSize: 14 } },
      { type: "rectangle", x: 240, y: 0, width: 68, height: 34, backgroundColor: "#fee2e2", strokeColor: "#b91c1c", fillStyle: "solid", label: { text: "-NO₂", fontSize: 14 } },
    ]),
    makeStemItem("mcraft_stem_beaker", "Lab Beaker + Liquid", [
      { type: "line", x: 10, y: 0, width: 84, height: 110, points: [[0, 0], [0, 110], [84, 110], [84, 0]], strokeColor: "#0f172a", strokeWidth: 2.5 },
      { type: "rectangle", x: 12, y: 48, width: 80, height: 60, backgroundColor: "#bae6fd", strokeColor: "#0284c7", fillStyle: "solid", opacity: 75 },
    ]),
    makeStemItem("mcraft_stem_daniell_cell", "Electrolysis / Daniell Cell", [
      { type: "rectangle", x: 0, y: 60, width: 100, height: 90, backgroundColor: "#e0f2fe", strokeColor: "#0369a1", fillStyle: "solid", label: { text: "ZnSO₄", fontSize: 12 } },
      { type: "rectangle", x: 150, y: 60, width: 100, height: 90, backgroundColor: "#dbeafe", strokeColor: "#1d4ed8", fillStyle: "solid", label: { text: "CuSO₄", fontSize: 12 } },
      { type: "rectangle", x: 20, y: 42, width: 14, height: 86, backgroundColor: "#cbd5e1", strokeColor: "#0f172a", fillStyle: "solid" },
      { type: "rectangle", x: 216, y: 42, width: 14, height: 86, backgroundColor: "#fdba74", strokeColor: "#9a3412", fillStyle: "solid" },
      { type: "line", x: 75, y: 40, width: 100, height: 55, points: [[0, 55], [0, 0], [100, 0], [100, 55]], strokeColor: "#475569", strokeWidth: 6 },
      { type: "arrow", x: 27, y: 12, width: 196, height: 30, points: [[0, 30], [0, 0], [196, 0], [196, 30]], strokeColor: "#059669", strokeWidth: 2 },
      { type: "text", x: 4, y: 156, text: "Anode (-)", fontSize: 12 },
      { type: "text", x: 190, y: 156, text: "Cathode (+)", fontSize: 12 },
      { type: "text", x: 96, y: -12, text: "e⁻ flow", fontSize: 12, strokeColor: "#059669" },
    ], {
      8: { mcraftRole: "answer_only" },
    }),
    makeStemItem("mcraft_stem_bohr_shells", "Bohr Atomic Shells (K, L, M)", [
      { type: "ellipse", x: 10, y: 10, width: 180, height: 180, strokeColor: "#475569", strokeStyle: "dashed", backgroundColor: "transparent" },
      { type: "ellipse", x: 40, y: 40, width: 120, height: 120, strokeColor: "#334155", strokeStyle: "dashed", backgroundColor: "transparent" },
      { type: "ellipse", x: 70, y: 70, width: 60, height: 60, strokeColor: "#0f172a", strokeStyle: "dashed", backgroundColor: "transparent" },
      { type: "ellipse", x: 86, y: 86, width: 28, height: 28, backgroundColor: "#fecaca", strokeColor: "#b91c1c", fillStyle: "solid", label: { text: "p⁺", fontSize: 12 } },
      { type: "text", x: 96, y: 48, text: "K", fontSize: 12 },
      { type: "text", x: 96, y: 18, text: "L", fontSize: 12 },
      { type: "text", x: 96, y: -12, text: "M", fontSize: 12 },
    ]),
  ];
}

/** Biology Exam Callout Pins & Schematic Organelle/Anatomy stencils (Classes 6-12). */
export function buildBiologyLibrary(): McraftLibraryItem[] {
  return [
    makeStemItem("mcraft_stem_callout_pin", "Exam Callout Pin (A — Masked)", [
      { type: "arrow", x: 0, y: 14, width: 84, height: 0, points: [[0, 0], [84, 0]], strokeColor: "#1B5E4B", strokeWidth: 2 },
      { type: "text", x: 90, y: 4, text: "Guard cell", fontSize: 14, strokeColor: "#0f172a" },
    ], {
      1: { mcraftRole: "callout_label", pin: "A" },
    }),
    makeStemItem("mcraft_stem_plant_cell", "Plant Cell Schematic", [
      { type: "rectangle", x: 0, y: 0, width: 220, height: 150, backgroundColor: "#dcfce7", strokeColor: "#166534", strokeWidth: 3, fillStyle: "solid" },
      { type: "ellipse", x: 76, y: 28, width: 118, height: 92, backgroundColor: "#bae6fd", strokeColor: "#0284c7", fillStyle: "solid", label: { text: "Vacuole", fontSize: 12 } },
      { type: "ellipse", x: 20, y: 48, width: 42, height: 42, backgroundColor: "#fde68a", strokeColor: "#b45309", fillStyle: "solid", label: { text: "N", fontSize: 13 } },
      { type: "ellipse", x: 24, y: 110, width: 32, height: 18, backgroundColor: "#4ade80", strokeColor: "#15803d", fillStyle: "solid" },
    ]),
    makeStemItem("mcraft_stem_stomata", "Open Stomata Schematic", [
      { type: "ellipse", x: 0, y: 0, width: 76, height: 130, backgroundColor: "#86efac", strokeColor: "#166534", fillStyle: "solid", label: { text: "Guard", fontSize: 11 } },
      { type: "ellipse", x: 96, y: 0, width: 76, height: 130, backgroundColor: "#86efac", strokeColor: "#166534", fillStyle: "solid", label: { text: "Guard", fontSize: 11 } },
      { type: "ellipse", x: 72, y: 26, width: 28, height: 78, backgroundColor: "#ffffff", strokeColor: "#14532d", fillStyle: "solid" },
    ]),
    makeStemItem("mcraft_stem_reflex_arc", "Reflex Arc Flow", [
      { type: "rectangle", id: "ra_1", x: 0, y: 20, width: 96, height: 46, backgroundColor: "#fef3c7", strokeColor: "#b45309", fillStyle: "solid", label: { text: "Receptor", fontSize: 12 } },
      { type: "ellipse", id: "ra_2", x: 132, y: 0, width: 100, height: 86, backgroundColor: "#e2e8f0", strokeColor: "#475569", fillStyle: "solid", label: { text: "Spinal\nCord", fontSize: 12 } },
      { type: "rectangle", id: "ra_3", x: 268, y: 20, width: 96, height: 46, backgroundColor: "#fee2e2", strokeColor: "#b91c1c", fillStyle: "solid", label: { text: "Effector", fontSize: 12 } },
      { type: "arrow", x: 0, y: 0, start: { id: "ra_1" }, end: { id: "ra_2" } },
      { type: "arrow", x: 0, y: 0, start: { id: "ra_2" }, end: { id: "ra_3" } },
    ]),
    makeStemItem("mcraft_stem_dna_unit", "DNA Transcription Unit", [
      { type: "line", x: 0, y: 20, width: 280, height: 0, points: [[0, 0], [280, 0]], strokeColor: "#0369a1", strokeWidth: 3 },
      { type: "line", x: 0, y: 80, width: 280, height: 0, points: [[0, 0], [280, 0]], strokeColor: "#b91c1c", strokeWidth: 3 },
      { type: "rectangle", x: 26, y: 10, width: 62, height: 80, backgroundColor: "#fef3c7", strokeColor: "#d97706", fillStyle: "solid", opacity: 80, label: { text: "Promoter", fontSize: 11 } },
      { type: "rectangle", x: 88, y: 10, width: 104, height: 80, backgroundColor: "#dcfce7", strokeColor: "#15803d", fillStyle: "solid", opacity: 80, label: { text: "Structural\nGene", fontSize: 11 } },
      { type: "rectangle", x: 192, y: 10, width: 62, height: 80, backgroundColor: "#fee2e2", strokeColor: "#dc2626", fillStyle: "solid", opacity: 80, label: { text: "Terminator", fontSize: 11 } },
    ]),
  ];
}

export function buildAllStemDiagramLibrary(): McraftLibraryItem[] {
  return [
    ...buildMathGeometryLibrary(),
    ...buildChemistryLibrary(),
    ...buildBiologyLibrary(),
  ];
}

export function getStemLibraryBySubject(subject: StemLibrarySubject): McraftLibraryItem[] {
  switch (subject) {
    case "math":
      return buildMathGeometryLibrary();
    case "chemistry":
      return buildChemistryLibrary();
    case "biology":
      return buildBiologyLibrary();
    default:
      return buildAllStemDiagramLibrary();
  }
}
