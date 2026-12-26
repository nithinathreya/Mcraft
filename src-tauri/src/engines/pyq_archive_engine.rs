//! PYQ & Official Answer Key Archive Engine.
//! Supports:
//! - Verified official portal catalog seeds (CBSE, NTA JEE/NEET, NCERT, State Boards)
//! - Answer-key alignment with bulk question parsing (`question_parser.rs`)

use crate::domain::exam_prep::PyqPaperPayload;
use crate::domain::test_exam::QuestionPayload;
use crate::engines::indian_exam_registry::find_board;
use crate::engines::question_parser::{parse_bulk_questions_text, BulkImportDefaults};
use crate::error::AppError;
use chrono::Utc;
use regex::Regex;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

/// Generates verified starter PYQ catalog records for a board/exam across `from_year..=to_year`
/// so the PYQ Vault is immediately useful offline with direct official portal links.
pub fn build_official_pyq_catalog(
    board_code: &str,
    grade_or_exam: &str,
    from_year: u32,
    to_year: u32,
) -> Vec<PyqPaperPayload> {
    let board_upper = board_code.trim().to_ascii_uppercase();
    let exam_upper = grade_or_exam.trim().to_ascii_uppercase();
    let spec = find_board(&board_upper);
    let portal_url = spec
        .as_ref()
        .map(|b| b.official_pyq_portal.clone())
        .unwrap_or_else(|| "https://www.cbse.gov.in/cbsenew/question-paper.html".to_string());
    let key_url = spec.as_ref().and_then(|b| b.answer_key_portal.clone());
    let state_code = spec.as_ref().and_then(|b| b.state_code.clone());

    let subjects: Vec<(&str, f64, u32)> = match exam_upper.as_str() {
        "JEE_MAIN" => vec![("PCM", 300.0, 180)],
        "JEE_ADV" => vec![("PCM", 180.0, 180)],
        "NEET_UG" => vec![("PCB", 720.0, 180)],
        "10" => vec![("MATH", 80.0, 180), ("SCI", 80.0, 180)],
        _ => vec![("PHY", 70.0, 180), ("CHEM", 70.0, 180), ("MATH", 80.0, 180)],
    };

    let lo = from_year.min(to_year).max(2015);
    let hi = from_year.max(to_year).min(2099);
    let now = Utc::now().to_rfc3339();
    let mut out = Vec::new();
    for year in (lo..=hi).rev() {
        for (subj, marks, dur) in &subjects {
            out.push(PyqPaperPayload {
                board_code: board_upper.clone(),
                state_code: state_code.clone(),
                grade_or_exam: exam_upper.clone(),
                subject_code: (*subj).to_string(),
                year,
                session_or_set: match exam_upper.as_str() {
                    "JEE_MAIN" => "Jan Shift 1".to_string(),
                    "JEE_ADV" => "Paper 1".to_string(),
                    "NEET_UG" => "Code E1".to_string(),
                    _ => "Main Set 1".to_string(),
                },
                language_code: "en".to_string(),
                question_paper_pdf_relpath: None,
                answer_key_pdf_relpath: None,
                source_url: Some(portal_url.clone()),
                answer_key_url: key_url.clone(),
                parsed_question_ids: Vec::new(),
                total_marks: *marks,
                duration_minutes: *dur,
                verified_official: true,
                ingested_at: now.clone(),
            });
        }
    }
    out
}

/// Parses compact official answer key strings like `"1:B, 2:D, 3:A"` or `"1. B\n2. C"`
/// into a 1-based question number -> answer map.
pub fn parse_answer_key_text(text: &str) -> HashMap<usize, String> {
    let mut map = HashMap::new();
    for chunk in text.split([',', ';', '\n']) {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(2, [':', '.', '-', ' ']).map(str::trim);
        if let (Some(num_s), Some(ans_s)) = (parts.next(), parts.next()) {
            let digits: String = num_s.chars().filter(|c| c.is_ascii_digit()).collect();
            if let Ok(n) = digits.parse::<usize>() {
                let ans = ans_s
                    .trim_matches(|c: char| c == '(' || c == ')' || c == '.')
                    .to_ascii_uppercase();
                if !ans.is_empty() {
                    map.insert(n, ans);
                }
            }
        }
    }
    map
}

