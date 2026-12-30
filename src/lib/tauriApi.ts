import { invoke } from "@tauri-apps/api/core";
import { cachedCall, clearAllQueryCache, invalidateCache } from "./queryCache";
import { formatIpcError, toIpcError } from "./ipcError";
import { useAppStore } from "@/store/appStore";
export { formatIpcError };
import type {
  AiSettings,
  AppTransportMode,
  AssignmentPayload,
  AtRiskStudentReport,
  AttendanceCondonationPayload,
  AttendanceEntry,
  AttendanceRecordPayload,
  AuditEntry,
  BadgePayload,
  BoardFeedSource,
  BoardNewsPayload,
  ClassroomActivityPayload,
  CompetencyFrameworkPayload,
  CourseClassPayload,
  CourseModulePayload,
  DashboardBootstrap,
  DiscoveredLanHost,
  ExamBlueprintValidationReport,
  GlossaryEntryPayload,
  GradebookEntryPayload,
  GrammarDiagnostic,
  HolisticProgressCardPayload,
  JsonDocument,
  LanClientStatus,
  LanHostHealth,
  LanStaffProfilePublic,
  LowAttendanceAlert,
  AttendancePolicy,
  AttendanceHolidayPayload,
  FacultyAttendanceEntry,
  FacultyAttendancePayload,
  FacultyAttendanceSummaryRow,
  ClassAttendanceSummary,
  SchoolLanHostStatus,
  CloudflareTunnelStatus,
  CompanionEnginesStatus,
  StudentAttendanceReport,
  AdminAttendanceOverview,
  BulkRosterImportResult,
  MindMapPayload,
  NcertBookPayload,
  NcertHighlight,
  NcertMarkup,
  PdfReadResult,
  PeriodSlotDef,
  ProxyCandidate,
  QuestionItemAnalytics,
  QuestionPayload,
  BulkImportDefaults,
  BulkParseResult,
  QuizAnswerSubmission,
  QuizAttemptResult,
  QuizSession,
  ReportTemplatePayload,
  RoomPayload,
  SearchHit,
  StudentCompetencyPayload,
  StudentGroupPayload,
  StudentPayload,
  StudyPlanPayload,
  TeacherPayload,
  TestExamPayload,
  TestSubmissionPayload,
  TimetableEntry,
  TimetablePayload,
  VaultStatus,
  WritingAnalysisReport,
} from "./types";

export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export function getTransportMode(): AppTransportMode {
  const store = useAppStore.getState();
  if (!isTauriRuntime()) {
    return store.transportMode === "lan_browser_client" ? "lan_browser_client" : "local_tauri";
  }
  if (store.lanClient?.connected) {
    return "lan_desktop_client";
  }
  return "local_tauri";
}

export function shouldUseRemoteOrTauri(): boolean {
  if (isTauriRuntime()) return true;
  return useAppStore.getState().transportMode === "lan_browser_client";
}

function handleLanSessionExpired() {
  clearAllQueryCache();
  useAppStore
    .getState()
    .disconnectLanClient("Your School LAN session ended. Please sign in again.");
}

