import type { ActiveUserSession, PermissionKey, RoleKey } from "./types";
import type { ModuleId } from "@/store/appStore";

export const ALL_PERMISSIONS: PermissionKey[] = [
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
];

export const PERMISSIONS_BY_ROLE: Record<RoleKey, PermissionKey[]> = {
  principal: ALL_PERMISSIONS,
  hod: [
    "manage_classes",
    "manage_teachers",
    "manage_timetable",
    "manage_faculty_attendance",
    "manage_calendar_events",
    "view_eoms",
    "bulk_release_grades",
    "classroom_teach",
  ],
  class_teacher: ["bulk_release_grades", "classroom_teach"],
  subject_teacher: ["classroom_teach"],
  lab_assistant: ["classroom_teach"],
};

export const ROLE_META: Record<
  RoleKey,
  { label: string; shortLabel: string; tier: "admin" | "coordinator" | "teacher" | "lab" }
> = {
  principal: { label: "Principal / Admin", shortLabel: "Admin", tier: "admin" },
  hod: { label: "HOD / Coordinator", shortLabel: "HOD", tier: "coordinator" },
  class_teacher: { label: "Class Teacher", shortLabel: "Teacher", tier: "teacher" },
  subject_teacher: { label: "Subject Teacher", shortLabel: "Teacher", tier: "teacher" },
  lab_assistant: { label: "Lab Assistant", shortLabel: "Lab", tier: "lab" },
};

export function hasPermission(
  session: ActiveUserSession | null | undefined,
  perm: PermissionKey
): boolean {
  if (!session) return false;
  if (session.permissions && session.permissions.length > 0) {
    return session.permissions.includes(perm);
  }
  return (PERMISSIONS_BY_ROLE[session.role] ?? []).includes(perm);
}

export function isAdminRole(session: ActiveUserSession | null | undefined): boolean {
  return session?.role === "principal";
}

export function isCoordinatorRole(session: ActiveUserSession | null | undefined): boolean {
  return session?.role === "principal" || session?.role === "hod";
}

export function canReviewSourcedAssets(session: ActiveUserSession | null | undefined): boolean {
  return session?.role === "principal" || session?.role === "hod";
}

export function isTeacherView(session: ActiveUserSession | null | undefined): boolean {
  if (!session) return false;
  return (
    session.role === "class_teacher" ||
    session.role === "subject_teacher" ||
    session.role === "lab_assistant"
  );
}

export function canAccessModule(
  session: ActiveUserSession | null | undefined,
  mod: ModuleId
): boolean {
  if (!session) return false;
  if (mod === "eoms") {
    return hasPermission(session, "view_eoms");
  }
  if (session.role === "lab_assistant") {
    if (mod === "ocr-grading" || mod === "reports") {
      return false;
    }
  }
  return true;
}

export function filterClassesForSession<T extends { id: string }>(
  classes: T[],
  session: ActiveUserSession | null | undefined
): T[] {
  if (!session) return [];
  if (session.role === "principal" || session.role === "hod") return classes;
  if (!session.assigned_class_ids || session.assigned_class_ids.length === 0) {
    return classes;
  }
  const allowed = new Set(session.assigned_class_ids);
  return classes.filter((c) => allowed.has(c.id));
}

export function getInitials(name: string): string {
  const parts = name
    .trim()
    .split(/\s+/)
    .filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}
