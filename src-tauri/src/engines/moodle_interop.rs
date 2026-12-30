//! Pure-Rust Moodle XML & GIFT Question Bank Interop + Extended Auto-Graders
//! (Numerical tolerance, Matching pairs, Cloze/Fill-in-the-blank) + Peer Reviewer Allocator.

use crate::domain::test_exam::QuestionPayload;
use crate::error::AppError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

fn strip_html_safe(raw: &str) -> String {
    let cleaned = raw
        .replace("<![CDATA[", "")
        .replace("]]>", "")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    let stripped = ammonia::Builder::new()
        .tags(HashSet::new())
        .clean(&cleaned)
        .to_string();
    stripped.trim().to_string()
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn re_question_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?s)<question\s+type="([^"]+)"[^>]*>(.*?)</question>"#).unwrap()
    })
}

fn re_qtext() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<questiontext[^>]*>\s*<text>(.*?)</text>").unwrap())
}

fn re_answer_block() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?s)<answer\s+fraction="([^"]+)"[^>]*>\s*<text>(.*?)</text>(.*?)</answer>"#)
            .unwrap()
    })
}

fn re_tolerance() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<tolerance>(.*?)</tolerance>").unwrap())
}

fn re_subquestion() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?s)<subquestion[^>]*>\s*<text>(.*?)</text>\s*<answer>\s*<text>(.*?)</text>")
            .unwrap()
    })
}

fn re_general_feedback() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?s)<generalfeedback[^>]*>\s*<text>(.*?)</text>").unwrap())
}

fn default_question(stem: String, qtype: String) -> QuestionPayload {
    QuestionPayload {
        grade_level: 10,
        subject_code: "GEN".to_string(),
        question_type: qtype,
        difficulty: "medium".to_string(),
        blooms_level: "understand".to_string(),
        language_code: "en".to_string(),
        ncert_chapter_id: None,
        marks: 1.0,
        stem,
        options: Vec::new(),
        answer_key: String::new(),
        rubric_keywords: Vec::new(),
        version: 1,
        status: "ready".to_string(),
        parent_question_id: None,
        correct_option_indices: Vec::new(),
        code_block: None,
        code_language: None,
        explanation: None,
        image_relpath: None,
        bank_id: None,
        category_id: None,
        tags: Vec::new(),
        ncert_lo_code: None,
        secondary_language_code: None,
        secondary_stem: None,
        secondary_options: Vec::new(),
        numerical_answer: None,
        numerical_tolerance: None,
        matching_pairs: Vec::new(),
        diagram: None,
        solution_diagram: None,
    }
}

/// Parses Moodle XML (`multichoice`, `truefalse`, `shortanswer`, `numerical`, `matching`, `cloze`).
pub fn parse_moodle_xml(xml: &str) -> Result<Vec<QuestionPayload>, AppError> {
    let mut out = Vec::new();
    for caps in re_question_block().captures_iter(xml) {
        let mtype = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_ascii_lowercase();
        if mtype == "category" {
            continue;
        }
        let body = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        let stem = re_qtext()
            .captures(body)
            .and_then(|c| c.get(1))
            .map(|m| strip_html_safe(m.as_str()))
            .unwrap_or_default();
        if stem.is_empty() {
            continue;
        }

        let explanation = re_general_feedback()
            .captures(body)
            .and_then(|c| c.get(1))
            .map(|m| strip_html_safe(m.as_str()))
            .filter(|s| !s.is_empty());

        match mtype.as_str() {
            "multichoice" | "truefalse" => {
                let mut q = default_question(stem, "mcq_single".to_string());
                q.explanation = explanation;
                for ac in re_answer_block().captures_iter(body) {
                    let frac: f64 = ac
                        .get(1)
                        .and_then(|m| m.as_str().trim().parse().ok())
                        .unwrap_or(0.0);
                    let opt = ac
                        .get(2)
                        .map(|m| strip_html_safe(m.as_str()))
                        .unwrap_or_default();
                    let idx = q.options.len();
                    q.options.push(opt);
                    if frac > 0.0 {
                        q.correct_option_indices.push(idx);
                    }
                }
                if q.correct_option_indices.len() >= 2 {
                    q.question_type = "mcq_multi".to_string();
                }
                q.answer_key = QuestionPayload::format_answer_key(&q.correct_option_indices);
                out.push(q);
            }
            "numerical" => {
                let mut q = default_question(stem, "numerical".to_string());
                q.explanation = explanation;
                if let Some(ac) = re_answer_block().captures(body) {
                    let val_str = ac.get(2).map(|m| strip_html_safe(m.as_str())).unwrap_or_default();
                    let rest = ac.get(3).map(|m| m.as_str()).unwrap_or("");
                    q.numerical_answer = val_str.parse::<f64>().ok();
                    q.numerical_tolerance = re_tolerance()
                        .captures(rest)
                        .and_then(|c| c.get(1))
                        .and_then(|m| m.as_str().trim().parse::<f64>().ok())
                        .or(Some(0.0));
                    q.answer_key = val_str;
                }
                out.push(q);
            }
            "matching" => {
                let mut q = default_question(stem, "matching".to_string());
                q.explanation = explanation;
                for sc in re_subquestion().captures_iter(body) {
                    let left = sc.get(1).map(|m| strip_html_safe(m.as_str())).unwrap_or_default();
                    let right = sc.get(2).map(|m| strip_html_safe(m.as_str())).unwrap_or_default();
                    if !left.is_empty() {
                        q.matching_pairs.push((left, right));
                    }
                }
                out.push(q);
            }
            "shortanswer" | "cloze" => {
                let mut q = default_question(stem, mtype);
                q.explanation = explanation;
                if let Some(ac) = re_answer_block().captures(body) {
                    q.answer_key = ac.get(2).map(|m| strip_html_safe(m.as_str())).unwrap_or_default();
                }
                out.push(q);
            }
            _ => {
                let mut q = default_question(stem, "short_answer".to_string());
                q.explanation = explanation;
                out.push(q);
            }
        }
    }
    Ok(out)
}

