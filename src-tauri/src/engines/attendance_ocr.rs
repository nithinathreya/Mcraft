use crate::domain::attendance::AttendanceEntry;
use crate::domain::lms::StudentPayload;
use crate::engines::ocr_pipeline::OcrWord;
use strsim::normalized_levenshtein;

/// Classify a raw OCR token into MCraft attendance status.
pub fn classify_attendance_token(raw: &str) -> (&'static str, f64) {
    let t = raw.trim().to_uppercase();
    match t.as_str() {
        "P" | "✓" | "/" | "1" | "PR" | "PRESENT" => ("present", 0.96),
        "A" | "✗" | "X" | "0" | "AB" | "ABSENT" => ("absent", 0.95),
        "L" | "LATE" => ("late", 0.90),
        "E" | "ML" | "EXCUSED" => ("excused", 0.90),
        _ => ("present", 0.62), // Low confidence -> teacher review
    }
}

/// Match OCR lines against a class's enrolled student roster and extract P/A/L/E marks.
pub fn parse_attendance_words(
    words: &[OcrWord],
    roster: &[(String, StudentPayload)],
) -> Vec<AttendanceEntry> {
    let mut lines: std::collections::BTreeMap<i32, Vec<&OcrWord>> = std::collections::BTreeMap::new();
    for w in words {
        lines.entry(w.line_num).or_default().push(w);
    }

    let line_strings: Vec<(String, String, f64)> = lines
        .values()
        .map(|ws| {
            let full = ws.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            let last_tok = ws.last().map(|w| w.text.clone()).unwrap_or_default();
            let last_conf = ws.last().map(|w| w.confidence).unwrap_or(0.6);
            (full, last_tok, last_conf)
        })
        .collect();

    roster
        .iter()
        .map(|(stu_id, stu)| {
            let mut best_match: Option<(&str, f64, &str)> = None;
            for (line_txt, last_tok, tok_conf) in &line_strings {
                let name_sim = normalized_levenshtein(
                    &line_txt.to_lowercase(),
                    &stu.full_name.to_lowercase(),
                );
                let has_roll = line_txt.split_whitespace().any(|w| w == stu.roll_no);
                if has_roll || name_sim > 0.45 {
                    let (status, base_conf) = classify_attendance_token(last_tok);
                    let conf = (base_conf * 0.5 + tok_conf * 0.5).clamp(0.0, 1.0);
                    best_match = Some((status, conf, last_tok.as_str()));
                    break;
                }
            }

            let (status, confidence, raw_token) =
                best_match.unwrap_or(("present", 0.55, "?"));

            AttendanceEntry {
                student_id: stu_id.clone(),
                roll_no: stu.roll_no.clone(),
                student_name: stu.full_name.clone(),
                status: status.to_string(),
                raw_ocr_token: raw_token.to_string(),
                confidence,
                manually_overridden: false,
                remarks: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attendance_ocr_roster_matching() {
        let roster = vec![
            (
                "stu_01".into(),
                StudentPayload {
                    class_id: "cls_10_a".into(),
                    roll_no: "01".into(),
                    full_name: "Aarav Sharma".into(),
                    admission_no: None,
                    guardian_name: None,
                    guardian_contact: None,
                    indian_meta: None,
                },
            ),
            (
                "stu_02".into(),
                StudentPayload {
                    class_id: "cls_10_a".into(),
                    roll_no: "02".into(),
                    full_name: "Diya Nair".into(),
                    admission_no: None,
                    guardian_name: None,
                    guardian_contact: None,
                    indian_meta: None,
                },
            ),
        ];

        let words = vec![
            OcrWord { text: "01".into(), confidence: 0.98, script: "eng".into(), page_number: 1, line_num: 1, left: 0, top: 0, width: 10, height: 10 },
            OcrWord { text: "Aarav".into(), confidence: 0.95, script: "eng".into(), page_number: 1, line_num: 1, left: 20, top: 0, width: 30, height: 10 },
            OcrWord { text: "P".into(), confidence: 0.97, script: "eng".into(), page_number: 1, line_num: 1, left: 80, top: 0, width: 10, height: 10 },
            OcrWord { text: "02".into(), confidence: 0.96, script: "eng".into(), page_number: 1, line_num: 2, left: 0, top: 20, width: 10, height: 10 },
            OcrWord { text: "Diya".into(), confidence: 0.94, script: "eng".into(), page_number: 1, line_num: 2, left: 20, top: 20, width: 30, height: 10 },
            OcrWord { text: "A".into(), confidence: 0.95, script: "eng".into(), page_number: 1, line_num: 2, left: 80, top: 20, width: 10, height: 10 },
        ];

        let entries = parse_attendance_words(&words, &roster);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].status, "present");
        assert_eq!(entries[1].status, "absent");
        assert!(entries[0].confidence >= 0.85);
    }
}