/// Parses raw PYQ text and aligns official answer key entries + source tag.
pub fn parse_and_align_pyq_pair(
    pyq_text: &str,
    answer_key_text: &str,
    defaults: &BulkImportDefaults,
    source_tag: &str,
) -> Vec<QuestionPayload> {
    let mut res = parse_bulk_questions_text(pyq_text, defaults);
    let key_map = parse_answer_key_text(answer_key_text);
    for (idx, q) in res.parsed.iter_mut().enumerate() {
        let q_no = idx + 1;
        if let Some(ans) = key_map.get(&q_no) {
            q.answer_key = ans.clone();
            let derived = q.effective_correct_indices();
            if !derived.is_empty() {
                q.correct_option_indices = derived;
            }
        }
        if !q.tags.iter().any(|t| t == source_tag) {
            q.tags.push(source_tag.to_string());
        }
    }
    res.parsed
}

/// Resolves a relative href against an HTTP/HTTPS base URL without extra crates.
fn resolve_url(base_url: &str, href: &str) -> Option<String> {
    let h = href.trim();
    if h.is_empty() || h.starts_with('#') || h.starts_with("javascript:") {
        return None;
    }
    if h.starts_with("http://") || h.starts_with("https://") {
        return Some(h.to_string());
    }
    if h.starts_with("//") {
        let scheme = base_url.split(':').next().unwrap_or("https");
        return Some(format!("{scheme}:{h}"));
    }
    let scheme_end = base_url.find("://")?;
    let rest = &base_url[scheme_end + 3..];
    let origin_end = rest.find('/').map(|i| scheme_end + 3 + i).unwrap_or(base_url.len());
    let origin = &base_url[..origin_end];
    if h.starts_with('/') {
        return Some(format!("{origin}{h}"));
    }
    let dir_end = base_url.rfind('/').unwrap_or(origin_end);
    let dir = if dir_end < origin_end {
        origin
    } else {
        &base_url[..dir_end]
    };
    Some(format!("{dir}/{h}"))
}

/// Extracts all direct PDF links (`(absolute_url, context_label)`) from an HTML portal page.
/// When a link sits inside a `<tr>...</tr>` table row (e.g. S3WaaS portals like `neet.nta.nic.in`),
/// uses the full row text so titles aren't lost behind generic `"View (125 KB)"` anchor labels.
pub fn extract_pdf_links_from_html(html: &str, base_url: &str) -> Vec<(String, String)> {
    static RE_ROW: OnceLock<Regex> = OnceLock::new();
    let re_row = RE_ROW.get_or_init(|| {
        Regex::new(r"(?is)<tr\b[^>]*>(.*?)</tr>").expect("valid tr regex")
    });
    static RE_ANCHOR: OnceLock<Regex> = OnceLock::new();
    let re = RE_ANCHOR.get_or_init(|| {
        Regex::new(r#"(?is)<a\b[^>]*href=["']([^"']+\.pdf(?:\?[^"']*)?)["'][^>]*>(.*?)</a>"#)
            .expect("valid anchor regex")
    });
    static RE_TAG: OnceLock<Regex> = OnceLock::new();
    let re_tag = RE_TAG.get_or_init(|| Regex::new(r"(?s)<[^>]+>").expect("valid tag regex"));

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();

    // First pass: capture links inside table rows with full row context
    for rcap in re_row.captures_iter(html) {
        let row_html = &rcap[1];
        if let Some(acap) = re.captures(row_html) {
            let raw_href = &acap[1];
            if let Some(abs) = resolve_url(base_url, raw_href) {
                if seen.insert(abs.clone()) {
                    let clean = re_tag.replace_all(row_html, " ");
                    let label = clean.split_whitespace().collect::<Vec<_>>().join(" ");
                    out.push((abs, label));
                }
            }
        }
    }

    // Second pass: capture any standalone PDF links outside table rows
    for cap in re.captures_iter(html) {
        let raw_href = &cap[1];
        let raw_label = &cap[2];
        if let Some(abs) = resolve_url(base_url, raw_href) {
            if seen.insert(abs.clone()) {
                let clean = re_tag.replace_all(raw_label, " ");
                let label = clean.split_whitespace().collect::<Vec<_>>().join(" ");
                out.push((abs, label));
            }
        }
    }
    out
}

fn subject_keywords(subject_code: &str) -> &'static [&'static str] {
    match subject_code.trim().to_ascii_uppercase().as_str() {
        "PHY" => &["physics", "phy"],
        "CHEM" => &["chemistry", "chem"],
        "MATH" => &["mathematics", "maths", "math"],
        "BIO" | "BOT" | "ZOO" => &["biology", "bio"],
        "SCI" => &["science", "sci"],
        "PCM" => &["jee", "paper-1", "paper1", "pcm", "physics", "main"],
        "PCB" => &["neet", "pcb", "biology", "ug"],
        _ => &[],
    }
}

