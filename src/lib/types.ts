export interface JsonDocument<T> {
  id: string;
  schema_version: number;
  payload: T;
  created_at: string;
  updated_at: string;
}

export interface VaultStatus {
  initialized: boolean;
  unlocked: boolean;
  vault_root: string;
  use_keychain?: boolean;
  touch_id_available?: boolean;
}

export interface SubjectAllocation {
  subject_code: string;
  subject_name: string;
  teacher_id?: string | null;
  periods_per_week: number;
  requires_lab?: boolean;
}

export interface CourseClassPayload {
  name: string;
  grade_level: number;
  section: string;
  board_code: string;
  academic_year: string;
  class_teacher_id?: string | null;
  subjects: SubjectAllocation[];
  is_archived: number;
}

export interface TeacherPayload {
  employee_code?: string | null;
  full_name: string;
  email?: string | null;
  subjects: string[];
  max_periods_per_day: number;
  max_periods_per_week: number;
  unavailable_slots: { day: string; period_index: number }[];
  is_active: number;
}

export interface IndianStudentMeta {
  apaar_id?: string | null;
  udise_pen?: string | null;
  board_loc_reg_no?: string | null;
  mother_tongue?: string | null;
  house_name?: string | null;
  cwsn?: {
    enabled: boolean;
    compensatory_time_min_per_hr: number;
    scribe_allowed: boolean;
    alternate_visual_questions: boolean;
    dyslexia_friendly_mode: boolean;
    third_language_exemption: boolean;
  } | null;
}

export interface StudentPayload {
  class_id: string;
  roll_no: string;
  full_name: string;
  admission_no?: string | null;
  guardian_name?: string | null;
  guardian_contact?: string | null;
  indian_meta?: IndianStudentMeta | null;
}

export interface PeriodSlotDef {
  index: number;
  start: string;
  end: string;
  kind: "class" | "break" | "assembly";
}

export type TimetableStatus = "draft" | "published";

export interface TimetableEntry {
  id: string;
  day: string;
  period_index: number;
  class_id: string;
  subject_code: string;
  teacher_id: string;
  room_id: string;
  is_double_period: boolean;
  notes?: string | null;
  status?: TimetableStatus;
  proxy_teacher_id?: string | null;
  proxy_date?: string | null;
}

export interface TimetablePayload {
  name: string;
  scope_type: string;
  academic_term: string;
  is_active: number;
  working_days: string[];
  periods: PeriodSlotDef[];
  entries: TimetableEntry[];
  constraints_summary: {
    hard_violations: number;
    soft_score: number;
  };
  published_at?: string | null;
  published_entries?: TimetableEntry[];
}

export interface TimetableConflict {
  conflict_type: "TEACHER" | "ROOM" | "CLASS" | "UNAVAILABLE" | "WORKLOAD" | string;
  severity: "hard" | "soft" | string;
  day: string;
  period_index: number;
  entity_id: string;
  entry_ids: string[];
  details: string;
}

export interface GenerationReport {
  timetable: JsonDocument<TimetablePayload>;
  scheduled_count: number;
  conflicts: TimetableConflict[];
  unscheduled_subjects: string[];
}

export interface TeacherWorkloadRow {
  teacher_id: string;
  teacher_name: string;
  total_periods: number;
  max_periods_per_day: number;
  max_periods_per_week: number;
  peak_day_periods: number;
  utilization_pct: number;
  classes_taught: string[];
  subjects_taught: string[];
}

export interface RoomUtilizationRow {
  room_id: string;
  room_code: string;
  room_name: string;
  room_type: string;
  capacity: number;
  periods_used: number;
  total_slots: number;
  utilization_pct: number;
}

export interface SubjectAllocationRow {
  class_id: string;
  class_name: string;
  subject_code: string;
  subject_name: string;
  planned_periods: number;
  scheduled_periods: number;
  delta: number;
}

export interface ConflictSummary {
  total: number;
  teacher_conflicts: number;
  room_conflicts: number;
  class_conflicts: number;
  unavailable_conflicts: number;
  workload_conflicts: number;
}

export interface TimetableAnalyticsBundle {
  status: string;
  total_entries: number;
  total_weekly_slots: number;
  teacher_workload: TeacherWorkloadRow[];
  room_utilization: RoomUtilizationRow[];
  subject_allocation: SubjectAllocationRow[];
  conflict_summary: ConflictSummary;
  conflicts: TimetableConflict[];
}

export interface WeeklyPacingBlock {
  week_number: number;
  title: string;
  ncert_chapter_ids: string[];
  learning_outcomes: string;
  classroom_activities: string;
  homework: string;
  assessment_checkpoint: string;
  completion_pct: number;
}

export interface StudyPlanPayload {
  title: string;
  class_id: string;
  subject_code: string;
  teacher_id: string;
  board_code: string;
  language_code: string;
  status: string;
  term_start: string;
  term_end: string;
  content_json: unknown;
  plain_text: string;
  weekly_blocks: WeeklyPacingBlock[];
}

export interface GrammarDiagnostic {
  start_char: number;
  end_char: number;
  severity: "error" | "warning" | "style";
  rule_id: string;
  message: string;
  suggestions: string[];
  engine?: string;
}

export interface WritingAnalysisReport {
  diagnostics: GrammarDiagnostic[];
  flesch_reading_ease: number;
  flesch_kincaid_grade: number;
  style_score: number;
  passive_voice_count: number;
  sticky_sentence_count: number;
  word_count: number;
  sentence_count: number;
}

export interface AttendanceEntry {
  student_id: string;
  roll_no: string;
  student_name: string;
  status: "present" | "absent" | "late" | "excused";
  raw_ocr_token: string;
  confidence: number;
  manually_overridden: boolean;
}

export interface AttendanceRecordPayload {
  class_id: string;
  date: string;
  session_slot: string;
  source_type: string;
  source_photo_relpath?: string | null;
  taken_by_teacher_id: string;
  summary: {
    total_students: number;
    present: number;
    absent: number;
    late: number;
    excused: number;
  };
  entries: AttendanceEntry[];
}

export interface LowAttendanceAlert {
  student_id: string;
  roll_no: string;
  full_name: string;
  total_sessions: number;
  attended_sessions: number;
  attendance_pct: number;
}

export interface AttendancePolicy {
  min_required_pct: number;
  condonation_floor_pct: number;
  late_policy: "count_present" | "half_day" | "n_lates_one_absent";
  lates_per_absent: number;
  excused_counts_as_present: boolean;
  consecutive_absent_alert_days: number;
  academic_year: string;
}

export interface AttendanceHolidayPayload {
  date: string;
  name: string;
  kind: "public_holiday" | "school_event" | "exam_prep" | "vacation";
  academic_year: string;
}

export interface FacultyAttendanceEntry {
  teacher_id: string;
  teacher_name: string;
  department: string;
  status: "present" | "absent" | "casual_leave" | "medical_leave" | "on_duty" | "half_day";
  check_in_time?: string | null;
  check_out_time?: string | null;
  remarks?: string | null;
  proxy_assigned?: boolean;
}

export interface FacultyAttendancePayload {
  date: string;
  recorded_by: string;
  entries: FacultyAttendanceEntry[];
}

export interface FacultyAttendanceSummaryRow {
  teacher_id: string;
  teacher_name: string;
  department: string;
  total_days: number;
  present: number;
  absent: number;
  casual_leave: number;
  medical_leave: number;
  on_duty: number;
  half_day: number;
  attendance_pct: number;
}

export interface SubjectAttendanceBreakdown {
  subject_code: string;
  total_sessions: number;
  attended_sessions: number;
  attendance_pct: number;
}

export interface CalendarDayStatus {
  date: string;
  status: "present" | "absent" | "late" | "excused" | "holiday" | "mixed";
  sessions_count: number;
}

export interface StudentAttendanceReport {
  student_id: string;
  roll_no: string;
  full_name: string;
  class_id: string;
  total_sessions: number;
  present: number;
  absent: number;
  late: number;
  excused: number;
  raw_pct: number;
  effective_pct: number;
  approved_condonation_days: number;
  eligibility_status: "eligible" | "condonation_needed" | "detained_risk";
  sessions_needed_for_target: number;
  safe_absences_remaining: number;
  current_absent_streak: number;
  subject_breakdown: SubjectAttendanceBreakdown[];
  calendar_days: CalendarDayStatus[];
}

export interface ClassAttendanceSummaryRow {
  student_id: string;
  roll_no: string;
  full_name: string;
  total_sessions: number;
  present: number;
  absent: number;
  late: number;
  excused: number;
  raw_pct: number;
  effective_pct: number;
  eligibility_status: "eligible" | "condonation_needed" | "detained_risk";
  current_absent_streak: number;
}

