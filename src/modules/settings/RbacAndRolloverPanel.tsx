import React, { useCallback, useEffect, useState } from "react";
import { Shield, ArrowUpRight, UserPlus, ChevronDown, Check } from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { tauriApi } from "@/lib/tauriApi";
import type { CourseClassPayload, JsonDocument, UserProfilePayload } from "@/lib/types";

const ROLE_OPTIONS = [
  { value: "principal", label: "Principal / Admin" },
  { value: "hod", label: "HOD" },
  { value: "class_teacher", label: "Class Teacher" },
  { value: "subject_teacher", label: "Subject Teacher" },
  { value: "lab_assistant", label: "Lab Assistant" },
] as const;

export const RbacAndRolloverPanel: React.FC = () => {
  const [profiles, setProfiles] = useState<JsonDocument<UserProfilePayload>[]>([]);
  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [displayName, setDisplayName] = useState("");
  const [role, setRole] = useState("subject_teacher");
  const [pin, setPin] = useState("");
  const [sourceClassId, setSourceClassId] = useState("");
  const [targetName, setTargetName] = useState("");
  const [newYear, setNewYear] = useState("2027-2028");
  const [toast, setToast] = useState<string | null>(null);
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

  const handleAddProfile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!displayName.trim()) return;
    await tauriApi.upsertUserProfile(displayName.trim(), role, pin || undefined);
    setDisplayName("");
    setPin("");
    await load();
    setToast("Local role profile saved.");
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
    setToast(`Promoted ${res.promoted_count} student(s). Prior class archived intact.`);
    setTargetName("");
    await load();
  };

  const selectedRoleLabel =
    ROLE_OPTIONS.find((opt) => opt.value === role)?.label ?? "Subject Teacher";
  const selectedSourceClass = classes.find((c) => c.id === sourceClassId);

  return (
    <div className="space-y-4 text-xs">
      {toast && (
        <div className="rounded-[var(--radius-sm)] bg-[var(--status-success-bg)] px-3 py-2 text-[var(--status-success)]">
          {toast}
        </div>
      )}

      <SurfaceCard className="space-y-3.5 p-4">
        <div className="flex items-center gap-2 text-sm font-semibold">
          <Shield className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
          <span>Local RBAC Profiles</span>
        </div>
        <form onSubmit={handleAddProfile} className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 lg:grid-cols-4 lg:items-end">
          <label className="block space-y-1">
            <span className="block text-[10px] font-semibold uppercase tracking-wide text-[var(--text-muted)]">
              Staff Name
            </span>
            <input
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              placeholder="e.g. Mrs. Rao"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium"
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
                className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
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
                    className="absolute start-0 z-30 mt-1.5 w-full min-w-[180px] rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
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
              Optional PIN
            </span>
            <input
              type="password"
              value={pin}
              onChange={(e) => setPin(e.target.value)}
              placeholder="4–6 digits"
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium"
            />
          </label>
          <button
            type="submit"
            className="inline-flex h-9 w-full items-center justify-center gap-1.5 whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
          >
            <UserPlus className="h-3.5 w-3.5 shrink-0" /> Add Profile
          </button>
        </form>
        {profiles.length > 0 && (
          <div className="divide-y divide-[var(--border-subtle)]">
            {profiles.map((p) => (
              <div key={p.id} className="flex items-center justify-between gap-2 py-2">
                <span className="truncate font-medium">{p.payload.display_name}</span>
                <span className="shrink-0 rounded-[var(--radius-sm)] bg-[var(--bg-hover)] px-2 py-0.5 text-[11px] capitalize text-[var(--text-secondary)]">
                  {p.payload.role.replace("_", " ")}
                </span>
              </div>
            ))}
          </div>
        )}
      </SurfaceCard>

      <SurfaceCard className="space-y-3.5 p-4">
        <div className="flex items-center gap-2 text-sm font-semibold">
          <ArrowUpRight className="h-4 w-4 shrink-0 text-[var(--accent-primary)]" />
          <span>Academic Year Promotion &amp; Archive Wizard</span>
        </div>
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
                className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span className={`truncate ${selectedSourceClass ? "" : "text-[var(--text-muted)]"}`}>
                  {selectedSourceClass
                    ? `${selectedSourceClass.payload.name} (${selectedSourceClass.payload.academic_year})`
                    : "Select class…"}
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
                    className="absolute start-0 z-30 mt-1.5 max-h-60 w-full min-w-[210px] overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1 shadow-lg"
                  >
                    {classes.length === 0 ? (
                      <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">
                        No active classes found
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
              className="h-9 w-full rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium tabular-nums"
            />
          </label>
          <button
            type="submit"
            disabled={!sourceClassId || !targetName.trim()}
            className="inline-flex h-9 w-full items-center justify-center whitespace-nowrap rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)] disabled:opacity-50"
          >
            Promote &amp; Archive
          </button>
        </form>
      </SurfaceCard>
    </div>
  );
};
