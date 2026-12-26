//! Full-Stack Rust E2E Integration Test Suite for MCraft (Vidya Bharati Public School, Mysuru).

use mcraft_lib::domain::lms::{CourseClassPayload, GradebookEntryPayload, StudentPayload};
use mcraft_lib::domain::test_exam::{QuestionPayload, QuizRuntimeConfig};
use mcraft_lib::engines::classroom_lan_server::{authorize_student_request, build_http_response};
use mcraft_lib::engines::completion_engine::{evaluate_module_access, ActivityCompletionPayload, UnlockRule};
use mcraft_lib::engines::demo_seeder::{clear_demo_dataset, seed_full_demo_dataset};
use mcraft_lib::engines::gradebook_engine::{compute_class_gradebook, GradebookCategoryPayload};
use mcraft_lib::engines::indic_proofread::repair_text_stateless;
use mcraft_lib::engines::moodle_interop::{
    assign_peer_reviewers, export_moodle_xml, parse_gift_format, parse_moodle_xml,
    score_cloze_answer, score_matching_pairs, score_numerical_answer,
};
use mcraft_lib::engines::ollama_provider::validate_loopback_endpoint;
use mcraft_lib::engines::question_parser::{parse_bulk_questions_text, BulkImportDefaults};
use mcraft_lib::engines::quiz_engine::{build_quiz_session, score_quiz_attempt, QuizAnswerSubmission};
use mcraft_lib::engines::rubric_engine::{score_rubric_selection, RubricPayload};
use mcraft_lib::engines::school_backup::{
    build_dpdp_student_export, compute_sha256_hex, dpdp_anonymize_student_pii,
    verify_backup_integrity,
};
use mcraft_lib::engines::scorm_h5p_runtime::{
    build_open_badge_v3_assertion, normalize_scorm_cmi, safe_package_join,
};
use mcraft_lib::engines::standalone_quiz_html::compile_standalone_quiz_html;
use mcraft_lib::engines::year_rollover::{run_year_rollover, YearRolloverPlan};
use mcraft_lib::storage::db::{init_pool, DbPool};
use mcraft_lib::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use uuid::Uuid;