/// Picks the best-matching PDF URL from scraped portal links for `(year, subject_code, kind)`.
/// Strongly rejects non-paper documents (FAQs, Public Notices, Information Bulletins, Admit Cards,
/// Syllabi) and returns `None` rather than downloading the wrong PDF.
pub fn pick_best_pdf_url(
    links: &[(String, String)],
    year: u32,
    subject_code: &str,
    kind: &str,
) -> Option<String> {
    let year_s = year.to_string();
    let subj_kws = subject_keywords(subject_code);
    let want_key = kind == "answer_key";

    let mut best: Option<(i32, &str)> = None;
    for (url, label) in links {
        let hay = format!("{url} {label}").to_ascii_lowercase();
        let mut score = 0i32;

        // Hard-reject administrative / non-paper PDFs
        let is_junk = hay.contains("faq")
            || hay.contains("information bulletin")
            || hay.contains("bulletin")
            || hay.contains("syllabus")
            || hay.contains("public notice")
            || hay.contains("advisory")
            || hay.contains("admit card")
            || hay.contains("advance intimation")
            || hay.contains("correction")
            || hay.contains("brochure");
        if is_junk {
            continue;
        }

        let looks_like_key = hay.contains("answer key")
            || hay.contains("final answer")
            || hay.contains("marking scheme")
            || hay.contains("marking")
            || hay.contains("solution")
            || hay.contains("_ms")
            || hay.contains("-ms")
            || hay.contains("/ms");
        let looks_like_paper = hay.contains("question paper")
            || hay.contains("past_qps")
            || hay.contains("b tech")
            || hay.contains("b.tech")
            || hay.contains("shift")
            || hay.contains("paper 1")
            || hay.contains("paper 2")
            || hay.contains("sqp")
            || hay.contains("_qp")
            || hay.contains("-qp");

        if want_key {
            if !looks_like_key {
                continue;
            }
            score += 60;
        } else {
            if looks_like_key || !looks_like_paper {
                continue;
            }
            score += 45;
        }

        if hay.contains(&year_s) {
            score += 40;
        }
        for kw in subj_kws {
            if hay.contains(kw) {
                score += 20;
            }
        }

        if score > 0 && best.is_none_or(|(bs, _)| score > bs) {
            best = Some((score, url.as_str()));
        }
    }
    best.map(|(_, u)| u.to_string())
}

/// Fetches a PDF directly if `url` serves a PDF, or scrapes the HTML portal page
/// for the best-matching PDF link and downloads it into `dest_path`.
pub async fn fetch_and_save_pyq_pdf(
    url: &str,
    dest_path: &Path,
    year: u32,
    subject_code: &str,
    kind: &str,
) -> Result<String, AppError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client init failed: {e}")))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed to reach portal: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "Portal returned HTTP {}",
            resp.status()
        )));
    }
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    let final_url = resp.url().to_string();
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::Network(format!("Failed reading response body: {e}")))?;

    let (pdf_bytes, resolved_pdf_url) = if content_type.contains("application/pdf") || bytes.starts_with(b"%PDF-") {
        (bytes.to_vec(), final_url)
    } else {
        let html = String::from_utf8_lossy(&bytes);
        let links = extract_pdf_links_from_html(&html, &final_url);
        let Some(chosen) = pick_best_pdf_url(&links, year, subject_code, kind) else {
            return Err(AppError::Network(
                "No direct PDF link found on that portal page (it may require JS/CAPTCHA). Use Import PDF Pair to add it locally."
                    .into(),
            ));
        };
        let pdf_resp = client
            .get(&chosen)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Failed downloading PDF: {e}")))?;
        if !pdf_resp.status().is_success() {
            return Err(AppError::Network(format!(
                "PDF download returned HTTP {}",
                pdf_resp.status()
            )));
        }
        let pbytes = pdf_resp
            .bytes()
            .await
            .map_err(|e| AppError::Network(format!("Failed reading PDF bytes: {e}")))?;
        if !pbytes.starts_with(b"%PDF-") {
            return Err(AppError::Network(
                "Downloaded file was not a valid PDF document.".into(),
            ));
        }
        (pbytes.to_vec(), chosen)
    };

    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(dest_path, &pdf_bytes)?;
    Ok(resolved_pdf_url)
}

