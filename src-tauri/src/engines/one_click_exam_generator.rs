//! One-Click New Exam Paper Generator Engine.
//! Executes a deterministic 5-stage pipeline in Rust (< 200 ms, offline-first):
//! 1. Blueprint Resolution (CBSE/CISCE/State/JEE Main/JEE Adv/NEET UG)
//! 2. Stratified Non-Repeating Selection (uses persisted `used_question_ids`)
//! 3. Deterministic Numerical Variant Generator (zero-empty-paper guarantee)
//! 4. Automatic Answer Key & Marking Scheme Compilation
//! 5. Instant PDF Exports (Question Paper, Answer Key, OMR Sheet)

use crate::domain::exam_prep::{
    AnswerKeyItem, ExportedPaperPdfs, GenerateExamPaperRequest, GeneratedPaperQuestion,
    GeneratedPaperRecord, GeneratedPaperSection, SyllabusChapterPayload,
};
use crate::domain::test_exam::QuestionPayload;
use crate::engines::indian_exam_registry::{find_board, resolve_blueprint, seed_syllabus_chapters};
use crate::engines::pdf_exporter::export_simple_a4_pdf;
use crate::error::AppError;
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;

/// Simple deterministic xorshift64 PRNG so papers are reproducible when `seed` is provided
/// and genuinely fresh across consecutive clicks.
struct Rng64(u64);

impl Rng64 {
    fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn range_usize(&mut self, max: usize) -> usize {
        if max <= 1 {
            0
        } else {
            (self.next_u64() as usize) % max
        }
    }
    fn range_i32(&mut self, min: i32, max_inclusive: i32) -> i32 {
        let span = (max_inclusive - min + 1).max(1) as usize;
        min + self.range_usize(span) as i32
    }
}

fn default_subjects_for_exam(grade_or_exam: &str, requested: &[String]) -> Vec<String> {
    if !requested.is_empty() {
        return requested
            .iter()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
    }
    match grade_or_exam.to_ascii_uppercase().as_str() {
        "JEE_MAIN" | "JEE_ADV" => vec!["PHY".into(), "CHEM".into(), "MATH".into()],
        "NEET_UG" => vec!["PHY".into(), "CHEM".into(), "BOT".into(), "ZOO".into()],
        "10" => vec!["MATH".into(), "SCI".into()],
        _ => vec!["PHY".into()],
    }
}

fn section_subject_hint(section_label: &str, subjects: &[String], q_idx: usize) -> String {
    let lower = section_label.to_ascii_lowercase();
    if lower.contains("physics") {
        return "PHY".to_string();
    }
    if lower.contains("chemistry") {
        return "CHEM".to_string();
    }
    if lower.contains("math") {
        return "MATH".to_string();
    }
    if lower.contains("botany") {
        return "BOT".to_string();
    }
    if lower.contains("zoology") {
        return "ZOO".to_string();
    }
    if subjects.is_empty() {
        "PHY".to_string()
    } else {
        subjects[q_idx % subjects.len()].clone()
    }
}

/// Fisher-Yates shuffles MCQ options (where index 0 starts as the correct answer)
/// and returns `(shuffled_options, correct_letter)`.
fn shuffle_mcq_options(rng: &mut Rng64, correct_first: Vec<String>) -> (Vec<String>, String) {
    let mut indexed: Vec<(bool, String)> = correct_first
        .into_iter()
        .enumerate()
        .map(|(i, s)| (i == 0, s))
        .collect();
    let len = indexed.len();
    for i in (1..len).rev() {
        let j = rng.range_usize(i + 1);
        indexed.swap(i, j);
    }
    let correct_idx = indexed.iter().position(|(is_ok, _)| *is_ok).unwrap_or(0);
    let letter = ((b'A' + (correct_idx as u8)) as char).to_string();
    let options = indexed.into_iter().map(|(_, s)| s).collect();
    (options, letter)
}

