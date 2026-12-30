//! All-India Class 10, 11, 12 & JEE/NEET Exam Prep Studio Commands.

use crate::domain::exam_prep::{
    ExportedPaperPdfs, GenerateExamPaperRequest, GeneratedPaperRecord, PyqImportMeta,
    PyqPaperPayload, PyqSyncResult, SyllabusChapterPayload,
};
use crate::domain::lms::CourseClassPayload;
use crate::domain::test_exam::{QuestionPayload, QuizRuntimeConfig, TestExamPayload, TestSection};
use crate::engines::indian_exam_registry::{
    find_board, list_all_indian_exam_boards, seed_syllabus_chapters, IndianExamBoardSpec,
};
use crate::engines::indic_pdf_decoder::normalize_indic_unicode;
use crate::engines::one_click_exam_generator::{compose_exam_paper, export_paper_bundle_pdfs};
use crate::engines::pyq_archive_engine::{
    build_official_pyq_catalog, encode_base64, fetch_and_save_pyq_pdf,
    fetch_github_pyq_catalog, fetch_nta_downloads_catalog, parse_and_align_pyq_pair,
    parse_answer_key_text,
};
use crate::engines::question_parser::BulkImportDefaults;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{delete_by_id, get_json, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use std::collections::HashSet;
use std::path::PathBuf;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;

pub(crate) fn list_indian_exam_boards_lan_core() -> Result<Vec<IndianExamBoardSpec>, AppError> {
    Ok(list_all_indian_exam_boards())
}

#[tauri::command]
pub fn list_indian_exam_boards() -> Result<Vec<IndianExamBoardSpec>, AppError> {
    crate::commands::exam_prep_cmd::list_indian_exam_boards_lan_core()
}

#[tauri::command]
pub fn get_syllabus_chapters(
    state: State<'_, AppState>,
    board_code: String,
    grade: String,
    subject_code: String,
) -> Result<Vec<JsonDocument<SyllabusChapterPayload>>, AppError> {
    let board_upper = board_code.trim().to_ascii_uppercase();
    let subj_upper = subject_code.trim().to_ascii_uppercase();
    let g = grade.trim().to_string();

    state.with_pool(|pool| {
        let mut rows: Vec<JsonDocument<SyllabusChapterPayload>> =
            list_json(pool, Table::SyllabusChapters)?;
        rows.retain(|d| {
            d.payload.board_code.eq_ignore_ascii_case(&board_upper)
                && d.payload.grade == g
                && d.payload.subject_code.eq_ignore_ascii_case(&subj_upper)
        });
        if rows.is_empty() {
            let seeds = seed_syllabus_chapters(&board_upper, &g, &subj_upper);
            for ch in seeds {
                let id = format!(
                    "syl_{}_{}_{}_ch{:02}",
                    board_upper.to_ascii_lowercase(),
                    ch.grade,
                    subj_upper.to_ascii_lowercase(),
                    ch.chapter_number
                );
                upsert_json(pool, Table::SyllabusChapters, &id, 1, &ch)?;
                if let Some(doc) = get_json(pool, Table::SyllabusChapters, &id)? {
                    rows.push(doc);
                }
            }
        }
        rows.sort_by_key(|d| (d.payload.unit_number, d.payload.chapter_number));
        Ok(rows)
    })
}

#[tauri::command]
pub fn list_pyq_papers(
    state: State<'_, AppState>,
    board_code: Option<String>,
    grade_or_exam: Option<String>,
    subject_code: Option<String>,
    year: Option<u32>,
) -> Result<Vec<JsonDocument<PyqPaperPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut rows: Vec<JsonDocument<PyqPaperPayload>> = list_json(pool, Table::PyqPapers)?;
        if let Some(bc) = board_code.filter(|s| !s.trim().is_empty()) {
            rows.retain(|r| r.payload.board_code.eq_ignore_ascii_case(&bc));
        }
        if let Some(ge) = grade_or_exam.filter(|s| !s.trim().is_empty()) {
            rows.retain(|r| r.payload.grade_or_exam.eq_ignore_ascii_case(&ge));
        }
        if let Some(sc) = subject_code.filter(|s| !s.trim().is_empty()) {
            rows.retain(|r| r.payload.subject_code.eq_ignore_ascii_case(&sc));
        }
        if let Some(yr) = year {
            rows.retain(|r| r.payload.year == yr);
        }
        rows.sort_by(|a, b| {
            b.payload
                .year
                .cmp(&a.payload.year)
                .then_with(|| a.payload.subject_code.cmp(&b.payload.subject_code))
        });
        Ok(rows)
    })
}