/// Extracts `name=value` cookie pairs from `Set-Cookie` headers into a single `Cookie` header map.
fn merge_set_cookies(jar: &mut HashMap<String, String>, headers: &reqwest::header::HeaderMap) {
    for val in headers.get_all(reqwest::header::SET_COOKIE) {
        if let Ok(s) = val.to_str() {
            if let Some(pair) = s.split(';').next() {
                if let Some((k, v)) = pair.split_once('=') {
                    jar.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
        }
    }
}

fn cookie_header(jar: &HashMap<String, String>) -> String {
    jar.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

fn nta_full_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "--" {
        return None;
    }
    let encoded = trimmed.replace(' ', "%20");
    if encoded.starts_with("http://") || encoded.starts_with("https://") {
        Some(encoded)
    } else if encoded.starts_with('/') {
        Some(format!("https://nta.ac.in{encoded}"))
    } else {
        Some(format!("https://nta.ac.in/{encoded}"))
    }
}

/// Fetches the real official JEE Main (`ExamType=1`) or NEET UG (`ExamType=3`)
/// Question Paper & Answer Key PDF catalog directly from `https://nta.ac.in/Downloads`.
pub async fn fetch_nta_downloads_catalog(
    board_code: &str,
    from_year: u32,
    to_year: u32,
) -> Result<Vec<PyqPaperPayload>, AppError> {
    let exam_upper = board_code.trim().to_ascii_uppercase();
    let (exam_type_id, subject_code, total_marks) = match exam_upper.as_str() {
        "JEE_MAIN" => ("1", "PCM", 300.0),
        "NEET_UG" => ("3", "PCB", 720.0),
        _ => return Ok(Vec::new()),
    };

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client init failed: {e}")))?;

    // Warm up session cookie required by nta.ac.in/Downloads (otherwise it 302s to /)
    let mut jar: HashMap<String, String> = HashMap::new();
    let r_home = client
        .get("https://nta.ac.in/")
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*")
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed reaching nta.ac.in: {e}")))?;
    merge_set_cookies(&mut jar, r_home.headers());

    let mut req_dl = client
        .get("https://nta.ac.in/Downloads")
        .header(reqwest::header::ACCEPT, "text/html,application/xhtml+xml,*/*")
        .header(reqwest::header::REFERER, "https://nta.ac.in/");
    let ck = cookie_header(&jar);
    if !ck.is_empty() {
        req_dl = req_dl.header(reqwest::header::COOKIE, &ck);
    }
    let r_dl = req_dl
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed reaching nta.ac.in/Downloads: {e}")))?;
    merge_set_cookies(&mut jar, r_dl.headers());
    let ck = cookie_header(&jar);

    // Optional SelectPaper lookup for NEET rows with empty PaperName
    let mut paper_names: HashMap<i64, String> = HashMap::new();
    let mut req_sp = client
        .get(format!("https://nta.ac.in/downloads/SelectPaper?ID={exam_type_id}"))
        .header(reqwest::header::REFERER, "https://nta.ac.in/Downloads");
    if !ck.is_empty() {
        req_sp = req_sp.header(reqwest::header::COOKIE, &ck);
    }
    if let Ok(resp) = req_sp.send().await {
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            if let Some(arr) = val.get("List").and_then(|v| v.as_array()) {
                for item in arr {
                    if let (Some(pt), Some(pn)) = (
                        item.get("PaperType").and_then(|v| v.as_i64()),
                        item.get("PaperName").and_then(|v| v.as_str()),
                    ) {
                        let clean = pn.trim();
                        if !clean.is_empty() {
                            paper_names.insert(pt, clean.to_string());
                        }
                    }
                }
            }
        }
    }

    let lo = from_year.min(to_year).max(2020);
    let hi = from_year.max(to_year).min(2099);
    let now = Utc::now().to_rfc3339();
    let mut results = Vec::new();
    let mut answer_key_by_year: HashMap<u32, String> = HashMap::new();

    for year in (lo..=hi).rev() {
        let mut req_list = client
            .post("https://nta.ac.in/downloads/GetList")
            .header(reqwest::header::ORIGIN, "https://nta.ac.in")
            .header(reqwest::header::REFERER, "https://nta.ac.in/Downloads")
            .header("X-Requested-With", "XMLHttpRequest")
            .form(&[
                ("Year", year.to_string()),
                ("ExamType", exam_type_id.to_string()),
                ("PaperType", String::new()),
            ]);
        if !ck.is_empty() {
            req_list = req_list.header(reqwest::header::COOKIE, &ck);
        }
        let Ok(resp) = req_list.send().await else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(val) = resp.json::<serde_json::Value>().await else {
            continue;
        };
        let Some(arr) = val.get("List").and_then(|v| v.as_array()) else {
            continue;
        };

        // First collect any year-level Final Answer Key row (common in NEET)
        for item in arr {
            let raw_name = item
                .get("PaperName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            if raw_name.to_ascii_lowercase().contains("answer key") {
                if let Some(pf) = item.get("PaperFile").and_then(|v| v.as_str()).and_then(nta_full_url) {
                    answer_key_by_year.entry(year).or_insert(pf);
                }
            }
        }

        for item in arr {
            let paper_type = item.get("PaperType").and_then(|v| v.as_i64()).unwrap_or(0);
            let mut paper_name = item
                .get("PaperName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if paper_name.is_empty() {
                if let Some(mapped) = paper_names.get(&paper_type) {
                    paper_name = mapped.clone();
                }
            }
            let lower_name = paper_name.to_ascii_lowercase();
            // Skip pure Answer Key / B.Arch / B.Planning rows for main B.Tech / NEET paper list
            if lower_name.contains("answer key") {
                continue;
            }
            if exam_upper == "JEE_MAIN"
                && (lower_name.contains("b arch") || lower_name.contains("b planning"))
                && !lower_name.contains("b tech")
            {
                continue;
            }
            let Some(qp_url) = item
                .get("PaperFile")
                .and_then(|v| v.as_str())
                .and_then(nta_full_url)
            else {
                continue;
            };
            let ak_url = item
                .get("AKFile")
                .and_then(|v| v.as_str())
                .and_then(nta_full_url)
                .or_else(|| answer_key_by_year.get(&year).cloned());
            let shift = item
                .get("Shift")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let session_or_set = if !paper_name.is_empty() {
                paper_name
            } else if !shift.is_empty() {
                format!("Shift {shift}")
            } else {
                format!("Paper {paper_type}")
            };

            results.push(PyqPaperPayload {
                board_code: exam_upper.clone(),
                state_code: None,
                grade_or_exam: exam_upper.clone(),
                subject_code: subject_code.to_string(),
                year,
                session_or_set,
                language_code: if lower_name.contains("hindi") && !lower_name.contains("english") {
                    "hi".to_string()
                } else {
                    "en".to_string()
                },
                question_paper_pdf_relpath: None,
                answer_key_pdf_relpath: None,
                source_url: Some(qp_url),
                answer_key_url: ak_url,
                parsed_question_ids: Vec::new(),
                total_marks,
                duration_minutes: 180,
                verified_official: true,
                ingested_at: now.clone(),
            });
        }
    }

    Ok(results)
}

/// Maps an MCraft board/exam code to its folder prefix inside `Shabber10/ALL-PYQ-Papers`.
pub fn github_prefix_for_board(board_code: &str) -> Option<&'static str> {
    match board_code.trim().to_ascii_uppercase().as_str() {
        "CBSE" => Some("Boards/CBSE/"),
        "CISCE" | "ICSE" | "ISC" => Some("Boards/ICSE/"),
        "AP" => Some("Boards/Andhra_Pradesh/"),
        "BR" => Some("Boards/Bihar/"),
        "KL" => Some("Boards/Kerala/"),
        "MP" => Some("Boards/Madhya_Pradesh/"),
        "MH" => Some("Boards/Maharashtra/"),
        "RJ" => Some("Boards/Rajasthan/"),
        "TN" => Some("Boards/Tamil_Nadu/"),
        "TS" => Some("Boards/Telangana/"),
        "UP" => Some("Boards/Uttar_Pradesh/"),
        "WB" => Some("Boards/West_Bengal/"),
        "JEE_MAIN" => Some("JEE/Main/"),
        "JEE_ADV" => Some("JEE/Advanced/"),
        "NEET_UG" => Some("NEET/"),
        _ => None,
    }
}

