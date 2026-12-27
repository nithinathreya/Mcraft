//! Deterministic, idempotent Indian-School Dummy Data Seeder ("Vidya Bharati Public School, Mysuru").
//! - Strict `demo_` ID prefix on every seeded row.
//! - `seed_full_demo_dataset` uses `upsert_json` so repeated runs never duplicate rows.
//! - `clear_demo_dataset` deletes strictly `WHERE id LIKE 'demo_%'` and `vault/demo/`.

use crate::commands::moodle_m2_cmd::{PeerReviewPayload, QuestionBankPayload, QuestionCategoryPayload};
use crate::commands::moodle_m3_cmd::{
    ClassForumPayload, CohortPayload, ForumPostPayload, UserProfilePayload,
};
use crate::commands::moodle_m4_cmd::InterventionLogPayload;
use crate::domain::attendance::{
    AttendanceEntry, AttendanceHolidayPayload, AttendanceRecordPayload, AttendanceSummary,
    FacultyAttendanceEntry, FacultyAttendancePayload,
};
use crate::domain::lms::{
    CourseClassPayload, GradebookEntryPayload, RoomPayload, RubricCriterion, RubricLevel,
    StudentPayload, TeacherPayload,
};
use crate::domain::lms_v2::CourseModulePayload;
use crate::domain::test_exam::{QuestionPayload, QuizRuntimeConfig, TestExamPayload, TestSection};
use crate::engines::classroom_lan_server::hash_local_pin;
use crate::engines::completion_engine::ActivityCompletionPayload;
use crate::engines::gradebook_engine::{seed_board_gradebook_categories, IndianBoardScheme};
use crate::engines::pdf_exporter::export_simple_a4_pdf;
use crate::engines::rubric_engine::RubricPayload;
use crate::engines::scorm_h5p_runtime::ScormPackagePayload;
use crate::error::AppError;
use crate::storage::db::DbPool;
use crate::storage::repo::{upsert_json, Table};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoSeedReport {
    pub school_name: String,
    pub table_counts: Vec<(String, usize)>,
    pub total_rows_seeded: usize,
    pub synthetic_pdf_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DemoClearReport {
    pub table_deletes: Vec<(String, usize)>,
    pub total_rows_deleted: usize,
}

const DEMO_TABLES: &[Table] = &[
    Table::CoursesClasses,
    Table::Teachers,
    Table::Rooms,
    Table::Students,
    Table::Timetables,
    Table::StudyPlans,
    Table::Questions,
    Table::TestsExams,
    Table::TestSubmissions,
    Table::Assignments,
    Table::GradebookEntries,
    Table::AttendanceRecords,
    Table::FacultyAttendance,
    Table::AttendanceHolidays,
    Table::MindMaps,
    Table::NcertBooks,
    Table::BoardNews,
    Table::CourseModules,
    Table::HolisticProgressCards,
    Table::StudentGroups,
    Table::CompetencyFrameworks,
    Table::StudentCompetencies,
    Table::AttendanceCondonations,
    Table::Badges,
    Table::Glossaries,
    Table::ClassroomActivities,
    Table::ReportTemplates,
    Table::GradebookCategories,
    Table::Rubrics,
    Table::ActivityCompletions,
    Table::QuestionBanks,
    Table::QuestionCategories,
    Table::PeerReviews,
    Table::ClassForums,
    Table::ForumPosts,
    Table::Cohorts,
    Table::UserProfiles,
    Table::BadgeRules,
    Table::InterventionLogs,
    Table::ScormPackages,
];

fn mk_q(
    qtype: &str,
    subject: &str,
    bank_id: &str,
    stem: &str,
    options: Vec<&str>,
    correct: Vec<usize>,
    marks: f64,
    code_block: Option<&str>,
    sec_lang: Option<&str>,
    sec_stem: Option<&str>,
) -> QuestionPayload {
    let ans = QuestionPayload::format_answer_key(&correct);
    QuestionPayload {
        grade_level: 10,
        subject_code: subject.to_string(),
        question_type: qtype.to_string(),
        difficulty: "medium".to_string(),
        blooms_level: "apply".to_string(),
        language_code: "en".to_string(),
        ncert_chapter_id: None,
        marks,
        stem: stem.to_string(),
        options: options.into_iter().map(String::from).collect(),
        answer_key: ans,
        rubric_keywords: Vec::new(),
        version: 1,
        status: "ready".to_string(),
        parent_question_id: None,
        correct_option_indices: correct,
        code_block: code_block.map(String::from),
        code_language: code_block.map(|_| "python".to_string()),
        explanation: Some("Derived from NCERT exemplar.".to_string()),
        image_relpath: None,
        bank_id: Some(bank_id.to_string()),
        category_id: Some("demo_qcat_ch1".to_string()),
        tags: vec!["cbse".into(), "demo".into()],
        ncert_lo_code: Some("SCI1001".into()),
        secondary_language_code: sec_lang.map(String::from),
        secondary_stem: sec_stem.map(String::from),
        secondary_options: Vec::new(),
        numerical_answer: None,
        numerical_tolerance: None,
        matching_pairs: Vec::new(),
    }
}

/// Seeds the complete idempotent "Vidya Bharati Public School, Mysuru" dataset.
pub fn seed_full_demo_dataset(pool: &DbPool, vault_root: &Path) -> Result<DemoSeedReport, AppError> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut track = |name: &str, n: usize| {
        counts.push((name.to_string(), n));
    };

    // 1. Classes (NEP Preparatory, Secondary 80+20, Senior Secondary 70+30)
    let classes = vec![
        ("demo_cls_5_a", CourseClassPayload {
            name: "Class 5-A (Preparatory)".into(), grade_level: 5, section: "A".into(),
            board_code: "CBSE".into(), academic_year: "2026-2027".into(),
            class_teacher_id: Some("demo_tch_05".into()), subjects: vec![], is_archived: 0,
        }),
        ("demo_cls_10_a", CourseClassPayload {
            name: "Class 10-A (Secondary)".into(), grade_level: 10, section: "A".into(),
            board_code: "CBSE".into(), academic_year: "2026-2027".into(),
            class_teacher_id: Some("demo_tch_01".into()), subjects: vec![], is_archived: 0,
        }),
        ("demo_cls_12_sci", CourseClassPayload {
            name: "Class 12-Science".into(), grade_level: 12, section: "A".into(),
            board_code: "CBSE".into(), academic_year: "2026-2027".into(),
            class_teacher_id: Some("demo_tch_02".into()), subjects: vec![], is_archived: 0,
        }),
    ];
    for (id, p) in &classes {
        upsert_json(pool, Table::CoursesClasses, id, 1, p)?;
    }
    track("courses_classes", classes.len());

    // 2. Faculty (6) & Rooms (5) & RBAC Profiles (3)
    let teachers = vec![
        ("demo_tch_01", "Dr. Kavitha Rao", "MATH"),
        ("demo_tch_02", "Prof. Rajesh Kulkarni", "PHY"),
        ("demo_tch_03", "Mrs. Sunita Nair", "CHEM"),
        ("demo_tch_04", "Mr. Prakash Gowda", "BIO"),
        ("demo_tch_05", "Mrs. Savita Hegde", "KAN"),
        ("demo_tch_06", "Mr. Vivek Verma", "ENG"),
    ];
    for (id, name, subj) in &teachers {
        upsert_json(pool, Table::Teachers, id, 1, &TeacherPayload {
            employee_code: Some(id.to_uppercase()),
            full_name: (*name).into(),
            email: Some(format!("{id}@vidyabharati.edu.in")),
            subjects: vec![(*subj).into()],
            max_periods_per_day: 6, max_periods_per_week: 30, unavailable_slots: vec![], is_active: 1,
        })?;
    }
    track("teachers", teachers.len());

    let rooms = vec![
        ("demo_rm_101", "R101", "Room 101", "classroom", 40),
        ("demo_rm_102", "R102", "Room 102", "classroom", 40),
        ("demo_rm_103", "R103", "Room 103", "classroom", 38),
        ("demo_rm_phy", "LAB-PHY", "Physics Lab", "lab", 24),
        ("demo_rm_cs", "LAB-CS", "Computer Lab", "lab", 28),
    ];
    for (id, code, name, rtype, cap) in &rooms {
        upsert_json(pool, Table::Rooms, id, 1, &RoomPayload {
            room_code: (*code).into(), name: (*name).into(), room_type: (*rtype).into(), capacity: *cap,
        })?;
    }
    track("rooms", rooms.len());

    let profiles = vec![
        ("demo_prof_principal", "Principal (Vidya Bharati)", "principal", "1234", None, vec![]),
        ("demo_prof_teacher", "Dr. Kavitha Rao", "class_teacher", "2345", Some("demo_tch_01"), vec!["demo_cls_10_a"]),
        ("demo_prof_lab", "Lab Assistant", "lab_assistant", "3456", None, vec![]),
    ];
    for (id, name, role, pin, linked_tid, class_ids) in &profiles {
        let pin_hash = hash_local_pin(pin).map_err(AppError::Security)?;
        upsert_json(pool, Table::UserProfiles, id, 1, &UserProfilePayload {
            display_name: (*name).into(),
            role: (*role).into(),
            pin_hash,
            is_active: 1,
            is_primary_admin: false,
            designation: None,
            email: None,
            employee_code: None,
            linked_teacher_id: linked_tid.map(|s| s.to_string()),
            assigned_class_ids: class_ids.iter().map(|s| s.to_string()).collect(),
            assigned_subjects: Vec::new(),
            must_change_pin: false,
            last_login_at: None,
        })?;
    }
    track("user_profiles", profiles.len());

    // 3. Students (22 across 3 classes)
    let student_names = [
        ("demo_stu_10_01", "demo_cls_10_a", "01", "Aarav Sharma"),
        ("demo_stu_10_02", "demo_cls_10_a", "02", "Ananya Rao"),
        ("demo_stu_10_03", "demo_cls_10_a", "03", "Karthik Gowda"),
        ("demo_stu_10_04", "demo_cls_10_a", "04", "Meera Nair"),
        ("demo_stu_10_05", "demo_cls_10_a", "05", "Mohammed Zaid"),
        ("demo_stu_10_06", "demo_cls_10_a", "06", "Priya Deshmukh"),
        ("demo_stu_10_07", "demo_cls_10_a", "07", "Rohan Shetty"),
        ("demo_stu_10_08", "demo_cls_10_a", "08", "Saanvi Joshi"),
        ("demo_stu_10_09", "demo_cls_10_a", "09", "Siddharth Iyer"),
        ("demo_stu_10_10", "demo_cls_10_a", "10", "Tanvi Kulkarni"),
        ("demo_stu_12_01", "demo_cls_12_sci", "01", "Diya Menon"),
        ("demo_stu_12_02", "demo_cls_12_sci", "02", "Aditya Bhat"),
        ("demo_stu_12_03", "demo_cls_12_sci", "03", "Ishaan Verma"),
        ("demo_stu_12_04", "demo_cls_12_sci", "04", "Nandini Reddy"),
        ("demo_stu_12_05", "demo_cls_12_sci", "05", "Pranav Patil"),
        ("demo_stu_12_06", "demo_cls_12_sci", "06", "Shruti Kamath"),
        ("demo_stu_05_01", "demo_cls_5_a", "01", "Aadhya Hegde"),
        ("demo_stu_05_02", "demo_cls_5_a", "02", "Reyansh Kumar"),
        ("demo_stu_05_03", "demo_cls_5_a", "03", "Kiara D'Souza"),
        ("demo_stu_05_04", "demo_cls_5_a", "04", "Vihaan Mishra"),
        ("demo_stu_05_05", "demo_cls_5_a", "05", "Myra Gupta"),
        ("demo_stu_05_06", "demo_cls_5_a", "06", "Kabir Khan"),
    ];
    for (id, cid, roll, name) in &student_names {
        upsert_json(pool, Table::Students, id, 1, &StudentPayload {
            class_id: (*cid).into(), roll_no: (*roll).into(), full_name: (*name).into(),
            admission_no: Some(format!("VBPS-2026-{roll}")),
            guardian_name: Some(format!("Parent of {name}")),
            guardian_contact: Some("+91-9845000000".into()),
            indian_meta: None,
        })?;
    }
    track("students", student_names.len());

    // Cohorts
    upsert_json(pool, Table::Cohorts, "demo_coh_sci", 1, &CohortPayload {
        name: "Science Stream".into(), cohort_type: "stream".into(),
        description: "Grades 11-12 Science".into(),
        student_ids: vec!["demo_stu_12_01".into(), "demo_stu_12_02".into()],
    })?;
    upsert_json(pool, Table::Cohorts, "demo_coh_rem", 1, &CohortPayload {
        name: "Remedial Math".into(), cohort_type: "remedial".into(),
        description: "Extra Math support".into(),
        student_ids: vec!["demo_stu_10_03".into()],
    })?;
    track("cohorts", 2);

    // 4. Attendance Holidays + 15 days of Class 10-A Attendance (incl. 68% student + 3-day streak)
    upsert_json(pool, Table::AttendanceHolidays, "demo_hol_rep", 1, &AttendanceHolidayPayload {
        date: "2026-01-26".into(),
        name: "Republic Day".into(),
        kind: "gazetted_holiday".into(),
        academic_year: "2026-2027".into(),
        region_code: Some("CENTRAL".into()),
        holiday_scope: Some("central".into()),
        source: Some("offline_fallback".into()),
        description: Some("National Gazetted Holiday".into()),
        is_optional: false,
        end_date: None,
    })?;
    upsert_json(pool, Table::AttendanceHolidays, "demo_hol_san", 1, &AttendanceHolidayPayload {
        date: "2026-01-14".into(),
        name: "Makara Sankranti".into(),
        kind: "gazetted_holiday".into(),
        academic_year: "2026-2027".into(),
        region_code: Some("KA".into()),
        holiday_scope: Some("state".into()),
        source: Some("offline_fallback".into()),
        description: Some("State Gazetted Holiday".into()),
        is_optional: false,
        end_date: None,
    })?;
    track("attendance_holidays", 2);

    for day in 1..=15u32 {
        let date = format!("2026-12-{day:02}");
        let mut entries = Vec::new();
        let mut present = 0usize;
        let mut absent = 0usize;
        for (id, _cid, roll, name) in student_names.iter().filter(|s| s.1 == "demo_cls_10_a") {
            let is_low = *id == "demo_stu_10_03" && day >= 11; // 10/15 = 66.7% (<75%)
            let is_streak = *id == "demo_stu_10_05" && day >= 13; // 3 consecutive absents
            let status = if is_low || is_streak {
                absent += 1;
                "absent"
            } else {
                present += 1;
                "present"
            };
            entries.push(AttendanceEntry {
                student_id: (*id).into(), roll_no: (*roll).into(), student_name: (*name).into(),
                status: status.into(), raw_ocr_token: status.into(), confidence: 1.0,
                manually_overridden: false, remarks: None,
            });
        }
        upsert_json(pool, Table::AttendanceRecords, &format!("demo_att_10_{day:02}"), 1, &AttendanceRecordPayload {
            class_id: "demo_cls_10_a".into(), date, session_slot: "morning".into(),
            source_type: "manual".into(), source_photo_relpath: None,
            taken_by_teacher_id: "demo_tch_01".into(), subject_code: None, period_no: None, remarks: None,
            summary: AttendanceSummary { total_students: entries.len(), present, absent, late: 0, excused: 0 },
            entries,
        })?;
    }
    track("attendance_records", 15);

    // Faculty Attendance (1 teacher absent -> Proxy demo)
    upsert_json(pool, Table::FacultyAttendance, "demo_fatt_2026_12_15", 1, &FacultyAttendancePayload {
        date: "2026-12-15".into(),
        recorded_by: "demo_prof_principal".into(),
        entries: vec![
            FacultyAttendanceEntry {
                teacher_id: "demo_tch_01".into(), teacher_name: "Dr. Kavitha Rao".into(),
                department: "MATH".into(),
                status: "present".into(), check_in_time: Some("08:15".into()),
                check_out_time: None, remarks: None, proxy_assigned: false,
            },
            FacultyAttendanceEntry {
                teacher_id: "demo_tch_02".into(), teacher_name: "Prof. Rajesh Kulkarni".into(),
                department: "PHY".into(),
                status: "absent".into(), check_in_time: None,
                check_out_time: None, remarks: Some("Medical visit".into()), proxy_assigned: true,
            },
        ],
    })?;
    track("faculty_attendance", 1);

    // 5. Gradebook Categories (CBSE 80+20 & CBSE 70+30) + Entries (Best 2 of 3 & Separate Pass Fail)
    let cbse10 = seed_board_gradebook_categories(IndianBoardScheme::CbseClass9To10, "demo_cls_10_a", "MATH", "2026-2027");
    for c in &cbse10 {
        upsert_json(pool, Table::GradebookCategories, &format!("demo_gb10_{}", c.category_code), 1, c)?;
    }
    let cbse12 = seed_board_gradebook_categories(IndianBoardScheme::CbseClass11To12Science, "demo_cls_12_sci", "PHY", "2026-2027");
    for c in &cbse12 {
        upsert_json(pool, Table::GradebookCategories, &format!("demo_gb12_{}", c.category_code), 1, c)?;
    }
    track("gradebook_categories", cbse10.len() + cbse12.len());

    let gb_entries = vec![
        ("demo_gbe_pt1", "demo_cls_10_a", "demo_stu_10_01", "MATH", "periodic_test", 12.0, 20.0),
        ("demo_gbe_pt2", "demo_cls_10_a", "demo_stu_10_01", "MATH", "periodic_test", 18.0, 20.0),
        ("demo_gbe_pt3", "demo_cls_10_a", "demo_stu_10_01", "MATH", "periodic_test", 16.0, 20.0),
        ("demo_gbe_ann", "demo_cls_10_a", "demo_stu_10_01", "MATH", "annual_exam", 72.0, 80.0),
        // Grade 12 Physics separate pass FAIL edge case: 20/70 Theory (28.6%) + 28/30 Practical (93.3%)
        ("demo_gbe_12_th", "demo_cls_12_sci", "demo_stu_12_01", "PHY", "theory", 20.0, 70.0),
        ("demo_gbe_12_pr", "demo_cls_12_sci", "demo_stu_12_01", "PHY", "practical", 28.0, 30.0),
    ];
    for (id, cid, sid, subj, cat, score, max_s) in &gb_entries {
        upsert_json(pool, Table::GradebookEntries, id, 1, &GradebookEntryPayload {
            class_id: (*cid).into(), student_id: (*sid).into(), subject_code: (*subj).into(),
            term_code: "T1".into(), category: (*cat).into(), source_id: "demo_src".into(),
            score: *score, max_score: *max_s,
        })?;
    }
    track("gradebook_entries", gb_entries.len());

    // 6. Course Modules, Rubrics, Activity Completions
    upsert_json(pool, Table::CourseModules, "demo_mod_1", 1, &CourseModulePayload {
        class_id: "demo_cls_10_a".into(), subject_code: "SCI".into(), nep_stage: "secondary".into(),
        parent_section_id: None, module_kind: "section".into(), purpose_category: "resources".into(),
        title: "Ch 1: Chemical Reactions".into(), summary: "Balanced equations & reactions".into(),
        ncf_curricular_goal: None, ncf_competency_codes: vec!["SCI1001".into()],
        diksha_qr_code: None, linked_entity_type: None, linked_entity_id: None,
        is_gradable: false, due_date: None, sort_order: 0, is_visible: true,
    })?;
    upsert_json(pool, Table::CourseModules, "demo_mod_2", 1, &CourseModulePayload {
        class_id: "demo_cls_10_a".into(), subject_code: "SCI".into(), nep_stage: "secondary".into(),
        parent_section_id: None, module_kind: "section".into(), purpose_category: "resources".into(),
        title: "Ch 2: Acids, Bases & Salts".into(), summary: "pH scale & neutralization".into(),
        ncf_curricular_goal: None, ncf_competency_codes: vec!["SCI1004".into()],
        diksha_qr_code: None, linked_entity_type: None, linked_entity_id: None,
        is_gradable: false, due_date: None, sort_order: 1, is_visible: true,
    })?;
    track("course_modules", 2);

    upsert_json(pool, Table::Rubrics, "demo_rub_sci1001", 1, &RubricPayload {
        title: "NCERT Diagram & Labelling Rubric".into(),
        subject_code: "SCI".into(), nep_stage: "Secondary".into(),
        ncert_lo_codes: vec!["SCI1001".into(), "SCI1004".into()],
        domain: "psychomotor".into(),
        criteria: vec![RubricCriterion {
            name: "Diagram Clarity".into(), max_marks: 4.0,
            levels: vec![
                RubricLevel { label: "Beginner".into(), points: 1.0, description: "Incomplete".into() },
                RubricLevel { label: "Progressing".into(), points: 2.5, description: "Mostly clear".into() },
                RubricLevel { label: "Proficient".into(), points: 4.0, description: "Crisp & labelled".into() },
            ],
        }],
    })?;
    track("rubrics", 1);

    upsert_json(pool, Table::ActivityCompletions, "demo_cmp_1", 1, &ActivityCompletionPayload {
        class_id: "demo_cls_10_a".into(), module_id: "demo_mod_1".into(),
        student_id: "demo_stu_10_01".into(), status: "passed".into(),
        score_pct: Some(85.0), completed_at: Some(Utc::now().to_rfc3339()),
    })?;
    track("activity_completions", 1);

    // 7. Shared Question Banks, Questions (single, multi, bilingual, code), Exams & Peer Reviews
    upsert_json(pool, Table::QuestionBanks, "demo_qbank_sci", 1, &QuestionBankPayload {
        name: "Class 10 Science Bank".into(), subject_code: "SCI".into(), grade_level: 10,
        description: "NCERT + Bilingual items".into(), is_shared: true,
    })?;
    upsert_json(pool, Table::QuestionBanks, "demo_qbank_math", 1, &QuestionBankPayload {
        name: "Class 10 Math Bank".into(), subject_code: "MATH".into(), grade_level: 10,
        description: "CBSE Competency items".into(), is_shared: true,
    })?;
    track("question_banks", 2);

    upsert_json(pool, Table::QuestionCategories, "demo_qcat_ch1", 1, &QuestionCategoryPayload {
        bank_id: "demo_qbank_sci".into(), name: "Chapter 1".into(), parent_id: None, description: "Core concepts".into(),
    })?;
    track("question_categories", 1);

    let qs = vec![
        ("demo_q_01", mk_q("mcq_single", "SCI", "demo_qbank_sci", "What gas is released during photosynthesis?", vec!["CO2", "Oxygen", "Nitrogen", "Argon"], vec![1], 1.0, None, Some("kn"), Some("ದ್ಯುತಿಸಂಶ್ಲೇಷಣೆಯ ಸಮಯದಲ್ಲಿ ಬಿಡುಗಡೆಯಾಗುವ ಅನಿಲ ಯಾವುದು?"))),
        ("demo_q_02", mk_q("mcq_multi", "MATH", "demo_qbank_math", "Select all prime numbers less than 6:", vec!["2", "3", "4", "5"], vec![0, 1, 3], 3.0, None, Some("hi"), Some("6 से कम सभी अभाज्य संख्याएँ चुनिए:"))),
        ("demo_q_03", mk_q("mcq_single", "CS", "demo_qbank_sci", "What does this Python snippet print?", vec!["6", "8", "9", "12"], vec![1], 2.0, Some("print(2 ** 3)"), None, None)),
    ];
    for (id, q) in &qs {
        upsert_json(pool, Table::Questions, id, 1, q)?;
    }
    track("questions", qs.len());

    upsert_json(pool, Table::TestsExams, "demo_exam_1", 1, &TestExamPayload {
        title: "Class 10-A • CBSE Unit Test 1".into(),
        class_id: "demo_cls_10_a".into(), subject_code: "SCI".into(),
        exam_date: "2026-12-28".into(), duration_minutes: 45, max_marks: 6.0, status: "published".into(),
        instructions: vec!["Read all questions carefully.".into()],
        sections: vec![TestSection {
            name: "Section A".into(), description: "Objective".into(),
            question_ids: vec!["demo_q_01".into(), "demo_q_02".into(), "demo_q_03".into()],
        }],
        quiz_config: QuizRuntimeConfig {
            total_time_seconds: 900, questions_to_pick: None,
            shuffle_questions: true, shuffle_options: true,
            instant_feedback: true, allow_partial_credit: true,
            zero_on_wrong_multi: true, negative_mark_ratio: 0.0, pass_percentage: 33.0,
        },
    })?;
    track("tests_exams", 1);

    upsert_json(pool, Table::PeerReviews, "demo_pr_1", 1, &PeerReviewPayload {
        assignment_id: "ws_demo_cls_10_a".into(),
        author_id: "demo_stu_10_01".into(), reviewer_id: "demo_stu_10_02".into(),
        status: "assigned".into(), score: None, max_score: Some(10.0), feedback: String::new(), submitted_at: None,
    })?;
    track("peer_reviews", 1);

    // 8. Class Forum, Posts, Intervention Log, SCORM package
    upsert_json(pool, Table::ClassForums, "demo_forum_10", 1, &ClassForumPayload {
        class_id: "demo_cls_10_a".into(), title: "Science Q&A Forum".into(),
        description: "Moderated doubts & announcements".into(), require_moderation: true,
    })?;
    track("class_forums", 1);

    upsert_json(pool, Table::ForumPosts, "demo_fpost_1", 1, &ForumPostPayload {
        forum_id: "forum_demo_cls_10_a".into(), author_id: "demo_tch_01".into(),
        author_name: "Dr. Kavitha Rao".into(), title: "Lab Safety Reminder".into(),
        body: "Bring aprons for tomorrow's titration practical.".into(),
        moderation_status: "approved".into(), posted_at: Utc::now().to_rfc3339(),
    })?;
    upsert_json(pool, Table::ForumPosts, "demo_fpost_2", 1, &ForumPostPayload {
        forum_id: "forum_demo_cls_10_a".into(), author_id: "demo_stu_10_01".into(),
        author_name: "Aarav Sharma".into(), title: "Doubt on Ohm's Law graph".into(),
        body: "Is the V-I slope equal to resistance R or 1/R?".into(),
        moderation_status: "pending".into(), posted_at: Utc::now().to_rfc3339(),
    })?;
    track("forum_posts", 2);

    upsert_json(pool, Table::InterventionLogs, "demo_int_1", 1, &InterventionLogPayload {
        student_id: "demo_stu_10_03".into(), class_id: "demo_cls_10_a".into(),
        note: "Called guardian regarding attendance falling below 75%.".into(),
        action_type: "parent_call".into(), follow_up_date: Some("2026-12-29".into()),
        logged_at: Utc::now().to_rfc3339(),
    })?;
    track("intervention_logs", 1);

    upsert_json(pool, Table::ScormPackages, "demo_scorm_1", 1, &ScormPackagePayload {
        class_id: "demo_cls_10_a".into(), title: "Interactive Ohm's Law Lab".into(),
        package_kind: "scorm_1_2".into(), entry_relpath: "vault/demo/scorm/index.html".into(), max_score: 100.0,
    })?;
    track("scorm_packages", 1);

    // 8.5. ISO 21001:2025 (EOMS) Demo Records (strictly demo_* prefix)
    {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let now = Utc::now().to_rfc3339();
        let ins = |tbl: &str, id: &str, body: serde_json::Value| -> Result<(), AppError> {
            let sql = format!(
                "INSERT INTO {tbl} (id, schema_version, payload, created_at, updated_at)
                 VALUES (?1, 1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at"
            );
            conn.execute(&sql, params![id, body.to_string(), now, now])?;
            Ok(())
        };

        ins("eoms_governance_records", "demo_eoms_scope_1", serde_json::json!({
            "record_kind": "scope", "status": "active", "academic_year": "2026-27", "version_label": "2.0",
            "title": "K-12 CBSE & State Board Education Delivery",
            "description": "Applies to Grades 1-12 academics, inclusive education, assessments, and campus support at Vidya Bharati Public School, Mysuru."
        }))?;
        ins("eoms_governance_records", "demo_eoms_policy_1", serde_json::json!({
            "record_kind": "policy", "status": "active", "academic_year": "2026-27", "version_label": "2.0",
            "title": "Educational Quality & Inclusive Excellence Policy",
            "description": "Committed to equitable NEP 2020 holistic learning, RPwD Act 2016 accessibility, ethical assessment, and DPDP Act 2023 privacy."
        }))?;
        ins("eoms_governance_records", "demo_eoms_issue_climate", serde_json::json!({
            "record_kind": "context_issue", "issue_type": "climate", "status": "active", "academic_year": "2026-27",
            "title": "Extreme Summer Heat & Campus Sustainability",
            "description": "Heatwave resilience, shaded assembly timings, solar rooftop adoption, and rainwater harvesting."
        }))?;
        ins("eoms_governance_records", "demo_eoms_party_1", serde_json::json!({
            "record_kind": "interested_party", "status": "active", "academic_year": "2026-27",
            "title": "Learners & Parents (Primary Beneficiaries)",
            "description": "Fair assessment, safe inclusive campus, transparent HPC reporting, and bilingual instruction."
        }))?;
        ins("eoms_governance_records", "demo_eoms_raci_1", serde_json::json!({
            "record_kind": "raci_role", "status": "active", "academic_year": "2026-27",
            "title": "Principal — Accountable EOMS Management Representative",
            "description": "Approves Educational Policy, chairs Management Reviews, and authorizes corrective action budgets."
        }))?;
        track("eoms_governance_records", 5);

        ins("eoms_planning_items", "demo_eoms_risk_1", serde_json::json!({
            "item_kind": "risk", "title": "Lab Equipment Calibration Drift", "severity_score": 12,
            "likelihood": 3, "impact": 4, "status": "open", "owner_id": "demo_tch_phy", "target_date": "2027-02-15",
            "mitigation": "Schedule semi-annual calibration of voltmeters, ammeters, and optical benches."
        }))?;
        ins("eoms_planning_items", "demo_eoms_risk_2", serde_json::json!({
            "item_kind": "risk", "title": "Term 2 Attendance Dip Below 75%", "severity_score": 15,
            "likelihood": 3, "impact": 5, "status": "open", "owner_id": "demo_tch_math", "target_date": "2027-01-31",
            "mitigation": "Automated low-attendance guardian SMS/call alerts via MCraft Attendance Studio."
        }))?;
        ins("eoms_planning_items", "demo_eoms_obj_1", serde_json::json!({
            "item_kind": "objective", "title": "100% Educators Complete NEP 2020 50-hr CPD", "severity_score": 8,
            "status": "in_progress", "owner_id": "demo_prof_principal", "target_date": "2027-03-31",
            "metric": "50 hrs/year per teacher"
        }))?;
        ins("eoms_planning_items", "demo_eoms_obj_2", serde_json::json!({
            "item_kind": "objective", "title": "Grade 10 Science Mastery >= 82% Class Mean", "severity_score": 7,
            "status": "in_progress", "owner_id": "demo_tch_sci", "target_date": "2027-03-15",
            "metric": "Mean weighted gradebook score"
        }))?;
        track("eoms_planning_items", 4);

        for (i, (tid, hrs, qual)) in [
            ("demo_tch_math", 52.0, "M.Sc, B.Ed, CTET"),
            ("demo_tch_sci", 44.0, "M.Sc, B.Ed, KARTET"),
            ("demo_tch_eng", 36.0, "M.A, B.Ed"),
        ].iter().enumerate() {
            ins("educator_competencies", &format!("demo_cpd_{}", i + 1), serde_json::json!({
                "teacher_id": tid, "record_type": "cpd_training", "academic_year": "2026-27",
                "cpd_hours": hrs, "title": "NISHTHA Secondary Competency Workshop", "verification_status": "verified"
            }))?;
            ins("educator_competencies", &format!("demo_qual_{}", i + 1), serde_json::json!({
                "teacher_id": tid, "record_type": "qualification", "academic_year": "2026-27",
                "cpd_hours": 0.0, "title": qual, "verification_status": "verified"
            }))?;
        }
        track("educator_competencies", 6);

        for (code, clause, cat, title) in [
            ("EOMS-POL-01", "Clause 5.2", "maintained_policy", "Educational Quality Policy v2.0"),
            ("EOMS-SOP-04", "Clause 8.5.5", "sop", "Assessment Moderation & Result Release SOP"),
            ("EOMS-IEP-02", "Clause 8.5.1.2", "sop", "RPwD Act 2016 Examination Accommodation Procedure"),
            ("EOMS-REC-09", "Clause 9.3", "retained_record", "Annual Management Review Archive FY 2026-27"),
        ] {
            ins("eoms_documented_info", &format!("demo_doc_{code}"), serde_json::json!({
                "doc_code": code, "clause_ref": clause, "doc_category": cat, "title": title,
                "version_label": "2.0", "lifecycle_status": "active", "owner_id": "demo_prof_principal",
                "next_review_date": "2027-06-30"
            }))?;
        }
        track("eoms_documented_info", 4);

        ins("external_providers", "demo_prov_1", serde_json::json!({
            "name": "Karnataka Science Lab Calibration Pvt Ltd", "provider_type": "lab_vendor",
            "approval_status": "approved", "evaluation_score": 4.6
        }))?;
        track("external_providers", 1);

        ins("student_ieps", "demo_iep_1", serde_json::json!({
            "student_id": "demo_stu_10_02", "class_id": "demo_cls_10_a", "academic_year": "2026-27",
            "extra_time_percent": 33, "requires_scribe": 0, "indic_tts_enabled": true, "large_print": false,
            "accommodation_notes": "Specific Learning Disability (Dyslexia) — CBSE 20 min/hr compensatory time + audio reader.",
            "status": "active", "next_review_date": "2027-05-01"
        }))?;
        ins("student_ieps", "demo_iep_2", serde_json::json!({
            "student_id": "demo_stu_10_07", "class_id": "demo_cls_10_a", "academic_year": "2026-27",
            "extra_time_percent": 33, "requires_scribe": 1, "indic_tts_enabled": false, "large_print": true,
            "accommodation_notes": "Low vision — large print (18pt) question paper + scribe authorized per RPwD Act 2016.",
            "status": "active", "next_review_date": "2027-05-01"
        }))?;
        track("student_ieps", 2);

        ins("assessment_governance", "demo_ag_mod_1", serde_json::json!({
            "gov_kind": "moderation", "target_entity_id": "demo_test_sci_1", "status": "approved",
            "moderator_id": "demo_tch_math", "notes": "10% sample re-verified; rubric alignment confirmed."
        }))?;
        ins("assessment_governance", "demo_ag_appeal_1", serde_json::json!({
            "gov_kind": "grade_appeal", "target_entity_id": "demo_test_math_1", "student_id": "demo_stu_10_04",
            "status": "open", "notes": "Requested re-evaluation of Q14 step marking."
        }))?;
        track("assessment_governance", 2);

        ins("eoms_satisfaction_surveys", "demo_sat_l1", serde_json::json!({
            "respondent_group": "learner", "academic_year": "2026-27", "term_code": "T1",
            "overall_rating": 4.5, "nps_score": 9, "dimension": "Teaching Clarity"
        }))?;
        ins("eoms_satisfaction_surveys", "demo_sat_b1", serde_json::json!({
            "respondent_group": "beneficiary", "academic_year": "2026-27", "term_code": "T1",
            "overall_rating": 4.3, "nps_score": 8, "dimension": "Parent Communication"
        }))?;
        ins("eoms_satisfaction_surveys", "demo_sat_s1", serde_json::json!({
            "respondent_group": "staff", "academic_year": "2026-27", "term_code": "T1",
            "overall_rating": 4.2, "nps_score": 8, "dimension": "Digital Tools & Workload"
        }))?;
        track("eoms_satisfaction_surveys", 3);

        ins("eoms_internal_audits", "demo_aud_1", serde_json::json!({
            "audit_cycle": "2026-27-H1", "clause_ref": "Clause 7.2", "finding_type": "minor_nc",
            "auditor_id": "demo_prof_lab", "status": "open",
            "notes": "Two teachers have not yet completed the full 50-hour NEP 2020 CPD requirement."
        }))?;
        track("eoms_internal_audits", 1);

        ins("eoms_nonconformities_capa", "demo_capa_1", serde_json::json!({
            "source_kind": "internal_audit", "clause_ref": "Clause 7.2", "severity": "minor",
            "status": "action_planned", "owner_id": "demo_prof_principal", "due_date": "2027-02-28",
            "title": "Close NEP 2020 50-hour CPD shortfall",
            "root_cause": "Term 1 exam duties overlapped with district DIET training window.",
            "corrective_action": "Enroll remaining staff in self-paced DIKSHA/NISHTHA modules."
        }))?;
        track("eoms_nonconformities_capa", 1);

        ins("eoms_management_reviews", "demo_mrm_1", serde_json::json!({
            "academic_year": "2026-27", "review_date": "2026-12-15", "status": "approved",
            "chairperson": "Principal (Vidya Bharati)", "summary": "Mid-year EOMS review completed; approved CPD budget and calibration vendor."
        }))?;
        track("eoms_management_reviews", 1);
    }

    // 9. Synthetic Sample PDF inside vault/demo/
    let demo_dir = vault_root.join("vault").join("demo");
    std::fs::create_dir_all(&demo_dir)?;
    let pdf_path = demo_dir.join("ncert_sample.pdf");
    export_simple_a4_pdf(
        &pdf_path,
        "Vidya Bharati Public School - Sample Chapter",
        "CONFIDENTIAL SAMPLE | CBSE Class 10 Science",
        &[
            "Ch 1: Chemical Reactions and Equations".into(),
            "Ohm's Law: V = I * R".into(),
            "Photosynthesis converts light energy into chemical energy.".into(),
        ],
    )?;

    let total_rows_seeded: usize = counts.iter().map(|(_, c)| *c).sum();
    Ok(DemoSeedReport {
        school_name: "Vidya Bharati Public School, Mysuru".into(),
        table_counts: counts,
        total_rows_seeded,
        synthetic_pdf_path: pdf_path.to_string_lossy().to_string(),
    })
}

/// Removes ONLY rows with `id LIKE 'demo_%'` and deletes `vault/demo/`.
pub fn clear_demo_dataset(pool: &DbPool, vault_root: &Path) -> Result<DemoClearReport, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut table_deletes = Vec::new();
    let mut total_rows_deleted = 0usize;

    for tbl in DEMO_TABLES {
        let sql = format!("DELETE FROM {} WHERE id LIKE 'demo_%'", tbl.as_str());
        if let Ok(n) = conn.execute(&sql, params![]) {
            if n > 0 {
                table_deletes.push((tbl.as_str().to_string(), n));
                total_rows_deleted += n;
            }
        }
    }
    for eoms_tbl in [
        "eoms_governance_records",
        "eoms_planning_items",
        "educator_competencies",
        "eoms_documented_info",
        "external_providers",
        "student_ieps",
        "assessment_governance",
        "eoms_satisfaction_surveys",
        "eoms_internal_audits",
        "eoms_nonconformities_capa",
        "eoms_management_reviews",
    ] {
        let sql = format!("DELETE FROM {eoms_tbl} WHERE id LIKE 'demo_%'");
        if let Ok(n) = conn.execute(&sql, params![]) {
            if n > 0 {
                table_deletes.push((eoms_tbl.to_string(), n));
                total_rows_deleted += n;
            }
        }
    }

    let demo_dir = vault_root.join("vault").join("demo");
    if demo_dir.exists() {
        let _ = std::fs::remove_dir_all(&demo_dir);
    }

    Ok(DemoClearReport {
        table_deletes,
        total_rows_deleted,
    })
}