/// Escapes `]]>` sequences inside XML CDATA sections to prevent premature termination / injection.
fn escape_cdata(input: &str) -> String {
    input.replace("]]>", "]]]]><![CDATA[>")
}

/// Serializes MCraft questions into Moodle XML format preserving UTF-8 Indic scripts.
pub fn export_moodle_xml(questions: &[QuestionPayload]) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<quiz>\n");
    for (idx, q) in questions.iter().enumerate() {
        let mtype = match q.question_type.as_str() {
            "mcq_single" | "mcq_multi" => "multichoice",
            "numerical" => "numerical",
            "matching" => "matching",
            "cloze" => "cloze",
            _ => "shortanswer",
        };
        xml.push_str(&format!("  <question type=\"{mtype}\">\n"));
        xml.push_str(&format!(
            "    <name><text>Q{}</text></name>\n",
            idx + 1
        ));
        xml.push_str(&format!(
            "    <questiontext format=\"html\"><text><![CDATA[{}]]></text></questiontext>\n",
            escape_cdata(&q.stem)
        ));
        if let Some(exp) = &q.explanation {
            xml.push_str(&format!(
                "    <generalfeedback format=\"html\"><text><![CDATA[{}]]></text></generalfeedback>\n",
                escape_cdata(exp)
            ));
        }
        xml.push_str(&format!("    <defaultgrade>{}</defaultgrade>\n", q.marks));

        if mtype == "multichoice" {
            let correct = q.effective_correct_indices();
            let single = correct.len() <= 1;
            xml.push_str(&format!("    <single>{}</single>\n", if single { "true" } else { "false" }));
            let each_right = if correct.is_empty() {
                0.0
            } else {
                100.0 / correct.len() as f64
            };
            for (oi, opt) in q.options.iter().enumerate() {
                let frac = if correct.contains(&oi) { each_right } else { 0.0 };
                xml.push_str(&format!(
                    "    <answer fraction=\"{:.2}\" format=\"html\"><text><![CDATA[{}]]></text></answer>\n",
                    frac,
                    escape_cdata(opt)
                ));
            }
        } else if mtype == "numerical" {
            let val = q.numerical_answer.unwrap_or(0.0);
            let tol = q.numerical_tolerance.unwrap_or(0.0);
            xml.push_str(&format!(
                "    <answer fraction=\"100\"><text>{}</text><tolerance>{}</tolerance></answer>\n",
                val, tol
            ));
        } else if mtype == "matching" {
            for (l, r) in &q.matching_pairs {
                xml.push_str(&format!(
                    "    <subquestion format=\"html\"><text>{}</text><answer><text>{}</text></answer></subquestion>\n",
                    escape_xml(l),
                    escape_xml(r)
                ));
            }
        } else {
            xml.push_str(&format!(
                "    <answer fraction=\"100\"><text>{}</text></answer>\n",
                escape_xml(&q.answer_key)
            ));
        }
        xml.push_str("  </question>\n");
    }
    xml.push_str("</quiz>\n");
    xml
}