export interface ClassAttendanceSummary {
  class_id: string;
  from_date: string;
  to_date: string;
  subject_code?: string | null;
  total_sessions: number;
  average_attendance_pct: number;
  holiday_count: number;
  rows: ClassAttendanceSummaryRow[];
}

export interface ConsecutiveAbsentAlert {
  student_id: string;
  roll_no: string;
  full_name: string;
  class_id: string;
  streak_days: number;
  last_absent_date: string;
}

export interface AdminAttendanceOverview {
  date: string;
  total_classes: number;
  classes_marked_today: number;
  total_students: number;
  students_present_today: number;
  student_attendance_pct_today: number;
  total_faculty: number;
  faculty_present_today: number;
  faculty_absent_ids: string[];
  low_attendance_student_count: number;
  consecutive_absent_alerts: ConsecutiveAbsentAlert[];
}

export interface BulkRosterImportResult {
  imported: number;
  skipped: number;
  errors: string[];
}

export interface HighlightRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface NcertHighlight {
  id: string;
  chapter_id: string;
  page: number;
  color: string;
  text: string;
  x: number;
  y: number;
  w: number;
  h: number;
  rects?: HighlightRect[];
  created_at: string;
}

export interface NcertAnnotation {
  id: string;
  chapter_id: string;
  page: number;
  note_text: string;
  x?: number | null;
  y?: number | null;
  color?: string | null;
  created_at: string;
}

export type PdfMarkupKind =
  | "pen"
  | "highlighter_stroke"
  | "box"
  | "circle"
  | "arrow"
  | "underline"
  | "strikethrough"
  | "text"
  | "stamp"
  | "signature"
  | "equation";

export interface NcertMarkup {
  id: string;
  chapter_id: string;
  page: number;
  kind: PdfMarkupKind | string;
  color: string;
  points: [number, number][];
  bbox?: [number, number, number, number] | null;
  stroke_width?: number;
  opacity?: number;
  rotation_deg?: number;
  text_content?: string | null;
  asset_data_url?: string | null;
  stamp_kind?: string | null;
  created_at: string;
}

export interface PdfTextItem {
  text: string;
  x: number;
  y: number;
  w: number;
  h: number;
  font_size?: number;
  bold?: boolean;
  italic?: boolean;
}

export interface PdfPageLine {
  text: string;
  x: number;
  y: number;
  w: number;
  h: number;
  font_size: number;
  bold: boolean;
  italic: boolean;
}

export interface PdfPageContent {
  page: number;
  width: number;
  height: number;
  items: PdfTextItem[];
  lines?: PdfPageLine[];
}

export interface PdfReadResult {
  source_path: string;
  parser: string;
  detected_script?: string;
  detected_encoding?: string;
  quality_score?: number;
  is_rtl?: boolean;
  pages: PdfPageContent[];
}

export interface OcrRuntimeStatus {
  indic_photo_ocr_available: boolean;
  device: string;
  tesseract_available: boolean;
  installed_tesseract_langs: string[];
  pdftoppm_available: boolean;
}

export interface NcertBookPayload {
  grade_level: number;
  subject_category: string;
  language_code: string;
  book_title: string;
  ncert_portal_url: string;
  local_pdf_relpath?: string | null;
  chapters: { chapter_id: string; number: number; title: string }[];
  annotations: NcertAnnotation[];
  highlights?: NcertHighlight[];
  markups?: NcertMarkup[];
  edition?: "ncf_2023" | "legacy" | string | null;
  replaced_titles?: string[];
  qa_source_url?: string | null;
}

export interface BoardFeedSource {
  board_code: string;
  board_name: string;
  board_tier: "central" | "state";
  state_code?: string | null;
  state_name?: string | null;
  region?: string | null;
  adapter_type: string;
  feed_url: string;
}

export interface BoardNewsPayload {
  board_code: string;
  board_name: string;
  board_tier: "central" | "state";
  state_code?: string | null;
  state_name?: string | null;
  region?: string | null;
  title: string;
  summary_text: string;
  circular_url: string;
  content_hash: string;
  published_at: string;
  class_tags: string[];
  is_bookmarked: number;
}

export interface McraftExcalidrawCustomData {
  mcraftRole?: "answer_only" | "callout_label" | "locked_underlay";
  pin?: string;
  label_i18n?: Record<string, string>;
  bioiconId?: string;
  bioiconName?: string;
  bioiconCategory?: string;
  bioiconAuthor?: string;
  bioiconLicense?: string;
  bioiconPath?: string;
  jsxgraphSpec?: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec;
}

export interface BioiconEntry {
  id: string;
  name: string;
  category: string;
  categoryLabel: string;
  license: string;
  author: string;
  authorUrl?: string;
  path: string;
  aspectRatio: number;
  tags: string[];
}

export interface BioiconsManifest {
  version: 1;
  sourceRepo: "https://github.com/duerrsimon/bioicons";
  syncedAt: string;
  totalIcons: number;
  categories: Array<{ id: string; label: string; count: number }>;
  licenses: Array<{ id: string; count: number }>;
  icons: BioiconEntry[];
}

export interface ExcalidrawDiagramSpec {
  kind: "excalidraw";
  subject: "math" | "chemistry" | "biology" | "physics";
  diagram_version: 1;
  alt_text: string;
  caption?: string | null;
  scene_elements: unknown[];
  app_state?: {
    viewBackgroundColor?: string;
    gridSize?: number | null;
  } | null;
  files_manifest?: Record<string, string>;
  question_svg: string;
  solution_svg?: string | null;
}

export interface GeometryDrawingSpec {
  kind: "geometry";
  viewBox: [number, number, number, number];
  alt_text: string;
  caption?: string | null;
  show_grid?: boolean;
  points: Array<{
    id: string;
    x: number;
    y: number;
    label?: string | null;
    label_offset?: [number, number];
    show_dot?: boolean;
  }>;
  primitives: Array<
    | { type: "segment"; from: string; to: string; style?: "solid" | "dashed" | "ray" | "line"; ticks?: 1 | 2 | 3; parallel_arrows?: 1 | 2; label?: string; answer_only?: boolean }
    | { type: "polygon"; vertices: string[]; fill?: string; stroke?: string }
    | { type: "circle"; center: string; radius: number; label?: string; style?: "solid" | "dashed" }
    | { type: "angle_arc"; vertex: string; from: string; to: string; radius?: number; right_angle?: boolean; label?: string; answer_only?: boolean }
    | { type: "axes"; origin: [number, number]; x_range: [number, number]; y_range: [number, number]; x_label?: string; y_label?: string }
    | { type: "curve"; points: Array<[number, number]>; label?: string; style?: "solid" | "dashed" }
  >;
}

export interface BiologyDiagramSpec {
  kind: "biology";
  template_id?: string | null;
  base_svg?: string | null;
  base_image_relpath?: string | null;
  viewBox: [number, number, number, number];
  alt_text: string;
  caption?: string | null;
  label_mode: "labeled" | "blank_letters" | "blank_numbers";
  callouts: Array<{
    pin: string;
    anchor: [number, number];
    label_pos: [number, number];
    label: string;
    label_i18n?: Record<string, string>;
    hide_in_question?: boolean;
  }>;
}

export interface RawSvgDiagramSpec {
  kind: "svg";
  svg_markup: string;
  alt_text: string;
  caption?: string | null;
}

export interface VaultImageDiagramSpec {
  kind: "vault_image";
  image_relpath: string;
  alt_text: string;
  caption?: string | null;
}

export interface JsxGraphDiagramSpec {
  kind: "jsxgraph";
  subject: "math" | "physics" | "statistics" | "chemistry";
  diagram_version: 1;
  alt_text: string;
  caption?: string | null;
  jsxgraph_spec: import("@/components/jsxgraph/jsxgraphSpec").JsxGraphSpec;
  question_svg: string;
  solution_svg?: string | null;
  interactive_in_quiz?: boolean;
}

export type QuestionDiagram =
  | ExcalidrawDiagramSpec
  | GeometryDrawingSpec
  | BiologyDiagramSpec
  | RawSvgDiagramSpec
  | VaultImageDiagramSpec
  | JsxGraphDiagramSpec;

export interface NcertQaImportSummary {
  format_detected: string;
  dry_run: boolean;
  total_seen: number;
  imported_count: number;
  skipped_duplicates: number;
  diagrams_validated: number;
  invalid_count: number;
  warnings: string[];
  sample_stems: string[];
}

export interface NcertQaCoverageRow {
  grade_level: number;
  subject_code: string;
  question_count: number;
  diagram_count: number;
  math_diagrams: number;
  chemistry_diagrams: number;
  biology_diagrams: number;
}

export interface HfDatasetSplit {
  config: string;
  split: string;
  num_rows?: number | null;
}

export interface HfDatasetSplitsResult {
  dataset: string;
  splits: HfDatasetSplit[];
  total_rows?: number | null;
  note?: string | null;
}

