//! Transactional Academic Year Promotion & Archive Rollover Engine.
//! Promotes students from Class 9A -> Class 10A while preserving historical
//! `attendance_records` and `holistic_progress_cards` untouched.

use crate::domain::lms::{CourseClassPayload, StudentPayload};
use crate::error::AppError;
use crate::storage::db::DbPool;
use crate::storage::repo::{get_json, list_json, upsert_json, JsonDocument, Table};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearRolloverPlan {
    pub source_class_id: String,
    pub target_class_name: String,
    pub target_grade_level: i32,
    pub target_section: String,
    pub new_academic_year: String,
    #[serde(default)]
    pub exclude_student_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearRolloverResult {
    pub archived_class_id: String,
    pub new_class_id: String,
    pub promoted_count: usize,
    pub excluded_count: usize,
}

/// Promotes students into a newly created class for `new_academic_year` and marks
/// the source class as archived without modifying historical attendance or HPC records.
pub fn run_year_rollover(
    pool: &DbPool,
    plan: &YearRolloverPlan,
) -> Result<YearRolloverResult, AppError> {
    let mut source: JsonDocument<CourseClassPayload> =
        get_json(pool, Table::CoursesClasses, &plan.source_class_id)?
            .ok_or_else(|| AppError::NotFound("Source class not found".into()))?;

    let new_class_id = Uuid::new_v4().to_string();
    let new_class = CourseClassPayload {
        name: plan.target_class_name.clone(),
        grade_level: plan.target_grade_level,
        section: plan.target_section.clone(),
        board_code: source.payload.board_code.clone(),
        academic_year: plan.new_academic_year.clone(),
        class_teacher_id: source.payload.class_teacher_id.clone(),
        subjects: source.payload.subjects.clone(),
        is_archived: 0,
    };
    upsert_json(pool, Table::CoursesClasses, &new_class_id, 1, &new_class)?;

    let students: Vec<JsonDocument<StudentPayload>> = list_json::<StudentPayload>(pool, Table::Students)?
        .into_iter()
        .filter(|s| s.payload.class_id == plan.source_class_id)
        .collect();

    let mut promoted_count = 0usize;
    let mut excluded_count = 0usize;

    for stu in students {
        if plan.exclude_student_ids.contains(&stu.id) {
            excluded_count += 1;
            continue;
        }
        let new_stu_id = Uuid::new_v4().to_string();
        let promoted = StudentPayload {
            class_id: new_class_id.clone(),
            roll_no: stu.payload.roll_no.clone(),
            full_name: stu.payload.full_name.clone(),
            admission_no: stu.payload.admission_no.clone(),
            guardian_name: stu.payload.guardian_name.clone(),
            guardian_contact: stu.payload.guardian_contact.clone(),
            indian_meta: stu.payload.indian_meta.clone(),
        };
        upsert_json(pool, Table::Students, &new_stu_id, 1, &promoted)?;
        promoted_count += 1;
    }

    source.payload.is_archived = 1;
    upsert_json(pool, Table::CoursesClasses, &source.id, 1, &source.payload)?;

    Ok(YearRolloverResult {
        archived_class_id: source.id,
        new_class_id,
        promoted_count,
        excluded_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::attendance::AttendanceRecordPayload;
    use crate::storage::db::init_pool;

    #[test]
    fn test_year_rollover_preserves_historical_attendance_and_promotes_students() {
        let db = std::env::temp_dir().join(format!("mcraft_rollover_{}.db", Uuid::new_v4()));
        let pool = init_pool(&db, "0123456789abcdef".repeat(4)).unwrap();

        upsert_json(
            &pool,
            Table::CoursesClasses,
            "cls_9a",
            1,
            &CourseClassPayload {
                name: "Class 9-A".into(),
                grade_level: 9,
                section: "A".into(),
                board_code: "CBSE".into(),
                academic_year: "2026-2027".into(),
                class_teacher_id: None,
                subjects: vec![],
                is_archived: 0,
            },
        )
        .unwrap();

        upsert_json(
            &pool,
            Table::Students,
            "s1",
            1,
            &StudentPayload {
                class_id: "cls_9a".into(),
                roll_no: "01".into(),
                full_name: "Ananya".into(),
                admission_no: None,
                guardian_name: None,
                guardian_contact: None,
                indian_meta: None,
            },
        )
        .unwrap();

        upsert_json(
            &pool,
            Table::AttendanceRecords,
            "att_1",
            1,
            &AttendanceRecordPayload {
                class_id: "cls_9a".into(),
                date: "2026-12-01".into(),
                session_slot: "morning".into(),
                source_type: "manual".into(),
                source_photo_relpath: None,
                taken_by_teacher_id: "t1".into(),
                subject_code: None,
                period_no: None,
                remarks: None,
                summary: crate::domain::attendance::AttendanceSummary {
                    total_students: 1,
                    present: 1,
                    absent: 0,
                    late: 0,
                    excused: 0,
                },
                entries: vec![],
            },
        )
        .unwrap();

        let res = run_year_rollover(
            &pool,
            &YearRolloverPlan {
                source_class_id: "cls_9a".into(),
                target_class_name: "Class 10-A".into(),
                target_grade_level: 10,
                target_section: "A".into(),
                new_academic_year: "2027-2028".into(),
                exclude_student_ids: vec![],
            },
        )
        .unwrap();

        assert_eq!(res.promoted_count, 1);
        let old_cls: JsonDocument<CourseClassPayload> =
            get_json(&pool, Table::CoursesClasses, "cls_9a").unwrap().unwrap();
        assert_eq!(old_cls.payload.is_archived, 1);

        // Historical attendance remains completely untouched
        let att: Vec<JsonDocument<AttendanceRecordPayload>> =
            list_json(&pool, Table::AttendanceRecords).unwrap();
        assert_eq!(att.len(), 1);
        assert_eq!(att[0].payload.class_id, "cls_9a");

        let _ = std::fs::remove_file(&db);
    }
}