fn fresh_vault() -> (PathBuf, PathBuf, DbPool) {
    let dir = std::env::temp_dir().join(format!("mcraft_e2e_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("vault.db");
    let pool = init_pool(&db, "0123456789abcdef".repeat(4)).unwrap();
    (dir, db, pool)
}

#[test]
fn e2e_01_demo_seeder_idempotency_and_cleanup() {
    let (dir, _, pool) = fresh_vault();

    // Insert a real (non-demo) class that clear_demo_dataset must NEVER delete
    upsert_json(
        &pool,
        Table::CoursesClasses,
        "real_cls_1",
        1,
        &CourseClassPayload {
            name: "Real Class".into(),
            grade_level: 8,
            section: "B".into(),
            board_code: "CBSE".into(),
            academic_year: "2026-2027".into(),
            class_teacher_id: None,
            subjects: vec![],
            is_archived: 0,
        },
    )
    .unwrap();

    let r1 = seed_full_demo_dataset(&pool, &dir).unwrap();
    let r2 = seed_full_demo_dataset(&pool, &dir).unwrap();
    assert_eq!(r1.total_rows_seeded, r2.total_rows_seeded);
    assert!(Path::new(&r1.synthetic_pdf_path).exists());

    let classes_before = list_json::<CourseClassPayload>(&pool, Table::CoursesClasses).unwrap();
    assert_eq!(classes_before.len(), 4); // 1 real + 3 demo

    let cleared = clear_demo_dataset(&pool, &dir).unwrap();
    assert!(cleared.total_rows_deleted >= 50);

    let classes_after = list_json::<CourseClassPayload>(&pool, Table::CoursesClasses).unwrap();
    assert_eq!(classes_after.len(), 1);
    assert_eq!(classes_after[0].id, "real_cls_1");
    assert!(!Path::new(&r1.synthetic_pdf_path).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_02_gradebook_cbse_80_20_and_70_30_from_demo_data() {
    let (dir, _, pool) = fresh_vault();
    seed_full_demo_dataset(&pool, &dir).unwrap();

    // CBSE 10-A Best 2 of 3 Periodic Tests
    let cats10: Vec<GradebookCategoryPayload> =
        list_json::<GradebookCategoryPayload>(&pool, Table::GradebookCategories)
            .unwrap()
            .into_iter()
            .map(|d| d.payload)
            .filter(|c| c.class_id == "demo_cls_10_a" && c.subject_code == "MATH")
            .collect();
    let entries: Vec<GradebookEntryPayload> =
        list_json::<GradebookEntryPayload>(&pool, Table::GradebookEntries)
            .unwrap()
            .into_iter()
            .map(|d| d.payload)
            .collect();
    let stu10: Vec<(String, StudentPayload)> =
        list_json::<StudentPayload>(&pool, Table::Students)
            .unwrap()
            .into_iter()
            .filter(|s| s.payload.class_id == "demo_cls_10_a")
            .map(|s| (s.id, s.payload))
            .collect();
    let m10 = compute_class_gradebook("demo_cls_10_a", "MATH", "2026-2027", &cats10, &entries, &stu10);
    let aarav = m10.rows.iter().find(|r| r.student_id == "demo_stu_10_01").unwrap();
    let pt = aarav.category_scores.iter().find(|c| c.category_code == "periodic_test").unwrap();
    assert_eq!(pt.weighted_score, 4.25);

    // CBSE 12 Physics separate Theory/Practical pass failure
    let cats12: Vec<GradebookCategoryPayload> =
        list_json::<GradebookCategoryPayload>(&pool, Table::GradebookCategories)
            .unwrap()
            .into_iter()
            .map(|d| d.payload)
            .filter(|c| c.class_id == "demo_cls_12_sci" && c.subject_code == "PHY")
            .collect();
    let stu12: Vec<(String, StudentPayload)> =
        list_json::<StudentPayload>(&pool, Table::Students)
            .unwrap()
            .into_iter()
            .filter(|s| s.payload.class_id == "demo_cls_12_sci")
            .map(|s| (s.id, s.payload))
            .collect();
    let m12 = compute_class_gradebook("demo_cls_12_sci", "PHY", "2026-2027", &cats12, &entries, &stu12);
    let diya = m12.rows.iter().find(|r| r.student_id == "demo_stu_12_01").unwrap();
    assert_eq!(diya.total_weighted_pct, 48.0);
    assert!(!diya.passed);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_03_rubrics_completion_parser_moodle_quiz_and_html() {
    let (dir, _, pool) = fresh_vault();
    seed_full_demo_dataset(&pool, &dir).unwrap();

    // Rubric scoring
    let rub: JsonDocument<RubricPayload> =
        get_json(&pool, Table::Rubrics, "demo_rub_sci1001").unwrap().unwrap();
    let mut sel = HashMap::new();
    sel.insert("Diagram Clarity".into(), 2); // 4.0 / 4.0
    let rs = score_rubric_selection(&rub.payload, &sel);
    assert_eq!(rs.nep_proficiency_band, "Proficient");

    // Conditional unlock
    let rule = UnlockRule {
        unlock_after_date: None,
        require_module_id: Some("demo_mod_1".into()),
        min_score_pct: Some(60.0),
    };
    let comps: Vec<ActivityCompletionPayload> =
        list_json::<ActivityCompletionPayload>(&pool, Table::ActivityCompletions)
            .unwrap()
            .into_iter()
            .map(|d| d.payload)
            .collect();
    assert!(evaluate_module_access(&rule, &comps, "2026-12-22").unlocked);

    // Bulk parser + Quiz partial credit + Standalone HTML escaping
    let bulk = parse_bulk_questions_text(
        "1. Select primes:\n• 2 *\n• 3 *\n• 4\n• 5 *\n",
        &BulkImportDefaults::default(),
    );
    assert_eq!(bulk.parsed.len(), 1);
    assert_eq!(bulk.parsed[0].question_type, "mcq_multi");

    let qs = vec![("q1".to_string(), bulk.parsed[0].clone())];
    let sess = build_quiz_session("t1", "Quiz", &qs, &QuizRuntimeConfig::default(), 42);
    let graded = score_quiz_attempt(
        &sess,
        &[QuizAnswerSubmission {
            question_id: "q1".into(),
            selected_indices: vec![0, 1],
        }],
    );
    assert_eq!(graded.percentage, 67.0);

    let html = compile_standalone_quiz_html("Test </script>", "SCI", "2026-12-22", &qs, &QuizRuntimeConfig::default());
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(!html.contains("Test </script>"));

    // Moodle XML + GIFT + Cloze/Numerical/Matching
    let q_docs: Vec<QuestionPayload> = list_json::<QuestionPayload>(&pool, Table::Questions)
        .unwrap()
        .into_iter()
        .map(|d| d.payload)
        .collect();
    let xml = export_moodle_xml(&q_docs);
    let reparsed = parse_moodle_xml(&xml).unwrap();
    assert_eq!(reparsed.len(), q_docs.len());

    let gift = parse_gift_format("g? {#9.8:0.1}").unwrap();
    assert_eq!(gift.len(), 1);
    assert!(score_numerical_answer(9.85, 9.8, 0.1));
    assert!(score_cloze_answer("  ohm   ", "Ohm|Ω"));
    assert_eq!(score_matching_pairs(&[("A".into(), "1".into())], &[("A".into(), "1".into())]), 1.0);

    // Peer reviewer non-self allocation
    let stu_ids: Vec<String> = (0..10).map(|i| format!("s{i}")).collect();
    let pairs = assign_peer_reviewers(&stu_ids, 2);
    assert_eq!(pairs.len(), 20);
    assert!(pairs.iter().all(|p| p.author_id != p.reviewer_id));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn e2e_04_lan_security_rollover_scorm_dpdp_indic_and_ollama() {
    let (dir, _, pool) = fresh_vault();
    seed_full_demo_dataset(&pool, &dir).unwrap();

    // Indic proofread sanity
    let fixed = repair_text_stateless("ಭಾμಾವಿಜ್ಞಾನ");
    assert!(!fixed.is_empty());

    // Classroom LAN security
    assert_eq!(authorize_student_request("111111", "222222", None, None).unwrap_err().0, 401);
    assert_eq!(
        authorize_student_request("111111", "111111", Some("s1"), Some("s2")).unwrap_err().0,
        403
    );
    assert!(build_http_response(200, "OK", "text/plain", "ok").contains("Cache-Control: no-store"));

    // Year rollover
    let roll = run_year_rollover(
        &pool,
        &YearRolloverPlan {
            source_class_id: "demo_cls_10_a".into(),
            target_class_name: "Class 11-A".into(),
            target_grade_level: 11,
            target_section: "A".into(),
            new_academic_year: "2027-2028".into(),
            exclude_student_ids: vec![],
        },
    )
    .unwrap();
    assert_eq!(roll.promoted_count, 10);

    // SCORM zip-slip & Open Badges v3
    assert!(safe_package_join(Path::new("/tmp"), "../evil.txt").is_err());
    let mut cmi = HashMap::new();
    cmi.insert("cmi.core.lesson_status".into(), "passed".into());
    cmi.insert("cmi.core.score.raw".into(), "88".into());
    assert_eq!(normalize_scorm_cmi(&cmi).raw_score, Some(88.0));
    let badge = build_open_badge_v3_assertion("b1", "Gold", "Top 10%", "Aarav", "VBPS");
    assert_eq!(badge["type"][1], "OpenBadgeCredential");

    // Backup SHA-256 + DPDP export/erasure
    let digest = compute_sha256_hex(b"snapshot");
    assert!(verify_backup_integrity(b"snapshot", &digest));
    let exp = build_dpdp_student_export(&pool, "demo_stu_10_01").unwrap();
    assert_eq!(exp["full_name"], "Aarav Sharma");
    dpdp_anonymize_student_pii(&pool, "demo_stu_10_01", "E2E test erasure").unwrap();
    let erased = get_json::<StudentPayload>(&pool, Table::Students, "demo_stu_10_01").unwrap().unwrap();
    assert!(erased.payload.full_name.starts_with("ERASED-"));

    // Ollama loopback-only guard
    assert!(validate_loopback_endpoint("http://127.0.0.1:11434").is_ok());
    assert!(validate_loopback_endpoint("https://remote.example.com").is_err());

    let _ = std::fs::remove_dir_all(&dir);
}