export interface HfDatasetImportRequest {
  dataset: string;
  config: string;
  split: string;
  offset: number;
  limit: number;
  query?: string | null;
  default_grade: number;
  default_subject: string;
  dry_run: boolean;
  hf_token?: string | null;
}

export interface HfDatasetImportResult {
  dataset: string;
  config: string;
  split: string;
  offset: number;
  requested_limit: number;
  rows_fetched: number;
  num_rows_total?: number | null;
  features: string[];
  endpoint_used: string;
  summary: NcertQaImportSummary;
}

export interface QuestionPayload {
  grade_level: number;
  subject_code: string;
  question_type: string;
  difficulty: string;
  blooms_level: string;
  language_code: string;
  ncert_chapter_id?: string | null;
  marks: number;
  stem: string;
  options: string[];
  answer_key: string;
  rubric_keywords: string[];
  correct_option_indices?: number[];
  code_block?: string | null;
  code_language?: string | null;
  explanation?: string | null;
  image_relpath?: string | null;
  bank_id?: string | null;
  category_id?: string | null;
  tags?: string[];
  ncert_lo_code?: string | null;
  secondary_language_code?: string | null;
  secondary_stem?: string | null;
  secondary_options?: string[];
  numerical_answer?: number | null;
  numerical_tolerance?: number | null;
  matching_pairs?: [string, string][];
  diagram?: QuestionDiagram | null;
  solution_diagram?: QuestionDiagram | null;
}

export interface QuizRuntimeConfig {
  total_time_seconds: number;
  questions_to_pick?: number | null;
  shuffle_questions: boolean;
  shuffle_options: boolean;
  instant_feedback: boolean;
  allow_partial_credit: boolean;
  zero_on_wrong_multi: boolean;
  negative_mark_ratio: number;
  pass_percentage: number;
  // QuML / Sunbird ED Question Set Player extensions
  mode?: "practice" | "assessment" | "quiz" | "worksheet" | "survey" | "observation";
  max_attempts?: number | null;
  show_hints?: boolean;
  show_solutions?: "immediate" | "after_submit" | "never";
  show_feedback?: boolean;
  allow_skip?: boolean;
  navigation?: "free" | "sequential";
}

export interface BulkImportDefaults {
  grade_level?: number;
  subject_code?: string;
  difficulty?: string;
  blooms_level?: string;
  language_code?: string;
  marks?: number;
  ncert_chapter_id?: string | null;
}

export interface ParseWarning {
  question_index: number;
  message: string;
}

export interface BulkParseResult {
  parsed: QuestionPayload[];
  warnings: ParseWarning[];
}

export interface QuizSessionQuestion {
  question_id: string;
  display_number: number;
  question_type: string;
  marks: number;
  blooms_level: string;
  stem: string;
  code_block?: string | null;
  code_language?: string | null;
  options: string[];
  option_order: number[];
  correct_option_indices: number[];
  explanation?: string | null;
  ncert_lo_code?: string | null;
  numerical_answer?: number | null;
  numerical_tolerance?: number | null;
  secondary_stem?: string | null;
  tags?: string[];
  diagram?: QuestionDiagram | null;
  solution_diagram?: QuestionDiagram | null;
}

export interface QuizSession {
  test_id: string;
  title: string;
  seed: number;
  config: QuizRuntimeConfig;
  max_marks: number;
  questions: QuizSessionQuestion[];
}

export interface QuizAnswerSubmission {
  question_id: string;
  selected_indices: number[];
  text_answer?: string | null;
}

export interface QuizQuestionGrade {
  question_id: string;
  display_number: number;
  status: "correct" | "partial" | "wrong" | "unanswered";
  earned_marks: number;
  max_marks: number;
  selected_indices: number[];
  correct_indices: number[];
  explanation?: string | null;
}

export interface QuizAttemptResult {
  test_id: string;
  seed: number;
  earned_marks: number;
  max_marks: number;
  percentage: number;
  passed: boolean;
  correct_count: number;
  partial_count: number;
  wrong_count: number;
  unanswered_count: number;
  grades: QuizQuestionGrade[];
  missed_question_ids: string[];
}

export interface TestSubmissionPayload {
  test_id: string;
  student_id: string;
  source_pdf_path: string;
  ocr_languages: string[];
  review_status: string;
  answers: {
    question_id: string;
    page_number: number;
    extracted_text: string;
    ocr_confidence: number;
    proposed_marks: number;
    awarded_marks: number;
    max_marks: number;
    teacher_comment: string;
  }[];
  total_score: number;
  max_score: number;
  graded_by: string;
  graded_at?: string | null;
  workflow?: {
    stage: string;
    blind_grading: boolean;
  } | null;
  page_markups?: NcertMarkup[];
  ocr_engine_used?: string | null;
  detected_scripts?: string[];
}

export interface MindMapPayload {
  title: string;
  class_id: string;
  subject_code: string;
  linked_study_plan_id?: string | null;
  linked_ncert_chapter_id?: string | null;
  linked_question_ids?: string[];
  engine_mode?: "whiteboard" | "legacy_flow" | string;
  scene_elements?: unknown[];
  app_state?: Record<string, unknown>;
  files_manifest?: Record<string, string>;
  mermaid_source?: string | null;
  nodes: unknown[];
  edges: unknown[];
  viewport: { x: number; y: number; zoom: number };
}

export interface SearchHit {
  entity_type: string;
  entity_id: string;
  title: string;
  preview: string;
}

// --- V2 Indian Education Standards Types ---
export interface CourseModulePayload {
  class_id: string;
  subject_code: string;
  nep_stage: "foundational" | "preparatory" | "middle" | "secondary";
  parent_section_id?: string | null;
  module_kind: "section" | "subsection" | "activity" | "bagless_day";
  purpose_category: "assessment" | "resources" | "experiential" | "collaboration";
  title: string;
  summary: string;
  ncf_curricular_goal?: string | null;
  ncf_competency_codes: string[];
  diksha_qr_code?: string | null;
  is_gradable: boolean;
  due_date?: string | null;
  sort_order: number;
  is_visible: boolean;
}

export interface HolisticProgressCardPayload {
  class_id: string;
  student_id: string;
  academic_year: string;
  term_code: string;
  grading_scale: string;
  attendance_pct: number;
  scholastic_subjects: {
    subject_code: string;
    subject_name: string;
    theory_score: number;
    theory_max: number;
    practical_ia_score: number;
    practical_ia_max: number;
    total_pct: number;
    letter_grade: string;
    passed_separate_criteria: boolean;
  }[];
  co_scholastic: { area: string; grade: string; remark: string }[];
  reflections_360: {
    teacher_observation: string;
    student_self_reflection: string;
    peer_feedback_summary: string;
    parent_guardian_note: string;
  };
  overall_grade: string;
  promotion_status: string;
}

export interface ExamBlueprintValidationReport {
  total_marks: number;
  competency_based_pct: number;
  constructed_response_pct: number;
  meets_board_norms: boolean;
  warnings: string[];
}

export interface AtRiskStudentReport {
  student_id: string;
  roll_no: string;
  full_name: string;
  attendance_pct: number;
  condonation_eligible: boolean;
  recent_test_avg_pct?: number | null;
  missed_assignments_count: number;
  risk_level: "high" | "medium" | "low";
  reasons: string[];
}

export interface StudentGroupPayload {
  class_id: string;
  name: string;
  group_kind: "lab_batch" | "house" | "remedial" | "project_team" | "custom";
  student_ids: string[];
  room_id?: string | null;
  mentor_teacher?: string | null;
  captain_student_id?: string | null;
  house_points?: number;
  color?: string | null;
  schedule_slot?: string | null;
  notes?: string | null;
}

export interface GlossaryEntryPayload {
  grade_level: number;
  subject_code: string;
  term: string;
  definition: string;
  translations: Record<string, string>;
  formula_latex?: string | null;
  ncert_chapter_id?: string | null;
}

export interface AiSettings {
  enabled: boolean;
  provider: string;
  ollama_endpoint: string;
  model_name: string;
  enabled_class_ids: string[];
}

export interface RoomPayload {
  room_code: string;
  name: string;
  room_type: string;
  capacity: number;
}

export interface AssignmentPayload {
  class_id: string;
  subject_code: string;
  title: string;
  description: string;
  due_date: string;
  max_marks: number;
  rubric: {
    name: string;
    max_marks: number;
    levels: { label: string; points: number; description: string }[];
  }[];
}

export interface GradebookEntryPayload {
  class_id: string;
  student_id: string;
  subject_code: string;
  term_code: string;
  category: string;
  source_id: string;
  score: number;
  max_score: number;
}

