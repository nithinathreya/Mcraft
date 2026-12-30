//! Offline Phygital DIAL Code Generator & Validator (Sunbird ED Knowlg pattern).
//! Uses an unambiguous Crockford-inspired alphabet excluding `0`, `O`, `1`, and `I`
//! so printed QR fallback codes on Indian textbooks/worksheets are never misread.

use crate::error::AppError;
use crate::storage::db::DbPool;
use rand::Rng;

const DIAL_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Normalizes a board string into a crisp 2-character uppercase code.
fn board_prefix(board: Option<&str>) -> String {
    let raw = board.unwrap_or("MC").trim().to_ascii_uppercase();
    match raw.as_str() {
        "CBSE" => "CB".into(),
        "ICSE" | "CISCE" => "IC".into(),
        "NCERT" => "NC".into(),
        "NIOS" => "NI".into(),
        "IB" => "IB".into(),
        "JEE" => "JE".into(),
        "NEET" => "NE".into(),
        s if s.starts_with("KA") => "KA".into(),
        s if s.starts_with("TN") => "TN".into(),
        s if s.starts_with("MH") => "MH".into(),
        s if s.starts_with("UP") => "UP".into(),
        s if s.starts_with("KL") => "KL".into(),
        other => {
            let clean: String = other
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(2)
                .collect();
            if clean.is_empty() {
                "XX".into()
            } else if clean.len() == 1 {
                format!("{clean}X")
            } else {
                clean
            }
        }
    }
}

/// Normalizes a grade string into a 2-character token (e.g. "9" -> "09", "10" -> "10", "XII" -> "12").
fn grade_token(grade: Option<&str>) -> String {
    let raw = grade.unwrap_or("00").trim().to_ascii_uppercase();
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if let Ok(n) = digits.parse::<u32>() {
        return format!("{:02}", n.min(99));
    }
    match raw.as_str() {
        "IX" => "09".into(),
        "X" => "10".into(),
        "XI" => "11".into(),
        "XII" => "12".into(),
        _ => "00".into(),
    }
}

/// Normalizes a subject name/code into a 3-character uppercase token (e.g. "Science" -> "SCI").
fn subject_token(subject: Option<&str>) -> String {
    let clean: String = subject
        .unwrap_or("GEN")
        .trim()
        .to_ascii_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(3)
        .collect();
    if clean.is_empty() {
        "GEN".into()
    } else {
        format!("{clean:X<3}")
    }
}

/// Generates a random 4-character suffix using only unambiguous characters (no `0/O/1/I`).
pub fn random_short_suffix(len: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..DIAL_ALPHABET.len());
            DIAL_ALPHABET[idx] as char
        })
        .collect()
}

/// Builds a formatted DIAL code string: `MC-<BOARD2><GRADE2>-<SUBJ3>-<SHORT4>`.
pub fn format_dial_code(
    board: Option<&str>,
    grade: Option<&str>,
    subject: Option<&str>,
    suffix: &str,
) -> String {
    format!(
        "MC-{}{}-{}-{}",
        board_prefix(board),
        grade_token(grade),
        subject_token(subject),
        suffix.to_ascii_uppercase()
    )
}

/// Normalizes user-typed DIAL codes (trim + uppercase + replace accidental spaces with hyphens).
pub fn normalize_dial_code(raw: &str) -> String {
    raw.trim()
        .to_ascii_uppercase()
        .replace(' ', "-")
        .trim_start_matches("MCRAFT://DIAL/")
        .to_string()
}

/// Validates DIAL code format and guarantees the unambiguous suffix alphabet.
pub fn is_valid_dial_code(code: &str) -> bool {
    let normalized = normalize_dial_code(code);
    let parts: Vec<&str> = normalized.split('-').collect();
    if parts.len() != 4 || parts[0] != "MC" {
        return false;
    }
    let board_grade = parts[1];
    let subj = parts[2];
    let suffix = parts[3];
    board_grade.len() == 4
        && board_grade.chars().all(|c| c.is_ascii_alphanumeric())
        && subj.len() == 3
        && subj.chars().all(|c| c.is_ascii_alphabetic())
        && suffix.len() >= 4
        && suffix.len() <= 8
        && suffix.bytes().all(|b| DIAL_ALPHABET.contains(&b))
}

/// Generates a collision-free DIAL code checked against the SQLCipher `dial_codes` table.
pub fn mint_unique_dial_code(
    pool: &DbPool,
    board: Option<&str>,
    grade: Option<&str>,
    subject: Option<&str>,
) -> Result<String, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    for attempt in 0..32 {
        let len = if attempt < 16 { 4 } else { 6 };
        let candidate = format_dial_code(board, grade, subject, &random_short_suffix(len));
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM dial_codes WHERE code = ?1)",
                [&candidate],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !exists {
            return Ok(candidate);
        }
    }
    Err(AppError::Database(
        "Unable to generate a unique DIAL code after 32 attempts.".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn dial_code_excludes_ambiguous_chars_and_validates() {
        let forbidden = ['0', 'O', '1', 'I'];
        let mut seen = HashSet::new();
        for _ in 0..500 {
            let suffix = random_short_suffix(4);
            assert!(
                suffix.chars().all(|c| !forbidden.contains(&c)),
                "suffix contained ambiguous char: {suffix}"
            );
            let code = format_dial_code(Some("CBSE"), Some("10"), Some("Science"), &suffix);
            assert!(code.starts_with("MC-CB10-SCI-"));
            assert!(is_valid_dial_code(&code));
            seen.insert(code);
        }
        assert!(seen.len() > 490, "expected high entropy suffixes");
    }

    #[test]
    fn dial_code_validation_rejects_bad_codes() {
        assert!(!is_valid_dial_code("MC-CB10-SCI-0O1I"));
        assert!(!is_valid_dial_code("BAD-10-SCI-4F9A"));
        assert!(!is_valid_dial_code("MC-CB10-SC-4F9A"));
        assert!(is_valid_dial_code("mcraft://dial/mc-nc09-mat-4f9a"));
    }
}
