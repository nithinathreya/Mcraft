//! Bidirectional QuML (Question Markup Language) JSON Codec (Sunbird ED InQuiry pattern).
//! Preserves KaTeX expressions, Indic Unicode, Bloom's taxonomy level, NCERT LO / competency code,
//! and NCERT chapter links with clear row-level validation errors on import.

use crate::domain::test_exam::{QuestionDiagram, QuestionPayload};
use crate::error::AppError;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QumlOption {
    pub label: String,
    pub value: usize,
    #[serde(default)]
    pub is_correct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QumlItem {
    pub identifier: String,
    pub name: String,
    pub primary_category: String, // "Multiple Choice Question" | "Short Answer Question" | etc.
    pub q_type: String, // "mcq_single" | "mcq_multi" | "numerical" | "subjective" | "match" | "assertion_reason"
    pub mime_type: String, // "application/vnd.ekstep.quml-archive" / "application/json"
    pub body: String,
    #[serde(default)]
    pub options: Vec<QumlOption>,
    #[serde(default)]
    pub answer: Value,
    #[serde(default)]
    pub solutions: Vec<String>,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default = "default_marks")]
    pub max_score: f64,
    #[serde(default)]
    pub difficulty: String,
    #[serde(default)]
    pub blooms_level: String,
    #[serde(default)]
    pub competency_code: Option<String>,
    #[serde(default)]
    pub ncert_chapter_id: Option<String>,
    #[serde(default)]
    pub grade_level: i32,
    #[serde(default)]
    pub subject_code: String,
    #[serde(default)]
    pub language_code: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub matching_pairs: Vec<(String, String)>,
    #[serde(default)]
    pub diagram: Option<QuestionDiagram>,
    #[serde(default)]
    pub solution_diagram: Option<QuestionDiagram>,
}

fn default_marks() -> f64 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QumlQuestionSet {
    pub quml_version: String,
    pub identifier: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub primary_category: String,
    #[serde(default)]
    pub board_code: Option<String>,
    #[serde(default)]
    pub grade_level: Option<i32>,
    #[serde(default)]
    pub subject_code: Option<String>,
    pub generated_at: String,
    pub items: Vec<QumlItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QumlImportRowError {
    pub row_index: usize,
    pub identifier: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QumlImportResult {
    pub valid_questions: Vec<QuestionPayload>,
    pub errors: Vec<QumlImportRowError>,
}

fn map_qtype_to_category(qtype: &str) -> &'static str {
    match qtype {
        "mcq_single" | "mcq_multi" => "Multiple Choice Question",
        "assertion_reason" => "Assertion-Reason Question",
        "match" => "Match the Following",
        "numerical" => "Numerical Response Question",
        _ => "Subjective Question",
    }
}

/// Exports MCraft `(id, QuestionPayload)` items into a QuML v1.1-compatible JSON envelope.
pub fn export_questions_to_quml(
    set_id: &str,
    set_name: &str,
    board_code: Option<&str>,
    grade_level: Option<i32>,
    subject_code: Option<&str>,
    questions: &[(String, QuestionPayload)],
) -> QumlQuestionSet {
    let items = questions
        .iter()
        .enumerate()
        .map(|(idx, (qid, q))| {
            let correct_indices = q.effective_correct_indices();
            let options: Vec<QumlOption> = q
                .options
                .iter()
                .enumerate()
                .map(|(opt_idx, text)| QumlOption {
                    label: text.clone(),
                    value: opt_idx,
                    is_correct: correct_indices.contains(&opt_idx),
                })
                .collect();

            let answer = match q.question_type.as_str() {
                "numerical" => json!({
                    "value": q.numerical_answer,
                    "tolerance": q.numerical_tolerance.unwrap_or(0.0),
                    "key": q.answer_key
                }),
                "match" => json!({
                    "pairs": q.matching_pairs,
                    "key": q.answer_key
                }),
                _ => json!({
                    "indices": correct_indices,
                    "key": q.answer_key
                }),
            };

            let solutions = q
                .explanation
                .as_deref()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| vec![s.to_string()])
                .unwrap_or_default();

            QumlItem {
                identifier: qid.clone(),
                name: format!("Q{}", idx + 1),
                primary_category: map_qtype_to_category(&q.question_type).to_string(),
                q_type: q.question_type.clone(),
                mime_type: "application/vnd.ekstep.quml-item".to_string(),
                body: q.stem.clone(),
                options,
                answer,
                solutions,
                hints: Vec::new(),
                max_score: q.marks,
                difficulty: q.difficulty.clone(),
                blooms_level: q.blooms_level.clone(),
                competency_code: q.ncert_lo_code.clone(),
                ncert_chapter_id: q.ncert_chapter_id.clone(),
                grade_level: q.grade_level,
                subject_code: q.subject_code.clone(),
                language_code: q.language_code.clone(),
                tags: q.tags.clone(),
                matching_pairs: q.matching_pairs.clone(),
                diagram: q.diagram.clone(),
                solution_diagram: q.solution_diagram.clone(),
            }
        })
        .collect();

    QumlQuestionSet {
        quml_version: "1.1".to_string(),
        identifier: set_id.to_string(),
        name: set_name.to_string(),
        description: "Exported from MCraft offline Question Bank".to_string(),
        primary_category: "Question Set".to_string(),
        board_code: board_code.map(String::from),
        grade_level,
        subject_code: subject_code.map(String::from),
        generated_at: Utc::now().to_rfc3339(),
        items,
    }
}

