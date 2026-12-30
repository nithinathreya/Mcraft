use crate::domain::test_exam::{QuestionPayload, SubmissionAnswer};
use crate::engines::indic_pdf_decoder::{native_digits_to_ascii, normalize_indic_unicode};
use crate::engines::ocr_pipeline::OcrWord;
use regex::Regex;
use strsim::normalized_levenshtein;

/// Segment OCR words into per-question answers and propose marks against the question bank.
/// Supports English + Indian-language question markers (`प्र.`, `उत्तर`, `ಪ್ರ.`, `ಉತ್ತರ`, `வினா`, etc.)
/// and native Indian numerals (`१`, `೧`, `௧`, etc.), preserving exact `page_number`.
pub fn grade_ocr_words(
    words: &[OcrWord],
    questions: &[(String, QuestionPayload)],
) -> Vec<SubmissionAnswer> {
    let mut lines: std::collections::BTreeMap<(u32, i32), Vec<&OcrWord>> =
        std::collections::BTreeMap::new();
    for w in words {
        lines.entry((w.page_number.max(1), w.line_num)).or_default().push(w);
    }

    let full_text_lines: Vec<(u32, String, f64)> = lines
        .into_iter()
        .map(|((page_num, _), ws)| {
            let joined = ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            let txt = normalize_indic_unicode(&joined, "");
            let avg_conf = ws.iter().map(|w| w.confidence).sum::<f64>() / ws.len().max(1) as f64;
            (page_num, txt, avg_conf)
        })
        .collect();

    let full_text = normalize_indic_unicode(
        &full_text_lines
            .iter()
            .map(|(_, t, _)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        "",
    );

    let avg_doc_conf = if full_text_lines.is_empty() {
        0.75
    } else {
        full_text_lines.iter().map(|(_, _, c)| *c).sum::<f64>() / full_text_lines.len() as f64
    };

    // Match English + Indic question/answer prefixes followed by ASCII digits (after native_digits_to_ascii)
    let q_re = Regex::new(
        r"(?imu)^(?:Q(?:uestion)?|Ans(?:wer)?|प्र(?:श्न)?|उ(?:त्तर)?|ಪ್ರ(?:ಶ್ನೆ)?|ಉ(?:ತ್ತರ)?|வி(?:னா|டை)?|ప్ర(?:శ్న)?|సమాధానం|প্র(?:শ্ন)?|উ(?:ত্তর)?|પ્ર(?:શ્ન)?|ઉ(?:ત્તર)?|ചോ(?:ദ്യം)?|ഉ(?:ത്തരം)?|ਪ੍ਰ(?:ਸ਼ਨ)?|ਉ(?:ੱਤਰ)?)?\.?\s*(\d+)[\.\):\-]",
    )
    .unwrap();

    let mut segments: std::collections::HashMap<usize, (u32, String)> =
        std::collections::HashMap::new();
    let mut current_q: Option<usize> = None;

    for (page_num, line, _) in &full_text_lines {
        let ascii_line = native_digits_to_ascii(line);
        if let Some(cap) = q_re.captures(&ascii_line) {
            if let Ok(num) = cap[1].parse::<usize>() {
                current_q = Some(num);
            }
        }
        if let Some(qn) = current_q {
            segments
                .entry(qn)
                .and_modify(|(_, s)| {
                    s.push(' ');
                    s.push_str(line);
                })
                .or_insert_with(|| (*page_num, line.clone()));
        }
    }

    questions
        .iter()
        .enumerate()
        .map(|(idx, (qid, q))| {
            let q_num = idx + 1;
            let (page_number, raw_extracted) = segments
                .get(&q_num)
                .cloned()
                .unwrap_or_else(|| (1, full_text.clone()));
            let extracted = normalize_indic_unicode(&raw_extracted, "");

            let proposed = score_answer(&extracted, q);
            SubmissionAnswer {
                question_id: qid.clone(),
                page_number,
                extracted_text: extracted,
                ocr_confidence: avg_doc_conf,
                proposed_marks: proposed,
                awarded_marks: proposed,
                max_marks: q.marks,
                teacher_comment: String::new(),
            }
        })
        .collect()
}

fn score_answer(extracted: &str, q: &QuestionPayload) -> f64 {
    let norm_ext = native_digits_to_ascii(&normalize_indic_unicode(extracted, ""))
        .trim()
        .to_lowercase();
    let norm_key = native_digits_to_ascii(&normalize_indic_unicode(&q.answer_key, ""))
        .trim()
        .to_lowercase();

    if matches!(
        q.question_type.as_str(),
        "mcq_single" | "true_false" | "fill_blank"
    ) {
        if !norm_key.is_empty()
            && (norm_ext.contains(&norm_key) || normalized_levenshtein(&norm_ext, &norm_key) >= 0.85)
        {
            return q.marks;
        }
        return 0.0;
    }

    // Subjective: Bhasini-normalized rubric keyword overlap with fuzzy Indic word matching
    if q.rubric_keywords.is_empty() {
        return (q.marks * 0.5 * 2.0).round() / 2.0;
    }

    let ext_tokens: Vec<&str> = norm_ext.split_whitespace().collect();
    let matched = q
        .rubric_keywords
        .iter()
        .filter(|kw| {
            let norm_kw = native_digits_to_ascii(&normalize_indic_unicode(kw, ""))
                .trim()
                .to_lowercase();
            if norm_kw.is_empty() {
                return false;
            }
            if norm_ext.contains(&norm_kw) {
                return true;
            }
            // Fuzzy token match for minor OCR matra typos on Indic words
            ext_tokens
                .iter()
                .any(|tok| normalized_levenshtein(tok, &norm_kw) >= 0.80)
        })
        .count();

    let ratio = matched as f64 / q.rubric_keywords.len() as f64;
    ((q.marks * ratio) * 2.0).round() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_word(text: &str, page: u32, line: i32) -> OcrWord {
        OcrWord {
            text: text.into(),
            confidence: 0.92,
            script: "auto".into(),
            page_number: page,
            line_num: line,
            left: 0,
            top: 0,
            width: 20,
            height: 10,
        }
    }

    fn mk_q(marks: f64, qtype: &str, key: &str, kws: Vec<&str>) -> QuestionPayload {
        QuestionPayload {
            grade_level: 10,
            subject_code: "SCI".into(),
            question_type: qtype.into(),
            difficulty: "medium".into(),
            blooms_level: "apply".into(),
            language_code: "en".into(),
            ncert_chapter_id: None,
            marks,
            stem: "Stem".into(),
            options: vec![],
            answer_key: key.into(),
            rubric_keywords: kws.into_iter().map(String::from).collect(),
            version: 1,
            status: "ready".into(),
            parent_question_id: None,
            correct_option_indices: vec![],
            code_block: None,
            code_language: None,
            explanation: None,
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
        }
    }

    #[test]
    fn test_indic_multilingual_segmentation_and_rubric_scoring() {
        let words = vec![
            mk_word("प्र.", 1, 1),
            mk_word("१.", 1, 1),
            mk_word("प्रकाश", 1, 1),
            mk_word("संश्लेषण", 1, 1),
            mk_word("chlorophyll", 1, 1),
            mk_word("ಪ್ರ.", 2, 1),
            mk_word("೨.", 2, 1),
            mk_word("ಬೆಂಗಳೂರು", 2, 1),
            mk_word("வினா", 3, 1),
            mk_word("3.", 3, 1),
            mk_word("சூரியன்", 3, 1),
        ];

        let qs = vec![
            ("q1".into(), mk_q(4.0, "short_answer", "", vec!["प्रकाश", "chlorophyll"])),
            ("q2".into(), mk_q(2.0, "fill_blank", "ಬೆಂಗಳೂರು", vec![])),
            ("q3".into(), mk_q(2.0, "short_answer", "", vec!["சூரியன்"])),
        ];

        let ans = grade_ocr_words(&words, &qs);
        assert_eq!(ans.len(), 3);
        assert_eq!(ans[0].page_number, 1);
        assert_eq!(ans[0].proposed_marks, 4.0);
        assert_eq!(ans[1].page_number, 2);
        assert_eq!(ans[1].proposed_marks, 2.0);
        assert_eq!(ans[2].page_number, 3);
        assert_eq!(ans[2].proposed_marks, 2.0);
    }
}
