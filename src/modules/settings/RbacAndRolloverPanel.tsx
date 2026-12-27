import React, { useCallback, useEffect, useState } from "react";
import {
  Shield,
  ArrowUpRight,
  UserPlus,
  ChevronDown,
  Check,
  KeyRound,
  Trash2,
  Power,
  Pencil,
  X,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { useAppStore } from "@/store/appStore";
import { ROLE_META } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import type { CourseClassPayload, JsonDocument, RoleKey, UserProfilePublic } from "@/lib/types";

const ROLE_OPTIONS: { value: RoleKey; label: string }[] = [
  { value: "principal", label: "Principal / Admin" },
  { value: "hod", label: "HOD / Coordinator" },
  { value: "class_teacher", label: "Class Teacher" },
  { value: "subject_teacher", label: "Subject Teacher" },
  { value: "lab_assistant", label: "Lab Assistant" },
];

export const RbacAndRolloverPanel: React.FC = () => {
  const { activeSession } = useAppStore();
  const [profiles, setProfiles] = useState<UserProfilePublic[]>([]);
  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [displayName, setDisplayName] = useState("");
  const [role, setRole] = useState<RoleKey>("subject_teacher");
  const [designation, setDesignation] = useState("");
  const [pin, setPin] = useState("");
  const [selectedClassIds, setSelectedClassIds] = useState<string[]>([]);
  const [subjectsInput, setSubjectsInput] = useState("");
  const [createLinkedTeacher, setCreateLinkedTeacher] = useState(true);
  const [resetTarget, setResetTarget] = useState<UserProfilePublic | null>(null);
  const [resetPin, setResetPin] = useState("");
  const [sourceClassId, setSourceClassId] = useState("");
  const [targetName, setTargetName] = useState("");
  const [newYear, setNewYear] = useState("2027-2028");
  const [toast, setToast] = useState<{ kind: "ok" | "err"; text: string } | null>(null);
  const [openMenu, setOpenMenu] = useState<"role" | "sourceClass" | null>(null);

  const load = useCallback(async () => {
    const [pList, cList] = await Promise.all([
      tauriApi.listUserProfiles(),
      tauriApi.listClasses(),
    ]);
    setProfiles(pList);
    setClasses(cList.filter((c) => !c.payload.is_archived));
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const resetForm = () => {
    setEditingId(null);
    setDisplayName("");
    setRole("subject_teacher");
    setDesignation("");
    setPin("");
    setSelectedClassIds([]);
    setSubjectsInput("");
    setCreateLinkedTeacher(true);
  };

  const handleSaveProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    setToast(null);
    if (!displayName.trim()) {
      setToast({ kind: "err", text: "Staff display name is required." });
      return;
    }
    if (pin && !/^\d{4,6}$/.test(pin)) {
      setToast({ kind: "err", text: "PIN must be 4 to 6 numeric digits." });
      return;
    }
    try {
      const subjects = subjectsInput
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);
      await tauriApi.adminUpsertStaffProfile({
        id: editingId,
        display_name: displayName.trim(),
        role,
        designation: designation.trim() || null,
        assigned_class_ids: selectedClassIds,
        assigned_subjects: subjects,
        is_active: 1,
        raw_pin: pin.trim() || null,
        create_linked_teacher: !editingId && createLinkedTeacher && role !== "principal",
      });
      resetForm();
      await load();
      setToast({
        kind: "ok",
        text: editingId ? "Staff profile updated." : "Staff profile created.",
      });
    } catch (err) {
      setToast({
        kind: "err",
        text: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const handleToggleActive = async (p: UserProfilePublic) => {
    setToast(null);
    try {
      await tauriApi.adminUpsertStaffProfile({
        id: p.id,
        display_name: p.display_name,
        role: p.role,
        designation: p.designation ?? null,
        email: p.email ?? null,
        employee_code: p.employee_code ?? null,
        linked_teacher_id: p.linked_teacher_id ?? null,
        assigned_class_ids: p.assigned_class_ids,
        assigned_subjects: p.assigned_subjects,
        is_active: p.is_active === 0 ? 1 : 0,
        create_linked_teacher: false,
      });
      await load();
      setToast({
        kind: "ok",
        text: `${p.display_name} ${p.is_active === 0 ? "reactivated" : "deactivated"}.`,
      });
    } catch (err) {
      setToast({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleDeleteProfile = async (p: UserProfilePublic) => {
    setToast(null);
    try {
      await tauriApi.adminDeleteStaffProfile(p.id);
      await load();
      setToast({ kind: "ok", text: `Deleted profile ${p.display_name}.` });
    } catch (err) {
      setToast({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleConfirmResetPin = async () => {
    if (!resetTarget) return;
    if (!/^\d{4,6}$/.test(resetPin)) {
      setToast({ kind: "err", text: "Temporary PIN must be 4 to 6 digits." });
      return;
    }
    try {
      await tauriApi.adminResetStaffPin(resetTarget.id, resetPin);
      setToast({
        kind: "ok",
        text: `PIN reset for ${resetTarget.display_name}. They will be prompted to change it on sign-in.`,
      });
      setResetTarget(null);
      setResetPin("");
      await load();
    } catch (err) {
      setToast({ kind: "err", text: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleRollover = async (e: React.FormEvent) => {
    e.preventDefault();
    const src = classes.find((c) => c.id === sourceClassId);
    if (!src || !targetName.trim()) return;
    const res = await tauriApi.runAcademicYearRollover({
      source_class_id: src.id,
      target_class_name: targetName.trim(),
      target_grade_level: src.payload.grade_level + 1,
      target_section: src.payload.section,
      new_academic_year: newYear,
    });
    setToast({
      kind: "ok",
      text: `Promoted ${res.promoted_count} student(s). Prior class archived intact.`,
    });
    setTargetName("");
    await load();
  };

  const selectedRoleLabel =
    ROLE_OPTIONS.find((opt) => opt.value === role)?.label ?? "Subject Teacher";
  const selectedSourceClass = classes.find((c) => c.id === sourceClassId);

  return (
    <div className="space-y-4 text-xs">
      {toast && (
        <div
          className={`rounded-[var(--radius-sm)] px-3 py-2 ${
            toast.kind === "ok"
              ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
              : "bg-[var(--status-danger-bg)] text-[var(--status-danger)]"
          }`}
        >
          {toast.text}
        </div>
      )}

      <SurfaceCard className="space-y-3.5 p-4">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold">
            <Shield className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
            <span>Staff &amp; Access Control (Local RBAC)</span>
          </div>
          {editingId && (
            <button
              type="button"
              onClick={resetForm}
              className="inline-flex items-center gap-1 text-[11px] font-medium text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            >
              <X className="h-3.5 w-3.5" /> Cancel Edit
            </button>
          )}
        </div>

        <form onSubmit={handleSaveProfile} className="space-y-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3">
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4 lg:items-end">
            <label className="block space-y-1">
              <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Staff Name *
              </span>
              <input
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="e.g. Mrs. Rao"
                className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium"
              />
            </label>
            <div className="space-y-1">
              <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Role
              </span>
              <div className="relative">
                <button
                  type="button"
                  aria-label="Role"
                  aria-haspopup="listbox"
                  aria-expanded={openMenu === "role"}
                  onClick={() => setOpenMenu(openMenu === "role" ? null : "role")}
                  className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                >
                  <span className="truncate">{selectedRoleLabel}</span>
                  <ChevronDown
                    className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                      openMenu === "role" ? "rotate-180" : ""
                    }`}
                  />
                </button>
                {openMenu === "role" && (
                  <>
                    <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                    <div
                      role="listbox"
                      className="absolute start-0 z-30 mt-1.5 w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg sm:min-w-[180px]"
                    >
                      {ROLE_OPTIONS.map((opt) => {
                        const isSelected = opt.value === role;
                        return (
                          <button
                            key={opt.value}
                            type="button"
                            role="option"
                            aria-selected={isSelected}
                            onClick={() => {
                              setRole(opt.value);
                              setOpenMenu(null);
                            }}
                            className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                              isSelected
                                ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                                : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            <span className="truncate">{opt.label}</span>
                            {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                          </button>
                        );
                      })}
                    </div>
                  </>
                )}
              </div>
            </div>
            <label className="block space-y-1">
              <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                {editingId ? "New PIN (optional)" : "Initial PIN (4–6 digits)"}
              </span>
              <input
                type="password"
                inputMode="numeric"
                maxLength={6}
                value={pin}
                onChange={(e) => setPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
                placeholder="4–6 digits"
                className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 font-mono text-xs font-medium"
              />
            </label>
            <button
              type="submit"
              className="inline-flex h-9 w-full items-center justify-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <UserPlus className="h-3.5 w-3.5 shrink-0" />
              {editingId ? "Update Profile" : "Add Profile"}
            </button>
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <input
              value={designation}
              onChange={(e) => setDesignation(e.target.value)}
              placeholder="Designation (optional, e.g., Senior Science Teacher)"
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
            <input
              value={subjectsInput}
              onChange={(e) => setSubjectsInput(e.target.value)}
              placeholder="Assigned subjects (comma-separated, e.g., Physics, Maths)"
              className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs"
            />
          </div>

          {role !== "principal" && classes.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
                Assigned Classes (leave empty for unrestricted view)
              </div>
              <div className="flex flex-wrap gap-1.5">
                {classes.map((c) => {
                  const selected = selectedClassIds.includes(c.id);
                  return (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() =>
                        setSelectedClassIds((prev) =>
                          prev.includes(c.id) ? prev.filter((id) => id !== c.id) : [...prev, c.id]
                        )
                      }
                      className={`rounded-full border px-2.5 py-0.5 text-[11px] font-medium transition ${
                        selected
                          ? "border-[var(--accent-primary)] bg-[var(--bg-active)] text-[var(--accent-primary)]"
                          : "border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                      }`}
                    >
                      {c.payload.name}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {!editingId && role !== "principal" && (
            <label className="flex items-center gap-2 text-[11px] text-[var(--text-secondary)]">
              <input
                type="checkbox"
                checked={createLinkedTeacher}
                onChange={(e) => setCreateLinkedTeacher(e.target.checked)}
              />
              Create linked Faculty directory record (for timetable &amp; attendance auto-scoping)
            </label>
          )}
        </form>

        {resetTarget && (
          <div className="flex flex-wrap items-center gap-2 rounded-[var(--radius-md)] border border-[var(--accent-primary)]/40 bg-[var(--bg-active)] p-2.5">
            <span className="text-xs font-medium">
              Set temporary PIN for <strong>{resetTarget.display_name}</strong>:
            </span>
            <input
              type="password"
              inputMode="numeric"
              maxLength={6}
              value={resetPin}
              onChange={(e) => setResetPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
              placeholder="4–6 digits"
              className="h-7 w-24 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 font-mono text-xs"
            />
            <button
              type="button"
              onClick={handleConfirmResetPin}
              className="h-7 rounded bg-[var(--accent-primary)] px-2.5 text-xs font-medium text-[var(--text-on-accent)]"
            >
              Reset PIN
            </button>
            <button
              type="button"
              onClick={() => {
                setResetTarget(null);
                setResetPin("");
              }}
              className="h-7 rounded border border-[var(--border-default)] px-2 text-xs"
            >
              Cancel
            </button>
          </div>
        )}

        {profiles.length > 0 && (
          <div className="divide-y divide-[var(--border-subtle)]">
            {profiles.map((p) => {
              const isSelf = activeSession?.profile_id === p.id;
              const disabledDelete = p.is_primary_admin || isSelf;
              return (
                <div
                  key={p.id}
                  className={`flex flex-wrap items-center justify-between gap-2 py-2.5 ${
                    p.is_active === 0 ? "opacity-55" : ""
                  }`}
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="truncate font-semibold">{p.display_name}</span>
                      {p.is_primary_admin && (
                        <span className="rounded bg-[var(--bg-active)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--accent-primary)]">
                          Primary
                        </span>
                      )}
                      {p.is_active === 0 && (
                        <span className="rounded bg-[var(--status-danger-bg)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--status-danger)]">
                          Inactive
                        </span>
                      )}
                    </div>
                    <div className="mt-0.5 text-[10px] text-[var(--text-muted)]">
                      {ROLE_META[p.role]?.label ?? p.role}
                      {p.assigned_class_ids.length > 0 &&
                        ` • ${p.assigned_class_ids.length} class(es)`}
                      {p.assigned_subjects.length > 0 && ` • ${p.assigned_subjects.join(", ")}`}
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      title="Edit profile & assigned classes"
                      onClick={() => {
                        setEditingId(p.id);
                        setDisplayName(p.display_name);
                        setRole(p.role);
                        setDesignation(p.designation ?? "");
                        setSelectedClassIds(p.assigned_class_ids);
                        setSubjectsInput(p.assigned_subjects.join(", "));
                        setPin("");
                      }}
                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                    >
                      <Pencil className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title="Reset PIN"
                      onClick={() => {
                        setResetTarget(p);
                        setResetPin("");
                      }}
                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--accent-primary)]"
                    >
                      <KeyRound className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title={p.is_active === 0 ? "Reactivate" : "Deactivate"}
                      disabled={p.is_primary_admin}
                      onClick={() => handleToggleActive(p)}
                      className="rounded p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] disabled:opacity-30"
                    >
                      <Power className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      title={
                        disabledDelete
                          ? "Primary Admin or signed-in profile cannot be deleted"
                          : "Delete profile"
                      }
                      disabled={disabledDelete}
                      onClick={() => handleDeleteProfile(p)}
                      className="rounded p-1 text-[var(--text-muted)] hover:text-[var(--status-danger)] disabled:opacity-30"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </SurfaceCard>

      <SurfaceCard className="space-y-3.5 p-4">
        <div className="flex items-center gap-2 text-sm font-semibold">
          <ArrowUpRight className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
          <span>Academic Year Promotion &amp; Rollover</span>
        </div>
        <p className="text-[11px] leading-relaxed text-[var(--text-secondary)]">
          Safely promotes enrolled students into the next grade section while archiving the previous class and preserving 100% of historical attendance, marks, and HPC records.
        </p>
        <form onSubmit={handleRollover} className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4 lg:items-end">
          <div className="space-y-1">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Source Class
            </span>
            <div className="relative">
              <button
                type="button"
                aria-label="Source Class"
                aria-haspopup="listbox"
                aria-expanded={openMenu === "sourceClass"}
                onClick={() => setOpenMenu(openMenu === "sourceClass" ? null : "sourceClass")}
                className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                <span className="truncate">
                  {selectedSourceClass
                    ? `${selectedSourceClass.payload.name} (${selectedSourceClass.payload.academic_year})`
                    : "Select source class…"}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    openMenu === "sourceClass" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {openMenu === "sourceClass" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setOpenMenu(null)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-60 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg sm:min-w-[220px]"
                  >
                    {classes.length === 0 ? (
                      <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">
                        No active classes yet
                      </div>
                    ) : (
                      classes.map((c) => {
                        const isSelected = c.id === sourceClassId;
                        return (
                          <button
                            key={c.id}
                            type="button"
                            role="option"
                            aria-selected={isSelected}
                            onClick={() => {
                              setSourceClassId(c.id);
                              setOpenMenu(null);
                            }}
                            className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-1.5 text-start text-xs transition ${
                              isSelected
                                ? "bg-[var(--bg-active)] font-medium text-[var(--accent-primary)]"
                                : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                            }`}
                          >
                            <span className="truncate">
                              {c.payload.name} ({c.payload.academic_year})
                            </span>
                            {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                          </button>
                        );
                      })
                    )}
                  </div>
                </>
              )}
            </div>
          </div>
          <label className="block space-y-1">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Target Class Name
            </span>
            <input
              value={targetName}
              onChange={(e) => setTargetName(e.target.value)}
              placeholder="e.g. Class 10-A"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium"
            />
          </label>
          <label className="block space-y-1">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              New Academic Year
            </span>
            <input
              value={newYear}
              onChange={(e) => setNewYear(e.target.value)}
              placeholder="2027-2028"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium"
            />
          </label>
          <button
            type="submit"
            className="inline-flex h-9 w-full items-center justify-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            Promote Cohort
          </button>
        </form>
      </SurfaceCard>
    </div>
  );
};
