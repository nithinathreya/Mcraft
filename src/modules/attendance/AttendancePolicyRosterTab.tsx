import React, { useCallback, useEffect, useState } from "react";
import { Save, Upload, Plus, Trash2, Settings2 } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import { getLocalIsoDate } from "@/utils/localDate";
import type {
  AttendanceHolidayPayload,
  AttendancePolicy,
  BulkRosterImportResult,
  JsonDocument,
} from "@/lib/types";

interface AttendancePolicyRosterTabProps {
  selectedClass: string;
  policy: AttendancePolicy;
  onPolicySaved: (next: AttendancePolicy) => void;
  onRosterImported: () => Promise<void>;
}

export const AttendancePolicyRosterTab: React.FC<AttendancePolicyRosterTabProps> = ({
  selectedClass,
  policy,
  onPolicySaved,
  onRosterImported,
}) => {
  const [draft, setDraft] = useState<AttendancePolicy>(policy);
  const [holidays, setHolidays] = useState<JsonDocument<AttendanceHolidayPayload>[]>([]);
  const [holDate, setHolDate] = useState(() => getLocalIsoDate());
  const [holName, setHolName] = useState("");
  const [csvText, setCsvText] = useState("roll_no,full_name,guardian_name,guardian_phone\n01,Aarav Sharma,Rajesh Sharma,9876543210\n02,Ananya Rao,Kavita Rao,9876501234");
  const [importResult, setImportResult] = useState<BulkRosterImportResult | null>(null);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  useEffect(() => {
    setDraft(policy);
  }, [policy]);

  const loadHolidays = useCallback(async () => {
    setHolidays(await tauriApi.listAttendanceHolidays());
  }, []);

  useEffect(() => {
    loadHolidays();
  }, [loadHolidays]);

  const handleSavePolicy = async (e: React.FormEvent) => {
    e.preventDefault();
    const saved = await tauriApi.saveAttendancePolicy(draft);
    onPolicySaved(saved);
    setSavedMsg("Policy saved.");
    window.setTimeout(() => setSavedMsg(null), 2500);
  };

  const handleAddHoliday = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!holDate || !holName.trim()) return;
    await tauriApi.upsertAttendanceHoliday({
      date: holDate,
      name: holName.trim(),
      kind: "public_holiday",
      academic_year: draft.academic_year,
    });
    setHolName("");
    await loadHolidays();
  };

  const handleImportCsv = async () => {
    const res = await tauriApi.bulkImportClassRosterCsv(selectedClass, csvText);
    setImportResult(res);
    await onRosterImported();
  };

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
      <div className="space-y-4 lg:col-span-6">
        <SurfaceCard className="p-4 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-semibold flex items-center gap-2">
              <Settings2 className="w-4 h-4 text-[var(--accent-primary)]" />
              Attendance Policy Settings
            </h3>
            {savedMsg && <span className="text-xs text-emerald-600 font-medium">{savedMsg}</span>}
          </div>
          <form onSubmit={handleSavePolicy} className="space-y-3 text-xs">
            <div className="grid grid-cols-2 gap-3">
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Min Required % (Board)</span>
                <input
                  type="number"
                  min={50}
                  max={100}
                  value={draft.min_required_pct}
                  onChange={(e) => setDraft({ ...draft, min_required_pct: Number(e.target.value) })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Condonation Floor %</span>
                <input
                  type="number"
                  min={30}
                  max={90}
                  value={draft.condonation_floor_pct}
                  onChange={(e) => setDraft({ ...draft, condonation_floor_pct: Number(e.target.value) })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Late Rule</span>
                <select
                  value={draft.late_policy}
                  onChange={(e) => setDraft({ ...draft, late_policy: e.target.value as AttendancePolicy["late_policy"] })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                >
                  <option value="count_present">Count as Present</option>
                  <option value="half_day">Count as Half Day (0.5)</option>
                  <option value="n_lates_one_absent">N Lates = 1 Absent</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Lates per Absent</span>
                <input
                  type="number"
                  min={1}
                  max={10}
                  value={draft.lates_per_absent}
                  onChange={(e) => setDraft({ ...draft, lates_per_absent: Number(e.target.value) })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Consecutive Absent Alert (days)</span>
                <input
                  type="number"
                  min={1}
                  max={15}
                  value={draft.consecutive_absent_alert_days}
                  onChange={(e) => setDraft({ ...draft, consecutive_absent_alert_days: Number(e.target.value) })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
              </label>
              <label className="space-y-1">
                <span className="text-[var(--text-secondary)]">Academic Year</span>
                <input
                  value={draft.academic_year}
                  onChange={(e) => setDraft({ ...draft, academic_year: e.target.value })}
                  className="w-full rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
                />
              </label>
            </div>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={draft.excused_counts_as_present}
                onChange={(e) => setDraft({ ...draft, excused_counts_as_present: e.target.checked })}
              />
              <span>Count Excused leave as Present in effective %</span>
            </label>
            <button
              type="submit"
              className="inline-flex items-center gap-1.5 rounded-md bg-[var(--accent-primary)] px-3 py-1.5 font-semibold text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <Save className="w-3.5 h-3.5" /> Save Policy
            </button>
          </form>
        </SurfaceCard>

        <SurfaceCard className="p-4 space-y-3">
          <h3 className="text-sm font-semibold">Holiday Calendar (Excluded from Denominator)</h3>
          <form onSubmit={handleAddHoliday} className="flex flex-wrap gap-2 text-xs">
            <input
              type="date"
              value={holDate}
              onChange={(e) => setHolDate(e.target.value)}
              className="rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1.5"
            />
            <input
              value={holName}
              onChange={(e) => setHolName(e.target.value)}
              placeholder="Holiday name (e.g. Republic Day)"
              className="flex-1 min-w-[140px] rounded-md border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1.5"
            />
            <button
              type="submit"
              className="inline-flex items-center gap-1 rounded-md bg-emerald-600 px-3 py-1.5 font-medium text-white hover:bg-emerald-700"
            >
              <Plus className="w-3.5 h-3.5" /> Add
            </button>
          </form>
          <div className="divide-y divide-[var(--border-subtle)] max-h-48 overflow-y-auto text-xs">
            {holidays.map((h) => (
              <div key={h.id} className="flex items-center justify-between py-2">
                <span>
                  <strong className="font-mono">{h.payload.date}</strong> — {h.payload.name}
                </span>
                <button
                  type="button"
                  onClick={async () => {
                    await tauriApi.deleteAttendanceHoliday(h.id);
                    await loadHolidays();
                  }}
                  className="p-1 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/30 rounded"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            ))}
          </div>
        </SurfaceCard>
      </div>

      <div className="lg:col-span-6">
        <SurfaceCard className="p-4 space-y-3">
          <h3 className="text-sm font-semibold flex items-center gap-2">
            <Upload className="w-4 h-4 text-emerald-500" />
            Bulk CSV Student Roster Import
          </h3>
          <p className="text-[11px] text-[var(--text-muted)]">
            Format: <code>roll_no, full_name, guardian_name, guardian_phone</code> (header row optional).
          </p>
          <textarea
            value={csvText}
            onChange={(e) => setCsvText(e.target.value)}
            rows={10}
            className="w-full rounded-lg border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2.5 font-mono text-xs"
          />
          <button
            type="button"
            onClick={handleImportCsv}
            className="inline-flex items-center gap-1.5 rounded-md bg-emerald-600 px-4 py-2 text-xs font-semibold text-white hover:bg-emerald-700"
          >
            <Upload className="w-3.5 h-3.5" /> Import Roster into Class
          </button>
          {importResult && (
            <div className="rounded-lg border border-emerald-300/60 bg-emerald-50 dark:bg-emerald-950/30 p-3 text-xs">
              Imported <strong>{importResult.imported}</strong> students (Skipped: {importResult.skipped}).
              {importResult.errors.length > 0 && (
                <div className="mt-1 text-rose-600">{importResult.errors.join("; ")}</div>
              )}
            </div>
          )}
        </SurfaceCard>
      </div>
    </div>
  );
};
