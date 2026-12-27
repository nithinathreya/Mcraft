//! Milestone 2 Moodle 5.0 Parity Commands:
//! - Cross-course Shared Question Banks & Nested Categories
//! - Moodle XML & GIFT Import/Export
//! - Peer Assessment Workshop (round-robin allocator & rubric scoring)

use crate::domain::test_exam::QuestionPayload;
use crate::engines::moodle_interop::{
    assign_peer_reviewers, export_moodle_xml, parse_gift_format, parse_moodle_xml,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, index_fts, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionBankPayload {
    pub name: String,
    pub subject_code: String,
    pub grade_level: i32,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub is_shared: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionCategoryPayload {
    pub bank_id: String,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerReviewPayload {
    pub assignment_id: String,
    pub author_id: String,
    pub reviewer_id: String,
    pub status: String, // "assigned" | "submitted" | "moderated"
    #[serde(default)]
    pub score: Option<f64>,
    #[serde(default)]
    pub max_score: Option<f64>,
    #[serde(default)]
    pub feedback: String,
    #[serde(default)]
    pub submitted_at: Option<String>,
}

#[tauri::command]
pub fn upsert_question_bank(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: QuestionBankPayload,
) -> Result<JsonDocument<QuestionBankPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::QuestionBanks, &doc_id, 1, &payload)?;
        get_json(pool, Table::QuestionBanks, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Question bank not found".into()))
    })
}

#[tauri::command]
pub fn list_question_banks(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<QuestionBankPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::QuestionBanks))
}

pub(crate) fn upsert_question_category_lan_core(state: &AppState, id: Option<String>, payload: QuestionCategoryPayload) -> Result<JsonDocument<QuestionCategoryPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::QuestionCategories, &doc_id, 1, &payload)?;
        get_json(pool, Table::QuestionCategories, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Question category not found".into()))
    })
}

#[tauri::command]
pub fn upsert_question_category(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: QuestionCategoryPayload,
) -> Result<JsonDocument<QuestionCategoryPayload>, AppError> {
    crate::commands::moodle_m2_cmd::upsert_question_category_lan_core(&state, id, payload)
}

#[tauri::command]
pub fn list_question_categories(
    state: State<'_, AppState>,
    bank_id: Option<String>,
) -> Result<Vec<JsonDocument<QuestionCategoryPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<QuestionCategoryPayload>> =
            list_json(pool, Table::QuestionCategories)?;
        if let Some(bid) = bank_id.filter(|s| !s.is_empty()) {
            all.retain(|d| d.payload.bank_id == bid);
        }
        all.truncate(200);
        Ok(all)
    })
}

pub(crate) fn search_shared_questions_lan_core(state: &AppState, query: String, bank_id: Option<String>, category_id: Option<String>, tag: Option<String>) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    let q_lower = query.trim().to_lowercase();
    let tag_lower = tag.map(|t| t.trim().to_lowercase()).filter(|s| !s.is_empty());

    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        all.retain(|doc| {
            let p = &doc.payload;
            if let Some(bid) = bank_id.as_deref().filter(|s| !s.is_empty()) {
                if p.bank_id.as_deref() != Some(bid) {
                    return false;
                }
            }
            if let Some(cid) = category_id.as_deref().filter(|s| !s.is_empty()) {
                if p.category_id.as_deref() != Some(cid) {
                    return false;
                }
            }
            if let Some(t) = tag_lower.as_deref() {
                if !p.tags.iter().any(|x| x.to_lowercase() == t) {
                    return false;
                }
            }
            if !q_lower.is_empty() {
                let in_stem = p.stem.to_lowercase().contains(&q_lower);
                let in_sec = p
                    .secondary_stem
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(&q_lower))
                    .unwrap_or(false);
                let in_opts = p.options.iter().any(|o| o.to_lowercase().contains(&q_lower));
                if !in_stem && !in_sec && !in_opts {
                    return false;
                }
            }
            true
        });
        all.truncate(200);
        Ok(all)
    })
}

#[tauri::command]
pub fn search_shared_questions(
    state: State<'_, AppState>,
    query: String,
    bank_id: Option<String>,
    category_id: Option<String>,
    tag: Option<String>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    crate::commands::moodle_m2_cmd::search_shared_questions_lan_core(&state, query, bank_id, category_id, tag)
}

fn save_imported_questions(
    pool: &crate::storage::db::DbPool,
    mut items: Vec<QuestionPayload>,
    bank_id: Option<&str>,
    category_id: Option<&str>,
    subject_code: Option<&str>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    let mut created = Vec::with_capacity(items.len());
    for payload in items.drain(..) {
        let mut p = payload;
        if let Some(bid) = bank_id.filter(|s| !s.is_empty()) {
            p.bank_id = Some(bid.to_string());
        }
        if let Some(cid) = category_id.filter(|s| !s.is_empty()) {
            p.category_id = Some(cid.to_string());
        }
        if let Some(sc) = subject_code.filter(|s| !s.is_empty()) {
            p.subject_code = sc.to_string();
        }
        let doc_id = Uuid::new_v4().to_string();
        upsert_json(pool, Table::Questions, &doc_id, 1, &p)?;
        index_fts(
            pool,
            "question",
            &doc_id,
            &format!("{} ({})", p.subject_code, p.question_type),
            &p.stem,
            &p.blooms_level,
        )?;
        if let Some(doc) = get_json(pool, Table::Questions, &doc_id)? {
            created.push(doc);
        }
    }
    Ok(created)
}

