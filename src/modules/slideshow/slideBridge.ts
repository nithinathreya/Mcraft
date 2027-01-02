import type { SlideDeckPayload, SlideDeckRecord, SlideEngineCommandSpec } from "@/lib/types";

export interface SlideThemeOption {
  id: string;
  label: string;
  bg: string;
  accent: string;
  fg: string;
}

export const SLIDE_THEMES: SlideThemeOption[] = [
  { id: "deckcraft", label: "MCraft Classic", bg: "#FFFFFF", accent: "#2563EB", fg: "#0F172A" },
  { id: "harbor", label: "Harbor", bg: "#F0F6FA", accent: "#0E7490", fg: "#0F2942" },
  { id: "ember", label: "Ember", bg: "#FFF7ED", accent: "#EA580C", fg: "#431407" },
  { id: "meadow", label: "Meadow", bg: "#F0FDF4", accent: "#15803D", fg: "#14532D" },
  { id: "nocturne", label: "Nocturne", bg: "#0F172A", accent: "#38BDF8", fg: "#F8FAFC" },
  { id: "paper", label: "Daylight Paper", bg: "#FAF8F4", accent: "#B45309", fg: "#1C1917" },
  { id: "coral reef", label: "Coral Reef", bg: "#FFF1F2", accent: "#E11D48", fg: "#4C0519" },
  { id: "slate", label: "Chalkboard Slate", bg: "#1E293B", accent: "#60A5FA", fg: "#F1F5F9" },
];

export interface StarterDeckOption {
  id: string;
  label: string;
  description: string;
  badge: string;
  defaultTheme: string;
}

export const STARTER_DECKS: StarterDeckOption[] = [
  {
    id: "ncert_lesson",
    label: "NCERT Chapter Lesson",
    description: "Objectives, concepts, Think-Pair-Share & homework",
    badge: "Classroom",
    defaultTheme: "deckcraft",
  },
  {
    id: "science_lab",
    label: "Science Lab Practical",
    description: "Aim, apparatus, procedure, observations & viva",
    badge: "Classroom",
    defaultTheme: "harbor",
  },
  {
    id: "board_revision",
    label: "Board Exam Revision",
    description: "CBSE blueprint weightage, formulas & PYQs",
    badge: "Classroom",
    defaultTheme: "ember",
  },
  {
    id: "briefing",
    label: "Briefing",
    description: "Clean executive overview & key points",
    badge: "Starter",
    defaultTheme: "slate",
  },
  {
    id: "lesson",
    label: "Lesson",
    description: "Structured teaching flow with prompts",
    badge: "Starter",
    defaultTheme: "meadow",
  },
  {
    id: "pitch",
    label: "Pitch",
    description: "Bold visual narrative & metrics",
    badge: "Starter",
    defaultTheme: "nocturne",
  },
  {
    id: "field_notes",
    label: "Field Notes",
    description: "Journal-style layout for observations",
    badge: "Starter",
    defaultTheme: "paper",
  },
  {
    id: "quarterly",
    label: "Quarterly",
    description: "Academic term review & milestones",
    badge: "Starter",
    defaultTheme: "harbor",
  },
  {
    id: "evening_talk",
    label: "Evening Talk",
    description: "Minimal keynote presentation style",
    badge: "Starter",
    defaultTheme: "coral reef",
  },
];

export const QUICK_LAYOUTS = [
  { id: "title", label: "Title" },
  { id: "titleAndContent", label: "Title & Content" },
  { id: "sectionHeader", label: "Section Header" },
  { id: "twoContent", label: "Two Content" },
  { id: "comparison", label: "Comparison" },
  { id: "titleOnly", label: "Title Only" },
  { id: "blank", label: "Blank" },
  { id: "contentWithCaption", label: "Content + Caption" },
  { id: "pictureWithCaption", label: "Picture + Caption" },
];

