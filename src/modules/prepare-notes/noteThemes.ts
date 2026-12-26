export type EditorThemeId =
  | "mcraft"
  | "warm-paper"
  | "dark-studio"
  | "sepia-classic"
  | "nordic-slate";

export interface EditorThemePalette {
  id: EditorThemeId;
  label: string;
  canvasBg: string;
  paneBg: string;
  sidebarBg: string;
  text: string;
  muted: string;
  border: string;
  accent: string;
  accentSoft: string;
  isDark: boolean;
}

export const EDITOR_THEMES: Record<EditorThemeId, EditorThemePalette> = {
  mcraft: {
    id: "mcraft",
    label: "MCraft (Match App)",
    canvasBg: "var(--bg-canvas)",
    paneBg: "var(--bg-surface)",
    sidebarBg: "var(--bg-sidebar)",
    text: "var(--text-primary)",
    muted: "var(--text-muted)",
    border: "var(--border-default)",
    accent: "var(--accent-primary)",
    accentSoft: "var(--bg-active)",
    isDark: false,
  },
  "warm-paper": {
    id: "warm-paper",
    label: "Warm Paper",
    canvasBg: "#FAF8F5",
    paneBg: "#FFFFFF",
    sidebarBg: "#F3EFE9",
    text: "#27241D",
    muted: "#706A5E",
    border: "#E3DDD2",
    accent: "#C45630",
    accentSoft: "#F6E5DD",
    isDark: false,
  },
  "dark-studio": {
    id: "dark-studio",
    label: "Dark Studio",
    canvasBg: "#1C1E22",
    paneBg: "#23262B",
    sidebarBg: "#17191D",
    text: "#E6E8EC",
    muted: "#9BA1AD",
    border: "#343841",
    accent: "#E09856",
    accentSoft: "#3A2E22",
    isDark: true,
  },
  "sepia-classic": {
    id: "sepia-classic",
    label: "Sepia Classic",
    canvasBg: "#F5ECD8",
    paneBg: "#FBF5E8",
    sidebarBg: "#ECE1CA",
    text: "#3C3022",
    muted: "#7A6A55",
    border: "#DCCDB2",
    accent: "#9E4735",
    accentSoft: "#EAD4C8",
    isDark: false,
  },
  "nordic-slate": {
    id: "nordic-slate",
    label: "Nordic Slate",
    canvasBg: "#242933",
    paneBg: "#2E3440",
    sidebarBg: "#1F242D",
    text: "#ECEFF4",
    muted: "#A3B1C6",
    border: "#3B4252",
    accent: "#88C0D0",
    accentSoft: "#2D424D",
    isDark: true,
  },
};

export const EDITOR_THEME_LIST: EditorThemePalette[] = Object.values(EDITOR_THEMES);

export interface EditorTypographySettings {
  themeId: EditorThemeId;
  fontSize: number; // 12-24
  columnWidth: number; // 520-960
  lineSpacing: number; // 1.2-2.0
  previewLines: number; // 1-6
  monospace: boolean;
  typewriterMode: boolean;
  focusDim: "off" | "line" | "paragraph";
  showToolbar: boolean;
}

export const DEFAULT_EDITOR_TYPOGRAPHY: EditorTypographySettings = {
  themeId: "mcraft",
  fontSize: 16,
  columnWidth: 720,
  lineSpacing: 1.55,
  previewLines: 2,
  monospace: false,
  typewriterMode: false,
  focusDim: "off",
  showToolbar: false,
};

const PREFS_KEY = "mcraft.prepareNotes.prefs.v2";

export function loadEditorTypography(): EditorTypographySettings {
  try {
    const raw = window.localStorage.getItem(PREFS_KEY);
    if (!raw) return DEFAULT_EDITOR_TYPOGRAPHY;
    const parsed = JSON.parse(raw) as Partial<EditorTypographySettings>;
    return { ...DEFAULT_EDITOR_TYPOGRAPHY, ...parsed };
  } catch {
    return DEFAULT_EDITOR_TYPOGRAPHY;
  }
}

export function saveEditorTypography(prefs: EditorTypographySettings): void {
  try {
    window.localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {
    // ignore quota errors
  }
}

export const ACCENT_DOT_COLORS: Record<string, string> = {
  neutral: "#94A3B8",
  rose: "#E11D48",
  sage: "#10B981",
  amber: "#D97706",
  slate: "#475569",
};

export const WORKSPACE_TEMPLATES = [
  { id: "blank", label: "Blank Workspace", desc: "Start clean with no preset folders." },
  { id: "curriculum", label: "Curriculum Unit", desc: "Chapters, Reference, Worksheets." },
  { id: "lessons", label: "Lesson Series", desc: "Lectures & Activities." },
  { id: "research", label: "Research & Lab Paper", desc: "Sections & Citations & Notes." },
  { id: "handbook", label: "Revision Handbook", desc: "Published & Drafts." },
];
