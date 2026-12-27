import { describe, it, expect } from "vitest";
import {
  ALL_PERMISSIONS,
  canAccessModule,
  filterClassesForSession,
  getInitials,
  hasPermission,
  isAdminRole,
  isCoordinatorRole,
  isTeacherView,
  PERMISSIONS_BY_ROLE,
} from "@/lib/rbac";
import type { ActiveUserSession, RoleKey } from "@/lib/types";

function makeSession(role: RoleKey, assignedClasses: string[] = []): ActiveUserSession {
  return {
    profile_id: `prof_${role}`,
    display_name: `Test ${role}`,
    role,
    is_primary_admin: role === "principal",
    assigned_class_ids: assignedClasses,
    assigned_subjects: [],
    must_change_pin: false,
    permissions: PERMISSIONS_BY_ROLE[role],
  };
}

describe("RBAC Policy Helpers & Teacher View", () => {
  it("grants principal all permissions and admin role checks", () => {
    const admin = makeSession("principal");
    expect(isAdminRole(admin)).toBe(true);
    expect(isCoordinatorRole(admin)).toBe(true);
    expect(isTeacherView(admin)).toBe(false);
    for (const p of ALL_PERMISSIONS) {
      expect(hasPermission(admin, p)).toBe(true);
    }
    expect(canAccessModule(admin, "eoms")).toBe(true);
    expect(canAccessModule(admin, "reports")).toBe(true);
    expect(canAccessModule(admin, "ocr-grading")).toBe(true);
  });

  it("restricts hod to coordinator permissions without vault/dpdp/users/org", () => {
    const hod = makeSession("hod");
    expect(isAdminRole(hod)).toBe(false);
    expect(isCoordinatorRole(hod)).toBe(true);
    expect(isTeacherView(hod)).toBe(false);
    expect(hasPermission(hod, "view_eoms")).toBe(true);
    expect(hasPermission(hod, "manage_timetable")).toBe(true);
    expect(hasPermission(hod, "manage_vault")).toBe(false);
    expect(hasPermission(hod, "dpdp_manage")).toBe(false);
    expect(hasPermission(hod, "manage_users")).toBe(false);
    expect(hasPermission(hod, "manage_organization")).toBe(false);
    expect(hasPermission(hod, "year_rollover")).toBe(false);
    expect(canAccessModule(hod, "eoms")).toBe(true);
  });

  it("enforces Teacher View restrictions across all teacher roles", () => {
    for (const role of ["class_teacher", "subject_teacher", "lab_assistant"] as const) {
      const sess = makeSession(role);
      expect(isAdminRole(sess)).toBe(false);
      expect(isCoordinatorRole(sess)).toBe(false);
      expect(isTeacherView(sess)).toBe(true);
      expect(canAccessModule(sess, "eoms")).toBe(false);
      expect(hasPermission(sess, "manage_vault")).toBe(false);
      expect(hasPermission(sess, "dpdp_manage")).toBe(false);
      expect(hasPermission(sess, "manage_users")).toBe(false);
      expect(hasPermission(sess, "manage_timetable")).toBe(false);
      expect(hasPermission(sess, "manage_organization")).toBe(false);
      expect(hasPermission(sess, "purge_student")).toBe(false);
      expect(hasPermission(sess, "manage_classes")).toBe(false);
      expect(hasPermission(sess, "manage_teachers")).toBe(false);
      expect(hasPermission(sess, "manage_calendar_config")).toBe(false);
      expect(hasPermission(sess, "classroom_teach")).toBe(true);
    }
    expect(hasPermission(makeSession("class_teacher"), "bulk_release_grades")).toBe(true);
    expect(hasPermission(makeSession("subject_teacher"), "bulk_release_grades")).toBe(false);
    expect(canAccessModule(makeSession("lab_assistant"), "ocr-grading")).toBe(false);
    expect(canAccessModule(makeSession("lab_assistant"), "reports")).toBe(false);
  });

  it("filters classes to assigned class IDs for teachers while allowing admins/hod all", () => {
    const classes = [{ id: "c1" }, { id: "c2" }, { id: "c3" }];
    expect(filterClassesForSession(classes, makeSession("principal", ["c1"]))).toHaveLength(3);
    expect(filterClassesForSession(classes, makeSession("hod", ["c1"]))).toHaveLength(3);
    expect(filterClassesForSession(classes, makeSession("subject_teacher", ["c1", "c3"]))).toEqual([
      { id: "c1" },
      { id: "c3" },
    ]);
    // Graceful fallback when admin hasn't scoped classes yet
    expect(filterClassesForSession(classes, makeSession("subject_teacher", []))).toHaveLength(3);
    expect(filterClassesForSession(classes, null)).toEqual([]);
  });

  it("computes initials cleanly", () => {
    expect(getInitials("Dr. Kavitha Rao")).toBe("DR");
    expect(getInitials("Meera")).toBe("ME");
    expect(getInitials("  ")).toBe("?");
  });
});