export interface TestExamPayload {
  title: string;
  class_id: string;
  subject_code: string;
  exam_date: string;
  duration_minutes: number;
  max_marks: number;
  status: string;
  instructions: string[];
  sections: { name: string; description: string; question_ids: string[] }[];
  quiz_config?: QuizRuntimeConfig;
}

export interface ProxyCandidate {
  teacher_id: string;
  full_name: string;
  teaches_subject: boolean;
  periods_today: number;
  score: number;
}

export interface QuestionItemAnalytics {
  question_id: string;
  attempts_count: number;
  facility_index_pct: number;
  discrimination_index: number;
  average_score: number;
  max_marks: number;
}

export interface AttendanceCondonationPayload {
  class_id: string;
  student_id: string;
  academic_year: string;
  recorded_attendance_pct: number;
  reason_category: string;
  certificate_vault_relpath?: string | null;
  approval_status: string;
  principal_remarks: string;
}

export interface CompetencyFrameworkPayload {
  board_code: string;
  nep_stage: string;
  grade_level: number;
  subject_code: string;
  curricular_goals: {
    goal_code: string;
    title: string;
    competencies: { code: string; description: string; learning_outcomes: string[] }[];
  }[];
}

export interface StudentCompetencyPayload {
  student_id: string;
  competency_code: string;
  mastery_level: "beginner" | "progressing" | "proficient" | "advanced";
  evidence_note: string;
}

export interface BadgePayload {
  class_id: string;
  badge_type: "definition" | "award";
  name: string;
  criteria: string;
  student_id?: string | null;
  awarded_at?: string | null;
  open_badges_jsonld: unknown;
}

export interface ClassroomActivityPayload {
  class_id: string;
  activity_kind: string;
  title: string;
  prompt: string;
  options: string[];
  responses: unknown[];
  status: string;
}

export interface ReportTemplatePayload {
  name: string;
  data_source: string;
  columns: string[];
  filters: unknown;
}

export interface AuditEntry {
  id: string;
  event_type: string;
  actor_id: string;
  target_id: string;
  details: unknown;
  created_at: string;
}

export interface ExamBoardProvider {
  state_name: string;
  board_code: string;
  board_name: string;
  api_setu_issuer: string;
  supported_docs: string[];
  official_portal_url: string;
}

export interface ExamVerificationApiConfigView {
  base_url: string;
  client_id: string;
  has_api_key: boolean;
}

export interface EnrolledInternalExamResult {
  submission_id: string;
  test_id: string;
  exam_title: string;
  subject_code: string;
  exam_date: string;
  total_score: number;
  max_score: number;
  percentage: number;
  cbse_grade: string;
  review_status: string;
}

export interface BoardVerificationResult {
  board_code: string;
  board_name: string;
  state_name: string;
  doc_type: string;
  roll_no: String | string;
  passing_year: string;
  verification_status: string;
  status_message: string;
  official_portal_url: string;
  api_endpoint_called: string;
  raw_certificate_json: unknown;
}

export interface StudentExamVerificationBundle {
  student_id: string;
  student_name: string;
  roll_no: string;
  apaar_id?: string | null;
  fetched_at: string;
  internal_results: EnrolledInternalExamResult[];
  board_verification?: BoardVerificationResult | null;
}

export interface DashboardStudyPlanSummary {
  id: string;
  title: string;
  avg_completion_pct: number;
}

export interface DashboardRecentNoteSummary {
  id: string;
  title: string;
  updated_at: string;
  word_count: number;
}

export interface DashboardTodaySlot {
  id: string;
  period_index: number;
  start_time: string | null;
  end_time: string | null;
  class_id: string;
  subject_code: string;
  teacher_name: string;
  room_id: string;
  is_proxy: boolean;
}

export interface DashboardBootstrap {
  classes: JsonDocument<CourseClassPayload>[];
  active_class_id: string;
  active_timetable_name: string | null;
  timetable_status?: string;
  scheduled_slots_count: number;
  published_slots_count?: number;
  today_day?: string;
  today_slots?: DashboardTodaySlot[];
  students_count?: number;
  teachers_count?: number;
  rooms_count?: number;
  notes_count?: number;
  decks_count?: number;
  pending_ocr_count: number;
  circulars: JsonDocument<BoardNewsPayload>[];
  study_plans: DashboardStudyPlanSummary[];
  recent_notes?: DashboardRecentNoteSummary[];
  at_risk: AtRiskStudentReport[];
  ui_preferences: { theme?: string; language?: string } | null;
}

// ============================================================================
// Slide Show & Presentation Studio (MCraft Slide Studio / DeckCraft Engine)
// ============================================================================

export interface SlideDeckPayload {
  title: string;
  class_id: string;
  subject_code: string;
  theme_id: string;
  aspect_ratio: string; // "16:9" | "4:3" | "custom"
  slide_count: number;
  sections: string[];
  custom_shows: string[];
  linked_study_plan_id?: string | null;
  linked_ncert_book_id?: string | null;
  linked_ncert_chapter_id?: string | null;
  linked_mindmap_id?: string | null;
  linked_question_ids: string[];
  deck_rel_path: string;
  thumbnail_rel_path?: string | null;
  tags: string[];
}

export interface SlideDeckRecord {
  id: string;
  payload: SlideDeckPayload;
  created_at: string;
  updated_at: string;
}

export interface SlideExportRequest {
  deck_id: string;
  format:
    | "pptx"
    | "potx"
    | "ppsx"
    | "deckcraft"
    | "pdf"
    | "png"
    | "jpeg"
    | "gif"
    | "md"
    | "txt"
    | "rtf";
  dest_path: string;
  pdf_layout?: "slides" | "notes" | "handouts";
  handouts_per_page?: 1 | 2 | 3 | 4 | 6 | 9;
  paper_size?: "A4" | "Letter" | "Legal" | "A3";
  orientation?: "landscape" | "portrait";
  slide_range?: string;
  include_hidden?: boolean;
  transparent_background?: boolean;
  scale?: number;
  gif_width?: number;
  gif_seconds_per_slide?: number;
  gif_loop?: boolean;
}

export interface SlideEngineStatus {
  available: boolean;
  cli_path: string | null;
  version: string | null;
  command_count: number;
  web_host_available: boolean;
  mcp_read_root: string;
  mcp_write_root: string;
}

export interface SlideImportResult {
  deck: SlideDeckRecord;
  warnings: string[];
  lost_slides: unknown[];
}

export interface SlideEngineCommandSpec {
  id: string;
  label: string;
  params: string;
}

// ============================================================================
// Prepare Notes Studio (WordCraft + Clean-Room MIT Pure-Rust Indic IME)
// ============================================================================

export type NoteStatus = "draft" | "revised" | "final" | "reference";
export type GoalUnit = "words" | "characters" | "pages";
export type GoalMode = "at_least" | "about" | "at_most";

export interface NoteWritingGoal {
  enabled: boolean;
  target: number;
  unit: GoalUnit;
  mode: GoalMode;
  deadline: string;
}

export interface NoteSnapshot {
  id: string;
  label: string;
  created_at: string;
  content: string;
  word_count: number;
}

export interface NoteImageAttachment {
  id: string;
  caption: string;
  path_or_url: string;
  size_label?: string;
}

export interface PreparedNotePayload {
  title: string;
  class_id: string;
  subject_code: string;
  language_code: string;
  theme_name: string;
  word_count: number;
  page_count: number;
  track_changes_enabled: boolean;
  linked_study_plan_id?: string | null;
  linked_ncert_book_id?: string | null;
  linked_ncert_chapter_id?: string | null;
  linked_mindmap_id?: string | null;
  linked_slide_deck_id?: string | null;
  doc_rel_path: string;
  tags: string[];
  // Additive Studio Fields
  workspace_id?: string;
  folder_id?: string | null;
  status?: NoteStatus;
  favorite?: boolean;
  is_material?: boolean;
  trashed?: boolean;
  sort_order?: number;
  sidecar_notes?: string;
  goal?: NoteWritingGoal;
  snapshots?: NoteSnapshot[];
  images?: NoteImageAttachment[];
  external_file_path?: string | null;
  custom_created_at?: string | null;
  preview_snippet?: string;
}

export interface NoteMetaPatch {
  title?: string;
  folder_id?: string | null;
  workspace_id?: string;
  status?: NoteStatus;
  favorite?: boolean;
  is_material?: boolean;
  trashed?: boolean;
  sort_order?: number;
  sidecar_notes?: string;
  goal?: NoteWritingGoal;
  tags?: string[];
  images?: NoteImageAttachment[];
  custom_created_at?: string | null;
  language_code?: string;
}

export interface NoteWorkspacePayload {
  name: string;
  icon: string;
  color: string;
  goal: NoteWritingGoal;
  template: string;
}

export interface NoteWorkspaceRecord {
  id: string;
  payload: NoteWorkspacePayload;
  created_at: string;
  updated_at: string;
}