export const QUICK_TRANSITIONS = [
  { id: "none", label: "None" },
  { id: "fade", label: "Fade" },
  { id: "morph", label: "Morph (Objects)" },
  { id: "push", label: "Push" },
  { id: "wipe", label: "Wipe" },
  { id: "split", label: "Split" },
  { id: "reveal", label: "Reveal" },
  { id: "cover", label: "Cover" },
  { id: "flash", label: "Flash" },
  { id: "dissolve", label: "Dissolve" },
  { id: "zoom", label: "Zoom" },
  { id: "cube", label: "Cube" },
];

export const QUICK_ANIMATIONS = [
  { effect: "fade", class: "entrance", label: "Fade In" },
  { effect: "fly", class: "entrance", label: "Fly In" },
  { effect: "zoom", class: "entrance", label: "Zoom In" },
  { effect: "wipe", class: "entrance", label: "Wipe In" },
  { effect: "appear", class: "entrance", label: "Appear" },
  { effect: "pulse", class: "emphasis", label: "Pulse" },
  { effect: "spin", class: "emphasis", label: "Spin" },
  { effect: "fadeOut", class: "exit", label: "Fade Out" },
  { effect: "lines", class: "path", label: "Motion Line" },
];

export const QUICK_SHAPES = [
  { preset: "rect", label: "Rectangle" },
  { preset: "roundRect", label: "Rounded Rect" },
  { preset: "ellipse", label: "Circle / Oval" },
  { preset: "triangle", label: "Triangle" },
  { preset: "diamond", label: "Diamond" },
  { preset: "rightArrow", label: "Arrow" },
  { preset: "star5", label: "5-Point Star" },
  { preset: "cloud", label: "Cloud" },
  { preset: "hexagon", label: "Hexagon" },
];

export const QUICK_CHARTS = [
  { type: "columnClustered", label: "Column" },
  { type: "barClustered", label: "Bar" },
  { type: "line", label: "Line" },
  { type: "pie", label: "Pie" },
  { type: "doughnut", label: "Doughnut" },
  { type: "area", label: "Area" },
  { type: "scatter", label: "Scatter" },
  { type: "radar", label: "Radar" },
  { type: "waterfall", label: "Waterfall" },
  { type: "treemap", label: "Treemap" },
  { type: "histogram", label: "Histogram" },
  { type: "funnel", label: "Funnel" },
];

export interface SlideHostApi {
  request: (method: string, params?: Record<string, unknown>) => Promise<unknown>;
  execute: (command: string, params?: Record<string, unknown>) => Promise<unknown>;
  commands: () => Promise<SlideEngineCommandSpec[]>;
  docInspect: () => Promise<Record<string, unknown>>;
  uiInspect: () => Promise<Record<string, unknown>>;
  screenshot: () => Promise<unknown>;
}

/**
 * Rasterizes an SVG string or Blob (or falls back for HEIC images) to a crisp 2x PNG byte array
 * before calling `insert.picture` (upstream DeckCraft v0.20.0 does not decode raw SVG/HEIC).
 */
export async function rasterizeImageToPngBytes(
  fileOrBlob: Blob,
  scale = 2
): Promise<{ pngBytes: Uint8Array; width: number; height: number }> {
  const url = URL.createObjectURL(fileOrBlob);
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const el = new Image();
      el.onload = () => resolve(el);
      el.onerror = () =>
        reject(
          new Error(
            "Unable to decode this image format (HEIC may require PNG/JPEG conversion on this platform)."
          )
        );
      el.src = url;
    });
    const width = Math.max(1, Math.round((img.naturalWidth || 800) * scale));
    const height = Math.max(1, Math.round((img.naturalHeight || 600) * scale));
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("Canvas 2D context unavailable");
    ctx.clearRect(0, 0, width, height);
    ctx.drawImage(img, 0, 0, width, height);
    const pngBlob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((b) => (b ? resolve(b) : reject(new Error("PNG encoding failed"))), "image/png");
    });
    const buf = await pngBlob.arrayBuffer();
    return { pngBytes: new Uint8Array(buf), width, height };
  } finally {
    URL.revokeObjectURL(url);
  }
}

