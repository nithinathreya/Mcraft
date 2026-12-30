import React, { useCallback, useEffect, useState } from "react";
import {
  Plus,
  Users,
  BookOpen,
  Award,
  Layers,
  CopyCheck,
  GitFork,
  LayoutGrid,
  X,
  Trash2,
  Pencil,
  Check,
  Eye,
  EyeOff,
  Crown,
  UserPlus,
  FlaskConical,
  Shield,
  Wifi,
  ChevronDown,
  MessageSquare,
  ClipboardCheck,
} from "lucide-react";
import { SurfaceCard } from "@/components/common/SurfaceCard";
import { ExamResultsVerificationPanel } from "./ExamResultsVerificationPanel";
import { WeightedGradebookTab } from "./WeightedGradebookTab";
import { CompletionProgressStrip } from "./CompletionProgressStrip";
import { PeerWorkshopPanel } from "./PeerWorkshopPanel";
import { ClassForumTab } from "./ClassForumTab";
import { CollectionsTab } from "./CollectionsTab";
import { CourseBatchesTab } from "./CourseBatchesTab";
import { LearnerPassbookDrawer } from "./LearnerPassbookDrawer";
import { ClassroomLanModal } from "@/modules/classroom-lan/ClassroomLanModal";
import { SaveStatusBadge, type SaveStatus } from "@/components/common/SaveStatusBadge";
import { useAppStore } from "@/store/appStore";
import { filterClassesForSession, hasPermission } from "@/lib/rbac";
import { tauriApi } from "@/lib/tauriApi";
import type {
  BadgePayload,
  CourseClassPayload,
  CourseModulePayload,
  HolisticProgressCardPayload,
  JsonDocument,
  StudentCompetencyPayload,
  StudentGroupPayload,
  StudentPayload,
  TeacherPayload,
} from "@/lib/types";

function getNepStage(grade: number): CourseModulePayload["nep_stage"] {
  if (grade <= 2) return "foundational";
  if (grade <= 5) return "preparatory";
  if (grade <= 8) return "middle";
  return "secondary";
}

function computeCbseGrade(pct: number): string {
  if (pct >= 91) return "A1";
  if (pct >= 81) return "A2";
  if (pct >= 71) return "B1";
  if (pct >= 61) return "B2";
  if (pct >= 51) return "C1";
  if (pct >= 41) return "C2";
  if (pct >= 33) return "D";
  return "E";
}

interface HpcSubject {
  id: string;
  name: string;
  theory: number;
  theoryMax: number;
  practical: number;
  practicalMax: number;
}