export interface NoteFolderPayload {
  workspace_id: string;
  parent_id?: string | null;
  name: string;
  color: string;
  goal: NoteWritingGoal;
  expanded: boolean;
  sort_order: number;
  external_path?: string | null;
}

export interface NoteFolderRecord {
  id: string;
  payload: NoteFolderPayload;
  created_at: string;
  updated_at: string;
}

export interface NoteFilterPayload {
  workspace_id: string;
  name: string;
  color: string;
  keyword: string;
  text_contains: string;
  only_with_goal: boolean;
  status_filter?: NoteStatus | null;
}

export interface NoteFilterRecord {
  id: string;
  payload: NoteFilterPayload;
  created_at: string;
  updated_at: string;
}

export interface BoardColumn {
  id: string;
  title: string;
}

export interface BoardCard {
  id: string;
  column_id: string;
  title: string;
  synopsis: string;
  color: string;
  linked_note_id?: string | null;
  sort_order: number;
}

export interface GridPlanner {
  rows: string[];
  cols: string[];
  cells: Record<string, string>;
}

export interface SnowflakeNode {
  id: string;
  parent_id?: string | null;
  level: string;
  title: string;
  summary: string;
  linked_note_id?: string | null;
}

export interface TimelineEvent {
  id: string;
  time_label: string;
  title: string;
  description: string;
  participants: string;
  color: string;
  sort_order: number;
}

export interface NotePlannerPayload {
  board_columns: BoardColumn[];
  board_cards: BoardCard[];
  grid_planner: GridPlanner;
  snowflake_nodes: SnowflakeNode[];
  timeline_events: TimelineEvent[];
}

export interface DailyWritingEntry {
  date: string;
  words_written: number;
  total_words: number;
  sprint_minutes: number;
}

export interface FrequentWord {
  word: string;
  count: number;
}

export interface NoteStats {
  words: number;
  chars_with_spaces: number;
  chars_no_spaces: number;
  sentences: number;
  paragraphs: number;
  estimated_pages: number;
  reading_minutes: number;
  frequent_words: FrequentWord[];
}

export interface OutlineItem {
  level: number;
  title: string;
  line: number;
}

export interface AnnotationItem {
  kind: "comment" | "annotation" | "footnote" | string;
  text: string;
  line: number;
}

export interface BacklinkHit {
  note_id: string;
  title: string;
  snippet: string;
}

export interface ProofingIssue {
  id: string;
  kind: string;
  message: string;
  line: number;
  original: string;
  suggestion?: string | null;
  engine: string;
}

export interface NoteWritingAnalysis {
  stats: NoteStats;
  outline: OutlineItem[];
  annotations: AnnotationItem[];
  wiki_links: string[];
  images: [string, string][];
  issues: ProofingIssue[];
  flesch_reading_ease?: number | null;
  flesch_kincaid_grade?: number | null;
  passive_voice_count: number;
  style_score?: number | null;
}

export interface BackupEntry {
  filename: string;
  path: string;
  bytes: number;
  created_at: string;
}

export interface MountFolderResult {
  folder: NoteFolderRecord;
  imported_count: number;
  updated_count: number;
}

export interface PreparedNoteRecord {
  id: string;
  payload: PreparedNotePayload;
  created_at: string;
  updated_at: string;
}

export interface IndicCandidate {
  word: string;
  weight: number;
  source: "dictionary" | "greedy" | "phonetic_variant" | string;
}

export interface IndicLanguageInfo {
  code: string;
  name: string;
  native_name: string;
  script: string;
  rtl: boolean;
  learned_count: number;
}

export interface NotesEngineStatus {
  wordcraft_available: boolean;
  wordcraft_cli_path: string | null;
  wordcraft_version: string | null;
  wordcraft_command_count: number;
  web_host_available: boolean;
  indic_languages_count: number;
  indic_engine: string;
  notes_root: string;
}

// ============================================================================
// MIPA Indic Proofreading & Layout Coalescing
// ============================================================================

export interface RawPdfTextItem {
  raw_text: string;
  font_name: string;
  style_family: string;
  left_pct: number;
  right_pct: number;
  top_pct: number;
  height_pct: number;
  font_size_px: number;
  item_width_px: number;
  rotation_deg?: number;
  opacity?: number;
}

export interface ProofreadPageRequest {
  lang_hint?: string | null;
  force_encoding?: string | null;
  viewport_width_px: number;
  viewport_height_px: number;
  zoom: number;
  enable_viterbi: boolean;
  strip_watermarks?: boolean;
  repeated_watermarks?: string[];
  items: RawPdfTextItem[];
}

export interface ProofreadSpan {
  text: string;
  left_pct: number;
  right_pct: number;
  top_pct: number;
  height_pct: number;
  font_size_px: number;
  bold: boolean;
  italic: boolean;
  script: string;
  rtl: boolean;
  was_repaired: boolean;
}

export interface ProofreadParagraph {
  text: string;
  is_heading: boolean;
  font_size_px: number;
  bold: boolean;
  italic: boolean;
  script: string;
  rtl: boolean;
  repaired_word_count: number;
}

export interface ProofreadTelemetry {
  detected_script: string;
  detected_encoding: string;
  adaptive_tau_pct: number;
  raw_item_count: number;
  coalesced_span_count: number;
  viterbi_joins_applied: number;
  akshara_repairs_applied: number;
  glyph_repairs_applied?: number;
  unresolved_glyph_count?: number;
  watermarks_removed?: number;
  quality_score: number;
  elapsed_ms: number;
}

export interface ProofreadPageResult {
  layout_spans: ProofreadSpan[];
  flow_paragraphs: ProofreadParagraph[];
  telemetry: ProofreadTelemetry;
}

export interface ProofreadTextResult {
  text: string;
  detected_script: string;
  viterbi_joins_applied: number;
  akshara_repairs_applied: number;
}


// ============================================================================
// indic-dict Pure-Rust StarDict Engine & Pack Manager
// ============================================================================

export interface StarDictPackRecord {
  id: string;
  lang_code: string;
  target_lang_code: string;
  bookname: string;
  repo_source: string;
  license_label: string;
  word_count: number;
  disk_bytes: number;
  enabled: boolean;
  proofread_enabled: boolean;
  installed_at: string;
}

export interface StarDictCatalogItem {
  id: string;
  lang_code: string;
  target_lang_code: string;
  title: string;
  description: string;
  repo_source: string;
  download_url: string;
  approx_size_mb: number;
  license_label: string;
  installed: boolean;
}

export interface StarDictLookupEntry {
  pack_id: string;
  bookname: string;
  lang_code: string;
  target_lang_code: string;
  headword: string;
  matched_via: "exact" | "synonym" | "stem_fallback" | string;
  phonetic_guide?: string | null;
  plain_text: string;
  safe_html: string;
  synonyms: string[];
}

export interface StarDictSuggestion {
  headword: string;
  lang_code: string;
  pack_count: number;
}


// ============================================================================
// Pure-Rust PDF Watermark Removal Pre-Pipeline
// ============================================================================

export type WatermarkColorPreset =
  | "auto"
  | "light_gray"
  | "faint_colored"
  | "dark_clear"
  | "custom";

export type ColorCombineMode = "intersection" | "union" | "hsv_only" | "rgb_only";

export interface DeepWatermarkConfig {
  preset: WatermarkColorPreset;
  rgb_threshold: number;
  hsv_sat_max: number;
  hsv_val_max: number;
  combine_mode: ColorCombineMode;
  min_component_pixels: number;
  preserve_diagrams: boolean;
}

export interface WatermarkCleanReport {
  output_path: string;
  mode: string;
  pages_processed: number;
  ocg_layers_removed: number;
  annotations_removed: number;
  xobjects_removed: number;
  artifact_blocks_removed: number;
  elapsed_ms: number;
}

export interface BatchWatermarkProgressEvent {
  job_id: string;
  current_file_index: number;
  total_files: number;
  current_filename: string;
  percent: number;
  eta_seconds: number;
}

export interface BatchWatermarkReport {
  total_files: number;
  succeeded: number;
  failed: string[];
  output_dir: string;
  total_elapsed_ms: number;
}

// ─── Moodle Parity Milestone 1 ──────────────────────────────────────────

export type AggregationRule =
  | { kind: "weighted_mean" }
  | { kind: "simple_mean" }
  | { kind: "best_n_of_m"; keep_n: number }
  | { kind: "drop_lowest_n"; drop_n: number }
  | { kind: "sum" };

export interface GradebookCategoryPayload {
  class_id: string;
  subject_code: string;
  academic_year: string;
  category_code: string;
  name: string;
  weight_pct: number;
  aggregation: AggregationRule;
  require_separate_pass: boolean;
  pass_percentage: number;
  extra_credit: boolean;
  board_scheme: string;
  display_order: number;
}

