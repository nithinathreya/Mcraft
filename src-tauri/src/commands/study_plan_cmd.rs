use crate::domain::study_plan::{GrammarDiagnostic, StudyPlanPayload, WritingAnalysisReport};
use crate::engines::grammar_engine::{analyze_writing_full, check_text_grammar};
use crate::engines::pdf_exporter::export_simple_a4_pdf;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, index_fts, list_json, upsert_json, JsonDocument, Table};
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub fn upsert_study_plan(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: StudyPlanPayload,
) -> Result<JsonDocument<StudyPlanPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::StudyPlans, &doc_id, 1, &payload)?;
        index_fts(
            pool,
            "study_plan",
            &doc_id,
            &payload.title,
            &payload.plain_text,
            &format!("{},{}", payload.subject_code, payload.board_code),
        )?;
        get_json(pool, Table::StudyPlans, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Study plan not found".into()))
    })
}

#[tauri::command]
pub fn list_study_plans(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<StudyPlanPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::StudyPlans))
}

#[tauri::command]
pub fn export_study_plan_pdf(
    state: State<'_, AppState>,
    study_plan_id: String,
    dest_path: String,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let doc: JsonDocument<StudyPlanPayload> =
            get_json(pool, Table::StudyPlans, &study_plan_id)?
                .ok_or_else(|| AppError::NotFound("Study plan not found".into()))?;
        let mut lines = vec![
            format!("Subject: {} | Board: {}", doc.payload.subject_code, doc.payload.board_code),
            format!("Term: {} to {}", doc.payload.term_start, doc.payload.term_end),
            String::new(),
        ];
        for line in doc.payload.plain_text.lines() {
            lines.push(line.to_string());
        }
        export_simple_a4_pdf(
            &PathBuf::from(&dest_path),
            &doc.payload.title,
            "MCraft Study Plan",
            &lines,
        )?;
        Ok(dest_path)
    })
}

pub(crate) async fn check_grammar_lan_core(text: String, language_code: String) -> Result<Vec<GrammarDiagnostic>, AppError> {
    tokio::task::spawn_blocking(move || check_text_grammar(&text, &language_code))
        .await
        .map_err(|e| AppError::Validation(format!("Grammar task failed: {e}")))?
}

#[tauri::command]
pub async fn check_grammar(
    text: String,
    language_code: String,
) -> Result<Vec<GrammarDiagnostic>, AppError> {
    crate::commands::study_plan_cmd::check_grammar_lan_core(text, language_code).await
}

pub(crate) async fn analyze_writing_lan_core(text: String, language_code: String) -> Result<WritingAnalysisReport, AppError> {
    tokio::task::spawn_blocking(move || analyze_writing_full(&text, &language_code))
        .await
        .map_err(|e| AppError::Validation(format!("Writing analysis task failed: {e}")))?
}

#[tauri::command]
pub async fn analyze_writing(
    text: String,
    language_code: String,
) -> Result<WritingAnalysisReport, AppError> {
    crate::commands::study_plan_cmd::analyze_writing_lan_core(text, language_code).await
}

pub(crate) fn list_grammar_providers_lan_core() -> Vec<serde_json::Value> {
    vec![
        serde_json::json!({
            "id": "harper-offline",
            "name": "Harper Offline English Engine",
            "languages": ["en"],
            "offline": true
        }),
        serde_json::json!({
            "id": "rust-grammar",
            "name": "Rust_Grammar Readability, Style & Sentence Engine",
            "languages": ["en"],
            "offline": true
        }),
        serde_json::json!({
            "id": "languagetool-local",
            "name": "Local LanguageTool Adapter (127.0.0.1:8081)",
            "languages": ["en", "hi", "ta"],
            "offline": true
        }),
    ]
}

#[tauri::command]
pub fn list_grammar_providers() -> Vec<serde_json::Value> {
    crate::commands::study_plan_cmd::list_grammar_providers_lan_core()
}