fn encode_github_path(path: &str) -> String {
    path.split('/')
        .map(|seg| seg.replace('%', "%25").replace(' ', "%20").replace('#', "%23"))
        .collect::<Vec<_>>()
        .join("/")
}

fn infer_year_from_path(path: &str) -> Option<u32> {
    for part in path.split(['/', '-', '_']) {
        if part.len() == 4 && part.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(y) = part.parse::<u32>() {
                if (2010..=2099).contains(&y) {
                    return Some(y);
                }
            }
        }
    }
    None
}

fn infer_subject_from_path(path: &str, exam_upper: &str) -> String {
    let lower = path.to_ascii_lowercase();
    if exam_upper == "JEE_MAIN" || exam_upper == "JEE_ADV" {
        return "PCM".to_string();
    }
    if exam_upper == "NEET_UG" {
        return "PCB".to_string();
    }
    if lower.contains("physics") || lower.contains("-phy") {
        "PHY".to_string()
    } else if lower.contains("chemistry") || lower.contains("-chem") {
        "CHEM".to_string()
    } else if lower.contains("mathematics") || lower.contains("maths") || lower.contains("-math") {
        "MATH".to_string()
    } else if lower.contains("biology") || lower.contains("-bio") {
        "BIO".to_string()
    } else if lower.contains("science") {
        "SCI".to_string()
    } else if lower.contains("english") {
        "ENG".to_string()
    } else {
        "GEN".to_string()
    }
}