export interface CategoryScoreDetail {
  category_code: string;
  category_name: string;
  weight_pct: number;
  raw_pct: number | null;
  weighted_score: number;
  passed: boolean;
  require_separate_pass: boolean;
  entries_used: number;
}

export interface StudentGradebookRow {
  student_id: string;
  roll_no: string;
  student_name: string;
  category_scores: CategoryScoreDetail[];
  total_weighted_pct: number;
  letter_grade: string;
  passed: boolean;
  failed_components: string[];
  rank: number;
}

export interface ClassGradebookMatrix {
  class_id: string;
  subject_code: string;
  academic_year: string;
  total_weight_pct: number;
  categories: GradebookCategoryPayload[];
  rows: StudentGradebookRow[];
  class_average_pct: number;
  pass_count: number;
}

export interface RubricLevelItem {
  label: string;
  points: number;
  description: string;
}

export interface RubricCriterionItem {
  name: string;
  max_marks: number;
  levels: RubricLevelItem[];
}

export interface RubricPayload {
  title: string;
  subject_code: string;
  nep_stage: string;
  ncert_lo_codes: string[];
  domain: "cognitive" | "socio_emotional" | "psychomotor";
  criteria: RubricCriterionItem[];
}

export interface RubricScoreResult {
  earned_marks: number;
  max_marks: number;
  percentage: number;
  nep_proficiency_band: string;
  criterion_results: {
    criterion_name: string;
    selected_label: string;
    points: number;
    max_marks: number;
    description: string;
  }[];
  feedback_summary: string;
}

export interface ActivityCompletionPayload {
  class_id: string;
  module_id: string;
  student_id: string;
  status: "not_started" | "in_progress" | "completed" | "passed";
  score_pct?: number | null;
  completed_at?: string | null;
}

export interface ClassCompletionMatrix {
  class_id: string;
  total_modules: number;
  total_students: number;
  overall_completion_pct: number;
  records: ActivityCompletionPayload[];
}

export interface AcademicCalendarEvent {
  id: string;
  event_type: "exam" | "assignment" | "holiday";
  title: string;
  date: string;
  class_id?: string | null;
  subject_code?: string | null;
  meta: string;
  holiday_kind?: string | null;
  region_code?: string | null;
  is_optional?: boolean | null;
  end_date?: string | null;
}

export interface AcademicCalendarConfig {
  academic_year: string;
  term_start_date: string;
  term_end_date: string;
  region_code: string;
  include_central: boolean;
  include_restricted: boolean;
  saturday_policy: "working" | "second_fourth_off" | "all_off" | string;
  target_instructional_days: number;
  api_base_url?: string | null;
  last_synced_at?: string | null;
}

export interface WorkingDaysSummary {
  from_date: string;
  to_date: string;
  total_calendar_days: number;
  sundays: number;
  off_saturdays: number;
  gazetted_holidays_on_workdays: number;
  restricted_holidays_count: number;
  vacation_days: number;
  exam_days: number;
  net_instructional_days: number;
  target_instructional_days: number;
  compliance_status: "on_track" | "shortfall_warning" | string;
}

export interface DateConflictCheck {
  date: string;
  is_working_day: boolean;
  is_weekend: boolean;
  is_holiday: boolean;
  holidays: Array<{
    date: string;
    name: string;
    kind: string;
    region_code?: string | null;
    is_optional?: boolean;
  }>;
  scheduled_exams_count: number;
  scheduled_assignments_count: number;
  warning_message?: string | null;
}

export interface NextHolidayInfo {
  holiday: {
    date: string;
    name: string;
    kind: string;
    region_code?: string | null;
  };
  days_until: number;
}

export interface HolidaySyncResult {
  synced_count: number;
  gazetted_count: number;
  restricted_count: number;
  source: string;
  last_synced_at: string;
  warning?: string | null;
}

// ─── Moodle Parity Milestone 2 ──────────────────────────────────────────

export interface QuestionBankPayload {
  name: string;
  subject_code: string;
  grade_level: number;
  description: string;
  is_shared: boolean;
}

export interface QuestionCategoryPayload {
  bank_id: string;
  name: string;
  parent_id?: string | null;
  description: string;
}

export interface PeerReviewPayload {
  assignment_id: string;
  author_id: string;
  reviewer_id: string;
  status: "assigned" | "submitted" | "moderated";
  score?: number | null;
  max_score?: number | null;
  feedback: string;
  submitted_at?: string | null;
}

// ─── Moodle Parity Milestone 3 ──────────────────────────────────────────

export interface ClassroomLanSessionStatus {
  running: boolean;
  bind_addr?: string | null;
  join_url?: string | null;
  class_id?: string | null;
  active_test_id?: string | null;
  session_pin?: string | null;
  allow_forum: boolean;
  connected_students: number;
}

export interface ForumPostPayload {
  forum_id: string;
  author_id: string;
  author_name: string;
  title: string;
  body: string;
  moderation_status: "pending" | "approved" | "hidden";
  posted_at: string;
}

export interface CohortPayload {
  name: string;
  cohort_type: "stream" | "house" | "remedial" | "club";
  description: string;
  student_ids: string[];
}

export type RoleKey =
  | "principal"
  | "hod"
  | "class_teacher"
  | "subject_teacher"
  | "lab_assistant";

export type PermissionKey =
  | "manage_organization"
  | "manage_users"
  | "manage_vault"
  | "dpdp_manage"
  | "year_rollover"
  | "manage_classes"
  | "manage_teachers"
  | "purge_student"
  | "manage_timetable"
  | "manage_rooms"
  | "manage_attendance_policy"
  | "manage_faculty_attendance"
  | "delete_attendance_record"
  | "manage_calendar_config"
  | "manage_calendar_events"
  | "view_eoms"
  | "manage_eoms"
  | "manage_ai_and_ocr_runtime"
  | "manage_demo_data"
  | "view_audit_logs"
  | "bulk_release_grades"
  | "classroom_teach";

export interface UserProfilePayload {
  display_name: string;
  role: RoleKey;
  pin_hash?: string;
  is_active: number;
  is_primary_admin?: boolean;
  designation?: string | null;
  email?: string | null;
  employee_code?: string | null;
  linked_teacher_id?: string | null;
  assigned_class_ids?: string[];
  assigned_subjects?: string[];
  must_change_pin?: boolean;
  last_login_at?: string | null;
}

export interface UserProfilePublic {
  id: string;
  display_name: string;
  role: RoleKey;
  has_pin: boolean;
  is_active: number;
  is_primary_admin: boolean;
  designation?: string | null;
  email?: string | null;
  employee_code?: string | null;
  linked_teacher_id?: string | null;
  assigned_class_ids: string[];
  assigned_subjects: string[];
  must_change_pin: boolean;
  last_login_at?: string | null;
  created_at: string;
  updated_at: string;
}

export interface ActiveUserSession {
  profile_id: string;
  display_name: string;
  role: RoleKey;
  is_primary_admin: boolean;
  designation?: string | null;
  linked_teacher_id?: string | null;
  assigned_class_ids: string[];
  assigned_subjects: string[];
  must_change_pin: boolean;
  permissions: PermissionKey[];
}

export interface SetupState {
  completed: boolean;
  schema_version: number;
  completed_at?: string | null;
  primary_admin_profile_id?: string | null;
  require_profile_login_on_launch: boolean;
}

export interface OrganizationProfile {
  school_name: string;
  institution_type:
    | "school_k12"
    | "pu_junior_college"
    | "coaching_institute"
    | "college_dept"
    | string;
  board_code: string;
  region_code: string;
  academic_calendar: "april_march" | "june_april" | string;
  academic_year: string;
  attendance_threshold: number;
  udise_code?: string | null;
  affiliation_no?: string | null;
  city?: string | null;
  address?: string | null;
  contact_email?: string | null;
  contact_phone?: string | null;
}

export interface BootstrapAuthState {
  vault_initialized: boolean;
  vault_unlocked: boolean;
  setup_completed: boolean;
  needs_legacy_migration: boolean;
  organization_profile: OrganizationProfile | null;
  active_session: ActiveUserSession | null;
  available_profiles: UserProfilePublic[];
  require_profile_login_on_launch: boolean;
}

export interface InitialTeacherInput {
  display_name: string;
  role: RoleKey;
  raw_pin: string;
  designation?: string | null;
  email?: string | null;
  subjects: string[];
}

export interface CompleteInitialSetupInput {
  organization: OrganizationProfile;
  admin_name: string;
  admin_designation?: string | null;
  admin_email?: string | null;
  admin_pin: string;
  initial_teachers: InitialTeacherInput[];
  load_demo_dataset: boolean;
  require_profile_login_on_launch: boolean;
}