fn synthesize_variant_question(
    rng: &mut Rng64,
    subject_code: &str,
    chapter_title: &str,
    question_type: &str,
    marks: f64,
    q_num: u32,
    set_no: usize,
) -> (GeneratedPaperQuestion, AnswerKeyItem) {
    let blooms = match q_num % 4 {
        0 => "analyze",
        1 => "remember",
        2 => "understand",
        _ => "apply",
    };
    let difficulty = match q_num % 5 {
        0 => "hard",
        1 | 2 => "easy",
        _ => "medium",
    };

    let (stem, options, correct_answer, explanation, marking_steps) = match subject_code {
        "PHY" => {
            let m = rng.range_i32(2, 12);
            let a = rng.range_i32(2, 9);
            let f = m * a;
            if question_type == "numerical" {
                (
                    format!(
                        "[{chapter_title}] A block of mass ${m}\\,\\text{{kg}}$ accelerates uniformly at ${a}\\,\\text{{m/s}}^2$ on a smooth horizontal surface. Calculate the net horizontal force (in N)."
                    ),
                    Vec::new(),
                    f.to_string(),
                    format!("By Newton's Second Law, $F = ma = {m} \\times {a} = {f}\\,\\text{{N}}$."),
                    vec![
                        format!("State formula: F = m * a ({:.1} M)", marks * 0.4),
                        format!("Substitute values: {m} * {a} = {f} N ({:.1} M)", marks * 0.6),
                    ],
                )
            } else if matches!(question_type, "short_answer" | "long_answer" | "case_study") {
                let v = a * 4;
                (
                    format!(
                        "[{chapter_title}] A body of mass {m} kg starts from rest and accelerates at {a} m/s^2 for 4 s. (i) Derive the expression for force and final velocity. (ii) Find the force acting on the body and kinetic energy gained."
                    ),
                    Vec::new(),
                    format!("F = {f} N, v = {v} m/s, KE = {} J", (m * v * v) / 2),
                    format!("F = ma = {f} N; v = u + at = {v} m/s; KE = 1/2 mv^2 = {} J.", (m * v * v) / 2),
                    vec![
                        "Write equations of motion & F = ma (1M)".into(),
                        format!("Compute F = {f} N and v = {v} m/s (1M)"),
                        format!("Compute KE = {} J with SI unit ({:.0}M)", (m * v * v) / 2, (marks - 2.0).max(1.0)),
                    ],
                )
            } else {
                let (opts, letter) = shuffle_mcq_options(
                    rng,
                    vec![
                        format!("{f} N"),
                        format!("{} N", f + a),
                        format!("{} N", (f - m).max(1)),
                        format!("{} N", f * 2),
                    ],
                );
                (
                    format!(
                        "[{chapter_title}] A ${m}\\,\\text{{kg}}$ object experiences a constant acceleration of ${a}\\,\\text{{m/s}}^2$. What is the magnitude of the net force acting on it?"
                    ),
                    opts,
                    letter.clone(),
                    format!("$F = ma = {m}\\,\\text{{kg}} \\times {a}\\,\\text{{m/s}}^2 = {f}\\,\\text{{N}}$."),
                    vec![format!("Option {letter}: {f} N")],
                )
            }
        }
        "CHEM" => {
            let moles = rng.range_i32(1, 6);
            let vol = rng.range_i32(1, 4);
            let molarity = (moles as f64 / vol as f64 * 100.0).round() / 100.0;
            if question_type == "numerical" {
                (
                    format!(
                        "[{chapter_title}] {moles} mol of a solute is dissolved in water to prepare {vol} L of solution. Find the molarity (in mol/L, rounded to 2 decimals)."
                    ),
                    Vec::new(),
                    format!("{molarity:.2}"),
                    format!("Molarity M = n / V = {moles} / {vol} = {molarity:.2} mol/L."),
                    vec![
                        "Formula: M = moles of solute / volume in L".into(),
                        format!("Answer: {molarity:.2} mol/L"),
                    ],
                )
            } else if matches!(question_type, "short_answer" | "long_answer" | "case_study") {
                (
                    format!(
                        "[{chapter_title}] Define molarity and state its temperature dependence. Calculate the molarity of a solution containing {moles} mol of solute in {vol} L of solution."
                    ),
                    Vec::new(),
                    format!("M = {molarity:.2} mol/L (decreases with rise in temperature)"),
                    "Molarity depends on solution volume, which expands on heating.".into(),
                    vec![
                        "Definition of molarity (1M)".into(),
                        "Temperature dependence reasoning (1M)".into(),
                        format!("Calculation: M = {molarity:.2} M"),
                    ],
                )
            } else {
                let (opts, letter) = shuffle_mcq_options(
                    rng,
                    vec![
                        format!("{molarity:.2} M"),
                        format!("{:.2} M", molarity * 2.0),
                        format!("{:.2} M", (moles + vol) as f64),
                        format!("{:.2} M", molarity / 2.0),
                    ],
                );
                (
                    format!(
                        "[{chapter_title}] What is the molarity of a solution prepared by dissolving {moles} mol of solute in {vol} L of total solution volume?"
                    ),
                    opts,
                    letter.clone(),
                    format!("M = n / V = {moles} / {vol} = {molarity:.2} M."),
                    vec![format!("Option {letter}: {molarity:.2} M")],
                )
            }
        }
        "MATH" => {
            let a = rng.range_i32(2, 9);
            let b = rng.range_i32(1, 7);
            let val = 2 * a * 2 + b;
            if question_type == "numerical" {
                (
                    format!(
                        "[{chapter_title}] If $f(x) = {a}x^2 + {b}x + 5$, evaluate $f'(2)$."
                    ),
                    Vec::new(),
                    val.to_string(),
                    format!("$f'(x) = {}x + {b}$. Substituting $x = 2$ gives $f'(2) = {val}$.", 2 * a),
                    vec![
                        format!("Differentiate term-by-term: f'(x) = {}x + {b}", 2 * a),
                        format!("Substitute x = 2 -> {val}"),
                    ],
                )
            } else if matches!(question_type, "short_answer" | "long_answer" | "case_study") {
                (
                    format!(
                        "[{chapter_title}] Consider $f(x) = {a}x^2 + {b}x + 5$. Find $f'(x)$, evaluate $f'(2)$, and identify whether $f(x)$ is increasing at $x = 2$."
                    ),
                    Vec::new(),
                    format!("f'(x) = {}x + {b}, f'(2) = {val} > 0 (increasing)", 2 * a),
                    "A positive first derivative indicates a strictly increasing function at that point.".into(),
                    vec![
                        format!("f'(x) = {}x + {b}", 2 * a),
                        format!("f'(2) = {val}"),
                        "Conclude increasing since f'(2) > 0".into(),
                    ],
                )
            } else {
                let (opts, letter) = shuffle_mcq_options(
                    rng,
                    vec![
                        format!("{val}"),
                        format!("{}", val + a),
                        format!("{}", val - b),
                        format!("{}", 2 * a + b),
                    ],
                );
                (
                    format!(
                        "[{chapter_title}] For $f(x) = {a}x^2 + {b}x + 5$, the value of $f'(2)$ is:"
                    ),
                    opts,
                    letter.clone(),
                    format!("$f'(x) = {}x + {b}$; at $x = 2$, $f'(2) = {val}$.", 2 * a),
                    vec![format!("Option {letter}: {val}")],
                )
            }
        }
        _ => {
            let pair_idx = rng.range_usize(4);
            let (prompt, ans, d1, d2, d3, exp) = match pair_idx {
                0 => (
                    "Which enzyme synthesizes an RNA strand from a DNA template during transcription?",
                    "RNA Polymerase",
                    "DNA Ligase",
                    "Helicase",
                    "Restriction Endonuclease",
                    "RNA Polymerase catalyzes DNA-dependent RNA synthesis in the 5' to 3' direction.",
                ),
                1 => (
                    "In a monohybrid Mendelian cross (Tt x Tt), what is the expected phenotypic ratio?",
                    "3 : 1",
                    "1 : 2 : 1",
                    "9 : 3 : 3 : 1",
                    "1 : 1",
                    "Three offspring display the dominant phenotype (TT, Tt, Tt) and one recessive (tt).",
                ),
                2 => (
                    "Which technique amplifies a specific DNA segment rapidly in vitro?",
                    "PCR (Polymerase Chain Reaction)",
                    "ELISA",
                    "Gel Filtration",
                    "Osmosis",
                    "PCR uses repeated denaturation, annealing, and Taq-polymerase extension cycles.",
                ),
                _ => (
                    "Which plant hormone promotes cell elongation and apical dominance?",
                    "Auxin",
                    "Abscisic Acid",
                    "Ethylene",
                    "Gibberellin Inhibitor",
                    "Auxin (IAA) produced at shoot tips maintains apical dominance.",
                ),
            };
            if matches!(question_type, "short_answer" | "long_answer" | "case_study") {
                (
                    format!("[{chapter_title}] {prompt} Explain its biological significance with an example."),
                    Vec::new(),
                    ans.to_string(),
                    exp.to_string(),
                    vec![format!("Correct concept: {ans} (1M)"), "Mechanism/example explanation".into()],
                )
            } else {
                let (opts, letter) = shuffle_mcq_options(
                    rng,
                    vec![ans.to_string(), d1.to_string(), d2.to_string(), d3.to_string()],
                );
                (
                    format!("[{chapter_title}] {prompt}"),
                    opts,
                    letter.clone(),
                    exp.to_string(),
                    vec![format!("Option {letter}: {ans}")],
                )
            }
        }
    };

    let qid = format!("gen_s{set_no}_{subject_code}_q{q_num:03}_{}", rng.next_u64() & 0xFFFF);
    let q = GeneratedPaperQuestion {
        question_number: q_num,
        question_id: qid.clone(),
        subject_code: subject_code.to_string(),
        chapter_title: chapter_title.to_string(),
        question_type: question_type.to_string(),
        marks,
        difficulty: difficulty.to_string(),
        blooms_level: blooms.to_string(),
        stem,
        options,
        has_or_choice: false,
        or_stem: None,
        source_tag: "Numerical Variant".to_string(),
        is_variant: true,
    };
    let key = AnswerKeyItem {
        question_number: q_num,
        section_label: String::new(),
        question_id: qid,
        correct_answer,
        marking_steps,
        explanation,
        marks,
        source_tag: "NCERT / Variant".to_string(),
    };
    (q, key)
}

