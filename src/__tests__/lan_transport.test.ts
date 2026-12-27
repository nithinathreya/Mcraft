import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const { invokeMock, mockStorage } = vi.hoisted(() => {
  const store = new Map<string, string>();
  const storage = {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => {
      store.set(k, v);
    },
    removeItem: (k: string) => {
      store.delete(k);
    },
    clear: () => {
      store.clear();
    },
    key: (i: number) => Array.from(store.keys())[i] ?? null,
    get length() {
      return store.size;
    },
  };
  const g = globalThis as unknown as Record<string, unknown>;
  if (!g.document) {
    g.document = {
      documentElement: { dir: "ltr", lang: "en", classList: { add: () => {}, remove: () => {} } },
    };
  }
  if (!g.localStorage) {
    g.localStorage = storage;
  }
  if (!g.window) {
    g.window = { localStorage: storage };
  }
  return { invokeMock: vi.fn(), mockStorage: store };
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

import { useAppStore } from "@/store/appStore";
import { buildQrSvgPath, generateQrMatrix } from "@/lib/localQrSvg";
import { callIpc, getTransportMode } from "@/lib/tauriApi";

const SAMPLE_SESSION = {
  profile_id: "prof_t1",
  display_name: "Anita Sharma",
  role: "class_teacher" as const,
  is_primary_admin: false,
  assigned_class_ids: ["cls_10a"],
  assigned_subjects: ["Science"],
  must_change_pin: false,
  permissions: ["bulk_release_grades", "classroom_teach"] as const,
};

describe("School LAN Transport Layer & Zero-PII Guarantees", () => {
  const originalFetch = globalThis.fetch;

  beforeEach(() => {
    invokeMock.mockReset();
    localStorage.clear();
    useAppStore.setState({
      transportMode: "local_tauri",
      lanClient: null,
      lanHost: null,
      activeSession: null,
      lanNotice: null,
    });
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  afterEach(() => {
    globalThis.fetch = originalFetch;
    delete (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__;
  });

  it("routes callIpc directly to Tauri invoke in local_tauri mode", async () => {
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    invokeMock.mockResolvedValueOnce([{ id: "cls_1" }]);

    expect(getTransportMode()).toBe("local_tauri");
    const res = await callIpc<{ id: string }[]>("list_classes", {});
    expect(invokeMock).toHaveBeenCalledWith("list_classes", {});
    expect(res).toEqual([{ id: "cls_1" }]);
  });

  it("routes callIpc through lan_client_invoke in lan_desktop_client mode", async () => {
    (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
    useAppStore.setState({
      transportMode: "lan_desktop_client",
      lanClient: {
        connected: true,
        host_url: "http://192.168.1.10:8421",
        school_name: "Kaveri Public School",
        host_ip: "192.168.1.10",
        port: 8421,
        signed_in_user: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
      },
      activeSession: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
    });
    invokeMock.mockResolvedValueOnce([{ id: "stu_1" }]);

    expect(getTransportMode()).toBe("lan_desktop_client");
    const res = await callIpc<{ id: string }[]>("list_students", { classId: "cls_10a" });
    expect(invokeMock).toHaveBeenCalledWith("lan_client_invoke", {
      cmd: "list_students",
      args: { classId: "cls_10a" },
    });
    expect(res).toEqual([{ id: "stu_1" }]);
  });

  it("routes callIpc to same-origin fetch /api/lan/rpc in lan_browser_client mode", async () => {
    const fetchMock = vi.fn().mockResolvedValueOnce({
      ok: true,
      status: 200,
      json: async () => ({ ok: true, data: [{ id: "cls_10a" }] }),
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    useAppStore.setState({
      transportMode: "lan_browser_client",
      activeSession: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
    });

    expect(getTransportMode()).toBe("lan_browser_client");
    const res = await callIpc<{ id: string }[]>("list_classes");
    expect(fetchMock).toHaveBeenCalledWith(
      "/api/lan/rpc",
      expect.objectContaining({
        method: "POST",
        credentials: "include",
        body: JSON.stringify({ cmd: "list_classes", args: {} }),
      })
    );
    expect(res).toEqual([{ id: "cls_10a" }]);
  });

  it("clears in-memory session and sets notice on HTTP 401 expiry/revocation", async () => {
    const fetchMock = vi.fn().mockResolvedValueOnce({
      ok: false,
      status: 401,
      json: async () => ({ ok: false, error: "Session revoked" }),
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    useAppStore.setState({
      transportMode: "lan_browser_client",
      activeSession: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
    });

    await expect(callIpc("list_classes")).rejects.toThrow(/session ended/i);
    const st = useAppStore.getState();
    expect(st.activeSession).toBeNull();
    expect(st.lanClient).toBeNull();
    expect(st.lanNotice).toMatch(/session ended/i);
  });

  it("never stores student PII or session tokens in localStorage during LAN usage", () => {
    useAppStore.setState({
      transportMode: "lan_browser_client",
      activeSession: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
      lanClient: {
        connected: true,
        host_url: "http://192.168.1.10:8421",
        school_name: "Kaveri Public School",
        host_ip: "192.168.1.10",
        port: 8421,
        signed_in_user: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
      },
    });
    const dump = JSON.stringify(Object.fromEntries(mockStorage.entries()));
    expect(dump).not.toContain("Anita Sharma");
    expect(dump).not.toContain("prof_t1");
    expect(dump).not.toContain("mcraft_lan_token");
  });

  it("generates a real square QR SVG matrix locally with zero network calls", () => {
    const matrix = generateQrMatrix("http://192.168.1.10:8421");
    expect(matrix.length).toBeGreaterThanOrEqual(21);
    expect(matrix.every((row) => row.length === matrix.length)).toBe(true);
    // Top-left finder corner must be dark
    expect(matrix[0][0]).toBe(true);
    expect(matrix[3][3]).toBe(true);
    const svgPath = buildQrSvgPath(matrix);
    expect(svgPath.length).toBeGreaterThan(100);
  });

  it("routes all core feature tauriApi methods through /api/lan/rpc in browser LAN mode", async () => {
    const calls: string[] = [];
    const fetchMock = vi.fn().mockImplementation(async (_url: string, init?: RequestInit) => {
      const body = JSON.parse(String(init?.body ?? "{}")) as { cmd: string };
      calls.push(body.cmd);
      return {
        ok: true,
        status: 200,
        json: async () => ({ ok: true, data: [] }),
      };
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    useAppStore.setState({
      transportMode: "lan_browser_client",
      activeSession: { ...SAMPLE_SESSION, permissions: [...SAMPLE_SESSION.permissions] },
    });

    const { tauriApi } = await import("@/lib/tauriApi");
    await tauriApi.listTimetables();
    await tauriApi.listQuestions();
    await tauriApi.listTestExams();
    await tauriApi.listStudyPlans();
    await tauriApi.listMindMaps();
    await tauriApi.listNcertBooks();
    await tauriApi.listPreparedNotes();
    await tauriApi.listSlideDecks();
    await tauriApi.getUnifiedAcademicCalendar("2026-04-01", "2027-03-31");
    await tauriApi.getAdminAttendanceOverview("2026-12-27");
    await tauriApi.getBootstrapAuthState();
    await tauriApi.getDashboardBootstrap(undefined, true);
    await tauriApi.listIndianExamBoards();
    await tauriApi.checkMirageOcrStatus();
    await tauriApi.indicListLanguages();
    await tauriApi.cfGetEdgeStatus();
    await tauriApi.cfListChannels();
    await tauriApi.cfSyncMessages("staffroom");
    await tauriApi.cfSendMessage("staffroom", "Hello staffroom");
    await tauriApi.cfSyncStickies();

    expect(calls).toEqual(
      expect.arrayContaining([
        "list_timetables",
        "list_questions",
        "list_test_exams",
        "list_study_plans",
        "list_mind_maps",
        "list_ncert_books",
        "list_prepared_notes",
        "list_slide_decks",
        "get_unified_academic_calendar",
        "get_admin_attendance_overview",
        "get_bootstrap_auth_state",
        "get_dashboard_bootstrap",
        "list_indian_exam_boards",
        "check_mirage_ocr_status",
        "indic_list_languages",
        "cf_get_edge_status",
        "cf_list_channels",
        "cf_sync_messages",
        "cf_send_message",
        "cf_sync_stickies",
      ])
    );
  });
});