export interface AdminUpsertStaffInput {
  id?: string | null;
  display_name: string;
  role: RoleKey;
  designation?: string | null;
  email?: string | null;
  employee_code?: string | null;
  linked_teacher_id?: string | null;
  assigned_class_ids: string[];
  assigned_subjects: string[];
  is_active: number;
  raw_pin?: string | null;
  create_linked_teacher: boolean;
}

export interface YearRolloverPlan {
  source_class_id: string;
  target_class_name: string;
  target_grade_level: number;
  target_section: string;
  new_academic_year: string;
  exclude_student_ids?: string[];
}

export interface YearRolloverResult {
  archived_class_id: string;
  new_class_id: string;
  promoted_count: number;
  excluded_count: number;
}

// ─── Moodle Parity Milestone 4 ──────────────────────────────────────────

export interface ScormPackagePayload {
  class_id: string;
  title: string;
  package_kind: "scorm_1_2" | "h5p";
  entry_relpath: string;
  max_score: number;
}

export interface InterventionLogPayload {
  student_id: string;
  class_id: string;
  note: string;
  action_type: "parent_call" | "remedial_plan" | "counseling";
  follow_up_date?: string | null;
  logged_at: string;
}

// ─── All-India Exam Prep & One-Click Paper Engine ────────────────────────

export interface IndianExamBoardSpec {
  code: string;
  state_code?: string | null;
  name: string;
  category: "national" | "competitive" | "state" | "ut";
  board_code_10: string;
  board_code_12: string;
  grades_supported: string[];
  syllabus_base: string;
  ncert_alignment_pct: number;
  primary_languages: string[];
  official_pyq_portal: string;
  answer_key_portal?: string | null;
  adapter_mode: "direct_html_pdf" | "portal_assist";
  paper_blueprint_id: string;
  blueprint_summary: string;
}

export interface SyllabusChapterPayload {
  board_code: string;
  grade: string;
  subject_code: string;
  unit_number: number;
  chapter_number: number;
  title: string;
  ncert_canonical_id?: string | null;
  syllabus_status: "ncert_core" | "state_addition" | "rationalized_deleted";
  weightage_marks: number;
  pyq_frequency_count: number;
  topics: string[];
}

export interface PyqPaperPayload {
  board_code: string;
  state_code?: string | null;
  grade_or_exam: string;
  subject_code: string;
  year: number;
  session_or_set: string;
  language_code: string;
  question_paper_pdf_relpath?: string | null;
  answer_key_pdf_relpath?: string | null;
  source_url?: string | null;
  answer_key_url?: string | null;
  parsed_question_ids: string[];
  total_marks: number;
  duration_minutes: number;
  verified_official: boolean;
  ingested_at: string;
}

export interface NegativeMarkingRule {
  correct_marks: number;
  wrong_penalty: number;
  unattempted_penalty: number;
}

export interface GeneratedPaperQuestion {
  question_number: number;
  question_id: string;
  subject_code: string;
  chapter_title: string;
  question_type: string;
  marks: number;
  difficulty: string;
  blooms_level: string;
  stem: string;
  options: string[];
  has_or_choice: boolean;
  or_stem?: string | null;
  source_tag: string;
  is_variant: boolean;
}

export interface GeneratedPaperSection {
  label: string;
  title: string;
  instruction: string;
  marks_per_question: number;
  question_count: number;
  questions: GeneratedPaperQuestion[];
}

export interface AnswerKeyItem {
  question_number: number;
  section_label: string;
  question_id: string;
  correct_answer: string;
  marking_steps: string[];
  explanation: string;
  marks: number;
  source_tag: string;
}

export interface GeneratedPaperRecord {
  paper_code: string;
  title: string;
  board_code: string;
  grade_or_exam: string;
  subject_codes: string[];
  language_code: string;
  blueprint_id: string;
  sections: GeneratedPaperSection[];
  total_marks: number;
  duration_minutes: number;
  negative_marking?: NegativeMarkingRule | null;
  question_ids: string[];
  answer_key_entries: AnswerKeyItem[];
  linked_test_exam_id?: string | null;
  syllabus_coverage_pct: number;
  pyq_share_pct: number;
  created_at: string;
}

export interface GenerateExamPaperRequest {
  board_code: string;
  grade_or_exam: string;
  subject_codes?: string[];
  language_code?: string;
  selected_chapter_ids?: string[];
  source_mode?: "mixed" | "pyq_only" | "template_only";
  pattern_mode?: "full" | "rapid_30min";
  strict_rationalized_syllabus?: boolean;
  use_local_ai?: boolean;
  seed?: number;
  focus_weak_chapters?: string[];
}

export interface ExportedPaperPdfs {
  paper_code: string;
  question_paper_pdf: string;
  answer_key_pdf?: string | null;
  omr_sheet_pdf?: string | null;
}

export interface PyqSyncResult {
  board_code: string;
  grade_or_exam: string;
  discovered_count: number;
  saved_count: number;
  adapter_mode: string;
  portal_url: string;
  warning?: string | null;
}

// ── School LAN Wi-Fi Multi-Teacher Access Types ───────────────────────────────

export type AppTransportMode = "local_tauri" | "lan_desktop_client" | "lan_browser_client";

export interface LanConnectedDeviceView {
  session_id: string;
  profile_id: string;
  display_name: string;
  role: string;
  peer_ip: string;
  device_label: string;
  client_kind: "desktop_app" | "web_browser" | string;
  connected_at: string;
  last_seen_at: string;
}

export interface SchoolLanHostStatus {
  running: boolean;
  host_ip: string;
  port: number;
  join_code: string;
  school_name: string;
  url: string;
  idle_timeout_mins: number;
  allow_teachers_start_student_lan: boolean;
  active_sessions: LanConnectedDeviceView[];
}

export interface CloudflareTunnelStatus {
  running: boolean;
  starting: boolean;
  public_url: string | null;
  target_port: number;
  started_at: string | null;
  cloudflared_available: boolean;
  cloudflared_path: string | null;
  install_hint: string;
  last_error: string | null;
}

export interface CompanionEngineStatus {
  id: "deckcraft" | "wordcraft";
  name: string;
  repo: string;
  installed: boolean;
  path: string | null;
  install_dir: string;
}

export interface CompanionEnginesStatus {
  deckcraft: CompanionEngineStatus;
  wordcraft: CompanionEngineStatus;
}

export interface LanClientStatus {
  connected: boolean;
  host_url: string;
  school_name: string;
  host_ip: string;
  port: number;
  signed_in_user: ActiveUserSession | null;
}

export interface DiscoveredLanHost {
  protocol: string;
  school_name: string;
  host_ip: string;
  port: number;
  app_version: string;
  requires_join_code: boolean;
}

export interface LanHostHealth {
  status: string;
  school_name: string;
  port: number;
  version: string;
  requires_join_code: boolean;
  server_time: string;
}

export interface LanStaffProfilePublic {
  id: string;
  display_name: string;
  role: RoleKey;
  designation?: string | null;
  assigned_subjects: string[];
  has_pin: boolean;
}

export interface LanUploadResult {
  file_ref: string;
  filename: string;
  size_bytes: number;
}

export interface LanDownloadTicket {
  download_ticket: string;
  filename: string;
  size_bytes: number;
  expires_at: string;
}

export type LanSyncEvent =
  | { type: "invalidate"; scope: string; actor_id: string }
  | { type: "session_revoked"; session_id: string };

// ─── Hybrid Cloudflare Edge, Staff Collab & Cloud-Folder Bridge ─────────

export interface CloudflareEdgeConfig {
  account_id: string;
  worker_name: string;
  worker_url: string;
  d1_database_id: string;
  d1_database_name: string;
  region_hint: string;
  deployed_at: string;
  ics_feed_token: string;
  last_calendar_published_at?: string | null;
}

export interface CloudflareEdgeStatus {
  configured: boolean;
  has_api_token: boolean;
  has_sync_secret: boolean;
  config: CloudflareEdgeConfig | null;
  ics_feed_url: string | null;
}

export interface CfDeployRequest {
  account_id: string;
  api_token: string;
  worker_prefix: string;
  region_hint: string;
}

export interface CfDeployProgress {
  step: number;
  total_steps: number;
  percent: number;
  stage: string;
  message: string;
}

export interface CfHealthReport {
  ok: boolean;
  d1_ok: boolean;
  latency_ms: number;
  version?: string | null;
  region?: string | null;
  worker_url: string;
  error?: string | null;
}

export interface EdgeWsConnectInfo {
  worker_url: string;
  ws_base_url: string;
  sync_secret: string;
  configured: boolean;
}

export interface EdgeChannel {
  id: string;
  name: string;
  kind: string;
  created_by: string;
  created_at: string;
}

export interface EdgeMessage {
  id: string;
  channel_id: string;
  sender_id: string;
  sender_name: string;
  sender_role: string;
  body: string;
  attachment_ref?: string | null;
  created_at: string;
}