/// Parses Moodle GIFT format (`MCQ =right ~wrong`, `True/False {T}`, `Matching =A -> B`, `Numerical {#9.8:0.1}`).
pub fn parse_gift_format(gift: &str) -> Result<Vec<QuestionPayload>, AppError> {
    let normalized = gift.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = Vec::new();
    for raw_block in normalized.split("\n\n") {
        let block = raw_block.trim();
        if block.is_empty() || block.starts_with("//") {
            continue;
        }
        let Some(open) = block.find('{') else {
            continue;
        };
        let Some(close) = block.rfind('}') else {
            continue;
        };
        if close <= open {
            continue;
        }
        let stem = block[..open]
            .trim()
            .trim_start_matches("::")
            .split("::")
            .last()
            .unwrap_or("")
            .trim()
            .to_string();
        let body = block[open + 1..close].trim();

        if body.eq_ignore_ascii_case("T") || body.eq_ignore_ascii_case("TRUE") {
            let mut q = default_question(stem, "mcq_single".to_string());
            q.options = vec!["True".into(), "False".into()];
            q.correct_option_indices = vec![0];
            q.answer_key = "A".into();
            out.push(q);
        } else if body.eq_ignore_ascii_case("F") || body.eq_ignore_ascii_case("FALSE") {
            let mut q = default_question(stem, "mcq_single".to_string());
            q.options = vec!["True".into(), "False".into()];
            q.correct_option_indices = vec![1];
            q.answer_key = "B".into();
            out.push(q);
        } else if let Some(num_spec) = body.strip_prefix('#') {
            let mut parts = num_spec.trim().split(':');
            let val = parts.next().and_then(|s| s.trim().parse::<f64>().ok());
            let tol = parts.next().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0);
            let mut q = default_question(stem, "numerical".to_string());
            q.numerical_answer = val;
            q.numerical_tolerance = Some(tol);
            q.answer_key = val.map(|v| v.to_string()).unwrap_or_default();
            out.push(q);
        } else if body.contains("->") {
            let mut q = default_question(stem, "matching".to_string());
            for line in body.lines() {
                let l = line.trim().trim_start_matches('=').trim();
                if let Some((left, right)) = l.split_once("->") {
                    q.matching_pairs.push((left.trim().to_string(), right.trim().to_string()));
                }
            }
            out.push(q);
        } else {
            let mut q = default_question(stem, "mcq_single".to_string());
            for line in body.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix('=') {
                    let idx = q.options.len();
                    q.options.push(rest.trim().to_string());
                    q.correct_option_indices.push(idx);
                } else if let Some(rest) = t.strip_prefix('~') {
                    q.options.push(rest.trim().to_string());
                }
            }
            if q.correct_option_indices.len() >= 2 {
                q.question_type = "mcq_multi".to_string();
            }
            q.answer_key = QuestionPayload::format_answer_key(&q.correct_option_indices);
            out.push(q);
        }
    }
    Ok(out)
}

/// Auto-grades a numerical answer with absolute tolerance (Physics/Chemistry).
pub fn score_numerical_answer(student_val: f64, expected: f64, tolerance: f64) -> bool {
    student_val.is_finite()
        && expected.is_finite()
        && (student_val - expected).abs() <= tolerance.max(0.0)
}

/// Auto-grades matching pairs with proportional partial credit (0.0..=1.0).
pub fn score_matching_pairs(
    student_pairs: &[(String, String)],
    expected_pairs: &[(String, String)],
) -> f64 {
    if expected_pairs.is_empty() {
        return 0.0;
    }
    let mut hits = 0usize;
    for (el, er) in expected_pairs {
        if student_pairs
            .iter()
            .any(|(sl, sr)| sl.trim().eq_ignore_ascii_case(el.trim()) && sr.trim().eq_ignore_ascii_case(er.trim()))
        {
            hits += 1;
        }
    }
    ((hits as f64 / expected_pairs.len() as f64) * 100.0).round() / 100.0
}