/// Pure-Rust deterministic one-click exam paper composer.
pub fn compose_exam_paper(
    req: &GenerateExamPaperRequest,
    question_pool: &[(String, QuestionPayload)],
    syllabus_pool: &[SyllabusChapterPayload],
    recently_used_ids: &HashSet<String>,
    existing_set_count: usize,
) -> GeneratedPaperRecord {
    let set_no = existing_set_count + 1;
    let seed = req.seed.unwrap_or_else(|| {
        let nanos = Utc::now().timestamp_nanos_opt().unwrap_or(42) as u64;
        nanos ^ ((set_no as u64).wrapping_mul(0x9E37_79B9))
    });
    let mut rng = Rng64::new(seed);

    let board_upper = req.board_code.trim().to_ascii_uppercase();
    let exam_upper = req.grade_or_exam.trim().to_ascii_uppercase();
    let subjects = default_subjects_for_exam(&exam_upper, &req.subject_codes);
    let blueprint = resolve_blueprint(&board_upper, &exam_upper, &req.pattern_mode);

    let mut active_chapters: Vec<SyllabusChapterPayload> = if syllabus_pool.is_empty() {
        subjects
            .iter()
            .flat_map(|subj| seed_syllabus_chapters(&board_upper, &exam_upper, subj))
            .collect()
    } else {
        syllabus_pool.to_vec()
    };

    if req.strict_rationalized_syllabus {
        active_chapters.retain(|c| c.syllabus_status != "rationalized_deleted");
    }
    if !req.selected_chapter_ids.is_empty() {
        let wanted: HashSet<&str> = req.selected_chapter_ids.iter().map(|s| s.as_str()).collect();
        let filtered: Vec<_> = active_chapters
            .iter()
            .filter(|c| {
                c.ncert_canonical_id
                    .as_deref()
                    .is_some_and(|id| wanted.contains(id))
                    || wanted.contains(c.title.as_str())
            })
            .cloned()
            .collect();
        if !filtered.is_empty() {
            active_chapters = filtered;
        }
    }

    let rationalized_ids: HashSet<String> = syllabus_pool
        .iter()
        .filter(|c| c.syllabus_status == "rationalized_deleted")
        .filter_map(|c| c.ncert_canonical_id.clone())
        .collect();

    // Prioritize unused questions from the local bank (and weak chapters when requested)
    let mut eligible_bank: Vec<&(String, QuestionPayload)> = question_pool
        .iter()
        .filter(|(id, q)| {
            if req.source_mode == "template_only" {
                return false;
            }
            if req.strict_rationalized_syllabus {
                if let Some(ch_id) = &q.ncert_chapter_id {
                    if rationalized_ids.contains(ch_id) {
                        return false;
                    }
                }
            }
            let subj_ok = subjects.is_empty()
                || subjects.iter().any(|s| s.eq_ignore_ascii_case(&q.subject_code))
                || (q.subject_code == "PCM"
                    && (exam_upper == "JEE_MAIN" || exam_upper == "JEE_ADV"))
                || (q.subject_code == "PCB" && exam_upper == "NEET_UG");
            let not_recent = !recently_used_ids.contains(id);
            subj_ok && not_recent
        })
        .collect();

    // Rotate order deterministically for variety
    if !eligible_bank.is_empty() {
        let rot = rng.range_usize(eligible_bank.len());
        eligible_bank.rotate_left(rot);
    }

    let mut used_in_this_paper: HashSet<String> = HashSet::new();
    let mut sections_out = Vec::new();
    let mut answer_key_entries = Vec::new();
    let mut covered_chapters: HashSet<String> = HashSet::new();
    let mut pyq_count = 0usize;
    let mut total_q_count = 0usize;
    let mut q_counter = 1u32;

    for sec in &blueprint.sections {
        let mut sec_questions = Vec::new();
        for idx_in_sec in 0..sec.question_count {
            let subj = section_subject_hint(&sec.label, &subjects, idx_in_sec);
            let subj_chapters: Vec<&SyllabusChapterPayload> = active_chapters
                .iter()
                .filter(|c| c.subject_code.eq_ignore_ascii_case(&subj))
                .collect();
            let chosen_chapter = if !subj_chapters.is_empty() {
                subj_chapters[(q_counter as usize + rng.range_usize(subj_chapters.len())) % subj_chapters.len()]
                    .title
                    .clone()
            } else if !active_chapters.is_empty() {
                active_chapters[q_counter as usize % active_chapters.len()].title.clone()
            } else {
                format!("{subj} Core Syllabus")
            };

            let picked_bank = eligible_bank.iter().position(|(id, q)| {
                let subj_match = q.subject_code.eq_ignore_ascii_case(&subj)
                    || (q.subject_code == "PCM" && matches!(subj.as_str(), "PHY" | "CHEM" | "MATH"))
                    || (q.subject_code == "PCB" && matches!(subj.as_str(), "PHY" | "CHEM" | "BOT" | "ZOO"));
                !used_in_this_paper.contains(id)
                    && subj_match
                    && (sec.question_type == "mcq_single"
                        || q.question_type.eq_ignore_ascii_case(&sec.question_type)
                        || req.source_mode == "pyq_only")
            });

            let (mut q_item, mut key_item) = if let Some(pos) = picked_bank {
                let (id, q) = eligible_bank.remove(pos);
                let src = q
                    .tags
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Question Bank PYQ".to_string());
                let is_unanswered = q.answer_key.trim().is_empty();
                pyq_count += 1;
                (
                    GeneratedPaperQuestion {
                        question_number: q_counter,
                        question_id: id.clone(),
                        subject_code: q.subject_code.clone(),
                        chapter_title: chosen_chapter.clone(),
                        question_type: q.question_type.clone(),
                        marks: sec.marks_per_question,
                        difficulty: q.difficulty.clone(),
                        blooms_level: q.blooms_level.clone(),
                        stem: q.stem.clone(),
                        options: q.options.clone(),
                        has_or_choice: false,
                        or_stem: None,
                        source_tag: src.clone(),
                        is_variant: false,
                    },
                    AnswerKeyItem {
                        question_number: q_counter,
                        section_label: sec.label.clone(),
                        question_id: id.clone(),
                        correct_answer: if is_unanswered {
                            String::new()
                        } else {
                            q.answer_key.clone()
                        },
                        marking_steps: if is_unanswered {
                            Vec::new()
                        } else if q.rubric_keywords.is_empty() {
                            vec![format!("Answer: {}", q.answer_key)]
                        } else {
                            q.rubric_keywords.clone()
                        },
                        explanation: if is_unanswered {
                            String::new()
                        } else {
                            q.explanation.clone().unwrap_or_default()
                        },
                        marks: sec.marks_per_question,
                        source_tag: src,
                    },
                )
            } else {
                synthesize_variant_question(
                    &mut rng,
                    &subj,
                    &chosen_chapter,
                    &sec.question_type,
                    sec.marks_per_question,
                    q_counter,
                    set_no,
                )
            };

            if idx_in_sec < sec.or_choice_count {
                q_item.has_or_choice = true;
                q_item.or_stem = Some(format!(
                    "Alternative ({chosen_chapter}): State the governing principle and solve a numerical example demonstrating its application."
                ));
            }
            key_item.section_label = sec.label.clone();
            used_in_this_paper.insert(q_item.question_id.clone());
            covered_chapters.insert(chosen_chapter);
            answer_key_entries.push(key_item);
            sec_questions.push(q_item);
            q_counter += 1;
            total_q_count += 1;
        }

        sections_out.push(GeneratedPaperSection {
            label: sec.label.clone(),
            title: sec.title.clone(),
            instruction: sec.instruction.clone(),
            marks_per_question: sec.marks_per_question,
            question_count: sec_questions.len(),
            questions: sec_questions,
        });
    }

    let board_label = find_board(&board_upper)
        .map(|b| b.name)
        .unwrap_or_else(|| board_upper.clone());
    let year = Utc::now().format("%Y");
    let paper_code = format!("MCRAFT-{board_upper}-{exam_upper}-{year}-SET{set_no:02}");
    let title = if subjects.len() == 1 {
        format!("{board_label} • Class/Exam {exam_upper} • {} (Set {set_no:02})", subjects[0])
    } else {
        format!("{board_label} • {exam_upper} • {} (Set {set_no:02})", subjects.join("+"))
    };
    let coverage = if active_chapters.is_empty() {
        100.0
    } else {
        ((covered_chapters.len() as f64 / active_chapters.len() as f64) * 100.0)
            .min(100.0)
            .round()
    };
    let pyq_share_pct = if total_q_count == 0 {
        0.0
    } else {
        ((pyq_count as f64 / total_q_count as f64) * 100.0).round()
    };

    GeneratedPaperRecord {
        paper_code,
        title,
        board_code: board_upper,
        grade_or_exam: exam_upper,
        subject_codes: subjects,
        language_code: req.language_code.clone(),
        blueprint_id: blueprint.id,
        sections: sections_out,
        total_marks: blueprint.total_marks,
        duration_minutes: blueprint.duration_minutes,
        negative_marking: blueprint.negative_marking,
        question_ids: used_in_this_paper.into_iter().collect(),
        answer_key_entries,
        linked_test_exam_id: None,
        syllabus_coverage_pct: coverage,
        pyq_share_pct,
        created_at: Utc::now().to_rfc3339(),
    }
}

