use crate::domain::test_exam::{
    QuestionPayload, SubmissionAnswer, TestExamPayload, TestSubmissionPayload,
};
use crate::engines::ocr_pipeline::rasterize_pdf_to_pngs;
use crate::engines::pdf_exporter::export_simple_a4_pdf;
use crate::engines::test_grader_ocr::grade_ocr_words;
use crate::error::AppError;
use crate::security::audit::record_audit_event;
use crate::security::sanitize::{safe_vault_join, validate_pdf_bytes};
use crate::state::AppState;
use crate::storage::repo::{get_json, index_fts, list_json, upsert_json, JsonDocument, Table};
use chrono::Utc;
use serde_json::json;
use std::path::PathBuf;
use tauri::State;
use uuid::Uuid;

#[tauri::command]
pub fn upsert_question(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: QuestionPayload,
) -> Result<JsonDocument<QuestionPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::Questions, &doc_id, 1, &payload)?;
        index_fts(
            pool,
            "question",
            &doc_id,
            &format!("{} ({})", payload.subject_code, payload.question_type),
            &payload.stem,
            &payload.blooms_level,
        )?;
        get_json(pool, Table::Questions, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Question not found".into()))
    })
}

#[tauri::command]
pub fn list_questions(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    // Keep Test Maker clean with only teacher/custom questions; the 18.5K bulk PYQ
    // JSON bank (`pyq_json_*`) stays strictly inside Exam Prep Studio's generator.
    state.with_pool(|pool| {
        let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT id, schema_version, payload, created_at, updated_at FROM questions
             WHERE id NOT LIKE 'pyq_json_%'",
        )?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let payload_str: String = row.get(2)?;
            if let Ok(payload) = serde_json::from_str::<QuestionPayload>(&payload_str) {
                out.push(JsonDocument {
                    id: row.get(0)?,
                    schema_version: row.get(1)?,
                    payload,
                    created_at: row.get(3)?,
                    updated_at: row.get(4)?,
                });
            }
        }
        Ok(out)
    })
}

#[tauri::command]
pub fn upsert_test_exam(
    state: State<'_, AppState>,
    id: Option<String>,
    payload: TestExamPayload,
) -> Result<JsonDocument<TestExamPayload>, AppError> {
    let doc_id = id.unwrap_or_else(|| Uuid::new_v4().to_string());
    state.with_pool(|pool| {
        upsert_json(pool, Table::TestsExams, &doc_id, 1, &payload)?;
        get_json(pool, Table::TestsExams, &doc_id)?
            .ok_or_else(|| AppError::NotFound("Test exam not found".into()))
    })
}

#[tauri::command]
pub fn list_test_exams(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<TestExamPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::TestsExams))
}

#[tauri::command]
pub fn export_test_pdf(
    state: State<'_, AppState>,
    test_id: String,
    dest_path: String,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let questions: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let mut lines = vec![
            format!(
                "Subject: {} | Max Marks: {} | Time: {} mins",
                test.payload.subject_code, test.payload.max_marks, test.payload.duration_minutes
            ),
            String::new(),
        ];
        let mut q_num = 1;
        let has_section_questions = test
            .payload
            .sections
            .iter()
            .any(|s| !s.question_ids.is_empty());

        let append_question_lines = |lines: &mut Vec<String>, num: usize, q: &JsonDocument<QuestionPayload>| {
            lines.push(format!(
                "Q{}. {} [{} marks | {}]",
                num, q.payload.stem, q.payload.marks, q.payload.blooms_level
            ));
            if !q.payload.options.is_empty() {
                let labels = ["A", "B", "C", "D"];
                for (i, opt) in q.payload.options.iter().take(4).enumerate() {
                    lines.push(format!("    ({}) {}", labels[i], opt));
                }
            }
        };

        if has_section_questions {
            for sec in &test.payload.sections {
                lines.push(format!("--- {} ---", sec.name));
                for qid in &sec.question_ids {
                    if let Some(q) = questions.iter().find(|x| &x.id == qid) {
                        append_question_lines(&mut lines, q_num, q);
                        q_num += 1;
                    }
                }
                lines.push(String::new());
            }
        } else {
            lines.push("--- Section A ---".to_string());
            for q in &questions {
                append_question_lines(&mut lines, q_num, q);
                q_num += 1;
            }
        }
        export_simple_a4_pdf(
            &PathBuf::from(&dest_path),
            &test.payload.title,
            &format!("Exam Date: {}", test.payload.exam_date),
            &lines,
        )?;
        Ok(dest_path)
    })
}