export interface EdgeSticky {
  id: string;
  column_id: "todo" | "doing" | "done" | string;
  title: string;
  notes: string;
  assignee_name?: string | null;
  color: string;
  updated_by: string;
  updated_at: string;
  deleted: number;
}

export interface DetectedCloudFolder {
  provider: string;
  label: string;
  path: string;
  exists: boolean;
}

export interface CloudBridgeConfig {
  folder_path: string;
  provider: string;
  auto_backup: boolean;
  enabled: boolean;
  updated_at: string;
  last_synced_at?: string | null;
}

export interface CloudBridgeStatus {
  configured: boolean;
  config: CloudBridgeConfig | null;
  file_count: number;
  subfolders_ready: boolean;
  last_change_at?: string | null;
}

// ─── Sunbird ED Indian Education Standards (Schema V21, Phases 1–10) ────────

export interface FrameworkRef {
  board: string;
  medium: string;
  grade: string;
  subject: string;
}

export interface TaxonomyMappingPayload {
  entity_type: string;
  entity_id: string;
  primary_category: string;
  additional_categories: string[];
  audience_type: "student" | "teacher" | "parent" | "administrator" | string;
  program_tags: string[];
  learning_outcomes: string[];
  organisational_framework: FrameworkRef;
  target_frameworks: FrameworkRef[];
}

export interface TaxonomySearchFilter {
  entity_type?: string | null;
  board?: string | null;
  medium?: string | null;
  grade?: string | null;
  subject?: string | null;
  primary_category?: string | null;
  program_tag?: string | null;
  audience_type?: string | null;
}

export interface DialCodePayload {
  code: string;
  target_entity_type: string;
  target_entity_id: string;
  label: string;
  board_code?: string | null;
  grade?: string | null;
  subject_code?: string | null;
  status: "active" | "revoked" | string;
  scan_count: number;
  last_scanned_at?: string | null;
}

export interface CollectionNode {
  id: string;
  title: string;
  node_kind: "unit" | "chapter" | "topic" | "asset" | string;
  asset_type?: string | null;
  asset_id?: string | null;
  description?: string | null;
  dial_code?: string | null;
  sort_order: number;
  children: CollectionNode[];
}

export interface ContentCollectionPayload {
  title: string;
  description: string;
  collection_kind: "textbook" | "playlist" | "course" | "cpd_training" | "bridge_course" | string;
  is_trackable: boolean;
  review_status: string;
  owner_id: string;
  board_code?: string | null;
  grade_level?: string | null;
  subject_code?: string | null;
  estimated_hours: number;
  nodes: CollectionNode[];
}

export interface BatchRule {
  min_progress_percent: number;
  min_score_percent?: number | null;
  auto_issue_credential: boolean;
}

export interface BatchLearnerProgress {
  learner_id: string;
  learner_type: "student" | "teacher" | string;
  learner_name: string;
  progress_percent: number;
  best_score_percent?: number | null;
  completed: boolean;
  merit_qualified: boolean;
  cpd_hours_logged: boolean;
  updated_at?: string | null;
}

export interface CourseBatchPayload {
  collection_id: string;
  name: string;
  enrollment_type: "open" | "invite_only" | string;
  status: "upcoming" | "open" | "closed" | string;
  start_date: string;
  end_date: string;
  mentor_ids: string[];
  academic_year: string;
  completion_rule: BatchRule;
  merit_rule?: BatchRule | null;
  learners: BatchLearnerProgress[];
}

export interface IssuedCredentialPayload {
  cert_code: string;
  credential_type: "completion" | "merit" | "cpd" | "participation" | string;
  recipient_type: "student" | "teacher" | string;
  recipient_id: string;
  recipient_name: string;
  issuer_name: string;
  title: string;
  description: string;
  source_batch_id?: string | null;
  source_collection_id?: string | null;
  score_percent?: number | null;
  cpd_hours?: number | null;
  issued_at: string;
  public_key_b64: string;
  canonical_json: string;
  signature_b64: string;
  revoked: boolean;
  revoked_reason?: string | null;
  revoked_at?: string | null;
}

export interface CredentialVerificationResult {
  valid: boolean;
  status: "valid" | "revoked" | "invalid_signature" | "not_found" | string;
  reason: string;
  cert_code: string;
  recipient_name?: string | null;
  title?: string | null;
  issuer_name?: string | null;
  issued_at?: string | null;
  credential_type?: string | null;
}

export interface IssuerKeySummary {
  algorithm: string;
  public_key_b64: string;
  created_at: string;
  fingerprint: string;
}

export interface LearnerPassbookData {
  recipient_type: string;
  recipient_id: string;
  credentials: JsonDocument<IssuedCredentialPayload>[];
  badges: Array<{ id: string; payload: Record<string, unknown> }>;
  competencies: Array<{ id: string; payload: Record<string, unknown> }>;
}

export interface MlProgramPayload {
  program_code: string;
  title: string;
  description: string;
  category: string;
  status: string;
  start_date: string;
  end_date: string;
  coordinator_id?: string | null;
  target_roles: string[];
  tags: string[];
}

export interface MlProjectTask {
  id: string;
  title: string;
  status: "todo" | "in_progress" | "done" | string;
  due_date?: string | null;
  evidence_note?: string | null;
  evidence_ref?: string | null;
}

export interface MlProjectPayload {
  program_id?: string | null;
  linked_observation_id?: string | null;
  linked_capa_id?: string | null;
  title: string;
  objective: string;
  owner_id: string;
  owner_name?: string | null;
  status: string;
  due_date?: string | null;
  tasks: MlProjectTask[];
}

export interface MlObservationSurveyPayload {
  entry_kind: "observation" | "survey" | string;
  program_id?: string | null;
  title: string;
  form_key?: string | null;
  observer_id?: string | null;
  subject_teacher_id?: string | null;
  subject_teacher_name?: string | null;
  class_id?: string | null;
  has_rubric: boolean;
  rubric_id?: string | null;
  rubric_score_pct?: number | null;
  rubric_band?: string | null;
  responses: Record<string, unknown>;
  flagged_items: string[];
  escalated_capa_id?: string | null;
  linked_project_id?: string | null;
  status: string;
}

export interface SourcingReviewNote {
  actor_id: string;
  actor_name: string;
  actor_role: string;
  from_stage: string;
  to_stage: string;
  comment: string;
  at: string;
}

export interface SourcingReviewPayload {
  entity_type: string;
  entity_id: string;
  title: string;
  stage: string;
  contributor_id: string;
  contributor_name: string;
  reviewer_id?: string | null;
  department?: string | null;
  history: SourcingReviewNote[];
}

export interface FormFieldOption {
  value: string;
  label: string;
}

export interface FormFieldConfig {
  key: string;
  label: string;
  field_type:
    | "text"
    | "textarea"
    | "number"
    | "select"
    | "multiselect"
    | "radio"
    | "checkbox"
    | "date"
    | "rating"
    | "rubric_scale";
  required: boolean;
  placeholder?: string | null;
  help_text?: string | null;
  options: FormFieldOption[];
  min?: number | null;
  max?: number | null;
  pattern?: string | null;
  visible_when?: { field: string; equals: unknown } | null;
}

export interface FormConfigPayload {
  form_key: string;
  title: string;
  description: string;
  module_scope: string;
  is_active: boolean;
  fields: FormFieldConfig[];
}

export interface TelemetrySettings {
  enabled: boolean;
  retention_days: number;
}

export interface TelemetryEventInput {
  eid: "START" | "INTERACT" | "IMPRESSION" | "ASSESS" | "END" | "SHARE" | "ERROR";
  module_id: string;
  object_type?: string | null;
  object_id?: string | null;
  duration_ms?: number;
  edata?: Record<string, unknown>;
}

export interface TelemetrySummary {
  days: number;
  total_events: number;
  assess_count: number;
  dial_scans: number;
  cpd_hours_total: number;
  by_module: Array<{ module_id: string; event_count: number; duration_ms: number }>;
  by_event: Array<{ eid: string; count: number }>;
}

export interface ChatbotChoice {
  label: string;
  next_node_id: string;
  value?: string | null;
}

export interface ChatbotStepResult {
  flow_key: string;
  node_id: string;
  kind: string;
  text: string;
  choices: ChatbotChoice[];
  feedback?: string | null;
  dial_code_lookup?: string | null;
  done: boolean;
  needs_ai_fallback: boolean;
}

export interface ChatbotFlowPayload {
  flow_key: string;
  title: string;
  description: string;
  audience_type: string;
  is_active: boolean;
  start_node_id: string;
  nodes: unknown[];
}

export interface QumlImportResult {
  valid_questions: QuestionPayload[];
  errors: Array<{ row_index: number; identifier: string; message: string }>;
}