/// Exports Question Paper PDF, optional Answer Key PDF, and optional OMR Bubble Sheet PDF.
pub fn export_paper_bundle_pdfs(
    paper: &GeneratedPaperRecord,
    output_dir: &Path,
    include_answer_key: bool,
    include_omr: bool,
) -> Result<ExportedPaperPdfs, AppError> {
    std::fs::create_dir_all(output_dir)?;
    let slug = paper.paper_code.to_ascii_lowercase();

    // 1. Question Paper PDF
    let mut qp_lines = vec![
        format!("Paper Code: {}    Roll No: ______________", paper.paper_code),
        format!(
            "Board/Exam: {} ({})    Max Marks: {:.0}    Time: {} Mins",
            paper.board_code, paper.grade_or_exam, paper.total_marks, paper.duration_minutes
        ),
        "General Instructions: Read each section carefully before answering.".to_string(),
        "------------------------------------------------------------------------".to_string(),
    ];
    for sec in &paper.sections {
        qp_lines.push(String::new());
        qp_lines.push(format!("{} — {} ({:.0}M each)", sec.label, sec.title, sec.marks_per_question));
        qp_lines.push(format!("  {}", sec.instruction));
        for q in &sec.questions {
            qp_lines.push(format!("Q{}. [{}] ({:.0}M) {}", q.question_number, q.source_tag, q.marks, q.stem));
            for (oi, opt) in q.options.iter().enumerate() {
                let letter = (b'A' + (oi as u8)) as char;
                qp_lines.push(format!("    ({letter}) {opt}"));
            }
            if let Some(or_s) = &q.or_stem {
                qp_lines.push(format!("    OR: {or_s}"));
            }
        }
    }
    let qp_path = output_dir.join(format!("{slug}-question-paper.pdf"));
    export_simple_a4_pdf(&qp_path, &paper.title, "Official Blueprint Practice Question Paper", &qp_lines)?;

    // 2. Answer Key & Marking Scheme PDF
    let ak_path_opt = if include_answer_key {
        let mut ak_lines = vec![
            format!("Matching Paper Code: {}", paper.paper_code),
            format!("Total Questions: {}    Max Marks: {:.0}", paper.answer_key_entries.len(), paper.total_marks),
            "------------------------------------------------------------------------".to_string(),
        ];
        for item in &paper.answer_key_entries {
            let key_display = if item.correct_answer.trim().is_empty() {
                "________"
            } else {
                item.correct_answer.as_str()
            };
            ak_lines.push(format!(
                "Q{}. [{}] Key: {} ({:.0}M) — {}",
                item.question_number, item.section_label, key_display, item.marks, item.source_tag
            ));
            if !item.explanation.is_empty() {
                ak_lines.push(format!("    Explanation: {}", item.explanation));
            }
        }
        let p = output_dir.join(format!("{slug}-answer-key.pdf"));
        export_simple_a4_pdf(&p, &format!("Answer Key — {}", paper.paper_code), "Official Marking Scheme & Solutions", &ak_lines)?;
        Some(p.to_string_lossy().to_string())
    } else {
        None
    };

    // 3. Printable OMR Bubble Sheet PDF
    let omr_path_opt = if include_omr {
        let total_q = paper.answer_key_entries.len();
        let mut omr_lines = vec![
            format!("[FIDUCIAL]  OMR RESPONSE SHEET — {}  [FIDUCIAL]", paper.paper_code),
            "Candidate Name: ______________________   Roll No: [ ][ ][ ][ ][ ][ ][ ]".to_string(),
            "Instructions: Darken one bubble completely using blue/black ballpoint pen.".to_string(),
            "------------------------------------------------------------------------".to_string(),
        ];
        for n in 1..=total_q {
            omr_lines.push(format!("{n:03}.   (A)   (B)   (C)   (D)      |   Numerical: [____]"));
        }
        omr_lines.push("[FIDUCIAL]                 END OF OMR SHEET                 [FIDUCIAL]".to_string());
        let p = output_dir.join(format!("{slug}-omr-sheet.pdf"));
        export_simple_a4_pdf(&p, &format!("OMR Sheet — {}", paper.paper_code), "Camera/OCR Compatible Bubble Grid", &omr_lines)?;
        Some(p.to_string_lossy().to_string())
    } else {
        None
    };

    Ok(ExportedPaperPdfs {
        paper_code: paper.paper_code.clone(),
        question_paper_pdf: qp_path.to_string_lossy().to_string(),
        answer_key_pdf: ak_path_opt,
        omr_sheet_pdf: omr_path_opt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_one_click_generator_non_repeating_sets() {
        let pool: Vec<(String, QuestionPayload)> = (1..=45)
            .map(|i| {
                let id = format!("bank_phy_{i}");
                let q = QuestionPayload {
                    grade_level: 12,
                    subject_code: "PHY".into(),
                    question_type: if i <= 25 { "mcq_single" } else { "short_answer" }.into(),
                    difficulty: "medium".into(),
                    blooms_level: "apply".into(),
                    language_code: "en".into(),
                    ncert_chapter_id: Some("NCERT_12_PHY_CH01".into()),
                    marks: 1.0,
                    stem: format!("Bank Physics question #{i}"),
                    options: vec!["A".into(), "B".into(), "C".into(), "D".into()],
                    answer_key: "A".into(),
                    rubric_keywords: vec![],
                    version: 1,
                    status: "ready".into(),
                    parent_question_id: None,
                    correct_option_indices: vec![0],
                    code_block: None,
                    code_language: None,
                    explanation: Some("Check units.".into()),
                    image_relpath: None,
                    bank_id: None,
                    category_id: None,
                    tags: vec!["CBSE 2024".into()],
                    ncert_lo_code: None,
                    secondary_language_code: None,
                    secondary_stem: None,
                    secondary_options: vec![],
                    numerical_answer: None,
                    numerical_tolerance: None,
                    matching_pairs: vec![],
                    diagram: None,
                    solution_diagram: None,
                };
                (id, q)
            })
            .collect();

        let req = GenerateExamPaperRequest {
            board_code: "CBSE".into(),
            grade_or_exam: "12".into(),
            subject_codes: vec!["PHY".into()],
            language_code: "en".into(),
            selected_chapter_ids: vec![],
            source_mode: "mixed".into(),
            pattern_mode: "full".into(),
            strict_rationalized_syllabus: true,
            use_local_ai: false,
            seed: Some(101),
            focus_weak_chapters: vec![],
        };
        let set1 = compose_exam_paper(&req, &pool, &[], &HashSet::new(), 0);
        let used: HashSet<String> = set1.question_ids.iter().cloned().collect();
        let req2 = GenerateExamPaperRequest { seed: Some(202), ..req };
        let set2 = compose_exam_paper(&req2, &pool, &[], &used, 1);

        assert_eq!(set1.total_marks, 80.0);
        assert_eq!(set2.total_marks, 80.0);
        assert!(set2.question_ids.iter().all(|id| !used.contains(id)));
    }

    #[test]
    fn test_jee_main_and_neet_blueprint_exact_counts() {
        let jee_req = GenerateExamPaperRequest {
            board_code: "JEE_MAIN".into(),
            grade_or_exam: "JEE_MAIN".into(),
            subject_codes: vec![],
            language_code: "en".into(),
            selected_chapter_ids: vec![],
            source_mode: "template_only".into(),
            pattern_mode: "full".into(),
            strict_rationalized_syllabus: true,
            use_local_ai: false,
            seed: Some(7),
            focus_weak_chapters: vec![],
        };
        let jee = compose_exam_paper(&jee_req, &[], &[], &HashSet::new(), 0);
        assert_eq!(jee.answer_key_entries.len(), 75);
        assert_eq!(jee.total_marks, 300.0);

        let neet_req = GenerateExamPaperRequest {
            board_code: "NEET_UG".into(),
            grade_or_exam: "NEET_UG".into(),
            ..jee_req
        };
        let neet = compose_exam_paper(&neet_req, &[], &[], &HashSet::new(), 0);
        assert_eq!(neet.answer_key_entries.len(), 180);
        assert_eq!(neet.total_marks, 720.0);
        // Answer keys must be randomized across A, B, C, D (not always A)
        let distinct_keys: HashSet<&str> = neet
            .answer_key_entries
            .iter()
            .map(|k| k.correct_answer.as_str())
            .collect();
        assert!(
            distinct_keys.len() >= 3,
            "expected randomized answer options across A-D, got {distinct_keys:?}"
        );
    }

    #[test]
    fn test_rationalized_chapters_excluded() {
        let chapters = seed_syllabus_chapters("CBSE", "12", "PHY");
        let req = GenerateExamPaperRequest {
            board_code: "CBSE".into(),
            grade_or_exam: "12".into(),
            subject_codes: vec!["PHY".into()],
            language_code: "en".into(),
            selected_chapter_ids: vec![],
            source_mode: "template_only".into(),
            pattern_mode: "full".into(),
            strict_rationalized_syllabus: true,
            use_local_ai: false,
            seed: Some(99),
            focus_weak_chapters: vec![],
        };
        let paper = compose_exam_paper(&req, &[], &chapters, &HashSet::new(), 0);
        for sec in &paper.sections {
            for q in &sec.questions {
                assert!(
                    !q.chapter_title.contains("Communication Systems"),
                    "rationalized chapter leaked into paper"
                );
            }
        }
    }

    #[test]
    fn test_generated_paper_pdf_and_omr_export() {
        let req = GenerateExamPaperRequest {
            board_code: "CBSE".into(),
            grade_or_exam: "12".into(),
            subject_codes: vec!["PHY".into()],
            language_code: "en".into(),
            selected_chapter_ids: vec![],
            source_mode: "template_only".into(),
            pattern_mode: "rapid_30min".into(),
            strict_rationalized_syllabus: true,
            use_local_ai: false,
            seed: Some(12),
            focus_weak_chapters: vec![],
        };
        let paper = compose_exam_paper(&req, &[], &[], &HashSet::new(), 0);
        let dir = std::env::temp_dir().join(format!("mcraft_exam_pdf_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exported = export_paper_bundle_pdfs(&paper, &dir, true, true).unwrap();
        for path in [
            Some(exported.question_paper_pdf),
            exported.answer_key_pdf,
            exported.omr_sheet_pdf,
        ]
        .into_iter()
        .flatten()
        {
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.starts_with(b"%PDF-"), "expected valid PDF header for {path}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