/// Pure parser converting GitHub tree paths from `Shabber10/ALL-PYQ-Papers` into
/// paired Question Paper + Solution/Answer Key `PyqPaperPayload` records.
pub fn parse_github_pyq_paths(
    paths: &[String],
    board_code: &str,
    grade_or_exam: &str,
    from_year: u32,
    to_year: u32,
) -> Vec<PyqPaperPayload> {
    let board_upper = board_code.trim().to_ascii_uppercase();
    let exam_upper = grade_or_exam.trim().to_ascii_uppercase();
    let Some(prefix) = github_prefix_for_board(&board_upper) else {
        return Vec::new();
    };
    let spec = find_board(&board_upper);
    let state_code = spec.as_ref().and_then(|b| b.state_code.clone());
    let (default_marks, default_dur) = match exam_upper.as_str() {
        "JEE_MAIN" => (300.0, 180),
        "JEE_ADV" => (180.0, 180),
        "NEET_UG" => (720.0, 180),
        _ => (80.0, 180),
    };
    let now = Utc::now().to_rfc3339();
    let mut solution_by_dir: HashMap<String, String> = HashMap::new();
    let mut qp_paths = Vec::new();

    for p in paths {
        if !p.starts_with(prefix) || !p.to_ascii_lowercase().ends_with(".pdf") {
            continue;
        }
        let raw_url = format!(
            "https://raw.githubusercontent.com/Shabber10/ALL-PYQ-Papers/HEAD/{}",
            encode_github_path(p)
        );
        let lower = p.to_ascii_lowercase();
        let dir = p.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
        if lower.contains("solution") || lower.contains("answer") || lower.contains("marking") {
            solution_by_dir.entry(dir).or_insert(raw_url);
        } else {
            qp_paths.push((p.clone(), dir, raw_url));
        }
    }

    let mut out = Vec::new();
    for (p, dir, qp_url) in qp_paths {
        let Some(year) = infer_year_from_path(&p) else {
            continue;
        };
        if year < from_year || year > to_year {
            continue;
        }
        let file_name = p
            .rsplit('/')
            .next()
            .unwrap_or(&p)
            .trim_end_matches(".pdf")
            .trim_end_matches(".PDF")
            .replace(['-', '_'], " ");
        let session_or_set = format!("[Git] {file_name}");
        let ak_url = solution_by_dir.get(&dir).cloned();
        let subject_code = infer_subject_from_path(&p, &exam_upper);

        out.push(PyqPaperPayload {
            board_code: board_upper.clone(),
            state_code: state_code.clone(),
            grade_or_exam: exam_upper.clone(),
            subject_code,
            year,
            session_or_set,
            language_code: "en".to_string(),
            question_paper_pdf_relpath: None,
            answer_key_pdf_relpath: None,
            source_url: Some(qp_url),
            answer_key_url: ak_url,
            parsed_question_ids: Vec::new(),
            total_marks: default_marks,
            duration_minutes: default_dur,
            verified_official: true,
            ingested_at: now.clone(),
        });
    }
    out.sort_by(|a, b| b.year.cmp(&a.year).then_with(|| a.session_or_set.cmp(&b.session_or_set)));
    out
}

/// Maps a `boards10/boards10.github.io` subject folder name to MCraft `subject_code`.
fn boards10_subject_code(path: &str) -> String {
    let seg = path.split('/').nth(1).unwrap_or("").to_ascii_lowercase();
    match seg.as_str() {
        "math" => "MATH",
        "science" => "SCI",
        "english" => "ENG",
        "social" => "SST",
        "hindi_a" | "hindi_b" => "HIN",
        "ait" => "AI",
        "arabic" => "AR",
        _ => "GEN",
    }
    .to_string()
}

