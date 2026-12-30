import React, { useEffect, useMemo, useState } from "react";
import { X, Wifi, WifiOff, Users, Copy, Check, QrCode, Eye, EyeOff } from "lucide-react";
import { generateLocalQrSvg } from "@/lib/localQrSvg";
import { tauriApi } from "@/lib/tauriApi";
import type { ClassroomLanSessionStatus, CourseClassPayload, JsonDocument, TestExamPayload } from "@/lib/types";

interface ClassroomLanModalProps {
  open: boolean;
  onClose: () => void;
  classId: string;
  activeTestId?: string;
}

export const ClassroomLanModal: React.FC<ClassroomLanModalProps> = ({
  open,
  onClose,
  classId,
  activeTestId,
}) => {
  const [status, setStatus] = useState<ClassroomLanSessionStatus>({
    running: false,
    allow_forum: true,
    connected_students: 0,
  });
  const [tests, setTests] = useState<JsonDocument<TestExamPayload>[]>([]);
  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [selectedTestId, setSelectedTestId] = useState<string>(activeTestId ?? "");
  const [showOtherClasses, setShowOtherClasses] = useState(false);
  const [onlyPublished, setOnlyPublished] = useState(false);
  const [allowForum, setAllowForum] = useState(true);
  const [copiedUrl, setCopiedUrl] = useState(false);
  const [busy, setBusy] = useState(false);
  const [updatingQuiz, setUpdatingQuiz] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setSelectedTestId(activeTestId ?? "");
    setShowOtherClasses(false);
    tauriApi
      .getClassroomLanStatus()
      .then((s) => {
        setStatus(s);
        if (s.running) setSelectedTestId(s.active_test_id ?? "");
      })
      .catch(() => {});
    tauriApi
      .listTestExams()
      .then(setTests)
      .catch(() => setTests([]));
    tauriApi
      .listClasses()
      .then(setClasses)
      .catch(() => setClasses([]));
  }, [open, activeTestId]);

  const classNameById = useMemo(() => {
    const map: Record<string, string> = {};
    for (const c of classes) map[c.id] = c.payload.name;
    return map;
  }, [classes]);

  const visibleTests = useMemo(() => {
    return tests.filter((t) => {
      if (onlyPublished && t.payload.status !== "published") return false;
      if (!showOtherClasses && classId && t.payload.class_id !== classId) return false;
      return true;
    });
  }, [tests, onlyPublished, showOtherClasses, classId]);

  const joinQrSvg = useMemo(() => {
    if (!status.running || !status.join_url) return "";
    try {
      return generateLocalQrSvg(status.join_url, 152);
    } catch {
      return "";
    }
  }, [status.running, status.join_url]);

  if (!open) return null;

  const handleToggle = async () => {
    setBusy(true);
    setErr(null);
    try {
      if (status.running) {
        const s = await tauriApi.stopClassroomLanSession();
        setStatus(s);
      } else {
        const s = await tauriApi.startClassroomLanSession(
          classId,
          selectedTestId || undefined,
          allowForum
        );
        setStatus(s);
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleUpdateLiveQuiz = async (nextId: string) => {
    setUpdatingQuiz(true);
    setErr(null);
    try {
      const updated = await tauriApi.setClassroomLanActiveTest(nextId || null);
      setStatus(updated);
      setSelectedTestId(updated.active_test_id ?? "");
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setUpdatingQuiz(false);
    }
  };

  const activeSharedTest = status.active_test_id
    ? tests.find((t) => t.id === status.active_test_id)
    : undefined;

  const copyJoinUrl = async () => {
    if (!status.join_url) return;
    try {
      await navigator.clipboard.writeText(status.join_url);
      setCopiedUrl(true);
      setTimeout(() => setCopiedUrl(false), 1500);
    } catch {
      // ignore restricted clipboard
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/35 p-4 backdrop-blur-[2px]">
      <div className="w-full max-w-md rounded-[var(--radius-lg)] border border-[var(--border-default)] bg-[var(--bg-surface)]">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-3.5">
          <div className="flex items-center gap-2">
            {status.running ? (
              <Wifi className="h-4 w-4 text-[var(--accent-primary)]" />
            ) : (
              <WifiOff className="h-4 w-4 text-[var(--text-muted)]" />
            )}
            <h2 className="text-sm font-semibold">Zero-Cloud Classroom LAN Session</h2>
          </div>
          <button type="button" onClick={onClose} className="rounded p-1 hover:bg-[var(--bg-hover)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-4 p-5 text-xs">
          {err && (
            <div className="rounded-[var(--radius-sm)] bg-[var(--status-danger-bg)] px-3 py-2 text-[var(--status-danger)]">
              {err}
            </div>
          )}

          {status.running ? (
            <div className="space-y-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-4 text-center">
              <div className="text-[11px] uppercase tracking-wider text-[var(--text-muted)]">
                Session PIN (DPDP no-store active)
              </div>
              <div className="font-mono text-3xl font-bold tracking-[0.25em] tabular-nums text-[var(--accent-primary)]">
                {status.session_pin}
              </div>

              {joinQrSvg && (
                <div className="flex justify-center">
                  <div
                    className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-white p-2"
                    dangerouslySetInnerHTML={{ __html: joinQrSvg }}
                  />
                </div>
              )}

              <div className="flex items-center justify-center gap-1.5 font-mono text-[11px] text-[var(--text-secondary)]">
                <QrCode className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                <span>{status.join_url}</span>
                <button
                  type="button"
                  onClick={() => void copyJoinUrl()}
                  className="rounded p-1 hover:bg-[var(--bg-hover)]"
                  title="Copy student join URL"
                >
                  {copiedUrl ? (
                    <Check className="h-3 w-3 text-emerald-700" />
                  ) : (
                    <Copy className="h-3 w-3" />
                  )}
                </button>
              </div>

              <div className="inline-flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                <Users className="h-3.5 w-3.5" />
                <span className="tabular-nums">{status.connected_students}</span> student(s) connected
              </div>

              {/* Live Student Test Visibility Regulation */}
              <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3 text-left">
                <div className="flex items-center justify-between gap-2">
                  <span className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                    Student Test Visibility (Live)
                  </span>
                  {status.active_test_id ? (
                    <span className="inline-flex items-center gap-1 rounded-full bg-[var(--status-success-bg)] px-2 py-0.5 text-[10px] font-medium text-[var(--status-success)]">
                      <Eye className="h-2.5 w-2.5" /> Sharing 1 Test
                    </span>
                  ) : (
                    <span className="inline-flex items-center gap-1 rounded-full bg-[var(--bg-hover)] px-2 py-0.5 text-[10px] font-medium text-[var(--text-secondary)]">
                      <EyeOff className="h-2.5 w-2.5" /> All Tests Hidden
                    </span>
                  )}
                </div>
                <select
                  value={status.active_test_id ?? ""}
                  disabled={updatingQuiz}
                  onChange={(e) => void handleUpdateLiveQuiz(e.target.value)}
                  className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs disabled:opacity-50"
                >
                  <option value="">Hide all quizzes from students</option>
                  {visibleTests.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.payload.title} [{t.payload.status === "published" ? "Published" : "Draft"}]
                      {showOtherClasses && t.payload.class_id && classNameById[t.payload.class_id]
                        ? ` — ${classNameById[t.payload.class_id]}`
                        : ""}
                    </option>
                  ))}
                  {status.active_test_id &&
                    activeSharedTest &&
                    !visibleTests.some((t) => t.id === activeSharedTest.id) && (
                      <option value={activeSharedTest.id}>
                        {activeSharedTest.payload.title} (Currently shared)
                      </option>
                    )}
                </select>
                <div className="flex flex-wrap items-center justify-between gap-2 text-[10px] text-[var(--text-secondary)]">
                  <div className="flex flex-wrap gap-2">
                    {classId && (
                      <label className="inline-flex cursor-pointer items-center gap-1">
                        <input
                          type="checkbox"
                          checked={showOtherClasses}
                          onChange={(e) => setShowOtherClasses(e.target.checked)}
                          className="accent-[var(--accent-primary)]"
                        />
                        Other classes
                      </label>
                    )}
                    <label className="inline-flex cursor-pointer items-center gap-1">
                      <input
                        type="checkbox"
                        checked={onlyPublished}
                        onChange={(e) => setOnlyPublished(e.target.checked)}
                        className="accent-[var(--accent-primary)]"
                      />
                      Published only
                    </label>
                  </div>
                  {status.active_test_id && (
                    <button
                      type="button"
                      disabled={updatingQuiz}
                      onClick={() => void handleUpdateLiveQuiz("")}
                      className="font-medium text-[var(--status-danger)] hover:underline disabled:opacity-50"
                    >
                      Hide Quiz Now
                    </button>
                  )}
                </div>
              </div>

              <div className="border-t border-[var(--border-subtle)] pt-2.5 text-left">
                <div className="mb-1.5 text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                  Live on Student Wi-Fi
                </div>
                <div className="flex flex-wrap gap-1.5 text-[10px] font-medium text-[var(--accent-primary)]">
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">DIAL QR</span>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">Collections</span>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">
                    QuML Quiz{status.active_test_id ? " (Shared)" : " (Hidden)"}
                  </span>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">My Passbook</span>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">Verify Cert</span>
                  <span className="rounded-full bg-[var(--accent-subtle)] px-2 py-0.5">Study Bot (/bot)</span>
                </div>
              </div>
            </div>
          ) : (
            <div className="space-y-3">
              <div className="space-y-1.5">
                <span className="block font-medium text-[var(--text-secondary)]">
                  Select Single Test Visible to Students (optional)
                </span>
                <select
                  value={selectedTestId}
                  onChange={(e) => setSelectedTestId(e.target.value)}
                  className="w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-2 text-xs"
                >
                  <option value="">Hide all tests (DIAL QR, Collections, Passbook &amp; Study Bot only)</option>
                  {visibleTests.map((t) => (
                    <option key={t.id} value={t.id}>
                      {t.payload.title} [{t.payload.status === "published" ? "Published" : "Draft"}]
                      {showOtherClasses && t.payload.class_id && classNameById[t.payload.class_id]
                        ? ` — ${classNameById[t.payload.class_id]}`
                        : ""}
                    </option>
                  ))}
                </select>
                <div className="flex flex-wrap gap-3 text-[11px] text-[var(--text-secondary)]">
                  {classId && (
                    <label className="inline-flex cursor-pointer items-center gap-1.5">
                      <input
                        type="checkbox"
                        checked={showOtherClasses}
                        onChange={(e) => setShowOtherClasses(e.target.checked)}
                        className="accent-[var(--accent-primary)]"
                      />
                      Show tests from other classes
                    </label>
                  )}
                  <label className="inline-flex cursor-pointer items-center gap-1.5">
                    <input
                      type="checkbox"
                      checked={onlyPublished}
                      onChange={(e) => setOnlyPublished(e.target.checked)}
                      className="accent-[var(--accent-primary)]"
                    />
                    Published only
                  </label>
                </div>
              </div>

              <label className="flex cursor-pointer items-center justify-between rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] px-3.5 py-2.5">
                <span>Allow moderated Q&amp;A forum during session</span>
                <input
                  type="checkbox"
                  checked={allowForum}
                  onChange={(e) => setAllowForum(e.target.checked)}
                  className="accent-[var(--accent-primary)]"
                />
              </label>

              <div className="rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-[11px] text-[var(--text-secondary)]">
                Only the single test you choose here is ever served to students. Unselected tests remain completely hidden on Classroom Wi-Fi.
              </div>
            </div>
          )}

          <button
            type="button"
            disabled={busy}
            onClick={handleToggle}
            className={`w-full rounded-[var(--radius-sm)] px-4 py-2 text-xs font-semibold ${
              status.running
                ? "bg-[var(--status-danger)] text-white"
                : "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
            } disabled:opacity-50`}
          >
            {status.running ? "End Classroom Session" : "Start Classroom Wi-Fi Session"}
          </button>
        </div>
      </div>
    </div>
  );
};
