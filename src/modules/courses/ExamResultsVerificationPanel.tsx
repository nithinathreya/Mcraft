import React, { useEffect, useMemo, useState } from "react";
import {
  Award,
  CheckCircle2,
  ExternalLink,
  KeyRound,
  RefreshCw,
  ShieldCheck,
  AlertCircle,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { openExternalUrl, tauriApi } from "@/lib/tauriApi";
import type {
  ExamBoardProvider,
  ExamVerificationApiConfigView,
  JsonDocument,
  StudentExamVerificationBundle,
  StudentPayload,
} from "@/lib/types";

interface ExamResultsVerificationPanelProps {
  students: JsonDocument<StudentPayload>[];
}

const DOC_LABELS: Record<string, string> = {
  sscer: "Class X / SSLC Marksheet (sscer)",
  hscer: "Class XII / PUC / HSC Marksheet (hscer)",
  spcer: "Passing Certificate (spcer)",
  smcer: "Migration Certificate (smcer)",
};

export const ExamResultsVerificationPanel: React.FC<ExamResultsVerificationPanelProps> = ({
  students,
}) => {
  const [boards, setBoards] = useState<ExamBoardProvider[]>([]);
  const [selectedStudentId, setSelectedStudentId] = useState<string>("");
  const [selectedState, setSelectedState] = useState<string>("National (Central)");
  const [selectedBoardCode, setSelectedBoardCode] = useState<string>("CBSE");
  const [docType, setDocType] = useState<string>("sscer");
  const [rollNo, setRollNo] = useState<string>("");
  const [passingYear, setPassingYear] = useState<string>("2026");
  const [dob, setDob] = useState<string>("");

  const [bundle, setBundle] = useState<StudentExamVerificationBundle | null>(null);
  const [fetching, setFetching] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // API Setu / DigiLocker Credentials config
  const [showConfig, setShowConfig] = useState(false);
  const [apiConfig, setApiConfig] = useState<ExamVerificationApiConfigView>({
    base_url: "https://apisetu.gov.in",
    client_id: "",
    has_api_key: false,
  });
  const [cfgBaseUrl, setCfgBaseUrl] = useState("https://apisetu.gov.in");
  const [cfgClientId, setCfgClientId] = useState("");
  const [cfgApiKey, setCfgApiKey] = useState("");
  const [cfgSavedMsg, setCfgSavedMsg] = useState<string | null>(null);
  const [certMsg, setCertMsg] = useState<string | null>(null);
  const [verifyCodeInput, setVerifyCodeInput] = useState("");

  useEffect(() => {
    Promise.all([
      tauriApi.listExamVerificationBoards(),
      tauriApi.getExamVerificationApiConfig(),
    ])
      .then(([bList, cfg]) => {
        setBoards(bList);
        setApiConfig(cfg);
        setCfgBaseUrl(cfg.base_url);
        setCfgClientId(cfg.client_id);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (students.length > 0 && !students.some((s) => s.id === selectedStudentId)) {
      const first = students[0];
      setSelectedStudentId(first.id);
      setRollNo(first.payload.roll_no);
    }
  }, [students, selectedStudentId]);

  useEffect(() => {
    if (!selectedStudentId) return;
    tauriApi
      .getSavedStudentExamResults(selectedStudentId)
      .then((saved) => setBundle(saved))
      .catch(() => setBundle(null));
  }, [selectedStudentId]);

  const statesList = useMemo(() => {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const b of boards) {
      if (!seen.has(b.state_name)) {
        seen.add(b.state_name);
        out.push(b.state_name);
      }
    }
    return out;
  }, [boards]);

  const boardsInState = useMemo(
    () => boards.filter((b) => b.state_name === selectedState),
    [boards, selectedState]
  );

  const activeBoard = useMemo(
    () => boards.find((b) => b.board_code === selectedBoardCode) ?? boardsInState[0],
    [boards, selectedBoardCode, boardsInState]
  );

  const handleStateChange = (st: string) => {
    setSelectedState(st);
    const firstInState = boards.find((b) => b.state_name === st);
    if (firstInState) {
      setSelectedBoardCode(firstInState.board_code);
      if (firstInState.supported_docs.length > 0) {
        setDocType(firstInState.supported_docs[0]);
      }
    }
  };

  const handleFetchResults = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!selectedStudentId) {
      setErrorMsg("Please enroll/select a student first.");
      return;
    }
    setFetching(true);
    setErrorMsg(null);
    try {
      const res = await tauriApi.fetchStudentExamResults({
        studentId: selectedStudentId,
        boardCode: selectedBoardCode,
        docType,
        rollNo,
        passingYear,
        dob,
      });
      setBundle(res);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setFetching(false);
    }
  };

  const handleSaveApiConfig = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      await tauriApi.saveExamVerificationApiConfig(cfgBaseUrl, cfgClientId, cfgApiKey);
      const updated = await tauriApi.getExamVerificationApiConfig();
      setApiConfig(updated);
      setCfgApiKey("");
      setCfgSavedMsg("API Setu credentials saved in encrypted SQLite.");
      setTimeout(() => setCfgSavedMsg(null), 3500);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  };

  return (
    <div className="space-y-4">
      <SurfaceCard className="p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-semibold flex items-center gap-2">
              <ShieldCheck className="h-4 w-4 text-[var(--accent-primary)]" />
              State-Wise &amp; CBSE Exam Results &amp; Certificate Verification
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              Fetch enrolled student school assessments + verify official Board Marksheets via API Setu / DigiLocker (CBSE, CISCE, NIOS &amp; 18 State Boards)
            </p>
          </div>
          <button
            onClick={() => setShowConfig((v) => !v)}
            className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
          >
            <KeyRound className="h-3.5 w-3.5 text-amber-500" />
            {apiConfig.has_api_key ? "API Setu Key Configured" : "Configure API Setu Key"}
          </button>
        </div>

        {showConfig && (
          <form
            onSubmit={handleSaveApiConfig}
            className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-3.5 space-y-2.5 text-xs"
          >
            <div className="font-semibold text-[var(--text-primary)]">
              API Setu / DigiLocker Partner Credentials (apisetu.gov.in)
            </div>
            <div className="grid grid-cols-1 gap-2 md:grid-cols-3">
              <input
                value={cfgBaseUrl}
                onChange={(e) => setCfgBaseUrl(e.target.value)}
                placeholder="Base URL (https://apisetu.gov.in)"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              />
              <input
                value={cfgClientId}
                onChange={(e) => setCfgClientId(e.target.value)}
                placeholder="Client-ID"
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              />
              <input
                type="password"
                value={cfgApiKey}
                onChange={(e) => setCfgApiKey(e.target.value)}
                placeholder={apiConfig.has_api_key ? "•••••••• (leave blank or enter new key)" : "X-API-Key"}
                className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
              />
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[11px] text-[var(--text-muted)]">
                Stored locally inside MCraft&apos;s SQLCipher-encrypted database.
              </span>
              <button
                type="submit"
                className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 font-medium text-[var(--text-on-accent)]"
              >
                Save Credentials
              </button>
            </div>
            {cfgSavedMsg && (
              <div className="text-[11px] font-medium text-[var(--status-success)]">
                {cfgSavedMsg}
              </div>
            )}
          </form>
        )}

        <form onSubmit={handleFetchResults} className="grid grid-cols-1 gap-3 md:grid-cols-3 text-xs">
          <div className="space-y-1">
            <label className="font-medium text-[var(--text-secondary)]">Enrolled Student</label>
            <select
              value={selectedStudentId}
              onChange={(e) => {
                const sid = e.target.value;
                setSelectedStudentId(sid);
                const stu = students.find((s) => s.id === sid);
                if (stu) setRollNo(stu.payload.roll_no);
              }}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            >
              {students.length === 0 && <option value="">No enrolled students in class</option>}
              {students.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.payload.full_name} (Roll {s.payload.roll_no})
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1">
            <label className="font-medium text-[var(--text-secondary)]">State / Jurisdiction</label>
            <select
              value={selectedState}
              onChange={(e) => handleStateChange(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            >
              {statesList.map((st) => (
                <option key={st} value={st}>
                  {st}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1">
            <label className="font-medium text-[var(--text-secondary)]">Examination Board</label>
            <select
              value={selectedBoardCode}
              onChange={(e) => setSelectedBoardCode(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            >
              {boardsInState.map((b) => (
                <option key={b.board_code} value={b.board_code}>
                  {b.board_code} — {b.board_name}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1">
            <label className="font-medium text-[var(--text-secondary)]">Certificate / Document Type</label>
            <select
              value={docType}
              onChange={(e) => setDocType(e.target.value)}
              className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
            >
              {(activeBoard?.supported_docs ?? ["sscer", "hscer"]).map((d) => (
                <option key={d} value={d}>
                  {DOC_LABELS[d] ?? d}
                </option>
              ))}
            </select>
          </div>

          <div className="grid grid-cols-2 gap-2">
            <div className="space-y-1">
              <label className="font-medium text-[var(--text-secondary)]">Board Roll No</label>
              <input
                value={rollNo}
                onChange={(e) => setRollNo(e.target.value)}
                placeholder="e.g. 12456789"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </div>
            <div className="space-y-1">
              <label className="font-medium text-[var(--text-secondary)]">Passing Year</label>
              <input
                value={passingYear}
                onChange={(e) => setPassingYear(e.target.value)}
                placeholder="2026"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </div>
          </div>

          <div className="flex items-end gap-2">
            <div className="flex-1 space-y-1">
              <label className="font-medium text-[var(--text-secondary)]">DOB (DD-MM-YYYY)</label>
              <input
                value={dob}
                onChange={(e) => setDob(e.target.value)}
                placeholder="15-05-2010"
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5"
              />
            </div>
            <button
              type="submit"
              disabled={fetching || !selectedStudentId}
              className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-semibold text-[var(--text-on-accent)] disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${fetching ? "animate-spin" : ""}`} />
              {fetching ? "Fetching..." : "Fetch & Verify"}
            </button>
          </div>
        </form>

        {errorMsg && (
          <div className="rounded-[var(--radius-md)] bg-rose-50 px-3 py-2 text-xs text-rose-700 dark:bg-rose-950/40 dark:text-rose-300">
            {errorMsg}
          </div>
        )}
      </SurfaceCard>

      {bundle && (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
          {/* Board / Certificate Verification Status */}
          {bundle.board_verification && (
            <SurfaceCard className="p-5 space-y-3 lg:col-span-5">
              <div className="flex items-center justify-between">
                <h3 className="text-sm font-semibold flex items-center gap-1.5">
                  {bundle.board_verification.verification_status === "verified_api_setu" ? (
                    <CheckCircle2 className="h-4 w-4 text-emerald-500" />
                  ) : (
                    <AlertCircle className="h-4 w-4 text-amber-500" />
                  )}
                  {bundle.board_verification.board_code} Verification ({bundle.board_verification.state_name})
                </h3>
                <span className="rounded-full bg-[var(--bg-canvas)] px-2 py-0.5 text-[10px] font-mono">
                  {bundle.board_verification.doc_type}
                </span>
              </div>

              <p className="text-xs text-[var(--text-secondary)]">
                {bundle.board_verification.status_message}
              </p>

              <div className="rounded bg-[var(--bg-canvas)] p-2.5 text-[11px] font-mono space-y-1 text-[var(--text-muted)]">
                <div>Student: {bundle.student_name} (Roll: {bundle.roll_no})</div>
                {bundle.apaar_id && <div>APAAR ID: {bundle.apaar_id}</div>}
                <div className="truncate">Endpoint: {bundle.board_verification.api_endpoint_called}</div>
                <div>Fetched: {new Date(bundle.fetched_at).toLocaleString()}</div>
              </div>

              {bundle.board_verification.raw_certificate_json != null && (
                <pre className="max-h-48 overflow-auto rounded bg-slate-950 p-2.5 text-[11px] text-emerald-300">
                  {JSON.stringify(bundle.board_verification.raw_certificate_json, null, 2)}
                </pre>
              )}

              <button
                onClick={() => openExternalUrl(bundle.board_verification!.official_portal_url)}
                className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <ExternalLink className="h-3.5 w-3.5" />
                Open {bundle.board_verification.board_code} Official Result Portal
              </button>
            </SurfaceCard>
          )}

          {/* Enrolled School Exam Results */}
          <SurfaceCard className="p-5 space-y-3 lg:col-span-7">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-semibold flex items-center gap-1.5">
                <Award className="h-4 w-4 text-[var(--accent-primary)]" />
                Enrolled MCraft Exam Results ({bundle.internal_results.length})
              </h3>
              <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                <button
                  type="button"
                  onClick={async () => {
                    const cred = await tauriApi.issueCredential({
                      credential_type: "completion",
                      recipient_type: "student",
                      recipient_id: bundle.student_id,
                      recipient_name: bundle.student_name,
                      title: "Academic Term Completion Certificate",
                      description: "Verified offline completion credential",
                    });
                    setCertMsg(`Issued Completion Certificate: ${cred.payload.cert_code}`);
                  }}
                  className="rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)]"
                >
                  Issue Completion Cert
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const best = bundle.internal_results.reduce(
                      (m, r) => (r.percentage > m ? r.percentage : m),
                      0
                    );
                    const cred = await tauriApi.issueCredential({
                      credential_type: "merit",
                      recipient_type: "student",
                      recipient_id: bundle.student_id,
                      recipient_name: bundle.student_name,
                      title: "Certificate of Merit",
                      score_percent: best || null,
                    });
                    setCertMsg(`Issued Merit Certificate: ${cred.payload.cert_code}`);
                  }}
                  className="rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-2.5 py-1 font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
                >
                  Issue Merit Cert (Ed25519)
                </button>
              </div>
            </div>
            {certMsg && (
              <div className="rounded-[var(--radius-sm)] border border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] px-3 py-1.5 font-mono text-[11px] text-[var(--accent-primary)]">
                {certMsg}
              </div>
            )}
            <div className="flex items-center gap-2 text-[11px]">
              <input
                value={verifyCodeInput}
                onChange={(e) => setVerifyCodeInput(e.target.value)}
                placeholder="Verify offline cert code (e.g. MC-MRT-…)"
                className="flex-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 font-mono"
              />
              <button
                type="button"
                disabled={!verifyCodeInput.trim()}
                onClick={async () => {
                  const res = await tauriApi.verifyCredential(verifyCodeInput.trim());
                  setCertMsg(`${res.status.toUpperCase()}: ${res.reason}`);
                }}
                className="rounded-[var(--radius-sm)] border border-[var(--border-default)] px-2.5 py-1 font-medium hover:bg-[var(--bg-hover)] disabled:opacity-50"
              >
                Verify Code
              </button>
            </div>
            {bundle.internal_results.length === 0 ? (
              <p className="text-xs text-[var(--text-muted)] py-6 text-center">
                No graded MCraft test submissions recorded for {bundle.student_name} yet.
              </p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-xs">
                  <thead>
                    <tr className="border-b border-[var(--border-subtle)] text-[var(--text-muted)]">
                      <th className="py-2 pr-3">Exam</th>
                      <th className="py-2 pr-3">Subject</th>
                      <th className="py-2 pr-3">Score</th>
                      <th className="py-2 pr-3">%</th>
                      <th className="py-2 pr-3">CBSE Grade</th>
                      <th className="py-2">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {bundle.internal_results.map((r) => (
                      <tr key={r.submission_id} className="border-b border-[var(--border-subtle)]">
                        <td className="py-2 pr-3 font-medium">{r.exam_title}</td>
                        <td className="py-2 pr-3">{r.subject_code}</td>
                        <td className="py-2 pr-3 font-mono">
                          {r.total_score} / {r.max_score}
                        </td>
                        <td className="py-2 pr-3 font-mono">{r.percentage}%</td>
                        <td className="py-2 pr-3 font-semibold tabular-nums text-[var(--accent-primary)]">
                          {r.cbse_grade}
                        </td>
                        <td className="py-2 capitalize">{r.review_status.replace(/_/g, " ")}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </SurfaceCard>
        </div>
      )}
    </div>
  );
};