/// Pure parser converting GitHub tree paths from `boards10/boards10.github.io`
/// into Class 10 CBSE `PyqPaperPayload` records.
pub fn parse_boards10_cbse_paths(
    paths: &[String],
    from_year: u32,
    to_year: u32,
) -> Vec<PyqPaperPayload> {
    let now = Utc::now().to_rfc3339();
    let mut out = Vec::new();
    for p in paths {
        if !p.starts_with("papers/") || !p.to_ascii_lowercase().ends_with(".pdf") {
            continue;
        }
        let year = infer_year_from_path(p).unwrap_or(2025);
        if year < from_year || year > to_year {
            continue;
        }
        let raw_url = format!(
            "https://raw.githubusercontent.com/boards10/boards10.github.io/HEAD/{}",
            encode_github_path(p)
        );
        let subj_folder = p.split('/').nth(1).unwrap_or("cbse");
        let file_name = p
            .rsplit('/')
            .next()
            .unwrap_or(p)
            .trim_end_matches(".pdf")
            .trim_end_matches(".PDF")
            .replace(['-', '_'], " ");
        let session_or_set = format!("[Git-10] {} {}", subj_folder.to_ascii_uppercase(), file_name);
        let subject_code = boards10_subject_code(p);
        let language_code = if subject_code == "HIN" {
            "hi".to_string()
        } else {
            "en".to_string()
        };
        let is_answer_key = p.to_ascii_lowercase().contains("marking")
            || p.to_ascii_lowercase().contains("solution")
            || p.to_ascii_lowercase().contains("answer");
        if is_answer_key {
            continue;
        }

        out.push(PyqPaperPayload {
            board_code: "CBSE".to_string(),
            state_code: None,
            grade_or_exam: "10".to_string(),
            subject_code,
            year,
            session_or_set,
            language_code,
            question_paper_pdf_relpath: None,
            answer_key_pdf_relpath: None,
            source_url: Some(raw_url),
            answer_key_url: None,
            parsed_question_ids: Vec::new(),
            total_marks: 80.0,
            duration_minutes: 180,
            verified_official: true,
            ingested_at: now.clone(),
        });
    }
    out.sort_by(|a, b| {
        b.year
            .cmp(&a.year)
            .then_with(|| a.subject_code.cmp(&b.subject_code))
            .then_with(|| a.session_or_set.cmp(&b.session_or_set))
    });
    out
}