export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

export interface InspectedShape {
  id: number;
  box: [number, number, number, number];
  kind: string;
  name?: string;
  placeholder?: string;
  preset?: string;
  fill?: string;
  rotation?: number;
  text?: string;
}

export interface InspectedSlide {
  index: number;
  id?: string | number;
  title?: string;
  layout?: string;
  shapes?: number;
  notes?: string;
  transition?: string;
}

export interface InspectedDeck {
  slides: InspectedSlide[];
  sections?: Array<{ name?: string; title?: string } | string>;
  slideSize?: [number, number] | { width?: number; height?: number };
  theme?: { name?: string } | string;
}

export interface SlideSyncEvent {
  deckId: string;
  slideIndex: number;
  h?: number;
  v?: number;
  fragment?: number;
  totalSlides: number;
  title: string;
  notes: string;
  blackout?: "none" | "black" | "white";
}

// =========================================================================
// Native Rust Reveal.js-Inspired Slide IR Types
// =========================================================================

export interface ChartSeriesSpec {
  name: string;
  values: number[];
  color?: string | null;
}

export interface ChartDataSpec {
  chart_type: string;
  title: string;
  categories: string[];
  series: ChartSeriesSpec[];
}

export interface SlideElement {
  id: string;
  kind: "textbox" | "shape" | "table" | "code" | "math" | "chart" | "picture" | "jsxgraph" | string;
  rect: [number, number, number, number];
  z_index: number;
  text?: string | null;
  font_size?: number | null;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  align: "left" | "center" | "right" | string;
  text_color?: string | null;
  fill_color?: string | null;
  stroke_color?: string | null;
  shape_preset?: string | null;
  table_cells?: string[][] | null;
  chart_data?: ChartDataSpec | null;
  code_lang?: string | null;
  code_line_steps?: string[] | null;
  image_relpath?: string | null;
  rotation_deg?: number | null;
  opacity?: number | null;
  deckcraft_shape_id?: number | null;
  fragment_order?: number | null;
  fragment_effect?: "fade-in" | "fade-up" | "highlight" | "strike" | "grow" | string | null;
  auto_animate_id?: string | null;
  jsxgraph_spec?: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec | null;
  jsxgraph_fallback_svg?: string | null;
}

export interface SlideNode {
  id: string;
  title: string;
  layout: string;
  transition?: string | null;
  auto_animate: boolean;
  background_color?: string | null;
  background_image_relpath?: string | null;
  background_opacity?: number | null;
  notes: string;
  auto_slide_ms?: number | null;
  baked_preview_relpath?: string | null;
  elements: SlideElement[];
}

export interface SlideColumn {
  id: string;
  slides: SlideNode[];
}

export interface SlideDeckIr {
  schema_version: number;
  title: string;
  theme_id: string;
  aspect_ratio: string;
  default_transition: string;
  auto_slide_ms: number;
  columns: SlideColumn[];
}

export interface SlideIrEnvelope {
  ir: SlideDeckIr;
  can_undo: boolean;
  can_redo: boolean;
}

export interface SlideMetaPatch {
  title?: string;
  notes?: string;
  transition?: string;
  auto_animate?: boolean;
  background_color?: string;
  background_image_relpath?: string;
  background_opacity?: number;
  auto_slide_ms?: number;
  layout?: string;
  theme_id?: string;
}

export interface AutoAnimatePair {
  from_id: string;
  to_id: string;
  dx: number;
  dy: number;
  scale_x: number;
  scale_y: number;
  from_rect: [number, number, number, number];
  to_rect: [number, number, number, number];
}

