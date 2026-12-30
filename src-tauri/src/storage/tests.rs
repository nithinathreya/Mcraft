use crate::storage::db::{hot_backup, init_pool};
use crate::storage::repo::{index_fts, search_fts, upsert_json, Table};
use serde_json::json;
use std::path::PathBuf;
use uuid::Uuid;

fn temp_db_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mcraft_test_{}_{}.db", name, Uuid::new_v4()))
}

const TEST_KEY: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const WRONG_KEY: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

#[test]
fn test_sqlcipher_rejects_wrong_key() {
    let db_path = temp_db_path("sqlcipher");
    {
        let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init with valid key");
        upsert_json(
            &pool,
            Table::CoursesClasses,
            "cls_10_a",
            1,
            &json!({
                "grade_level": 10,
                "section": "A",
                "board_code": "CBSE",
                "academic_year": "2026-27"
            }),
        )
        .expect("insert class");
    }
    let wrong_res = init_pool(&db_path, WRONG_KEY.to_string());
    assert!(wrong_res.is_err(), "Wrong SQLCipher key must fail");
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_json_valid_check_constraint() {
    let db_path = temp_db_path("json_valid");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");
    let conn = pool.get().expect("conn");
    let res = conn.execute(
        "INSERT INTO courses_classes (id, schema_version, payload, created_at, updated_at)
         VALUES ('bad1', 1, '{bad_json', '2026-12-16', '2026-12-16')",
        [],
    );
    assert!(res.is_err(), "Malformed JSON must be rejected by CHECK(json_valid(payload))");
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_generated_columns_and_indexes() {
    let db_path = temp_db_path("gen_cols");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");
    upsert_json(
        &pool,
        Table::CoursesClasses,
        "cls_10_a",
        1,
        &json!({
            "grade_level": 10,
            "section": "A",
            "board_code": "CBSE",
            "academic_year": "2026-27",
            "is_archived": 0
        }),
    )
    .expect("upsert");

    let conn = pool.get().expect("conn");
    let (grade, section): (i64, String) = conn
        .query_row(
            "SELECT grade_level, section FROM courses_classes WHERE id = 'cls_10_a'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("select generated cols");
    assert_eq!(grade, 10);
    assert_eq!(section, "A");

    let plan: String = conn
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM courses_classes WHERE academic_year = '2026-27' AND board_code = 'CBSE' AND grade_level = 10 AND is_archived = 0",
            [],
            |r| r.get(3),
        )
        .expect("explain");
    assert!(plan.contains("idx_classes_lookup"), "Expected idx_classes_lookup, got: {plan}");
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_attendance_upsert_and_75pct_alert() {
    let db_path = temp_db_path("attendance_alert");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");

    upsert_json(
        &pool,
        Table::Students,
        "stu_a",
        1,
        &json!({"class_id": "cls_10_a", "roll_no": "01", "full_name": "Aarav Sharma"}),
    )
    .unwrap();
    upsert_json(
        &pool,
        Table::Students,
        "stu_b",
        1,
        &json!({"class_id": "cls_10_a", "roll_no": "02", "full_name": "Bhavna Rao"}),
    )
    .unwrap();

    for (day_idx, b_status) in [(1, "present"), (2, "present"), (3, "absent"), (4, "absent")] {
        let date = format!("2026-12-0{day_idx}");
        let rec_id = format!("att_{date}");
        upsert_json(
            &pool,
            Table::AttendanceRecords,
            &rec_id,
            1,
            &json!({
                "class_id": "cls_10_a",
                "date": date,
                "session_slot": "morning",
                "source_type": "photo_ocr",
                "taken_by_teacher_id": "tch_001",
                "entries": [
                    {"student_id": "stu_a", "status": "present"},
                    {"student_id": "stu_b", "status": b_status}
                ]
            }),
        )
        .unwrap();
    }

    let conn = pool.get().unwrap();
    let mut stmt = conn
        .prepare(
            "SELECT
                json_extract(e.value, '$.student_id') AS student_id,
                ROUND(100.0 * SUM(CASE WHEN json_extract(e.value, '$.status') IN ('present', 'late') THEN 1 ELSE 0 END) / COUNT(*), 2) AS pct
             FROM attendance_records ar,
                  json_each(ar.payload, '$.entries') AS e
             WHERE ar.class_id = 'cls_10_a'
             GROUP BY student_id
             HAVING pct < 75.0",
        )
        .unwrap();

    let flagged: Vec<(String, f64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();

    assert_eq!(flagged.len(), 1);
    assert_eq!(flagged[0].0, "stu_b");
    assert!((flagged[0].1 - 50.0).abs() < 0.01);
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_fts5_multilingual_indic_search() {
    let db_path = temp_db_path("fts5_indic");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");

    index_fts(
        &pool,
        "study_plan",
        "sp_multi_01",
        "Quadratic Equations द्विघात समीकरण ವರ್ಗ ಸಮೀಕರಣ",
        "NCERT Chapter 4 algebra lessons in English, हिन्दी, and ಕನ್ನಡ",
        "math,cbse,ncert",
    )
    .expect("index fts");

    assert_eq!(search_fts(&pool, "Quadratic", 10).unwrap()[0].entity_id, "sp_multi_01");
    assert_eq!(search_fts(&pool, "समीकरण", 10).unwrap()[0].entity_id, "sp_multi_01");
    assert_eq!(search_fts(&pool, "ಸಮೀಕರಣ", 10).unwrap()[0].entity_id, "sp_multi_01");
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_vacuum_into_hot_backup() {
    let db_path = temp_db_path("backup_src");
    let backup_path = temp_db_path("backup_dst");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");

    upsert_json(
        &pool,
        Table::Teachers,
        "tch_1",
        1,
        &json!({"employee_code": "EMP01", "full_name": "Meera Nair", "is_active": 1}),
    )
    .unwrap();

    // Keep an active read connection open while running VACUUM INTO
    let _reader = pool.get().unwrap();
    hot_backup(&pool, &backup_path).expect("hot backup");

    let backup_pool = init_pool(&backup_path, TEST_KEY.to_string()).expect("open backup");
    let conn = backup_pool.get().unwrap();
    let count: i64 = conn
        .query_row("SELECT count(*) FROM teachers", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);

    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(&backup_path);
}

#[test]
fn test_v21_sunbird_migration_taxonomy_and_telemetry_pruning() {
    use crate::commands::sunbird_cmd::{
        log_telemetry_internal, prune_telemetry_events_pool, pseudonymize_actor,
        search_taxonomy_pool, TaxonomySearchFilter,
    };
    use crate::domain::sunbird::{FrameworkRef, TaxonomyMappingPayload, TelemetryEventInput};
    use crate::storage::migrations::LATEST_SCHEMA_VERSION;

    let db_path = temp_db_path("v21_sunbird");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");
    let conn = pool.get().expect("conn");
    let ver: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .expect("user_version");
    assert_eq!(ver, LATEST_SCHEMA_VERSION);
    assert_eq!(ver, 21);
    drop(conn);

    // Dual-framework cross-board search (NCERT book tagged to CBSE + KA_KSEAB)
    let mapping = TaxonomyMappingPayload {
        entity_type: "ncert_book".into(),
        entity_id: "ncert_sci_10".into(),
        primary_category: "eTextbook".into(),
        additional_categories: vec!["Revision Guide".into()],
        audience_type: "student".into(),
        program_tags: vec!["Board Exam 2027".into()],
        learning_outcomes: vec!["SC1001".into()],
        organisational_framework: FrameworkRef {
            board: "NCERT".into(),
            medium: "English".into(),
            grade: "10".into(),
            subject: "Science".into(),
        },
        target_frameworks: vec![
            FrameworkRef {
                board: "CBSE".into(),
                medium: "English".into(),
                grade: "10".into(),
                subject: "Science".into(),
            },
            FrameworkRef {
                board: "KA_KSEAB".into(),
                medium: "Kannada".into(),
                grade: "10".into(),
                subject: "Science".into(),
            },
        ],
    };
    upsert_json(&pool, Table::TaxonomyMappings, "tax_1", 1, &mapping).expect("save taxonomy");

    let hits_cbse = search_taxonomy_pool(
        &pool,
        &TaxonomySearchFilter {
            board: Some("CBSE".into()),
            ..Default::default()
        },
    )
    .expect("search cbse");
    assert_eq!(hits_cbse.len(), 1);
    let hits_ka = search_taxonomy_pool(
        &pool,
        &TaxonomySearchFilter {
            board: Some("KA_KSEAB".into()),
            ..Default::default()
        },
    )
    .expect("search ka");
    assert_eq!(hits_ka.len(), 1);

    // Telemetry pseudonymization & retention pruning
    let h1 = pseudonymize_actor("salt_a", "teacher_42");
    let h2 = pseudonymize_actor("salt_b", "teacher_42");
    assert_ne!(h1, h2);
    assert!(!h1.contains("teacher_42"));

    log_telemetry_internal(
        &pool,
        "teacher_42",
        &TelemetryEventInput {
            eid: "ASSESS".into(),
            module_id: "tests".into(),
            object_type: Some("quiz".into()),
            object_id: Some("q1".into()),
            duration_ms: 1200,
            edata: json!({ "score": 80 }),
        },
    )
    .expect("log telemetry");
    // Insert one expired row (400 days old)
    let conn = pool.get().expect("conn");
    let old_ts = chrono::Utc::now().timestamp_millis() - (400_i64 * 86_400_000);
    conn.execute(
        "INSERT INTO telemetry_events (id, eid, actor_hash, module_id, duration_ms, edata_json, ets)
         VALUES ('old_1', 'START', ?1, 'dashboard', 0, '{}', ?2)",
        rusqlite::params![h1, old_ts],
    )
    .expect("insert old");
    drop(conn);

    let pruned = prune_telemetry_events_pool(&pool, 180).expect("prune");
    assert_eq!(pruned, 1);
    let conn = pool.get().expect("conn");
    let remaining: i64 = conn
        .query_row("SELECT COUNT(*) FROM telemetry_events", [], |r| r.get(0))
        .expect("count");
    assert_eq!(remaining, 1);
    let _ = std::fs::remove_file(&db_path);
}

#[test]
fn test_delete_test_exam_and_question_cascades_in_db() {
    use crate::domain::sunbird::{
        DialCodePayload, FrameworkRef, SourcingReviewPayload, TaxonomyMappingPayload,
    };
    use crate::domain::test_exam::{
        QuestionPayload, QuizRuntimeConfig, TestExamPayload, TestSection, TestSubmissionPayload,
    };
    use crate::storage::repo::{delete_by_id, get_json, upsert_json, Table};

    let db_path = temp_db_path("cascade");
    let pool = init_pool(&db_path, TEST_KEY.to_string()).expect("init pool");

    // Seed two questions and one class-scoped exam referencing both
    for qid in ["q_keep", "q_del"] {
        upsert_json(
            &pool,
            Table::Questions,
            qid,
            1,
            &QuestionPayload {
                grade_level: 10,
                subject_code: "MATH".into(),
                question_type: "mcq_single".into(),
                difficulty: "medium".into(),
                blooms_level: "apply".into(),
                language_code: "en".into(),
                ncert_chapter_id: None,
                marks: 2.0,
                stem: format!("Stem {qid}"),
                options: vec!["A".into(), "B".into()],
                answer_key: "A".into(),
                rubric_keywords: vec![],
                version: 1,
                status: "ready".into(),
                parent_question_id: None,
                correct_option_indices: vec![0],
                code_block: None,
                code_language: None,
                explanation: None,
                image_relpath: None,
                bank_id: None,
                category_id: None,
                tags: vec![],
                ncert_lo_code: None,
                secondary_language_code: None,
                secondary_stem: None,
                secondary_options: vec![],
                numerical_answer: None,
                numerical_tolerance: None,
                matching_pairs: vec![],
                diagram: None,
                solution_diagram: None,
            },
        )
        .expect("insert q");
    }

    upsert_json(
        &pool,
        Table::TestsExams,
        "exam_c1",
        1,
        &TestExamPayload {
            title: "Class 10-A Unit Test".into(),
            class_id: "cls_10a".into(),
            subject_code: "MATH".into(),
            exam_date: "2026-12-30".into(),
            duration_minutes: 45,
            max_marks: 4.0,
            status: "draft".into(),
            instructions: vec![],
            sections: vec![TestSection {
                name: "Section A".into(),
                description: "Questions".into(),
                question_ids: vec!["q_keep".into(), "q_del".into()],
            }],
            quiz_config: QuizRuntimeConfig::default(),
        },
    )
    .expect("insert exam");

    // Seed dependent rows for exam_c1
    upsert_json(
        &pool,
        Table::TestSubmissions,
        "sub_1",
        1,
        &TestSubmissionPayload {
            test_id: "exam_c1".into(),
            student_id: "stu_1".into(),
            source_pdf_path: String::new(),
            ocr_languages: vec!["eng".into()],
            review_status: "graded".into(),
            answers: vec![],
            total_score: 2.0,
            max_score: 4.0,
            graded_by: "teacher".into(),
            graded_at: None,
            workflow: None,
            page_markups: vec![],
            ocr_engine_used: None,
            detected_scripts: vec![],
        },
    )
    .expect("insert sub");

    upsert_json(
        &pool,
        Table::DialCodes,
        "dial_exam",
        1,
        &DialCodePayload {
            code: "MC-CB10-MAT-9K2P".into(),
            target_entity_type: "test_exam".into(),
            target_entity_id: "exam_c1".into(),
            label: "Class 10-A Unit Test".into(),
            board_code: Some("CBSE".into()),
            grade: Some("10".into()),
            subject_code: Some("MATH".into()),
            status: "active".into(),
            scan_count: 0,
            last_scanned_at: None,
        },
    )
    .expect("insert dial");

    upsert_json(
        &pool,
        Table::TaxonomyMappings,
        "tax_exam",
        1,
        &TaxonomyMappingPayload {
            entity_type: "test_exam".into(),
            entity_id: "exam_c1".into(),
            primary_category: "Question Set".into(),
            additional_categories: vec![],
            audience_type: "student".into(),
            program_tags: vec![],
            learning_outcomes: vec![],
            organisational_framework: FrameworkRef {
                board: "CBSE".into(),
                medium: "English".into(),
                grade: "10".into(),
                subject: "MATH".into(),
            },
            target_frameworks: vec![],
        },
    )
    .expect("insert tax");

    upsert_json(
        &pool,
        Table::SourcingReviews,
        "rev_exam",
        1,
        &SourcingReviewPayload {
            entity_type: "test_exam".into(),
            entity_id: "exam_c1".into(),
            title: "Class 10-A Unit Test".into(),
            stage: "submitted".into(),
            contributor_id: "t1".into(),
            contributor_name: "Teacher".into(),
            reviewer_id: None,
            department: Some("MATH".into()),
            history: vec![],
        },
    )
    .expect("insert review");

    // 1. Delete question q_del and confirm exam_c1 sections are scrubbed
    assert!(delete_by_id(&pool, Table::Questions, "q_del").expect("del q"));
    let updated_exam: TestExamPayload = get_json(&pool, Table::TestsExams, "exam_c1")
        .expect("get exam")
        .expect("exam exists")
        .payload;
    assert_eq!(updated_exam.sections[0].question_ids, vec!["q_keep".to_string()]);
    assert!(get_json::<QuestionPayload>(&pool, Table::Questions, "q_del").expect("get").is_none());

    // 2. Delete exam_c1 and confirm all dependent rows are removed from DB
    assert!(delete_by_id(&pool, Table::TestsExams, "exam_c1").expect("del exam"));
    assert!(get_json::<TestExamPayload>(&pool, Table::TestsExams, "exam_c1").expect("get").is_none());
    assert!(get_json::<TestSubmissionPayload>(&pool, Table::TestSubmissions, "sub_1").expect("get").is_none());
    assert!(get_json::<DialCodePayload>(&pool, Table::DialCodes, "dial_exam").expect("get").is_none());
    assert!(get_json::<TaxonomyMappingPayload>(&pool, Table::TaxonomyMappings, "tax_exam").expect("get").is_none());
    assert!(get_json::<SourcingReviewPayload>(&pool, Table::SourcingReviews, "rev_exam").expect("get").is_none());

    // q_keep must remain untouched in questions table
    assert!(get_json::<QuestionPayload>(&pool, Table::Questions, "q_keep").expect("get").is_some());

    let _ = std::fs::remove_file(&db_path);
}
