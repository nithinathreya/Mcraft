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
    Table::TaxonomyMappings,
    Table::DialCodes,
    Table::ContentCollections,
    Table::CourseBatches,
    Table::IssuedCredentials,
    Table::MlPrograms,
    Table::MlProjects,
    Table::MlObservationsSurveys,
    Table::SourcingReviews,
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
        diagram: None,
        solution_diagram: None,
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
        ("demo_q_04", {
            let mut q = mk_q(
                "mcq_single",
                "MATH",
                "demo_qbank_math",
                "Solve the quadratic equation $x^2 - 5x + 6 = 0$ using $$x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}$$",
                vec!["$x = 2, 3$", "$x = -2, -3$", "$x = 1, 6$", "$x = 0, 5$"],
                vec![0],
                3.0,
                None,
                Some("hi"),
                Some("द्विघात समीकरण $x^2 - 5x + 6 = 0$ के मूल ज्ञात कीजिए।"),
            );
            q.explanation = Some("Factoring gives $(x-2)(x-3) = 0 \\implies x = 2, 3$.".into());
            q.ncert_lo_code = Some("M1004".into());
            q
        }),
        ("demo_q_05", {
            let mut q = mk_q(
                "numerical",
                "PHY",
                "demo_qbank_sci",
                "By Ohm's Law $V = I \\cdot R$, find the voltage (in V) when $I = 2.5\\text{ A}$ and $R = 4\\,\\Omega$.",
                vec![],
                vec![],
                2.0,
                None,
                None,
                None,
            );
            q.numerical_answer = Some(10.0);
            q.numerical_tolerance = Some(0.05);
            q.answer_key = "10".into();
            q.explanation = Some("$V = 2.5 \\times 4 = 10\\text{ V}$.".into());
            q
        }),
    ];
    for (id, q) in &qs {
        upsert_json(pool, Table::Questions, id, 1, q)?;
    }

    // 7.5. Class 1-12 NCF 2026-27 Textbook Catalog Highlights + Diagram-Rich STEM Q&A Bank
    {
        use crate::domain::ncert::{NcertBookPayload, NcertChapter};
        use crate::domain::test_exam::{
            BiologyCallout, BiologyDiagramSpec, ExcalidrawDiagramSpec, GeometryDrawingSpec,
            GeometryPoint, GeometryPrimitive, QuestionDiagram,
        };
        use std::collections::HashMap;

        let ncf_books: Vec<(&str, i32, &str, &str, &str, Vec<&str>)> = vec![
            ("demo_ncert_1_eng", 1, "English", "Mridang (Class 1)", "https://ncert.nic.in/textbook.php", vec!["Marigold 1", "Raindrops 1"]),
            ("demo_ncert_1_mat", 1, "Mathematics", "Joyful Mathematics (Class 1)", "https://ncert.nic.in/textbook.php", vec!["Math-Magic 1"]),
            ("demo_ncert_2_hin", 2, "Hindi", "Sarangi (सारंगी 2)", "https://ncert.nic.in/textbook.php", vec!["Rimjhim 2"]),
            ("demo_ncert_3_evs", 3, "EVS", "Our Wondrous World (Class 3)", "https://ncert.nic.in/textbook.php", vec!["Looking Around 3"]),
            ("demo_ncert_4_mat", 4, "Mathematics", "Maths Mela (Class 4)", "https://ncert.nic.in/textbook.php", vec!["Math-Magic 4"]),
            ("demo_ncert_5_eng", 5, "English", "Santoor (Class 5)", "https://ncert.nic.in/textbook.php", vec!["Marigold 5"]),
            ("demo_ncert_6_mat", 6, "Mathematics", "Ganita Prakash (Class 6)", "https://ncert.nic.in/textbook.php", vec!["Mathematics 6"]),
            ("demo_ncert_6_sci", 6, "Science", "Curiosity (Class 6)", "https://ncert.nic.in/textbook.php", vec!["Science 6"]),
            ("demo_ncert_6_sst", 6, "Social Science", "Exploring Society: India and Beyond (Class 6)", "https://ncert.nic.in/textbook.php", vec!["Our Pasts I", "The Earth Our Habitat"]),
            ("demo_ncert_7_mat", 7, "Mathematics", "Ganita Prakash (Class 7, Parts 1 & 2)", "https://ncert.nic.in/textbook.php", vec!["Mathematics 7"]),
            ("demo_ncert_8_mat", 8, "Mathematics", "Ganita Prakash (Class 8, Parts 1 & 2)", "https://ncert.nic.in/textbook.php", vec!["Mathematics 8"]),
            ("demo_ncert_9_sci", 9, "Science", "Science (Class 9) + Exemplar", "https://ncert.nic.in/textbook.php", vec![]),
            ("demo_ncert_10_sci", 10, "Science", "Science (Class 10) + Exemplar", "https://ncert.nic.in/textbook.php", vec![]),
            ("demo_ncert_11_bio", 11, "Biology", "Biology (Class 11) + Exemplar", "https://ncert.nic.in/textbook.php", vec![]),
            ("demo_ncert_12_che", 12, "Chemistry", "Chemistry Part 1 & Part 2 (Class 12)", "https://ncert.nic.in/textbook.php", vec![]),
        ];
        for (bid, grade, subj, title, url, replaced) in &ncf_books {
            upsert_json(pool, Table::NcertBooks, bid, 1, &NcertBookPayload {
                grade_level: *grade,
                subject_category: (*subj).into(),
                language_code: "en".into(),
                book_title: (*title).into(),
                ncert_portal_url: (*url).into(),
                local_pdf_relpath: None,
                chapters: vec![NcertChapter {
                    chapter_id: format!("{bid}_ch01"),
                    number: 1,
                    title: "Chapter 1".into(),
                }],
                annotations: vec![],
                highlights: vec![],
                markups: vec![],
                edition: Some("ncf_2023".into()),
                replaced_titles: replaced.iter().map(|s| (*s).into()).collect(),
                qa_source_url: Some("https://huggingface.co/datasets/KadamParth/Ncert_dataset".into()),
            })?;
        }
        track("ncert_books", ncf_books.len());

        // Diagram-rich STEM Q&A seed bank (Classes 4, 6, 7, 8, 9, 10, 11, 12)
        let mut stomata_i18n = HashMap::new();
        stomata_i18n.insert("hi".into(), "द्वार कोशिका".into());
        stomata_i18n.insert("kn".into(), "ರಕ್ಷಕ ಕೋಶ".into());

        let electro_q_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 340 240"><rect width="340" height="240" fill="#ffffff"/><rect x="65" y="96" width="210" height="106" rx="10" fill="#e0f2fe" stroke="#1e293b" stroke-width="2"/><rect x="115" y="54" width="34" height="114" rx="16" fill="#f8fafc" stroke="#334155" stroke-width="2"/><rect x="191" y="54" width="34" height="114" rx="16" fill="#f8fafc" stroke="#334155" stroke-width="2"/><line x1="132" y1="202" x2="132" y2="146" stroke="#0f172a" stroke-width="5"/><line x1="208" y1="202" x2="208" y2="146" stroke="#0f172a" stroke-width="5"/><text x="132" y="42" text-anchor="middle" font-size="13" font-weight="700" fill="#1e293b">(A)</text><text x="208" y="42" text-anchor="middle" font-size="13" font-weight="700" fill="#1e293b">(B)</text><text x="170" y="224" text-anchor="middle" font-size="12" fill="#475569">6V Battery</text></svg>"##;
        let electro_s_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 340 240"><rect width="340" height="240" fill="#ffffff"/><rect x="65" y="96" width="210" height="106" rx="10" fill="#e0f2fe" stroke="#1e293b" stroke-width="2"/><rect x="115" y="54" width="34" height="114" rx="16" fill="#f8fafc" stroke="#334155" stroke-width="2"/><rect x="191" y="54" width="34" height="114" rx="16" fill="#f8fafc" stroke="#334155" stroke-width="2"/><line x1="132" y1="202" x2="132" y2="146" stroke="#0f172a" stroke-width="5"/><line x1="208" y1="202" x2="208" y2="146" stroke="#0f172a" stroke-width="5"/><text x="132" y="42" text-anchor="middle" font-size="12" font-weight="700" fill="#059669">A: O2 (Anode)</text><text x="208" y="42" text-anchor="middle" font-size="12" font-weight="700" fill="#059669">B: H2 (Cathode)</text><text x="170" y="224" text-anchor="middle" font-size="12" font-weight="700" fill="#059669">Volume Ratio H2 : O2 = 2 : 1</text></svg>"##;

        let stem_qs: Vec<(&str, QuestionPayload)> = vec![
            ("demo_q_c8_pyth", {
                let mut q = mk_q("short_answer", "MATH", "demo_qbank_math",
                    "In right-angled $\\triangle ABC$ with $\\angle B = 90^\\circ$, $AB = 6\\text{ cm}$ and $BC = 8\\text{ cm}$. Find $AC$.",
                    vec![], vec![], 2.0, None, None, None);
                q.grade_level = 8;
                q.ncert_chapter_id = Some("demo_ncert_8_mat_ch01".into());
                q.answer_key = "10 cm".into();
                q.explanation = Some("$AC = \\sqrt{6^2 + 8^2} = \\sqrt{100} = 10\\text{ cm}$.".into());
                q.tags = vec!["ncf_2023".into(), "baudhayana_pythagoras".into(), "geometry_diagram".into()];
                q.diagram = Some(QuestionDiagram::Geometry(GeometryDrawingSpec {
                    view_box: [0.0, 0.0, 280.0, 200.0],
                    alt_text: "Right triangle ABC right-angled at B with AB = 6 cm and BC = 8 cm".into(),
                    caption: Some("Ganita Prakash Class 8 (Part 2) — Baudhayana-Pythagoras".into()),
                    show_grid: Some(false),
                    points: vec![
                        GeometryPoint { id: "A".into(), x: 60.0, y: 40.0, label: Some("A".into()), label_offset: Some([-14.0, -4.0]), show_dot: Some(true) },
                        GeometryPoint { id: "B".into(), x: 60.0, y: 160.0, label: Some("B".into()), label_offset: Some([-14.0, 14.0]), show_dot: Some(true) },
                        GeometryPoint { id: "C".into(), x: 220.0, y: 160.0, label: Some("C".into()), label_offset: Some([10.0, 14.0]), show_dot: Some(true) },
                    ],
                    primitives: vec![
                        GeometryPrimitive::Segment { from: "A".into(), to: "B".into(), style: None, ticks: None, parallel_arrows: None, label: Some("6 cm".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "B".into(), to: "C".into(), style: None, ticks: None, parallel_arrows: None, label: Some("8 cm".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "A".into(), to: "C".into(), style: None, ticks: None, parallel_arrows: None, label: Some("?".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "A".into(), to: "C".into(), style: Some("dashed".into()), ticks: None, parallel_arrows: None, label: Some("10 cm".into()), answer_only: Some(true) },
                        GeometryPrimitive::AngleArc { vertex: "B".into(), from: "A".into(), to: "C".into(), radius: Some(14.0), right_angle: Some(true), label: None, answer_only: None },
                    ],
                }));
                q
            }),
            ("demo_q_c10_stomata", {
                let mut q = mk_q("short_answer", "BIO", "demo_qbank_sci",
                    "Identify parts **A, B, C, D** in the open stomatal apparatus and explain how **A** regulates the opening of **B**.",
                    vec![], vec![], 2.0, None, None, None);
                q.grade_level = 10;
                q.ncert_chapter_id = Some("demo_ncert_10_sci_ch01".into());
                q.answer_key = "A: Guard cell, B: Stomatal pore, C: Chloroplast, D: Epidermal cell".into();
                q.explanation = Some("Water uptake makes guard cells turgid to open the pore; water loss closes it.".into());
                q.tags = vec!["ncf_2023".into(), "life_processes".into(), "biology_diagram".into()];
                q.diagram = Some(QuestionDiagram::Biology(BiologyDiagramSpec {
                    template_id: Some("bio_stomata_open_closed".into()),
                    base_svg: None,
                    base_image_relpath: None,
                    view_box: [0.0, 0.0, 360.0, 220.0],
                    alt_text: "Open stomatal apparatus with callout pins A, B, C, D".into(),
                    caption: Some("Class 10 Science — Stomatal Apparatus".into()),
                    label_mode: "blank_letters".into(),
                    callouts: vec![
                        BiologyCallout { pin: "A".into(), anchor: [148.0, 110.0], label_pos: [48.0, 58.0], label: "Guard cell".into(), label_i18n: stomata_i18n, hide_in_question: Some(true) },
                        BiologyCallout { pin: "B".into(), anchor: [180.0, 110.0], label_pos: [300.0, 58.0], label: "Stomatal pore".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "C".into(), anchor: [142.0, 134.0], label_pos: [48.0, 174.0], label: "Chloroplast".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "D".into(), anchor: [248.0, 152.0], label_pos: [300.0, 174.0], label: "Epidermal cell".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                    ],
                }));
                q
            }),
            ("demo_q_c10_electro", {
                let mut q = mk_q("short_answer", "CHEM", "demo_qbank_sci",
                    "In the given electrolysis of water apparatus, identify gases **A** (anode) and **B** (cathode) and explain their volume ratio.",
                    vec![], vec![], 3.0, None, None, None);
                q.grade_level = 10;
                q.ncert_chapter_id = Some("demo_ncert_10_sci_ch01".into());
                q.answer_key = "A: O2 (anode), B: H2 (cathode); 2:1 volume ratio".into();
                q.explanation = Some("$2\\text{H}_2\\text{O}(l) \\to 2\\text{H}_2(g) + \\text{O}_2(g)$ produces twice the volume of hydrogen.".into());
                q.tags = vec!["ncf_2023".into(), "electrolysis".into(), "chemistry_excalidraw".into()];
                q.diagram = Some(QuestionDiagram::Excalidraw(ExcalidrawDiagramSpec {
                    subject: "chemistry".into(),
                    diagram_version: 1,
                    alt_text: "Electrolysis of water apparatus with anode test tube A and cathode test tube B".into(),
                    caption: Some("Electrolysis of Water (NCERT Class 10 Activity 1.7)".into()),
                    scene_elements: vec![
                        serde_json::json!({ "id": "trough", "type": "rectangle", "x": 65, "y": 96, "width": 210, "height": 106, "strokeColor": "#1e293b", "backgroundColor": "#e0f2fe", "fillStyle": "solid" }),
                        serde_json::json!({ "id": "anode_lbl", "type": "text", "x": 96, "y": 28, "text": "O2 (Anode)", "fontSize": 14, "customData": { "mcraftRole": "callout_label", "pin": "A" } }),
                        serde_json::json!({ "id": "cathode_lbl", "type": "text", "x": 196, "y": 28, "text": "H2 (Cathode)", "fontSize": 14, "customData": { "mcraftRole": "callout_label", "pin": "B" } }),
                        serde_json::json!({ "id": "ratio_hint", "type": "text", "x": 105, "y": 214, "text": "Volume Ratio H2 : O2 = 2 : 1", "fontSize": 13, "strokeColor": "#059669", "customData": { "mcraftRole": "answer_only" } }),
                    ],
                    app_state: Some(serde_json::json!({ "viewBackgroundColor": "#ffffff", "gridSize": 20 })),
                    files_manifest: HashMap::new(),
                    question_svg: electro_q_svg.into(),
                    solution_svg: Some(electro_s_svg.into()),
                }));
                q
            }),
            ("demo_q_c10_circle", {
                let mut q = mk_q("mcq_single", "MATH", "demo_qbank_math",
                    "From external point $P$ at distance $13\\text{ cm}$ from centre $O$ of a circle of radius $5\\text{ cm}$, tangent $PT$ is drawn. Find $PT$.",
                    vec!["10 cm", "12 cm", "14 cm", "18 cm"], vec![1], 3.0, None, None, None);
                q.grade_level = 10;
                q.explanation = Some("Since $OT \\perp PT$, $PT = \\sqrt{13^2 - 5^2} = 12\\text{ cm}$.".into());
                q.tags = vec!["circles".into(), "geometry_diagram".into()];
                q.diagram = Some(QuestionDiagram::Geometry(GeometryDrawingSpec {
                    view_box: [0.0, 0.0, 300.0, 200.0],
                    alt_text: "Circle centered at O with radius OT = 5 cm and tangent PT".into(),
                    caption: Some("Class 10 Maths — Circle Tangent".into()),
                    show_grid: Some(false),
                    points: vec![
                        GeometryPoint { id: "O".into(), x: 100.0, y: 110.0, label: Some("O".into()), label_offset: Some([-16.0, 6.0]), show_dot: Some(true) },
                        GeometryPoint { id: "T".into(), x: 128.0, y: 66.0, label: Some("T".into()), label_offset: Some([-4.0, -10.0]), show_dot: Some(true) },
                        GeometryPoint { id: "P".into(), x: 248.0, y: 110.0, label: Some("P".into()), label_offset: Some([8.0, 6.0]), show_dot: Some(true) },
                    ],
                    primitives: vec![
                        GeometryPrimitive::Circle { center: "O".into(), radius: 52.0, label: None, style: None },
                        GeometryPrimitive::Segment { from: "O".into(), to: "T".into(), style: None, ticks: None, parallel_arrows: None, label: Some("5 cm".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "O".into(), to: "P".into(), style: Some("dashed".into()), ticks: None, parallel_arrows: None, label: Some("13 cm".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "T".into(), to: "P".into(), style: None, ticks: None, parallel_arrows: None, label: Some("?".into()), answer_only: None },
                        GeometryPrimitive::Segment { from: "T".into(), to: "P".into(), style: Some("dashed".into()), ticks: None, parallel_arrows: None, label: Some("12 cm".into()), answer_only: Some(true) },
                        GeometryPrimitive::AngleArc { vertex: "T".into(), from: "O".into(), to: "P".into(), radius: Some(12.0), right_angle: Some(true), label: None, answer_only: None },
                    ],
                }));
                q
            }),
            ("demo_q_c1_math", {
                let mut q = mk_q("mcq_single", "MATH", "demo_qbank_math",
                    "Meena has 6 mangoes. How many more mangoes does she need to make 10?",
                    vec!["3", "4", "5", "6"], vec![1], 1.0, None, None, None);
                q.grade_level = 1; q.difficulty = "easy".into(); q.blooms_level = "remember".into();
                q.tags = vec!["ncf_2023".into(), "joyful_maths".into()];
                q
            }),
            ("demo_q_c6_flower", {
                let mut q = mk_q("short_answer", "SCI", "demo_qbank_sci",
                    "Identify parts **A (Petal), B (Sepal), C (Stamen), D (Pistil)** in the longitudinal section of a flower.",
                    vec![], vec![], 2.0, None, None, None);
                q.grade_level = 6;
                q.answer_key = "A: Petal, B: Sepal, C: Stamen, D: Pistil".into();
                q.tags = vec!["ncf_2023".into(), "curiosity".into(), "biology_diagram".into()];
                q.diagram = Some(QuestionDiagram::Biology(BiologyDiagramSpec {
                    template_id: Some("bio_flower_ls".into()),
                    base_svg: None, base_image_relpath: None,
                    view_box: [0.0, 0.0, 360.0, 220.0],
                    alt_text: "Longitudinal section of a flower with pins A, B, C, D".into(),
                    caption: Some("Curiosity Class 6 — Flower L.S.".into()),
                    label_mode: "blank_letters".into(),
                    callouts: vec![
                        BiologyCallout { pin: "A".into(), anchor: [122.0, 74.0], label_pos: [48.0, 62.0], label: "Petal".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "B".into(), anchor: [126.0, 146.0], label_pos: [48.0, 160.0], label: "Sepal".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "C".into(), anchor: [216.0, 70.0], label_pos: [302.0, 62.0], label: "Stamen".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "D".into(), anchor: [180.0, 134.0], label_pos: [302.0, 160.0], label: "Pistil".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                    ],
                }));
                q
            }),
            ("demo_q_c11_mito", {
                let mut q = mk_q("short_answer", "BIO", "demo_qbank_sci",
                    "Identify **A, B, C, D** in the mitochondrion section. Why are infoldings **C** functionally important?",
                    vec![], vec![], 2.0, None, None, None);
                q.grade_level = 11;
                q.answer_key = "A: Outer membrane, B: Inner membrane, C: Cristae, D: Matrix".into();
                q.explanation = Some("Cristae increase inner surface area for ATP synthesis.".into());
                q.tags = vec!["class_11".into(), "biology_diagram".into()];
                q.diagram = Some(QuestionDiagram::Biology(BiologyDiagramSpec {
                    template_id: Some("bio_mitochondria".into()),
                    base_svg: None, base_image_relpath: None,
                    view_box: [0.0, 0.0, 360.0, 220.0],
                    alt_text: "Mitochondrion longitudinal section".into(),
                    caption: Some("Class 11 Biology — Mitochondrion".into()),
                    label_mode: "blank_letters".into(),
                    callouts: vec![
                        BiologyCallout { pin: "A".into(), anchor: [110.0, 58.0], label_pos: [46.0, 44.0], label: "Outer membrane".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "B".into(), anchor: [176.0, 74.0], label_pos: [302.0, 44.0], label: "Inner membrane".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "C".into(), anchor: [178.0, 122.0], label_pos: [46.0, 178.0], label: "Cristae".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "D".into(), anchor: [210.0, 110.0], label_pos: [302.0, 178.0], label: "Matrix".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                    ],
                }));
                q
            }),
            ("demo_q_c12_transcr", {
                let mut q = mk_q("short_answer", "BIO", "demo_qbank_sci",
                    "Identify **A–D** in the transcription unit and distinguish template from coding strand.",
                    vec![], vec![], 3.0, None, None, None);
                q.grade_level = 12;
                q.answer_key = "A: Promoter, B: Structural gene, C: Terminator, D: Template strand".into();
                q.tags = vec!["class_12".into(), "molecular_biology".into(), "biology_diagram".into()];
                q.diagram = Some(QuestionDiagram::Biology(BiologyDiagramSpec {
                    template_id: Some("bio_transcription_unit".into()),
                    base_svg: None, base_image_relpath: None,
                    view_box: [0.0, 0.0, 360.0, 220.0],
                    alt_text: "DNA transcription unit schematic".into(),
                    caption: Some("Class 12 Biology — Transcription Unit".into()),
                    label_mode: "blank_letters".into(),
                    callouts: vec![
                        BiologyCallout { pin: "A".into(), anchor: [100.0, 82.0], label_pos: [52.0, 44.0], label: "Promoter".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "B".into(), anchor: [184.0, 82.0], label_pos: [184.0, 36.0], label: "Structural gene".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "C".into(), anchor: [262.0, 82.0], label_pos: [306.0, 44.0], label: "Terminator".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                        BiologyCallout { pin: "D".into(), anchor: [184.0, 128.0], label_pos: [184.0, 182.0], label: "Template strand (3'->5')".into(), label_i18n: HashMap::new(), hide_in_question: Some(true) },
                    ],
                }));
                q
            }),
        ];
        for (id, q) in &stem_qs {
            upsert_json(pool, Table::Questions, id, 1, q)?;
        }
        track("questions_stem_diagrams", stem_qs.len());
    }
    track("questions", qs.len());

    upsert_json(pool, Table::TestsExams, "demo_exam_1", 1, &TestExamPayload {
        title: "Class 10-A • CBSE Unit Test 1 (KaTeX + Indic)".into(),
        class_id: "demo_cls_10_a".into(), subject_code: "SCI".into(),
        exam_date: "2026-12-28".into(), duration_minutes: 45, max_marks: 11.0, status: "published".into(),
        instructions: vec!["Read all questions carefully.".into()],
        sections: vec![TestSection {
            name: "Section A".into(), description: "Objective + KaTeX + Numerical".into(),
            question_ids: vec![
                "demo_q_01".into(),
                "demo_q_02".into(),
                "demo_q_03".into(),
                "demo_q_04".into(),
                "demo_q_05".into(),
            ],
        }],
        quiz_config: QuizRuntimeConfig {
            total_time_seconds: 900, questions_to_pick: None,
            shuffle_questions: true, shuffle_options: true,
            instant_feedback: true, allow_partial_credit: true,
            zero_on_wrong_multi: true, negative_mark_ratio: 0.0, pass_percentage: 33.0,
            mode: "practice".into(),
            show_hints: true,
            show_solutions: "after_submit".into(),
            ..Default::default()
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
            ("demo_tch_01", 52.0, "M.Sc, B.Ed, CTET"),
            ("demo_tch_02", 44.0, "M.Sc, B.Ed, KARTET"),
            ("demo_tch_06", 36.0, "M.A, B.Ed"),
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

    // 8.8. Sunbird ED Indian Education Standards (Schema V21) Realistic Demo Data
    {
        use crate::domain::sunbird::*;
        use crate::engines::credentials_signer::sign_credential_with_pool;

        // Dual Framework Taxonomy Mappings (NCERT -> CBSE + State Boards)
        upsert_json(pool, Table::TaxonomyMappings, "demo_tax_1", 1, &TaxonomyMappingPayload {
            entity_type: "collection".into(),
            entity_id: "demo_col_sci_10".into(),
            primary_category: "Course".into(),
            additional_categories: vec!["Revision Guide".into()],
            audience_type: "student".into(),
            program_tags: vec!["Board Exam 2027".into(), "NEP 2020".into()],
            learning_outcomes: vec!["SC1001".into(), "SC1004".into()],
            organisational_framework: FrameworkRef {
                board: "NCERT".into(), medium: "English".into(), grade: "10".into(), subject: "Science".into(),
            },
            target_frameworks: vec![
                FrameworkRef { board: "CBSE".into(), medium: "English".into(), grade: "10".into(), subject: "Science".into() },
                FrameworkRef { board: "KA_KSEAB".into(), medium: "Kannada".into(), grade: "10".into(), subject: "Science".into() },
            ],
        })?;
        upsert_json(pool, Table::TaxonomyMappings, "demo_tax_2", 1, &TaxonomyMappingPayload {
            entity_type: "collection".into(),
            entity_id: "demo_col_cpd_26".into(),
            primary_category: "Teacher CPD".into(),
            additional_categories: vec!["Lesson Plan".into()],
            audience_type: "teacher".into(),
            program_tags: vec!["NISHTHA".into(), "50h CPD".into()],
            learning_outcomes: vec!["CPD-FLN-01".into()],
            organisational_framework: FrameworkRef {
                board: "NCERT".into(), medium: "English".into(), grade: "All".into(), subject: "Pedagogy".into(),
            },
            target_frameworks: vec![
                FrameworkRef { board: "CBSE".into(), medium: "English".into(), grade: "10".into(), subject: "General".into() },
                FrameworkRef { board: "TN_SCERT".into(), medium: "Tamil".into(), grade: "10".into(), subject: "General".into() },
            ],
        })?;
        track("taxonomy_mappings", 2);

        // Phygital DIAL QR Codes
        upsert_json(pool, Table::DialCodes, "demo_dial_1", 1, &DialCodePayload {
            code: "MC-CB10-SCI-4F9A".into(),
            target_entity_type: "collection".into(),
            target_entity_id: "demo_col_sci_10".into(),
            label: "Class 10 Science — Term 1 Course".into(),
            board_code: Some("CBSE".into()), grade: Some("10".into()), subject_code: Some("SCI".into()),
            status: "active".into(), scan_count: 14, last_scanned_at: Some(Utc::now().to_rfc3339()),
        })?;
        upsert_json(pool, Table::DialCodes, "demo_dial_2", 1, &DialCodePayload {
            code: "MC-NC10-MAT-7K3M".into(),
            target_entity_type: "exam_paper".into(),
            target_entity_id: "demo_exam_1".into(),
            label: "Class 10-A CBSE Unit Test 1 (KaTeX)".into(),
            board_code: Some("NCERT".into()), grade: Some("10".into()), subject_code: Some("MATH".into()),
            status: "active".into(), scan_count: 9, last_scanned_at: Some(Utc::now().to_rfc3339()),
        })?;
        track("dial_codes", 2);

        // Organised Collections (Textbook + Trackable Course + Trackable NEP 50h CPD)
        upsert_json(pool, Table::ContentCollections, "demo_col_tb_10", 1, &ContentCollectionPayload {
            title: "NCERT Class 10 Science eTextbook".into(),
            description: "Non-trackable reference textbook linked via DIAL QR.".into(),
            collection_kind: "textbook".into(), is_trackable: false, review_status: "published".into(),
            owner_id: "demo_tch_02".into(), board_code: Some("NCERT".into()), grade_level: Some("10".into()),
            subject_code: Some("SCI".into()), estimated_hours: 20.0,
            nodes: vec![CollectionNode {
                id: "demo_u1".into(), title: "Unit 1: Chemical Substances".into(), node_kind: "unit".into(),
                asset_type: None, asset_id: None, description: None, dial_code: Some("MC-CB10-SCI-4F9A".into()),
                sort_order: 1, children: vec![],
            }],
        })?;
        upsert_json(pool, Table::ContentCollections, "demo_col_sci_10", 1, &ContentCollectionPayload {
            title: "Class 10 Science Term 1 Mastery".into(),
            description: "Trackable cohort course with completion & merit certificates.".into(),
            collection_kind: "course".into(), is_trackable: true, review_status: "published".into(),
            owner_id: "demo_tch_02".into(), board_code: Some("CBSE".into()), grade_level: Some("10".into()),
            subject_code: Some("SCI".into()), estimated_hours: 12.0,
            nodes: vec![CollectionNode {
                id: "demo_u_ohm".into(), title: "Electricity & Ohm's Law".into(), node_kind: "chapter".into(),
                asset_type: Some("test".into()), asset_id: Some("demo_exam_1".into()), description: None,
                dial_code: None, sort_order: 1, children: vec![],
            }],
        })?;
        upsert_json(pool, Table::ContentCollections, "demo_col_cpd_26", 1, &ContentCollectionPayload {
            title: "NEP 2020 Competency Assessment CPD".into(),
            description: "Auto-logs 6 hours into educator_competencies on batch completion.".into(),
            collection_kind: "cpd_training".into(), is_trackable: true, review_status: "published".into(),
            owner_id: "demo_prof_principal".into(), board_code: Some("CBSE".into()), grade_level: Some("All".into()),
            subject_code: Some("CPD".into()), estimated_hours: 6.0,
            nodes: vec![],
        })?;
        track("content_collections", 3);

        // Course Batches (Student Cohort + Teacher CPD Cohort)
        upsert_json(pool, Table::CourseBatches, "demo_bat_sci_10", 1, &CourseBatchPayload {
            collection_id: "demo_col_sci_10".into(),
            name: "10-A Science Term 1 Cohort".into(),
            enrollment_type: "open".into(), status: "open".into(),
            start_date: "2026-06-01".into(), end_date: "2026-12-31".into(),
            mentor_ids: vec!["demo_tch_02".into()], academic_year: "2026-27".into(),
            completion_rule: BatchRule { min_progress_percent: 100.0, min_score_percent: None, auto_issue_credential: true },
            merit_rule: Some(BatchRule { min_progress_percent: 100.0, min_score_percent: Some(75.0), auto_issue_credential: true }),
            learners: vec![
                BatchLearnerProgress { learner_id: "demo_stu_10_01".into(), learner_type: "student".into(), learner_name: "Aarav Sharma".into(), progress_percent: 100.0, best_score_percent: Some(88.0), completed: false, merit_qualified: false, cpd_hours_logged: false, updated_at: None },
                BatchLearnerProgress { learner_id: "demo_stu_10_02".into(), learner_type: "student".into(), learner_name: "Ananya Rao".into(), progress_percent: 100.0, best_score_percent: Some(64.0), completed: false, merit_qualified: false, cpd_hours_logged: false, updated_at: None },
                BatchLearnerProgress { learner_id: "demo_stu_10_03".into(), learner_type: "student".into(), learner_name: "Karthik Gowda".into(), progress_percent: 55.0, best_score_percent: Some(50.0), completed: false, merit_qualified: false, cpd_hours_logged: false, updated_at: None },
            ],
        })?;
        upsert_json(pool, Table::CourseBatches, "demo_bat_cpd_26", 1, &CourseBatchPayload {
            collection_id: "demo_col_cpd_26".into(),
            name: "Faculty NEP 2020 CPD Cohort".into(),
            enrollment_type: "invite_only".into(), status: "open".into(),
            start_date: "2026-07-01".into(), end_date: "2027-03-31".into(),
            mentor_ids: vec!["demo_prof_principal".into()], academic_year: "2026-27".into(),
            completion_rule: BatchRule { min_progress_percent: 100.0, min_score_percent: None, auto_issue_credential: true },
            merit_rule: None,
            learners: vec![
                BatchLearnerProgress { learner_id: "demo_tch_02".into(), learner_type: "teacher".into(), learner_name: "Prof. Rajesh Kulkarni".into(), progress_percent: 100.0, best_score_percent: Some(92.0), completed: false, merit_qualified: false, cpd_hours_logged: false, updated_at: None },
                BatchLearnerProgress { learner_id: "demo_tch_06".into(), learner_type: "teacher".into(), learner_name: "Mr. Vivek Verma".into(), progress_percent: 100.0, best_score_percent: Some(85.0), completed: false, merit_qualified: false, cpd_hours_logged: false, updated_at: None },
            ],
        })?;
        track("course_batches", 2);

        // Cryptographically signed Ed25519 Demo Merit Certificate
        let demo_cred = sign_credential_with_pool(
            pool,
            "MC-MRT-VB10-2026",
            "merit",
            "student",
            "demo_stu_10_01",
            "Aarav Sharma",
            "Vidya Bharati Public School, Mysuru",
            "Class 10 Science Term 1 Mastery",
            "Achieved merit distinction in CBSE competency assessment",
            Some("demo_bat_sci_10".into()),
            Some("demo_col_sci_10".into()),
            Some(88.0),
            None,
        )?;
        upsert_json(pool, Table::IssuedCredentials, "demo_cred_merit_1", 1, &demo_cred)?;
        track("issued_credentials", 1);

        // Manage Learn: Programs, Observation, Project & Survey
        upsert_json(pool, Table::MlPrograms, "demo_mlp_sqaaf", 1, &MlProgramPayload {
            program_code: "SQAAF-2026".into(),
            title: "CBSE SQAAF Pedagogical Excellence".into(),
            description: "Term-long classroom observation & coaching initiative.".into(),
            category: "SQAAF".into(), status: "active".into(),
            start_date: "2026-04-01".into(), end_date: "2027-03-31".into(),
            coordinator_id: Some("demo_prof_principal".into()),
            target_roles: vec!["teacher".into(), "hod".into()],
            tags: vec!["SQAAF".into(), "NEP 2020".into()],
        })?;
        track("ml_programs", 1);

        upsert_json(pool, Table::MlObservationsSurveys, "demo_mlo_obs_1", 1, &MlObservationSurveyPayload {
            entry_kind: "observation".into(),
            program_id: Some("demo_mlp_sqaaf".into()),
            title: "Class 10-A Quadratic Equations Walkthrough".into(),
            form_key: Some("classroom_observation_v1".into()),
            observer_id: Some("demo_prof_principal".into()),
            subject_teacher_id: Some("demo_tch_01".into()),
            subject_teacher_name: Some("Dr. Kavitha Rao".into()),
            class_id: Some("demo_cls_10_a".into()),
            has_rubric: true, rubric_id: None, rubric_score_pct: Some(72.0), rubric_band: Some("Progressing".into()),
            responses: serde_json::json!({ "lesson_objective_clarity": 3, "student_engagement": 4, "inclusive_support": true, "followup_needed": "yes" }),
            flagged_items: vec!["Add bilingual visual scaffold for quadratic roots".into()],
            escalated_capa_id: None, linked_project_id: Some("demo_mlj_1".into()), status: "submitted".into(),
        })?;
        upsert_json(pool, Table::MlObservationsSurveys, "demo_mlo_surv_1", 1, &MlObservationSurveyPayload {
            entry_kind: "survey".into(),
            program_id: Some("demo_mlp_sqaaf".into()),
            title: "Term 1 Parent Pulse Check-in".into(),
            form_key: Some("parent_pulse_survey_v1".into()),
            observer_id: None, subject_teacher_id: None, subject_teacher_name: None, class_id: Some("demo_cls_10_a".into()),
            has_rubric: false, rubric_id: None, rubric_score_pct: None, rubric_band: None,
            responses: serde_json::json!({ "communication_rating": 5, "safety_comfort": 4, "suggestion": "Share weekly DIAL QR sheets before exams." }),
            flagged_items: vec![], escalated_capa_id: None, linked_project_id: None, status: "submitted".into(),
        })?;
        track("ml_observations_surveys", 2);

        upsert_json(pool, Table::MlProjects, "demo_mlj_1", 1, &MlProjectPayload {
            program_id: Some("demo_mlp_sqaaf".into()),
            linked_observation_id: Some("demo_mlo_obs_1".into()),
            linked_capa_id: None,
            title: "Bilingual Math Visual Aid Project".into(),
            objective: "Raise Class 10 quadratic equations mastery above 85%.".into(),
            owner_id: "demo_tch_01".into(), owner_name: Some("Dr. Kavitha Rao".into()),
            status: "in_progress".into(), due_date: Some("2027-01-31".into()),
            tasks: vec![MlProjectTask {
                id: "demo_task_1".into(), title: "Print A4 DIAL QR revision sticker sheet".into(),
                status: "done".into(), due_date: Some("2027-01-10".into()),
                evidence_note: Some("Distributed to Class 10-A".into()), evidence_ref: None,
            }],
        })?;
        track("ml_projects", 1);

        // CoKreat 2-Level Asset Sourcing Review Queue
        upsert_json(pool, Table::SourcingReviews, "demo_rev_1", 1, &SourcingReviewPayload {
            entity_type: "collection".into(), entity_id: "demo_col_sci_10".into(),
            title: "Class 10 Electricity Revision Worksheet".into(), stage: "dept_review".into(),
            contributor_id: "demo_tch_02".into(), contributor_name: "Prof. Rajesh Kulkarni".into(),
            reviewer_id: Some("demo_prof_principal".into()), department: Some("Science".into()),
            history: vec![SourcingReviewNote {
                actor_id: "demo_tch_02".into(), actor_name: "Prof. Rajesh Kulkarni".into(),
                actor_role: "subject_teacher".into(), from_stage: "draft".into(), to_stage: "submitted".into(),
                comment: "Includes KaTeX numericals and bilingual Kannada hints.".into(), at: Utc::now().to_rfc3339(),
            }],
        })?;
        track("sourcing_reviews", 1);

        // Local DPDP-Compliant Telemetry seed events
        let _ = crate::commands::sunbird_cmd::log_telemetry_internal(
            pool,
            "demo_stu_10_01",
            &TelemetryEventInput {
                eid: "ASSESS".into(), module_id: "classroom_wifi".into(),
                object_type: Some("quiz".into()), object_id: Some("demo_exam_1".into()),
                duration_ms: 420_000, edata: serde_json::json!({ "percentage": 88.0, "passed": true }),
            },
        );
        let _ = crate::commands::sunbird_cmd::log_telemetry_internal(
            pool,
            "demo_tch_01",
            &TelemetryEventInput {
                eid: "INTERACT".into(), module_id: "ncert_hub".into(),
                object_type: Some("dial_qr".into()), object_id: Some("MC-CB10-SCI-4F9A".into()),
                duration_ms: 15_000, edata: serde_json::json!({ "action": "sheet_printed" }),
            },
        );
        track("telemetry_events", 2);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::sunbird_cmd::{
        default_chatbot_flows, resolve_dial_code_pool, search_taxonomy_pool,
        verify_credential_by_code_pool, TaxonomySearchFilter,
    };
    use crate::commands::test_ocr_cmd::collect_exam_questions;
    use crate::engines::chatbot_engine::step_flow;
    use crate::engines::completion_engine::evaluate_batch_learner_rule;
    use crate::engines::iso21001_eoms::{compute_educator_cpd_summary, compute_eoms_readiness_score};
    use crate::engines::quml_codec::{export_questions_to_quml, import_questions_from_quml};
    use crate::storage::db::init_pool;
    use crate::storage::migrations::LATEST_SCHEMA_VERSION;
    use crate::storage::repo::{get_json, list_json};
    use uuid::Uuid;

    #[test]
    fn simulate_full_school_workflow_old_and_new() {
        let dir = std::env::temp_dir().join(format!("mcraft_sim_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("tmp dir");
        let db_path = dir.join("school.db");
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string();
        let pool = init_pool(&db_path, key).expect("init SQLCipher vault");

        // 1. Verify schema landed at V21
        {
            let conn = pool.get().expect("conn");
            let ver: i64 = conn
                .query_row("PRAGMA user_version", [], |r| r.get(0))
                .expect("user_version");
            assert_eq!(ver, LATEST_SCHEMA_VERSION);
        }

        // 2. Seed full school (old + new Sunbird ED V21 + ISO 21001 EOMS + KaTeX math)
        let report = seed_full_demo_dataset(&pool, &dir).expect("seed full demo dataset");
        assert!(report.total_rows_seeded >= 80, "expected rich dataset, got {}", report.total_rows_seeded);
        assert!(std::path::Path::new(&report.synthetic_pdf_path).exists());

        // 3. Idempotent re-seed must not duplicate rows
        let _ = seed_full_demo_dataset(&pool, &dir).expect("re-seed idempotent");
        let students = list_json::<StudentPayload>(&pool, Table::Students).expect("students");
        assert_eq!(students.len(), 22);

        // 4. Dual Taxonomy cross-board search (NCERT -> CBSE & KA_KSEAB)
        let cbse_hits = search_taxonomy_pool(
            &pool,
            &TaxonomySearchFilter { board: Some("CBSE".into()), ..Default::default() },
        )
        .expect("cbse search");
        assert!(cbse_hits.len() >= 2);
        let ka_hits = search_taxonomy_pool(
            &pool,
            &TaxonomySearchFilter { board: Some("KA_KSEAB".into()), ..Default::default() },
        )
        .expect("ka search");
        assert_eq!(ka_hits.len(), 1);

        // 5. DIAL QR resolution increments scan_count & logs telemetry
        let before = resolve_dial_code_pool(&pool, "MC-CB10-SCI-4F9A", "demo_stu_10_01")
            .expect("resolve dial")
            .expect("dial exists");
        assert_eq!(before.payload.scan_count, 15);

        // 6. Test Maker -> Classroom Wi-Fi question resolution preserves KaTeX + Numerical + Indic
        let exam = get_json::<TestExamPayload>(&pool, Table::TestsExams, "demo_exam_1")
            .expect("exam")
            .expect("demo_exam_1 missing");
        let wifi_qs = collect_exam_questions(&pool, &exam.payload).expect("collect wifi qs");
        assert_eq!(wifi_qs.len(), 5);
        assert!(wifi_qs.iter().any(|(_, q)| q.stem.contains("$x^2 - 5x + 6 = 0$")));
        assert!(wifi_qs.iter().any(|(_, q)| q.question_type == "numerical" && q.numerical_answer == Some(10.0)));

        // 7. QuML v1.1 round-trip export/import preserves KaTeX & Indic Unicode
        let quml = export_questions_to_quml("sim_set", "Unit Test 1", Some("CBSE"), Some(10), Some("MATH"), &wifi_qs);
        let quml_json = serde_json::to_string(&quml).expect("serialize quml");
        let imported = import_questions_from_quml(&quml_json).expect("import quml");
        assert!(imported.errors.is_empty(), "quml errors: {:?}", imported.errors);
        assert_eq!(imported.valid_questions.len(), 5);

        // 8. Course Batch completion & merit rules (Student + Teacher CPD)
        let batch = get_json::<crate::domain::sunbird::CourseBatchPayload>(&pool, Table::CourseBatches, "demo_bat_sci_10")
            .expect("batch")
            .expect("missing batch");
        let aarav = &batch.payload.learners[0];
        let ananya = &batch.payload.learners[1];
        let karthik = &batch.payload.learners[2];
        assert!(evaluate_batch_learner_rule(aarav.progress_percent, aarav.best_score_percent, 100.0, Some(75.0))); // Merit
        assert!(!evaluate_batch_learner_rule(ananya.progress_percent, ananya.best_score_percent, 100.0, Some(75.0))); // Pass, no merit
        assert!(!evaluate_batch_learner_rule(karthik.progress_percent, karthik.best_score_percent, 100.0, None)); // Incomplete

        // 9. Ed25519 Signed Credential cryptographic verification
        let verified = verify_credential_by_code_pool(&pool, "MC-MRT-VB10-2026").expect("verify cred");
        assert!(verified.valid, "demo merit cert must verify: {:?}", verified);
        assert_eq!(verified.recipient_name.as_deref(), Some("Aarav Sharma"));

        // 10. ISO 21001 EOMS readiness + NEP 2020 CPD teacher ID alignment check
        {
            let conn = pool.get().expect("conn");
            let readiness = compute_eoms_readiness_score(&conn, "2026-27").expect("eoms readiness");
            assert!(readiness.overall_score_pct > 0, "expected positive EOMS readiness score");
            let cpd = compute_educator_cpd_summary(&conn, "2026-27").expect("cpd summary");
            let kavitha = cpd.iter().find(|t| t.teacher_id == "demo_tch_01").expect("Dr. Kavitha Rao matched");
            assert!(kavitha.compliant_50hr, "Dr. Kavitha Rao has 52 CPD hours");
            let rajesh = cpd.iter().find(|t| t.teacher_id == "demo_tch_02").expect("Prof. Rajesh matched");
            assert!(!rajesh.compliant_50hr, "Prof. Rajesh has 44 CPD hours (<50)");
        }

        // 11. Offline Study Bot flow: menu -> quick science quiz -> Ohm -> back
        let flow = default_chatbot_flows()[0].clone();
        let s0 = step_flow(&flow, None, None);
        assert_eq!(s0.node_id, "welcome");
        let s1 = step_flow(&flow, Some("welcome"), Some("science"));
        assert_eq!(s1.node_id, "sci_q1");
        let s2 = step_flow(&flow, Some("sci_q1"), Some("Ohm"));
        assert!(s2.feedback.unwrap_or_default().contains("Correct!"));

        // 12. Clean teardown deletes ONLY demo_* rows and vault/demo/
        let cleared = clear_demo_dataset(&pool, &dir).expect("clear demo");
        assert!(cleared.total_rows_deleted >= 50);
        assert!(!dir.join("vault").join("demo").exists());
        assert!(list_json::<StudentPayload>(&pool, Table::Students).expect("empty").is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