export function getSlideThemeById(themeId?: string): SlideThemeOption {
  const key = (themeId ?? "deckcraft").trim().toLowerCase().replace("_", " ");
  return SLIDE_THEMES.find((t) => t.id === key) ?? SLIDE_THEMES[0];
}

export function getMaxFragmentStep(slide?: SlideNode | null): number {
  if (!slide) return 0;
  let max = 0;
  for (const el of slide.elements) {
    if (el.fragment_order && el.fragment_order > max) max = el.fragment_order;
    if (el.kind === "code" && el.code_line_steps && el.code_line_steps.length > max) {
      max = el.code_line_steps.length;
    }
  }
  return max;
}

export function flattenIrSlides(
  ir?: SlideDeckIr | null
): Array<{ h: number; v: number; slide: SlideNode }> {
  if (!ir) return [];
  const out: Array<{ h: number; v: number; slide: SlideNode }> = [];
  ir.columns.forEach((col, h) => {
    col.slides.forEach((slide, v) => {
      out.push({ h, v, slide });
    });
  });
  return out;
}

export function irToMarkdownDraft(ir?: SlideDeckIr | null): string {
  if (!ir) return "";
  return ir.columns
    .map((col) =>
      col.slides
        .map((sl) => {
          const lines: string[] = [];
          if (sl.title) lines.push(`# ${sl.title}`);
          for (const el of sl.elements) {
            if (el.kind === "code") {
              const step = el.code_line_steps?.length ? ` [${el.code_line_steps.join("|")}]` : "";
              lines.push(`\`\`\`${el.code_lang ?? ""}${step}\n${el.text ?? ""}\n\`\`\``);
            } else if (el.kind === "math") {
              lines.push(el.text ?? "");
            } else if (el.kind === "table" && el.table_cells?.length) {
              const [header, ...body] = el.table_cells;
              const hdr = `| ${header.join(" | ")} |`;
              const sep = `| ${header.map(() => "---").join(" | ")} |`;
              const rows = body.map((r) => `| ${r.join(" | ")} |`);
              lines.push([hdr, sep, ...rows].join("\n"));
            } else if (el.kind === "picture" && el.image_relpath) {
              lines.push(`<!-- mcraft:picture ${el.image_relpath} -->`);
            } else if (el.kind === "chart" && el.chart_data) {
              lines.push(`<!-- mcraft:chart ${JSON.stringify(el.chart_data)} -->`);
            } else if (el.kind === "jsxgraph" && el.jsxgraph_spec) {
              lines.push(`<!-- mcraft:jsxgraph ${JSON.stringify(el.jsxgraph_spec)} -->`);
            } else if (el.text && el.text.trim() !== sl.title.trim()) {
              const frag = el.fragment_order ? ' <!-- .element: class="fragment" -->' : "";
              lines.push(`${el.text}${frag}`);
            }
          }
          if (sl.notes.trim()) lines.push(`\nNote: ${sl.notes.trim()}`);
          return lines.join("\n\n");
        })
        .join("\n\n--\n\n")
    )
    .join("\n\n---\n\n");
}

export function getDeckTitle(deck: SlideDeckRecord | null): string {
  return deck?.payload.title ?? "Untitled Presentation";
}

/**
 * Extracts a readable message from Tauri serialized AppError objects (`{ code, message }`),
 * JS Errors, or raw strings instead of showing `[object Object]`.
 */
export function formatSlideError(err: unknown): string {
  if (err instanceof Error) return err.message;
  if (typeof err === "string") return err;
  if (typeof err === "object" && err !== null && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  return String(err);
}

export function createDefaultPayload(
  title: string,
  classId: string,
  subjectCode: string
): SlideDeckPayload {
  return {
    title,
    class_id: classId,
    subject_code: subjectCode,
    theme_id: "deckcraft",
    aspect_ratio: "16:9",
    slide_count: 1,
    sections: [],
    custom_shows: [],
    linked_question_ids: [],
    deck_rel_path: "",
    tags: [],
  };
}