/// Auto-grades a cloze/fill-in-the-blank answer (case & whitespace insensitive).
pub fn score_cloze_answer(student_text: &str, expected_text: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let st = norm(student_text);
    expected_text
        .split('|')
        .any(|alt| norm(alt) == st && !st.is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerReviewAssignment {
    pub author_id: String,
    pub reviewer_id: String,
}

/// Deterministic round-robin peer reviewer allocator that never assigns a student to themselves.
pub fn assign_peer_reviewers(
    student_ids: &[String],
    reviewers_per_student: usize,
) -> Vec<PeerReviewAssignment> {
    let n = student_ids.len();
    if n < 2 {
        return Vec::new();
    }
    let k = reviewers_per_student.max(1).min(n - 1);
    let mut out = Vec::with_capacity(n * k);
    for i in 0..n {
        for offset in 1..=k {
            let r = (i + offset) % n;
            out.push(PeerReviewAssignment {
                author_id: student_ids[i].clone(),
                reviewer_id: student_ids[r].clone(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_moodle_xml_roundtrip_indic_and_partial_credit() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<quiz>
  <question type="multichoice">
    <name><text>Q1</text></name>
    <questiontext format="html"><text><![CDATA[<p>प्रकाश संश्लेषण / ದ್ಯುತಿಸಂಶ್ಲೇಷಣೆ requires?</p>]]></text></questiontext>
    <answer fraction="50"><text><![CDATA[Sunlight]]></text></answer>
    <answer fraction="50"><text><![CDATA[Chlorophyll]]></text></answer>
    <answer fraction="0"><text><![CDATA[Plastic]]></text></answer>
  </question>
</quiz>"#;
        let parsed = parse_moodle_xml(xml).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].question_type, "mcq_multi");
        assert!(parsed[0].stem.contains("प्रकाश संश्लेषण"));
        assert!(parsed[0].stem.contains("ದ್ಯುತಿಸಂಶ್ಲೇಷಣೆ"));
        assert_eq!(parsed[0].correct_option_indices, vec![0, 1]);

        let exported = export_moodle_xml(&parsed);
        let reparsed = parse_moodle_xml(&exported).unwrap();
        assert_eq!(reparsed.len(), 1);
        assert_eq!(reparsed[0].options.len(), 3);
    }

    #[test]
    fn test_gift_mcq_tf_matching_and_numerical() {
        let gift = r#"
Capital of India? {
=New Delhi
~Mumbai
~Kolkata
}

Earth is flat. {F}

Match states to capitals {
=Karnataka -> Bengaluru
=Maharashtra -> Mumbai
}

Value of g (m/s^2) {#9.8:0.1}
"#;
        let qs = parse_gift_format(gift).unwrap();
        assert_eq!(qs.len(), 4);
        assert_eq!(qs[0].answer_key, "A");
        assert_eq!(qs[1].answer_key, "B");
        assert_eq!(qs[2].matching_pairs.len(), 2);
        assert_eq!(qs[3].numerical_answer, Some(9.8));
        assert!(score_numerical_answer(9.85, 9.8, 0.1));
        assert!(!score_numerical_answer(10.5, 9.8, 0.1));
        assert_eq!(
            score_matching_pairs(
                &[("Karnataka".into(), "Bengaluru".into())],
                &qs[2].matching_pairs
            ),
            0.5
        );
    }

    #[test]
    fn test_peer_reviewer_allocator_never_self_assigns() {
        let students: Vec<String> = (1..=6).map(|i| format!("stu_{i}")).collect();
        let pairs = assign_peer_reviewers(&students, 2);
        assert_eq!(pairs.len(), 12);
        for p in pairs {
            assert_ne!(p.author_id, p.reviewer_id);
        }
    }

    #[test]
    fn test_moodle_xml_cdata_escaping_and_gift_crlf() {
        let mut q = default_question("Check arr[a[0]]>0 in C++".to_string(), "mcq_single".to_string());
        q.options = vec!["val]]>end".to_string(), "ok".to_string()];
        q.correct_option_indices = vec![0];
        q.explanation = Some("Note ]]> escaped".to_string());
        let xml = export_moodle_xml(&[q]);
        assert!(!xml.contains("arr[a[0]]>0]]></text>"));
        assert!(xml.contains("]]]]><![CDATA[>"));

        let crlf_gift = "Q1 {T}\r\n\r\nQ2 {F}\r\n\r\nValue {#9.8:0.1}";
        let parsed = parse_gift_format(crlf_gift).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].answer_key, "A");
        assert_eq!(parsed[1].answer_key, "B");
        assert_eq!(parsed[2].numerical_answer, Some(9.8));
    }
}