#[tauri::command]
pub fn upload_submission_pdf(
    state: State<'_, AppState>,
    test_id: String,
    student_id: String,
    source_file_path: String,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    let bytes = std::fs::read(&source_file_path)?;
    validate_pdf_bytes(&bytes)?;

    let rel_path = format!(
        "vault/submissions/{}/{}_{}.pdf",
        test_id,
        student_id,
        Uuid::new_v4()
    );
    let dest = safe_vault_join(&state.vault_root, &rel_path)?;
    std::fs::write(&dest, &bytes)?;

    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let sub_id = Uuid::new_v4().to_string();
        let payload = TestSubmissionPayload {
            test_id,
            student_id,
            source_pdf_path: rel_path,
            ocr_languages: vec!["eng".into()],
            review_status: "ocr_pending".into(),
            answers: vec![],
            total_score: 0.0,
            max_score: test.payload.max_marks,
            graded_by: "pending".into(),
            graded_at: None,
            workflow: None,
            page_markups: vec![],
            ocr_engine_used: None,
            detected_scripts: vec![],
        };
        upsert_json(pool, Table::TestSubmissions, &sub_id, 1, &payload)?;
        get_json(pool, Table::TestSubmissions, &sub_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

pub(crate) fn check_indic_ocr_runtime_lan_core() -> Result<crate::engines::ocr_pipeline::OcrRuntimeStatus, AppError> {
    Ok(crate::engines::ocr_pipeline::check_ocr_runtime_status())
}

#[tauri::command]
pub fn check_indic_ocr_runtime() -> Result<crate::engines::ocr_pipeline::OcrRuntimeStatus, AppError> {
    crate::commands::test_ocr_cmd::check_indic_ocr_runtime_lan_core()
}

pub(crate) async fn run_submission_ocr_lan_core(state: &AppState, submission_id: String, languages: Vec<String>, engine: Option<String>) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    let (mut sub, test_qs, pdf_abs) = state.with_pool(|pool| {
        let sub_doc: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        let test: JsonDocument<TestExamPayload> =
            get_json(pool, Table::TestsExams, &sub_doc.payload.test_id)?
                .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let all_q: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let mut qs: Vec<(String, QuestionPayload)> = test
            .payload
            .sections
            .iter()
            .flat_map(|s| s.question_ids.iter())
            .filter_map(|qid| {
                all_q
                    .iter()
                    .find(|q| &q.id == qid)
                    .map(|q| (q.id.clone(), q.payload.clone()))
            })
            .collect();
        if qs.is_empty() {
            qs = all_q
                .iter()
                .map(|q| (q.id.clone(), q.payload.clone()))
                .collect();
        }
        let pdf_path = safe_vault_join(&state.vault_root, &sub_doc.payload.source_pdf_path)?;
        Ok((sub_doc, qs, pdf_path))
    })?;

    let sub_id_clone = submission_id.clone();
    let langs_clone = languages.clone();
    let engine_pref = crate::engines::ocr_pipeline::OcrEnginePreference::from_opt(engine.as_deref());

    let (answers, engine_used, detected_scripts) = tokio::task::spawn_blocking(
        move || -> Result<(Vec<SubmissionAnswer>, String, Vec<String>), AppError> {
            let tmp_dir = std::env::temp_dir().join(format!("mcraft_ocr_{}", sub_id_clone));
            let mut hybrid = if let Ok(pages) = rasterize_pdf_to_pngs(&pdf_abs, &tmp_dir) {
                crate::engines::ocr_pipeline::run_hybrid_indic_ocr(
                    &pages,
                    &langs_clone,
                    engine_pref,
                    &tmp_dir,
                )?
            } else {
                crate::engines::ocr_pipeline::HybridOcrResult {
                    words: Vec::new(),
                    engine_used: "none".into(),
                    detected_scripts: Vec::new(),
                }
            };
            let _ = std::fs::remove_dir_all(&tmp_dir);

            // Fallback: extract embedded PDF text via lopdf + Bhasini normalization if pdftoppm/OCR unavailable
            if hybrid.words.is_empty() {
                let primary_lang = langs_clone.first().map(|s| s.as_str()).unwrap_or("");
                if let Ok(doc) = lopdf::Document::load(&pdf_abs) {
                    let page_nums: Vec<u32> = doc.get_pages().keys().copied().collect();
                    if let Ok(extracted) = doc.extract_text(&page_nums) {
                        let norm = crate::engines::indic_pdf_decoder::normalize_indic_unicode(
                            &extracted,
                            primary_lang,
                        );
                        for (line_idx, line) in norm.lines().enumerate() {
                            for word in line.split_whitespace() {
                                hybrid.words.push(crate::engines::ocr_pipeline::OcrWord {
                                    text: word.to_string(),
                                    confidence: 0.9,
                                    script: primary_lang.to_string(),
                                    page_number: 1,
                                    line_num: line_idx as i32,
                                    left: 0,
                                    top: 0,
                                    width: 0,
                                    height: 0,
                                });
                            }
                        }
                        if !hybrid.words.is_empty() {
                            hybrid.engine_used = "lopdf_unicode".into();
                        }
                    }
                }
            }

            let graded = grade_ocr_words(&hybrid.words, &test_qs);
            Ok((graded, hybrid.engine_used, hybrid.detected_scripts))
        },
    )
    .await
    .map_err(|e| AppError::ExternalTool(format!("OCR task failed: {e}")))??;

    let total: f64 = answers.iter().map(|a| a.proposed_marks).sum();
    sub.payload.ocr_languages = languages;
    sub.payload.answers = answers;
    sub.payload.total_score = total;
    sub.payload.review_status = "needs_review".into();
    sub.payload.ocr_engine_used = Some(engine_used);
    sub.payload.detected_scripts = detected_scripts;

    state.with_pool(|pool| {
        upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &sub.payload)?;
        get_json(pool, Table::TestSubmissions, &submission_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

#[tauri::command]
pub async fn run_submission_ocr(
    state: State<'_, AppState>,
    submission_id: String,
    languages: Vec<String>,
    engine: Option<String>,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    crate::commands::test_ocr_cmd::run_submission_ocr_lan_core(&state, submission_id, languages, engine).await
}

pub(crate) fn save_submission_markups_lan_core(state: &AppState, submission_id: String, page_markups: Vec<crate::domain::ncert::NcertMarkup>) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    state.with_pool(|pool| {
        let mut doc: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        doc.payload.page_markups = page_markups;
        upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &doc.payload)?;
        get_json(pool, Table::TestSubmissions, &submission_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

#[tauri::command]
pub fn save_submission_markups(
    state: State<'_, AppState>,
    submission_id: String,
    page_markups: Vec<crate::domain::ncert::NcertMarkup>,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    crate::commands::test_ocr_cmd::save_submission_markups_lan_core(&state, submission_id, page_markups)
}

pub(crate) fn approve_submission_grade_lan_core(state: &AppState, submission_id: String, answers: Vec<SubmissionAnswer>, teacher_id: String) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    state.with_pool(|pool| {
        let mut sub: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        let total: f64 = answers.iter().map(|a| a.awarded_marks).sum();
        sub.payload.answers = answers;
        sub.payload.total_score = total;
        sub.payload.review_status = "graded".into();
        sub.payload.graded_by = teacher_id.clone();
        sub.payload.graded_at = Some(Utc::now().to_rfc3339());

        upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &sub.payload)?;
        record_audit_event(
            pool,
            "submission_grade_approved",
            &teacher_id,
            &submission_id,
            json!({"total_score": total}),
        )?;
        get_json(pool, Table::TestSubmissions, &submission_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

#[tauri::command]
pub fn approve_submission_grade(
    state: State<'_, AppState>,
    submission_id: String,
    answers: Vec<SubmissionAnswer>,
    teacher_id: String,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    crate::commands::test_ocr_cmd::approve_submission_grade_lan_core(&state, submission_id, answers, teacher_id)
}

pub(crate) fn read_submission_pdf_bytes_lan_core(state: &AppState, submission_id: String) -> Result<Vec<u8>, AppError> {
    let rel_path = state.with_pool(|pool| {
        let sub: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        Ok(sub.payload.source_pdf_path)
    })?;
    let pdf_abs = safe_vault_join(&state.vault_root, &rel_path)?;
    Ok(std::fs::read(&pdf_abs)?)
}

#[tauri::command]
pub fn read_submission_pdf_bytes(
    state: State<'_, AppState>,
    submission_id: String,
) -> Result<Vec<u8>, AppError> {
    crate::commands::test_ocr_cmd::read_submission_pdf_bytes_lan_core(&state, submission_id)
}

#[tauri::command]
pub fn list_submissions(
    state: State<'_, AppState>,
) -> Result<Vec<JsonDocument<TestSubmissionPayload>>, AppError> {
    state.with_pool(|pool| list_json(pool, Table::TestSubmissions))
}

#[derive(Debug, serde::Serialize)]
pub struct OcrWorkbenchBundle {
    pub submissions: Vec<JsonDocument<TestSubmissionPayload>>,
    pub exams: Vec<JsonDocument<TestExamPayload>>,
    pub questions: Vec<JsonDocument<QuestionPayload>>,
    pub students: Vec<JsonDocument<crate::domain::lms::StudentPayload>>,
}

pub(crate) fn get_ocr_workbench_bundle_lan_core(state: &AppState) -> Result<OcrWorkbenchBundle, AppError> {
    state.with_pool(|pool| {
        Ok(OcrWorkbenchBundle {
            submissions: list_json(pool, Table::TestSubmissions)?,
            exams: list_json(pool, Table::TestsExams)?,
            questions: list_json(pool, Table::Questions)?,
            students: list_json(pool, Table::Students)?,
        })
    })
}

#[tauri::command]
pub fn get_ocr_workbench_bundle(
    state: State<'_, AppState>,
) -> Result<OcrWorkbenchBundle, AppError> {
    crate::commands::test_ocr_cmd::get_ocr_workbench_bundle_lan_core(&state)
}

pub(crate) fn populate_submission_manual_sheet_lan_core(state: &AppState, submission_id: String) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    state.with_pool(|pool| {
        let mut sub: JsonDocument<TestSubmissionPayload> =
            get_json(pool, Table::TestSubmissions, &submission_id)?
                .ok_or_else(|| AppError::NotFound("Submission not found".into()))?;
        let test: JsonDocument<TestExamPayload> =
            get_json(pool, Table::TestsExams, &sub.payload.test_id)?
                .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let all_q: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;

        let section_qids: Vec<String> = test
            .payload
            .sections
            .iter()
            .flat_map(|s| s.question_ids.iter().cloned())
            .collect();

        let target_qs: Vec<JsonDocument<QuestionPayload>> = if section_qids.is_empty() {
            all_q
        } else {
            all_q
                .into_iter()
                .filter(|q| section_qids.contains(&q.id))
                .collect()
        };

        let blank_answers: Vec<SubmissionAnswer> = target_qs
            .into_iter()
            .map(|q| SubmissionAnswer {
                question_id: q.id,
                page_number: 1,
                extracted_text: String::new(),
                ocr_confidence: 1.0,
                proposed_marks: 0.0,
                awarded_marks: 0.0,
                max_marks: q.payload.marks,
                teacher_comment: String::new(),
            })
            .collect();

        sub.payload.answers = blank_answers;
        sub.payload.review_status = "needs_review".into();
        upsert_json(pool, Table::TestSubmissions, &submission_id, 1, &sub.payload)?;
        get_json(pool, Table::TestSubmissions, &submission_id)?
            .ok_or_else(|| AppError::NotFound("Submission not found".into()))
    })
}

#[tauri::command]
pub fn populate_submission_manual_sheet(
    state: State<'_, AppState>,
    submission_id: String,
) -> Result<JsonDocument<TestSubmissionPayload>, AppError> {
    crate::commands::test_ocr_cmd::populate_submission_manual_sheet_lan_core(&state, submission_id)
}

fn csv_escape(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

#[tauri::command]
pub fn export_marksheet_csv(
    state: State<'_, AppState>,
    blind_grading: bool,
) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let submissions: Vec<JsonDocument<TestSubmissionPayload>> =
            list_json(pool, Table::TestSubmissions)?;
        let students: Vec<JsonDocument<crate::domain::lms::StudentPayload>> =
            list_json(pool, Table::Students)?;

        let mut lines = vec![
            "Submission ID,Student / Blind Code,Review Status,Workflow Stage,Awarded Marks,Max Marks"
                .to_string(),
        ];

        for s in submissions {
            let ident = if blind_grading {
                format!("EVAL-{}", s.id.chars().take(6).collect::<String>())
            } else if let Some(stu) = students.iter().find(|st| st.id == s.payload.student_id) {
                format!("{} ({})", stu.payload.full_name, stu.payload.roll_no)
            } else {
                s.payload.student_id.clone()
            };
            let stage = s
                .payload
                .workflow
                .as_ref()
                .map(|w| w.stage.as_str())
                .unwrap_or("in_marking");

            lines.push(format!(
                "{},{},{},{},{},{}",
                csv_escape(&s.id),
                csv_escape(&ident),
                csv_escape(&s.payload.review_status),
                csv_escape(stage),
                s.payload.total_score,
                s.payload.max_score
            ));
        }

        Ok(lines.join("\n"))
    })
}

#[derive(Debug, serde::Serialize)]
pub struct QuestionBankSummary {
    pub total_questions: usize,
    pub total_marks: f64,
    pub competency_marks: f64,
    pub competency_pct: u32,
    pub compliant_cbse_50pct: bool,
}

#[tauri::command]
pub fn get_question_bank_summary(
    state: State<'_, AppState>,
) -> Result<QuestionBankSummary, AppError> {
    state.with_pool(|pool| {
        let questions: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let total_questions = questions.len();
        let mut total_marks = 0.0;
        let mut competency_marks = 0.0;

        for q in &questions {
            total_marks += q.payload.marks;
            if matches!(
                q.payload.question_type.as_str(),
                "mcq_single" | "mcq_multi" | "assertion_reason" | "case_study" | "match_following"
            ) {
                competency_marks += q.payload.marks;
            }
        }

        let competency_pct = if total_marks > 0.0 {
            ((competency_marks / total_marks) * 100.0).round() as u32
        } else {
            0
        };

        Ok(QuestionBankSummary {
            total_questions,
            total_marks,
            competency_marks,
            competency_pct,
            compliant_cbse_50pct: competency_pct >= 50,
        })
    })
}

fn parse_google_translate_segments(body: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid translation JSON: {e}"))?;
    let segments = val
        .get(0)
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Translation response missing segments array".to_string())?;
    let mut out = String::new();
    for seg in segments {
        if let Some(part) = seg.get(0).and_then(|s| s.as_str()) {
            out.push_str(part);
        }
    }
    if out.is_empty() {
        Err("Empty translation output".to_string())
    } else {
        Ok(out)
    }
}

fn parse_mymemory_response(body: &str) -> Result<String, String> {
    let val: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Invalid MyMemory JSON: {e}"))?;
    let status = val.get("responseStatus").and_then(|v| v.as_i64()).unwrap_or(0);
    if status != 200 {
        let details = val
            .get("responseDetails")
            .and_then(|v| v.as_str())
            .unwrap_or("MyMemory returned non-200 status");
        return Err(details.to_string());
    }
    let translated = val
        .get("responseData")
        .and_then(|d| d.get("translatedText"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Empty MyMemory translation".to_string())?;
    Ok(translated)
}

fn detect_script_lang(text: &str) -> &'static str {
    for ch in text.chars() {
        match ch as u32 {
            0x0900..=0x097F => return "hi",
            0x0C80..=0x0CFF => return "kn",
            0x0B80..=0x0BFF => return "ta",
            0x0C00..=0x0C7F => return "te",
            0x0980..=0x09FF => return "bn",
            0x0A80..=0x0AFF => return "gu",
            0x0D00..=0x0D7F => return "ml",
            0x0A00..=0x0A7F => return "pa",
            0x0B00..=0x0B7F => return "or",
            0x0600..=0x06FF => return "ur",
            _ => {}
        }
    }
    "en"
}

fn to_sarvam_lang_code(short: &str) -> String {
    match short {
        "or" => "od-IN".to_string(),
        other if other.contains('-') => other.to_string(),
        other => format!("{other}-IN"),
    }
}

fn read_sarvam_key_from_pool(pool: &crate::storage::db::DbPool) -> Option<String> {
    let conn = pool.get().ok()?;
    let mut stmt = conn
        .prepare("SELECT payload FROM app_settings WHERE key = 'sarvam_api_key'")
        .ok()?;
    let mut rows = stmt.query([]).ok()?;
    let row = rows.next().ok()??;
    let raw: String = row.get(0).ok()?;
    let key = serde_json::from_str::<String>(&raw).unwrap_or(raw);
    let trimmed = key.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

fn resolve_indic_bridge_script() -> Option<std::path::PathBuf> {
    let candidates = [
        std::path::PathBuf::from("vendor/indic-transliterate-bridge.mjs"),
        std::path::PathBuf::from("../vendor/indic-transliterate-bridge.mjs"),
        std::path::PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../vendor/indic-transliterate-bridge.mjs"
        )),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn offline_transliterate_via_indic_onnx(text: &str, to_lang: &str) -> Option<String> {
    let script = resolve_indic_bridge_script()?;
    let out = std::process::Command::new("node")
        .arg(script)
        .arg(to_lang)
        .arg(text)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let res = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if res.is_empty() {
        None
    } else {
        Some(res)
    }
}

fn translate_text_via_rust_translate(
    text: &str,
    from_lang: &str,
    to_lang: &str,
    sarvam_key: Option<&str>,
) -> Result<String, AppError> {
    let trimmed = text.trim();
    if trimmed.is_empty() || !trimmed.chars().any(|c| c.is_alphabetic()) {
        return Ok(text.to_string());
    }
    let detected = detect_script_lang(trimmed);
    let mm_from = if !from_lang.is_empty() && from_lang != "auto" && from_lang != to_lang && detected == from_lang {
        from_lang.to_string()
    } else {
        detected.to_string()
    };

    if mm_from == to_lang {
        return Ok(text.to_string());
    }

    let encoded: String = url::form_urlencoded::byte_serialize(trimmed.as_bytes()).collect();
    let to = to_lang.to_string();
    let trimmed_owned = trimmed.to_string();
    let sarvam_opt = sarvam_key.map(|s| s.to_string());
    let is_single_line = !trimmed.contains('\n') && !trimmed.contains(". ");

    let handle = std::thread::spawn(move || -> Result<String, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;

        // 0. If Sarvam AI key is configured, call Sarvam AI directly from Rust (bypasses browser CORS)
        if let Some(api_key) = sarvam_opt {
            let target_code = to_sarvam_lang_code(&to);
            let input_text = trimmed_owned.clone();
            let sarvam_res = rt.block_on(async move {
                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(15))
                    .build()
                    .map_err(|e| e.to_string())?;
                let resp = client
                    .post("https://api.sarvam.ai/translate")
                    .header("api-subscription-key", api_key)
                    .json(&json!({
                        "input": input_text,
                        "source_language_code": "auto",
                        "target_language_code": target_code
                    }))
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !resp.status().is_success() {
                    return Err(format!("Sarvam AI HTTP {}", resp.status().as_u16()));
                }
                let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
                body.get("translated_text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Empty Sarvam AI response".to_string())
            });
            if let Ok(res) = sarvam_res {
                return Ok(res);
            }
        }

        // 1. Try rust_translate::translate safely (catching any .unwrap() panic on 429 HTML)
        if is_single_line {
            let enc_clone = encoded.clone();
            let to_clone = to.clone();
            let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                rt.block_on(async move {
                    rust_translate::translate(&enc_clone, "auto", &to_clone)
                        .await
                        .map_err(|e| e.to_string())
                })
            }));
            if let Ok(Ok(res)) = attempt {
                if !res.trim().is_empty() {
                    return Ok(res);
                }
            }
        }

        // 2. Fallback to Google multi-segment + MyMemory API (when Google returns HTTP 429)
        rt.block_on(async move {
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(12))
                .user_agent("Mozilla/5.0")
                .build()
                .map_err(|e| e.to_string())?;

            let g_url = format!(
                "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={}&dt=t&q={}",
                to, encoded
            );
            if let Ok(resp) = client.get(&g_url).send().await {
                if resp.status().is_success() {
                    let body = resp.text().await.unwrap_or_default();
                    if let Ok(joined) = parse_google_translate_segments(&body) {
                        return Ok(joined);
                    }
                }
            }

            let mm_url = format!(
                "https://api.mymemory.translated.net/get?q={}&langpair={}|{}",
                encoded, mm_from, to
            );
            let resp = client.get(&mm_url).send().await.map_err(|e| e.to_string())?;
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            if status.is_success() {
                if let Ok(res) = parse_mymemory_response(&body) {
                    return Ok(res);
                }
            }

            // 3. Offline ONNX IndicXlit fallback (@cloudrumbles/indic-transliterate) — zero rate limits
            if let Some(offline_res) = offline_transliterate_via_indic_onnx(&trimmed_owned, &to) {
                return Ok(offline_res);
            }
            Err(format!("Translation failed (HTTP {})", status.as_u16()))
        })
    });

    handle
        .join()
        .map_err(|_| AppError::Network("Translation worker thread panicked".into()))?
        .map_err(|e| AppError::Network(format!("Translation failed: {e}")))
}

pub(crate) async fn translate_test_question_lan_core(state: &AppState, question_id: String, target_lang: String, save_as_copy: bool) -> Result<JsonDocument<QuestionPayload>, AppError> {
    let (mut q, sarvam_key): (JsonDocument<QuestionPayload>, Option<String>) =
        state.with_pool(|pool| {
            let q_doc = get_json(pool, Table::Questions, &question_id)?
                .ok_or_else(|| AppError::NotFound("Question not found".into()))?;
            let sk = read_sarvam_key_from_pool(pool);
            Ok((q_doc, sk))
        })?;

    let translated_q = tokio::task::spawn_blocking(move || -> Result<JsonDocument<QuestionPayload>, AppError> {
        let sk = sarvam_key.as_deref();
        q.payload.stem = translate_text_via_rust_translate(&q.payload.stem, "auto", &target_lang, sk)?;
        let mut translated_opts = Vec::with_capacity(q.payload.options.len());
        for opt in &q.payload.options {
            translated_opts.push(translate_text_via_rust_translate(opt, "auto", &target_lang, sk)?);
        }
        q.payload.options = translated_opts;
        q.payload.language_code = target_lang;
        Ok(q)
    })
    .await
    .map_err(|e| AppError::Network(format!("Translation task failed: {e}")))??;

    let target_id = if save_as_copy {
        Uuid::new_v4().to_string()
    } else {
        translated_q.id.clone()
    };

    state.with_pool(|pool| {
        upsert_json(pool, Table::Questions, &target_id, 1, &translated_q.payload)?;
        get_json(pool, Table::Questions, &target_id)?
            .ok_or_else(|| AppError::NotFound("Question not found".into()))
    })
}

#[tauri::command]
pub async fn translate_test_question(
    state: State<'_, AppState>,
    question_id: String,
    target_lang: String,
    save_as_copy: bool,
) -> Result<JsonDocument<QuestionPayload>, AppError> {
    crate::commands::test_ocr_cmd::translate_test_question_lan_core(&state, question_id, target_lang, save_as_copy).await
}

pub(crate) async fn translate_entire_test_paper_lan_core(state: &AppState, test_id: String, target_lang: String) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    let (mut test, all_q, sarvam_key) = state.with_pool(|pool| {
        let t: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
        let sk = read_sarvam_key_from_pool(pool);
        Ok((t, qs, sk))
    })?;

    let (updated_test, updated_questions) = tokio::task::spawn_blocking(
        move || -> Result<(JsonDocument<TestExamPayload>, Vec<JsonDocument<QuestionPayload>>), AppError> {
            let sk = sarvam_key.as_deref();
            test.payload.title =
                translate_text_via_rust_translate(&test.payload.title, "auto", &target_lang, sk)?;

            let mut updated_qs = Vec::with_capacity(all_q.len());
            for mut q in all_q {
                q.payload.stem =
                    translate_text_via_rust_translate(&q.payload.stem, "auto", &target_lang, sk)?;
                let mut opts = Vec::with_capacity(q.payload.options.len());
                for opt in &q.payload.options {
                    opts.push(translate_text_via_rust_translate(opt, "auto", &target_lang, sk)?);
                }
                q.payload.options = opts;
                q.payload.language_code = target_lang.clone();
                updated_qs.push(q);
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
            Ok((test, updated_qs))
        },
    )
    .await
    .map_err(|e| AppError::Network(format!("Paper translation task failed: {e}")))??;

    state.with_pool(|pool| {
        upsert_json(pool, Table::TestsExams, &updated_test.id, 1, &updated_test.payload)?;
        for q in &updated_questions {
            upsert_json(pool, Table::Questions, &q.id, 1, &q.payload)?;
        }
        list_json(pool, Table::Questions)
    })
}

#[tauri::command]
pub async fn translate_entire_test_paper(
    state: State<'_, AppState>,
    test_id: String,
    target_lang: String,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    crate::commands::test_ocr_cmd::translate_entire_test_paper_lan_core(&state, test_id, target_lang).await
}

pub(crate) fn collect_exam_questions(
    pool: &crate::storage::db::DbPool,
    test: &TestExamPayload,
) -> Result<Vec<(String, QuestionPayload)>, AppError> {
    let all_q: Vec<JsonDocument<QuestionPayload>> = list_json(pool, Table::Questions)?;
    let mut picked: Vec<(String, QuestionPayload)> = Vec::new();
    for sec in &test.sections {
        for qid in &sec.question_ids {
            if let Some(q) = all_q.iter().find(|x| &x.id == qid) {
                if !picked.iter().any(|(id, _)| id == &q.id) {
                    picked.push((q.id.clone(), q.payload.clone()));
                }
            }
        }
    }
    if picked.is_empty() {
        picked = all_q.into_iter().map(|q| (q.id, q.payload)).collect();
    }
    Ok(picked)
}

pub(crate) fn parse_bulk_questions_text_lan_core(raw_text: String, defaults: Option<crate::engines::question_parser::BulkImportDefaults>) -> Result<crate::engines::question_parser::BulkParseResult, AppError> {
    let defs = defaults.unwrap_or_default();
    Ok(crate::engines::question_parser::parse_bulk_questions_text(
        &raw_text, &defs,
    ))
}

#[tauri::command]
pub fn parse_bulk_questions_text(
    raw_text: String,
    defaults: Option<crate::engines::question_parser::BulkImportDefaults>,
) -> Result<crate::engines::question_parser::BulkParseResult, AppError> {
    crate::commands::test_ocr_cmd::parse_bulk_questions_text_lan_core(raw_text, defaults)
}

pub(crate) fn commit_bulk_questions_lan_core(state: &AppState, questions: Vec<QuestionPayload>) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    state.with_pool(|pool| {
        let mut created = Vec::with_capacity(questions.len());
        for payload in questions {
            let doc_id = Uuid::new_v4().to_string();
            upsert_json(pool, Table::Questions, &doc_id, 1, &payload)?;
            index_fts(
                pool,
                "question",
                &doc_id,
                &format!("{} ({})", payload.subject_code, payload.question_type),
                &payload.stem,
                &payload.blooms_level,
            )?;
            if let Some(doc) = get_json(pool, Table::Questions, &doc_id)? {
                created.push(doc);
            }
        }
        Ok(created)
    })
}