pub(crate) fn import_moodle_xml_questions_lan_core(state: &AppState, xml_text: String, bank_id: Option<String>, category_id: Option<String>, subject_code: Option<String>) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    let items = parse_moodle_xml(&xml_text)?;
    state.with_pool(|pool| {
        save_imported_questions(
            pool,
            items,
            bank_id.as_deref(),
            category_id.as_deref(),
            subject_code.as_deref(),
        )
    })
}

#[tauri::command]
pub fn import_moodle_xml_questions(
    state: State<'_, AppState>,
    xml_text: String,
    bank_id: Option<String>,
    category_id: Option<String>,
    subject_code: Option<String>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    crate::commands::moodle_m2_cmd::import_moodle_xml_questions_lan_core(&state, xml_text, bank_id, category_id, subject_code)
}

pub(crate) fn export_moodle_xml_questions_lan_core(state: &AppState, bank_id: Option<String>) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<QuestionPayload> = list_json::<QuestionPayload>(pool, Table::Questions)?
            .into_iter()
            .map(|d| d.payload)
            .collect();
        if let Some(bid) = bank_id.filter(|s| !s.is_empty()) {
            all.retain(|q| q.bank_id.as_deref() == Some(bid.as_str()));
        }
        Ok(export_moodle_xml(&all))
    })
}

#[tauri::command]
pub fn export_moodle_xml_questions(
    state: State<'_, AppState>,
    bank_id: Option<String>,
) -> Result<String, AppError> {
    crate::commands::moodle_m2_cmd::export_moodle_xml_questions_lan_core(&state, bank_id)
}

pub(crate) fn import_gift_questions_lan_core(state: &AppState, gift_text: String, bank_id: Option<String>, category_id: Option<String>, subject_code: Option<String>) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    let items = parse_gift_format(&gift_text)?;
    state.with_pool(|pool| {
        save_imported_questions(
            pool,
            items,
            bank_id.as_deref(),
            category_id.as_deref(),
            subject_code.as_deref(),
        )
    })
}

#[tauri::command]
pub fn import_gift_questions(
    state: State<'_, AppState>,
    gift_text: String,
    bank_id: Option<String>,
    category_id: Option<String>,
    subject_code: Option<String>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    crate::commands::moodle_m2_cmd::import_gift_questions_lan_core(&state, gift_text, bank_id, category_id, subject_code)
}

pub(crate) fn create_peer_workshop_lan_core(state: &AppState, assignment_id: String, student_ids: Vec<String>, reviewers_per_student: usize) -> Result<Vec<JsonDocument<PeerReviewPayload>>, AppError> {
    let assignments = assign_peer_reviewers(&student_ids, reviewers_per_student);
    state.with_pool(|pool| {
        let mut created = Vec::with_capacity(assignments.len());
        for a in assignments {
            let doc_id = format!("pr_{}_{}_{}", assignment_id, a.author_id, a.reviewer_id);
            let payload = PeerReviewPayload {
                assignment_id: assignment_id.clone(),
                author_id: a.author_id,
                reviewer_id: a.reviewer_id,
                status: "assigned".to_string(),
                score: None,
                max_score: None,
                feedback: String::new(),
                submitted_at: None,
            };
            upsert_json(pool, Table::PeerReviews, &doc_id, 1, &payload)?;
            if let Some(doc) = get_json(pool, Table::PeerReviews, &doc_id)? {
                created.push(doc);
            }
        }
        Ok(created)
    })
}

#[tauri::command]
pub fn create_peer_workshop(
    state: State<'_, AppState>,
    assignment_id: String,
    student_ids: Vec<String>,
    reviewers_per_student: usize,
) -> Result<Vec<JsonDocument<PeerReviewPayload>>, AppError> {
    crate::commands::moodle_m2_cmd::create_peer_workshop_lan_core(&state, assignment_id, student_ids, reviewers_per_student)
}

#[tauri::command]
pub fn list_peer_reviews(
    state: State<'_, AppState>,
    assignment_id: String,
) -> Result<Vec<JsonDocument<PeerReviewPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut all: Vec<JsonDocument<PeerReviewPayload>> = list_json(pool, Table::PeerReviews)?;
        all.retain(|d| d.payload.assignment_id == assignment_id);
        all.truncate(200);
        Ok(all)
    })
}

pub(crate) fn submit_peer_review_lan_core(state: &AppState, review_id: String, score: f64, max_score: f64, feedback: String) -> Result<JsonDocument<PeerReviewPayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<PeerReviewPayload> =
            get_json(pool, Table::PeerReviews, &review_id)?
                .ok_or_else(|| AppError::NotFound("Peer review not found".into()))?;
        doc.payload.score = Some(score);
        doc.payload.max_score = Some(max_score);
        doc.payload.feedback = feedback;
        doc.payload.status = "submitted".to_string();
        doc.payload.submitted_at = Some(Utc::now().to_rfc3339());
        upsert_json(pool, Table::PeerReviews, &review_id, 1, &doc.payload)?;
        get_json(pool, Table::PeerReviews, &review_id)?
            .ok_or_else(|| AppError::NotFound("Peer review not found".into()))
    })
}

#[tauri::command]
pub fn submit_peer_review(
    state: State<'_, AppState>,
    review_id: String,
    score: f64,
    max_score: f64,
    feedback: String,
) -> Result<JsonDocument<PeerReviewPayload>, AppError> {
    crate::commands::moodle_m2_cmd::submit_peer_review_lan_core(&state, review_id, score, max_score, feedback)
}