export const CoursesView: React.FC = () => {
  const { activeSession } = useAppStore();
  const canManageClasses = hasPermission(activeSession, "manage_classes");
  const canManageTeachers = hasPermission(activeSession, "manage_teachers");
  const canRollover = hasPermission(activeSession, "year_rollover");
  const canPurgeStudent = hasPermission(activeSession, "purge_student");
  const [activeTab, setActiveTab] = useState<
    | "tree"
    | "roster"
    | "teachers"
    | "groups"
    | "competencies"
    | "hpc"
    | "exam_results"
    | "gradebook"
    | "peer_workshop"
    | "forum"
    | "collections"
    | "batches"
    | "badges"
  >("tree");
  const [passbookTarget, setPassbookTarget] = useState<{
    type: "student" | "teacher";
    id: string;
    name: string;
  } | null>(null);
  const [passbookStudentId, setPassbookStudentId] = useState<string>("");
  const [lanModalOpen, setLanModalOpen] = useState(false);
  const [chooserOpen, setChooserOpen] = useState(false);
  const [newClassOpen, setNewClassOpen] = useState(false);
  const [saveStatus, setSaveStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [rolloverBanner, setRolloverBanner] = useState<string | null>(null);
  const [openFeatureMenu, setOpenFeatureMenu] = useState<string | null>(null);
  const featureMenuRef = React.useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!openFeatureMenu) return;
    const isRefManagedMenu = !openFeatureMenu.startsWith("__");
    const onPointerDown = (e: MouseEvent) => {
      if (
        isRefManagedMenu &&
        featureMenuRef.current &&
        !featureMenuRef.current.contains(e.target as Node)
      ) {
        setOpenFeatureMenu(null);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpenFeatureMenu(null);
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [openFeatureMenu]);

  const [classes, setClasses] = useState<JsonDocument<CourseClassPayload>[]>([]);
  const [activeClassId, setActiveClassId] = useState("");
  const [newClsGrade, setNewClsGrade] = useState(10);
  const [newClsSection, setNewClsSection] = useState("A");
  const [newClsBoard, setNewClsBoard] = useState("CBSE");

  const [modules, setModules] = useState<JsonDocument<CourseModulePayload>[]>([]);
  const [editingModId, setEditingModId] = useState<string | null>(null);

  const [teachersList, setTeachersList] = useState<JsonDocument<TeacherPayload>[]>([]);
  const [editingTeacherId, setEditingTeacherId] = useState<string | null>(null);
  const [newTchName, setNewTchName] = useState("");
  const [newTchCode, setNewTchCode] = useState("");
  const [newTchEmail, setNewTchEmail] = useState("");
  const [newTchSubjects, setNewTchSubjects] = useState("");
  const [newTchMaxDay, setNewTchMaxDay] = useState(6);
  const [newTchMaxWeek, setNewTchMaxWeek] = useState(30);
  const [expandedUnavailId, setExpandedUnavailId] = useState<string | null>(null);

  const [students, setStudents] = useState<JsonDocument<StudentPayload>[]>([]);
  const [editingStuId, setEditingStuId] = useState<string | null>(null);
  const [newStuName, setNewStuName] = useState("");
  const [newStuRoll, setNewStuRoll] = useState("");

  const [groups, setGroups] = useState<JsonDocument<StudentGroupPayload>[]>([]);
  const [newGrpName, setNewGrpName] = useState("");
  const [newGrpKind, setNewGrpKind] = useState<StudentGroupPayload["group_kind"]>("lab_batch");
  const [newGrpRoom, setNewGrpRoom] = useState("");
  const [newGrpMentor, setNewGrpMentor] = useState("");
  const [newGrpSchedule, setNewGrpSchedule] = useState("");
  const [newGrpColor, setNewGrpColor] = useState("indigo");
  const [quickStuMap, setQuickStuMap] = useState<Record<string, { name: string; roll: string }>>({});

  const [competencies, setCompetencies] = useState<JsonDocument<StudentCompetencyPayload>[]>([]);
  const [newCompCode, setNewCompCode] = useState("");
  const [newCompNote, setNewCompNote] = useState("");

  const [badges, setBadges] = useState<JsonDocument<BadgePayload>[]>([]);
  const [newBadgeName, setNewBadgeName] = useState("");
  const [newBadgeRecipient, setNewBadgeRecipient] = useState("");

const DEFAULT_HPC_SUBJECTS: HpcSubject[] = [
  { id: "ENG", name: "English", theory: 70, theoryMax: 80, practical: 18, practicalMax: 20 },
  { id: "HIN", name: "Hindi / Language II", theory: 68, theoryMax: 80, practical: 18, practicalMax: 20 },
  { id: "SAN", name: "Sanskrit / Language III", theory: 71, theoryMax: 80, practical: 19, practicalMax: 20 },
  { id: "MATH", name: "Mathematics", theory: 72, theoryMax: 80, practical: 19, practicalMax: 20 },
  { id: "SCI", name: "Science", theory: 65, theoryMax: 80, practical: 18, practicalMax: 20 },
  { id: "SST", name: "Social Science", theory: 69, theoryMax: 80, practical: 18, practicalMax: 20 },
  { id: "COMP", name: "Computer Science / ICT / AI", theory: 58, theoryMax: 70, practical: 28, practicalMax: 30 },
  { id: "EVS", name: "Environmental Studies (EVS)", theory: 70, theoryMax: 80, practical: 19, practicalMax: 20 },
  { id: "ART", name: "Art Education", theory: 42, theoryMax: 50, practical: 46, practicalMax: 50 },
  { id: "PHE", name: "Health & Physical Education", theory: 44, theoryMax: 50, practical: 47, practicalMax: 50 },
  { id: "SKILL", name: "Skill / Vocational Education", theory: 43, theoryMax: 50, practical: 45, practicalMax: 50 },
];

const EXTRA_SUBJECT_PRESETS = [
  "Physics",
  "Chemistry",
  "Biology",
  "Accountancy",
  "Business Studies",
  "Economics",
  "Political Science",
  "History",
  "Geography",
  "Psychology",
  "Sociology",
  "Informatics Practices",
  "Applied Mathematics",
  "Urdu",
];

  const [hpcSubjects, setHpcSubjects] = useState<HpcSubject[]>(DEFAULT_HPC_SUBJECTS);
  const [newHpcSubjName, setNewHpcSubjName] = useState("");
  const [hpcRecords, setHpcRecords] = useState<JsonDocument<HolisticProgressCardPayload>[]>([]);
  const [selectedHpcStudentId, setSelectedHpcStudentId] = useState<string>("");
  const [reflections, setReflections] = useState({
    teacher: "Strong analytical reasoning in Bagless Day solar experiment.",
    student: "I enjoyed building the electrolysis model.",
    peer: "Helpful and collaborative lab partner.",
    parent: "Regularly completes home practice.",
  });

  const hydrateClasses = useCallback(async () => {
    const rawList = await tauriApi.listClasses();
    const clsList = filterClassesForSession(rawList, activeSession);
    if (clsList.length === 0 && canManageClasses && rawList.length === 0) {
      const created = await tauriApi.upsertClass(
        {
          name: "Class 10-A",
          grade_level: 10,
          section: "A",
          board_code: "CBSE",
          academic_year: "2026-27",
          subjects: [],
          is_archived: 0,
        }
      );
      setClasses([created]);
      setActiveClassId(created.id);
    } else {
      setClasses(clsList);
      setActiveClassId((prev) => (clsList.some((c) => c.id === prev) ? prev : clsList[0]?.id ?? ""));
    }
  }, [activeSession, canManageClasses]);

  const loadedTabsRef = React.useRef<Record<string, Set<string>>>({});

  const hydrateClassItems = useCallback(
    async (cid: string, tab: string = activeTab) => {
      if (!loadedTabsRef.current[cid]) {
        loadedTabsRef.current[cid] = new Set();
      }
      const loaded = loadedTabsRef.current[cid];

      // Always ensure students are loaded (needed across Roster, Groups, HPC, Exam Results, Badges)
      if (!loaded.has("students")) {
        const stus = await tauriApi.listStudents(cid);
        setStudents(stus);
        loaded.add("students");
        if (stus.length > 0) {
          setNewBadgeRecipient(stus[0].id);
          setSelectedHpcStudentId((prev) => (stus.some((s) => s.id === prev) ? prev : stus[0].id));
        } else {
          setSelectedHpcStudentId("");
        }
      }

      if (tab === "tree" && !loaded.has("tree")) {
        const mods = await tauriApi.listCourseModules(cid);
        setModules(mods);
        loaded.add("tree");
      } else if (tab === "groups" && !loaded.has("groups")) {
        const grps = await tauriApi.listStudentGroups(cid);
        setGroups(grps);
        loaded.add("groups");
      } else if (tab === "competencies" && !loaded.has("competencies")) {
        const comps = await tauriApi.getClassCompetencyMatrix(cid);
        setCompetencies(comps);
        loaded.add("competencies");
      } else if (tab === "badges" && !loaded.has("badges")) {
        const bgs = await tauriApi.listBadges(cid);
        setBadges(bgs);
        loaded.add("badges");
      } else if (tab === "hpc" && !loaded.has("hpc")) {
        const hpcs = await tauriApi.listHolisticProgressCards(cid);
        setHpcRecords(hpcs);
        loaded.add("hpc");
      } else if (tab === "teachers" && !loaded.has("teachers")) {
        const tchs = await tauriApi.listTeachers();
        setTeachersList(tchs);
        loaded.add("teachers");
      }
    },
    [activeTab]
  );

  useEffect(() => {
    const targetStu = selectedHpcStudentId || "stu_demo";
    const existing = hpcRecords.find((h) => h.payload.student_id === targetStu);
    if (existing) {
      if (existing.payload.scholastic_subjects.length > 0) {
        setHpcSubjects(
          existing.payload.scholastic_subjects.map((s) => ({
            id: s.subject_code,
            name: s.subject_name,
            theory: s.theory_score,
            theoryMax: s.theory_max,
            practical: s.practical_ia_score,
            practicalMax: s.practical_ia_max,
          }))
        );
      }
      setReflections({
        teacher: existing.payload.reflections_360.teacher_observation,
        student: existing.payload.reflections_360.student_self_reflection,
        peer: existing.payload.reflections_360.peer_feedback_summary,
        parent: existing.payload.reflections_360.parent_guardian_note,
      });
    } else {
      setHpcSubjects(DEFAULT_HPC_SUBJECTS);
      setReflections({
        teacher: "",
        student: "",
        peer: "",
        parent: "",
      });
    }
  }, [selectedHpcStudentId, hpcRecords]);

  useEffect(() => {
    hydrateClasses();
  }, [hydrateClasses]);

  useEffect(() => {
    if (activeClassId) hydrateClassItems(activeClassId);
  }, [activeClassId, hydrateClassItems]);

  const activeCls = classes.find((c) => c.id === activeClassId) ?? classes[0];
  const stage = getNepStage(activeCls?.payload.grade_level ?? 10);

  const markSaved = () => {
    setSaveStatus("saved");
    setLastSavedAt(new Date());
  };

  const handleCreateClass = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaveStatus("saving");
    const created = await tauriApi.upsertClass({
      name: `Class ${newClsGrade}-${newClsSection.toUpperCase()}`,
      grade_level: newClsGrade,
      section: newClsSection.toUpperCase(),
      board_code: newClsBoard,
      academic_year: "2026-27",
      subjects: [],
      is_archived: 0,
    });
    setClasses((prev) => [created, ...prev]);
    setActiveClassId(created.id);
    setNewClassOpen(false);
    markSaved();
  };

  const handleAddStudent = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newStuName.trim() || !newStuRoll.trim() || !activeCls) return;
    setSaveStatus("saving");
    const created = await tauriApi.upsertStudent({
      class_id: activeCls.id,
      roll_no: newStuRoll.trim(),
      full_name: newStuName.trim(),
      indian_meta: { apaar_id: "", udise_pen: "", house_name: "" },
    });
    setStudents((prev) => [...prev, created]);
    setNewStuName("");
    setNewStuRoll("");
    markSaved();
  };

  const handleSaveStudent = async (stuDoc: JsonDocument<StudentPayload>) => {
    setSaveStatus("saving");
    const saved = await tauriApi.upsertStudent(stuDoc.payload, stuDoc.id);
    setStudents((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
    setEditingStuId(null);
    markSaved();
  };

  const handleDeleteStudent = async (id: string) => {
    await tauriApi.purgeStudentData(id);
    setStudents((prev) => prev.filter((x) => x.id !== id));
    markSaved();
  };

  const handleAddActivity = async (
    kind: CourseModulePayload["module_kind"],
    purpose: CourseModulePayload["purpose_category"],
    title: string
  ) => {
    if (!activeCls) return;
    setSaveStatus("saving");
    const created = await tauriApi.upsertCourseModule({
      class_id: activeCls.id,
      subject_code: "SCI",
      nep_stage: stage,
      module_kind: kind,
      purpose_category: purpose,
      title,
      summary: "Editable unit / activity description",
      ncf_curricular_goal: "CG-1",
      ncf_competency_codes: ["C-1.1"],
      is_gradable: purpose === "assessment",
      sort_order: modules.length + 1,
      is_visible: true,
    });
    setModules((prev) => [...prev, created]);
    setChooserOpen(false);
    markSaved();
  };

  const handleSaveModule = async (modDoc: JsonDocument<CourseModulePayload>) => {
    setSaveStatus("saving");
    const saved = await tauriApi.upsertCourseModule(modDoc.payload, modDoc.id);
    setModules((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
    setEditingModId(null);
    markSaved();
  };

  const handleDeleteModule = async (id: string) => {
    await tauriApi.deleteRecord("course_modules", id);
    setModules((prev) => prev.filter((x) => x.id !== id));
    markSaved();
  };

  const handleRollover = async () => {
    if (!activeCls) return;
    const cloned = await tauriApi.cloneClassTemplate(activeCls.id, "2027-28");
    setClasses((prev) => [cloned, ...prev]);
    setRolloverBanner(
      `Cloned ${activeCls.payload.name} syllabus & Bagless Days into 2027-28 with zero student PII.`
    );
    setTimeout(() => setRolloverBanner(null), 4000);
  };

  const handleSaveHpc = async () => {
    if (!activeCls) return;
    setSaveStatus("saving");
    const stuId = selectedHpcStudentId || students[0]?.id || "stu_demo";
    const saved = await tauriApi.upsertHolisticProgressCard({
      class_id: activeCls.id,
      student_id: stuId,
      academic_year: activeCls.payload.academic_year,
      term_code: "term_1",
      grading_scale: "cbse_9pt",
      attendance_pct: 92,
      scholastic_subjects: hpcSubjects.map((s) => {
        const pct = ((s.theory + s.practical) / Math.max(1, s.theoryMax + s.practicalMax)) * 100;
        return {
          subject_code: s.id,
          subject_name: s.name,
          theory_score: s.theory,
          theory_max: s.theoryMax,
          practical_ia_score: s.practical,
          practical_ia_max: s.practicalMax,
          total_pct: pct,
          letter_grade: computeCbseGrade(pct),
          passed_separate_criteria:
            (s.theory / s.theoryMax) * 100 >= 33 && (s.practical / s.practicalMax) * 100 >= 33,
        };
      }),
      co_scholastic: [],
      reflections_360: {
        teacher_observation: reflections.teacher,
        student_self_reflection: reflections.student,
        peer_feedback_summary: reflections.peer,
        parent_guardian_note: reflections.parent,
      },
      overall_grade: computeCbseGrade(overallHpcPct),
      promotion_status: "promoted",
    });
    setHpcRecords((prev) => {
      const idx = prev.findIndex((h) => h.id === saved.id);
      return idx >= 0 ? prev.map((h) => (h.id === saved.id ? saved : h)) : [saved, ...prev];
    });
    markSaved();
  };

  const overallHpcPct =
    hpcSubjects.length > 0
      ? hpcSubjects.reduce(
          (acc, s) =>
            acc + ((s.theory + s.practical) / Math.max(1, s.theoryMax + s.practicalMax)) * 100,
          0
        ) / hpcSubjects.length
      : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-col gap-2 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2.5 shadow-sm">
        {/* Row 1: Class switcher + Actions + Primary Add button */}
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 flex-1 items-center gap-1.5">
            <div className="relative w-full max-w-[260px] flex-1 sm:min-w-[165px]">
              <button
                type="button"
                aria-label="Select Class"
                aria-haspopup="listbox"
                aria-expanded={openFeatureMenu === "__class_picker"}
                onClick={() =>
                  setOpenFeatureMenu(openFeatureMenu === "__class_picker" ? null : "__class_picker")
                }
                className="flex h-9 w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-hover)] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)]"
              >
                <span className="truncate">
                  {(() => {
                    const active = classes.find((c) => c.id === activeClassId);
                    return active ? `${active.payload.name} (${active.payload.board_code})` : "Select Class";
                  })()}
                </span>
                <ChevronDown
                  className={`h-3.5 w-3.5 shrink-0 text-[var(--text-muted)] transition-transform ${
                    openFeatureMenu === "__class_picker" ? "rotate-180" : ""
                  }`}
                />
              </button>

              {openFeatureMenu === "__class_picker" && (
                <>
                  <div className="fixed inset-0 z-20" onClick={() => setOpenFeatureMenu(null)} />
                  <div
                    role="listbox"
                    className="absolute start-0 z-30 mt-1.5 max-h-72 w-full overflow-y-auto rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg sm:min-w-[220px]"
                  >
                    {classes.map((c) => {
                      const isSelected = c.id === activeClassId;
                      return (
                        <button
                          key={c.id}
                          type="button"
                          role="option"
                          aria-selected={isSelected}
                          onClick={() => {
                            setActiveClassId(c.id);
                            setOpenFeatureMenu(null);
                          }}
                          className={`flex w-full items-center justify-between gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs transition ${
                            isSelected
                              ? "bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                              : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                          }`}
                        >
                          <span className="truncate">
                            {c.payload.name} ({c.payload.board_code})
                          </span>
                          {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                        </button>
                      );
                    })}
                    {classes.length === 0 && (
                      <div className="px-2.5 py-2 text-xs text-[var(--text-muted)]">No classes yet</div>
                    )}
                  </div>
                </>
              )}
            </div>
            {canManageClasses && (
              <button
                type="button"
                onClick={() => setNewClassOpen(true)}
                title="New Class"
                className="inline-flex h-9 shrink-0 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <Plus className="h-3.5 w-3.5" />
                <span className="hidden lg:inline">New Class</span>
              </button>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            <div className="hidden items-center gap-1.5 lg:flex">
              {canRollover && (
                <button
                  type="button"
                  onClick={handleRollover}
                  className="inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <CopyCheck className="h-3.5 w-3.5" /> PII-Free Rollover (2027-28)
                </button>
              )}
              <button
                type="button"
                onClick={() => setLanModalOpen(true)}
                className="inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
                title="Start Zero-Cloud Classroom Wi-Fi Session"
              >
                <Wifi className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Classroom Wi-Fi
              </button>
            </div>

            {/* Compact Actions dropdown on narrow windows */}
            <div className="relative lg:hidden">
              <button
                type="button"
                aria-haspopup="menu"
                aria-expanded={openFeatureMenu === "__header_actions"}
                onClick={() =>
                  setOpenFeatureMenu(openFeatureMenu === "__header_actions" ? null : "__header_actions")
                }
                className="inline-flex h-9 items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <span>Actions</span>
                <ChevronDown
                  className={`h-3.5 w-3.5 transition-transform ${
                    openFeatureMenu === "__header_actions" ? "rotate-180" : ""
                  }`}
                />
              </button>
              {openFeatureMenu === "__header_actions" && (
                <>
                  <div
                    className="fixed inset-0 z-20"
                    onClick={() => setOpenFeatureMenu(null)}
                  />
                  <div
                    role="menu"
                    className="absolute end-0 z-30 mt-1.5 w-56 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                  >
                    {canRollover && (
                      <button
                        type="button"
                        role="menuitem"
                        onClick={() => {
                          handleRollover();
                          setOpenFeatureMenu(null);
                        }}
                        className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs hover:bg-[var(--bg-hover)]"
                      >
                        <CopyCheck className="h-3.5 w-3.5" />
                        PII-Free Rollover (2027-28)
                      </button>
                    )}
                    <button
                      type="button"
                      role="menuitem"
                      onClick={() => {
                        setLanModalOpen(true);
                        setOpenFeatureMenu(null);
                      }}
                      className="flex w-full items-center gap-2 rounded-[var(--radius-sm)] px-2.5 py-2 text-start text-xs hover:bg-[var(--bg-hover)]"
                    >
                      <Wifi className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                      Classroom Wi-Fi
                    </button>
                  </div>
                </>
              )}
            </div>

            <button
              type="button"
              onClick={() => setChooserOpen(true)}
              className="inline-flex h-9 items-center gap-1.5 rounded-[var(--radius-sm)] bg-[var(--accent-primary)] px-3 text-xs font-medium text-[var(--text-on-accent)] hover:bg-[var(--accent-primary-hover)]"
            >
              <Plus className="h-4 w-4" />
              <span className="hidden xl:inline">Add Activity / Bagless Day</span>
              <span className="xl:hidden">Add</span>
            </button>
          </div>
        </div>

        {/* Row 2: Compact stage & vault save status */}
        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-1.5 text-[11px]">
          <span className="rounded-full bg-[var(--bg-active)] px-2.5 py-0.5 font-semibold capitalize text-[var(--accent-primary)]">
            {stage} Stage (5+3+3+4)
          </span>
          <SaveStatusBadge status={saveStatus} lastSavedAt={lastSavedAt} />
        </div>
      </div>

      {rolloverBanner && (
        <div className="rounded-[var(--radius-md)] bg-[var(--status-success-bg)] px-4 py-2.5 text-xs font-medium text-[var(--status-success)]">
          {rolloverBanner}
        </div>
      )}

      {(() => {
        const groups: Array<{
          key: string;
          label: string;
          items: Array<{
            id: typeof activeTab;
            label: string;
            description: string;
            icon: React.ComponentType<{ className?: string }>;
          }>;
        }> = [
          {
            key: "curriculum",
            label: "Curriculum",
            items: [
              { id: "tree", label: "NEP Course Tree", description: "Units, chapters & Bagless Day activities", icon: BookOpen },
              { id: "collections", label: "Collections", description: "Nested textbooks, playlists & CPD courses", icon: Layers },
              { id: "batches", label: "Course Batches", description: "Cohorts, rules & NEP 50h CPD auto-log", icon: Users },
              { id: "competencies", label: "NCF-SE Matrix", description: "Competency mapping & learning outcomes", icon: LayoutGrid },
            ],
          },
          {
            key: "people",
            label: "People",
            items: [
              { id: "roster", label: "Roster & APAAR/CWSN", description: "Student roster & Indian registry fields", icon: Users },
              ...(canManageTeachers
                ? [
                    {
                      id: "teachers" as const,
                      label: `Teachers (${teachersList.length})`,
                      description: "Faculty profiles & weekly load limits",
                      icon: UserPlus,
                    },
                  ]
                : []),
              { id: "groups", label: "Lab Batches & Houses", description: "Sections, lab groups & house teams", icon: Layers },
            ],
          },
          {
            key: "assessment",
            label: "Assessment",
            items: [
              { id: "gradebook", label: "Weighted Gradebook", description: "CBSE/ICSE/CCE weighted calculations", icon: ClipboardCheck },
              { id: "hpc", label: "PARAKH 360° HPC", description: "Holistic progress cards & rubrics", icon: Shield },
              { id: "peer_workshop", label: "Peer Workshop", description: "Double-blind peer review assignments", icon: CopyCheck },
              { id: "exam_results", label: "Exam Results & Verification", description: "Result sheets & verification checks", icon: GitFork },
            ],
          },
          {
            key: "community",
            label: "Community & Badges",
            items: [
              { id: "forum", label: "Class Forum", description: "Moderated offline class discussions", icon: MessageSquare },
              { id: "badges", label: "Open Badges 3.0", description: "Verifiable local achievement badges", icon: Award },
            ],
          },
        ];

        const activeGroup = groups.find((g) => g.items.some((i) => i.id === activeTab));
        const activeItem = activeGroup?.items.find((i) => i.id === activeTab);

        return (
          <div
            ref={featureMenuRef}
            className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-2.5"
          >
            <div className="flex flex-wrap items-center gap-1.5">
              {groups.map((group) => {
                const isGroupActive = activeGroup?.key === group.key;
                const isOpen = openFeatureMenu === group.key;
                return (
                  <div key={group.key} className="relative">
                    <button
                      type="button"
                      aria-haspopup="menu"
                      aria-expanded={isOpen}
                      onClick={() => setOpenFeatureMenu(isOpen ? null : group.key)}
                      className={`inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border px-3 py-1.5 text-xs font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-[var(--border-focus)] ${
                        isGroupActive
                          ? "border-[var(--accent-primary)]/30 bg-[var(--bg-active)] text-[var(--accent-primary)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      <span>{group.label}</span>
                      <ChevronDown
                        className={`h-3.5 w-3.5 transition-transform duration-150 ${isOpen ? "rotate-180" : ""}`}
                      />
                    </button>

                    {isOpen && (
                      <div
                        role="menu"
                        className="absolute start-0 z-30 mt-1.5 w-64 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] p-1.5 shadow-lg"
                      >
                        {group.items.map((item) => {
                          const Icon = item.icon;
                          const isSelected = activeTab === item.id;
                          return (
                            <button
                              key={item.id}
                              type="button"
                              role="menuitem"
                              onClick={() => {
                                setActiveTab(item.id);
                                setOpenFeatureMenu(null);
                              }}
                              className={`flex w-full items-start gap-2.5 rounded-[var(--radius-sm)] px-2.5 py-2 text-start transition ${
                                isSelected
                                  ? "bg-[var(--bg-active)] text-[var(--accent-primary)]"
                                  : "text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
                              }`}
                            >
                              <Icon className="mt-0.5 h-4 w-4 shrink-0" />
                              <div className="min-w-0 flex-1">
                                <div className="flex items-center justify-between gap-2 text-xs font-medium">
                                  <span className="truncate">{item.label}</span>
                                  {isSelected && <Check className="h-3.5 w-3.5 shrink-0" />}
                                </div>
                                <div className="mt-0.5 text-[11px] leading-snug text-[var(--text-muted)]">
                                  {item.description}
                                </div>
                              </div>
                            </button>
                          );
                        })}
                      </div>
                    )}
                  </div>
                );
              })}

              {/* Direct top-level shortcuts for Sunbird Collections, Batches & Learner Passbook */}
              <button
                type="button"
                onClick={() => setActiveTab("collections")}
                className={`inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border px-3 py-1.5 text-xs font-medium transition ${
                  activeTab === "collections"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-[var(--text-on-accent)]"
                }`}
              >
                <Layers className="h-3.5 w-3.5" />
                Collections
              </button>
              <button
                type="button"
                onClick={() => setActiveTab("batches")}
                className={`inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border px-3 py-1.5 text-xs font-medium transition ${
                  activeTab === "batches"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                    : "border-[var(--accent-primary)]/30 bg-[var(--accent-subtle)] text-[var(--accent-primary)] hover:bg-[var(--accent-primary)] hover:text-[var(--text-on-accent)]"
                }`}
              >
                <Users className="h-3.5 w-3.5" />
                Batches &amp; CPD
              </button>
              {students.length > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    const first = students[0];
                    setPassbookTarget({
                      type: "student",
                      id: first.id,
                      name: first.payload.full_name,
                    });
                  }}
                  className="inline-flex items-center gap-1.5 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium text-[var(--text-primary)] hover:border-[var(--accent-primary)]/40 hover:bg-[var(--bg-hover)]"
                >
                  <Award className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                  Passbook
                </button>
              )}
            </div>

            {activeItem && activeGroup && (
              <div className="text-xs text-[var(--text-muted)]">
                <span>{activeGroup.label}</span>
                <span className="mx-1.5">/</span>
                <span className="font-medium text-[var(--text-primary)]">{activeItem.label}</span>
              </div>
            )}
          </div>
        );
      })()}

      {activeTab === "tree" && (
        <div className="space-y-3">
          <CompletionProgressStrip classId={activeClassId} />
          {modules.length === 0 ? (
            <SurfaceCard className="p-8 text-center text-sm text-[var(--text-muted)]">
              No units or Bagless Day activities yet. Click &ldquo;+ Add Activity / Bagless Day&rdquo; above.
            </SurfaceCard>
          ) : (
            modules.map((m) => (
              <SurfaceCard
                key={m.id}
                className={`p-4 ${m.payload.parent_section_id ? "ms-6 border-s-4 border-s-[var(--accent-primary)]" : ""} ${
                  !m.payload.is_visible ? "opacity-60" : ""
                }`}
              >
                {editingModId === m.id ? (
                  <div className="space-y-2">
                    <input
                      value={m.payload.title}
                      onChange={(e) =>
                        setModules((prev) =>
                          prev.map((x) =>
                            x.id === m.id ? { ...x, payload: { ...x.payload, title: e.target.value } } : x
                          )
                        )
                      }
                      className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-sm font-semibold"
                    />
                    <input
                      value={m.payload.summary}
                      onChange={(e) =>
                        setModules((prev) =>
                          prev.map((x) =>
                            x.id === m.id ? { ...x, payload: { ...x.payload, summary: e.target.value } } : x
                          )
                        )
                      }
                      className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1 text-xs"
                    />
                    <div className="flex justify-end">
                      <button
                        onClick={() => handleSaveModule(m)}
                        className="inline-flex items-center gap-1 rounded bg-[var(--accent-primary)] px-3 py-1 text-xs font-medium text-white"
                      >
                        <Check className="h-3.5 w-3.5" /> Save to Vault
                      </button>
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div>
                      <div className="flex items-center gap-2">
                        <Layers className="h-4 w-4 text-[var(--accent-primary)]" />
                        <span className="text-sm font-semibold">{m.payload.title}</span>
                      </div>
                      <p className="mt-1 text-xs text-[var(--text-secondary)]">{m.payload.summary}</p>
                    </div>
                    <div className="flex items-center gap-2 text-[11px]">
                      <span className="rounded bg-[var(--bg-hover)] px-2 py-0.5 capitalize text-[var(--text-secondary)]">
                        {m.payload.module_kind.replace("_", " ")}
                      </span>
                      <button
                        onClick={() =>
                          handleSaveModule({
                            ...m,
                            payload: { ...m.payload, is_visible: !m.payload.is_visible },
                          })
                        }
                        className="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                      >
                        {m.payload.is_visible ? <Eye className="h-3.5 w-3.5" /> : <EyeOff className="h-3.5 w-3.5" />}
                      </button>
                      <button
                        onClick={() => setEditingModId(m.id)}
                        className="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => handleDeleteModule(m.id)}
                        className="rounded p-1 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>
                )}
              </SurfaceCard>
            ))
          )}
        </div>
      )}

      {activeTab === "roster" && (
        <SurfaceCard className="p-5">
          <h3 className="mb-4 flex items-center gap-2 text-sm font-semibold">
            <Users className="h-4 w-4" /> Student Roster ({students.length}) — Persisted in SQLite
          </h3>
          <form onSubmit={handleAddStudent} className="mb-4 flex flex-wrap gap-3">
            <input
              value={newStuRoll}
              onChange={(e) => setNewStuRoll(e.target.value)}
              placeholder="Roll No"
              className="w-28 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
            <input
              value={newStuName}
              onChange={(e) => setNewStuName(e.target.value)}
              placeholder="Student Full Name"
              className="flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
            <button
              type="submit"
              className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-sm font-medium text-[var(--text-on-accent)]"
            >
              Add Student
            </button>
          </form>

          <div className="divide-y divide-[var(--border-subtle)]">
            {students.map((s) => (
              <div key={s.id} className="py-3">
                {editingStuId === s.id ? (
                  <div className="grid grid-cols-1 gap-2 rounded-[var(--radius-md)] bg-[var(--bg-canvas)] p-3 md:grid-cols-4">
                    <input
                      value={s.payload.roll_no}
                      onChange={(e) =>
                        setStudents((prev) =>
                          prev.map((x) =>
                            x.id === s.id ? { ...x, payload: { ...x.payload, roll_no: e.target.value } } : x
                          )
                        )
                      }
                      className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                    />
                    <input
                      value={s.payload.full_name}
                      onChange={(e) =>
                        setStudents((prev) =>
                          prev.map((x) =>
                            x.id === s.id ? { ...x, payload: { ...x.payload, full_name: e.target.value } } : x
                          )
                        )
                      }
                      className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                    />
                    <input
                      value={s.payload.indian_meta?.apaar_id ?? ""}
                      onChange={(e) =>
                        setStudents((prev) =>
                          prev.map((x) =>
                            x.id === s.id
                              ? {
                                  ...x,
                                  payload: {
                                    ...x.payload,
                                    indian_meta: { ...x.payload.indian_meta, apaar_id: e.target.value },
                                  },
                                }
                              : x
                          )
                        )
                      }
                      placeholder="12-digit APAAR ID"
                      className="rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs"
                    />
                    <div className="flex items-center justify-end">
                      <button
                        onClick={() => handleSaveStudent(s)}
                        className="rounded bg-[var(--accent-primary)] px-3 py-1 text-xs font-medium text-white"
                      >
                        Save
                      </button>
                    </div>
                  </div>
                ) : (
                  <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
                    <div className="flex items-center gap-3">
                      <span className="font-mono text-xs text-[var(--text-muted)]">{s.payload.roll_no}</span>
                      <span className="font-medium">{s.payload.full_name}</span>
                      {s.payload.indian_meta?.apaar_id && (
                        <span className="rounded bg-[var(--bg-hover)] px-2 py-0.5 font-mono text-[11px] text-[var(--text-secondary)]">
                          APAAR: {s.payload.indian_meta.apaar_id}
                        </span>
                      )}
                    </div>
                    <div className="flex items-center gap-1">
                      <button
                        onClick={() => setEditingStuId(s.id)}
                        className="rounded p-1.5 text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                      </button>
                      {canPurgeStudent && (
                        <button
                          onClick={() => handleDeleteStudent(s.id)}
                          className="rounded p-1.5 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </div>
                )}
              </div>
            ))}
          </div>
        </SurfaceCard>
      )}

      {activeTab === "teachers" && (
        <div className="space-y-4">
          <SurfaceCard className="space-y-3 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="flex items-center gap-2 text-sm font-semibold">
                <Users className="h-4 w-4 text-[var(--accent-primary)]" />
                Teachers &amp; Faculty Directory (Persisted in SQLite)
              </h3>
              {teachersList.length === 0 && (
                <button
                  type="button"
                  onClick={async () => {
                    const samples: TeacherPayload[] = [
                      {
                        employee_code: "TCH-001",
                        full_name: "Meera Nair",
                        email: "meera.nair@school.edu.in",
                        subjects: ["MATH", "APPLIED MATH"],
                        max_periods_per_day: 6,
                        max_periods_per_week: 30,
                        unavailable_slots: [],
                        is_active: 1,
                      },
                      {
                        employee_code: "TCH-002",
                        full_name: "Raghav Kulkarni",
                        email: "raghav.k@school.edu.in",
                        subjects: ["SCI", "PHY"],
                        max_periods_per_day: 6,
                        max_periods_per_week: 30,
                        unavailable_slots: [],
                        is_active: 1,
                      },
                      {
                        employee_code: "TCH-003",
                        full_name: "Ananya Sharma",
                        email: "ananya.s@school.edu.in",
                        subjects: ["ENG", "HIN"],
                        max_periods_per_day: 6,
                        max_periods_per_week: 30,
                        unavailable_slots: [],
                        is_active: 1,
                      },
                    ];
                    const created = await Promise.all(
                      samples.map((s) => tauriApi.upsertTeacher(s))
                    );
                    setTeachersList(created);
                    markSaved();
                  }}
                  className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <UserPlus className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Seed Sample Faculty
                </button>
              )}
            </div>

            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newTchName.trim()) return;
                setSaveStatus("saving");
                const subjects = newTchSubjects
                  .split(",")
                  .map((s) => s.trim().toUpperCase())
                  .filter(Boolean);
                const created = await tauriApi.upsertTeacher({
                  employee_code: newTchCode.trim() || null,
                  full_name: newTchName.trim(),
                  email: newTchEmail.trim() || null,
                  subjects: subjects.length > 0 ? subjects : ["GEN"],
                  max_periods_per_day: Math.max(1, newTchMaxDay),
                  max_periods_per_week: Math.max(1, newTchMaxWeek),
                  unavailable_slots: [],
                  is_active: 1,
                });
                setTeachersList((prev) => [created, ...prev]);
                setNewTchName("");
                setNewTchCode("");
                setNewTchEmail("");
                setNewTchSubjects("");
                markSaved();
              }}
              className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-6"
            >
              <input
                value={newTchCode}
                onChange={(e) => setNewTchCode(e.target.value)}
                placeholder="Emp Code (TCH-004)"
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              />
              <input
                value={newTchName}
                onChange={(e) => setNewTchName(e.target.value)}
                placeholder="Full Name (required)"
                required
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs lg:col-span-2"
              />
              <input
                value={newTchSubjects}
                onChange={(e) => setNewTchSubjects(e.target.value)}
                placeholder="Subjects (MATH, SCI)"
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              />
              <input
                type="email"
                value={newTchEmail}
                onChange={(e) => setNewTchEmail(e.target.value)}
                placeholder="Email (optional)"
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              />
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  min={1}
                  max={8}
                  value={newTchMaxDay}
                  onChange={(e) => setNewTchMaxDay(Number(e.target.value))}
                  title="Max periods per day"
                  className="w-14 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
                <input
                  type="number"
                  min={1}
                  max={48}
                  value={newTchMaxWeek}
                  onChange={(e) => setNewTchMaxWeek(Number(e.target.value))}
                  title="Max periods per week"
                  className="w-16 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                />
                <button
                  type="submit"
                  className="flex-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-white"
                >
                  Add
                </button>
              </div>
            </form>
          </SurfaceCard>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {teachersList.map((t) => {
              const isEd = editingTeacherId === t.id;
              const isUnavailOpen = expandedUnavailId === t.id;
              const saveTeacher = async (patch: Partial<TeacherPayload>) => {
                setSaveStatus("saving");
                const saved = await tauriApi.upsertTeacher({ ...t.payload, ...patch }, t.id);
                setTeachersList((prev) => prev.map((x) => (x.id === saved.id ? saved : x)));
                markSaved();
              };

              return (
                <SurfaceCard key={t.id} className="space-y-3 p-4">
                  <div className="flex items-start justify-between gap-2">
                    <div className="flex-1 space-y-1">
                      <div className="flex flex-wrap items-center gap-2 text-[11px]">
                        <span className="rounded bg-[var(--bg-active)] px-2 py-0.5 font-mono font-semibold text-[var(--accent-primary)]">
                          {t.payload.employee_code || "FACULTY"}
                        </span>
                        <button
                          type="button"
                          onClick={() => saveTeacher({ is_active: t.payload.is_active ? 0 : 1 })}
                          className={`rounded-full px-2 py-0.5 font-semibold ${
                            t.payload.is_active
                              ? "bg-[var(--status-success-bg)] text-[var(--status-success)]"
                              : "bg-[var(--status-warning-bg)] text-[var(--status-warning)]"
                          }`}
                        >
                          {t.payload.is_active ? "Active" : "On Leave"}
                        </button>
                        <span className="text-[var(--text-muted)]">
                          Max {t.payload.max_periods_per_day}/day • {t.payload.max_periods_per_week}/wk
                        </span>
                      </div>

                      {isEd ? (
                        <div className="mt-2 grid grid-cols-1 gap-2 sm:grid-cols-2 text-xs">
                          <input
                            value={t.payload.full_name}
                            onChange={(e) =>
                              setTeachersList((prev) =>
                                prev.map((x) =>
                                  x.id === t.id
                                    ? { ...x, payload: { ...x.payload, full_name: e.target.value } }
                                    : x
                                )
                              )
                            }
                            placeholder="Full Name"
                            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                          />
                          <input
                            value={t.payload.employee_code ?? ""}
                            onChange={(e) =>
                              setTeachersList((prev) =>
                                prev.map((x) =>
                                  x.id === t.id
                                    ? { ...x, payload: { ...x.payload, employee_code: e.target.value } }
                                    : x
                                )
                              )
                            }
                            placeholder="Employee Code"
                            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                          />
                          <input
                            value={t.payload.subjects.join(", ")}
                            onChange={(e) =>
                              setTeachersList((prev) =>
                                prev.map((x) =>
                                  x.id === t.id
                                    ? {
                                        ...x,
                                        payload: {
                                          ...x.payload,
                                          subjects: e.target.value
                                            .split(",")
                                            .map((s) => s.trim().toUpperCase())
                                            .filter(Boolean),
                                        },
                                      }
                                    : x
                                )
                              )
                            }
                            placeholder="Subjects (comma separated)"
                            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                          />
                          <input
                            value={t.payload.email ?? ""}
                            onChange={(e) =>
                              setTeachersList((prev) =>
                                prev.map((x) =>
                                  x.id === t.id
                                    ? { ...x, payload: { ...x.payload, email: e.target.value } }
                                    : x
                                )
                              )
                            }
                            placeholder="Email"
                            className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1"
                          />
                        </div>
                      ) : (
                        <>
                          <h4 className="text-base font-semibold">{t.payload.full_name}</h4>
                          <p className="text-xs text-[var(--text-secondary)]">
                            {t.payload.email || "No email set"}
                          </p>
                          <div className="flex flex-wrap gap-1 pt-1">
                            {t.payload.subjects.map((subj) => (
                              <span
                                key={subj}
                                className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-0.5 text-[11px] font-medium"
                              >
                                {subj}
                              </span>
                            ))}
                          </div>
                        </>
                      )}
                    </div>

                    <div className="flex items-center gap-1">
                      {isEd ? (
                        <button
                          type="button"
                          onClick={async () => {
                            await saveTeacher({});
                            setEditingTeacherId(null);
                          }}
                          className="rounded bg-[var(--status-success-bg)] p-1.5 text-[var(--status-success)]"
                          title="Save Teacher"
                        >
                          <Check className="h-3.5 w-3.5" />
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => setEditingTeacherId(t.id)}
                          className="rounded p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                          title="Edit Teacher"
                        >
                          <Pencil className="h-3.5 w-3.5" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={async () => {
                          await tauriApi.deleteRecord("teachers", t.id);
                          setTeachersList((prev) => prev.filter((x) => x.id !== t.id));
                          markSaved();
                        }}
                        className="rounded p-1.5 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                        title="Delete Teacher"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </div>
                  </div>

                  <div className="border-t border-[var(--border-subtle)] pt-2">
                    <button
                      type="button"
                      onClick={() => setExpandedUnavailId(isUnavailOpen ? null : t.id)}
                      className="text-[11px] font-medium text-[var(--accent-primary)] hover:underline"
                    >
                      {isUnavailOpen ? "Hide" : "Manage"} Unavailable Slots (
                      {t.payload.unavailable_slots.length} blocked)
                    </button>

                    {isUnavailOpen && (
                      <div className="mt-2 space-y-1.5 rounded bg-[var(--bg-canvas)] p-2.5 text-[10px]">
                        {(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const).map((day) => (
                          <div key={day} className="flex flex-wrap items-center gap-1">
                            <span className="w-8 font-semibold text-[var(--text-secondary)]">{day}</span>
                            {[1, 2, 3, 4, 5, 6, 7, 8].map((pIdx) => {
                              const blocked = t.payload.unavailable_slots.some(
                                (u) => u.day === day && u.period_index === pIdx
                              );
                              return (
                                <button
                                  key={pIdx}
                                  type="button"
                                  onClick={() => {
                                    const next = blocked
                                      ? t.payload.unavailable_slots.filter(
                                          (u) => !(u.day === day && u.period_index === pIdx)
                                        )
                                      : [...t.payload.unavailable_slots, { day, period_index: pIdx }];
                                    saveTeacher({ unavailable_slots: next });
                                  }}
                                  className={`rounded px-1.5 py-0.5 font-medium transition ${
                                    blocked
                                      ? "bg-[var(--status-danger)] text-white"
                                      : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                                  }`}
                                >
                                  P{pIdx}
                                </button>
                              );
                            })}
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                </SurfaceCard>
              );
            })}
          </div>
        </div>
      )}

      {activeTab === "groups" && (
        <div className="space-y-4">
          <SurfaceCard className="space-y-3 p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="flex items-center gap-2 text-sm font-semibold">
                <FlaskConical className="h-4 w-4 text-[var(--accent-primary)]" />
                Lab Batches, School Houses &amp; Co-Curricular Teams
              </h3>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={async () => {
                    if (!activeCls) return;
                    const half = Math.ceil(students.length / 2);
                    const batchA = students.slice(0, half).map((s) => s.id);
                    const batchB = students.slice(half).map((s) => s.id);
                    const a = await tauriApi.upsertStudentGroup({
                      class_id: activeCls.id,
                      name: `${activeCls.payload.name} — Lab Batch A`,
                      group_kind: "lab_batch",
                      student_ids: batchA,
                      room_id: "Science Lab 1",
                      mentor_teacher: "Lab In-Charge",
                      schedule_slot: "Tue & Thu • P5–P6",
                      color: "blue",
                      house_points: 0,
                    });
                    const b = await tauriApi.upsertStudentGroup({
                      class_id: activeCls.id,
                      name: `${activeCls.payload.name} — Lab Batch B`,
                      group_kind: "lab_batch",
                      student_ids: batchB,
                      room_id: "ICT / CS Lab",
                      mentor_teacher: "Lab In-Charge",
                      schedule_slot: "Wed & Fri • P5–P6",
                      color: "emerald",
                      house_points: 0,
                    });
                    setGroups((prev) => [b, a, ...prev]);
                    markSaved();
                  }}
                  className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <GitFork className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Auto-Split Lab Batches (A &amp; B)
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    if (!activeCls) return;
                    const defs = [
                      { name: "Shivaji House", color: "red", room: "Block A Hall" },
                      { name: "Tagore House", color: "blue", room: "Block B Hall" },
                      { name: "Ashoka House", color: "emerald", room: "Block C Hall" },
                      { name: "Raman House", color: "amber", room: "Block D Hall" },
                    ];
                    const buckets: string[][] = [[], [], [], []];
                    students.forEach((s, idx) => buckets[idx % 4].push(s.id));
                    const created = await Promise.all(
                      defs.map((d, i) =>
                        tauriApi.upsertStudentGroup({
                          class_id: activeCls.id,
                          name: d.name,
                          group_kind: "house",
                          student_ids: buckets[i],
                          room_id: d.room,
                          color: d.color,
                          house_points: 0,
                        })
                      )
                    );
                    setGroups((prev) => [...created, ...prev]);
                    markSaved();
                  }}
                  className="inline-flex items-center gap-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-medium hover:bg-[var(--bg-hover)]"
                >
                  <Shield className="h-3.5 w-3.5 text-[var(--accent-primary)]" /> Seed 4 School Houses
                </button>
              </div>
            </div>

            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newGrpName.trim() || !activeCls) return;
                const created = await tauriApi.upsertStudentGroup({
                  class_id: activeCls.id,
                  name: newGrpName.trim(),
                  group_kind: newGrpKind,
                  student_ids: [],
                  room_id: newGrpRoom.trim() || null,
                  mentor_teacher: newGrpMentor.trim() || null,
                  schedule_slot: newGrpSchedule.trim() || null,
                  color: newGrpColor,
                  house_points: 0,
                });
                setGroups((prev) => [created, ...prev]);
                setNewGrpName("");
                setNewGrpRoom("");
                setNewGrpMentor("");
                setNewGrpSchedule("");
                markSaved();
              }}
              className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-6"
            >
              <select
                value={newGrpKind}
                onChange={(e) => setNewGrpKind(e.target.value as StudentGroupPayload["group_kind"])}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              >
                <option value="lab_batch">Lab Batch</option>
                <option value="house">House / Club</option>
                <option value="remedial">Remedial Cohort</option>
                <option value="project_team">Project Team</option>
              </select>
              <input
                value={newGrpName}
                onChange={(e) => setNewGrpName(e.target.value)}
                placeholder="Name (e.g. Physics Lab Batch B)"
                required
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs lg:col-span-2"
              />
              <input
                value={newGrpRoom}
                onChange={(e) => setNewGrpRoom(e.target.value)}
                placeholder="Lab / Room (e.g. Chem Lab)"
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              />
              <input
                value={newGrpMentor}
                onChange={(e) => setNewGrpMentor(e.target.value)}
                placeholder="Mentor / House Master"
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              />
              <div className="flex gap-2">
                <select
                  value={newGrpColor}
                  onChange={(e) => setNewGrpColor(e.target.value)}
                  className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1.5 text-xs"
                >
                  <option value="indigo">Indigo</option>
                  <option value="red">Red</option>
                  <option value="blue">Blue</option>
                  <option value="emerald">Green</option>
                  <option value="amber">Amber</option>
                </select>
                <button
                  type="submit"
                  className="flex-1 rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-medium text-white"
                >
                  Create
                </button>
              </div>
            </form>
          </SurfaceCard>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {groups.map((g) => {
              const memberStudents = g.payload.student_ids
                .map((sid) => students.find((s) => s.id === sid))
                .filter((s): s is JsonDocument<StudentPayload> => Boolean(s));
              const availableStudents = students.filter(
                (s) => !g.payload.student_ids.includes(s.id)
              );
              const qStu = quickStuMap[g.id] ?? { name: "", roll: "" };
              const saveGroupPatch = async (patch: Partial<StudentGroupPayload>) => {
                setSaveStatus("saving");
                const updated = await tauriApi.upsertStudentGroup(
                  { ...g.payload, ...patch },
                  g.id
                );
                setGroups((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
                markSaved();
              };

              return (
                <SurfaceCard key={g.id} className="space-y-3 p-5">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="rounded bg-[var(--bg-active)] px-2 py-0.5 text-[11px] font-semibold uppercase text-[var(--accent-primary)]">
                          {g.payload.group_kind.replace("_", " ")}
                        </span>
                        <span className="text-[11px] text-[var(--text-muted)]">
                          {g.payload.student_ids.length} member(s)
                        </span>
                        {g.payload.room_id && (
                          <span className="rounded bg-[var(--bg-canvas)] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                            Room: {g.payload.room_id}
                          </span>
                        )}
                      </div>
                      <h3 className="mt-1.5 text-base font-semibold">{g.payload.name}</h3>
                      <p className="text-xs text-[var(--text-secondary)]">
                        {g.payload.mentor_teacher ? `Mentor: ${g.payload.mentor_teacher}` : "No mentor assigned"}
                        {g.payload.schedule_slot ? ` • ${g.payload.schedule_slot}` : ""}
                      </p>
                    </div>

                    <div className="flex items-center gap-1">
                      <div className="flex items-center gap-1 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs">
                        <span className="font-semibold text-[var(--accent-primary)]">
                          {g.payload.house_points ?? 0} pts
                        </span>
                        <button
                          type="button"
                          onClick={() =>
                            saveGroupPatch({ house_points: (g.payload.house_points ?? 0) + 5 })
                          }
                          className="rounded bg-[var(--bg-active)] px-1.5 py-0.5 text-[10px] font-bold text-[var(--accent-primary)]"
                        >
                          +5
                        </button>
                        <button
                          type="button"
                          onClick={() =>
                            saveGroupPatch({
                              house_points: Math.max(0, (g.payload.house_points ?? 0) - 5),
                            })
                          }
                          className="rounded px-1.5 py-0.5 text-[10px] text-[var(--text-muted)] hover:bg-[var(--bg-hover)]"
                        >
                          -5
                        </button>
                      </div>
                      <button
                        onClick={async () => {
                          await tauriApi.deleteRecord("student_groups", g.id);
                          setGroups((prev) => prev.filter((x) => x.id !== g.id));
                          markSaved();
                        }}
                        className="rounded p-1.5 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                        title="Delete Group"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </div>

                  {/* Assigned Students List */}
                  <div className="space-y-1.5 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-2.5">
                    <div className="text-[11px] font-semibold text-[var(--text-secondary)]">
                      Members &amp; Captain
                    </div>
                    {memberStudents.length === 0 ? (
                      <p className="text-xs text-[var(--text-muted)]">
                        No students assigned yet. Pick from class roster or quick-add below.
                      </p>
                    ) : (
                      <div className="flex flex-wrap gap-1.5">
                        {memberStudents.map((stu) => {
                          const isCaptain = g.payload.captain_student_id === stu.id;
                          return (
                            <span
                              key={stu.id}
                              className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs ${
                                isCaptain
                                  ? "border-[var(--accent-primary)] bg-[var(--bg-active)] font-semibold text-[var(--accent-primary)]"
                                  : "border-[var(--border-default)] bg-[var(--bg-surface)]"
                              }`}
                            >
                              <button
                                type="button"
                                onClick={() =>
                                  saveGroupPatch({
                                    captain_student_id: isCaptain ? null : stu.id,
                                  })
                                }
                                title={isCaptain ? "Group Captain / Leader" : "Set as Captain / Leader"}
                                className="hover:text-[var(--accent-primary)]"
                              >
                                <Crown
                                  className={`h-3 w-3 ${
                                    isCaptain ? "text-[var(--accent-primary)]" : "text-[var(--text-muted)]"
                                  }`}
                                />
                              </button>
                              #{stu.payload.roll_no} {stu.payload.full_name}
                              <button
                                type="button"
                                onClick={() =>
                                  saveGroupPatch({
                                    student_ids: g.payload.student_ids.filter((id) => id !== stu.id),
                                    captain_student_id: isCaptain ? null : g.payload.captain_student_id,
                                  })
                                }
                                className="text-[var(--text-muted)] hover:text-[var(--status-danger)]"
                                title="Remove from group"
                              >
                                <X className="h-3 w-3" />
                              </button>
                            </span>
                          );
                        })}
                      </div>
                    )}
                  </div>

                  {/* Add Existing Student or Quick-Create New Student into Group */}
                  <div className="flex flex-wrap items-center gap-2 text-xs">
                    {availableStudents.length > 0 && (
                      <select
                        value=""
                        onChange={(e) => {
                          if (!e.target.value) return;
                          saveGroupPatch({
                            student_ids: [...g.payload.student_ids, e.target.value],
                          });
                        }}
                        className="rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 text-xs"
                      >
                        <option value="">+ Assign enrolled student…</option>
                        {availableStudents.map((s) => (
                          <option key={s.id} value={s.id}>
                            #{s.payload.roll_no} {s.payload.full_name}
                          </option>
                        ))}
                      </select>
                    )}

                    <form
                      onSubmit={async (e) => {
                        e.preventDefault();
                        if (!activeCls || !qStu.name.trim() || !qStu.roll.trim()) return;
                        const createdStu = await tauriApi.upsertStudent({
                          class_id: activeCls.id,
                          roll_no: qStu.roll.trim(),
                          full_name: qStu.name.trim(),
                        });
                        setStudents((prev) => [...prev, createdStu]);
                        await saveGroupPatch({
                          student_ids: [...g.payload.student_ids, createdStu.id],
                        });
                        setQuickStuMap((m) => ({ ...m, [g.id]: { name: "", roll: "" } }));
                      }}
                      className="flex flex-1 flex-wrap items-center gap-1.5"
                    >
                      <input
                        value={qStu.roll}
                        onChange={(e) =>
                          setQuickStuMap((m) => ({
                            ...m,
                            [g.id]: { ...qStu, roll: e.target.value },
                          }))
                        }
                        placeholder="Roll #"
                        className="w-16 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                      />
                      <input
                        value={qStu.name}
                        onChange={(e) =>
                          setQuickStuMap((m) => ({
                            ...m,
                            [g.id]: { ...qStu, name: e.target.value },
                          }))
                        }
                        placeholder="Quick-add new student…"
                        className="min-w-[130px] flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2 py-1 text-xs"
                      />
                      <button
                        type="submit"
                        className="inline-flex items-center gap-1 rounded bg-[var(--bg-active)] px-2.5 py-1 font-medium text-[var(--accent-primary)]"
                      >
                        <UserPlus className="h-3 w-3" /> Add
                      </button>
                    </form>
                  </div>
                </SurfaceCard>
              );
            })}
          </div>
        </div>
      )}

      {activeTab === "competencies" && (
        <SurfaceCard className="space-y-4 p-5">
          <h3 className="flex items-center gap-2 text-sm font-semibold">
            <BookOpen className="h-4 w-4 text-[var(--accent-primary)]" /> NCF-SE 2023 Competency Matrix
          </h3>
          <form
            onSubmit={async (e) => {
              e.preventDefault();
              if (!newCompCode.trim()) return;
              const saved = await tauriApi.recordStudentCompetency({
                student_id: students[0]?.id ?? "stu_demo",
                competency_code: newCompCode.trim(),
                mastery_level: "beginner",
                evidence_note: newCompNote.trim(),
              });
              setCompetencies((prev) => [saved, ...prev.filter((x) => x.id !== saved.id)]);
              setNewCompCode("");
              setNewCompNote("");
              markSaved();
            }}
            className="flex flex-wrap gap-2"
          >
            <input
              value={newCompCode}
              onChange={(e) => setNewCompCode(e.target.value)}
              placeholder="NCF Code (e.g. C-1.1)"
              className="w-36 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
            />
            <input
              value={newCompNote}
              onChange={(e) => setNewCompNote(e.target.value)}
              placeholder="Evidence / learning outcome…"
              className="flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
            />
            <button
              type="submit"
              className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-white"
            >
              Record Competency
            </button>
          </form>

          <div className="space-y-2 text-xs">
            {competencies.map((c) => (
              <div key={c.id} className="flex flex-wrap items-center justify-between gap-2 rounded bg-[var(--bg-canvas)] p-3">
                <span>
                  <strong>{c.payload.competency_code}:</strong> {c.payload.evidence_note || "Recorded"}
                </span>
                <select
                  value={c.payload.mastery_level}
                  onChange={async (e) => {
                    const updated = await tauriApi.recordStudentCompetency({
                      ...c.payload,
                      mastery_level: e.target.value as StudentCompetencyPayload["mastery_level"],
                    });
                    setCompetencies((prev) => prev.map((x) => (x.id === updated.id ? updated : x)));
                    markSaved();
                  }}
                  className="rounded-full border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-semibold capitalize"
                >
                  <option value="beginner">Beginner</option>
                  <option value="progressing">Progressing</option>
                  <option value="proficient">Proficient</option>
                  <option value="advanced">Advanced</option>
                </select>
              </div>
            ))}
          </div>
        </SurfaceCard>
      )}

      {activeTab === "hpc" && (
        <SurfaceCard className="space-y-5 p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-3">
              <h3 className="text-base font-semibold">PARAKH 360° Holistic Progress Card</h3>
              <select
                value={selectedHpcStudentId}
                onChange={(e) => setSelectedHpcStudentId(e.target.value)}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs font-medium"
              >
                {students.length === 0 ? (
                  <option value="">Default Demo Student (add students in Roster)</option>
                ) : (
                  students.map((s) => (
                    <option key={s.id} value={s.id}>
                      #{s.payload.roll_no} {s.payload.full_name}
                    </option>
                  ))
                )}
              </select>
            </div>
            <div className="flex items-center gap-2">
              <span className="rounded-full bg-[var(--status-success-bg)] px-3 py-1 text-xs font-semibold text-[var(--status-success)]">
                Overall: {overallHpcPct.toFixed(1)}% ({computeCbseGrade(overallHpcPct)})
              </span>
              <button
                onClick={handleSaveHpc}
                className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-3.5 py-1.5 text-xs font-medium text-white"
              >
                Save HPC to Vault
              </button>
            </div>
          </div>

          {students.length > 0 && (
            <div className="flex flex-wrap items-center gap-1.5 rounded-[var(--radius-md)] bg-[var(--bg-canvas)] p-2.5 text-xs">
              <span className="mr-1 font-semibold text-[var(--text-secondary)]">Students:</span>
              {students.map((s) => {
                const savedDoc = hpcRecords.find((h) => h.payload.student_id === s.id);
                const isSelected = selectedHpcStudentId === s.id;
                return (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => setSelectedHpcStudentId(s.id)}
                    className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
                      isSelected
                        ? "bg-[var(--accent-primary)] text-[var(--text-on-accent)]"
                        : "border border-[var(--border-default)] bg-[var(--bg-surface)] text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                    }`}
                  >
                    #{s.payload.roll_no} {s.payload.full_name}{" "}
                    {savedDoc ? `• ${savedDoc.payload.overall_grade}` : "• Draft"}
                  </button>
                );
              })}
            </div>
          )}

          <div className="space-y-2">
            {hpcSubjects.map((sub) => {
              const pct =
                ((sub.theory + sub.practical) / Math.max(1, sub.theoryMax + sub.practicalMax)) * 100;
              return (
                <div
                  key={sub.id}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-[var(--radius-md)] border border-[var(--border-subtle)] bg-[var(--bg-canvas)] p-3 text-xs"
                >
                  <span className="w-48 font-semibold">{sub.name}</span>
                  <label className="flex items-center gap-1.5">
                    Theory (/{sub.theoryMax}):
                    <input
                      type="number"
                      min={0}
                      max={sub.theoryMax}
                      value={sub.theory}
                      onChange={(e) =>
                        setHpcSubjects((prev) =>
                          prev.map((x) => (x.id === sub.id ? { ...x, theory: Number(e.target.value) } : x))
                        )
                      }
                      className="w-16 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
                    />
                  </label>
                  <label className="flex items-center gap-1.5">
                    Practical (/{sub.practicalMax}):
                    <input
                      type="number"
                      min={0}
                      max={sub.practicalMax}
                      value={sub.practical}
                      onChange={(e) =>
                        setHpcSubjects((prev) =>
                          prev.map((x) =>
                            x.id === sub.id ? { ...x, practical: Number(e.target.value) } : x
                          )
                        )
                      }
                      className="w-16 rounded border border-[var(--border-default)] bg-[var(--bg-surface)] px-2 py-1"
                    />
                  </label>
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-[var(--accent-primary)]">
                      {pct.toFixed(0)}% ({computeCbseGrade(pct)})
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        setHpcSubjects((prev) => prev.filter((x) => x.id !== sub.id))
                      }
                      className="rounded p-1 text-[var(--text-muted)] hover:bg-[var(--status-danger-bg)] hover:text-[var(--status-danger)]"
                      title="Remove Subject"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>

          <form
            onSubmit={(e) => {
              e.preventDefault();
              const trimmed = newHpcSubjName.trim();
              if (!trimmed) return;
              const code = trimmed.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 8) || `SUBJ${Date.now()}`;
              if (hpcSubjects.some((s) => s.name.toLowerCase() === trimmed.toLowerCase())) return;
              setHpcSubjects((prev) => [
                ...prev,
                {
                  id: `${code}_${Date.now()}`,
                  name: trimmed,
                  theory: 0,
                  theoryMax: 80,
                  practical: 0,
                  practicalMax: 20,
                },
              ]);
              setNewHpcSubjName("");
            }}
            className="flex flex-wrap items-center gap-2 rounded-[var(--radius-md)] border border-dashed border-[var(--border-default)] p-3 text-xs"
          >
            <input
              list="hpc-subject-presets"
              value={newHpcSubjName}
              onChange={(e) => setNewHpcSubjName(e.target.value)}
              placeholder="Add any subject (e.g. Physics, Economics, Urdu)…"
              className="w-full flex-1 rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-2.5 py-1.5 sm:w-auto sm:min-w-[220px]"
            />
            <datalist id="hpc-subject-presets">
              {EXTRA_SUBJECT_PRESETS.map((p) => (
                <option key={p} value={p} />
              ))}
            </datalist>
            <button
              type="submit"
              className="inline-flex items-center gap-1 rounded bg-[var(--bg-active)] px-3 py-1.5 font-medium text-[var(--accent-primary)]"
            >
              <Plus className="h-3.5 w-3.5" /> Add Subject
            </button>
          </form>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {(
              [
                ["teacher", "Teacher Observation"],
                ["student", "Student Self-Reflection"],
                ["peer", "Peer Feedback Summary"],
                ["parent", "Parent / Guardian Note"],
              ] as const
            ).map(([key, label]) => (
              <div key={key}>
                <label className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]">
                  {label}
                </label>
                <textarea
                  rows={2}
                  value={reflections[key]}
                  onChange={(e) => setReflections((r) => ({ ...r, [key]: e.target.value }))}
                  className="w-full rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] p-2 text-xs"
                />
              </div>
            ))}
          </div>
        </SurfaceCard>
      )}

      {activeTab === "gradebook" && (
        <WeightedGradebookTab
          classId={activeClassId}
          subjectCode={activeCls?.payload.subjects?.[0]?.subject_code || "MATH"}
          academicYear={activeCls?.payload.academic_year || "2026-2027"}
          onSyncHpc={() => setActiveTab("hpc")}
        />
      )}

      {activeTab === "peer_workshop" && (
        <PeerWorkshopPanel
          assignmentId={`ws_${activeClassId}`}
          students={students}
        />
      )}

      {activeTab === "forum" && (
        <ClassForumTab forumId={`forum_${activeClassId}`} />
      )}

      {activeTab === "collections" && <CollectionsTab />}

      {activeTab === "batches" && <CourseBatchesTab />}

      {activeTab === "exam_results" && (
        <div className="space-y-3">
          {students.length > 0 && (
            <div className="flex flex-wrap items-center justify-end gap-2">
              <select
                aria-label="Select student for Learner Passbook"
                value={passbookStudentId || students[0].id}
                onChange={(e) => setPassbookStudentId(e.target.value)}
                className="h-8 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-2.5 text-xs text-[var(--text-primary)]"
              >
                {students.map((stu) => (
                  <option key={stu.id} value={stu.id}>
                    {stu.payload.roll_no ? `#${stu.payload.roll_no} ` : ""}
                    {stu.payload.full_name}
                  </option>
                ))}
              </select>
              <button
                type="button"
                onClick={() => {
                  const chosen =
                    students.find((s) => s.id === passbookStudentId) ?? students[0];
                  setPassbookTarget({
                    type: "student",
                    id: chosen.id,
                    name: chosen.payload.full_name,
                  });
                }}
                className="inline-flex h-8 items-center gap-1.5 rounded-[var(--radius-sm)] border border-[var(--border-default)] bg-[var(--bg-surface)] px-3 text-xs font-medium hover:bg-[var(--bg-hover)]"
              >
                <Award className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                Open Learner Passbook
              </button>
            </div>
          )}
          <ExamResultsVerificationPanel students={students} />
        </div>
      )}

      {passbookTarget && (
        <LearnerPassbookDrawer
          open={true}
          onClose={() => setPassbookTarget(null)}
          recipientType={passbookTarget.type}
          recipientId={passbookTarget.id}
          recipientName={passbookTarget.name}
        />
      )}

      <ClassroomLanModal
        open={lanModalOpen}
        onClose={() => setLanModalOpen(false)}
        classId={activeClassId}
      />

      {activeTab === "badges" && (
        <div className="space-y-4">
          <SurfaceCard className="p-4">
            <form
              onSubmit={async (e) => {
                e.preventDefault();
                if (!newBadgeName.trim() || !activeCls) return;
                const saved = await tauriApi.awardBadge({
                  classId: activeCls.id,
                  studentId: newBadgeRecipient || "stu_demo",
                  name: newBadgeName.trim(),
                  criteria: "Awarded by Class Teacher",
                });
                setBadges((prev) => [saved, ...prev]);
                setNewBadgeName("");
                markSaved();
              }}
              className="flex flex-wrap gap-2"
            >
              <input
                value={newBadgeName}
                onChange={(e) => setNewBadgeName(e.target.value)}
                placeholder="Badge title (e.g. Science Lab Safety)"
                className="flex-1 rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
              />
              <select
                value={newBadgeRecipient}
                onChange={(e) => setNewBadgeRecipient(e.target.value)}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-xs"
              >
                {students.map((s) => (
                  <option key={s.id} value={s.id}>
                    {s.payload.full_name}
                  </option>
                ))}
              </select>
              <button
                type="submit"
                className="rounded-[var(--radius-md)] bg-[var(--accent-primary)] px-4 py-1.5 text-xs font-medium text-white"
              >
                Award Badge
              </button>
            </form>
          </SurfaceCard>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            {badges.map((b) => (
              <SurfaceCard key={b.id} className="flex items-start justify-between p-4">
                <div>
                  <Award className="h-6 w-6 text-[var(--status-warning)]" />
                  <div className="mt-2 text-sm font-semibold">{b.payload.name}</div>
                  <div className="mt-1 text-xs text-[var(--text-secondary)]">{b.payload.criteria}</div>
                </div>
                <button
                  onClick={async () => {
                    await tauriApi.deleteRecord("badges", b.id);
                    setBadges((prev) => prev.filter((x) => x.id !== b.id));
                    markSaved();
                  }}
                  className="rounded p-1 text-[var(--status-danger)] hover:bg-[var(--status-danger-bg)]"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              </SurfaceCard>
            ))}
          </div>
        </div>
      )}

      {newClassOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-sm">
          <SurfaceCard elevated className="w-full max-w-md p-6">
            <div className="flex items-center justify-between">
              <h3 className="text-base font-semibold">Create New Class (NEP 5+3+3+4)</h3>
              <button onClick={() => setNewClassOpen(false)}>
                <X className="h-4 w-4 text-[var(--text-muted)]" />
              </button>
            </div>
            <form onSubmit={handleCreateClass} className="mt-4 space-y-3 text-xs">
              <input
                type="number"
                min={1}
                max={12}
                value={newClsGrade}
                onChange={(e) => setNewClsGrade(Number(e.target.value))}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                placeholder="Grade (1-12)"
              />
              <input
                value={newClsSection}
                onChange={(e) => setNewClsSection(e.target.value)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
                placeholder="Section"
              />
              <select
                value={newClsBoard}
                onChange={(e) => setNewClsBoard(e.target.value)}
                className="w-full rounded border border-[var(--border-default)] bg-[var(--bg-canvas)] px-3 py-1.5 text-sm"
              >
                <option value="CBSE">CBSE</option>
                <option value="CISCE">CISCE</option>
                <option value="KA_KSEAB">Karnataka KSEAB</option>
                <option value="MH_MSBSHSE">Maharashtra MSBSHSE</option>
              </select>
              <button
                type="submit"
                className="w-full rounded-[var(--radius-md)] bg-[var(--accent-primary)] py-2 text-sm font-medium text-white"
              >
                Create Class
              </button>
            </form>
          </SurfaceCard>
        </div>
      )}

      {chooserOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4 backdrop-blur-sm">
          <SurfaceCard elevated className="w-full max-w-lg p-6">
            <div className="flex items-center justify-between">
              <h3 className="flex items-center gap-2 text-base font-semibold">
                <LayoutGrid className="h-4 w-4 text-[var(--accent-primary)]" /> MCraft Activity Chooser
              </h3>
              <button onClick={() => setChooserOpen(false)}>
                <X className="h-4 w-4 text-[var(--text-muted)]" />
              </button>
            </div>
            <div className="mt-4 grid grid-cols-2 gap-3 text-xs">
              <button
                onClick={() => handleAddActivity("bagless_day", "experiential", "10 Bagless Days: Local Craft & STEM Visit")}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] p-3 text-start hover:border-[var(--accent-primary)]"
              >
                <div className="font-semibold text-[var(--accent-primary)]">Experiential / Bagless Day</div>
                <div className="mt-1 text-[var(--text-secondary)]">NEP 2020 10 Bagless Days</div>
              </button>
              <button
                onClick={() => handleAddActivity("activity", "assessment", "Competency Quiz (Assertion-Reason)")}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] p-3 text-start hover:border-[var(--accent-primary)]"
              >
                <div className="font-semibold text-[var(--status-warning)]">Assessment (Gradable)</div>
                <div className="mt-1 text-[var(--text-secondary)]">CBSE Competency Test</div>
              </button>
              <button
                onClick={() => handleAddActivity("subsection", "resources", "NCERT & DIKSHA QR Chapter Pack")}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] p-3 text-start hover:border-[var(--accent-primary)]"
              >
                <div className="font-semibold text-[var(--status-success)]">Resources / Subsection</div>
                <div className="mt-1 text-[var(--text-secondary)]">Nested NCERT chapters</div>
              </button>
              <button
                onClick={() => handleAddActivity("activity", "collaboration", "Peer & Self-Assessment Workshop")}
                className="rounded-[var(--radius-md)] border border-[var(--border-default)] p-3 text-start hover:border-[var(--accent-primary)]"
              >
                <div className="font-semibold text-[var(--status-info)]">Collaboration (360° HPC)</div>
                <div className="mt-1 text-[var(--text-secondary)]">Feeds Peer &amp; Self-Reflections</div>
              </button>
            </div>
          </SurfaceCard>
        </div>
      )}
    </div>
  );
};
