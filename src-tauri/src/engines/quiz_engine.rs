use crate::domain::test_exam::{QuestionDiagram, QuestionPayload, QuizRuntimeConfig};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A single deterministic question instance inside a shuffled/sampled quiz session or exam set.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizSessionQuestion {
    pub question_id: String,
    pub display_number: usize,
    pub question_type: String,
    pub marks: f64,
    pub blooms_level: String,
    pub stem: String,
    pub code_block: Option<String>,
    pub code_language: Option<String>,
    pub options: Vec<String>,
    /// Maps displayed option index -> original option index in QuestionPayload.
    pub option_order: Vec<usize>,
    /// Effective correct option indices remapped to the displayed order.
    pub correct_option_indices: Vec<usize>,
    pub explanation: Option<String>,
    #[serde(default)]
    pub ncert_lo_code: Option<String>,
    #[serde(default)]
    pub numerical_answer: Option<f64>,
    #[serde(default)]
    pub numerical_tolerance: Option<f64>,
    #[serde(default)]
    pub secondary_stem: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub diagram: Option<QuestionDiagram>,
    #[serde(default)]
    pub solution_diagram: Option<QuestionDiagram>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizSession {
    pub test_id: String,
    pub title: String,
    pub seed: u64,
    pub config: QuizRuntimeConfig,
    pub max_marks: f64,
    pub questions: Vec<QuizSessionQuestion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizAnswerSubmission {
    pub question_id: String,
    /// Selected option indices in the *displayed* order for the given `seed`.
    #[serde(default)]
    pub selected_indices: Vec<usize>,
    /// Free-text or numerical answer (for `numerical` / `short_answer` items).
    #[serde(default)]
    pub text_answer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizQuestionGrade {
    pub question_id: String,
    pub display_number: usize,
    pub status: String, // "correct" | "partial" | "wrong" | "unanswered"
    pub earned_marks: f64,
    pub max_marks: f64,
    pub selected_indices: Vec<usize>,
    pub correct_indices: Vec<usize>,
    pub explanation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizAttemptResult {
    pub test_id: String,
    pub seed: u64,
    pub earned_marks: f64,
    pub max_marks: f64,
    pub percentage: f64,
    pub passed: bool,
    pub correct_count: usize,
    pub partial_count: usize,
    pub wrong_count: usize,
    pub unanswered_count: usize,
    pub grades: Vec<QuizQuestionGrade>,
    pub missed_question_ids: Vec<String>,
}

/// Deterministic, cross-platform SplitMix64 PRNG for seeded Fisher-Yates shuffles.
struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn shuffle<T>(&mut self, slice: &mut [T]) {
        let n = slice.len();
        if n <= 1 {
            return;
        }
        for i in (1..n).rev() {
            let j = (self.next_u64() as usize) % (i + 1);
            slice.swap(i, j);
        }
    }
}

/// Deterministic seed helper for Set A, Set B, Set C, ... PDF exports.
pub fn derive_set_seed(test_id: &str, set_label: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in test_id.bytes().chain(std::iter::once(b':')).chain(set_label.bytes()) {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Builds a deterministic, optionally sampled and shuffled quiz session from `(id, payload)` pairs.
pub fn build_quiz_session(
    test_id: &str,
    title: &str,
    questions: &[(String, QuestionPayload)],
    config: &QuizRuntimeConfig,
    seed: u64,
) -> QuizSession {
    let mut rng = SeededRng::new(seed);
    let mut indices: Vec<usize> = (0..questions.len()).collect();

    if config.shuffle_questions {
        rng.shuffle(&mut indices);
    }

    if let Some(pick) = config.questions_to_pick {
        if pick > 0 && pick < indices.len() {
            indices.truncate(pick);
        }
    }

    let mut session_questions = Vec::with_capacity(indices.len());
    let mut max_marks = 0.0_f64;

    for (display_idx, &orig_q_idx) in indices.iter().enumerate() {
        let (qid, q) = &questions[orig_q_idx];
        let orig_correct = q.effective_correct_indices();

        let mut option_order: Vec<usize> = (0..q.options.len()).collect();
        if config.shuffle_options && option_order.len() > 1 {
            rng.shuffle(&mut option_order);
        }

        let shuffled_options: Vec<String> = option_order
            .iter()
            .map(|&oi| q.options[oi].clone())
            .collect();

        let mut remapped_correct = Vec::new();
        for (new_idx, &orig_opt_idx) in option_order.iter().enumerate() {
            if orig_correct.contains(&orig_opt_idx) {
                remapped_correct.push(new_idx);
            }
        }
        remapped_correct.sort_unstable();

        // Keep effective type accurate even for legacy records with multiple answers
        let question_type = if remapped_correct.len() >= 2 && q.question_type == "mcq_single" {
            "mcq_multi".to_string()
        } else {
            q.question_type.clone()
        };

        max_marks += q.marks;
        session_questions.push(QuizSessionQuestion {
            question_id: qid.clone(),
            display_number: display_idx + 1,
            question_type,
            marks: q.marks,
            blooms_level: q.blooms_level.clone(),
            stem: q.stem.clone(),
            code_block: q.code_block.clone(),
            code_language: q.code_language.clone(),
            options: shuffled_options,
            option_order,
            correct_option_indices: remapped_correct,
            explanation: q.explanation.clone(),
            ncert_lo_code: q.ncert_lo_code.clone(),
            numerical_answer: q.numerical_answer,
            numerical_tolerance: q.numerical_tolerance,
            secondary_stem: q.secondary_stem.clone(),
            tags: q.tags.clone(),
            diagram: q.diagram.clone(),
            solution_diagram: q.solution_diagram.clone(),
        });
    }

    QuizSession {
        test_id: test_id.to_string(),
        title: title.to_string(),
        seed,
        config: config.clone(),
        max_marks: round2(max_marks),
        questions: session_questions,
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

/// Scores a quiz attempt against a reconstructed `QuizSession` using exact Refloow partial-credit
/// rules and optional Indian competitive exam negative marking.
pub fn score_quiz_attempt(
    session: &QuizSession,
    answers: &[QuizAnswerSubmission],
) -> QuizAttemptResult {
    let mut grades = Vec::with_capacity(session.questions.len());
    let mut missed_question_ids = Vec::new();
    let mut earned_total = 0.0_f64;
    let mut correct_count = 0usize;
    let mut partial_count = 0usize;
    let mut wrong_count = 0usize;
    let mut unanswered_count = 0usize;

    let neg_ratio = session.config.negative_mark_ratio.max(0.0);

    for q in &session.questions {
        let sub_opt = answers.iter().find(|a| a.question_id == q.question_id);
        let selected_set: BTreeSet<usize> = sub_opt
            .map(|a| {
                a.selected_indices
                    .iter()
                    .copied()
                    .filter(|&idx| idx < q.options.len())
                    .collect()
            })
            .unwrap_or_default();
        let text_ans = sub_opt
            .and_then(|a| a.text_answer.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let correct_set: BTreeSet<usize> = q.correct_option_indices.iter().copied().collect();

        let (status, earned) = if q.question_type == "numerical" {
            match (text_ans, q.numerical_answer) {
                (None, _) => {
                    unanswered_count += 1;
                    missed_question_ids.push(q.question_id.clone());
                    ("unanswered".to_string(), 0.0)
                }
                (Some(_), None) => {
                    unanswered_count += 1;
                    ("unanswered".to_string(), 0.0)
                }
                (Some(raw), Some(target)) => {
                    let tol = q.numerical_tolerance.unwrap_or(0.01).max(0.0);
                    match raw.parse::<f64>() {
                        Ok(val) if val.is_finite() && (val - target).abs() <= tol => {
                            correct_count += 1;
                            ("correct".to_string(), round2(q.marks))
                        }
                        _ => {
                            wrong_count += 1;
                            missed_question_ids.push(q.question_id.clone());
                            let score = if neg_ratio > 0.0 {
                                -(q.marks * neg_ratio)
                            } else {
                                0.0
                            };
                            ("wrong".to_string(), round2(score))
                        }
                    }
                }
            }
        } else if selected_set.is_empty() {
            unanswered_count += 1;
            missed_question_ids.push(q.question_id.clone());
            ("unanswered".to_string(), 0.0)
        } else if correct_set.is_empty() {
            // Ungraded/non-MCQ item with no key
            unanswered_count += 1;
            ("unanswered".to_string(), 0.0)
        } else if q.question_type == "mcq_multi" || correct_set.len() >= 2 {
            let has_wrong = selected_set.iter().any(|idx| !correct_set.contains(idx));
            if has_wrong {
                wrong_count += 1;
                missed_question_ids.push(q.question_id.clone());
                let score = if session.config.zero_on_wrong_multi {
                    if neg_ratio > 0.0 {
                        -(q.marks * neg_ratio)
                    } else {
                        0.0
                    }
                } else {
                    // Alternative non-default penalty mode: net right - wrong floor at 0
                    let right_picked = selected_set.intersection(&correct_set).count() as f64;
                    let wrong_picked = selected_set.difference(&correct_set).count() as f64;
                    let net = (right_picked - wrong_picked).max(0.0);
                    if session.config.allow_partial_credit {
                        q.marks * (net / correct_set.len() as f64)
                    } else {
                        0.0
                    }
                };
                ("wrong".to_string(), round2(score))
            } else if selected_set.len() == correct_set.len() {
                correct_count += 1;
                ("correct".to_string(), round2(q.marks))
            } else if session.config.allow_partial_credit {
                partial_count += 1;
                missed_question_ids.push(q.question_id.clone());
                let frac = selected_set.len() as f64 / correct_set.len() as f64;
                ("partial".to_string(), round2(q.marks * frac))
            } else {
                wrong_count += 1;
                missed_question_ids.push(q.question_id.clone());
                ("wrong".to_string(), 0.0)
            }
        } else {
            // Single-choice
            if selected_set == correct_set {
                correct_count += 1;
                ("correct".to_string(), round2(q.marks))
            } else {
                wrong_count += 1;
                missed_question_ids.push(q.question_id.clone());
                let score = if neg_ratio > 0.0 {
                    -(q.marks * neg_ratio)
                } else {
                    0.0
                };
                ("wrong".to_string(), round2(score))
            }
        };

        earned_total += earned;
        grades.push(QuizQuestionGrade {
            question_id: q.question_id.clone(),
            display_number: q.display_number,
            status,
            earned_marks: earned,
            max_marks: q.marks,
            selected_indices: selected_set.into_iter().collect(),
            correct_indices: correct_set.into_iter().collect(),
            explanation: q.explanation.clone(),
        });
    }

    let earned_marks = round2(earned_total);
    let max_marks = round2(session.max_marks);
    let percentage = if max_marks > 0.0 {
        round2(((earned_marks / max_marks) * 100.0).max(0.0))
    } else {
        0.0
    };
    let passed = percentage >= session.config.pass_percentage;

    QuizAttemptResult {
        test_id: session.test_id.clone(),
        seed: session.seed,
        earned_marks,
        max_marks,
        percentage,
        passed,
        correct_count,
        partial_count,
        wrong_count,
        unanswered_count,
        grades,
        missed_question_ids,
    }
}

/// Applies an ISO 21001:2025 Clause 8.5.1.2 / RPwD Act 2016 IEP extra-time accommodation
/// (e.g., 60 mins + 33% = 80 mins) using the student's active `student_ieps` record.
pub fn resolve_iep_adjusted_duration_mins(
    conn: &rusqlite::Connection,
    student_id: &str,
    base_duration_mins: u32,
) -> u32 {
    crate::engines::iso21001_eoms::resolve_student_exam_accommodations(
        conn,
        student_id,
        base_duration_mins,
    )
    .map(|plan| plan.adjusted_duration_mins)
    .unwrap_or(base_duration_mins)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_mcq(id: &str, qtype: &str, marks: f64, opts: Vec<&str>, correct: Vec<usize>) -> (String, QuestionPayload) {
        (
            id.to_string(),
            QuestionPayload {
                grade_level: 10,
                subject_code: "MATH".into(),
                question_type: qtype.into(),
                difficulty: "medium".into(),
                blooms_level: "apply".into(),
                language_code: "en".into(),
                ncert_chapter_id: None,
                marks,
                stem: format!("Question {id}"),
                options: opts.into_iter().map(String::from).collect(),
                answer_key: QuestionPayload::format_answer_key(&correct),
                rubric_keywords: vec![],
                version: 1,
                status: "ready".into(),
                parent_question_id: None,
                correct_option_indices: correct,
                code_block: None,
                code_language: None,
                explanation: Some("Test explanation".into()),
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
    }

    #[test]
    fn test_refloow_partial_credit_and_wrong_zero() {
        let qs = vec![mk_mcq("q1", "mcq_multi", 3.0, vec!["A", "B", "C", "D"], vec![0, 1, 2])];
        let cfg = QuizRuntimeConfig {
            allow_partial_credit: true,
            zero_on_wrong_multi: true,
            ..Default::default()
        };
        let session = build_quiz_session("t1", "Multi Test", &qs, &cfg, 42);

        // 2/3 correct = 2.0 / 3.0 = 66.67%
        let partial = score_quiz_attempt(
            &session,
            &[QuizAnswerSubmission {
                question_id: "q1".into(),
                selected_indices: vec![0, 1],
                text_answer: None,
            }],
        );
        assert_eq!(partial.earned_marks, 2.0);
        assert_eq!(partial.percentage, 66.67);
        assert_eq!(partial.partial_count, 1);

        // 2/3 correct + 1 wrong = 0%
        let zeroed = score_quiz_attempt(
            &session,
            &[QuizAnswerSubmission {
                question_id: "q1".into(),
                selected_indices: vec![0, 1, 3],
                text_answer: None,
            }],
        );
        assert_eq!(zeroed.earned_marks, 0.0);
        assert_eq!(zeroed.percentage, 0.0);
        assert_eq!(zeroed.wrong_count, 1);
    }

    #[test]
    fn test_numerical_question_scoring_with_tolerance() {
        let mut q = mk_mcq("qn1", "numerical", 2.0, vec![], vec![]);
        q.1.numerical_answer = Some(3.14);
        q.1.numerical_tolerance = Some(0.02);
        let cfg = QuizRuntimeConfig {
            negative_mark_ratio: 0.25,
            ..Default::default()
        };
        let session = build_quiz_session("tnum", "Num Test", &[q], &cfg, 1);
        let ok = score_quiz_attempt(
            &session,
            &[QuizAnswerSubmission {
                question_id: "qn1".into(),
                selected_indices: vec![],
                text_answer: Some("3.15".into()),
            }],
        );
        assert_eq!(ok.correct_count, 1);
        assert_eq!(ok.earned_marks, 2.0);

        let bad = score_quiz_attempt(
            &session,
            &[QuizAnswerSubmission {
                question_id: "qn1".into(),
                selected_indices: vec![],
                text_answer: Some("3.50".into()),
            }],
        );
        assert_eq!(bad.wrong_count, 1);
        assert_eq!(bad.earned_marks, -0.5);
    }

    #[test]
    fn test_single_choice_and_negative_marking() {
        let qs = vec![
            mk_mcq("q1", "mcq_single", 4.0, vec!["A", "B", "C", "D"], vec![1]),
            mk_mcq("q2", "mcq_single", 4.0, vec!["A", "B", "C", "D"], vec![2]),
        ];
        let cfg = QuizRuntimeConfig {
            negative_mark_ratio: 0.25,
            pass_percentage: 33.0,
            ..Default::default()
        };
        let session = build_quiz_session("t2", "JEE Style", &qs, &cfg, 7);
        let res = score_quiz_attempt(
            &session,
            &[
                QuizAnswerSubmission {
                    question_id: "q1".into(),
                    selected_indices: vec![1], // +4
                    text_answer: None,
                },
                QuizAnswerSubmission {
                    question_id: "q2".into(),
                    selected_indices: vec![0], // -1
                    text_answer: None,
                },
            ],
        );
        assert_eq!(res.earned_marks, 3.0);
        assert_eq!(res.max_marks, 8.0);
        assert_eq!(res.percentage, 37.5);
        assert!(res.passed);
    }

    #[test]
    fn test_deterministic_seeded_shuffle_and_pool() {
        let qs: Vec<_> = (0..10)
            .map(|i| mk_mcq(&format!("q{i}"), "mcq_single", 1.0, vec!["A", "B", "C", "D"], vec![i % 4]))
            .collect();
        let cfg = QuizRuntimeConfig {
            shuffle_questions: true,
            shuffle_options: true,
            questions_to_pick: Some(5),
            ..Default::default()
        };
        let s1 = build_quiz_session("t3", "Pool", &qs, &cfg, 12345);
        let s2 = build_quiz_session("t3", "Pool", &qs, &cfg, 12345);
        let s3 = build_quiz_session("t3", "Pool", &qs, &cfg, 99999);
        assert_eq!(s1.questions.len(), 5);
        assert_eq!(
            s1.questions.iter().map(|q| q.question_id.clone()).collect::<Vec<_>>(),
            s2.questions.iter().map(|q| q.question_id.clone()).collect::<Vec<_>>()
        );
        assert_eq!(
            s1.questions[0].correct_option_indices,
            s2.questions[0].correct_option_indices
        );
        // Verify remapped correct answer still points to the exact original option text
        for sq in &s1.questions {
            let (_, orig) = qs.iter().find(|(id, _)| id == &sq.question_id).unwrap();
            for &ci in &sq.correct_option_indices {
                assert!(orig.options.contains(&sq.options[ci]));
            }
        }
        // Different seed should yield a different order/selection
        assert_ne!(
            s1.questions.iter().map(|q| q.question_id.clone()).collect::<Vec<_>>(),
            s3.questions.iter().map(|q| q.question_id.clone()).collect::<Vec<_>>()
        );
    }
}