#[tauri::command]
pub fn commit_bulk_questions(
    state: State<'_, AppState>,
    questions: Vec<QuestionPayload>,
) -> Result<Vec<JsonDocument<QuestionPayload>>, AppError> {
    crate::commands::test_ocr_cmd::commit_bulk_questions_lan_core(&state, questions)
}

pub(crate) fn import_refloow_json_questions_lan_core(json_text: String, defaults: Option<crate::engines::question_parser::BulkImportDefaults>) -> Result<crate::engines::question_parser::BulkParseResult, AppError> {
    let defs = defaults.unwrap_or_default();
    crate::engines::question_parser::parse_refloow_json_questions(&json_text, &defs)
        .map_err(AppError::Validation)
}

#[tauri::command]
pub fn import_refloow_json_questions(
    json_text: String,
    defaults: Option<crate::engines::question_parser::BulkImportDefaults>,
) -> Result<crate::engines::question_parser::BulkParseResult, AppError> {
    crate::commands::test_ocr_cmd::import_refloow_json_questions_lan_core(json_text, defaults)
}

pub(crate) fn export_exam_json_lan_core(state: &AppState, test_id: String) -> Result<String, AppError> {
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs = collect_exam_questions(pool, &test.payload)?;
        let payloads: Vec<QuestionPayload> = qs.into_iter().map(|(_, p)| p).collect();
        let refloow = crate::engines::question_parser::emit_refloow_json(&payloads);
        serde_json::to_string_pretty(&refloow)
            .map_err(|e| AppError::Validation(format!("JSON serialization failed: {e}")))
    })
}