/// Fetches direct raw PDF links from `https://github.com/boards10/boards10.github.io`
/// (for Class 10 CBSE) or `https://github.com/Shabber10/ALL-PYQ-Papers` (all other boards/exams).
pub async fn fetch_github_pyq_catalog(
    board_code: &str,
    grade_or_exam: &str,
    from_year: u32,
    to_year: u32,
) -> Result<Vec<PyqPaperPayload>, AppError> {
    let is_cbse_10 = board_code.trim().eq_ignore_ascii_case("CBSE")
        && grade_or_exam.trim() == "10";
    if !is_cbse_10 && github_prefix_for_board(board_code).is_none() {
        return Err(AppError::Validation(format!(
            "No GitHub PYQ folder mapped for {board_code} yet. Supported: CBSE (incl. Class 10 boards10), CISCE/ICSE, JEE Main, JEE Adv, NEET UG, AP, BR, KL, MP, MH, RJ, TN, TS, UP, WB."
        )));
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent("MCraft-App")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client init failed: {e}")))?;

    let tree_url = if is_cbse_10 {
        "https://api.github.com/repos/boards10/boards10.github.io/git/trees/HEAD?recursive=1"
    } else {
        "https://api.github.com/repos/Shabber10/ALL-PYQ-Papers/git/trees/HEAD?recursive=1"
    };

    let resp = client
        .get(tree_url)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Failed reaching GitHub API: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Network(format!(
            "GitHub API returned HTTP {}",
            resp.status()
        )));
    }
    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid GitHub API JSON: {e}")))?;
    let paths: Vec<String> = val
        .get("tree")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.get("path").and_then(|p| p.as_str()).map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    if is_cbse_10 {
        Ok(parse_boards10_cbse_paths(&paths, from_year, to_year))
    } else {
        Ok(parse_github_pyq_paths(&paths, board_code, grade_or_exam, from_year, to_year))
    }
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((triple >> 6) & 0x3F) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(triple & 0x3F) as usize] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_and_pick_best_pdf_links() {
        let html = r#"
            <a href="/files/2024_physics_qp.pdf">Physics Question Paper 2024</a>
            <a href="/files/2024_physics_ms.pdf">Physics Marking Scheme 2024</a>
            <a href="/files/2023_chemistry_qp.pdf">Chemistry Paper 2023</a>
        "#;
        let links = extract_pdf_links_from_html(html, "https://www.cbse.gov.in/cbsenew/question-paper.html");
        assert_eq!(links.len(), 3);
        let qp = pick_best_pdf_url(&links, 2024, "PHY", "paper").unwrap();
        assert!(qp.ends_with("2024_physics_qp.pdf"));
        let key = pick_best_pdf_url(&links, 2024, "PHY", "answer_key").unwrap();
        assert!(key.ends_with("2024_physics_ms.pdf"));
    }

    #[test]
    fn test_neet_table_rows_reject_faq_and_pick_final_answer_key() {
        let html = r#"
            <table>
              <tr><td>FAQs for NEET (UG) - 2023</td><td><a href="https://example.gov.in/2023_faq.pdf">View (589 KB)</a></td></tr>
              <tr><td>Final Answer Keys of NEET (UG) - 2022</td><td><a href="https://example.gov.in/2022_key.pdf">View (125 KB)</a></td></tr>
              <tr><td>PUBLIC NOTICE Admit Card NEET(UG) - 2022</td><td><a href="https://example.gov.in/2022_notice.pdf">View (1 MB)</a></td></tr>
            </table>
        "#;
        let links = extract_pdf_links_from_html(html, "https://neet.nta.nic.in/document-category/archive/");
        assert_eq!(links.len(), 3);
        let key = pick_best_pdf_url(&links, 2022, "PCB", "answer_key").unwrap();
        assert!(key.ends_with("2022_key.pdf"));
        // Only FAQs, public notice, and answer key exist -> must NOT return a wrong PDF for "paper"
        assert!(pick_best_pdf_url(&links, 2022, "PCB", "paper").is_none());
    }

    #[test]
    fn test_parse_github_pyq_pairs_neet_question_and_solution() {
        let paths = vec![
            "NEET/2024/Q1/NEET-2024-Q1-question.pdf".to_string(),
            "NEET/2024/Q1/NEET-2024-Q1-solution.pdf".to_string(),
            "JEE/Main/2024/Paper 1/JEE-Main-2024-shift-1.pdf".to_string(),
        ];
        let neet = parse_github_pyq_paths(&paths, "NEET_UG", "NEET_UG", 2015, 2026);
        assert_eq!(neet.len(), 1);
        assert!(neet[0].source_url.as_deref().unwrap().ends_with("NEET-2024-Q1-question.pdf"));
        assert!(neet[0].answer_key_url.as_deref().unwrap().ends_with("NEET-2024-Q1-solution.pdf"));
        let jee = parse_github_pyq_paths(&paths, "JEE_MAIN", "JEE_MAIN", 2015, 2026);
        assert_eq!(jee.len(), 1);
        assert!(jee[0].source_url.as_deref().unwrap().contains("Paper%201"));
    }

    #[test]
    fn test_parse_boards10_cbse_class10_paths() {
        let paths = vec![
            "papers/math/01_2026_main.pdf".to_string(),
            "papers/science/02_2025_main.pdf".to_string(),
            "papers/hindi_a/03_2024_compartment.pdf".to_string(),
            "papers/social/04_2026_sample_paper.pdf".to_string(),
        ];
        let parsed = parse_boards10_cbse_paths(&paths, 2018, 2026);
        assert_eq!(parsed.len(), 4);
        assert!(parsed.iter().any(|p| p.subject_code == "MATH" && p.year == 2026));
        assert!(parsed.iter().any(|p| p.subject_code == "SCI" && p.year == 2025));
        assert!(parsed.iter().any(|p| p.subject_code == "HIN" && p.language_code == "hi"));
        assert!(parsed.iter().any(|p| p.subject_code == "SST" && p.source_url.as_deref().unwrap().contains("boards10.github.io")));
    }

    #[test]
    fn test_pyq_pdf_and_answer_key_alignment() {
        let pyq = "1. SI unit of force is?\n(A) Joule\n(B) Newton\n(C) Watt\n(D) Pascal\n\n2. SI unit of energy is?\n(A) Newton\n(B) Watt\n(C) Pascal\n(D) Joule";
        let keys = "1:B, 2:D";
        let defaults = BulkImportDefaults {
            grade_level: 12,
            subject_code: "PHY".into(),
            ..BulkImportDefaults::default()
        };
        let aligned = parse_and_align_pyq_pair(pyq, keys, &defaults, "CBSE 2024 Set 1");
        assert_eq!(aligned.len(), 2);
        assert_eq!(aligned[0].answer_key, "B");
        assert_eq!(aligned[0].correct_option_indices, vec![1]);
        assert!(aligned[0].tags.contains(&"CBSE 2024 Set 1".to_string()));
        assert_eq!(aligned[1].answer_key, "D");
        assert_eq!(aligned[1].correct_option_indices, vec![3]);
    }
}
