import { create } from "zustand";
import i18n, { applyLanguageDirection } from "@/i18n/config";
import type {
  ActiveUserSession,
  AppTransportMode,
  LanClientStatus,
  OrganizationProfile,
  SchoolLanHostStatus,
} from "@/lib/types";

export type EomsTabId =
  | "readiness"
  | "governance"
  | "support"
  | "operations"
  | "audit"
  | "improvement"
  | "programs";

export type ModuleId =
  | "dashboard"
  | "courses"
  | "attendance"
  | "timetable"
  | "calendar"
  | "staff-collab"
  | "study-plan"
  | "prepare-notes"
  | "mindmap"
  | "stem-lab"
  | "slideshow"
  | "ncert-hub"
  | "exam-prep"
  | "news-feed"
  | "tests"
  | "ocr-grading"
  | "reports"
  | "eoms"
  | "settings";

// Non-PII UI preferences cache (strictly zero student/teacher/grade data per DPDP 2023)
const UI_PREFS_STORAGE_KEY = "mcraft_ui_prefs_v1";

interface CachedUiPrefs {
  theme: "light" | "dark";
  language: string;
  sidebarCollapsed: boolean;
  activeClassId: string;
}

function readCachedUiPrefs(): CachedUiPrefs {
  const fallback: CachedUiPrefs = {
    theme: "light",
    language: "en",
    sidebarCollapsed: false,
    activeClassId: "",
  };
  if (typeof window === "undefined") return fallback;
  try {
    const raw = window.localStorage.getItem(UI_PREFS_STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<CachedUiPrefs>;
    return {
      theme: parsed.theme === "dark" ? "dark" : "light",
      language: typeof parsed.language === "string" && parsed.language ? parsed.language : "en",
      sidebarCollapsed: Boolean(parsed.sidebarCollapsed),
      activeClassId:
        typeof parsed.activeClassId === "string" && parsed.activeClassId
          ? parsed.activeClassId
          : "",
    };
  } catch {
    return fallback;
  }
}

function writeCachedUiPrefs(patch: Partial<CachedUiPrefs>) {
  if (typeof window === "undefined") return;
  try {
    const current = readCachedUiPrefs();
    window.localStorage.setItem(UI_PREFS_STORAGE_KEY, JSON.stringify({ ...current, ...patch }));
  } catch {
    // Ignore storage quota errors
  }
}

const initialPrefs = readCachedUiPrefs();
if (typeof document !== "undefined") {
  if (initialPrefs.theme === "dark") {
    document.documentElement.classList.add("dark");
  } else {
    document.documentElement.classList.remove("dark");
  }
  if (initialPrefs.language !== "en") {
    i18n.changeLanguage(initialPrefs.language);
  }
  applyLanguageDirection(initialPrefs.language);
}

interface AppStoreState {
  activeModule: ModuleId;
  setActiveModule: (m: ModuleId) => void;
  sidebarCollapsed: boolean;
  toggleSidebar: () => void;
  theme: "light" | "dark";
  toggleTheme: () => void;
  highContrast: boolean;
  toggleHighContrast: () => void;
  language: string;
  setLanguage: (code: string) => void;
  commandPaletteOpen: boolean;
  setCommandPaletteOpen: (open: boolean) => void;
  vaultUnlocked: boolean;
  setVaultUnlocked: (unlocked: boolean) => void;
  activeClassId: string;
  setActiveClassId: (id: string) => void;
  pendingTestExamId: string | null;
  setPendingTestExamId: (id: string | null) => void;
  eomsActiveTab: EomsTabId;
  setEomsActiveTab: (tab: EomsTabId) => void;
  // In-memory ONLY per DPDP Act 2023 (never persisted to localStorage)
  activeSession: ActiveUserSession | null;
  setActiveSession: (session: ActiveUserSession | null) => void;
  organizationProfile: OrganizationProfile | null;
  setOrganizationProfile: (org: OrganizationProfile | null) => void;
  setupCompleted: boolean;
  setSetupCompleted: (done: boolean) => void;
  needsLegacyMigration: boolean;
  setNeedsLegacyMigration: (needed: boolean) => void;
  requireProfileLoginOnLaunch: boolean;
  setRequireProfileLoginOnLaunch: (req: boolean) => void;
  // School LAN Wi-Fi Multi-Teacher state (in-memory ONLY — zero PII in localStorage)
  transportMode: AppTransportMode;
  setTransportMode: (mode: AppTransportMode) => void;
  lanHost: SchoolLanHostStatus | null;
  setLanHostStatus: (status: SchoolLanHostStatus | null) => void;
  lanClient: LanClientStatus | null;
  setLanClientStatus: (status: LanClientStatus | null) => void;
  lanSyncRevisions: Record<string, number>;
  bumpLanSyncRevision: (scope: string) => void;
  lanNotice: string | null;
  setLanNotice: (notice: string | null) => void;
  disconnectLanClient: (notice?: string | null) => void;
}

export const useAppStore = create<AppStoreState>((set) => ({
  activeModule: "dashboard",
  setActiveModule: (activeModule) => set({ activeModule }),
  sidebarCollapsed: initialPrefs.sidebarCollapsed,
  toggleSidebar: () =>
    set((s) => {
      const next = !s.sidebarCollapsed;
      writeCachedUiPrefs({ sidebarCollapsed: next });
      return { sidebarCollapsed: next };
    }),
  theme: initialPrefs.theme,
  toggleTheme: () =>
    set((s) => {
      const next = s.theme === "light" ? "dark" : "light";
      if (next === "dark") {
        document.documentElement.classList.add("dark");
      } else {
        document.documentElement.classList.remove("dark");
      }
      writeCachedUiPrefs({ theme: next });
      return { theme: next };
    }),
  highContrast: false,
  toggleHighContrast: () => set((s) => ({ highContrast: !s.highContrast })),
  language: initialPrefs.language,
  setLanguage: (code) => {
    i18n.changeLanguage(code);
    applyLanguageDirection(code);
    writeCachedUiPrefs({ language: code });
    set({ language: code });
  },
  commandPaletteOpen: false,
  setCommandPaletteOpen: (commandPaletteOpen) => set({ commandPaletteOpen }),
  vaultUnlocked: typeof window !== "undefined" && !("__TAURI_INTERNALS__" in window),
  setVaultUnlocked: (vaultUnlocked) => set({ vaultUnlocked }),
  activeClassId: initialPrefs.activeClassId,
  setActiveClassId: (activeClassId) => {
    writeCachedUiPrefs({ activeClassId });
    set({ activeClassId });
  },
  pendingTestExamId: null,
  setPendingTestExamId: (pendingTestExamId) => set({ pendingTestExamId }),
  eomsActiveTab: "readiness",
  setEomsActiveTab: (eomsActiveTab) => set({ eomsActiveTab }),
  activeSession: null,
  setActiveSession: (activeSession) => set({ activeSession }),
  organizationProfile: null,
  setOrganizationProfile: (organizationProfile) => set({ organizationProfile }),
  setupCompleted: true,
  setSetupCompleted: (setupCompleted) => set({ setupCompleted }),
  needsLegacyMigration: false,
  setNeedsLegacyMigration: (needsLegacyMigration) => set({ needsLegacyMigration }),
  requireProfileLoginOnLaunch: false,
  setRequireProfileLoginOnLaunch: (requireProfileLoginOnLaunch) =>
    set({ requireProfileLoginOnLaunch }),
  transportMode: "local_tauri",
  setTransportMode: (transportMode) => set({ transportMode }),
  lanHost: null,
  setLanHostStatus: (lanHost) => set({ lanHost }),
  lanClient: null,
  setLanClientStatus: (lanClient) => set({ lanClient }),
  lanSyncRevisions: {},
  bumpLanSyncRevision: (scope) =>
    set((s) => ({
      lanSyncRevisions: {
        ...s.lanSyncRevisions,
        [scope]: (s.lanSyncRevisions[scope] ?? 0) + 1,
        all: (s.lanSyncRevisions.all ?? 0) + 1,
      },
    })),
  lanNotice: null,
  setLanNotice: (lanNotice) => set({ lanNotice }),
  disconnectLanClient: (notice) =>
    set((s) => ({
      lanClient: null,
      activeSession: null,
      lanNotice: notice ?? s.lanNotice,
      transportMode: s.transportMode === "lan_desktop_client" ? "local_tauri" : s.transportMode,
    })),
}));
