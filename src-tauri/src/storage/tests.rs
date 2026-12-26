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