/// Parses and validates a QuML JSON string into MCraft `QuestionPayload` rows,
/// collecting row-level validation errors without aborting valid rows.
pub fn import_questions_from_quml(raw_json: &str) -> Result<QumlImportResult, AppError> {
    let parsed: QumlQuestionSet = serde_json::from_str(raw_json)
        .map_err(|e| AppError::Validation(format!("Invalid QuML JSON envelope: {e}")))?;

    let mut valid_questions = Vec::new();
    let mut errors = Vec::new();

    for (idx, item) in parsed.items.iter().enumerate() {
        let stem = item.body.trim().to_string();
        if stem.is_empty() {
            errors.push(QumlImportRowError {
                row_index: idx,
                identifier: item.identifier.clone(),
                message: "Question body is empty.".into(),
            });
            continue;
        }
        if item.max_score <= 0.0 || !item.max_score.is_finite() {
            errors.push(QumlImportRowError {
                row_index: idx,
                identifier: item.identifier.clone(),
                message: "max_score must be a positive finite number.".into(),
            });
            continue;
        }

        let qtype = match item.q_type.as_str() {
            "mcq_single" | "mcq_multi" | "numerical" | "subjective" | "match"
            | "assertion_reason" => item.q_type.clone(),
            _ => {
                if item.options.len() >= 2 {
                    "mcq_single".to_string()
                } else {
                    "subjective".to_string()
                }
            }
        };

        let options: Vec<String> = item.options.iter().map(|o| o.label.clone()).collect();
        let mut correct_indices: Vec<usize> = item
            .options
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_correct)
            .map(|(i, _)| i)
            .collect();

        if correct_indices.is_empty() {
            if let Some(arr) = item.answer.get("indices").and_then(|v| v.as_array()) {
                for v in arr {
                    if let Some(i) = v.as_u64() {
                        correct_indices.push(i as usize);
                    }
                }
            }
        }
        correct_indices.sort_unstable();
        correct_indices.dedup();

        if matches!(qtype.as_str(), "mcq_single" | "mcq_multi") && options.len() < 2 {
            errors.push(QumlImportRowError {
                row_index: idx,
                identifier: item.identifier.clone(),
                message: "MCQ items require at least 2 options.".into(),
            });
            continue;
        }

        let answer_key = item
            .answer
            .get("key")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if !correct_indices.is_empty() {
                    QuestionPayload::format_answer_key(&correct_indices)
                } else {
                    item.solutions.first().cloned().unwrap_or_default()
                }
            });

        let numerical_answer = item
            .answer
            .get("value")
            .and_then(|v| v.as_f64());
        let numerical_tolerance = item
            .answer
            .get("tolerance")
            .and_then(|v| v.as_f64());

        let matching_pairs = if !item.matching_pairs.is_empty() {
            item.matching_pairs.clone()
        } else {
            item.answer
                .get("pairs")
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default()
        };

        let difficulty = match item.difficulty.as_str() {
            "easy" | "medium" | "hard" => item.difficulty.clone(),
            _ => "medium".to_string(),
        };

        let explanation = item.solutions.first().cloned();
        let grade_level = if item.grade_level > 0 {
            item.grade_level
        } else {
            parsed.grade_level.unwrap_or(10)
        };
        let subject_code = if !item.subject_code.trim().is_empty() {
            item.subject_code.clone()
        } else {
            parsed.subject_code.clone().unwrap_or_else(|| "GEN".into())
        };
        let language_code = if !item.language_code.trim().is_empty() {
            item.language_code.clone()
        } else {
            "en".to_string()
        };

        valid_questions.push(QuestionPayload {
            grade_level,
            subject_code,
            question_type: qtype,
            difficulty,
            blooms_level: if item.blooms_level.is_empty() {
                "understand".into()
            } else {
                item.blooms_level.clone()
            },
            language_code,
            ncert_chapter_id: item.ncert_chapter_id.clone(),
            marks: item.max_score,
            stem,
            options,
            answer_key,
            rubric_keywords: Vec::new(),
            version: 1,
            status: "ready".into(),
            parent_question_id: None,
            correct_option_indices: correct_indices,
            code_block: None,
            code_language: None,
            explanation,
            image_relpath: None,
            bank_id: None,
            category_id: None,
            tags: item.tags.clone(),
            ncert_lo_code: item.competency_code.clone(),
            secondary_language_code: None,
            secondary_stem: None,
            secondary_options: Vec::new(),
            numerical_answer,
            numerical_tolerance,
            matching_pairs,
            diagram: item.diagram.clone(),
            solution_diagram: item.solution_diagram.clone(),
        });
    }

    Ok(QumlImportResult {
        valid_questions,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quml_round_trip_preserves_katex_and_indic_unicode() {
        let q = QuestionPayload {
            grade_level: 10,
            subject_code: "MATH".into(),
            question_type: "mcq_single".into(),
            difficulty: "medium".into(),
            blooms_level: "apply".into(),
            language_code: "hi".into(),
            ncert_chapter_id: Some("ch_quad_04".into()),
            marks: 2.0,
            stem: "द्विघात समीकरण $x^2 - 5x + 6 = 0$ के मूल क्या हैं?".into(),
            options: vec!["$x=2,3$".into(), "$x=-2,-3$".into(), "$x=1,6$".into(), "$x=0,5$".into()],
            answer_key: "A".into(),
            rubric_keywords: vec![],
            version: 1,
            status: "ready".into(),
            parent_question_id: None,
            correct_option_indices: vec![0],
            code_block: None,
            code_language: None,
            explanation: Some("$(x-2)(x-3)=0 \\implies x=2,3$".into()),
            image_relpath: None,
            bank_id: None,
            category_id: None,
            tags: vec!["CBSE".into(), "algebra".into()],
            ncert_lo_code: Some("M1004".into()),
            secondary_language_code: None,
            secondary_stem: None,
            secondary_options: vec![],
            numerical_answer: None,
            numerical_tolerance: None,
            matching_pairs: vec![],
            diagram: None,
            solution_diagram: None,
        };

        let set = export_questions_to_quml(
            "set_01",
            "Quadratic Set",
            Some("CBSE"),
            Some(10),
            Some("MATH"),
            &[("q_1".into(), q)],
        );
        let raw = serde_json::to_string_pretty(&set).expect("serialize quml");
        let imported = import_questions_from_quml(&raw).expect("import quml");
        assert!(imported.errors.is_empty());
        assert_eq!(imported.valid_questions.len(), 1);
        let out = &imported.valid_questions[0];
        assert!(out.stem.contains("द्विघात समीकरण"));
        assert!(out.stem.contains("$x^2 - 5x + 6 = 0$"));
        assert_eq!(out.correct_option_indices, vec![0]);
        assert_eq!(out.ncert_lo_code.as_deref(), Some("M1004"));
        assert_eq!(out.ncert_chapter_id.as_deref(), Some("ch_quad_04"));
        assert_eq!(out.blooms_level, "apply");
    }

    #[test]
    fn quml_import_reports_row_level_errors() {
        let bad = json!({
            "quml_version": "1.1",
            "identifier": "s1",
            "name": "Mixed",
            "generated_at": "2026-12-30T00:00:00Z",
            "items": [
                {
                    "identifier": "bad_1",
                    "name": "Empty",
                    "primary_category": "Multiple Choice Question",
                    "q_type": "mcq_single",
                    "mime_type": "application/json",
                    "body": "   ",
                    "max_score": 1
                },
                {
                    "identifier": "ok_1",
                    "name": "Good",
                    "primary_category": "Subjective Question",
                    "q_type": "subjective",
                    "mime_type": "application/json",
                    "body": "State Ohm's law.",
                    "max_score": 2
                }
            ]
        });
        let res = import_questions_from_quml(&bad.to_string()).expect("import");
        assert_eq!(res.valid_questions.len(), 1);
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].identifier, "bad_1");
    }

    #[test]
    fn quml_round_trip_preserves_excalidraw_diagram_and_solution_diagram() {
        use crate::domain::test_exam::ExcalidrawDiagramSpec;
        use std::collections::HashMap;
        let q = QuestionPayload {
            grade_level: 10,
            subject_code: "CHEM".into(),
            question_type: "short_answer".into(),
            difficulty: "medium".into(),
            blooms_level: "understand".into(),
            language_code: "en".into(),
            ncert_chapter_id: None,
            marks: 3.0,
            stem: "Identify gases A and B.".into(),
            options: vec![],
            answer_key: "A: O2, B: H2".into(),
            rubric_keywords: vec![],
            version: 1,
            status: "ready".into(),
            parent_question_id: None,
            correct_option_indices: vec![],
            code_block: None,
            code_language: None,
            explanation: Some("2:1 ratio".into()),
            image_relpath: None,
            bank_id: None,
            category_id: None,
            tags: vec!["electrolysis".into()],
            ncert_lo_code: None,
            secondary_language_code: None,
            secondary_stem: None,
            secondary_options: vec![],
            numerical_answer: None,
            numerical_tolerance: None,
            matching_pairs: vec![],
            diagram: Some(QuestionDiagram::Excalidraw(ExcalidrawDiagramSpec {
                subject: "chemistry".into(),
                diagram_version: 1,
                alt_text: "Electrolysis cell".into(),
                caption: Some("Activity 1.7".into()),
                scene_elements: vec![serde_json::json!({ "id": "t1", "type": "rectangle" })],
                app_state: None,
                files_manifest: HashMap::new(),
                question_svg: "<svg><text>(A)</text></svg>".into(),
                solution_svg: Some("<svg><text>A: O2</text></svg>".into()),
            })),
            solution_diagram: None,
        };
        let set = export_questions_to_quml("d1", "Diagrams", Some("CBSE"), Some(10), Some("CHEM"), &[("q1".into(), q)]);
        let raw = serde_json::to_string(&set).expect("serialize");
        let imported = import_questions_from_quml(&raw).expect("import");
        assert!(imported.errors.is_empty());
        let out = &imported.valid_questions[0];
        match out.diagram.as_ref() {
            Some(QuestionDiagram::Excalidraw(ex)) => {
                assert_eq!(ex.subject, "chemistry");
                assert_eq!(ex.scene_elements.len(), 1);
                assert!(ex.question_svg.contains("(A)"));
                assert!(ex.solution_svg.as_deref().unwrap_or("").contains("A: O2"));
            }
            _ => panic!("expected excalidraw diagram preserved across QuML round-trip"),
        }
    }
}