#[tauri::command]
pub fn export_exam_json(state: State<'_, AppState>, test_id: String) -> Result<String, AppError> {
    crate::commands::test_ocr_cmd::export_exam_json_lan_core(&state, test_id)
}

pub(crate) fn start_interactive_quiz_session_lan_core(state: &AppState, test_id: String, seed: Option<u64>) -> Result<crate::engines::quiz_engine::QuizSession, AppError> {
    let actual_seed = seed.unwrap_or_else(|| Utc::now().timestamp_millis() as u64);
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs = collect_exam_questions(pool, &test.payload)?;
        Ok(crate::engines::quiz_engine::build_quiz_session(
            &test.id,
            &test.payload.title,
            &qs,
            &test.payload.quiz_config,
            actual_seed,
        ))
    })
}

#[tauri::command]
pub fn start_interactive_quiz_session(
    state: State<'_, AppState>,
    test_id: String,
    seed: Option<u64>,
) -> Result<crate::engines::quiz_engine::QuizSession, AppError> {
    crate::commands::test_ocr_cmd::start_interactive_quiz_session_lan_core(&state, test_id, seed)
}

pub(crate) fn grade_interactive_quiz_attempt_lan_core(state: &AppState, test_id: String, seed: u64, answers: Vec<crate::engines::quiz_engine::QuizAnswerSubmission>, student_id: Option<String>) -> Result<crate::engines::quiz_engine::QuizAttemptResult, AppError> {
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs = collect_exam_questions(pool, &test.payload)?;
        let session = crate::engines::quiz_engine::build_quiz_session(
            &test.id,
            &test.payload.title,
            &qs,
            &test.payload.quiz_config,
            seed,
        );
        let result = crate::engines::quiz_engine::score_quiz_attempt(&session, &answers);

        if let Some(sid) = student_id.filter(|s| !s.trim().is_empty()) {
            let sub_id = Uuid::new_v4().to_string();
            let sub_answers: Vec<SubmissionAnswer> = result
                .grades
                .iter()
                .map(|g| {
                    let submitted_txt = answers
                        .iter()
                        .find(|a| a.question_id == g.question_id)
                        .and_then(|a| a.text_answer.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    SubmissionAnswer {
                        question_id: g.question_id.clone(),
                        page_number: 1,
                        extracted_text: if let Some(txt) = submitted_txt {
                            format!("Answer: {txt}")
                        } else {
                            format!(
                                "Selected: {}",
                                QuestionPayload::format_answer_key(&g.selected_indices)
                            )
                        },
                        ocr_confidence: 1.0,
                        proposed_marks: g.earned_marks,
                        awarded_marks: g.earned_marks,
                        max_marks: g.max_marks,
                        teacher_comment: format!("Interactive quiz: {}", g.status),
                    }
                })
                .collect();
            let sub_payload = TestSubmissionPayload {
                test_id: test.id.clone(),
                student_id: sid,
                source_pdf_path: String::new(),
                ocr_languages: vec!["eng".into()],
                review_status: "graded".into(),
                answers: sub_answers,
                total_score: result.earned_marks,
                max_score: result.max_marks,
                graded_by: "interactive_quiz_engine".into(),
                graded_at: Some(Utc::now().to_rfc3339()),
                workflow: None,
                page_markups: vec![],
                ocr_engine_used: Some("interactive_quiz".into()),
                detected_scripts: vec![],
            };
            upsert_json(pool, Table::TestSubmissions, &sub_id, 1, &sub_payload)?;
        }

        Ok(result)
    })
}