pub(crate) async fn sync_official_pyq_index_lan_core(state: &AppState, board_code: String, grade_or_exam: String, from_year: Option<u32>, to_year: Option<u32>) -> Result<PyqSyncResult, AppError> {
    let board_upper = board_code.trim().to_ascii_uppercase();
    let exam_upper = grade_or_exam.trim().to_ascii_uppercase();
    let spec = find_board(&board_upper);
    let adapter_mode = spec
        .as_ref()
        .map(|b| b.adapter_mode.clone())
        .unwrap_or_else(|| "portal_assist".to_string());
    let portal_url = spec
        .as_ref()
        .map(|b| b.official_pyq_portal.clone())
        .unwrap_or_else(|| "https://www.cbse.gov.in/cbsenew/question-paper.html".to_string());

    let hi = to_year.unwrap_or_else(|| chrono::Datelike::year(&Utc::now()) as u32);
    let lo = from_year.unwrap_or_else(|| hi.saturating_sub(11).max(2015));

    let mut live_warning: Option<String> = None;
    let mut is_live_nta = false;
    let catalog = if board_upper == "JEE_MAIN" || board_upper == "NEET_UG" {
        match fetch_nta_downloads_catalog(&board_upper, lo, hi).await {
            Ok(list) if !list.is_empty() => {
                is_live_nta = true;
                list
            }
            Ok(_) => {
                live_warning = Some("NTA Downloads returned 0 rows for the selected year range; loaded catalog template.".to_string());
                build_official_pyq_catalog(&board_upper, &exam_upper, lo, hi)
            }
            Err(err) => {
                live_warning = Some(format!("Could not reach nta.ac.in/Downloads ({err}); loaded offline catalog template."));
                build_official_pyq_catalog(&board_upper, &exam_upper, lo, hi)
            }
        }
    } else {
        build_official_pyq_catalog(&board_upper, &exam_upper, lo, hi)
    };
    let discovered_count = catalog.len();
    let mut saved_count = 0usize;

    state.with_pool(|pool| {
        // When live NTA Downloads rows succeed, remove stale un-cached catalog template rows
        // (e.g. old `Code E1` / `Jan Shift 1` entries pointing at dead URLs).
        if is_live_nta {
            if let Ok(existing) = list_json::<PyqPaperPayload>(pool, Table::PyqPapers) {
                for row in existing {
                    if row.payload.board_code.eq_ignore_ascii_case(&board_upper)
                        && row.payload.grade_or_exam.eq_ignore_ascii_case(&exam_upper)
                        && row.payload.question_paper_pdf_relpath.is_none()
                        && row.payload.answer_key_pdf_relpath.is_none()
                    {
                        let _ = delete_by_id(pool, Table::PyqPapers, &row.id);
                    }
                }
            }
        }
        for item in &catalog {
            let slug: String = item
                .session_or_set
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let slug_short: String = slug.chars().take(48).collect();
            let doc_id = format!(
                "pyq_{}_{}_{}_{}_{}",
                item.board_code.to_ascii_lowercase(),
                item.grade_or_exam.to_ascii_lowercase(),
                item.subject_code.to_ascii_lowercase(),
                item.year,
                slug_short.trim_matches('_')
            );
            upsert_json(pool, Table::PyqPapers, &doc_id, 1, item)?;
            saved_count += 1;
        }
        Ok(())
    })?;

    Ok(PyqSyncResult {
        board_code: board_upper,
        grade_or_exam: exam_upper,
        discovered_count,
        saved_count,
        adapter_mode: adapter_mode.clone(),
        portal_url,
        warning: live_warning.or_else(|| {
            (adapter_mode == "portal_assist").then(|| {
                "This board uses portal-assisted capture. Use the official portal link to download PDFs, then import them in 1 click.".to_string()
            })
        }),
    })
}

#[tauri::command]
pub async fn sync_official_pyq_index(
    state: State<'_, AppState>,
    board_code: String,
    grade_or_exam: String,
    from_year: Option<u32>,
    to_year: Option<u32>,
) -> Result<PyqSyncResult, AppError> {
    crate::commands::exam_prep_cmd::sync_official_pyq_index_lan_core(&state, board_code, grade_or_exam, from_year, to_year).await
}

fn extract_pdf_text_lossy(path: &str, lang: &str) -> String {
    let raw = match lopdf::Document::load(path) {
        Ok(doc) => {
            let pages: Vec<u32> = doc.get_pages().into_keys().collect();
            doc.extract_text(&pages).unwrap_or_default()
        }
        Err(_) => std::fs::read_to_string(path).unwrap_or_default(),
    };
    normalize_indic_unicode(&raw, lang)
}

/// Fetches direct PDFs from `https://github.com/Shabber10/ALL-PYQ-Papers`
/// (paired Question Paper + Solution PDFs for CBSE, ICSE, JEE Main/Adv, NEET UG, and State Boards).
pub(crate) async fn sync_github_pyq_index_lan_core(state: &AppState, board_code: String, grade_or_exam: String, from_year: Option<u32>, to_year: Option<u32>) -> Result<PyqSyncResult, AppError> {
    let board_upper = board_code.trim().to_ascii_uppercase();
    let exam_upper = grade_or_exam.trim().to_ascii_uppercase();
    let hi = to_year.unwrap_or_else(|| chrono::Datelike::year(&Utc::now()) as u32);
    let lo = from_year.unwrap_or(2015);

    let catalog = fetch_github_pyq_catalog(&board_upper, &exam_upper, lo, hi).await?;
    let discovered_count = catalog.len();
    let mut saved_count = 0usize;

    state.with_pool(|pool| {
        for item in &catalog {
            let slug: String = item
                .session_or_set
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let slug_short: String = slug.chars().take(56).collect();
            let doc_id = format!(
                "pyq_git_{}_{}_{}_{}",
                item.board_code.to_ascii_lowercase(),
                item.subject_code.to_ascii_lowercase(),
                item.year,
                slug_short.trim_matches('_')
            );
            upsert_json(pool, Table::PyqPapers, &doc_id, 1, item)?;
            saved_count += 1;
        }
        Ok(())
    })?;

    Ok(PyqSyncResult {
        board_code: board_upper,
        grade_or_exam: exam_upper,
        discovered_count,
        saved_count,
        adapter_mode: "github_raw_pdf".to_string(),
        portal_url: "https://github.com/Shabber10/ALL-PYQ-Papers".to_string(),
        warning: (discovered_count == 0)
            .then(|| "No GitHub PDFs matched this board/year range.".to_string()),
    })
}