export async function callIpc<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const isLocalLanCommand = cmd.startsWith("lan_client_") || cmd.startsWith("lan_discover_");
  if (isLocalLanCommand) {
    try {
      return await invoke<T>(cmd, args);
    } catch (err) {
      throw toIpcError(err);
    }
  }

  const mode = getTransportMode();

  if (mode === "lan_desktop_client") {
    try {
      return await invoke<T>("lan_client_invoke", { cmd, args: args ?? {} });
    } catch (err) {
      const wrapped = toIpcError(err);
      if (wrapped.message.includes("LAN_SESSION_EXPIRED")) {
        handleLanSessionExpired();
      }
      throw wrapped;
    }
  }

  if (mode === "lan_browser_client") {
    const res = await fetch("/api/lan/rpc", {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ cmd, args: args ?? {} }),
    });
    if (res.status === 401) {
      handleLanSessionExpired();
      throw new Error("Your School LAN session ended. Please sign in again.");
    }
    const payload = (await res.json()) as {
      ok?: boolean;
      data?: T;
      error?: string;
      code?: string;
    };
    if (!res.ok || !payload.ok) {
      throw new Error(payload.error || `School LAN request failed (HTTP ${res.status})`);
    }
    return payload.data as T;
  }

  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    throw toIpcError(err);
  }
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!url) return;
  if (isTauriRuntime()) {
    await callIpc("open_external_url", { url });
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

export async function openInAppPortal(url: string, title?: string): Promise<void> {
  if (!url) return;
  if (isTauriRuntime()) {
    await callIpc("open_in_app_portal", { url, title: title ?? null });
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

// Browser dev localStorage fallback helpers
function devReadTable<T>(table: string): JsonDocument<T>[] {
  try {
    const raw = localStorage.getItem(`mcraft_dev_db:${table}`);
    return raw ? (JSON.parse(raw) as JsonDocument<T>[]) : [];
  } catch {
    return [];
  }
}

function devWriteTable<T>(table: string, docs: JsonDocument<T>[]) {
  localStorage.setItem(`mcraft_dev_db:${table}`, JSON.stringify(docs));
}

function devUpsert<T>(table: string, payload: T, id?: string | null): JsonDocument<T> {
  const docs = devReadTable<T>(table);
  const now = new Date().toISOString();
  const docId = id || `${table}_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`;
  const idx = docs.findIndex((d) => d.id === docId);
  const doc: JsonDocument<T> = {
    id: docId,
    schema_version: 1,
    payload,
    created_at: idx >= 0 ? docs[idx].created_at : now,
    updated_at: now,
  };
  if (idx >= 0) docs[idx] = doc;
  else docs.unshift(doc);
  devWriteTable(table, docs);
  return doc;
}

function devDelete(table: string, id: string): boolean {
  const docs = devReadTable<unknown>(table);
  const filtered = docs.filter((d) => d.id !== id);
  devWriteTable(table, filtered);
  return filtered.length < docs.length;
}

function devGetSetting<T>(key: string): T | null {
  try {
    const raw = localStorage.getItem(`mcraft_dev_setting:${key}`);
    return raw ? (JSON.parse(raw) as T) : null;
  } catch {
    return null;
  }
}

function devSetSetting<T>(key: string, val: T) {
  localStorage.setItem(`mcraft_dev_setting:${key}`, JSON.stringify(val));
}

export const tauriApi = {
  // Generic CRUD & Settings
  deleteRecord: async (table: string, id: string): Promise<boolean> => {
    const res = shouldUseRemoteOrTauri() ? await callIpc<boolean>("delete_record", { table, id }) : devDelete(table, id);
    invalidateCache("");
    return res;
  },
  getAppSetting: async <T = unknown>(key: string): Promise<T | null> =>
    shouldUseRemoteOrTauri() ? callIpc("get_app_setting", { key }) : devGetSetting<T>(key),
  setAppSetting: async <T = unknown>(key: string, payload: T): Promise<void> =>
    isTauriRuntime() ? callIpc("set_app_setting", { key, payload }) : devSetSetting(key, payload),
  seedFullDemoDataset: async (): Promise<{
    school_name: string;
    table_counts: [string, number][];
    total_rows_seeded: number;
    synthetic_pdf_path: string;
  }> => callIpc("seed_full_demo_dataset"),
  clearDemoDataset: async (): Promise<{
    table_deletes: [string, number][];
    total_rows_deleted: number;
  }> => callIpc("clear_demo_dataset"),

  // Security & Vault
  getVaultStatus: async (): Promise<VaultStatus> =>
    isTauriRuntime()
      ? callIpc("get_vault_status")
      : { initialized: true, unlocked: true, vault_root: "browser-dev-storage" },
  autoUnlockVault: async (): Promise<VaultStatus> =>
    isTauriRuntime()
      ? callIpc("auto_unlock_vault")
      : { initialized: true, unlocked: true, vault_root: "browser-dev-storage" },
  initVault: (passphrase: string, useKeychain: boolean) =>
    callIpc<VaultStatus>("init_vault", { passphrase, useKeychain }),
  unlockVault: (passphrase?: string) =>
    callIpc<VaultStatus>("unlock_vault", {
      passphrase: passphrase && passphrase.trim().length > 0 ? passphrase : null,
    }),
  lockVault: async (): Promise<VaultStatus> => {
    clearAllQueryCache();
    return isTauriRuntime()
      ? callIpc("lock_vault")
      : { initialized: true, unlocked: false, vault_root: "browser-dev-storage" };
  },
  resetVault: async (): Promise<VaultStatus> => {
    clearAllQueryCache();
    return isTauriRuntime()
      ? callIpc("reset_vault")
      : { initialized: false, unlocked: false, vault_root: "browser-dev-storage" };
  },
  exportEncryptedBackup: async (destPath: string): Promise<string> =>
    isTauriRuntime() ? callIpc("export_encrypted_backup", { destPath }) : destPath,
  getAuditLogs: async (limit?: number): Promise<AuditEntry[]> =>
    isTauriRuntime() ? callIpc("get_audit_logs", { limit: limit ?? 50 }) : [],

  // LMS Core
  listClasses: async (): Promise<JsonDocument<CourseClassPayload>[]> =>
    cachedCall("classes", 30_000, () =>
      shouldUseRemoteOrTauri() ? callIpc("list_classes") : Promise.resolve(devReadTable("courses_classes"))
    ),
  upsertClass: async (payload: CourseClassPayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<CourseClassPayload>>("upsert_class", { id: id ?? null, payload })
      : devUpsert("courses_classes", payload, id);
    invalidateCache("classes");
    invalidateCache("dashboard_bootstrap");
    return res;
  },
  listTeachers: async (): Promise<JsonDocument<TeacherPayload>[]> =>
    cachedCall("teachers", 30_000, () =>
      shouldUseRemoteOrTauri() ? callIpc("list_teachers") : Promise.resolve(devReadTable("teachers"))
    ),
  upsertTeacher: async (payload: TeacherPayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<TeacherPayload>>("upsert_teacher", { id: id ?? null, payload })
      : devUpsert("teachers", payload, id);
    invalidateCache("teachers");
    return res;
  },
  listRooms: async (): Promise<JsonDocument<RoomPayload>[]> =>
    cachedCall("rooms", 30_000, () =>
      shouldUseRemoteOrTauri() ? callIpc("list_rooms") : Promise.resolve(devReadTable("rooms"))
    ),
  upsertRoom: async (payload: RoomPayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<RoomPayload>>("upsert_room", { id: id ?? null, payload })
      : devUpsert("rooms", payload, id);
    invalidateCache("rooms");
    return res;
  },
  listStudents: async (classId?: string): Promise<JsonDocument<StudentPayload>[]> =>
    cachedCall(`students:${classId ?? "all"}`, 30_000, async () => {
      if (shouldUseRemoteOrTauri()) return callIpc("list_students", { classId: classId ?? null });
      const all = devReadTable<StudentPayload>("students");
      return classId ? all.filter((s) => s.payload.class_id === classId) : all;
    }),
  upsertStudent: async (payload: StudentPayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<StudentPayload>>("upsert_student", { id: id ?? null, payload })
      : devUpsert("students", payload, id);
    invalidateCache("students");
    invalidateCache("dashboard_bootstrap");
    return res;
  },
  upsertAssignment: async (payload: AssignmentPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<AssignmentPayload>>("upsert_assignment", { id: id ?? null, payload })
      : devUpsert("assignments", payload, id),
  getGradebook: async (classId: string): Promise<JsonDocument<GradebookEntryPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_gradebook", { classId })
      : devReadTable<GradebookEntryPayload>("gradebook_entries").filter(
          (g) => g.payload.class_id === classId
        ),
  purgeStudentData: async (studentId: string): Promise<void> => {
    invalidateCache("students");
    invalidateCache("dashboard_bootstrap");
    if (shouldUseRemoteOrTauri()) return callIpc("purge_student_data", { studentId });
    devDelete("students", studentId);
  },
  globalSearch: async (query: string): Promise<SearchHit[]> =>
    shouldUseRemoteOrTauri() ? callIpc("global_search", { query }) : [],

  // Timetable
  listTimetables: async (): Promise<JsonDocument<TimetablePayload>[]> =>
    cachedCall("timetables", 30_000, () =>
      shouldUseRemoteOrTauri() ? callIpc("list_timetables") : Promise.resolve(devReadTable("timetables"))
    ),
  saveTimetable: async (payload: TimetablePayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<TimetablePayload>>("save_timetable", { id: id ?? null, payload })
      : devUpsert("timetables", payload, id);
    invalidateCache("timetables");
    invalidateCache("dashboard_bootstrap");
    return res;
  },
  generateTimetable: async (args: {
    name: string;
    scopeType: string;
    academicTerm: string;
    workingDays: string[];
    periods: PeriodSlotDef[];
    requirements: unknown[];
  }) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<TimetablePayload>>("generate_timetable", args)
      : devUpsert<TimetablePayload>("timetables", {
          name: args.name,
          scope_type: args.scopeType,
          academic_term: args.academicTerm,
          is_active: 1,
          working_days: args.workingDays,
          periods: args.periods,
          entries: [],
          constraints_summary: { hard_violations: 0, soft_score: 100 },
        }),
  getTeacherTimetable: async (timetableId: string, teacherId: string): Promise<TimetableEntry[]> =>
    shouldUseRemoteOrTauri() ? callIpc("get_teacher_timetable", { timetableId, teacherId }) : [],
  getClassTimetable: async (timetableId: string, classId: string): Promise<TimetableEntry[]> =>
    shouldUseRemoteOrTauri() ? callIpc("get_class_timetable", { timetableId, classId }) : [],
  suggestProxyTeacher: async (args: {
    timetableId: string;
    day: string;
    periodIndex: number;
    absentTeacherId: string;
    subjectCode: string;
  }): Promise<ProxyCandidate[]> =>
    shouldUseRemoteOrTauri() ? callIpc("suggest_proxy_teacher", args) : [],
  exportTimetableIcs: async (
    timetableId: string,
    termStartYyyymmdd: string,
    teacherId?: string,
    classId?: string,
    status?: string
  ): Promise<string> =>
    shouldUseRemoteOrTauri()
      ? callIpc("export_timetable_ics", {
          timetableId,
          teacherId: teacherId ?? null,
          classId: classId ?? null,
          status: status ?? null,
          termStartYyyymmdd,
        })
      : "BEGIN:VCALENDAR\nVERSION:2.0\nEND:VCALENDAR",
  // Timetable Studio Upgrade IPC
  generateClassTimetableDraft: async (args: {
    timetableId: string;
    classId?: string | null;
    workingDays: string[];
    periodsPerDay?: number;
  }): Promise<import("./types").GenerationReport> =>
    callIpc("generate_class_timetable_draft", args),
  detectTimetableConflicts: async (
    timetableId: string,
    status: "draft" | "published"
  ): Promise<import("./types").TimetableConflict[]> =>
    shouldUseRemoteOrTauri() ? callIpc("detect_timetable_conflicts_cmd", { timetableId, status }) : [],
  publishTimetable: async (
    timetableId: string,
    classId?: string | null
  ): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("publish_timetable", { timetableId, classId: classId ?? null }),
  clonePublishedToDraft: async (
    timetableId: string
  ): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("clone_published_to_draft", { timetableId }),
  assignProxySlot: async (args: {
    timetableId: string;
    entryId: string;
    proxyTeacherId: string;
    proxyDate: string;
  }): Promise<JsonDocument<TimetablePayload>> => callIpc("assign_proxy_slot", args),
  clearProxySlot: async (
    timetableId: string,
    entryId: string
  ): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("clear_proxy_slot", { timetableId, entryId }),
  listTimetableRooms: async (): Promise<JsonDocument<RoomPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_timetable_rooms") : [],
  saveTimetableRoom: async (
    payload: RoomPayload,
    id?: string | null
  ): Promise<JsonDocument<RoomPayload>> =>
    callIpc("save_timetable_room", { id: id ?? null, payload }),
  deleteTimetableRoom: async (id: string): Promise<boolean> =>
    callIpc("delete_timetable_room", { id }),
  autoAssignFreeRoom: async (
    timetableId: string,
    entryId: string
  ): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("auto_assign_free_room", { timetableId, entryId }),
  getTimetableReports: async (
    timetableId: string,
    status: "draft" | "published"
  ): Promise<import("./types").TimetableAnalyticsBundle> =>
    callIpc("get_timetable_reports", { timetableId, status }),
  exportTimetableReportCsv: async (args: {
    timetableId: string;
    reportKind: string;
    status: "draft" | "published";
    classId?: string | null;
  }): Promise<string> =>
    callIpc("export_timetable_report_csv", {
      timetableId: args.timetableId,
      reportKind: args.reportKind,
      status: args.status,
      classId: args.classId ?? null,
    }),
  buildEightPeriodSchedule: async (args: {
    timetableId: string;
    startTime: string;
    periodMinutes: number;
    assemblyMinutes: number;
    tiffinMinutes: number;
    lunchMinutes: number;
  }): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("build_eight_period_schedule", args),
  swapTimetableSlots: async (args: {
    timetableId: string;
    sourceDay: string;
    sourcePeriod: number;
    targetDay: string;
    targetPeriod: number;
  }): Promise<JsonDocument<TimetablePayload>> =>
    callIpc("swap_timetable_slots", args),

  // Study Plan & Grammar
  listStudyPlans: async (): Promise<JsonDocument<StudyPlanPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_study_plans") : devReadTable("study_plans"),
  upsertStudyPlan: async (payload: StudyPlanPayload, id?: string) => {
    const res = shouldUseRemoteOrTauri()
      ? await callIpc<JsonDocument<StudyPlanPayload>>("upsert_study_plan", { id: id ?? null, payload })
      : devUpsert("study_plans", payload, id);
    invalidateCache("dashboard_bootstrap");
    return res;
  },
  exportStudyPlanPdf: async (studyPlanId: string, destPath: string): Promise<string> =>
    shouldUseRemoteOrTauri() ? callIpc("export_study_plan_pdf", { studyPlanId, destPath }) : destPath,
  checkGrammar: async (text: string, languageCode: string): Promise<GrammarDiagnostic[]> =>
    shouldUseRemoteOrTauri() ? callIpc("check_grammar", { text, languageCode }) : [],
  analyzeWriting: async (text: string, languageCode: string): Promise<WritingAnalysisReport> =>
    shouldUseRemoteOrTauri()
      ? callIpc("analyze_writing", { text, languageCode })
      : {
          diagnostics: [],
          flesch_reading_ease: 65,
          flesch_kincaid_grade: 8,
          style_score: 94,
          passive_voice_count: 0,
          sticky_sentence_count: 0,
          word_count: text.trim() ? text.trim().split(/\s+/).length : 0,
          sentence_count: text.trim() ? text.split(/[.!?]+/).filter(Boolean).length : 0,
        },
  listGrammarProviders: async () =>
    shouldUseRemoteOrTauri() ? callIpc<unknown[]>("list_grammar_providers") : [],

  // Mind Map
  listMindMaps: async (): Promise<JsonDocument<MindMapPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_mind_maps") : devReadTable("mind_maps"),
  upsertMindMap: async (payload: MindMapPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<MindMapPayload>>("upsert_mind_map", { id: id ?? null, payload })
      : devUpsert("mind_maps", payload, id),
  hydrateMindmapScene: async (mapId: string): Promise<{
    doc: JsonDocument<MindMapPayload>;
    files_data_urls: Record<
      string,
      { id: string; mimeType: string; dataURL: string; created: number }
    >;
  }> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("hydrate_mindmap_scene", { mapId });
    }
    const list = await devReadTable<MindMapPayload>("mind_maps");
    const doc = list.find((m) => m.id === mapId);
    if (!doc) throw new Error("Mind map not found");
    const files_data_urls: Record<
      string,
      { id: string; mimeType: string; dataURL: string; created: number }
    > = {};
    for (const [fileId, relPath] of Object.entries(doc.payload.files_manifest ?? {})) {
      const raw = localStorage.getItem(`mcraft_asset_${relPath}`);
      if (raw) {
        const parsed = JSON.parse(raw) as { mimeType: string; b64: string };
        files_data_urls[fileId] = {
          id: fileId,
          mimeType: parsed.mimeType,
          dataURL: `data:${parsed.mimeType};base64,${parsed.b64}`,
          created: Date.now(),
        };
      }
    }
    return { doc, files_data_urls };
  },
  saveMindmapBundle: async (
    payload: MindMapPayload,
    newFiles: Record<string, { mimeType: string; dataURL: string }>,
    id?: string
  ): Promise<JsonDocument<MindMapPayload>> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<JsonDocument<MindMapPayload>>("save_mindmap_bundle", {
        id: id ?? null,
        payload,
        newFiles,
      });
    }
    const nextManifest = { ...(payload.files_manifest ?? {}) };
    for (const [fileId, f] of Object.entries(newFiles)) {
      const relPath = `mindmap_assets/${id ?? "temp"}/${fileId}`;
      const b64 = f.dataURL.split(",")[1] ?? "";
      localStorage.setItem(
        `mcraft_asset_${relPath}`,
        JSON.stringify({ mimeType: f.mimeType, b64 })
      );
      nextManifest[fileId] = relPath;
    }
    return devUpsert("mind_maps", { ...payload, files_manifest: nextManifest }, id);
  },
  buildStudyPlanMermaid: async (studyPlanId: string): Promise<string> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<string>("build_study_plan_mermaid", { studyPlanId });
    }
    return `flowchart TD\n    root["Study Plan (${studyPlanId})"]`;
  },
  getOrSeedMindmapLibrary: async (): Promise<unknown[]> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<unknown[]>("get_or_seed_mindmap_library");
    }
    return [];
  },
  saveMindmapAsset: async (
    mapId: string,
    fileId: string,
    mimeType: string,
    rawBytes: number[]
  ): Promise<string> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<string>("save_mindmap_asset", {
        mapId,
        fileId,
        mimeType,
        rawBytes,
      });
    }
    const relPath = `mindmap_assets/${mapId}/${fileId}`;
    const b64 = btoa(
      rawBytes.reduce((acc, b) => acc + String.fromCharCode(b), "")
    );
    localStorage.setItem(`mcraft_asset_${relPath}`, JSON.stringify({ mimeType, b64 }));
    return relPath;
  },
  loadMindmapAsset: async (relPath: string): Promise<number[]> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<number[]>("load_mindmap_asset", { relPath });
    }
    const raw = localStorage.getItem(`mcraft_asset_${relPath}`);
    if (!raw) throw new Error("Mind map asset not found");
    const parsed = JSON.parse(raw) as { b64: string };
    const bin = atob(parsed.b64);
    const out: number[] = [];
    for (let i = 0; i < bin.length; i += 1) out.push(bin.charCodeAt(i));
    return out;
  },
  generateMindMapFromStudyPlan: async (studyPlanId: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<MindMapPayload>>("generate_mind_map_from_study_plan", { studyPlanId })
      : devUpsert<MindMapPayload>("mind_maps", {
          title: "Generated Mind Map",
          class_id: "",
          subject_code: "MATH",
          linked_study_plan_id: studyPlanId,
          engine_mode: "whiteboard",
          scene_elements: [],
          app_state: {},
          files_manifest: {},
          mermaid_source: "flowchart TD\n    root[\"Study Plan Root\"]",
          nodes: [{ id: "root", position: { x: 250, y: 40 }, data: { label: "Study Plan Root" } }],
          edges: [],
          viewport: { x: 0, y: 0, zoom: 1 },
        }),

  // NCERT & Board News
  listNcertBooks: async (): Promise<JsonDocument<NcertBookPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? cachedCall("ncert_books", 600_000, () => callIpc("list_ncert_books"))
      : devReadTable("ncert_books"),
  attachLocalNcertPdf: async (bookId: string, sourcePdfPath: string) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("attach_local_ncert_pdf", {
      bookId,
      sourcePdfPath,
    });
    invalidateCache("ncert_books");
    return res;
  },
  downloadNcertChapterPdf: async (bookId: string, chapterNumber: number) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("download_ncert_chapter_pdf", {
      bookId,
      chapterNumber,
    });
    invalidateCache("ncert_books");
    return res;
  },
  readNcertPdfBytes: async (bookId: string, chapterNumber?: number): Promise<ArrayBuffer> =>
    callIpc<ArrayBuffer>("read_ncert_pdf_bytes", {
      bookId,
      chapterNumber: chapterNumber ?? null,
    }),
  readNcertPdfPages: async (
    bookId: string,
    chapterNumber?: number,
    opts?: { forceOcr?: boolean; forceEncoding?: string; ocrEngine?: string }
  ): Promise<PdfReadResult> =>
    callIpc<PdfReadResult>("read_ncert_pdf_pages", {
      bookId,
      chapterNumber: chapterNumber ?? null,
      forceOcr: opts?.forceOcr ?? null,
      forceEncoding: opts?.forceEncoding ?? null,
      ocrEngine: opts?.ocrEngine ?? null,
    }),
  convertIndicScriptBhasini: async (
    text: string,
    targetLang: string,
    sourceScript?: string,
    nativeDigits = false
  ): Promise<string> =>
    shouldUseRemoteOrTauri()
      ? callIpc<string>("convert_indic_script_bhasini", {
          text,
          sourceScript: sourceScript ?? null,
          targetLang,
          nativeDigits,
        })
      : text,
  decodeLegacyIndicText: async (text: string, encoding: string): Promise<string> =>
    shouldUseRemoteOrTauri() ? callIpc<string>("decode_legacy_indic_text", { text, encoding }) : text,
  checkIndicOcrRuntime: async () =>
    shouldUseRemoteOrTauri()
      ? callIpc<{
          indic_photo_ocr_available: boolean;
          device: string;
          tesseract_available: boolean;
          installed_tesseract_langs: string[];
          pdftoppm_available: boolean;
        }>("check_indic_ocr_runtime")
      : {
          indic_photo_ocr_available: false,
          device: "cpu",
          tesseract_available: false,
          installed_tesseract_langs: [],
          pdftoppm_available: false,
        },
  saveNcertAnnotation: async (
    bookId: string,
    chapterId: string,
    page: number,
    noteText: string,
    x?: number,
    y?: number,
    color?: string
  ) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("save_ncert_annotation", {
      bookId,
      chapterId,
      page,
      noteText,
      x: x ?? null,
      y: y ?? null,
      color: color ?? null,
    });
    invalidateCache("ncert_books");
    return res;
  },
  deleteNcertAnnotation: async (bookId: string, annotationId: string) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("delete_ncert_annotation", {
      bookId,
      annotationId,
    });
    invalidateCache("ncert_books");
    return res;
  },
  saveNcertHighlight: async (bookId: string, highlight: NcertHighlight) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("save_ncert_highlight", {
      bookId,
      highlight,
    });
    invalidateCache("ncert_books");
    return res;
  },
  deleteNcertHighlight: async (bookId: string, highlightId: string) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("delete_ncert_highlight", {
      bookId,
      highlightId,
    });
    invalidateCache("ncert_books");
    return res;
  },
  saveNcertMarkup: async (bookId: string, markup: NcertMarkup) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("save_ncert_markup", {
      bookId,
      markup,
    });
    invalidateCache("ncert_books");
    return res;
  },
  upsertNcertMarkup: async (bookId: string, markup: NcertMarkup) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("upsert_ncert_markup", {
      bookId,
      markup,
    });
    invalidateCache("ncert_books");
    return res;
  },
  replaceChapterMarkups: async (
    bookId: string,
    chapterId: string,
    highlights: NcertHighlight[],
    markups: NcertMarkup[]
  ) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("replace_chapter_markups", {
      bookId,
      chapterId,
      highlights,
      markups,
    });
    invalidateCache("ncert_books");
    return res;
  },
  saveExportedPdfBytes: async (destPath: string, pdfBytes: number[]): Promise<string> =>
    callIpc<string>("save_exported_pdf_bytes", {
      destPath,
      pdfBytes,
    }),
  deleteNcertMarkup: async (bookId: string, markupId: string) => {
    const res = await callIpc<JsonDocument<NcertBookPayload>>("delete_ncert_markup", {
      bookId,
      markupId,
    });
    invalidateCache("ncert_books");
    return res;
  },
  listBoardSources: async (): Promise<BoardFeedSource[]> =>
    shouldUseRemoteOrTauri()
      ? cachedCall("board_sources", 600_000, () => callIpc("list_board_sources"))
      : [],
  refreshBoardNews: async (boardCodeFilter?: string, stateCodeFilter?: string): Promise<number> => {
    if (!shouldUseRemoteOrTauri()) return 0;
    const count = await callIpc<number>("refresh_board_news", {
      boardCodeFilter: boardCodeFilter ?? null,
      stateCodeFilter: stateCodeFilter ?? null,
    });
    invalidateCache("board_news");
    return count;
  },
  listBoardNews: async (): Promise<JsonDocument<BoardNewsPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? cachedCall("board_news", 60_000, () => callIpc("list_board_news"))
      : devReadTable("board_news"),
  toggleBookmarkNews: async (newsId: string, isBookmarked: number): Promise<void> => {
    if (shouldUseRemoteOrTauri()) {
      await callIpc("toggle_bookmark_news", { newsId, isBookmarked });
      invalidateCache("board_news");
      invalidateCache("dashboard_bootstrap");
      return;
    }
    const docs = devReadTable<BoardNewsPayload>("board_news");
    const found = docs.find((d) => d.id === newsId);
    if (found) {
      found.payload.is_bookmarked = isBookmarked;
      devWriteTable("board_news", docs);
    }
    invalidateCache("board_news");
    invalidateCache("dashboard_bootstrap");
  },

  // Tests & OCR Grading
  listQuestions: async (): Promise<JsonDocument<QuestionPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_questions") : devReadTable("questions"),
  upsertQuestion: async (payload: QuestionPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<QuestionPayload>>("upsert_question", { id: id ?? null, payload })
      : devUpsert("questions", payload, id),
  listTestExams: async (): Promise<JsonDocument<TestExamPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_test_exams") : devReadTable("tests_exams"),
  upsertTestExam: async (payload: TestExamPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<TestExamPayload>>("upsert_test_exam", { id: id ?? null, payload })
      : devUpsert("tests_exams", payload, id),
  exportTestPdf: async (testId: string, destPath: string): Promise<string> =>
    shouldUseRemoteOrTauri() ? callIpc("export_test_pdf", { testId, destPath }) : destPath,
  uploadSubmissionPdf: async (testId: string, studentId: string, sourceFilePath: string) =>
    callIpc<JsonDocument<TestSubmissionPayload>>("upload_submission_pdf", {
      testId,
      studentId,
      sourceFilePath,
    }),
  readSubmissionPdfBytes: async (submissionId: string): Promise<number[]> =>
    callIpc<number[]>("read_submission_pdf_bytes", { submissionId }),
  runSubmissionOcr: async (submissionId: string, languages: string[], engine?: string) =>
    callIpc<JsonDocument<TestSubmissionPayload>>("run_submission_ocr", {
      submissionId,
      languages,
      engine: engine ?? null,
    }),
  approveSubmissionGrade: async (
    submissionId: string,
    answers: TestSubmissionPayload["answers"],
    teacherId: string
  ) => {
    invalidateCache("dashboard_bootstrap");
    if (shouldUseRemoteOrTauri()) {
      return callIpc<JsonDocument<TestSubmissionPayload>>("approve_submission_grade", {
        submissionId,
        answers,
        teacherId,
      });
    }
    const docs = devReadTable<TestSubmissionPayload>("test_submissions");
    const doc = docs.find((d) => d.id === submissionId);
    if (doc) {
      doc.payload.answers = answers;
      doc.payload.total_score = answers.reduce((a, b) => a + b.awarded_marks, 0);
      doc.payload.review_status = "graded";
      devWriteTable("test_submissions", docs);
      return doc;
    }
    throw new Error("Submission not found");
  },
  saveSubmissionMarkups: async (
    submissionId: string,
    pageMarkups: NcertMarkup[]
  ): Promise<JsonDocument<TestSubmissionPayload>> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc<JsonDocument<TestSubmissionPayload>>("save_submission_markups", {
        submissionId,
        pageMarkups,
      });
    }
    const docs = devReadTable<TestSubmissionPayload>("test_submissions");
    const doc = docs.find((d) => d.id === submissionId);
    if (doc) {
      doc.payload.page_markups = pageMarkups;
      devWriteTable("test_submissions", docs);
      return doc;
    }
    throw new Error("Submission not found");
  },
  listSubmissions: async (): Promise<JsonDocument<TestSubmissionPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_submissions") : devReadTable("test_submissions"),
  getOcrWorkbenchBundle: async (): Promise<{
    submissions: JsonDocument<TestSubmissionPayload>[];
    exams: JsonDocument<TestExamPayload>[];
    questions: JsonDocument<QuestionPayload>[];
    students: JsonDocument<StudentPayload>[];
  }> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("get_ocr_workbench_bundle");
    }
    return {
      submissions: devReadTable("test_submissions"),
      exams: devReadTable("tests_exams"),
      questions: devReadTable("questions"),
      students: devReadTable("students"),
    };
  },
  populateSubmissionManualSheet: async (
    submissionId: string
  ): Promise<JsonDocument<TestSubmissionPayload>> =>
    callIpc("populate_submission_manual_sheet", { submissionId }),
  exportMarksheetCsv: async (blindGrading: boolean): Promise<string> =>
    callIpc("export_marksheet_csv", { blindGrading }),
  getQuestionBankSummary: async (): Promise<{
    total_questions: number;
    total_marks: number;
    competency_marks: number;
    competency_pct: number;
    compliant_cbse_50pct: boolean;
  }> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("get_question_bank_summary");
    }
    const qs = devReadTable<QuestionPayload>("questions");
    const total_marks = qs.reduce((a, b) => a + (Number(b.payload.marks) || 0), 0);
    const competencyTypes = new Set([
      "mcq_single",
      "mcq_multi",
      "assertion_reason",
      "case_study",
      "match_following",
    ]);
    const competency_marks = qs.reduce(
      (a, b) => a + (competencyTypes.has(b.payload.question_type) ? Number(b.payload.marks) || 0 : 0),
      0
    );
    const competency_pct = total_marks > 0 ? Math.round((competency_marks / total_marks) * 100) : 0;
    return {
      total_questions: qs.length,
      total_marks,
      competency_marks,
      competency_pct,
      compliant_cbse_50pct: competency_pct >= 50,
    };
  },
  translateTestQuestion: async (
    questionId: string,
    targetLang: string,
    saveAsCopy = false
  ): Promise<JsonDocument<QuestionPayload>> =>
    callIpc("translate_test_question", { questionId, targetLang, saveAsCopy }),
  translateEntireTestPaper: async (
    testId: string,
    targetLang: string
  ): Promise<JsonDocument<QuestionPayload>[]> =>
    callIpc("translate_entire_test_paper", { testId, targetLang }),
  computeTestItemAnalytics: async (testId: string): Promise<QuestionItemAnalytics[]> =>
    shouldUseRemoteOrTauri() ? callIpc("compute_test_item_analytics", { testId }) : [],
  parseBulkQuestionsText: async (
    rawText: string,
    defaults?: BulkImportDefaults
  ): Promise<BulkParseResult> =>
    callIpc("parse_bulk_questions_text", { rawText, defaults: defaults ?? null }),
  commitBulkQuestions: async (
    questions: QuestionPayload[]
  ): Promise<JsonDocument<QuestionPayload>[]> => {
    const res = await callIpc<JsonDocument<QuestionPayload>[]>("commit_bulk_questions", {
      questions,
    });
    invalidateCache("dashboard_bootstrap");
    return res;
  },
  importRefloowJsonQuestions: async (
    jsonText: string,
    defaults?: BulkImportDefaults
  ): Promise<BulkParseResult> =>
    callIpc("import_refloow_json_questions", { jsonText, defaults: defaults ?? null }),
  exportExamJson: async (testId: string): Promise<string> =>
    callIpc("export_exam_json", { testId }),
  startInteractiveQuizSession: async (
    testId: string,
    seed?: number
  ): Promise<QuizSession> =>
    callIpc("start_interactive_quiz_session", { testId, seed: seed ?? null }),
  gradeInteractiveQuizAttempt: async (
    testId: string,
    seed: number,
    answers: QuizAnswerSubmission[],
    studentId?: string
  ): Promise<QuizAttemptResult> =>
    callIpc("grade_interactive_quiz_attempt", {
      testId,
      seed,
      answers,
      studentId: studentId ?? null,
    }),
  exportStandaloneQuizHtml: async (
    testId: string,
    outputPath: string
  ): Promise<string> =>
    callIpc("export_standalone_quiz_html", { testId, outputPath }),
  exportShuffledExamSetsPdf: async (
    testId: string,
    setLabels: string[],
    outputDir: string
  ): Promise<string[]> =>
    callIpc("export_shuffled_exam_sets_pdf", { testId, setLabels, outputDir }),

  // Attendance
  scanAttendancePhoto: async (
    classId: string,
    imageBytes: number[],
    languages: string[]
  ): Promise<AttendanceEntry[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("scan_attendance_photo", { classId, imageBytes, languages })
      : [],
  commitAttendanceRecord: async (args: {
    classId: string;
    date: string;
    sessionSlot: string;
    sourceType: string;
    takenByTeacherId: string;
    entries: AttendanceEntry[];
    photoBytes?: number[] | null;
  }) => {
    invalidateCache("dashboard_bootstrap");
    if (shouldUseRemoteOrTauri()) {
      return callIpc<JsonDocument<AttendanceRecordPayload>>("commit_attendance_record", args);
    }
    const docId = `att_${args.classId}_${args.date}_${args.sessionSlot}`;
    return devUpsert<AttendanceRecordPayload>(
      "attendance_records",
      {
        class_id: args.classId,
        date: args.date,
        session_slot: args.sessionSlot,
        source_type: args.sourceType,
        taken_by_teacher_id: args.takenByTeacherId,
        summary: {
          total_students: args.entries.length,
          present: args.entries.filter((e) => e.status === "present").length,
          absent: args.entries.filter((e) => e.status === "absent").length,
          late: args.entries.filter((e) => e.status === "late").length,
          excused: args.entries.filter((e) => e.status === "excused").length,
        },
        entries: args.entries,
      },
      docId
    );
  },
  getClassAttendanceLedger: async (
    classId: string
  ): Promise<JsonDocument<AttendanceRecordPayload>[]> => {
    if (shouldUseRemoteOrTauri()) return callIpc("get_class_attendance_ledger", { classId });
    return devReadTable<AttendanceRecordPayload>("attendance_records").filter(
      (r) => r.payload.class_id === classId
    );
  },
  getLowAttendanceAlerts: async (
    classId: string,
    thresholdPct?: number
  ): Promise<LowAttendanceAlert[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_low_attendance_alerts", { classId, thresholdPct: thresholdPct ?? 75.0 })
      : [],
  getAttendancePolicy: async (): Promise<AttendancePolicy> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_attendance_policy")
      : {
          min_required_pct: 75,
          condonation_floor_pct: 60,
          late_policy: "count_present",
          lates_per_absent: 3,
          excused_counts_as_present: true,
          consecutive_absent_alert_days: 3,
          academic_year: "2026-2027",
        },
  saveAttendancePolicy: async (policy: AttendancePolicy): Promise<AttendancePolicy> =>
    shouldUseRemoteOrTauri() ? callIpc("save_attendance_policy", { policy }) : policy,
  listAttendanceHolidays: async (): Promise<JsonDocument<AttendanceHolidayPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_attendance_holidays") : [],
  upsertAttendanceHoliday: async (
    payload: AttendanceHolidayPayload,
    id?: string
  ): Promise<JsonDocument<AttendanceHolidayPayload>> =>
    shouldUseRemoteOrTauri()
      ? callIpc("upsert_attendance_holiday", { id: id ?? null, payload })
      : devUpsert("attendance_holidays", payload, id),
  deleteAttendanceHoliday: async (id: string): Promise<void> => {
    if (shouldUseRemoteOrTauri()) return callIpc("delete_attendance_holiday", { id });
  },
  getAdminAttendanceOverview: async (date: string): Promise<AdminAttendanceOverview> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_admin_attendance_overview", { date })
      : {
          date,
          total_classes: 0,
          classes_marked_today: 0,
          total_students: 0,
          students_present_today: 0,
          student_attendance_pct_today: 0,
          total_faculty: 0,
          faculty_present_today: 0,
          faculty_absent_ids: [],
          low_attendance_student_count: 0,
          consecutive_absent_alerts: [],
        },
  getClassAttendanceSummary: async (
    classId: string,
    fromDate: string,
    toDate: string,
    subjectCode?: string
  ): Promise<ClassAttendanceSummary> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_class_attendance_summary", {
          classId,
          fromDate,
          toDate,
          subjectCode: subjectCode ?? null,
        })
      : {
          class_id: classId,
          from_date: fromDate,
          to_date: toDate,
          subject_code: subjectCode ?? null,
          total_sessions: 0,
          average_attendance_pct: 0,
          holiday_count: 0,
          rows: [],
        },
  getStudentAttendanceReport: async (
    classId: string,
    studentId: string,
    fromDate?: string,
    toDate?: string
  ): Promise<StudentAttendanceReport> =>
    callIpc("get_student_attendance_report", {
      classId,
      studentId,
      fromDate: fromDate ?? null,
      toDate: toDate ?? null,
    }),
  commitFacultyAttendance: async (
    date: string,
    recordedBy: string,
    entries: FacultyAttendanceEntry[]
  ): Promise<JsonDocument<FacultyAttendancePayload>> =>
    callIpc("commit_faculty_attendance", { date, recordedBy, entries }),
  getFacultyAttendanceByDate: async (date: string): Promise<FacultyAttendancePayload> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_faculty_attendance_by_date", { date })
      : { date, recorded_by: "admin", entries: [] },
  getFacultyAttendanceSummary: async (
    fromDate: string,
    toDate: string
  ): Promise<FacultyAttendanceSummaryRow[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_faculty_attendance_summary", { fromDate, toDate })
      : [],
  bulkImportClassRosterCsv: async (
    classId: string,
    csvText: string
  ): Promise<BulkRosterImportResult> =>
    callIpc("bulk_import_class_roster_csv", { classId, csvText }),
  exportAttendanceMusterCsv: async (classId: string, monthYyyyMm: string): Promise<string> =>
    shouldUseRemoteOrTauri()
      ? callIpc("export_attendance_muster_csv", { classId, monthYyyyMm })
      : "",
  exportAttendanceNoticePdf: async (
    classId: string,
    studentId: string,
    schoolTitle?: string
  ): Promise<number[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("export_attendance_notice_pdf", {
          classId,
          studentId,
          schoolTitle: schoolTitle ?? null,
        })
      : [],

  // V2 Indian Education Standards & LMS Upgrades
  listCourseModules: async (classId: string): Promise<JsonDocument<CourseModulePayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_course_modules", { classId })
      : devReadTable<CourseModulePayload>("course_modules").filter(
          (m) => m.payload.class_id === classId
        ),
  upsertCourseModule: async (payload: CourseModulePayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<CourseModulePayload>>("upsert_course_module", {
          id: id ?? null,
          payload,
        })
      : devUpsert("course_modules", payload, id),
  reorderCourseModules: async (orderedIds: string[]): Promise<void> => {
    if (shouldUseRemoteOrTauri()) return callIpc("reorder_course_modules", { orderedIds });
  },
  getClassActivitiesOverview: async (classId: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<CourseModulePayload>[]>("get_class_activities_overview", { classId })
      : devReadTable<CourseModulePayload>("course_modules").filter(
          (m) => m.payload.class_id === classId && m.payload.module_kind !== "section"
        ),
  cloneClassTemplate: async (sourceClassId: string, newAcademicYear: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<CourseClassPayload>>("clone_class_template", {
          sourceClassId,
          newAcademicYear,
        })
      : devUpsert<CourseClassPayload>("courses_classes", {
          name: `Cloned (${newAcademicYear})`,
          grade_level: 10,
          section: "A",
          board_code: "CBSE",
          academic_year: newAcademicYear,
          subjects: [],
          is_archived: 0,
        }),
  listHolisticProgressCards: async (
    classId: string
  ): Promise<JsonDocument<HolisticProgressCardPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_holistic_progress_cards", { classId })
      : devReadTable<HolisticProgressCardPayload>("holistic_progress_cards").filter(
          (h) => h.payload.class_id === classId
        ),
  generateHolisticProgressCard: async (args: {
    classId: string;
    studentId: string;
    academicYear: string;
    termCode: string;
    gradingScale: string;
  }) => callIpc<JsonDocument<HolisticProgressCardPayload>>("generate_holistic_progress_card", args),
  upsertHolisticProgressCard: async (payload: HolisticProgressCardPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<HolisticProgressCardPayload>>("upsert_holistic_progress_card", {
          id: id ?? null,
          payload,
        })
      : devUpsert(
          "holistic_progress_cards",
          payload,
          id ?? `hpc_${payload.student_id}_${payload.academic_year}_${payload.term_code}`
        ),
  exportHpcPdf: async (hpcId: string, destPath: string): Promise<string> =>
    shouldUseRemoteOrTauri() ? callIpc("export_hpc_pdf", { hpcId, destPath }) : destPath,
  transitionMarkingWorkflow: async (
    submissionId: string,
    nextStage: string,
    blindGradingEnabled: boolean
  ) =>
    callIpc<JsonDocument<TestSubmissionPayload>>("transition_marking_workflow", {
      submissionId,
      nextStage,
      blindGradingEnabled,
    }),
  bulkReleaseGrades: async (testId: string): Promise<number> =>
    shouldUseRemoteOrTauri() ? callIpc("bulk_release_grades", { testId }) : 0,
  validateExamBlueprint: async (
    testId: string,
    gradeLevel: number
  ): Promise<ExamBlueprintValidationReport> =>
    shouldUseRemoteOrTauri()
      ? callIpc("validate_exam_blueprint", { testId, gradeLevel })
      : {
          total_marks: 0,
          competency_based_pct: 50,
          constructed_response_pct: 50,
          meets_board_norms: true,
          warnings: [],
        },
  regradeTestQuestion: async (
    testId: string,
    questionId: string,
    newAwardedMarks: number,
    reason: string
  ): Promise<number> =>
    shouldUseRemoteOrTauri()
      ? callIpc("regrade_test_question", { testId, questionId, newAwardedMarks, reason })
      : 0,
  upsertAttendanceCondonation: async (payload: AttendanceCondonationPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<AttendanceCondonationPayload>>("upsert_attendance_condonation", {
          id: id ?? null,
          payload,
        })
      : devUpsert("attendance_condonations", payload, id),
  listAttendanceCondonations: async (
    classId: string
  ): Promise<JsonDocument<AttendanceCondonationPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_attendance_condonations", { classId })
      : devReadTable<AttendanceCondonationPayload>("attendance_condonations").filter(
          (c) => c.payload.class_id === classId
        ),
  getAtRiskStudents: async (classId: string): Promise<AtRiskStudentReport[]> =>
    shouldUseRemoteOrTauri() ? callIpc("get_at_risk_students", { classId }) : [],
  getDashboardBootstrap: async (
    classId?: string,
    forceRefresh = false
  ): Promise<DashboardBootstrap> => {
    const cacheKey = `dashboard_bootstrap:${classId ?? "default"}`;
    if (forceRefresh) {
      invalidateCache(cacheKey);
    }
    return cachedCall(cacheKey, 15_000, async () => {
      if (shouldUseRemoteOrTauri()) {
        return callIpc<DashboardBootstrap>("get_dashboard_bootstrap", {
          classId: classId ?? null,
        });
      }
      const classes = devReadTable<CourseClassPayload>("courses_classes");
      const timetables = devReadTable<TimetablePayload>("timetables");
      const subs = devReadTable<TestSubmissionPayload>("test_submissions");
      const news = devReadTable<BoardNewsPayload>("board_news");
      const plans = devReadTable<StudyPlanPayload>("study_plans");
      const students = devReadTable<{ class_id?: string }>("students");
      const teachers = devReadTable("teachers");
      const rooms = devReadTable("rooms");
      const activeId = classId ?? classes[0]?.id ?? "";
      const tt = timetables[0]?.payload;
      const classStudents = activeId
        ? students.filter((s) => s.payload.class_id === activeId)
        : students;
      const classPlans = activeId
        ? plans.filter((p) => p.payload.class_id === activeId)
        : plans;
      const sourceEntries =
        (tt?.published_entries?.length ?? 0) > 0
          ? tt?.published_entries ?? []
          : tt?.entries ?? [];
      const classEntries = activeId
        ? sourceEntries.filter((e) => e.class_id === activeId)
        : sourceEntries;
      const pubLen = activeId
        ? (tt?.published_entries ?? []).filter((e) => e.class_id === activeId).length
        : tt?.published_entries?.length ?? 0;
      const draftLen = activeId
        ? (tt?.entries ?? []).filter((e) => e.class_id === activeId).length
        : tt?.entries?.length ?? 0;
      const todayDay = new Date().toLocaleDateString("en-US", { weekday: "short" });
      return {
        classes,
        active_class_id: activeId,
        active_timetable_name: tt?.name ?? null,
        timetable_status: (tt?.published_entries?.length ?? 0) > 0 ? "published" : "draft",
        scheduled_slots_count: draftLen,
        published_slots_count: pubLen,
        today_day: todayDay,
        today_slots: classEntries
          .filter((e) => e.day.toLowerCase() === todayDay.toLowerCase())
          .slice(0, 6)
          .map((e) => ({
            id: e.id,
            period_index: e.period_index,
            start_time: null,
            end_time: null,
            class_id: e.class_id,
            subject_code: e.subject_code,
            teacher_name: e.proxy_teacher_id ?? e.teacher_id,
            room_id: e.room_id,
            is_proxy: Boolean(e.proxy_teacher_id),
          })),
        students_count: classStudents.length,
        teachers_count: teachers.length,
        rooms_count: rooms.length,
        notes_count: 0,
        decks_count: 0,
        pending_ocr_count: subs.filter((s) => s.payload.review_status !== "graded").length,
        circulars: news.slice(0, 4),
        study_plans: classPlans.slice(0, 4).map((sp) => ({
          id: sp.id,
          title: sp.payload.title,
          avg_completion_pct:
            sp.payload.weekly_blocks.length > 0
              ? Math.round(
                  sp.payload.weekly_blocks.reduce((a, b) => a + b.completion_pct, 0) /
                    sp.payload.weekly_blocks.length
                )
              : 0,
        })),
        recent_notes: [],
        at_risk: [],
        ui_preferences: null,
      };
    });
  },
  listStudentGroups: async (classId: string): Promise<JsonDocument<StudentGroupPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_student_groups", { classId })
      : devReadTable<StudentGroupPayload>("student_groups").filter(
          (g) => g.payload.class_id === classId
        ),
  upsertStudentGroup: async (payload: StudentGroupPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<StudentGroupPayload>>("upsert_student_group", {
          id: id ?? null,
          payload,
        })
      : devUpsert("student_groups", payload, id),
  upsertCompetencyFramework: async (payload: CompetencyFrameworkPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<CompetencyFrameworkPayload>>("upsert_competency_framework", {
          id: id ?? null,
          payload,
        })
      : devUpsert("competency_frameworks", payload, id),
  listCompetencyFrameworks: async (): Promise<JsonDocument<CompetencyFrameworkPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_competency_frameworks") : devReadTable("competency_frameworks"),
  recordStudentCompetency: async (payload: StudentCompetencyPayload) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<StudentCompetencyPayload>>("record_student_competency", { payload })
      : devUpsert(
          "student_competencies",
          payload,
          `sc_${payload.student_id}_${payload.competency_code}`
        ),
  getClassCompetencyMatrix: async (
    classId: string
  ): Promise<JsonDocument<StudentCompetencyPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_class_competency_matrix", { classId })
      : devReadTable("student_competencies"),
  upsertBadge: async (payload: BadgePayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<BadgePayload>>("upsert_badge", { id: id ?? null, payload })
      : devUpsert("badges", payload, id),
  awardBadge: async (args: {
    classId: string;
    studentId: string;
    name: string;
    criteria: string;
  }) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<BadgePayload>>("award_badge", args)
      : devUpsert<BadgePayload>("badges", {
          class_id: args.classId,
          badge_type: "award",
          name: args.name,
          criteria: args.criteria,
          student_id: args.studentId,
          awarded_at: new Date().toISOString(),
          open_badges_jsonld: {},
        }),
  listBadges: async (classId: string): Promise<JsonDocument<BadgePayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_badges", { classId })
      : devReadTable<BadgePayload>("badges").filter((b) => b.payload.class_id === classId),
  listGlossaryEntries: async (): Promise<JsonDocument<GlossaryEntryPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_glossary_entries") : devReadTable("glossaries"),
  upsertGlossaryEntry: async (payload: GlossaryEntryPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<GlossaryEntryPayload>>("upsert_glossary_entry", {
          id: id ?? null,
          payload,
        })
      : devUpsert("glossaries", payload, id),
  upsertClassroomActivity: async (payload: ClassroomActivityPayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<ClassroomActivityPayload>>("upsert_classroom_activity", {
          id: id ?? null,
          payload,
        })
      : devUpsert("classroom_activities", payload, id),
  listClassroomActivities: async (
    classId: string
  ): Promise<JsonDocument<ClassroomActivityPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_classroom_activities", { classId })
      : devReadTable<ClassroomActivityPayload>("classroom_activities").filter(
          (a) => a.payload.class_id === classId
        ),
  upsertReportTemplate: async (payload: ReportTemplatePayload, id?: string) =>
    shouldUseRemoteOrTauri()
      ? callIpc<JsonDocument<ReportTemplatePayload>>("upsert_report_template", {
          id: id ?? null,
          payload,
        })
      : devUpsert("report_templates", payload, id),
  runCustomReport: async (dataSource: string, classId: string) =>
    shouldUseRemoteOrTauri() ? callIpc<unknown[]>("run_custom_report", { dataSource, classId }) : [],
  getAiSettings: async (): Promise<AiSettings> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_ai_settings")
      : (devGetSetting<AiSettings>("ai_gateway_settings") ?? {
          enabled: false,
          provider: "ollama_local",
          ollama_endpoint: "http://127.0.0.1:11434",
          model_name: "llama3.2",
          enabled_class_ids: [],
        }),
  updateAiSettings: async (settings: AiSettings): Promise<AiSettings> => {
    if (isTauriRuntime()) return callIpc("update_ai_settings", { settings });
    devSetSetting("ai_gateway_settings", settings);
    return settings;
  },
  aiRunAction: async (request: {
    action: string;
    class_id?: string | null;
    input_text: string;
    target_language?: string | null;
  }) => callIpc("ai_run_action", { request }),

  // Exam & Certificate Verification APIs (CBSE + State-wise Boards)
  listExamVerificationBoards: async (): Promise<
    import("./types").ExamBoardProvider[]
  > =>
    shouldUseRemoteOrTauri() ? callIpc("list_exam_verification_boards") : [],
  getExamVerificationApiConfig: async (): Promise<
    import("./types").ExamVerificationApiConfigView
  > =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_exam_verification_api_config")
      : { base_url: "https://apisetu.gov.in", client_id: "", has_api_key: false },
  saveExamVerificationApiConfig: async (
    baseUrl: string,
    clientId: string,
    apiKey: string
  ): Promise<void> =>
    callIpc("save_exam_verification_api_config", { baseUrl, clientId, apiKey }),
  getSavedStudentExamResults: async (
    studentId: string
  ): Promise<import("./types").StudentExamVerificationBundle | null> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_saved_student_exam_results", { studentId })
      : null,
  fetchStudentExamResults: async (params: {
    studentId: string;
    boardCode: string;
    docType: string;
    rollNo: string;
    passingYear: string;
    dob: string;
  }): Promise<import("./types").StudentExamVerificationBundle> =>
    callIpc("fetch_student_exam_results", params),

  // Slide Show & Presentation Studio (MCraft Slide Studio / DeckCraft Engine)
  getSlideEngineStatus: async (): Promise<import("./types").SlideEngineStatus> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_slide_engine_status")
      : {
          available: false,
          cli_path: null,
          version: null,
          command_count: 0,
          web_host_available: false,
          mcp_read_root: "",
          mcp_write_root: "",
        },
  listSlideDecks: async (
    classId?: string,
    subjectCode?: string
  ): Promise<import("./types").SlideDeckRecord[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_slide_decks", {
          classId: classId ?? null,
          subjectCode: subjectCode ?? null,
        })
      : [],
  createSlideDeck: async (args: {
    title: string;
    classId: string;
    subjectCode: string;
    template?: string;
    themeId?: string;
  }): Promise<import("./types").SlideDeckRecord> =>
    callIpc("create_slide_deck", {
      title: args.title,
      classId: args.classId,
      subjectCode: args.subjectCode,
      template: args.template ?? null,
      themeId: args.themeId ?? null,
    }),
  readSlideDeckBytes: async (deckId: string): Promise<number[]> =>
    callIpc("read_slide_deck_bytes", { deckId }),
  saveSlideDeckBytes: async (
    deckId: string,
    rawBytes: number[],
    metadataPatch?: import("./types").SlideDeckPayload
  ): Promise<import("./types").SlideDeckRecord> =>
    callIpc("save_slide_deck_bytes", {
      deckId,
      rawBytes,
      metadataPatch: metadataPatch ?? null,
    }),
  deleteSlideDeck: async (deckId: string): Promise<void> =>
    callIpc("delete_slide_deck", { deckId }),
  importPresentationFile: async (
    sourcePath: string,
    classId: string,
    subjectCode: string
  ): Promise<import("./types").SlideImportResult> =>
    callIpc("import_presentation_file", { sourcePath, classId, subjectCode }),
  exportSlideDeck: async (
    req: import("./types").SlideExportRequest
  ): Promise<{ path: string; format: string; bytes: number }> =>
    callIpc("export_slide_deck", { req }),
  renderSlidePreviews: async (
    deckId: string,
    slideIndex?: number,
    scale?: number
  ): Promise<string[]> =>
    callIpc("render_slide_previews", {
      deckId,
      slideIndex: slideIndex ?? null,
      scale: scale ?? null,
    }),
  renderTransitionPreview: async (
    deckId: string,
    slideIndex: number,
    timestamps: number[]
  ): Promise<string[]> =>
    callIpc("render_transition_preview", { deckId, slideIndex, timestamps }),
  executeSlideCommands: async (
    deckId: string,
    commands: Array<{ command: string; params?: Record<string, unknown> }>
  ): Promise<{ ok: boolean; output: string[]; slide_count: number; info: unknown }> =>
    callIpc("execute_slide_commands", { deckId, commands }),
  listSlideEngineCommands: async (
    filter?: string
  ): Promise<{ count: number; commands: import("./types").SlideEngineCommandSpec[] }> =>
    callIpc("list_slide_engine_commands", { filter: filter ?? null }),
  getSlideMcpConfig: async (): Promise<Record<string, unknown>> =>
    callIpc("get_slide_mcp_config"),
  inspectSlideDeck: async (deckId: string): Promise<Record<string, unknown>> =>
    callIpc("inspect_slide_deck", { deckId }),
  inspectSlideShapes: async (
    deckId: string,
    slideIndex: number
  ): Promise<Record<string, unknown>> =>
    callIpc("inspect_slide_shapes", { deckId, slideIndex }),
  slideIrLoad: async (deckId: string): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_load", { deckId }),
  slideIrUpsertElement: async (
    deckId: string,
    h: number,
    v: number,
    element: Record<string, unknown>
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_upsert_element", { deckId, h, v, element }),
  slideIrDeleteElement: async (
    deckId: string,
    h: number,
    v: number,
    elementId: string
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_delete_element", { deckId, h, v, elementId }),
  slideIrAddSlide: async (
    deckId: string,
    h: number,
    v: number,
    direction: "horizontal" | "vertical",
    layout: string,
    title: string
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_add_slide", { deckId, h, v, direction, layout, title }),
  slideIrDeleteSlide: async (
    deckId: string,
    h: number,
    v: number
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_delete_slide", { deckId, h, v }),
  slideIrDuplicateSlide: async (
    deckId: string,
    h: number,
    v: number
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_duplicate_slide", { deckId, h, v }),
  slideIrReorderSlides: async (
    deckId: string,
    fromH: number,
    fromV: number,
    toH: number,
    toV: number
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_reorder_slides", { deckId, fromH, fromV, toH, toV }),
  slideIrUpdateSlideMeta: async (
    deckId: string,
    h: number,
    v: number,
    patch: Record<string, unknown>
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_update_slide_meta", { deckId, h, v, patch }),
  slideIrUndo: async (deckId: string): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_undo", { deckId }),
  slideIrRedo: async (deckId: string): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_redo", { deckId }),
  slideIrComputeAutoAnimate: async (
    deckId: string,
    fromH: number,
    fromV: number,
    toH: number,
    toV: number
  ): Promise<Array<Record<string, unknown>>> =>
    callIpc("slide_ir_compute_auto_animate", { deckId, fromH, fromV, toH, toV }),
  slideIrCompileMarkdown: async (
    deckId: string,
    markdown: string
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_compile_markdown", { deckId, markdown }),
  slideIrExportHtml: async (
    deckId: string,
    destPath: string
  ): Promise<{ path: string; format: string; bytes: number }> =>
    callIpc("slide_ir_export_html", { deckId, destPath }),
  slideIrReadMediaDataUrl: async (deckId: string, relpath: string): Promise<string> =>
    callIpc("slide_ir_read_media_data_url", { deckId, relpath }),
  slideIrSaveMedia: async (
    deckId: string,
    filename: string,
    base64Data: string
  ): Promise<string> =>
    callIpc("slide_ir_save_media", { deckId, filename, base64Data }),
  slideIrCloneSlides: async (
    targetDeckId: string,
    sourceDeckId: string,
    slideIndices: number[],
    keepSourceTheme = false
  ): Promise<Record<string, unknown>> =>
    callIpc("slide_ir_clone_slides", {
      targetDeckId,
      sourceDeckId,
      slideIndices,
      keepSourceTheme,
    }),
  generateDeckFromStudyPlan: async (
    studyPlanId: string,
    themeId?: string
  ): Promise<import("./types").SlideDeckRecord> =>
    callIpc("generate_deck_from_study_plan", {
      studyPlanId,
      themeId: themeId ?? null,
    }),
  generateDeckFromNcertChapter: async (
    bookId: string,
    chapterId: string,
    themeId?: string
  ): Promise<import("./types").SlideDeckRecord> =>
    callIpc("generate_deck_from_ncert_chapter", {
      bookId,
      chapterId,
      themeId: themeId ?? null,
    }),
  generateQuizDeckFromQuestions: async (args: {
    questionIds: string[];
    title: string;
    classId: string;
    subjectCode: string;
    themeId?: string;
  }): Promise<import("./types").SlideDeckRecord> =>
    callIpc("generate_quiz_deck_from_questions", {
      questionIds: args.questionIds,
      title: args.title,
      classId: args.classId,
      subjectCode: args.subjectCode,
      themeId: args.themeId ?? null,
    }),
  openPresenterWindow: async (deckId: string, startSlide: number): Promise<void> =>
    callIpc("open_presenter_window", { deckId, startSlide }),

  // Prepare Notes Studio (WordCraft + Clean-Room MIT Pure-Rust Indic IME)
  getNotesEngineStatus: async (): Promise<import("./types").NotesEngineStatus> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_notes_engine_status")
      : {
          wordcraft_available: false,
          wordcraft_cli_path: null,
          wordcraft_version: null,
          wordcraft_command_count: 0,
          web_host_available: false,
          indic_languages_count: 22,
          indic_engine: "rust-cleanroom-mit",
          notes_root: "",
        },
  indicListLanguages: async (): Promise<import("./types").IndicLanguageInfo[]> =>
    shouldUseRemoteOrTauri() ? callIpc("indic_list_languages") : [],
  indicTransliterate: async (
    langCode: string,
    input: string,
    limit?: number
  ): Promise<import("./types").IndicCandidate[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("indic_transliterate", { langCode, input, limit: limit ?? 9 })
      : [],
  indicReverseTransliterate: async (
    langCode: string,
    indicText: string
  ): Promise<string> =>
    callIpc("indic_reverse_transliterate", { langCode, indicText }),
  indicLearnWord: async (
    langCode: string,
    romanKey: string,
    indicWord: string
  ): Promise<void> =>
    shouldUseRemoteOrTauri()
      ? callIpc("indic_learn_word", { langCode, romanKey, indicWord })
      : undefined,
  indicUnlearnWord: async (langCode: string, indicWord: string): Promise<void> =>
    callIpc("indic_unlearn_word", { langCode, indicWord }),
  indicRecentLearned: async (
    langCode: string,
    page = 1,
    pageSize = 40
  ): Promise<import("./types").IndicCandidate[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("indic_recent_learned", { langCode, page, pageSize })
      : [],
  indicTrainFromNcertBook: async (langCode: string, bookId: string): Promise<number> =>
    callIpc("indic_train_from_ncert_book", { langCode, bookId }),
  indicExportGlossary: async (langCode: string, destPath: string): Promise<number> =>
    callIpc("indic_export_glossary", { langCode, destPath }),
  indicImportGlossary: async (langCode: string, sourcePath: string): Promise<number> =>
    callIpc("indic_import_glossary", { langCode, sourcePath }),
  listPreparedNotes: async (
    classId?: string,
    subjectCode?: string
  ): Promise<import("./types").PreparedNoteRecord[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_prepared_notes", {
          classId: classId ?? null,
          subjectCode: subjectCode ?? null,
        })
      : [],
  createPreparedNote: async (args: {
    title: string;
    classId: string;
    subjectCode: string;
    languageCode: string;
    template?: string;
  }): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("create_prepared_note", {
      title: args.title,
      classId: args.classId,
      subjectCode: args.subjectCode,
      languageCode: args.languageCode,
      template: args.template ?? null,
    }),
  readPreparedNoteBytes: async (noteId: string): Promise<number[]> =>
    callIpc("read_prepared_note_bytes", { noteId }),
  readPreparedNoteText: async (noteId: string): Promise<string> =>
    callIpc("read_prepared_note_text", { noteId }),
  readPreparedNoteMarkdown: async (noteId: string): Promise<string> =>
    callIpc("read_prepared_note_markdown", { noteId }),
  savePreparedNoteBytes: async (
    noteId: string,
    rawBytes: number[],
    metadataPatch?: import("./types").PreparedNotePayload
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("save_prepared_note_bytes", {
      noteId,
      rawBytes,
      metadataPatch: metadataPatch ?? null,
    }),
  savePreparedNoteMarkdown: async (
    noteId: string,
    markdown: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("save_prepared_note_markdown", { noteId, markdown }),
  renderPreparedNotePreview: async (
    noteId: string,
    page = 1,
    scale = 1.5
  ): Promise<string> =>
    callIpc("render_prepared_note_preview", { noteId, page, scale }),
  deletePreparedNote: async (noteId: string): Promise<void> =>
    callIpc("delete_prepared_note", { noteId }),
  importNoteDocument: async (
    sourcePath: string,
    classId: string,
    subjectCode: string,
    languageCode: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("import_note_document", { sourcePath, classId, subjectCode, languageCode }),
  exportPreparedNote: async (args: {
    noteId: string;
    format: string;
    destPath: string;
    printMarkup: boolean;
    password?: string;
  }): Promise<{ path: string; format: string; bytes: number }> =>
    callIpc("export_prepared_note", {
      noteId: args.noteId,
      format: args.format,
      destPath: args.destPath,
      printMarkup: args.printMarkup,
      password: args.password ?? null,
    }),
  executeNoteCommands: async (
    noteId: string,
    commands: Array<{ command: string; params?: Record<string, unknown> }>,
    author?: string
  ): Promise<{ ok: boolean; output: string[]; note: import("./types").PreparedNoteRecord }> =>
    callIpc("execute_note_commands", { noteId, commands, author: author ?? null }),
  listNoteEngineCommands: async (
    filter?: string
  ): Promise<{ count: number; commands: unknown[] }> =>
    callIpc("list_note_engine_commands", { filter: filter ?? null }),
  getNotesMcpConfig: async (): Promise<Record<string, unknown>> =>
    callIpc("get_notes_mcp_config"),
  draftNoteFromNcertChapter: async (
    bookId: string,
    chapterId: string,
    languageCode: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("draft_note_from_ncert_chapter", { bookId, chapterId, languageCode }),
  draftNoteFromStudyPlan: async (
    studyPlanId: string,
    languageCode: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("draft_note_from_study_plan", { studyPlanId, languageCode }),
  sendNoteToSlideshow: async (noteId: string, themeId?: string): Promise<string> =>
    callIpc("send_note_to_slideshow", { noteId, themeId: themeId ?? null }),

  // Prepare Notes Studio Upgrades
  listNoteWorkspaces: async (): Promise<import("./types").NoteWorkspaceRecord[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_note_workspaces") : [],
  createNoteWorkspace: async (
    name: string,
    template: string
  ): Promise<import("./types").NoteWorkspaceRecord> =>
    callIpc("create_note_workspace", { name, template }),
  listNoteFolders: async (workspaceId: string): Promise<import("./types").NoteFolderRecord[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_note_folders", { workspaceId }) : [],
  upsertNoteFolder: async (
    id: string | null,
    payload: import("./types").NoteFolderPayload
  ): Promise<import("./types").NoteFolderRecord> =>
    callIpc("upsert_note_folder", { id, payload }),
  deleteNoteFolder: async (folderId: string): Promise<void> =>
    callIpc("delete_note_folder", { folderId }),
  listNoteFilters: async (workspaceId: string): Promise<import("./types").NoteFilterRecord[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_note_filters", { workspaceId }) : [],
  upsertNoteFilter: async (
    id: string | null,
    payload: import("./types").NoteFilterPayload
  ): Promise<import("./types").NoteFilterRecord> =>
    callIpc("upsert_note_filter", { id, payload }),
  deleteNoteFilter: async (filterId: string): Promise<void> =>
    callIpc("delete_note_filter", { filterId }),
  updatePreparedNoteMeta: async (
    noteId: string,
    patch: import("./types").NoteMetaPatch
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("update_prepared_note_meta", { noteId, patch }),
  duplicatePreparedNote: async (noteId: string): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("duplicate_prepared_note", { noteId }),
  gluePreparedNotes: async (
    primaryNoteId: string,
    secondaryNoteId: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("glue_prepared_notes", { primaryNoteId, secondaryNoteId }),
  createNoteSnapshot: async (
    noteId: string,
    label: string,
    content: string
  ): Promise<import("./types").NoteSnapshot> =>
    callIpc("create_note_snapshot", { noteId, label, content }),
  restoreNoteSnapshot: async (
    noteId: string,
    snapshotId: string
  ): Promise<import("./types").PreparedNoteRecord> =>
    callIpc("restore_note_snapshot", { noteId, snapshotId }),
  listNoteBacklinks: async (noteId: string): Promise<import("./types").BacklinkHit[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_note_backlinks", { noteId }) : [],
  analyzeNoteWriting: async (
    text: string,
    languageCode: string,
    includeDeepGrammar = true
  ): Promise<import("./types").NoteWritingAnalysis> =>
    callIpc("analyze_note_writing", { text, languageCode, includeDeepGrammar }),
  applyNoteProofingFix: async (
    text: string,
    issue: import("./types").ProofingIssue
  ): Promise<string> => callIpc("apply_note_proofing_fix", { text, issue }),
  applyNoteWritingTransform: async (text: string, kind: string): Promise<string> =>
    callIpc("apply_note_writing_transform", { text, kind }),
  listNoteWritingHistory: async (days = 7): Promise<import("./types").DailyWritingEntry[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_note_writing_history", { days }) : [],
  recordNoteWritingProgress: async (
    wordsDelta: number,
    totalWords: number,
    sprintMinutes: number
  ): Promise<import("./types").DailyWritingEntry> =>
    callIpc("record_note_writing_progress", { wordsDelta, totalWords, sprintMinutes }),
  getNotePlanner: async (workspaceId: string): Promise<import("./types").NotePlannerPayload> =>
    callIpc("get_note_planner", { workspaceId }),
  saveNotePlanner: async (
    workspaceId: string,
    payload: import("./types").NotePlannerPayload
  ): Promise<import("./types").NotePlannerPayload> =>
    callIpc("save_note_planner", { workspaceId, payload }),
  mountExternalMarkdownFolder: async (
    workspaceId: string,
    folderPath: string
  ): Promise<import("./types").MountFolderResult> =>
    callIpc("mount_external_markdown_folder", { workspaceId, folderPath }),
  createNotesVaultBackup: async (): Promise<import("./types").BackupEntry> =>
    callIpc("create_notes_vault_backup"),
  listNotesVaultBackups: async (): Promise<import("./types").BackupEntry[]> =>
    isTauriRuntime() ? callIpc("list_notes_vault_backups") : [],
  restoreNotesVaultBackup: async (filename: string): Promise<number> =>
    callIpc("restore_notes_vault_backup", { filename }),
  syncNotesVaultToFolder: async (destFolder: string): Promise<string> =>
    callIpc("sync_notes_vault_to_folder", { destFolder }),
  exportCompiledNotes: async (args: {
    scope: "note" | "folder";
    targetId: string;
    format: string;
    stylePreset: string;
    customCss: string;
    destPath: string;
    printMarkup: boolean;
    password?: string;
  }): Promise<{ path: string; format: string; bytes: number; scope: string }> =>
    callIpc("export_compiled_notes", args),
  // MIPA Indic Proofreading & Layout Coalescing
  proofreadIndicPageLayout: async (
    req: import("./types").ProofreadPageRequest
  ): Promise<import("./types").ProofreadPageResult> =>
    callIpc("proofread_indic_page_layout", { req }),
  proofreadIndicText: async (
    text: string,
    langCode?: string | null
  ): Promise<import("./types").ProofreadTextResult> =>
    callIpc("proofread_indic_text", { langCode: langCode ?? null, text }),
  saveIndicProofreadOverride: async (args: {
    langCode: string;
    surfaceForm: string;
    resolvedForm: string;
    action: "join" | "split";
  }): Promise<void> => callIpc("save_indic_proofread_override", args),
  // indic-dict Pure-Rust StarDict Engine & Pack Manager
  stardictListCatalog: async (): Promise<import("./types").StarDictCatalogItem[]> =>
    shouldUseRemoteOrTauri() ? callIpc("stardict_list_catalog") : [],
  stardictListInstalledPacks: async (): Promise<import("./types").StarDictPackRecord[]> =>
    shouldUseRemoteOrTauri() ? callIpc("stardict_list_installed_packs") : [],
  stardictInstallPack: async (packId: string): Promise<import("./types").StarDictPackRecord> =>
    callIpc("stardict_install_pack", { packId }),
  stardictImportLocalPack: async (args: {
    sourcePath: string;
    langCode: string;
    targetLangCode: string;
  }): Promise<import("./types").StarDictPackRecord> =>
    callIpc("stardict_import_local_pack", args),
  stardictScanSystemPacks: async (): Promise<import("./types").StarDictPackRecord[]> =>
    shouldUseRemoteOrTauri() ? callIpc("stardict_scan_system_packs") : [],
  stardictTogglePack: async (args: {
    packId: string;
    enabled: boolean;
    proofreadEnabled: boolean;
  }): Promise<void> => callIpc("stardict_toggle_pack", args),
  stardictRemovePack: async (packId: string): Promise<void> =>
    callIpc("stardict_remove_pack", { packId }),
  stardictLookupWord: async (
    query: string,
    langCode?: string | null,
    limit?: number
  ): Promise<import("./types").StarDictLookupEntry[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("stardict_lookup_word", {
          query,
          langCode: langCode ?? null,
          limit: limit ?? 20,
        })
      : [],
  stardictSuggestHeadwords: async (
    prefix: string,
    langCode?: string | null,
    limit?: number
  ): Promise<import("./types").StarDictSuggestion[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("stardict_suggest_headwords", {
          prefix,
          langCode: langCode ?? null,
          limit: limit ?? 10,
        })
      : [],
  // Pure-Rust PDF Watermark Removal Pre-Pipeline
  cleanPdfWatermarksFast: async (args: {
    sourcePath: string;
    outputPath?: string | null;
  }): Promise<import("./types").WatermarkCleanReport> =>
    callIpc("clean_pdf_watermarks_fast", {
      sourcePath: args.sourcePath,
      outputPath: args.outputPath ?? null,
    }),
  cleanPdfPageImageDeep: async (args: {
    imagePath: string;
    config: import("./types").DeepWatermarkConfig;
  }): Promise<string> => callIpc("clean_pdf_page_image_deep", args),
  batchCleanPdfWatermarks: async (args: {
    sourcePaths: string[];
    outputDir: string;
    mode: "fast" | "deep";
    deepConfig?: import("./types").DeepWatermarkConfig | null;
  }): Promise<import("./types").BatchWatermarkReport> =>
    callIpc("batch_clean_pdf_watermarks", {
      sourcePaths: args.sourcePaths,
      outputDir: args.outputDir,
      mode: args.mode,
      deepConfig: args.deepConfig ?? null,
    }),
  buildDocumentWatermarkProfile: async (
    sampledPages: import("./types").RawPdfTextItem[][]
  ): Promise<string[]> =>
    shouldUseRemoteOrTauri() ? callIpc("build_document_watermark_profile", { sampledPages }) : [],
  // Pure-Rust Sarvam AI Translation (API key stays in Rust/SQLCipher)
  translateTextSarvam: async (req: {
    input: string;
    source_language_code: string;
    target_language_code: string;
    mode?: string | null;
    model?: string | null;
    speaker_gender?: string | null;
    enable_preprocessing?: boolean | null;
    api_key_override?: string | null;
  }): Promise<{ translated_text: string; source_language_code?: string | null }> =>
    callIpc("translate_text_sarvam", { req }),

  // Moodle Parity Milestone 1: Indian Board Gradebook, Rubrics, Completion & Calendar
  seedIndianBoardGradebook: async (
    classId: string,
    subjectCode: string,
    academicYear: string,
    boardScheme: string
  ): Promise<JsonDocument<import("./types").GradebookCategoryPayload>[]> =>
    callIpc("seed_indian_board_gradebook", {
      classId,
      subjectCode,
      academicYear,
      boardScheme,
    }),
  upsertGradebookCategory: async (
    payload: import("./types").GradebookCategoryPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").GradebookCategoryPayload>> =>
    callIpc("upsert_gradebook_category", { id: id ?? null, payload }),
  listGradebookCategories: async (
    classId: string,
    subjectCode: string
  ): Promise<JsonDocument<import("./types").GradebookCategoryPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_gradebook_categories", { classId, subjectCode })
      : [],
  computeWeightedGradebook: async (
    classId: string,
    subjectCode: string,
    academicYear: string
  ): Promise<import("./types").ClassGradebookMatrix> =>
    callIpc("compute_weighted_gradebook", { classId, subjectCode, academicYear }),
  upsertRubric: async (
    payload: import("./types").RubricPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").RubricPayload>> =>
    callIpc("upsert_rubric", { id: id ?? null, payload }),
  listRubrics: async (
    subjectCode?: string
  ): Promise<JsonDocument<import("./types").RubricPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_rubrics", { subjectCode: subjectCode ?? null }) : [],
  applyRubricGrade: async (
    submissionId: string,
    rubricId: string,
    selections: Record<string, number>
  ): Promise<import("./types").RubricScoreResult> =>
    callIpc("apply_rubric_grade", { submissionId, rubricId, selections }),
  upsertActivityCompletion: async (
    classId: string,
    moduleId: string,
    studentId: string,
    status: string,
    scorePct?: number
  ): Promise<JsonDocument<import("./types").ActivityCompletionPayload>> =>
    callIpc("upsert_activity_completion", {
      classId,
      moduleId,
      studentId,
      status,
      scorePct: scorePct ?? null,
    }),
  getClassCompletionMatrix: async (
    classId: string
  ): Promise<import("./types").ClassCompletionMatrix> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_class_completion_matrix", { classId })
      : {
          class_id: classId,
          total_modules: 0,
          total_students: 0,
          overall_completion_pct: 0,
          records: [],
        },
  getUnifiedAcademicCalendar: async (
    fromDate: string,
    toDate: string,
    classId?: string
  ): Promise<import("./types").AcademicCalendarEvent[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_unified_academic_calendar", {
          fromDate,
          toDate,
          classId: classId ?? null,
        })
      : [],
  exportAcademicCalendarIcs: async (
    fromDate: string,
    toDate: string,
    outputPath: string,
    opts?: {
      classId?: string;
      includeExams?: boolean;
      includeAssignments?: boolean;
      includeGazetted?: boolean;
      includeRestricted?: boolean;
      includeSchoolEvents?: boolean;
    }
  ): Promise<string> =>
    callIpc("export_academic_calendar_ics", {
      fromDate,
      toDate,
      outputPath,
      classId: opts?.classId ?? null,
      includeExams: opts?.includeExams ?? true,
      includeAssignments: opts?.includeAssignments ?? true,
      includeGazetted: opts?.includeGazetted ?? true,
      includeRestricted: opts?.includeRestricted ?? true,
      includeSchoolEvents: opts?.includeSchoolEvents ?? true,
    }),
  getAcademicCalendarConfig: async (): Promise<import("./types").AcademicCalendarConfig> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_academic_calendar_config")
      : {
          academic_year: "2026-2027",
          term_start_date: "2026-06-01",
          term_end_date: "2027-04-30",
          region_code: "KA",
          include_central: true,
          include_restricted: true,
          saturday_policy: "second_fourth_off",
          target_instructional_days: 220,
          api_base_url: null,
          last_synced_at: null,
        },
  saveAcademicCalendarConfig: async (
    config: import("./types").AcademicCalendarConfig
  ): Promise<import("./types").AcademicCalendarConfig> =>
    shouldUseRemoteOrTauri() ? callIpc("save_academic_calendar_config", { config }) : config,
  syncIndianHolidays: async (params: {
    regionCode: string;
    academicYear: string;
    termStart: string;
    termEnd: string;
    includeCentral: boolean;
    includeRestricted: boolean;
  }): Promise<import("./types").HolidaySyncResult> =>
    shouldUseRemoteOrTauri()
      ? callIpc("sync_indian_holidays", params)
      : {
          synced_count: 3,
          gazetted_count: 3,
          restricted_count: 0,
          source: "offline_fallback",
          last_synced_at: new Date().toISOString(),
          warning: "Browser preview: using statutory Indian national holidays.",
        },
  getWorkingDaysSummary: async (
    fromDate?: string,
    toDate?: string,
    classId?: string
  ): Promise<import("./types").WorkingDaysSummary> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_working_days_summary", {
          fromDate: fromDate ?? null,
          toDate: toDate ?? null,
          classId: classId ?? null,
        })
      : {
          from_date: fromDate || "2026-06-01",
          to_date: toDate || "2027-04-30",
          total_calendar_days: 334,
          sundays: 48,
          off_saturdays: 22,
          gazetted_holidays_on_workdays: 14,
          restricted_holidays_count: 10,
          vacation_days: 28,
          exam_days: 0,
          net_instructional_days: 222,
          target_instructional_days: 220,
          compliance_status: "on_track",
        },
  checkAcademicDateConflict: async (
    date: string,
    classId?: string
  ): Promise<import("./types").DateConflictCheck> =>
    shouldUseRemoteOrTauri()
      ? callIpc("check_academic_date_conflict", { date, classId: classId ?? null })
      : {
          date,
          is_working_day: true,
          is_weekend: false,
          is_holiday: false,
          holidays: [],
          scheduled_exams_count: 0,
          scheduled_assignments_count: 0,
          warning_message: null,
        },
  getNextUpcomingHoliday: async (
    includeRestricted = false
  ): Promise<import("./types").NextHolidayInfo | null> =>
    shouldUseRemoteOrTauri() ? callIpc("get_next_upcoming_holiday", { includeRestricted }) : null,
  upsertSchoolCalendarEvent: async (
    payload: Record<string, unknown>,
    id?: string
  ): Promise<JsonDocument<Record<string, unknown>>> =>
    callIpc("upsert_school_calendar_event", { id: id ?? null, payload }),
  deleteSchoolCalendarEvent: async (id: string): Promise<boolean> =>
    callIpc("delete_school_calendar_event", { id }),

  // Moodle Parity Milestone 2: Shared Question Banks, XML/GIFT Interop & Peer Workshop
  upsertQuestionBank: async (
    payload: import("./types").QuestionBankPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").QuestionBankPayload>> =>
    callIpc("upsert_question_bank", { id: id ?? null, payload }),
  listQuestionBanks: async (): Promise<JsonDocument<import("./types").QuestionBankPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_question_banks") : [],
  upsertQuestionCategory: async (
    payload: import("./types").QuestionCategoryPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").QuestionCategoryPayload>> =>
    callIpc("upsert_question_category", { id: id ?? null, payload }),
  listQuestionCategories: async (
    bankId?: string
  ): Promise<JsonDocument<import("./types").QuestionCategoryPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_question_categories", { bankId: bankId ?? null }) : [],
  searchSharedQuestions: async (args: {
    query: string;
    bankId?: string;
    categoryId?: string;
    tag?: string;
  }): Promise<JsonDocument<QuestionPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("search_shared_questions", {
          query: args.query,
          bankId: args.bankId ?? null,
          categoryId: args.categoryId ?? null,
          tag: args.tag ?? null,
        })
      : [],
  importMoodleXmlQuestions: async (
    xmlText: string,
    bankId?: string,
    categoryId?: string,
    subjectCode?: string
  ): Promise<JsonDocument<QuestionPayload>[]> =>
    callIpc("import_moodle_xml_questions", {
      xmlText,
      bankId: bankId ?? null,
      categoryId: categoryId ?? null,
      subjectCode: subjectCode ?? null,
    }),
  exportMoodleXmlQuestions: async (bankId?: string): Promise<string> =>
    callIpc("export_moodle_xml_questions", { bankId: bankId ?? null }),
  importGiftQuestions: async (
    giftText: string,
    bankId?: string,
    categoryId?: string,
    subjectCode?: string
  ): Promise<JsonDocument<QuestionPayload>[]> =>
    callIpc("import_gift_questions", {
      giftText,
      bankId: bankId ?? null,
      categoryId: categoryId ?? null,
      subjectCode: subjectCode ?? null,
    }),
  createPeerWorkshop: async (
    assignmentId: string,
    studentIds: string[],
    reviewersPerStudent = 2
  ): Promise<JsonDocument<import("./types").PeerReviewPayload>[]> =>
    callIpc("create_peer_workshop", { assignmentId, studentIds, reviewersPerStudent }),
  listPeerReviews: async (
    assignmentId: string
  ): Promise<JsonDocument<import("./types").PeerReviewPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_peer_reviews", { assignmentId }) : [],
  submitPeerReview: async (
    reviewId: string,
    score: number,
    maxScore: number,
    feedback: string
  ): Promise<JsonDocument<import("./types").PeerReviewPayload>> =>
    callIpc("submit_peer_review", { reviewId, score, maxScore, feedback }),

  // Moodle Parity Milestone 3: Classroom LAN, Forums, Cohorts, Local RBAC & Year Rollover
  startClassroomLanSession: async (
    classId: string,
    activeTestId?: string,
    allowForum = true,
    port = 8420
  ): Promise<import("./types").ClassroomLanSessionStatus> =>
    callIpc("start_classroom_lan_session", {
      classId,
      activeTestId: activeTestId ?? null,
      allowForum,
      port,
    }),
  stopClassroomLanSession: async (): Promise<import("./types").ClassroomLanSessionStatus> =>
    callIpc("stop_classroom_lan_session"),
  getClassroomLanStatus: async (): Promise<import("./types").ClassroomLanSessionStatus> =>
    isTauriRuntime()
      ? callIpc("get_classroom_lan_status")
      : { running: false, allow_forum: true, connected_students: 0 },
  setClassroomLanActiveTest: async (
    activeTestId?: string | null
  ): Promise<import("./types").ClassroomLanSessionStatus> =>
    callIpc("set_classroom_lan_active_test", {
      activeTestId: activeTestId ?? null,
    }),
  listForumPosts: async (
    forumId: string
  ): Promise<JsonDocument<import("./types").ForumPostPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_forum_posts", { forumId }) : [],
  createForumPost: async (
    payload: import("./types").ForumPostPayload
  ): Promise<JsonDocument<import("./types").ForumPostPayload>> =>
    callIpc("create_forum_post", { payload }),
  moderateForumPost: async (
    postId: string,
    moderationStatus: "pending" | "approved" | "hidden"
  ): Promise<JsonDocument<import("./types").ForumPostPayload>> =>
    callIpc("moderate_forum_post", { postId, moderationStatus }),
  upsertCohort: async (
    payload: import("./types").CohortPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").CohortPayload>> =>
    callIpc("upsert_cohort", { id: id ?? null, payload }),
  listCohorts: async (): Promise<JsonDocument<import("./types").CohortPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_cohorts") : [],
  upsertUserProfile: async (
    displayName: string,
    role: string,
    rawPin?: string,
    id?: string
  ): Promise<import("./types").UserProfilePublic> =>
    isTauriRuntime()
      ? callIpc("upsert_user_profile", {
          id: id ?? null,
          displayName,
          role,
          rawPin: rawPin ?? null,
        })
      : tauriApi.adminUpsertStaffProfile({
          id: id ?? null,
          display_name: displayName,
          role: role as import("./types").RoleKey,
          raw_pin: rawPin ?? null,
          assigned_class_ids: [],
          assigned_subjects: [],
          is_active: 1,
          create_linked_teacher: false,
        }),
  listUserProfiles: async (): Promise<import("./types").UserProfilePublic[]> =>
    isTauriRuntime() ? callIpc("list_user_profiles") : devAuthState.profiles,
  switchActiveProfile: async (
    profileId: string,
    pin: string
  ): Promise<import("./types").UserProfilePublic> => {
    if (isTauriRuntime()) {
      return callIpc("switch_active_profile", { profileId, pin });
    }
    const sess = await tauriApi.signInProfile(profileId, pin);
    return (
      devAuthState.profiles.find((p) => p.id === sess.profile_id) ?? devAuthState.profiles[0]
    );
  },
  runAcademicYearRollover: async (
    plan: import("./types").YearRolloverPlan
  ): Promise<import("./types").YearRolloverResult> =>
    callIpc("run_academic_year_rollover", { plan }),

  // Moodle Parity Milestone 4: SCORM/H5P, Open Badges v3, DPDP Tools, Interventions & Local Ollama
  listScormPackages: async (
    classId?: string
  ): Promise<JsonDocument<import("./types").ScormPackagePayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_scorm_packages", { classId: classId ?? null }) : [],
  scormCommitCmi: async (
    cmiData: Record<string, string>,
    studentId?: string,
    packageId?: string,
    courseId?: string
  ): Promise<{ lesson_status: string; raw_score?: number | null; max_score?: number | null }> =>
    callIpc("scorm_commit_cmi", {
      cmiData,
      studentId: studentId ?? null,
      packageId: packageId ?? null,
      courseId: courseId ?? null,
    }),
  exportOpenBadgeV3: async (args: {
    badgeName: string;
    badgeDescription: string;
    recipientDisplay: string;
    issuerSchoolName: string;
  }): Promise<Record<string, unknown>> =>
    callIpc("export_open_badge_v3", args),
  dpdpExportStudentData: async (
    studentId: string,
    outputPath?: string
  ): Promise<Record<string, unknown>> =>
    callIpc("dpdp_export_student_data", { studentId, outputPath: outputPath ?? null }),
  writeBinaryExport: async (destPath: string, bytes: number[]): Promise<string> =>
    callIpc("write_binary_export", { destPath, bytes }),
  dpdpEraseStudentData: async (studentId: string, reason: string): Promise<void> =>
    callIpc("dpdp_erase_student_data", { studentId, reason }),
  upsertInterventionLog: async (
    payload: import("./types").InterventionLogPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").InterventionLogPayload>> =>
    callIpc("upsert_intervention_log", { id: id ?? null, payload }),
  listInterventionLogs: async (
    studentId?: string
  ): Promise<JsonDocument<import("./types").InterventionLogPayload>[]> =>
    shouldUseRemoteOrTauri() ? callIpc("list_intervention_logs", { studentId: studentId ?? null }) : [],
  ollamaGenerateLocal: async (req: {
    model: string;
    prompt: string;
    system?: string;
    endpoint?: string;
  }): Promise<{ model: string; response: string }> =>
    callIpc("ollama_generate_local", { req }),

  // ISO 21001:2025 (EOMS) Quality Management, Inclusive IEP & Audit Center
  eomsGetReadinessReport: async (academicYear: string): Promise<Record<string, unknown>> =>
    shouldUseRemoteOrTauri()
      ? callIpc("eoms_get_readiness_report", { academicYear })
      : { academic_year: academicYear, overall_score_pct: 0, clauses: [], top_blockers: [], open_capa_count: 0, open_major_nc_count: 0 },
  eomsUpsertGovernanceRecord: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_governance_record", { payload }),
  eomsListGovernanceRecords: async (recordKind?: string, academicYear?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_governance_records", { recordKind: recordKind ?? null, academicYear: academicYear ?? null }) : [],
  eomsUpsertPlanningItem: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_planning_item", { payload }),
  eomsListPlanningItems: async (itemKind?: string, status?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_planning_items", { itemKind: itemKind ?? null, status: status ?? null }) : [],
  eomsUpsertEducatorCompetency: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_educator_competency", { payload }),
  eomsGetEducatorCpdSummary: async (academicYear: string): Promise<Array<Record<string, unknown>>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_get_educator_cpd_summary", { academicYear }) : [],
  eomsUpsertDocumentedInfo: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_documented_info", { payload }),
  eomsListDocumentedInfo: async (lifecycleStatus?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_documented_info", { lifecycleStatus: lifecycleStatus ?? null }) : [],
  eomsUpsertExternalProvider: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_external_provider", { payload }),
  eomsListExternalProviders: async (): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_external_providers", {}) : [],
  eomsUpsertStudentIep: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_student_iep", { payload }),
  eomsListStudentIeps: async (classId?: string, academicYear?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_student_ieps", { classId: classId ?? null, academicYear: academicYear ?? null }) : [],
  eomsResolveExamAccommodations: async (studentId: string, baseDurationMins: number): Promise<Record<string, unknown>> =>
    callIpc("eoms_resolve_exam_accommodations", { studentId, baseDurationMins }),
  eomsUpsertAssessmentGovernance: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_assessment_governance", { payload }),
  eomsListAssessmentGovernance: async (govKind?: string, targetEntityId?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_assessment_governance", { govKind: govKind ?? null, targetEntityId: targetEntityId ?? null }) : [],
  eomsCheckGraderCoi: async (graderId: string, studentId: string): Promise<{ has_conflict: boolean; severity: string; reason?: string | null; requires_second_marker: boolean }> =>
    shouldUseRemoteOrTauri()
      ? callIpc("eoms_check_grader_coi", { graderId, studentId })
      : { has_conflict: false, severity: "none", requires_second_marker: false },
  eomsSubmitSatisfactionSurvey: async (payload: Record<string, unknown>) =>
    callIpc("eoms_submit_satisfaction_survey", { payload }),
  eomsGetSatisfactionSummary: async (academicYear: string): Promise<Record<string, unknown>> =>
    shouldUseRemoteOrTauri()
      ? callIpc("eoms_get_satisfaction_summary", { academicYear })
      : { academic_year: academicYear, groups: [], all_groups_covered: false, missing_groups: ["learner", "beneficiary", "staff"] },
  eomsUpsertInternalAudit: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_internal_audit", { payload }),
  eomsListInternalAudits: async (auditCycle?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_internal_audits", { auditCycle: auditCycle ?? null }) : [],
  eomsValidateAuditorIndependence: async (auditorId: string, clauseRef: string, ownerId?: string): Promise<{ independent: boolean; reason?: string | null }> =>
    shouldUseRemoteOrTauri()
      ? callIpc("eoms_validate_auditor_independence", { auditorId, clauseRef, ownerId: ownerId ?? null })
      : { independent: true },
  eomsUpsertCapa: async (payload: Record<string, unknown>) =>
    callIpc("eoms_upsert_capa", { payload }),
  eomsListCapas: async (status?: string): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_capas", { status: status ?? null }) : [],
  eomsGenerateManagementReviewPacket: async (academicYear: string): Promise<Record<string, unknown>> =>
    callIpc("eoms_generate_management_review_packet", { academicYear }),
  eomsSaveManagementReview: async (payload: Record<string, unknown>) =>
    callIpc("eoms_save_management_review", { payload }),
  eomsListManagementReviews: async (): Promise<Array<{ id: string; payload: Record<string, unknown> }>> =>
    shouldUseRemoteOrTauri() ? callIpc("eoms_list_management_reviews", {}) : [],
  eomsQueryAuditTrail: async (filters?: {
    eventType?: string;
    actorId?: string;
    search?: string;
    limit?: number;
  }): Promise<Array<{ id: string; event_type: string; actor_id: string; target_id: string; details: Record<string, unknown>; created_at: string }>> =>
    shouldUseRemoteOrTauri()
      ? callIpc("eoms_query_audit_trail", {
          eventType: filters?.eventType ?? null,
          actorId: filters?.actorId ?? null,
          search: filters?.search ?? null,
          limit: filters?.limit ?? 200,
        })
      : [],
  eomsExportAuditBundle: async (academicYear: string, outputPath: string): Promise<{ output_path: string; sha256_hex: string }> =>
    callIpc("eoms_export_audit_bundle", { academicYear, outputPath }),

  // All-India Class 10/11/12 & JEE/NEET Exam Prep & One-Click Paper Engine
  listIndianExamBoards: async (): Promise<import("./types").IndianExamBoardSpec[]> =>
    shouldUseRemoteOrTauri()
      ? cachedCall("indian_exam_boards", 600_000, () => callIpc("list_indian_exam_boards"))
      : [],
  getSyllabusChapters: async (
    boardCode: string,
    grade: string,
    subjectCode: string
  ): Promise<JsonDocument<import("./types").SyllabusChapterPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_syllabus_chapters", { boardCode, grade, subjectCode })
      : [],
  listPyqPapers: async (filters?: {
    boardCode?: string;
    gradeOrExam?: string;
    subjectCode?: string;
    year?: number;
  }): Promise<JsonDocument<import("./types").PyqPaperPayload>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_pyq_papers", {
          boardCode: filters?.boardCode ?? null,
          gradeOrExam: filters?.gradeOrExam ?? null,
          subjectCode: filters?.subjectCode ?? null,
          year: filters?.year ?? null,
        })
      : [],
  syncOfficialPyqIndex: async (params: {
    boardCode: string;
    gradeOrExam: string;
    fromYear?: number;
    toYear?: number;
  }): Promise<import("./types").PyqSyncResult> =>
    callIpc("sync_official_pyq_index", {
      boardCode: params.boardCode,
      gradeOrExam: params.gradeOrExam,
      fromYear: params.fromYear ?? null,
      toYear: params.toYear ?? null,
    }),
  syncGithubPyqIndex: async (params: {
    boardCode: string;
    gradeOrExam: string;
    fromYear?: number;
    toYear?: number;
  }): Promise<import("./types").PyqSyncResult> =>
    callIpc("sync_github_pyq_index", {
      boardCode: params.boardCode,
      gradeOrExam: params.gradeOrExam,
      fromYear: params.fromYear ?? null,
      toYear: params.toYear ?? null,
    }),
  importPyqPdfPair: async (
    meta: {
      board_code: string;
      state_code?: string | null;
      grade_or_exam: string;
      subject_code: string;
      year: number;
      session_or_set: string;
      language_code?: string;
      total_marks?: number;
      duration_minutes?: number;
    },
    paperPdfPath: string,
    answerKeyPdfPath?: string | null
  ): Promise<JsonDocument<import("./types").PyqPaperPayload>> =>
    callIpc("import_pyq_pdf_pair", {
      meta,
      paperPdfPath,
      answerKeyPdfPath: answerKeyPdfPath ?? null,
    }),
  oneClickGenerateExamPaper: async (
    request: import("./types").GenerateExamPaperRequest
  ): Promise<JsonDocument<import("./types").GeneratedPaperRecord>> =>
    callIpc("one_click_generate_exam_paper", { request }),
  exportGeneratedPaperPdfs: async (
    paperId: string,
    outputDir: string,
    includeAnswerKey = true,
    includeOmr = true
  ): Promise<import("./types").ExportedPaperPdfs> =>
    callIpc("export_generated_paper_pdfs", {
      paperId,
      outputDir,
      includeAnswerKey,
      includeOmr,
    }),
  listGeneratedExamPapers: async (filters?: {
    boardCode?: string;
    gradeOrExam?: string;
  }): Promise<JsonDocument<import("./types").GeneratedPaperRecord>[]> =>
    shouldUseRemoteOrTauri()
      ? callIpc("list_generated_exam_papers", {
          boardCode: filters?.boardCode ?? null,
          gradeOrExam: filters?.gradeOrExam ?? null,
        })
      : [],
  fetchPyqPdfAndIngest: async (
    paperId: string,
    kind: "paper" | "answer_key",
    pdfUrl?: string | null
  ): Promise<{
    paper_id: string;
    kind: string;
    resolved_pdf_url: string;
    local_path: string;
    data_url: string;
    parsed_questions_count: number;
    already_cached: boolean;
    watermark_cleaned: boolean;
  }> =>
    callIpc("fetch_pyq_pdf_and_ingest", {
      paperId,
      kind,
      pdfUrl: pdfUrl ?? null,
    }),
  readPyqPdfDataUrl: async (
    paperId: string,
    kind: "paper" | "answer_key"
  ): Promise<string> =>
    callIpc("read_pyq_pdf_data_url", { paperId, kind }),
  deleteGeneratedExamPaper: async (
    paperId: string,
    deleteQuestions = true
  ): Promise<boolean> =>
    callIpc("delete_generated_exam_paper", { paperId, deleteQuestions }),
  removeQuestionFromGeneratedPaper: async (
    paperId: string,
    questionId: string
  ): Promise<JsonDocument<import("./types").GeneratedPaperRecord>> =>
    callIpc("remove_question_from_generated_paper", { paperId, questionId }),
  sendExamPaperToTestMaker: async (
    paperId: string,
    targetClassId?: string | null
  ): Promise<string> =>
    callIpc("send_exam_paper_to_test_maker", {
      paperId,
      targetClassId: targetClassId ?? null,
    }),

  // Mirage (Cactus Compute, 22MB) Vision & Layout OCR Layer
  checkMirageOcrStatus: async (): Promise<
    import("@/components/pdf/mirageTypes").MirageRuntimeStatus
  > =>
    shouldUseRemoteOrTauri()
      ? callIpc("check_mirage_ocr_status")
      : {
          mirage_available: false,
          model_cached: false,
          telemetry_disabled: true,
          pdftoppm_available: false,
        },
  installMirageVisionModel: async (): Promise<
    import("@/components/pdf/mirageTypes").MirageRuntimeStatus
  > => callIpc("install_mirage_vision_model"),
  runMiragePdfPageOcr: async (params: {
    pdfPath: string;
    pageNumber: number;
    langHint?: string;
    forceRefresh?: boolean;
  }): Promise<import("@/components/pdf/mirageTypes").MiragePageDocument> =>
    callIpc("run_mirage_pdf_page_ocr", {
      pdfPath: params.pdfPath,
      pageNumber: params.pageNumber,
      langHint: params.langHint ?? "auto",
      forceRefresh: params.forceRefresh ?? false,
    }),
  runMiragePdfBatchOcr: async (params: {
    pdfPath: string;
    fromPage: number;
    toPage: number;
    langHint?: string;
  }): Promise<import("@/components/pdf/mirageTypes").MiragePageDocument[]> =>
    callIpc("run_mirage_pdf_batch_ocr", {
      pdfPath: params.pdfPath,
      fromPage: params.fromPage,
      toPage: params.toPage,
      langHint: params.langHint ?? "auto",
    }),
  clearMirageOcrCache: async (pdfPath?: string): Promise<number> =>
    callIpc("clear_mirage_ocr_cache", { pdfPath: pdfPath ?? null }),

  // First-Run Organization & Admin Setup Wizard + Profile Sign-In & RBAC
  getBootstrapAuthState: async (): Promise<import("./types").BootstrapAuthState> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("get_bootstrap_auth_state");
    }
    return {
      vault_initialized: true,
      vault_unlocked: true,
      setup_completed: devAuthState.setupCompleted,
      needs_legacy_migration: false,
      organization_profile: devAuthState.organization,
      active_session: devAuthState.activeSession,
      available_profiles: devAuthState.profiles.filter((p) => p.is_active !== 0),
      require_profile_login_on_launch: devAuthState.requireLogin,
    };
  },
  completeInitialSetup: async (
    input: import("./types").CompleteInitialSetupInput
  ): Promise<import("./types").BootstrapAuthState> => {
    if (isTauriRuntime()) {
      return callIpc("complete_initial_setup", { input });
    }
    const now = new Date().toISOString();
    const adminId = `admin_${Date.now()}`;
    const adminProfile: import("./types").UserProfilePublic = {
      id: adminId,
      display_name: input.admin_name.trim(),
      role: "principal",
      has_pin: true,
      is_active: 1,
      is_primary_admin: true,
      designation: input.admin_designation ?? "Principal / Administrator",
      email: input.admin_email ?? null,
      employee_code: "ADMIN-001",
      linked_teacher_id: null,
      assigned_class_ids: [],
      assigned_subjects: [],
      must_change_pin: false,
      last_login_at: now,
      created_at: now,
      updated_at: now,
    };
    const teachers: import("./types").UserProfilePublic[] = input.initial_teachers.map(
      (t, idx) => ({
        id: `prof_${Date.now()}_${idx}`,
        display_name: t.display_name.trim(),
        role: t.role,
        has_pin: true,
        is_active: 1,
        is_primary_admin: false,
        designation: t.designation ?? null,
        email: t.email ?? null,
        employee_code: `TCH-00${idx + 1}`,
        linked_teacher_id: null,
        assigned_class_ids: [],
        assigned_subjects: t.subjects ?? [],
        must_change_pin: true,
        last_login_at: null,
        created_at: now,
        updated_at: now,
      })
    );
    devAuthState.organization = input.organization;
    devAuthState.profiles = [adminProfile, ...teachers];
    devAuthState.pins.set(adminId, input.admin_pin);
    teachers.forEach((p, i) => devAuthState.pins.set(p.id, input.initial_teachers[i].raw_pin));
    devAuthState.setupCompleted = true;
    devAuthState.requireLogin = input.require_profile_login_on_launch || teachers.length > 0;
    devAuthState.activeSession = devSessionFromProfile(adminProfile);
    return tauriApi.getBootstrapAuthState();
  },
  signInProfile: async (
    profileId: string,
    pin: string
  ): Promise<import("./types").ActiveUserSession> => {
    if (isTauriRuntime()) {
      return callIpc("sign_in_profile", { profileId, pin });
    }
    const profile = devAuthState.profiles.find((p) => p.id === profileId);
    if (!profile) throw new Error("Profile not found.");
    const expected = devAuthState.pins.get(profileId);
    if (expected && expected !== pin.trim()) {
      throw new Error("Incorrect PIN. Please try again.");
    }
    const sess = devSessionFromProfile(profile);
    devAuthState.activeSession = sess;
    return sess;
  },
  signOutProfile: async (): Promise<void> => {
    if (isTauriRuntime()) {
      return callIpc("sign_out_profile");
    }
    devAuthState.activeSession = null;
  },
  getActiveSession: async (): Promise<import("./types").ActiveUserSession | null> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("get_active_session");
    }
    return devAuthState.activeSession;
  },
  updateMyPin: async (
    currentPin: string,
    newPin: string
  ): Promise<import("./types").ActiveUserSession> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("update_my_pin", { currentPin, newPin });
    }
    const cur = devAuthState.activeSession;
    if (!cur) throw new Error("No active session.");
    const expected = devAuthState.pins.get(cur.profile_id);
    if (expected && expected !== currentPin.trim()) {
      throw new Error("Current PIN is incorrect.");
    }
    devAuthState.pins.set(cur.profile_id, newPin.trim());
    const idx = devAuthState.profiles.findIndex((p) => p.id === cur.profile_id);
    if (idx >= 0) {
      devAuthState.profiles[idx] = { ...devAuthState.profiles[idx], must_change_pin: false };
    }
    const next = { ...cur, must_change_pin: false };
    devAuthState.activeSession = next;
    return next;
  },
  adminUpsertStaffProfile: async (
    input: import("./types").AdminUpsertStaffInput
  ): Promise<import("./types").UserProfilePublic> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("admin_upsert_staff_profile", { input });
    }
    const now = new Date().toISOString();
    const id = input.id || `prof_${Date.now()}`;
    const existing = devAuthState.profiles.find((p) => p.id === id);
    const updated: import("./types").UserProfilePublic = {
      id,
      display_name: input.display_name.trim(),
      role: input.role,
      has_pin: Boolean(input.raw_pin?.trim() || existing?.has_pin),
      is_active: input.is_active === 0 ? 0 : 1,
      is_primary_admin: existing?.is_primary_admin ?? false,
      designation: input.designation ?? null,
      email: input.email ?? null,
      employee_code: input.employee_code ?? null,
      linked_teacher_id: input.linked_teacher_id ?? existing?.linked_teacher_id ?? null,
      assigned_class_ids: input.assigned_class_ids,
      assigned_subjects: input.assigned_subjects,
      must_change_pin: existing?.must_change_pin ?? Boolean(input.raw_pin?.trim()),
      last_login_at: existing?.last_login_at ?? null,
      created_at: existing?.created_at ?? now,
      updated_at: now,
    };
    if (input.raw_pin?.trim()) devAuthState.pins.set(id, input.raw_pin.trim());
    const idx = devAuthState.profiles.findIndex((p) => p.id === id);
    if (idx >= 0) devAuthState.profiles[idx] = updated;
    else devAuthState.profiles.push(updated);
    return updated;
  },
  adminDeleteStaffProfile: async (profileId: string): Promise<boolean> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("admin_delete_staff_profile", { profileId });
    }
    const target = devAuthState.profiles.find((p) => p.id === profileId);
    if (!target) return false;
    if (target.is_primary_admin) throw new Error("Primary Admin cannot be deleted.");
    devAuthState.profiles = devAuthState.profiles.filter((p) => p.id !== profileId);
    return true;
  },
  adminResetStaffPin: async (
    profileId: string,
    tempPin: string
  ): Promise<import("./types").UserProfilePublic> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("admin_reset_staff_pin", { profileId, tempPin });
    }
    const idx = devAuthState.profiles.findIndex((p) => p.id === profileId);
    if (idx < 0) throw new Error("Profile not found.");
    devAuthState.pins.set(profileId, tempPin.trim());
    devAuthState.profiles[idx] = {
      ...devAuthState.profiles[idx],
      has_pin: true,
      must_change_pin: true,
    };
    return devAuthState.profiles[idx];
  },
  updateOrganizationProfile: async (
    organization: import("./types").OrganizationProfile,
    requireProfileLoginOnLaunch?: boolean
  ): Promise<import("./types").OrganizationProfile> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("update_organization_profile", {
        organization,
        requireProfileLoginOnLaunch: requireProfileLoginOnLaunch ?? null,
      });
    }
    devAuthState.organization = organization;
    if (typeof requireProfileLoginOnLaunch === "boolean") {
      devAuthState.requireLogin = requireProfileLoginOnLaunch;
    }
    return organization;
  },

  // ── School LAN Wi-Fi Multi-Teacher Host & Client Commands ──────────────────
  schoolLanStart: async (
    port?: number,
    idleTimeoutMins?: number
  ): Promise<SchoolLanHostStatus> =>
    callIpc("school_lan_start", {
      port: port ?? null,
      idleTimeoutMins: idleTimeoutMins ?? null,
    }),
  schoolLanStop: async (): Promise<SchoolLanHostStatus> => callIpc("school_lan_stop"),
  schoolLanGetStatus: async (): Promise<SchoolLanHostStatus> => callIpc("school_lan_get_status"),
  schoolLanRegenerateJoinCode: async (): Promise<SchoolLanHostStatus> =>
    callIpc("school_lan_regenerate_join_code"),
  schoolLanRevokeSession: async (sessionId: string): Promise<SchoolLanHostStatus> =>
    callIpc("school_lan_revoke_session", { sessionId }),
  schoolLanTunnelStart: async (port?: number): Promise<CloudflareTunnelStatus> =>
    callIpc("school_lan_tunnel_start", { port: port ?? null }),
  schoolLanTunnelStop: async (): Promise<CloudflareTunnelStatus> =>
    callIpc("school_lan_tunnel_stop"),
  schoolLanTunnelGetStatus: async (): Promise<CloudflareTunnelStatus> =>
    callIpc("school_lan_tunnel_get_status"),
  schoolLanTunnelInstallCloudflared: async (): Promise<CloudflareTunnelStatus> =>
    callIpc("school_lan_tunnel_install_cloudflared"),
  getCompanionEnginesStatus: async (): Promise<CompanionEnginesStatus> =>
    isTauriRuntime()
      ? callIpc("get_companion_engines_status")
      : {
          deckcraft: {
            id: "deckcraft",
            name: "DeckCraft CLI",
            repo: "storytold/deckcraft",
            installed: false,
            path: null,
            install_dir: "",
          },
          wordcraft: {
            id: "wordcraft",
            name: "WordCraft CLI",
            repo: "storytold/wordcraft",
            installed: false,
            path: null,
            install_dir: "",
          },
        },
  installCompanionEngine: async (
    engine: "deckcraft" | "wordcraft"
  ): Promise<CompanionEnginesStatus> => callIpc("install_companion_engine", { engine }),

  // ── Sunbird ED Indian Education Standards (Schema V21, Phases 1–10) ──
  upsertTaxonomyMapping: async (
    payload: import("./types").TaxonomyMappingPayload
  ): Promise<JsonDocument<import("./types").TaxonomyMappingPayload>> =>
    shouldUseRemoteOrTauri()
      ? callIpc("upsert_taxonomy_mapping", { payload })
      : devUpsert("taxonomy_mappings", payload, `${payload.entity_type}:${payload.entity_id}`),
  getTaxonomyMapping: async (
    entityType: string,
    entityId: string
  ): Promise<JsonDocument<import("./types").TaxonomyMappingPayload> | null> =>
    shouldUseRemoteOrTauri()
      ? callIpc("get_taxonomy_mapping", { entityType, entityId })
      : (devReadTable<import("./types").TaxonomyMappingPayload>("taxonomy_mappings").find(
          (d) => d.payload.entity_type === entityType && d.payload.entity_id === entityId
        ) ?? null),
  searchByTaxonomy: async (
    filter: import("./types").TaxonomySearchFilter
  ): Promise<JsonDocument<import("./types").TaxonomyMappingPayload>[]> => {
    if (shouldUseRemoteOrTauri()) return callIpc("search_by_taxonomy", { filter });
    const rows = devReadTable<import("./types").TaxonomyMappingPayload>("taxonomy_mappings");
    return rows.filter((r) => {
      if (filter.entity_type && r.payload.entity_type !== filter.entity_type) return false;
      if (filter.board) {
        const b = filter.board.toUpperCase();
        const orgMatch = r.payload.organisational_framework.board.toUpperCase() === b;
        const tgtMatch = (r.payload.target_frameworks || []).some((t) => t.board.toUpperCase() === b);
        if (!orgMatch && !tgtMatch) return false;
      }
      return true;
    });
  },

  generateDialCode: async (input: {
    target_entity_type: string;
    target_entity_id: string;
    label: string;
    board_code?: string | null;
    grade?: string | null;
    subject_code?: string | null;
  }): Promise<JsonDocument<import("./types").DialCodePayload>> => {
    if (shouldUseRemoteOrTauri()) return callIpc("generate_dial_code", { input });
    const existing = devReadTable<import("./types").DialCodePayload>("dial_codes").find(
      (d) =>
        d.payload.target_entity_type === input.target_entity_type &&
        d.payload.target_entity_id === input.target_entity_id &&
        d.payload.status === "active"
    );
    if (existing) return existing;
    const b2 = (input.board_code || "MC").replace(/[^A-Z0-9]/gi, "").toUpperCase().slice(0, 2).padEnd(2, "X");
    const g2 = (input.grade || "00").replace(/\D/g, "").slice(0, 2).padStart(2, "0");
    const s3 = (input.subject_code || "GEN").replace(/[^A-Z]/gi, "").toUpperCase().slice(0, 3).padEnd(3, "X");
    const alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let rand4 = "";
    for (let i = 0; i < 4; i++) rand4 += alphabet[Math.floor(Math.random() * alphabet.length)];
    return devUpsert<import("./types").DialCodePayload>("dial_codes", {
      code: `MC-${b2}${g2}-${s3}-${rand4}`,
      target_entity_type: input.target_entity_type,
      target_entity_id: input.target_entity_id,
      label: input.label,
      board_code: input.board_code ?? null,
      grade: input.grade ?? null,
      subject_code: input.subject_code ?? null,
      status: "active",
      scan_count: 0,
      last_scanned_at: null,
    });
  },
  resolveDialCode: async (
    code: string
  ): Promise<JsonDocument<import("./types").DialCodePayload> | null> => {
    if (shouldUseRemoteOrTauri()) return callIpc("resolve_dial_code", { code });
    const norm = code.trim().toUpperCase();
    return (
      devReadTable<import("./types").DialCodePayload>("dial_codes").find(
        (d) => d.payload.code === norm
      ) ?? null
    );
  },
  listDialCodes: async (
    targetEntityType?: string
  ): Promise<JsonDocument<import("./types").DialCodePayload>[]> => {
    if (shouldUseRemoteOrTauri()) {
      return callIpc("list_dial_codes", { targetEntityType: targetEntityType ?? null });
    }
    const rows = devReadTable<import("./types").DialCodePayload>("dial_codes");
    return targetEntityType
      ? rows.filter((d) => d.payload.target_entity_type === targetEntityType)
      : rows;
  },
  revokeDialCode: async (id: string): Promise<boolean> => {
    if (shouldUseRemoteOrTauri()) return callIpc("revoke_dial_code", { id });
    const rows = devReadTable<import("./types").DialCodePayload>("dial_codes");
    const found = rows.find((d) => d.id === id);
    if (!found) return false;
    devUpsert("dial_codes", { ...found.payload, status: "revoked" }, id);
    return true;
  },

  upsertContentCollection: async (
    payload: import("./types").ContentCollectionPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").ContentCollectionPayload>> =>
    callIpc("upsert_content_collection", { id: id ?? null, payload }),
  listContentCollections: async (
    collectionKind?: string
  ): Promise<JsonDocument<import("./types").ContentCollectionPayload>[]> =>
    callIpc("list_content_collections", { collectionKind: collectionKind ?? null }),
  deleteContentCollection: async (id: string): Promise<boolean> =>
    callIpc("delete_content_collection", { id }),

  upsertCourseBatch: async (
    payload: import("./types").CourseBatchPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").CourseBatchPayload>> =>
    callIpc("upsert_course_batch", { id: id ?? null, payload }),
  enrollBatchLearners: async (
    batchId: string,
    learners: Array<{ learner_id: string; learner_type: string; learner_name: string }>
  ): Promise<JsonDocument<import("./types").CourseBatchPayload>> =>
    callIpc("enroll_batch_learners", { batchId, learners }),
  listCourseBatches: async (
    collectionId?: string
  ): Promise<JsonDocument<import("./types").CourseBatchPayload>[]> =>
    callIpc("list_course_batches", { collectionId: collectionId ?? null }),
  evaluateBatchCompletion: async (batchId: string): Promise<{
    batch_id: string;
    completed_count: number;
    merit_count: number;
    cpd_entries_logged: number;
    credentials_issued: number;
  }> => callIpc("evaluate_batch_completion", { batchId }),

  exportQumlQuestionSet: async (params: {
    setName: string;
    questionIds: string[];
    boardCode?: string | null;
    gradeLevel?: number | null;
    subjectCode?: string | null;
  }): Promise<Record<string, unknown>> =>
    callIpc("export_quml_question_set", params),
  importQumlQuestionSet: async (
    rawJson: string,
    commit: boolean
  ): Promise<import("./types").QumlImportResult> =>
    callIpc("import_quml_question_set", { rawJson, commit }),

  importNcertQaBundle: async (params: {
    filePath?: string | null;
    rawContent?: string | null;
    formatHint?: "auto" | "json" | "jsonl" | "csv";
    dryRun: boolean;
  }): Promise<import("./types").NcertQaImportSummary> => {
    if (!shouldUseRemoteOrTauri()) {
      const text = params.rawContent?.trim() ?? "";
      return {
        format_detected: params.formatHint && params.formatHint !== "auto" ? params.formatHint : "json",
        dry_run: params.dryRun,
        total_seen: text ? text.split("\n").filter(Boolean).length : 0,
        imported_count: 0,
        skipped_duplicates: 0,
        diagrams_validated: 0,
        invalid_count: 0,
        warnings: ["Browser preview mode: open desktop MCraft to persist imported Q&A into SQLCipher."],
        sample_stems: [],
      };
    }
    return callIpc("import_ncert_qa_bundle", {
      filePath: params.filePath ?? null,
      rawContent: params.rawContent ?? null,
      formatHint: params.formatHint ?? "auto",
      dryRun: params.dryRun,
    });
  },
  listNcertQaCoverage: async (): Promise<import("./types").NcertQaCoverageRow[]> => {
    if (!shouldUseRemoteOrTauri()) return [];
    return callIpc("list_ncert_qa_coverage");
  },
  renderQuestionDiagramSvg: async (
    diagram: import("./types").QuestionDiagram,
    mode: "question" | "solution" | "print",
    langCode = "en"
  ): Promise<string> => {
    if (!shouldUseRemoteOrTauri()) {
      if (diagram.kind === "excalidraw") {
        return mode === "solution" && diagram.solution_svg
          ? diagram.solution_svg
          : diagram.question_svg;
      }
      if (diagram.kind === "svg") return diagram.svg_markup;
      return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 120"><rect width="320" height="120" fill="#f8fafc" stroke="#cbd5e1"/><text x="160" y="64" text-anchor="middle" font-size="12" fill="#334155">${diagram.alt_text}</text></svg>`;
    }
    return callIpc("render_question_diagram_svg", {
      diagram,
      mode,
      langCode,
    });
  },
  sanitizeExcalidrawDiagramSvgs: async (
    questionSvg: string,
    solutionSvg?: string | null
  ): Promise<{ question_svg: string; solution_svg?: string | null }> => {
    if (!shouldUseRemoteOrTauri()) {
      const strip = (s: string) =>
        s
          .replace(/<script\b[^>]*>[\s\S]*?<\/script\s*>/gi, "")
          .replace(/<foreignObject\b[^>]*>[\s\S]*?<\/foreignObject\s*>/gi, "")
          .replace(/\s+on[a-z]+\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)/gi, "");
      return {
        question_svg: strip(questionSvg),
        solution_svg: solutionSvg ? strip(solutionSvg) : null,
      };
    }
    return callIpc("sanitize_excalidraw_diagram_svgs", {
      questionSvg,
      solutionSvg: solutionSvg ?? null,
    });
  },
  hfListDatasetSplits: async (
    dataset: string,
    hfToken?: string | null
  ): Promise<import("./types").HfDatasetSplitsResult> => {
    if (!shouldUseRemoteOrTauri()) {
      const cleaned = dataset
        .trim()
        .replace(/^https?:\/\/huggingface\.co\/datasets\//, "")
        .replace(/\/+$/, "");
      if (!/^[A-Za-z0-9][A-Za-z0-9_.-]*\/[A-Za-z0-9][A-Za-z0-9_.-]*$/.test(cleaned)) {
        throw new Error("Enter a valid Hugging Face dataset ID in owner/dataset format.");
      }
      const res = await fetch(
        `https://datasets-server.huggingface.co/splits?dataset=${encodeURIComponent(cleaned)}`,
        hfToken?.trim() ? { headers: { Authorization: `Bearer ${hfToken.trim()}` } } : undefined
      );
      if (!res.ok) {
        throw new Error(`Hugging Face /splits failed (HTTP ${res.status}).`);
      }
      const data = (await res.json()) as { splits?: { config: string; split: string }[] };
      return {
        dataset: cleaned,
        splits: (data.splits ?? []).map((s) => ({ config: s.config, split: s.split })),
        total_rows: null,
        note: "Browser preview: fetching metadata live from datasets-server.huggingface.co.",
      };
    }
    return callIpc("hf_list_dataset_splits", {
      dataset,
      hfToken: hfToken?.trim() || null,
    });
  },
  hfFetchAndImportDataset: async (
    request: import("./types").HfDatasetImportRequest
  ): Promise<import("./types").HfDatasetImportResult> => {
    if (!shouldUseRemoteOrTauri()) {
      return {
        dataset: request.dataset,
        config: request.config,
        split: request.split,
        offset: request.offset,
        requested_limit: request.limit,
        rows_fetched: 0,
        num_rows_total: null,
        features: [],
        endpoint_used: "https://datasets-server.huggingface.co/rows",
        summary: {
          format_detected: "hf_jsonl",
          dry_run: request.dry_run,
          total_seen: 0,
          imported_count: 0,
          skipped_duplicates: 0,
          diagrams_validated: 0,
          invalid_count: 0,
          warnings: [
            "Browser preview mode: run desktop MCraft to download and persist Hugging Face rows directly into encrypted SQLCipher.",
          ],
          sample_stems: [],
        },
      };
    }
    return callIpc("hf_fetch_and_import_dataset", { request });
  },

  ensureSchoolSigningKey: async (): Promise<import("./types").IssuerKeySummary> =>
    callIpc("ensure_school_signing_key"),
  exportIssuerPublicKey: async (): Promise<Record<string, unknown>> =>
    callIpc("export_issuer_public_key"),
  issueCredential: async (input: {
    credential_type: string;
    recipient_type: string;
    recipient_id: string;
    recipient_name: string;
    title: string;
    description?: string;
    source_batch_id?: string | null;
    source_collection_id?: string | null;
    score_percent?: number | null;
    cpd_hours?: number | null;
  }): Promise<JsonDocument<import("./types").IssuedCredentialPayload>> =>
    callIpc("issue_credential", { input }),
  verifyCredential: async (
    certCode: string
  ): Promise<import("./types").CredentialVerificationResult> =>
    callIpc("verify_credential", { certCode }),
  revokeCredential: async (certCode: string, reason: string): Promise<boolean> =>
    callIpc("revoke_credential", { certCode, reason }),
  renderCredentialCertificateSvg: async (
    certCode: string,
    verifyBaseUrl?: string
  ): Promise<string> =>
    callIpc("render_credential_certificate_svg", {
      certCode,
      verifyBaseUrl: verifyBaseUrl ?? null,
    }),
  exportCredentialCertificatePdf: async (
    certCode: string,
    outPath: string,
    verifyBaseUrl?: string
  ): Promise<string> =>
    callIpc("export_credential_certificate_pdf", {
      certCode,
      outPath,
      verifyBaseUrl: verifyBaseUrl ?? null,
    }),
  getLearnerPassbook: async (
    recipientType: string,
    recipientId: string
  ): Promise<import("./types").LearnerPassbookData> =>
    callIpc("get_learner_passbook", { recipientType, recipientId }),

  upsertMlProgram: async (
    payload: import("./types").MlProgramPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").MlProgramPayload>> =>
    callIpc("upsert_ml_program", { id: id ?? null, payload }),
  listMlPrograms: async (): Promise<JsonDocument<import("./types").MlProgramPayload>[]> =>
    callIpc("list_ml_programs"),
  upsertMlProject: async (
    payload: import("./types").MlProjectPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").MlProjectPayload>> =>
    callIpc("upsert_ml_project", { id: id ?? null, payload }),
  listMlProjects: async (
    programId?: string
  ): Promise<JsonDocument<import("./types").MlProjectPayload>[]> =>
    callIpc("list_ml_projects", { programId: programId ?? null }),
  upsertMlObservationSurvey: async (
    payload: import("./types").MlObservationSurveyPayload,
    id?: string
  ): Promise<JsonDocument<import("./types").MlObservationSurveyPayload>> =>
    callIpc("upsert_ml_observation_survey", { id: id ?? null, payload }),
  listMlObservationsSurveys: async (
    entryKind?: string
  ): Promise<JsonDocument<import("./types").MlObservationSurveyPayload>[]> =>
    callIpc("list_ml_observations_surveys", { entryKind: entryKind ?? null }),
  createImprovementProjectFromObservation: async (
    observationId: string,
    ownerId: string,
    dueDate?: string
  ): Promise<JsonDocument<import("./types").MlProjectPayload>> =>
    callIpc("create_improvement_project_from_observation", {
      observationId,
      ownerId,
      dueDate: dueDate ?? null,
    }),
  escalateObservationToCapa: async (
    observationId: string,
    ownerId: string,
    dueDate: string,
    severity?: string
  ): Promise<Record<string, unknown>> =>
    callIpc("escalate_observation_to_capa", {
      observationId,
      ownerId,
      dueDate,
      severity: severity ?? "minor",
    }),

  getTelemetrySettings: async (): Promise<import("./types").TelemetrySettings> =>
    callIpc("get_telemetry_settings"),
  updateTelemetrySettings: async (
    settings: import("./types").TelemetrySettings
  ): Promise<import("./types").TelemetrySettings> =>
    callIpc("update_telemetry_settings", { settings }),
  logTelemetryEvent: async (
    event: import("./types").TelemetryEventInput
  ): Promise<void> => {
    try {
      await callIpc("log_telemetry_event", { event });
    } catch {
      // Telemetry is strictly best-effort and never blocks UX
    }
  },
  pruneTelemetryEvents: async (retentionDays?: number): Promise<number> =>
    callIpc("prune_telemetry_events", { retentionDays: retentionDays ?? null }),
  purgeAllTelemetry: async (): Promise<number> => callIpc("purge_all_telemetry"),
  getTelemetrySummary: async (days?: number): Promise<import("./types").TelemetrySummary> =>
    callIpc("get_telemetry_summary", { days: days ?? 30 }),

  submitAssetForReview: async (params: {
    entityType: string;
    entityId: string;
    title: string;
    department?: string;
    comment?: string;
  }): Promise<JsonDocument<import("./types").SourcingReviewPayload>> =>
    callIpc("submit_asset_for_review", params),
  transitionSourcingReview: async (
    reviewId: string,
    nextStage: string,
    comment: string
  ): Promise<JsonDocument<import("./types").SourcingReviewPayload>> =>
    callIpc("transition_sourcing_review", { reviewId, nextStage, comment }),
  listSourcingReviews: async (
    stage?: string
  ): Promise<JsonDocument<import("./types").SourcingReviewPayload>[]> =>
    callIpc("list_sourcing_reviews", { stage: stage ?? null }),

  upsertFormConfig: async (
    payload: import("./types").FormConfigPayload
  ): Promise<JsonDocument<import("./types").FormConfigPayload>> =>
    callIpc("upsert_form_config", { payload }),
  getFormConfig: async (
    formKey: string
  ): Promise<JsonDocument<import("./types").FormConfigPayload> | null> =>
    callIpc("get_form_config", { formKey }),
  listFormConfigs: async (
    moduleScope?: string
  ): Promise<JsonDocument<import("./types").FormConfigPayload>[]> =>
    callIpc("list_form_configs", { moduleScope: moduleScope ?? null }),

  listChatbotFlows: async (): Promise<JsonDocument<import("./types").ChatbotFlowPayload>[]> =>
    callIpc("list_chatbot_flows"),
  stepChatbotFlow: async (
    flowKey: string,
    currentNodeId?: string | null,
    userInput?: string | null
  ): Promise<import("./types").ChatbotStepResult> =>
    callIpc("step_chatbot_flow", {
      flowKey,
      currentNodeId: currentNodeId ?? null,
      userInput: userInput ?? null,
    }),

  lanDiscoverHosts: async (timeoutMs?: number): Promise<DiscoveredLanHost[]> =>
    callIpc("lan_discover_hosts", { timeoutMs: timeoutMs ?? 1500 }),
  lanClientProbeHost: async (hostIp: string, port: number): Promise<LanHostHealth> =>
    callIpc("lan_client_probe_host", { hostIp, port }),
  lanClientVerifyJoinCode: async (
    hostIp: string,
    port: number,
    joinCode: string
  ): Promise<LanStaffProfilePublic[]> =>
    callIpc("lan_client_verify_join_code", { hostIp, port, joinCode }),
  lanClientLogin: async (params: {
    hostIp: string;
    port: number;
    joinCode: string;
    profileId: string;
    pin: string;
    deviceLabel: string;
  }): Promise<LanClientStatus> => callIpc("lan_client_login", params),
  lanClientLogout: async (): Promise<void> => callIpc("lan_client_logout"),
  lanClientGetStatus: async (): Promise<LanClientStatus> => callIpc("lan_client_get_status"),

  // Browser LAN Mode Helpers (same-origin fetch when served from Host PC port 8421)
  detectBrowserLanMode: async (): Promise<{
    mode: "lan_browser";
    school_name: string;
    host_ip: string;
    port: number;
  } | null> => {
    if (isTauriRuntime()) return null;
    try {
      const res = await fetch("/api/lan/mode", { credentials: "include" });
      if (!res.ok) return null;
      const data = (await res.json()) as {
        mode?: string;
        school_name?: string;
        host_ip?: string;
        port?: number;
      };
      if (data.mode === "lan_browser") {
        return {
          mode: "lan_browser",
          school_name: data.school_name || "MCraft School",
          host_ip: data.host_ip || window.location.hostname,
          port: data.port || Number(window.location.port) || 8421,
        };
      }
      return null;
    } catch {
      return null;
    }
  },
  browserLanCheckSession: async (): Promise<{
    user: import("./types").ActiveUserSession;
    school_name: string;
  } | null> => {
    try {
      const res = await fetch("/api/lan/session", { credentials: "include" });
      if (!res.ok) return null;
      const body = (await res.json()) as {
        ok?: boolean;
        user?: import("./types").ActiveUserSession;
        school_name?: string;
      };
      if (body.ok && body.user) {
        return { user: body.user, school_name: body.school_name || "MCraft School" };
      }
      return null;
    } catch {
      return null;
    }
  },
  browserLanVerifyJoinCode: async (
    joinCode: string
  ): Promise<{ school_name: string; profiles: LanStaffProfilePublic[] }> => {
    const res = await fetch("/api/lan/verify-code", {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ join_code: joinCode.trim().replace(/-/g, "") }),
    });
    const body = (await res.json()) as {
      valid?: boolean;
      error?: string;
      school_name?: string;
      profiles?: LanStaffProfilePublic[];
    };
    if (!res.ok || !body.valid) {
      throw new Error(body.error || "Invalid 6-digit School Join Code.");
    }
    return {
      school_name: body.school_name || "MCraft School",
      profiles: body.profiles || [],
    };
  },
  browserLanLogin: async (params: {
    joinCode: string;
    profileId: string;
    pin: string;
    deviceLabel: string;
  }): Promise<{ user: import("./types").ActiveUserSession; school_name: string }> => {
    const res = await fetch("/api/lan/login", {
      method: "POST",
      credentials: "include",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        join_code: params.joinCode.trim().replace(/-/g, ""),
        profile_id: params.profileId,
        pin: params.pin,
        device_label: params.deviceLabel,
        client_kind: "web_browser",
      }),
    });
    const body = (await res.json()) as {
      ok?: boolean;
      error?: string;
      user?: import("./types").ActiveUserSession;
      school_name?: string;
    };
    if (!res.ok || !body.ok || !body.user) {
      throw new Error(body.error || "Sign-in failed.");
    }
    return { user: body.user, school_name: body.school_name || "MCraft School" };
  },
  browserLanLogout: async (): Promise<void> => {
    await fetch("/api/lan/logout", { method: "POST", credentials: "include" }).catch(() => {});
  },

  // ── Hybrid Cloudflare Edge (1-Click Worker + D1 + DO) & Cloud-Folder Bridge ──
  cfGetEdgeStatus: async (): Promise<import("./types").CloudflareEdgeStatus> =>
    shouldUseRemoteOrTauri()
      ? callIpc("cf_get_edge_status")
      : {
          configured: false,
          has_api_token: false,
          has_sync_secret: false,
          config: null,
          ics_feed_url: null,
        },
  cfDeployOneClick: async (
    req: import("./types").CfDeployRequest
  ): Promise<import("./types").CloudflareEdgeStatus> =>
    callIpc("cf_deploy_one_click", { req }),
  cfConnectExistingEdge: async (
    workerUrl: string,
    syncSecret: string
  ): Promise<import("./types").CloudflareEdgeStatus> =>
    callIpc("cf_connect_existing_edge", { workerUrl, syncSecret }),
  cfTestEdgeConnection: async (): Promise<import("./types").CfHealthReport> =>
    callIpc("cf_test_edge_connection"),
  cfDisconnectEdge: async (deleteRemoteWorkerFlag = false): Promise<void> =>
    callIpc("cf_disconnect_edge", { deleteRemoteWorkerFlag }),
  cfPublishCalendarIcs: async (timetableId?: string | null): Promise<string> =>
    callIpc("cf_publish_calendar_ics", { timetableId: timetableId ?? null }),
  cfGetWsConnectInfo: async (): Promise<import("./types").EdgeWsConnectInfo> =>
    isTauriRuntime()
      ? callIpc("cf_get_ws_connect_info")
      : { worker_url: "", ws_base_url: "", sync_secret: "", configured: false },
  cfListChannels: async (): Promise<import("./types").EdgeChannel[]> => {
    if (shouldUseRemoteOrTauri()) return callIpc("cf_list_channels");
    const now = new Date().toISOString();
    return [
      { id: "announcements", name: "announcements", kind: "announcement", created_by: "system", created_at: now },
      { id: "staffroom", name: "staffroom", kind: "public", created_by: "system", created_at: now },
      { id: "exams", name: "exams-coord", kind: "department", created_by: "system", created_at: now },
    ];
  },
  cfCreateChannel: async (name: string, kind: string): Promise<import("./types").EdgeChannel> =>
    shouldUseRemoteOrTauri()
      ? callIpc("cf_create_channel", { name, kind })
      : {
          id: name.trim().toLowerCase().replace(/[^a-z0-9-]/g, "-"),
          name: name.trim().toLowerCase().replace(/[^a-z0-9-]/g, "-"),
          kind,
          created_by: "preview",
          created_at: new Date().toISOString(),
        },
  cfSyncMessages: async (channelId: string): Promise<import("./types").EdgeMessage[]> =>
    shouldUseRemoteOrTauri() ? callIpc("cf_sync_messages", { channelId }) : [],
  cfSendMessage: async (
    channelId: string,
    body: string,
    attachmentRef?: string | null
  ): Promise<import("./types").EdgeMessage> =>
    shouldUseRemoteOrTauri()
      ? callIpc("cf_send_message", { channelId, body, attachmentRef: attachmentRef ?? null })
      : {
          id: `msg_${Date.now()}`,
          channel_id: channelId,
          sender_id: "preview",
          sender_name: "Principal (Preview)",
          sender_role: "principal",
          body,
          attachment_ref: attachmentRef ?? null,
          created_at: new Date().toISOString(),
        },
  cfSyncStickies: async (): Promise<import("./types").EdgeSticky[]> =>
    shouldUseRemoteOrTauri() ? callIpc("cf_sync_stickies") : [],
  cfUpsertSticky: async (
    sticky: import("./types").EdgeSticky
  ): Promise<import("./types").EdgeSticky> =>
    shouldUseRemoteOrTauri() ? callIpc("cf_upsert_sticky", { sticky }) : sticky,
  cloudBridgeDetectFolders: async (): Promise<import("./types").DetectedCloudFolder[]> =>
    isTauriRuntime() ? callIpc("cloud_bridge_detect_folders") : [],
  cloudBridgeGetStatus: async (): Promise<import("./types").CloudBridgeStatus> =>
    isTauriRuntime()
      ? callIpc("cloud_bridge_get_status")
      : {
          configured: false,
          config: null,
          file_count: 0,
          subfolders_ready: false,
          last_change_at: null,
        },
  cloudBridgeSetFolder: async (
    path: string,
    autoBackup: boolean
  ): Promise<import("./types").CloudBridgeStatus> =>
    callIpc("cloud_bridge_set_folder", { path, autoBackup }),
};

// In-memory browser-preview auth state (never persisted to localStorage per DPDP Act 2023)
const devDefaultAdmin: import("./types").UserProfilePublic = {
  id: "dev_admin_01",
  display_name: "Principal (Preview)",
  role: "principal",
  has_pin: true,
  is_active: 1,
  is_primary_admin: true,
  designation: "Principal / Administrator",
  email: null,
  employee_code: "ADMIN-001",
  linked_teacher_id: null,
  assigned_class_ids: [],
  assigned_subjects: [],
  must_change_pin: false,
  last_login_at: null,
  created_at: new Date().toISOString(),
  updated_at: new Date().toISOString(),
};

function devSessionFromProfile(
  p: import("./types").UserProfilePublic
): import("./types").ActiveUserSession {
  return {
    profile_id: p.id,
    display_name: p.display_name,
    role: p.role,
    is_primary_admin: p.is_primary_admin,
    designation: p.designation,
    linked_teacher_id: p.linked_teacher_id,
    assigned_class_ids: p.assigned_class_ids,
    assigned_subjects: p.assigned_subjects,
    must_change_pin: p.must_change_pin,
    permissions:
      p.role === "principal"
        ? [
            "manage_organization",
            "manage_users",
            "manage_vault",
            "dpdp_manage",
            "year_rollover",
            "manage_classes",
            "manage_teachers",
            "purge_student",
            "manage_timetable",
            "manage_rooms",
            "manage_attendance_policy",
            "manage_faculty_attendance",
            "delete_attendance_record",
            "manage_calendar_config",
            "manage_calendar_events",
            "view_eoms",
            "manage_eoms",
            "manage_ai_and_ocr_runtime",
            "manage_demo_data",
            "view_audit_logs",
            "bulk_release_grades",
            "classroom_teach",
          ]
        : p.role === "hod"
        ? [
            "manage_classes",
            "manage_teachers",
            "manage_timetable",
            "manage_faculty_attendance",
            "manage_calendar_events",
            "view_eoms",
            "bulk_release_grades",
            "classroom_teach",
          ]
        : p.role === "class_teacher"
        ? ["bulk_release_grades", "classroom_teach"]
        : ["classroom_teach"],
  };
}

const devAuthState: {
  setupCompleted: boolean;
  requireLogin: boolean;
  organization: import("./types").OrganizationProfile | null;
  profiles: import("./types").UserProfilePublic[];
  pins: Map<string, string>;
  activeSession: import("./types").ActiveUserSession | null;
} = {
  setupCompleted: true,
  requireLogin: false,
  organization: {
    school_name: "MCraft Demo Academy",
    institution_type: "school_k12",
    board_code: "CBSE",
    region_code: "CENTRAL",
    academic_calendar: "april_march",
    academic_year: "2026-2027",
    attendance_threshold: 75,
  },
  profiles: [devDefaultAdmin],
  pins: new Map([["dev_admin_01", "1234"]]),
  activeSession: devSessionFromProfile(devDefaultAdmin),
};
