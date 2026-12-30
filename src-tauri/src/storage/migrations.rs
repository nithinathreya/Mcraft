use crate::error::AppError;
use crate::storage::db::DbPool;
use chrono::Utc;
use rusqlite::params;

const V001_INIT_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS courses_classes (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    section TEXT GENERATED ALWAYS AS (json_extract(payload, '$.section')) STORED,
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    is_archived INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_archived') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_classes_lookup
    ON courses_classes(academic_year, board_code, grade_level, section)
    WHERE is_archived = 0;

CREATE TABLE IF NOT EXISTS teachers (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    employee_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.employee_code')) STORED,
    full_name TEXT GENERATED ALWAYS AS (json_extract(payload, '$.full_name')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_teachers_emp_code
    ON teachers(employee_code) WHERE employee_code IS NOT NULL;

CREATE TABLE IF NOT EXISTS rooms (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    room_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.room_code')) STORED,
    room_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.room_type')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_rooms_code ON rooms(room_code);

CREATE TABLE IF NOT EXISTS students (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    roll_no TEXT GENERATED ALWAYS AS (json_extract(payload, '$.roll_no')) STORED,
    full_name TEXT GENERATED ALWAYS AS (json_extract(payload, '$.full_name')) STORED,
    admission_no TEXT GENERATED ALWAYS AS (json_extract(payload, '$.admission_no')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_students_class_roll ON students(class_id, roll_no);
CREATE INDEX IF NOT EXISTS idx_students_name ON students(full_name);

CREATE TABLE IF NOT EXISTS timetables (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    name TEXT GENERATED ALWAYS AS (json_extract(payload, '$.name')) STORED,
    scope_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.scope_type')) STORED,
    academic_term TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_term')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_timetables_scope ON timetables(academic_term, scope_type, is_active);

CREATE TABLE IF NOT EXISTS study_plans (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    teacher_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.teacher_id')) STORED,
    language_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.language_code')) STORED,
    status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_study_plans_filter ON study_plans(class_id, subject_code, teacher_id);

CREATE TABLE IF NOT EXISTS questions (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    question_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.question_type')) STORED,
    difficulty TEXT GENERATED ALWAYS AS (json_extract(payload, '$.difficulty')) STORED,
    language_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.language_code')) STORED,
    ncert_chapter_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.ncert_chapter_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_questions_bank ON questions(grade_level, subject_code, question_type, difficulty);

CREATE TABLE IF NOT EXISTS tests_exams (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    exam_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.exam_date')) STORED,
    status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tests_class_date ON tests_exams(class_id, subject_code, exam_date DESC);

CREATE TABLE IF NOT EXISTS test_submissions (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    test_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.test_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    review_status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.review_status')) STORED,
    total_score REAL GENERATED ALWAYS AS (CAST(json_extract(payload, '$.total_score') AS REAL)) STORED,
    max_score REAL GENERATED ALWAYS AS (CAST(json_extract(payload, '$.max_score') AS REAL)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_submissions_test_student ON test_submissions(test_id, student_id);
CREATE INDEX IF NOT EXISTS idx_submissions_review_queue ON test_submissions(review_status, updated_at DESC);

CREATE TABLE IF NOT EXISTS assignments (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    due_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.due_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS gradebook_entries (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    term_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.term_code')) STORED,
    source_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.source_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_gradebook_student ON gradebook_entries(class_id, student_id, term_code);

CREATE TABLE IF NOT EXISTS attendance_records (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    attendance_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.date')) STORED,
    session_slot TEXT GENERATED ALWAYS AS (json_extract(payload, '$.session_slot')) STORED,
    source_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.source_type')) STORED,
    taken_by_teacher_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.taken_by_teacher_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(class_id, attendance_date, session_slot)
);
CREATE INDEX IF NOT EXISTS idx_attendance_class_date ON attendance_records(class_id, attendance_date DESC);

CREATE TABLE IF NOT EXISTS mind_maps (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    linked_study_plan_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.linked_study_plan_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_mindmaps_class_subj ON mind_maps(class_id, subject_code);

CREATE TABLE IF NOT EXISTS ncert_books (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    subject_category TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_category')) STORED,
    language_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.language_code')) STORED,
    has_local_pdf INTEGER GENERATED ALWAYS AS (CASE WHEN json_extract(payload, '$.local_pdf_relpath') IS NOT NULL THEN 1 ELSE 0 END) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ncert_catalog ON ncert_books(grade_level, subject_category, language_code);

CREATE TABLE IF NOT EXISTS board_news (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    board_tier TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_tier')) STORED,
    state_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.state_code')) STORED,
    content_hash TEXT GENERATED ALWAYS AS (json_extract(payload, '$.content_hash')) STORED,
    published_at TEXT GENERATED ALWAYS AS (json_extract(payload, '$.published_at')) STORED,
    is_bookmarked INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_bookmarked') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_news_hash ON board_news(content_hash);
CREATE INDEX IF NOT EXISTS idx_news_feed ON board_news(board_tier, board_code, published_at DESC);

CREATE TABLE IF NOT EXISTS audit_logs (
    id TEXT PRIMARY KEY,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    event_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.event_type')) STORED,
    actor_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.actor_id')) STORED,
    target_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_id')) STORED,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_audit_time ON audit_logs(created_at DESC, event_type);

CREATE VIRTUAL TABLE IF NOT EXISTS global_search_fts USING fts5(
    entity_type,
    entity_id UNINDEXED,
    title,
    body_text,
    tags,
    tokenize = 'unicode61 remove_diacritics 0'
);
"#;

const V002_UPGRADE_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS course_modules (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    nep_stage TEXT GENERATED ALWAYS AS (json_extract(payload, '$.nep_stage')) STORED,
    parent_section_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.parent_section_id')) STORED,
    module_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.module_kind')) STORED,
    purpose_category TEXT GENERATED ALWAYS AS (json_extract(payload, '$.purpose_category')) STORED,
    sort_order INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.sort_order') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_course_modules_tree ON course_modules(class_id, subject_code, parent_section_id, sort_order);

CREATE TABLE IF NOT EXISTS holistic_progress_cards (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    term_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.term_code')) STORED,
    grading_scale TEXT GENERATED ALWAYS AS (json_extract(payload, '$.grading_scale')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(student_id, academic_year, term_code)
);
CREATE INDEX IF NOT EXISTS idx_hpc_class_term ON holistic_progress_cards(class_id, academic_year, term_code);

CREATE TABLE IF NOT EXISTS student_groups (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    group_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.group_kind')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_groups_class ON student_groups(class_id, group_kind);

CREATE TABLE IF NOT EXISTS competency_frameworks (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    nep_stage TEXT GENERATED ALWAYS AS (json_extract(payload, '$.nep_stage')) STORED,
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS student_competencies (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    competency_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.competency_code')) STORED,
    mastery_level TEXT GENERATED ALWAYS AS (json_extract(payload, '$.mastery_level')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(student_id, competency_code)
);

CREATE TABLE IF NOT EXISTS attendance_condonations (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    approval_status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.approval_status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_condonation_student ON attendance_condonations(class_id, student_id, academic_year);

CREATE TABLE IF NOT EXISTS badges (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    badge_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.badge_type')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_badges_lookup ON badges(class_id, badge_type, student_id);

CREATE TABLE IF NOT EXISTS glossaries (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    term TEXT GENERATED ALWAYS AS (json_extract(payload, '$.term')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_glossary_subj_term ON glossaries(grade_level, subject_code, term);

CREATE TABLE IF NOT EXISTS classroom_activities (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    activity_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.activity_kind')) STORED,
    status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS report_templates (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    data_source TEXT GENERATED ALWAYS AS (json_extract(payload, '$.data_source')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

const V003_PERF_INDEXES_SQL: &str = r#"
CREATE INDEX IF NOT EXISTS idx_classes_updated ON courses_classes(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_teachers_updated ON teachers(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_students_updated ON students(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_timetables_updated ON timetables(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_study_plans_updated ON study_plans(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_questions_updated ON questions(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_tests_updated ON tests_exams(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_submissions_updated ON test_submissions(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_mindmaps_updated ON mind_maps(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_ncert_updated ON ncert_books(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_news_updated ON board_news(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_modules_updated ON course_modules(updated_at DESC);
"#;

const V004_SLIDESHOW_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS presentations (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    class_id TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.class_id'), '')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.subject_code'), '')) STORED,
    title TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.title'), '')) STORED,
    deck_rel_path TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.deck_rel_path'), '')) STORED,
    slide_count INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.slide_count') AS INTEGER), 1)) STORED,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_presentations_class_subject
    ON presentations(class_id, subject_code, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_presentations_updated
    ON presentations(updated_at DESC);
"#;

const V005_PREPARE_NOTES_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS prepared_notes (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    class_id TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.class_id'), '')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.subject_code'), '')) STORED,
    title TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.title'), '')) STORED,
    language_code TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.language_code'), 'en')) STORED,
    doc_rel_path TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.doc_rel_path'), '')) STORED,
    word_count INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.word_count') AS INTEGER), 0)) STORED,
    page_count INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.page_count') AS INTEGER), 1)) STORED,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_prepared_notes_class_subject
    ON prepared_notes(class_id, subject_code, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_prepared_notes_updated
    ON prepared_notes(updated_at DESC);
"#;

const V006_INDIC_LEXICON_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS indic_lexicon (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    lang_code TEXT NOT NULL,
    roman_key TEXT NOT NULL,
    indic_word TEXT NOT NULL,
    weight INTEGER NOT NULL DEFAULT 1,
    source TEXT NOT NULL DEFAULT 'user',
    updated_at TEXT NOT NULL,
    UNIQUE(lang_code, roman_key, indic_word)
);

CREATE INDEX IF NOT EXISTS idx_indic_lexicon_lookup
    ON indic_lexicon(lang_code, roman_key, weight DESC);

CREATE INDEX IF NOT EXISTS idx_indic_lexicon_recent
    ON indic_lexicon(lang_code, updated_at DESC);
"#;

const V007_NOTES_STUDIO_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS note_workspaces (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS note_folders (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS note_filters (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS note_planners (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS note_writing_history (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

const V008_INDIC_PROOFREAD_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS indic_proofread_overrides (
    id TEXT PRIMARY KEY,
    lang_code TEXT NOT NULL,
    surface_form TEXT NOT NULL,
    resolved_form TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('join', 'split')),
    updated_at TEXT NOT NULL,
    UNIQUE(lang_code, surface_form)
);
"#;

const V009_STARDICT_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS stardict_packs (
    id TEXT PRIMARY KEY,
    lang_code TEXT NOT NULL,
    target_lang_code TEXT NOT NULL,
    bookname TEXT NOT NULL,
    repo_source TEXT NOT NULL,
    source_url TEXT NOT NULL DEFAULT '',
    license_label TEXT NOT NULL DEFAULT 'Open / Community (see pack .ifo)',
    local_dir TEXT NOT NULL,
    ifo_filename TEXT NOT NULL,
    word_count INTEGER NOT NULL DEFAULT 0,
    disk_bytes INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    proofread_enabled INTEGER NOT NULL DEFAULT 1,
    installed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS stardict_headwords (
    pack_id TEXT NOT NULL,
    lang_code TEXT NOT NULL,
    headword TEXT NOT NULL,
    headword_folded TEXT NOT NULL,
    dict_offset INTEGER NOT NULL,
    dict_size INTEGER NOT NULL,
    is_synonym INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (pack_id, headword, dict_offset),
    FOREIGN KEY (pack_id) REFERENCES stardict_packs(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_stardict_hw_lang_word
    ON stardict_headwords (lang_code, headword);

CREATE INDEX IF NOT EXISTS idx_stardict_hw_folded
    ON stardict_headwords (lang_code, headword_folded);
"#;

const V010_ATTENDANCE_STUDIO_SQL: &str = r#"
-- Faculty / Teacher Daily Attendance Register
CREATE TABLE IF NOT EXISTS faculty_attendance (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    attendance_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.date')) STORED,
    recorded_by TEXT GENERATED ALWAYS AS (json_extract(payload, '$.recorded_by')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(attendance_date)
);
CREATE INDEX IF NOT EXISTS idx_faculty_attendance_date
    ON faculty_attendance(attendance_date DESC);

-- Academic Holiday & Non-Working Day Calendar (excluded from attendance denominator)
CREATE TABLE IF NOT EXISTS attendance_holidays (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    holiday_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.date')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(holiday_date)
);
CREATE INDEX IF NOT EXISTS idx_attendance_holidays_year
    ON attendance_holidays(academic_year, holiday_date);
"#;

const V011_MOODLE_PARITY_M1_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS gradebook_categories (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_gb_cat_class_subj
    ON gradebook_categories(class_id, subject_code, academic_year);

CREATE TABLE IF NOT EXISTS rubrics (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    nep_stage TEXT GENERATED ALWAYS AS (json_extract(payload, '$.nep_stage')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS activity_completions (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    module_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.module_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(class_id, module_id, student_id)
);
CREATE INDEX IF NOT EXISTS idx_completion_class_student
    ON activity_completions(class_id, student_id);
"#;

const V012_MOODLE_PARITY_M2_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS question_banks (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    grade_level INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.grade_level') AS INTEGER)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS question_categories (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    bank_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.bank_id')) STORED,
    parent_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.parent_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_qcat_bank ON question_categories(bank_id);

CREATE TABLE IF NOT EXISTS peer_reviews (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    assignment_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.assignment_id')) STORED,
    author_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.author_id')) STORED,
    reviewer_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.reviewer_id')) STORED,
    status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_peer_reviews_assignment ON peer_reviews(assignment_id, reviewer_id);
"#;

const V013_MOODLE_PARITY_M3_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS class_forums (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS forum_posts (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    forum_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.forum_id')) STORED,
    author_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.author_id')) STORED,
    moderation_status TEXT GENERATED ALWAYS AS (json_extract(payload, '$.moderation_status')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_forum_posts_forum ON forum_posts(forum_id, moderation_status);

CREATE TABLE IF NOT EXISTS cohorts (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    cohort_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.cohort_type')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS user_profiles (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    role TEXT GENERATED ALWAYS AS (json_extract(payload, '$.role')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

const V014_MOODLE_PARITY_M4_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS badge_rules (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    badge_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.badge_id')) STORED,
    trigger_event TEXT GENERATED ALWAYS AS (json_extract(payload, '$.trigger_event')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS intervention_logs (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    follow_up_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.follow_up_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_intervention_student ON intervention_logs(student_id, follow_up_date);

CREATE TABLE IF NOT EXISTS scorm_packages (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    package_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.package_kind')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
"#;

const V015_ISO21001_EOMS_SQL: &str = r#"
-- Clause 4 & 5: EOMS Scope, Policy, Mission/Vision, Context Issues (incl. Climate), Interested Parties
CREATE TABLE IF NOT EXISTS eoms_governance_records (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    record_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.record_kind')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    version_label TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.version_label'), '1.0')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_gov_kind ON eoms_governance_records(record_kind, status, academic_year);

-- Clause 6: Risk & Opportunity Register + Measurable Educational Objectives + Planned Changes
CREATE TABLE IF NOT EXISTS eoms_planning_items (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    item_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.item_kind')) STORED,
    severity_score INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.severity_score') AS INTEGER), 0)) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'open')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    target_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_plan_kind ON eoms_planning_items(item_kind, status, severity_score DESC);

-- Clause 7.2: Educator Competence, Qualifications & NEP 2020 50-Hour CPD Tracker
CREATE TABLE IF NOT EXISTS educator_competencies (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    teacher_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.teacher_id')) STORED,
    record_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.record_type')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    cpd_hours REAL GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.cpd_hours') AS REAL), 0.0)) STORED,
    verification_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.verification_status'), 'verified')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_educator_comp_teacher ON educator_competencies(teacher_id, academic_year, record_type);

-- Clause 7.5: Documented Information Register (Controlled Docs & Retention Schedule)
CREATE TABLE IF NOT EXISTS eoms_documented_info (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    doc_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.doc_code')) STORED,
    clause_ref TEXT GENERATED ALWAYS AS (json_extract(payload, '$.clause_ref')) STORED,
    doc_category TEXT GENERATED ALWAYS AS (json_extract(payload, '$.doc_category')) STORED,
    lifecycle_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.lifecycle_status'), 'active')) STORED,
    next_review_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.next_review_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_eoms_doc_code ON eoms_documented_info(doc_code);
CREATE INDEX IF NOT EXISTS idx_eoms_doc_review ON eoms_documented_info(lifecycle_status, next_review_date);

-- Clause 8.4: External Providers & Partners Evaluation Register
CREATE TABLE IF NOT EXISTS external_providers (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    provider_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.provider_type')) STORED,
    approval_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.approval_status'), 'approved')) STORED,
    evaluation_score REAL GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.evaluation_score') AS REAL), 0.0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Clause 8.5.1.2: Special Needs / Individualized Education Plans (IEP & RPwD Act 2016)
CREATE TABLE IF NOT EXISTS student_ieps (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    class_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.class_id')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    extra_time_percent INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.extra_time_percent') AS INTEGER), 0)) STORED,
    requires_scribe INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.requires_scribe') AS INTEGER), 0)) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    next_review_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.next_review_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_student_ieps_lookup ON student_ieps(student_id, academic_year, status);

-- Clause 8.3, 8.5.5 & 8.6 (2025 Edition): Curriculum Design Gates, Assessment COI, Moderation, Release & Appeals
CREATE TABLE IF NOT EXISTS assessment_governance (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    gov_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.gov_kind')) STORED,
    target_entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_entity_id')) STORED,
    student_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.student_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'pending')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_assess_gov_lookup ON assessment_governance(gov_kind, target_entity_id, status);

-- Clause 9.1.2: Three-Group Satisfaction Monitoring (Learner | Beneficiary | Staff)
CREATE TABLE IF NOT EXISTS eoms_satisfaction_surveys (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    respondent_group TEXT GENERATED ALWAYS AS (json_extract(payload, '$.respondent_group')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    term_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.term_code')) STORED,
    overall_rating REAL GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.overall_rating') AS REAL), 0.0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_sat_group ON eoms_satisfaction_surveys(respondent_group, academic_year, term_code);

-- Clause 9.2: Internal Audit Programme & Findings
CREATE TABLE IF NOT EXISTS eoms_internal_audits (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    audit_cycle TEXT GENERATED ALWAYS AS (json_extract(payload, '$.audit_cycle')) STORED,
    clause_ref TEXT GENERATED ALWAYS AS (json_extract(payload, '$.clause_ref')) STORED,
    finding_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.finding_type'), 'conforming')) STORED,
    auditor_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.auditor_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'open')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_audit_cycle ON eoms_internal_audits(audit_cycle, clause_ref, finding_type);

-- Clause 10.1–10.2: Nonconformity & Corrective Action (CAPA)
CREATE TABLE IF NOT EXISTS eoms_nonconformities_capa (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    source_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.source_kind')) STORED,
    severity TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.severity'), 'minor')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'open')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    due_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.due_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_capa_status ON eoms_nonconformities_capa(status, severity, due_date);

-- Clause 9.3: Management Review Minutes & Decisions
CREATE TABLE IF NOT EXISTS eoms_management_reviews (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    review_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.review_date')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'draft')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_eoms_mrm_date ON eoms_management_reviews(academic_year, review_date DESC);
"#;

const V016_MULTI_HOLIDAYS_PER_DATE_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS attendance_holidays_new (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    holiday_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.date')) STORED,
    academic_year TEXT GENERATED ALWAYS AS (json_extract(payload, '$.academic_year')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
INSERT OR IGNORE INTO attendance_holidays_new (id, schema_version, payload, created_at, updated_at)
SELECT id, schema_version, payload, created_at, updated_at FROM attendance_holidays;
DROP TABLE attendance_holidays;
ALTER TABLE attendance_holidays_new RENAME TO attendance_holidays;
CREATE INDEX IF NOT EXISTS idx_attendance_holidays_year
    ON attendance_holidays(academic_year, holiday_date);
"#;

const V017_EXAM_PREP_STUDIO_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS pyq_papers (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    grade_or_exam TEXT GENERATED ALWAYS AS (json_extract(payload, '$.grade_or_exam')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    paper_year INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.year') AS INTEGER)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_pyq_papers_lookup
    ON pyq_papers(board_code, grade_or_exam, subject_code, paper_year DESC);

CREATE TABLE IF NOT EXISTS syllabus_chapters (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    grade TEXT GENERATED ALWAYS AS (json_extract(payload, '$.grade')) STORED,
    subject_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_code')) STORED,
    chapter_number INTEGER GENERATED ALWAYS AS (CAST(json_extract(payload, '$.chapter_number') AS INTEGER)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_syllabus_chapters_lookup
    ON syllabus_chapters(board_code, grade, subject_code, chapter_number);

CREATE TABLE IF NOT EXISTS generated_exam_papers (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    board_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.board_code')) STORED,
    grade_or_exam TEXT GENERATED ALWAYS AS (json_extract(payload, '$.grade_or_exam')) STORED,
    paper_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.paper_code')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_generated_papers_lookup
    ON generated_exam_papers(board_code, grade_or_exam, created_at DESC);
"#;

const V018_PURGE_PYQ_JSON_BANK_SQL: &str = r#"
DELETE FROM questions WHERE id LIKE 'pyq_json_%';
"#;

const V019_ORG_SETUP_AND_RBAC_SQL: &str = r#"
-- Keep user_profiles backward-compatible via JSON payload; add composite index for role/active filtering.
CREATE INDEX IF NOT EXISTS idx_user_profiles_role_active
    ON user_profiles(role, is_active);
"#;

const V020_EDGE_COLLAB_CACHE_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS edge_channels_cache (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'public',
    created_by TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS edge_messages_cache (
    id TEXT PRIMARY KEY,
    channel_id TEXT NOT NULL,
    sender_id TEXT NOT NULL,
    sender_name TEXT NOT NULL,
    sender_role TEXT NOT NULL,
    body TEXT NOT NULL,
    attachment_ref TEXT,
    created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_edge_messages_cache_channel_time
    ON edge_messages_cache(channel_id, created_at);

CREATE TABLE IF NOT EXISTS edge_stickies_cache (
    id TEXT PRIMARY KEY,
    column_id TEXT NOT NULL,
    title TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    assignee_name TEXT,
    color TEXT NOT NULL DEFAULT 'paper',
    updated_by TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted INTEGER NOT NULL DEFAULT 0
);
"#;

const V021_SUNBIRD_ED_STANDARDS_SQL: &str = r#"
-- V021_SUNBIRD_ED_STANDARDS_SQL

-- 1. Dual Taxonomy Frameworks & Cross-Board Tagging (Organisational vs Target Frameworks)
CREATE TABLE IF NOT EXISTS taxonomy_mappings (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_type')) STORED,
    entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_id')) STORED,
    primary_category TEXT GENERATED ALWAYS AS (json_extract(payload, '$.primary_category')) STORED,
    audience_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.audience_type'), 'student')) STORED,
    org_board TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.board')) STORED,
    org_medium TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.medium')) STORED,
    org_grade TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.grade')) STORED,
    org_subject TEXT GENERATED ALWAYS AS (json_extract(payload, '$.organisational_framework.subject')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_taxonomy_entity
    ON taxonomy_mappings(entity_type, entity_id);
CREATE INDEX IF NOT EXISTS idx_taxonomy_filter
    ON taxonomy_mappings(org_board, org_medium, org_grade, org_subject, primary_category);

-- 2. Phygital DIAL Codes (Offline QR Linking: Physical Material -> Digital Asset)
CREATE TABLE IF NOT EXISTS dial_codes (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.code')) STORED,
    target_entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_entity_type')) STORED,
    target_entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.target_entity_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    scan_count INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.scan_count') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_dial_code_unique ON dial_codes(code);
CREATE INDEX IF NOT EXISTS idx_dial_target ON dial_codes(target_entity_type, target_entity_id);

-- 3. Organised Collections & Trackable Course Batches (Cohorts)
CREATE TABLE IF NOT EXISTS content_collections (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    collection_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.collection_kind')) STORED,
    is_trackable INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_trackable') AS INTEGER), 0)) STORED,
    review_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.review_status'), 'draft')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_collections_lookup
    ON content_collections(collection_kind, is_trackable, review_status);

CREATE TABLE IF NOT EXISTS course_batches (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    collection_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.collection_id')) STORED,
    batch_status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'open')) STORED,
    start_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.start_date')) STORED,
    end_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.end_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_course_batches_lookup
    ON course_batches(collection_id, batch_status, start_date);

-- 4. Verifiable Credentials (Ed25519 Signed Completion & Merit Certificates)
CREATE TABLE IF NOT EXISTS issued_credentials (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    cert_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.cert_code')) STORED,
    credential_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.credential_type')) STORED,
    recipient_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.recipient_type'), 'student')) STORED,
    recipient_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.recipient_id')) STORED,
    source_batch_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.source_batch_id')) STORED,
    issued_at TEXT GENERATED ALWAYS AS (json_extract(payload, '$.issued_at')) STORED,
    revoked INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.revoked') AS INTEGER), 0)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_credentials_code ON issued_credentials(cert_code);
CREATE INDEX IF NOT EXISTS idx_credentials_recipient ON issued_credentials(recipient_type, recipient_id, revoked);

-- 5. Manage Learn: Programs, Improvement Projects, Surveys & Rubric Observations
CREATE TABLE IF NOT EXISTS ml_programs (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    program_code TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_code')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'active')) STORED,
    start_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.start_date')) STORED,
    end_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.end_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ml_projects (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    program_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_id')) STORED,
    linked_observation_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.linked_observation_id')) STORED,
    owner_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.owner_id')) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'not_started')) STORED,
    due_date TEXT GENERATED ALWAYS AS (json_extract(payload, '$.due_date')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ml_projects_lookup ON ml_projects(program_id, status, owner_id);

CREATE TABLE IF NOT EXISTS ml_observations_surveys (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entry_kind TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entry_kind')) STORED,
    program_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.program_id')) STORED,
    subject_teacher_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.subject_teacher_id')) STORED,
    has_rubric INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.has_rubric') AS INTEGER), 0)) STORED,
    status TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.status'), 'draft')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_ml_obs_lookup ON ml_observations_surveys(entry_kind, program_id, status);

-- 6. Asset Sourcing & Two-Level Review Queue (CoKreat Pattern)
CREATE TABLE IF NOT EXISTS sourcing_reviews (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    entity_type TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_type')) STORED,
    entity_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.entity_id')) STORED,
    stage TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.stage'), 'submitted')) STORED,
    contributor_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.contributor_id')) STORED,
    reviewer_id TEXT GENERATED ALWAYS AS (json_extract(payload, '$.reviewer_id')) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_sourcing_reviews_stage ON sourcing_reviews(stage, entity_type, updated_at DESC);

-- 7. Declarative Form Configs (SB-Forms Pattern)
CREATE TABLE IF NOT EXISTS form_configs (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    form_key TEXT GENERATED ALWAYS AS (json_extract(payload, '$.form_key')) STORED,
    module_scope TEXT GENERATED ALWAYS AS (json_extract(payload, '$.module_scope')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_form_configs_key ON form_configs(form_key);

-- 8. Local DPDP-Compliant Telemetry Ring Buffer (Obsrv Envelope Pattern)
CREATE TABLE IF NOT EXISTS telemetry_events (
    id TEXT PRIMARY KEY,
    eid TEXT NOT NULL,
    actor_hash TEXT NOT NULL,
    module_id TEXT NOT NULL,
    object_type TEXT,
    object_id TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    edata_json TEXT NOT NULL CHECK (json_valid(edata_json)),
    ets INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_telemetry_time ON telemetry_events(ets DESC, eid, module_id);
CREATE INDEX IF NOT EXISTS idx_telemetry_object ON telemetry_events(object_type, object_id, eid);

-- 9. Deterministic Offline Chatbot Flows (UCI Pattern)
CREATE TABLE IF NOT EXISTS chatbot_flows (
    id TEXT PRIMARY KEY,
    schema_version INTEGER NOT NULL DEFAULT 1,
    payload TEXT NOT NULL CHECK (json_valid(payload)),
    flow_key TEXT GENERATED ALWAYS AS (json_extract(payload, '$.flow_key')) STORED,
    audience_type TEXT GENERATED ALWAYS AS (COALESCE(json_extract(payload, '$.audience_type'), 'student')) STORED,
    is_active INTEGER GENERATED ALWAYS AS (COALESCE(CAST(json_extract(payload, '$.is_active') AS INTEGER), 1)) STORED,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_chatbot_flows_key ON chatbot_flows(flow_key);
"#;

pub const LATEST_SCHEMA_VERSION: i64 = 21;

pub fn run_migrations(pool: &DbPool) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let user_version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap_or(0);
    if user_version >= LATEST_SCHEMA_VERSION {
        return Ok(());
    }

    // Check legacy schema_migrations table for databases created before PRAGMA user_version was tracked.
    let has_migrations_table: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations')",
            [],
            |row| row.get(0),
        )
        .unwrap_or(false);
    let applied_version: i64 = if has_migrations_table {
        conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0)
    } else {
        0
    };
    let effective_version = user_version.max(applied_version);

    if effective_version < 1 {
        conn.execute_batch(V001_INIT_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (1, 'v001_init', ?1)",
            params![now],
        )?;
    }
    if effective_version < 2 {
        conn.execute_batch(V002_UPGRADE_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (2, 'v002_indian_standards', ?1)",
            params![now],
        )?;
    }
    if effective_version < 3 {
        conn.execute_batch(V003_PERF_INDEXES_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (3, 'v003_perf_indexes', ?1)",
            params![now],
        )?;
    }
    if effective_version < 4 {
        conn.execute_batch(V004_SLIDESHOW_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (4, 'v004_slideshow', ?1)",
            params![now],
        )?;
    }
    if effective_version < 5 {
        conn.execute_batch(V005_PREPARE_NOTES_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (5, 'v005_prepare_notes', ?1)",
            params![now],
        )?;
    }
    if effective_version < 6 {
        conn.execute_batch(V006_INDIC_LEXICON_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (6, 'v006_indic_lexicon', ?1)",
            params![now],
        )?;
    }
    if effective_version < 7 {
        conn.execute_batch(V007_NOTES_STUDIO_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (7, 'v007_notes_studio', ?1)",
            params![now],
        )?;
    }
    if effective_version < 8 {
        conn.execute_batch(V008_INDIC_PROOFREAD_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (8, 'v008_indic_proofread', ?1)",
            params![now],
        )?;
    }
    if effective_version < 9 {
        conn.execute_batch(V009_STARDICT_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (9, 'v009_stardict', ?1)",
            params![now],
        )?;
    }
    if effective_version < 10 {
        conn.execute_batch(V010_ATTENDANCE_STUDIO_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (10, 'v010_attendance_studio', ?1)",
            params![now],
        )?;
    }
    if effective_version < 11 {
        conn.execute_batch(V011_MOODLE_PARITY_M1_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (11, 'v011_moodle_parity_m1', ?1)",
            params![now],
        )?;
    }
    if effective_version < 12 {
        conn.execute_batch(V012_MOODLE_PARITY_M2_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (12, 'v012_moodle_parity_m2', ?1)",
            params![now],
        )?;
    }
    if effective_version < 13 {
        conn.execute_batch(V013_MOODLE_PARITY_M3_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (13, 'v013_moodle_parity_m3', ?1)",
            params![now],
        )?;
    }
    if effective_version < 14 {
        conn.execute_batch(V014_MOODLE_PARITY_M4_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (14, 'v014_moodle_parity_m4', ?1)",
            params![now],
        )?;
    }
    if effective_version < 15 {
        conn.execute_batch(V015_ISO21001_EOMS_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (15, 'v015_iso21001_eoms', ?1)",
            params![now],
        )?;
    }
    if effective_version < 16 {
        conn.execute_batch(V016_MULTI_HOLIDAYS_PER_DATE_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (16, 'v016_multi_holidays_per_date', ?1)",
            params![now],
        )?;
    }
    if effective_version < 17 {
        conn.execute_batch(V017_EXAM_PREP_STUDIO_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (17, 'v017_exam_prep_studio', ?1)",
            params![now],
        )?;
    }
    if effective_version < 18 {
        conn.execute_batch(V018_PURGE_PYQ_JSON_BANK_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (18, 'v018_purge_pyq_json_bank', ?1)",
            params![now],
        )?;
    }
    if effective_version < 19 {
        conn.execute_batch(V019_ORG_SETUP_AND_RBAC_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (19, 'v019_org_setup_and_rbac', ?1)",
            params![now],
        )?;
    }
    if effective_version < 20 {
        conn.execute_batch(V020_EDGE_COLLAB_CACHE_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (20, 'v020_edge_collab_cache', ?1)",
            params![now],
        )?;
    }
    if effective_version < 21 {
        conn.execute_batch(V021_SUNBIRD_ED_STANDARDS_SQL)?;
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (21, 'v021_sunbird_ed_standards', ?1)",
            params![now],
        )?;
    }

    conn.execute_batch(&format!("PRAGMA user_version = {LATEST_SCHEMA_VERSION};"))?;
    Ok(())
}