#[tauri::command]
pub async fn sync_github_pyq_index(
    state: State<'_, AppState>,
    board_code: String,
    grade_or_exam: String,
    from_year: Option<u32>,
    to_year: Option<u32>,
) -> Result<PyqSyncResult, AppError> {
    crate::commands::exam_prep_cmd::sync_github_pyq_index_lan_core(&state, board_code, grade_or_exam, from_year, to_year).await
}

#[tauri::command]
pub fn import_pyq_pdf_pair(
    state: State<'_, AppState>,
    meta: PyqImportMeta,
    paper_pdf_path: String,
    answer_key_pdf_path: Option<String>,
) -> Result<JsonDocument<PyqPaperPayload>, AppError> {
    let paper_text = extract_pdf_text_lossy(&paper_pdf_path, &meta.language_code);
    let key_text = if let Some(kp) = answer_key_pdf_path.as_deref().filter(|s| !s.trim().is_empty()) {
        extract_pdf_text_lossy(kp, &meta.language_code)
    } else {
        String::new()
    };

    let grade_num = meta.grade_or_exam.parse::<i32>().unwrap_or(12);
    let defaults = BulkImportDefaults {
        grade_level: grade_num,
        subject_code: meta.subject_code.to_ascii_uppercase(),
        language_code: meta.language_code.clone(),
        ..BulkImportDefaults::default()
    };
    let source_tag = format!("{} {} {}", meta.board_code, meta.year, meta.session_or_set);
    let parsed_questions = parse_and_align_pyq_pair(&paper_text, &key_text, &defaults, &source_tag);

    let doc_id = format!("pyq_imp_{}", Uuid::new_v4().simple());
    state.with_pool(|pool| {
        let mut parsed_ids = Vec::new();
        for q in &parsed_questions {
            let qid = format!("pyq_q_{}", Uuid::new_v4().simple());
            upsert_json(pool, Table::Questions, &qid, 1, q)?;
            parsed_ids.push(qid);
        }
        let payload = PyqPaperPayload {
            board_code: meta.board_code.to_ascii_uppercase(),
            state_code: meta.state_code,
            grade_or_exam: meta.grade_or_exam.to_ascii_uppercase(),
            subject_code: meta.subject_code.to_ascii_uppercase(),
            year: meta.year,
            session_or_set: meta.session_or_set,
            language_code: meta.language_code,
            question_paper_pdf_relpath: Some(paper_pdf_path),
            answer_key_pdf_relpath: answer_key_pdf_path,
            source_url: None,
            answer_key_url: None,
            parsed_question_ids: parsed_ids,
            total_marks: meta.total_marks,
            duration_minutes: meta.duration_minutes,
            verified_official: true,
            ingested_at: Utc::now().to_rfc3339(),
        };
        upsert_json(pool, Table::PyqPapers, &doc_id, 1, &payload)?;
        get_json(pool, Table::PyqPapers, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Imported PYQ paper not found".into()))
    })
}

pub(crate) async fn one_click_generate_exam_paper_lan_core(state: &AppState, request: GenerateExamPaperRequest) -> Result<JsonDocument<GeneratedPaperRecord>, AppError> {
    let pool_arc = state.pool.clone();
    tokio::task::spawn_blocking(move || {
        let doc_id = format!("gen_paper_{}", Uuid::new_v4().simple());
        let guard = pool_arc
            .lock()
            .map_err(|_| AppError::Database("State lock poisoned".into()))?;
        let pool = guard.as_ref().ok_or(AppError::VaultLocked)?;

        // Query only matching subjects (capped at 600 rows) using the indexed `subject_code` column
        // instead of deserializing all 18,500+ PYQ bank rows into RAM on every click.
        let mut wanted_subjects: Vec<String> = request
            .subject_codes
            .iter()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        let exam_upper = request.grade_or_exam.trim().to_ascii_uppercase();
        if exam_upper == "JEE_MAIN" || exam_upper == "JEE_ADV" {
            wanted_subjects.push("PCM".into());
        } else if exam_upper == "NEET_UG" {
            wanted_subjects.push("PCB".into());
        }

        let q_pool: Vec<(String, QuestionPayload)> = {
            let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
            let sql = if wanted_subjects.is_empty() {
                "SELECT id, payload FROM questions ORDER BY RANDOM() LIMIT 600".to_string()
            } else {
                let placeholders = wanted_subjects
                    .iter()
                    .enumerate()
                    .map(|(i, _)| format!("?{}", i + 1))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "SELECT id, payload FROM questions WHERE UPPER(subject_code) IN ({placeholders}) ORDER BY RANDOM() LIMIT 600"
                )
            };
            let mut stmt = conn.prepare(&sql)?;
            let params_iter = rusqlite::params_from_iter(wanted_subjects.iter().map(|s| s.as_str()));
            let mut rows = stmt.query(params_iter)?;
            let mut out = Vec::new();
            while let Some(row) = rows.next()? {
                let id: String = row.get(0)?;
                let raw: String = row.get(1)?;
                if let Ok(qp) = serde_json::from_str::<QuestionPayload>(&raw) {
                    out.push((id, qp));
                }
            }
            out
        };

        let syl_docs: Vec<JsonDocument<SyllabusChapterPayload>> =
            list_json(pool, Table::SyllabusChapters)?;
        let syl_pool: Vec<SyllabusChapterPayload> = syl_docs
            .into_iter()
            .filter(|d| {
                d.payload.board_code.eq_ignore_ascii_case(&request.board_code)
                    && (request.subject_codes.is_empty()
                        || request
                            .subject_codes
                            .iter()
                            .any(|s| s.eq_ignore_ascii_case(&d.payload.subject_code)))
            })
            .map(|d| d.payload)
            .collect();

        let prev_papers: Vec<JsonDocument<GeneratedPaperRecord>> =
            list_json(pool, Table::GeneratedExamPapers)?;
        let matching_prev: Vec<&GeneratedPaperRecord> = prev_papers
            .iter()
            .filter(|p| {
                p.payload.board_code.eq_ignore_ascii_case(&request.board_code)
                    && p.payload.grade_or_exam.eq_ignore_ascii_case(&request.grade_or_exam)
            })
            .map(|p| &p.payload)
            .collect();
        let existing_set_count = matching_prev.len();
        let mut recently_used = HashSet::new();
        for p in matching_prev.iter().rev().take(5) {
            for qid in &p.question_ids {
                recently_used.insert(qid.clone());
            }
        }

        let mut record =
            compose_exam_paper(&request, &q_pool, &syl_pool, &recently_used, existing_set_count);

        // Persist all paper questions with clean `tm_{slug}_{seq:03}` IDs so Test Maker's
        // `list_questions` (which excludes bulk `pyq_json_%`) always shows them immediately.
        let gen_slug: String = record
            .paper_code
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let mut linked_qids = Vec::new();
        let mut answer_by_qid = std::collections::HashMap::new();
        for item in &record.answer_key_entries {
            answer_by_qid.insert(item.question_id.clone(), item);
        }
        let mut seq_num = 1usize;
        for sec in &record.sections {
            for q in &sec.questions {
                let tm_qid = format!("tm_{}_{:03}", gen_slug, seq_num);
                seq_num += 1;
                let ans_item = answer_by_qid.get(&q.question_id);
                let answer_key = ans_item
                    .map(|a| a.correct_answer.clone())
                    .unwrap_or_default();
                let numerical_answer = if q.question_type == "numerical" {
                    answer_key.trim().parse::<f64>().ok()
                } else {
                    None
                };
                let mut qp = QuestionPayload {
                    grade_level: record.grade_or_exam.parse::<i32>().unwrap_or(12),
                    subject_code: q.subject_code.clone(),
                    question_type: q.question_type.clone(),
                    difficulty: q.difficulty.clone(),
                    blooms_level: q.blooms_level.clone(),
                    language_code: record.language_code.clone(),
                    ncert_chapter_id: None,
                    marks: q.marks,
                    stem: q.stem.clone(),
                    options: q.options.clone(),
                    answer_key,
                    rubric_keywords: ans_item
                        .map(|a| a.marking_steps.clone())
                        .unwrap_or_default(),
                    version: 1,
                    status: "ready".into(),
                    parent_question_id: None,
                    correct_option_indices: Vec::new(),
                    code_block: None,
                    code_language: None,
                    explanation: ans_item
                        .map(|a| a.explanation.clone())
                        .filter(|s| !s.trim().is_empty()),
                    image_relpath: None,
                    bank_id: None,
                    category_id: None,
                    tags: vec![q.source_tag.clone(), record.paper_code.clone()],
                    ncert_lo_code: None,
                    secondary_language_code: None,
                    secondary_stem: None,
                    secondary_options: vec![],
                    numerical_answer,
                    numerical_tolerance: numerical_answer.map(|_| 0.01),
                    matching_pairs: vec![],
                    diagram: None,
                    solution_diagram: None,
                };
                if !qp.answer_key.trim().is_empty() && !qp.options.is_empty() {
                    qp.correct_option_indices = qp.effective_correct_indices();
                }
                upsert_json(pool, Table::Questions, &tm_qid, 1, &qp)?;
                linked_qids.push(tm_qid);
            }
        }

        let test_id = format!("exam_{}", Uuid::new_v4().simple());
        let neg_ratio = record
            .negative_marking
            .as_ref()
            .map(|n| {
                if n.correct_marks > 0.0 {
                    n.wrong_penalty / n.correct_marks
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let resolved_class_id = resolve_matching_class_id(
            pool,
            &record.board_code,
            &record.grade_or_exam,
            None,
        );
        let test_payload = TestExamPayload {
            title: record.title.clone(),
            class_id: resolved_class_id,
            subject_code: record
                .subject_codes
                .first()
                .cloned()
                .unwrap_or_else(|| "PHY".into()),
            exam_date: Utc::now().format("%Y-%m-%d").to_string(),
            duration_minutes: record.duration_minutes,
            max_marks: record.total_marks,
            status: "published".into(),
            instructions: vec![format!(
                "Generated blueprint paper: {} ({} questions, {} marks).",
                record.paper_code,
                linked_qids.len(),
                record.total_marks
            )],
            sections: vec![TestSection {
                name: "All Sections".into(),
                description: format!("{} ({})", record.board_code, record.grade_or_exam),
                question_ids: linked_qids,
            }],
            quiz_config: QuizRuntimeConfig {
                total_time_seconds: record.duration_minutes * 60,
                questions_to_pick: None,
                shuffle_questions: false,
                shuffle_options: false,
                instant_feedback: false,
                allow_partial_credit: true,
                zero_on_wrong_multi: true,
                negative_mark_ratio: neg_ratio,
                pass_percentage: 33.0,
                ..Default::default()
            },
        };
        if upsert_json(pool, Table::TestsExams, &test_id, 1, &test_payload).is_ok() {
            record.linked_test_exam_id = Some(test_id);
        }

        upsert_json(pool, Table::GeneratedExamPapers, &doc_id, 1, &record)?;
        get_json(pool, Table::GeneratedExamPapers, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Generated paper not found".into()))
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Exam generation task failed: {e}")))?
}

#[tauri::command]
pub async fn one_click_generate_exam_paper(
    state: State<'_, AppState>,
    request: GenerateExamPaperRequest,
) -> Result<JsonDocument<GeneratedPaperRecord>, AppError> {
    crate::commands::exam_prep_cmd::one_click_generate_exam_paper_lan_core(&state, request).await
}

#[tauri::command]
pub fn export_generated_paper_pdfs(
    state: State<'_, AppState>,
    paper_id: String,
    output_dir: String,
    include_answer_key: bool,
    include_omr: bool,
) -> Result<ExportedPaperPdfs, AppError> {
    let paper = state.with_pool(|pool| {
        get_json::<GeneratedPaperRecord>(pool, Table::GeneratedExamPapers, &paper_id)?
            .ok_or_else(|| AppError::NotFound("Generated paper not found".into()))
    })?;
    export_paper_bundle_pdfs(
        &paper.payload,
        &PathBuf::from(&output_dir),
        include_answer_key,
        include_omr,
    )
}

#[tauri::command]
pub fn list_generated_exam_papers(
    state: State<'_, AppState>,
    board_code: Option<String>,
    grade_or_exam: Option<String>,
) -> Result<Vec<JsonDocument<GeneratedPaperRecord>>, AppError> {
    state.with_pool(|pool| {
        let mut rows: Vec<JsonDocument<GeneratedPaperRecord>> =
            list_json(pool, Table::GeneratedExamPapers)?;
        if let Some(bc) = board_code.filter(|s| !s.trim().is_empty()) {
            rows.retain(|r| r.payload.board_code.eq_ignore_ascii_case(&bc));
        }
        if let Some(ge) = grade_or_exam.filter(|s| !s.trim().is_empty()) {
            rows.retain(|r| r.payload.grade_or_exam.eq_ignore_ascii_case(&ge));
        }
        rows.sort_by(|a, b| b.created_at.cmp(&a.created_at));
        Ok(rows)
    })
}

/// Deletes a generated exam paper, its linked CBT TestExam, and optionally its
/// synthesized variant questions from `Table::Questions`.
#[tauri::command]
pub fn delete_generated_exam_paper(
    state: State<'_, AppState>,
    paper_id: String,
    delete_questions: Option<bool>,
) -> Result<bool, AppError> {
    let should_delete_q = delete_questions.unwrap_or(true);
    state.with_pool(|pool| {
        if let Some(doc) = get_json::<GeneratedPaperRecord>(pool, Table::GeneratedExamPapers, &paper_id)? {
            if let Some(test_id) = doc.payload.linked_test_exam_id {
                let _ = delete_by_id(pool, Table::TestsExams, &test_id);
            }
            if should_delete_q {
                let slug: String = doc
                    .payload
                    .paper_code
                    .to_ascii_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                let mut seq_num = 1usize;
                for sec in &doc.payload.sections {
                    for q in &sec.questions {
                        let tm_qid = format!("tm_{}_{:03}", slug, seq_num);
                        seq_num += 1;
                        let _ = delete_by_id(pool, Table::Questions, &tm_qid);
                        if q.is_variant {
                            let _ = delete_by_id(pool, Table::Questions, &q.question_id);
                        }
                    }
                }
            }
        }
        delete_by_id(pool, Table::GeneratedExamPapers, &paper_id)
    })
}

/// Removes a single question from a generated exam paper, updates marks & answer key,
/// and deletes it from `Table::Questions` if it was a generated variant.
pub(crate) fn remove_question_from_generated_paper_lan_core(state: &AppState, paper_id: String, question_id: String) -> Result<JsonDocument<GeneratedPaperRecord>, AppError> {
    state.with_pool(|pool| {
        let mut doc = get_json::<GeneratedPaperRecord>(pool, Table::GeneratedExamPapers, &paper_id)?
            .ok_or_else(|| AppError::NotFound("Generated paper not found".into()))?;
        let mut was_variant = false;
        let mut total_marks = 0.0;
        let mut q_num = 1u32;

        for sec in &mut doc.payload.sections {
            sec.questions.retain(|q| {
                if q.question_id == question_id {
                    was_variant = q.is_variant;
                    false
                } else {
                    true
                }
            });
            sec.question_count = sec.questions.len();
            for q in &mut sec.questions {
                q.question_number = q_num;
                q_num += 1;
                total_marks += q.marks;
            }
        }
        doc.payload.sections.retain(|s| !s.questions.is_empty());
        doc.payload.question_ids.retain(|id| id != &question_id);
        doc.payload.answer_key_entries.retain(|k| k.question_id != question_id);
        for (idx, k) in doc.payload.answer_key_entries.iter_mut().enumerate() {
            k.question_number = (idx + 1) as u32;
        }
        doc.payload.total_marks = total_marks;

        if was_variant {
            let _ = delete_by_id(pool, Table::Questions, &question_id);
        }
        upsert_json(pool, Table::GeneratedExamPapers, &paper_id, 1, &doc.payload)?;
        get_json(pool, Table::GeneratedExamPapers, &paper_id)?
            .ok_or_else(|| AppError::NotFound("Generated paper not found".into()))
    })
}

#[tauri::command]
pub fn remove_question_from_generated_paper(
    state: State<'_, AppState>,
    paper_id: String,
    question_id: String,
) -> Result<JsonDocument<GeneratedPaperRecord>, AppError> {
    crate::commands::exam_prep_cmd::remove_question_from_generated_paper_lan_core(&state, paper_id, question_id)
}

/// Copies a generated Exam Prep paper and its questions into Test Maker (`Table::Questions`
/// without the `pyq_json_` prefix + `Table::TestsExams`) preserving sections, marks, and keys.
/// Returns the created/updated `test_id`.
/// Maps an Exam Prep Studio `(board_code, grade_or_exam)` paper to the best matching
/// non-archived class in `courses_classes` so generated/sent papers appear under the
/// corresponding class in Test Maker.
fn parse_grade_from_exam_mode(grade_or_exam: &str) -> i32 {
    let trimmed = grade_or_exam.trim();
    if let Ok(g) = trimmed.parse::<i32>() {
        return g;
    }
    let upper = trimmed.to_ascii_uppercase();
    if upper.contains("10") {
        10
    } else if upper.contains("11") {
        11
    } else {
        12
    }
}

fn resolve_matching_class_id(
    pool: &crate::storage::db::DbPool,
    board_code: &str,
    grade_or_exam: &str,
    explicit_class_id: Option<&str>,
) -> String {
    let classes: Vec<JsonDocument<CourseClassPayload>> =
        list_json(pool, Table::CoursesClasses).unwrap_or_default();
    if let Some(cid) = explicit_class_id.map(str::trim).filter(|s| !s.is_empty()) {
        if classes.iter().any(|c| c.id == cid) {
            return cid.to_string();
        }
    }
    let target_grade = parse_grade_from_exam_mode(grade_or_exam);
    let board_upper = board_code.trim().to_ascii_uppercase();
    let active: Vec<&JsonDocument<CourseClassPayload>> = classes
        .iter()
        .filter(|c| c.payload.is_archived == 0 && c.payload.grade_level == target_grade)
        .collect();
    if let Some(exact_board) = active.iter().find(|c| {
        let cb = c.payload.board_code.trim().to_ascii_uppercase();
        !cb.is_empty() && (cb == board_upper || board_upper.starts_with(&cb) || cb.starts_with(&board_upper))
    }) {
        return exact_board.id.clone();
    }
    if let Some(first_grade_match) = active.first() {
        return first_grade_match.id.clone();
    }
    String::new()
}

pub(crate) fn send_exam_paper_to_test_maker_lan_core(
    state: &AppState,
    paper_id: String,
    target_class_id: Option<String>,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let mut doc = get_json::<GeneratedPaperRecord>(pool, Table::GeneratedExamPapers, &paper_id)?
            .ok_or_else(|| AppError::NotFound("Generated paper not found".into()))?;
        let record = &mut doc.payload;
        let slug: String = record
            .paper_code
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();

        let mut answer_by_qid = std::collections::HashMap::new();
        for item in &record.answer_key_entries {
            answer_by_qid.insert(item.question_id.clone(), item);
        }

        let grade_level = parse_grade_from_exam_mode(&record.grade_or_exam);
        let mut test_sections = Vec::new();
        let mut seq_num = 1usize;
        for sec in &record.sections {
            let mut qids = Vec::new();
            for q in &sec.questions {
                let tm_qid = format!("tm_{}_{:03}", slug, seq_num);
                seq_num += 1;
                let ans_item = answer_by_qid.get(&q.question_id);
                let answer_key = ans_item
                    .map(|a| a.correct_answer.clone())
                    .unwrap_or_default();
                let numerical_answer = if q.question_type == "numerical" {
                    answer_key.trim().parse::<f64>().ok()
                } else {
                    None
                };
                let explanation = ans_item
                    .map(|a| a.explanation.clone())
                    .filter(|s| !s.trim().is_empty());
                let rubric_keywords = ans_item
                    .map(|a| a.marking_steps.clone())
                    .unwrap_or_default();

                let mut qp = QuestionPayload {
                    grade_level,
                    subject_code: q.subject_code.clone(),
                    question_type: q.question_type.clone(),
                    difficulty: q.difficulty.clone(),
                    blooms_level: q.blooms_level.clone(),
                    language_code: record.language_code.clone(),
                    ncert_chapter_id: None,
                    marks: q.marks,
                    stem: q.stem.clone(),
                    options: q.options.clone(),
                    answer_key,
                    rubric_keywords,
                    version: 1,
                    status: "ready".into(),
                    parent_question_id: None,
                    correct_option_indices: Vec::new(),
                    code_block: None,
                    code_language: None,
                    explanation,
                    image_relpath: None,
                    bank_id: None,
                    category_id: None,
                    tags: vec![q.source_tag.clone(), record.paper_code.clone()],
                    ncert_lo_code: None,
                    secondary_language_code: None,
                    secondary_stem: None,
                    secondary_options: Vec::new(),
                    numerical_answer,
                    numerical_tolerance: numerical_answer.map(|_| 0.01),
                    matching_pairs: Vec::new(),
                    diagram: None,
                    solution_diagram: None,
                };
                if !qp.answer_key.trim().is_empty() && !qp.options.is_empty() {
                    qp.correct_option_indices = qp.effective_correct_indices();
                }
                upsert_json(pool, Table::Questions, &tm_qid, 1, &qp)?;
                qids.push(tm_qid);
            }
            test_sections.push(TestSection {
                name: sec.label.clone(),
                description: sec.instruction.clone(),
                question_ids: qids,
            });
        }

        let test_id = record
            .linked_test_exam_id
            .clone()
            .unwrap_or_else(|| format!("exam_{}", Uuid::new_v4().simple()));
        let neg_ratio = record
            .negative_marking
            .as_ref()
            .map(|n| {
                if n.correct_marks > 0.0 {
                    n.wrong_penalty / n.correct_marks
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);
        let resolved_class_id = resolve_matching_class_id(
            pool,
            &record.board_code,
            &record.grade_or_exam,
            target_class_id.as_deref(),
        );
        let test_payload = TestExamPayload {
            title: record.title.clone(),
            class_id: resolved_class_id,
            subject_code: record
                .subject_codes
                .first()
                .cloned()
                .unwrap_or_else(|| "PHY".into()),
            exam_date: Utc::now().format("%Y-%m-%d").to_string(),
            duration_minutes: record.duration_minutes,
            max_marks: record.total_marks,
            status: "draft".into(),
            instructions: vec![format!("Sent from Exam Prep Studio ({}).", record.paper_code)],
            sections: test_sections,
            quiz_config: QuizRuntimeConfig {
                total_time_seconds: record.duration_minutes * 60,
                questions_to_pick: None,
                shuffle_questions: false,
                shuffle_options: false,
                instant_feedback: false,
                allow_partial_credit: true,
                zero_on_wrong_multi: true,
                negative_mark_ratio: neg_ratio,
                pass_percentage: 33.0,
                ..Default::default()
            },
        };
        upsert_json(pool, Table::TestsExams, &test_id, 1, &test_payload)?;
        record.linked_test_exam_id = Some(test_id.clone());
        upsert_json(pool, Table::GeneratedExamPapers, &paper_id, 1, record)?;
        Ok(test_id)
    })
}

#[tauri::command]
pub fn send_exam_paper_to_test_maker(
    state: State<'_, AppState>,
    paper_id: String,
    target_class_id: Option<String>,
) -> Result<String, AppError> {
    crate::commands::exam_prep_cmd::send_exam_paper_to_test_maker_lan_core(
        &state,
        paper_id,
        target_class_id,
    )
}

/// Opens an official board/exam portal, question paper, or answer key URL
/// directly inside an in-app MCraft Webview window (bypasses iframe X-Frame-Options).
#[tauri::command]
pub fn open_in_app_portal(
    app: AppHandle,
    url: String,
    title: Option<String>,
) -> Result<(), AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err(AppError::Validation(
            "Only http:// and https:// URLs can be opened in-app".into(),
        ));
    }
    let parsed = tauri::Url::parse(trimmed)
        .map_err(|e| AppError::Validation(format!("Invalid URL: {e}")))?;
    let win_title = title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| "MCraft Exam Portal".to_string());
    let label = "mcraft-exam-portal";

    if let Some(win) = app.get_webview_window(label) {
        let _ = win.set_title(&win_title);
        win.navigate(parsed)
            .map_err(|e| AppError::ExternalTool(format!("Navigation failed: {e}")))?;
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    WebviewWindowBuilder::new(&app, label, WebviewUrl::External(parsed))
        .title(&win_title)
        .inner_size(1160.0, 780.0)
        .min_inner_size(800.0, 560.0)
        .center()
        .build()
        .map_err(|e| AppError::ExternalTool(format!("Failed to open in-app viewer: {e}")))?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct FetchedPyqPdfResult {
    pub paper_id: String,
    pub kind: String,
    pub resolved_pdf_url: String,
    pub local_path: String,
    pub data_url: String,
    pub parsed_questions_count: usize,
    pub already_cached: bool,
    pub watermark_cleaned: bool,
}

fn pyq_pdf_dest_path(state: &AppState, paper_id: &str, kind: &str) -> PathBuf {
    let safe_id: String = paper_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let suffix = if kind == "answer_key" { "key" } else { "paper" };
    state
        .vault_root
        .join("pyq_vault")
        .join(format!("{safe_id}-{suffix}.pdf"))
}

fn pyq_pdf_clean_path(state: &AppState, paper_id: &str, kind: &str) -> PathBuf {
    let safe_id: String = paper_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let suffix = if kind == "answer_key" { "key" } else { "paper" };
    state
        .vault_root
        .join("pyq_vault")
        .join(format!("{safe_id}-{suffix}-clean.pdf"))
}

/// Runs the pure-Rust fast PDF watermark remover non-destructively after fetching.
/// Returns `(display_path, cleaned_ok)`. Falls back gracefully to `src` if cleaning fails
/// or shrinks a scanned PDF suspiciously (e.g. `< 15%` of original bytes).
fn clean_pyq_pdf_for_display(src: &PathBuf, clean_dst: &PathBuf) -> (PathBuf, bool) {
    let orig_len = std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);
    if clean_dst.is_file() {
        let clean_len = std::fs::metadata(clean_dst).map(|m| m.len()).unwrap_or(0);
        if orig_len > 20_000 && clean_len * 100 < orig_len * 15 {
            let _ = std::fs::remove_file(clean_dst);
            return (src.clone(), false);
        }
        return (clean_dst.clone(), true);
    }
    if src == clean_dst {
        return (src.clone(), false);
    }
    let src_c = src.clone();
    let dst_c = clean_dst.clone();
    match crate::engines::pdf_watermark::clean_pdf_fast(&src_c, &dst_c) {
        Ok(_) if dst_c.is_file() => {
            let clean_len = std::fs::metadata(&dst_c).map(|m| m.len()).unwrap_or(0);
            if orig_len > 20_000 && clean_len * 100 < orig_len * 15 {
                let _ = std::fs::remove_file(&dst_c);
                (src.clone(), false)
            } else {
                (dst_c, true)
            }
        }
        _ => (src.clone(), false),
    }
}

/// Fetches a PYQ Question Paper or Answer Key PDF directly (or scrapes the best-matching
/// PDF link from an official HTML portal), caches it locally in `pyq_vault/`, parses the
/// questions/answer keys into `Table::Questions` for the One-Click Exam Paper Generator,
/// and returns a base64 `data:application/pdf` URL for immediate in-app viewing.
pub(crate) async fn fetch_pyq_pdf_and_ingest_lan_core(state: &AppState, paper_id: String, pdf_url: Option<String>, kind: String) -> Result<FetchedPyqPdfResult, AppError> {
    let doc = state.with_pool(|pool| {
        get_json::<PyqPaperPayload>(pool, Table::PyqPapers, &paper_id)?
            .ok_or_else(|| AppError::NotFound("PYQ paper record not found".into()))
    })?;
    let mut payload = doc.payload;
    let is_key = kind == "answer_key";
    let dest = pyq_pdf_dest_path(&state, &paper_id, &kind);

    let (resolved_url, already_cached) = if dest.is_file() {
        (
            if is_key {
                payload.answer_key_url.clone().unwrap_or_default()
            } else {
                payload.source_url.clone().unwrap_or_default()
            },
            true,
        )
    } else {
        let target = pdf_url
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                if is_key {
                    payload.answer_key_url.clone()
                } else {
                    payload.source_url.clone()
                }
            })
            .ok_or_else(|| AppError::Validation("No PDF or portal URL available for this paper.".into()))?;
        let fetched_from = fetch_and_save_pyq_pdf(
            &target,
            &dest,
            payload.year,
            &payload.subject_code,
            &kind,
        )
        .await?;
        (fetched_from, false)
    };

    // Remove watermarks non-destructively BEFORE displaying & before extracting questions
    let clean_dest = pyq_pdf_clean_path(&state, &paper_id, &kind);
    let (display_path, watermark_cleaned) = clean_pyq_pdf_for_display(&dest, &clean_dest);

    let bytes = std::fs::read(&display_path)?;
    let data_url = format!("data:application/pdf;base64,{}", encode_base64(&bytes));
    let local_str = display_path.to_string_lossy().to_string();

    // Parse & ingest questions into Table::Questions so One-Click Generator uses them immediately
    let mut added_count = 0usize;
    if !already_cached {
        let extracted_text = extract_pdf_text_lossy(&local_str, &payload.language_code);
        let source_tag = format!("{} {} {}", payload.board_code, payload.year, payload.session_or_set);

        state.with_pool(|pool| {
            if is_key {
                payload.answer_key_pdf_relpath = Some(local_str.clone());
                let key_map = parse_answer_key_text(&extracted_text);
                for (idx, qid) in payload.parsed_question_ids.iter().enumerate() {
                    if let Some(ans) = key_map.get(&(idx + 1)) {
                        if let Some(mut qdoc) = get_json::<QuestionPayload>(pool, Table::Questions, qid)? {
                            qdoc.payload.answer_key = ans.clone();
                            let derived = qdoc.payload.effective_correct_indices();
                            if !derived.is_empty() {
                                qdoc.payload.correct_option_indices = derived;
                            }
                            upsert_json(pool, Table::Questions, qid, 1, &qdoc.payload)?;
                        }
                    }
                }
            } else {
                payload.question_paper_pdf_relpath = Some(local_str.clone());
                let key_text = payload
                    .answer_key_pdf_relpath
                    .as_deref()
                    .filter(|p| PathBuf::from(p).is_file())
                    .map(|p| extract_pdf_text_lossy(p, &payload.language_code))
                    .unwrap_or_default();
                let grade_num = payload.grade_or_exam.parse::<i32>().unwrap_or(12);
                let defaults = BulkImportDefaults {
                    grade_level: grade_num,
                    subject_code: payload.subject_code.clone(),
                    language_code: payload.language_code.clone(),
                    ..BulkImportDefaults::default()
                };
                let parsed = parse_and_align_pyq_pair(&extracted_text, &key_text, &defaults, &source_tag);
                if !parsed.is_empty() {
                    let mut qids = payload.parsed_question_ids.clone();
                    for q in &parsed {
                        let qid = format!("pyq_q_{}", Uuid::new_v4().simple());
                        upsert_json(pool, Table::Questions, &qid, 1, q)?;
                        qids.push(qid);
                        added_count += 1;
                    }
                    payload.parsed_question_ids = qids;
                }
            }
            upsert_json(pool, Table::PyqPapers, &paper_id, 1, &payload)?;
            Ok(())
        })?;
    }

    Ok(FetchedPyqPdfResult {
        paper_id,
        kind,
        resolved_pdf_url: resolved_url,
        local_path: local_str,
        data_url,
        parsed_questions_count: if already_cached {
            payload.parsed_question_ids.len()
        } else {
            added_count
        },
        already_cached,
        watermark_cleaned,
    })
}

#[tauri::command]
pub async fn fetch_pyq_pdf_and_ingest(
    state: State<'_, AppState>,
    paper_id: String,
    pdf_url: Option<String>,
    kind: String,
) -> Result<FetchedPyqPdfResult, AppError> {
    crate::commands::exam_prep_cmd::fetch_pyq_pdf_and_ingest_lan_core(&state, paper_id, pdf_url, kind).await
}

/// Reads a previously fetched PYQ PDF from the local vault as a data URL for instant offline viewing.
/// Prefers the watermark-cleaned copy when available.
pub(crate) fn read_pyq_pdf_data_url_lan_core(state: &AppState, paper_id: String, kind: String) -> Result<String, AppError> {
    let dest = pyq_pdf_dest_path(&state, &paper_id, &kind);
    let clean_dest = pyq_pdf_clean_path(&state, &paper_id, &kind);
    let path = if clean_dest.is_file() {
        clean_dest
    } else if dest.is_file() {
        clean_pyq_pdf_for_display(&dest, &clean_dest).0
    } else {
        return Err(AppError::NotFound("PDF not cached locally yet.".into()));
    };
    let bytes = std::fs::read(&path)?;
    Ok(format!("data:application/pdf;base64,{}", encode_base64(&bytes)))
}

#[tauri::command]
pub fn read_pyq_pdf_data_url(
    state: State<'_, AppState>,
    paper_id: String,
    kind: String,
) -> Result<String, AppError> {
    crate::commands::exam_prep_cmd::read_pyq_pdf_data_url_lan_core(&state, paper_id, kind)
}