#[tauri::command]
pub fn grade_interactive_quiz_attempt(
    state: State<'_, AppState>,
    test_id: String,
    seed: u64,
    answers: Vec<crate::engines::quiz_engine::QuizAnswerSubmission>,
    student_id: Option<String>,
) -> Result<crate::engines::quiz_engine::QuizAttemptResult, AppError> {
    crate::commands::test_ocr_cmd::grade_interactive_quiz_attempt_lan_core(&state, test_id, seed, answers, student_id)
}

#[tauri::command]
pub fn export_standalone_quiz_html(
    state: State<'_, AppState>,
    test_id: String,
    output_path: String,
) -> Result<String, AppError> {
    let html = state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs = collect_exam_questions(pool, &test.payload)?;
        Ok(crate::engines::standalone_quiz_html::compile_standalone_quiz_html(
            &test.payload.title,
            &test.payload.subject_code,
            &test.payload.exam_date,
            &qs,
            &test.payload.quiz_config,
        ))
    })?;
    let out = PathBuf::from(&output_path);
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out, html)?;
    Ok(output_path)
}

#[tauri::command]
pub fn export_shuffled_exam_sets_pdf(
    state: State<'_, AppState>,
    test_id: String,
    set_labels: Vec<String>,
    output_dir: String,
) -> Result<Vec<String>, AppError> {
    let labels = if set_labels.is_empty() {
        vec!["Set A".to_string(), "Set B".to_string(), "Set C".to_string()]
    } else {
        set_labels
    };
    state.with_pool(|pool| {
        let test: JsonDocument<TestExamPayload> = get_json(pool, Table::TestsExams, &test_id)?
            .ok_or_else(|| AppError::NotFound("Test not found".into()))?;
        let qs = collect_exam_questions(pool, &test.payload)?;
        let out_root = PathBuf::from(&output_dir);
        std::fs::create_dir_all(&out_root)?;

        let mut cfg = test.payload.quiz_config.clone();
        cfg.shuffle_questions = true;
        cfg.shuffle_options = true;

        let safe_base: String = test
            .payload
            .title
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let mut generated = Vec::new();

        for label in labels {
            let seed = crate::engines::quiz_engine::derive_set_seed(&test.id, &label);
            let session = crate::engines::quiz_engine::build_quiz_session(
                &test.id,
                &format!("{} — {}", test.payload.title, label),
                &qs,
                &cfg,
                seed,
            );
            let safe_label: String = label
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();

            // Question Paper PDF
            let mut paper_lines = vec![
                format!(
                    "{} | Subject: {} | Max Marks: {} | Time: {} mins",
                    label, test.payload.subject_code, session.max_marks, test.payload.duration_minutes
                ),
                String::new(),
            ];
            let mut key_lines = vec![
                format!("Answer Key — {} | Subject: {}", label, test.payload.subject_code),
                String::new(),
            ];

            for sq in &session.questions {
                paper_lines.push(format!(
                    "Q{}. {} [{} marks]",
                    sq.display_number, sq.stem, sq.marks
                ));
                if let Some(code) = &sq.code_block {
                    for cline in code.lines() {
                        paper_lines.push(format!("    | {}", cline));
                    }
                }
                for (oi, opt) in sq.options.iter().enumerate() {
                    let letter = ((b'A' + (oi % 26) as u8) as char).to_string();
                    paper_lines.push(format!("    ({}) {}", letter, opt));
                }
                paper_lines.push(String::new());

                let key_str = if sq.correct_option_indices.is_empty() {
                    "—".to_string()
                } else {
                    QuestionPayload::format_answer_key(&sq.correct_option_indices)
                };
                key_lines.push(format!(
                    "Q{}. {} [{} marks]{}",
                    sq.display_number,
                    key_str,
                    sq.marks,
                    sq.explanation
                        .as_deref()
                        .map(|e| format!(" — {}", e))
                        .unwrap_or_default()
                ));
            }

            let paper_path = out_root.join(format!("{}_{}.pdf", safe_base, safe_label));
            export_simple_a4_pdf(
                &paper_path,
                &format!("{} ({})", test.payload.title, label),
                &format!("Exam Date: {} | Seed: {}", test.payload.exam_date, seed),
                &paper_lines,
            )?;
            generated.push(paper_path.to_string_lossy().to_string());

            let key_path = out_root.join(format!("{}_{}_AnswerKey.pdf", safe_base, safe_label));
            export_simple_a4_pdf(
                &key_path,
                &format!("{} ({}) — Answer Key", test.payload.title, label),
                &format!("Exam Date: {} | Seed: {}", test.payload.exam_date, seed),
                &key_lines,
            )?;
            generated.push(key_path.to_string_lossy().to_string());
        }

        Ok(generated)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_google_translate_multi_segment_and_error_handling() {
        let multi = r#"[[["पहला वाक्य। ","First sentence. ",null,null,1],["दूसरा वाक्य।","Second sentence.",null,null,1]],null,"en"]"#;
        let parsed = parse_google_translate_segments(multi).unwrap();
        assert_eq!(parsed, "पहला वाक्य। दूसरा वाक्य।");

        // Rate-limit HTML must return Err instead of panicking
        assert!(parse_google_translate_segments("<html>429 Too Many Requests</html>").is_err());

        let mm_ok = r#"{"responseData":{"translatedText":"द्विघात समीकरण"},"responseStatus":200}"#;
        assert_eq!(parse_mymemory_response(mm_ok).unwrap(), "द्विघात समीकरण");
        assert!(parse_mymemory_response(r#"{"responseStatus":429,"responseDetails":"Limit"}"#).is_err());
    }
}
