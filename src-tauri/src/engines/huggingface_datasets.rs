//! Official Hugging Face Dataset Viewer REST API client (`https://datasets-server.huggingface.co`).
//! Uses strictly official endpoints documented at https://huggingface.co/docs/dataset-viewer/index:
//!   - GET /splits?dataset=<owner/name>
//!   - GET /size?dataset=<owner/name>
//!   - GET /rows?dataset=<owner/name>&config=<cfg>&split=<sp>&offset=<off>&length=<len> (max 100/req)
//!   - GET /search?dataset=<owner/name>&config=<cfg>&split=<sp>&query=<q>&offset=<off>&length=<len>
//!
//! Security & Privacy:
//! - Only connects over HTTPS to `datasets-server.huggingface.co`.
//! - Validates `dataset` as strict `owner/name` (prevents SSRF / path injection).
//! - Optional `hf_token` is sent only in-memory via `Authorization: Bearer <token>` and never logged or stored.
//! - Fetched rows pass straight into `import_ncert_qa_from_str` (NFC normalization, SHA-256 dedup, SVG sanitization).

use crate::engines::ncert_qa_importer::{import_ncert_qa_from_str, NcertQaImportSummary};
use crate::error::AppError;
use crate::storage::db::DbPool;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

const HF_DATASETS_SERVER_BASE: &str = "https://datasets-server.huggingface.co";
const MAX_ROWS_PER_HF_REQUEST: usize = 100;
const MAX_ROWS_PER_IMPORT: usize = 500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfDatasetSplit {
    pub config: String,
    pub split: String,
    #[serde(default)]
    pub num_rows: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfDatasetSplitsResult {
    pub dataset: String,
    pub splits: Vec<HfDatasetSplit>,
    #[serde(default)]
    pub total_rows: Option<u64>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfDatasetImportRequest {
    pub dataset: String,
    pub config: String,
    pub split: String,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "default_limit")]
    pub limit: usize,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default = "default_grade")]
    pub default_grade: i32,
    #[serde(default = "default_subject")]
    pub default_subject: String,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub hf_token: Option<String>,
}

fn default_limit() -> usize {
    100
}
fn default_grade() -> i32 {
    10
}
fn default_subject() -> String {
    "SCI".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HfDatasetImportResult {
    pub dataset: String,
    pub config: String,
    pub split: String,
    pub offset: usize,
    pub requested_limit: usize,
    pub rows_fetched: usize,
    #[serde(default)]
    pub num_rows_total: Option<u64>,
    #[serde(default)]
    pub features: Vec<String>,
    pub endpoint_used: String,
    pub summary: NcertQaImportSummary,
}

fn re_dataset_id() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*$").unwrap())
}

/// Validates a Hugging Face dataset repo ID (`owner/dataset`) strictly to prevent URL/SSRF injection.
pub fn validate_hf_dataset_id(raw: &str) -> Result<String, AppError> {
    let trimmed = raw
        .trim()
        .trim_start_matches("https://huggingface.co/datasets/")
        .trim_start_matches("http://huggingface.co/datasets/")
        .trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 160 || trimmed.contains("..") || !re_dataset_id().is_match(trimmed) {
        return Err(AppError::Validation(
            "Enter a valid Hugging Face dataset ID in `owner/dataset` format (e.g., KadamParth/Ncert_dataset).".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn build_client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("MCraft-Desktop/0.1 (Offline Indian Teacher LMS)")
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client initialization failed: {e}")))
}

fn apply_auth(req: reqwest::RequestBuilder, token: Option<&str>) -> reqwest::RequestBuilder {
    if let Some(t) = token.map(str::trim).filter(|s| !s.is_empty()) {
        req.bearer_auth(t)
    } else {
        req
    }
}

fn format_hf_http_error(status: reqwest::StatusCode, body: &str, dataset: &str) -> AppError {
    let parsed_err = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(String::from));
    let detail = parsed_err.unwrap_or_else(|| {
        let snippet: String = body.chars().take(200).collect();
        snippet
    });
    if status.as_u16() == 401 || status.as_u16() == 403 {
        return AppError::Network(format!(
            "Hugging Face access denied (HTTP {status}) for '{dataset}'. If this dataset is gated or private, accept its terms on huggingface.co and provide a read-only HF access token. Details: {detail}"
        ));
    }
    if status.as_u16() == 404 {
        return AppError::Network(format!(
            "Dataset '{dataset}' was not found on Hugging Face Dataset Viewer (HTTP 404). Details: {detail}"
        ));
    }
    if status.as_u16() == 429 {
        return AppError::Network(
            "Hugging Face rate limit reached (HTTP 429). Wait a few seconds and try again or lower the row batch size.".into(),
        );
    }
    AppError::Network(format!("Hugging Face API error (HTTP {status}): {detail}"))
}

/// Fetches available `(config, split)` pairs and optional row counts from `/splits` & `/size`.
pub async fn list_hf_dataset_splits(
    raw_dataset: &str,
    hf_token: Option<&str>,
) -> Result<HfDatasetSplitsResult, AppError> {
    let dataset = validate_hf_dataset_id(raw_dataset)?;
    let client = build_client()?;

    let splits_url = format!("{HF_DATASETS_SERVER_BASE}/splits");
    let resp = apply_auth(
        client.get(&splits_url).query(&[("dataset", dataset.as_str())]),
        hf_token,
    )
    .send()
    .await
    .map_err(|e| AppError::Network(format!("Failed to reach Hugging Face Dataset Viewer: {e}")))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| AppError::Network(format!("Failed to read Hugging Face response: {e}")))?;
    if !status.is_success() {
        return Err(format_hf_http_error(status, &text, &dataset));
    }
    let json_val: Value = serde_json::from_str(&text)
        .map_err(|e| AppError::Network(format!("Invalid JSON from Hugging Face /splits: {e}")))?;

    let mut splits: Vec<HfDatasetSplit> = json_val
        .get("splits")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| {
                    let config = item.get("config")?.as_str()?.to_string();
                    let split = item.get("split")?.as_str()?.to_string();
                    Some(HfDatasetSplit {
                        config,
                        split,
                        num_rows: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    // Best-effort fetch of row counts via official /size endpoint
    let mut total_rows: Option<u64> = None;
    let size_url = format!("{HF_DATASETS_SERVER_BASE}/size");
    if let Ok(sr) = apply_auth(
        client.get(&size_url).query(&[("dataset", dataset.as_str())]),
        hf_token,
    )
    .send()
    .await
    {
        if sr.status().is_success() {
            if let Ok(sv) = sr.json::<Value>().await {
                total_rows = sv
                    .pointer("/size/dataset/num_rows")
                    .and_then(|v| v.as_u64());
                let mut counts: HashMap<(String, String), u64> = HashMap::new();
                if let Some(arr) = sv.pointer("/size/splits").and_then(|v| v.as_array()) {
                    for s in arr {
                        if let (Some(c), Some(sp), Some(n)) = (
                            s.get("config").and_then(|v| v.as_str()),
                            s.get("split").and_then(|v| v.as_str()),
                            s.get("num_rows").and_then(|v| v.as_u64()),
                        ) {
                            counts.insert((c.to_string(), sp.to_string()), n);
                        }
                    }
                }
                for item in &mut splits {
                    item.num_rows = counts.get(&(item.config.clone(), item.split.clone())).copied();
                }
            }
        }
    }

    let note = if splits.is_empty() {
        Some("No parquet/viewer splits published yet for this dataset.".into())
    } else {
        None
    };

    Ok(HfDatasetSplitsResult {
        dataset,
        splits,
        total_rows,
        note,
    })
}

fn pick_str(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> Option<String> {
    for k in keys {
        if let Some(val) = obj.get(*k) {
            if let Some(s) = val.as_str() {
                let t = s.trim();
                if !t.is_empty() {
                    return Some(t.to_string());
                }
            }
        }
        // Case-insensitive lookup for datasets like KadamParth (`Question`, `Answer`, `Difficulty`)
        let lower = k.to_ascii_lowercase();
        for (ok, ov) in obj {
            if ok.to_ascii_lowercase() == lower {
                if let Some(s) = ov.as_str() {
                    let t = s.trim();
                    if !t.is_empty() {
                        return Some(t.to_string());
                    }
                }
            }
        }
    }
    None
}

fn extract_grade_from_text(obj: &serde_json::Map<String, Value>, default_grade: i32) -> i32 {
    for k in ["grade_level", "grade", "class", "Class", "Grade"] {
        if let Some(v) = obj.get(k) {
            if let Some(n) = v.as_i64() {
                if (1..=12).contains(&n) {
                    return n as i32;
                }
            }
            if let Some(s) = v.as_str() {
                let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(n) = digits.parse::<i32>() {
                    if (1..=12).contains(&n) {
                        return n;
                    }
                }
            }
        }
    }
    default_grade.clamp(1, 12)
}

fn normalize_subject_code(raw: Option<String>, fallback: &str) -> String {
    let s = raw.unwrap_or_else(|| fallback.to_string()).to_ascii_uppercase();
    if s.contains("MATH") {
        "MATH".into()
    } else if s.contains("CHEM") {
        "CHEM".into()
    } else if s.contains("BIO") {
        "BIO".into()
    } else if s.contains("PHY") {
        "PHY".into()
    } else if s.contains("ENG") {
        "ENG".into()
    } else if s.contains("HIN") {
        "HIN".into()
    } else if s.contains("HIST") || s.contains("GEO") || s.contains("POL") || s.contains("SOC") || s.contains("SST") {
        "SST".into()
    } else if s.contains("ECON") {
        "ECON".into()
    } else if s.contains("SCI") {
        "SCI".into()
    } else if s.trim().is_empty() {
        fallback.trim().to_ascii_uppercase()
    } else {
        s.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect()
    }
}

fn detect_script_lang(text: &str) -> &'static str {
    for ch in text.chars() {
        let c = ch as u32;
        match c {
            0x0900..=0x097F => return "hi",
            0x0980..=0x09FF => return "bn",
            0x0A00..=0x0A7F => return "pa",
            0x0A80..=0x0AFF => return "gu",
            0x0B00..=0x0B7F => return "or",
            0x0B80..=0x0BFF => return "ta",
            0x0C00..=0x0C7F => return "te",
            0x0C80..=0x0CFF => return "kn",
            0x0D00..=0x0D7F => return "ml",
            0x0600..=0x06FF => return "ur",
            _ => {}
        }
    }
    "en"
}

fn parse_inst_pair(raw: &str) -> Option<(String, String)> {
    let start = raw.find("[INST]")?;
    let end = raw[start..].find("[/INST]")?;
    let q = raw[start + 6..start + end].trim().to_string();
    let a = raw[start + end + 7..]
        .replace("</s>", "")
        .replace("<s>", "")
        .trim()
        .to_string();
    if q.is_empty() { None } else { Some((q, a)) }
}

/// Converts a raw Hugging Face Dataset Viewer row object into an MCraft canonical Q&A JSON object.
pub fn hf_row_to_canonical_value(
    dataset: &str,
    row_obj: &Value,
    default_grade: i32,
    default_subject: &str,
) -> Option<Value> {
    let obj = row_obj.as_object()?;
    let mut stem = pick_str(
        obj,
        &[
            "stem",
            "question",
            "prompt",
            "instruction",
            "query",
            "problem",
            "input",
        ],
    )
    .unwrap_or_default();
    let mut answer_key = pick_str(
        obj,
        &[
            "answer_key",
            "answer",
            "response",
            "output",
            "solution",
            "correct_answer",
            "gold",
        ],
    )
    .unwrap_or_default();
    if stem.is_empty() {
        if let Some(txt) = pick_str(obj, &["text"]) {
            if let Some((q, a)) = parse_inst_pair(&txt) {
                stem = q;
                if answer_key.is_empty() {
                    answer_key = a;
                }
            }
        }
    }
    if stem.is_empty() {
        if let Some(arr) = obj.get("messages").or_else(|| obj.get("conversations")).and_then(|v| v.as_array()) {
            for m in arr {
                let role = m.get("role").or_else(|| m.get("from")).and_then(|v| v.as_str()).unwrap_or("").to_ascii_lowercase();
                let content = m.get("content").or_else(|| m.get("value")).and_then(|v| v.as_str()).unwrap_or("").trim();
                if content.is_empty() { continue; }
                if stem.is_empty() && (role == "user" || role == "human") {
                    stem = content.to_string();
                } else if answer_key.is_empty() && (role == "assistant" || role == "gpt" || role == "bot") {
                    answer_key = content.to_string();
                }
            }
        }
    }
    if stem.trim().is_empty() {
        return None;
    }

    let explanation = pick_str(obj, &["explanation", "rationale", "reasoning"]);
    let raw_subj = pick_str(obj, &["subject_code", "subject", "topic", "book"]);
    let subject_code = normalize_subject_code(raw_subj, default_subject);
    let grade_level = extract_grade_from_text(obj, default_grade);
    let difficulty = pick_str(obj, &["difficulty", "level"])
        .map(|d| d.to_ascii_lowercase())
        .filter(|d| matches!(d.as_str(), "easy" | "medium" | "hard"))
        .unwrap_or_else(|| "medium".into());
    let language_code = pick_str(obj, &["language_code", "language", "lang"])
        .map(|l| {
            let low = l.to_ascii_lowercase();
            if low.starts_with("hi") {
                "hi".into()
            } else if low.starts_with("kn") {
                "kn".into()
            } else if low.starts_with("ta") {
                "ta".into()
            } else if low.starts_with("te") {
                "te".into()
            } else if low.starts_with("mr") {
                "mr".into()
            } else if low.starts_with("bn") {
                "bn".into()
            } else if low.len() == 2 {
                low
            } else {
                detect_script_lang(&stem).into()
            }
        })
        .unwrap_or_else(|| detect_script_lang(&stem).into());
    let options: Vec<String> = obj
        .get("options")
        .or_else(|| obj.get("Options"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let chapter = pick_str(obj, &["ncert_chapter_id", "chapter_id", "chapter", "unit"]);

    Some(json!({
        "grade_level": grade_level,
        "subject_code": subject_code,
        "ncert_chapter_id": chapter,
        "question_type": if options.len() >= 2 { "mcq_single" } else { "short_answer" },
        "difficulty": difficulty,
        "blooms_level": "understand",
        "language_code": language_code,
        "marks": if options.len() >= 2 { 1.0 } else { 2.0 },
        "stem": stem,
        "options": options,
        "answer_key": answer_key,
        "explanation": explanation,
        "tags": ["huggingface", dataset],
    }))
}

/// Downloads rows in official <=100-row slices from `/rows` (or `/search` when `query` is set),
/// normalizes them to JSONL, and runs MCraft's SHA-256 deduplicating importer.
pub async fn fetch_hf_rows_as_jsonl(
    req: &HfDatasetImportRequest,
) -> Result<(String, usize, Option<u64>, Vec<String>, String), AppError> {
    let dataset = validate_hf_dataset_id(&req.dataset)?;
    let config = req.config.trim();
    let split = req.split.trim();
    if config.is_empty() || split.is_empty() {
        return Err(AppError::Validation("Select a valid Hugging Face config and split.".into()));
    }
    let clamped_limit = req.limit.clamp(1, MAX_ROWS_PER_IMPORT);
    let search_q = req
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let endpoint_name = if search_q.is_some() { "search" } else { "rows" };
    let endpoint_url = format!("{HF_DATASETS_SERVER_BASE}/{endpoint_name}");

    let client = build_client()?;
    let mut jsonl_lines: Vec<String> = Vec::new();
    let mut fetched = 0usize;
    let mut cur_offset = req.offset;
    let mut num_rows_total: Option<u64> = None;
    let mut features: Vec<String> = Vec::new();

    while fetched < clamped_limit {
        let batch_len = (clamped_limit - fetched).min(MAX_ROWS_PER_HF_REQUEST);
        let offset_str = cur_offset.to_string();
        let len_str = batch_len.to_string();
        let mut params: Vec<(&str, &str)> = vec![
            ("dataset", dataset.as_str()),
            ("config", config),
            ("split", split),
            ("offset", offset_str.as_str()),
            ("length", len_str.as_str()),
        ];
        if let Some(q) = search_q {
            params.push(("query", q));
        }

        let resp = apply_auth(
            client.get(&endpoint_url).query(&params),
            req.hf_token.as_deref(),
        )
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Hugging Face /{endpoint_name} request failed: {e}")))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| AppError::Network(format!("Failed reading Hugging Face /{endpoint_name}: {e}")))?;
        if !status.is_success() {
            return Err(format_hf_http_error(status, &text, &dataset));
        }

        let val: Value = serde_json::from_str(&text)
            .map_err(|e| AppError::Network(format!("Invalid JSON from Hugging Face /{endpoint_name}: {e}")))?;

        if features.is_empty() {
            if let Some(farr) = val.get("features").and_then(|v| v.as_array()) {
                features = farr
                    .iter()
                    .filter_map(|f| f.get("name").and_then(|n| n.as_str()).map(String::from))
                    .collect();
            }
        }
        if num_rows_total.is_none() {
            num_rows_total = val.get("num_rows_total").and_then(|v| v.as_u64());
        }

        let rows = val
            .get("rows")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if rows.is_empty() {
            break;
        }
        let batch_count = rows.len();
        for entry in rows {
            let row_obj = entry.get("row").unwrap_or(&entry);
            if let Some(mapped) = hf_row_to_canonical_value(
                &dataset,
                row_obj,
                req.default_grade,
                &req.default_subject,
            ) {
                if let Ok(line) = serde_json::to_string(&mapped) {
                    jsonl_lines.push(line);
                }
            }
        }

        fetched += batch_count;
        cur_offset += batch_count;
        if batch_count < batch_len {
            break;
        }
        if let Some(total) = num_rows_total {
            if (cur_offset as u64) >= total {
                break;
            }
        }
    }

    Ok((
        jsonl_lines.join("\n"),
        fetched,
        num_rows_total,
        features,
        format!("{HF_DATASETS_SERVER_BASE}/{endpoint_name}"),
    ))
}

pub fn import_hf_jsonl_into_pool(
    pool: &DbPool,
    req: &HfDatasetImportRequest,
    jsonl: &str,
    rows_fetched: usize,
    num_rows_total: Option<u64>,
    features: Vec<String>,
    endpoint_used: String,
) -> Result<HfDatasetImportResult, AppError> {
    let dataset = validate_hf_dataset_id(&req.dataset)?;
    let summary = if jsonl.trim().is_empty() {
        NcertQaImportSummary {
            format_detected: "hf_jsonl".into(),
            dry_run: req.dry_run,
            total_seen: rows_fetched,
            imported_count: 0,
            skipped_duplicates: 0,
            diagrams_validated: 0,
            invalid_count: rows_fetched,
            warnings: vec![format!(
                "Fetched {rows_fetched} row(s), but none contained recognizable question/stem columns (found: {}).",
                features.join(", ")
            )],
            sample_stems: Vec::new(),
        }
    } else {
        import_ncert_qa_from_str(pool, jsonl, Some("jsonl"), req.dry_run)?
    };

    Ok(HfDatasetImportResult {
        dataset,
        config: req.config.clone(),
        split: req.split.clone(),
        offset: req.offset,
        requested_limit: req.limit.clamp(1, MAX_ROWS_PER_IMPORT),
        rows_fetched,
        num_rows_total,
        features,
        endpoint_used,
        summary,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;
    use uuid::Uuid;

    #[test]
    fn validates_dataset_ids_and_strips_hf_url_prefix() {
        assert_eq!(
            validate_hf_dataset_id("KadamParth/Ncert_dataset").unwrap(),
            "KadamParth/Ncert_dataset"
        );
        assert_eq!(
            validate_hf_dataset_id("https://huggingface.co/datasets/FoundryAILabs/k12-indian-curriculum-4.9m/").unwrap(),
            "FoundryAILabs/k12-indian-curriculum-4.9m"
        );
        assert!(validate_hf_dataset_id("not-a-repo").is_err());
        assert!(validate_hf_dataset_id("owner/../evil").is_err());
        assert!(validate_hf_dataset_id("https://evil.example.com/a/b").is_err());
    }

    #[test]
    fn maps_kadamparth_and_multilingual_rows_and_imports_dedup() {
        let row1 = json!({
            "Question": "What is the SI unit of force? $F = ma$",
            "Answer": "Newton (N)",
            "Difficulty": "Easy",
            "Subject": "Physics",
            "Class": "Class 9",
            "Language": "English"
        });
        let row2 = json!({
            "prompt": "प्रकाश संश्लेषण में कौन सी गैस निकलती है?",
            "response": "ऑक्सीजन (O2)",
            "difficulty": "medium",
            "grade": 10,
            "subject": "Biology",
            "language": "Hindi"
        });
        let v1 = hf_row_to_canonical_value("KadamParth/Ncert_dataset", &row1, 10, "SCI").unwrap();
        let v2 = hf_row_to_canonical_value("FoundryAILabs/k12-indian-curriculum-4.9m", &row2, 10, "SCI").unwrap();

        assert_eq!(v1["grade_level"], 9);
        assert_eq!(v1["subject_code"], "PHY");
        assert_eq!(v1["difficulty"], "easy");
        assert_eq!(v2["subject_code"], "BIO");
        assert_eq!(v2["language_code"], "hi");

        let jsonl = format!("{}\n{}", serde_json::to_string(&v1).unwrap(), serde_json::to_string(&v2).unwrap());
        let dir = std::env::temp_dir().join(format!("mcraft_hf_test_{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let pool = init_pool(
            &dir.join("test.db"),
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into(),
        )
        .unwrap();

        let req = HfDatasetImportRequest {
            dataset: "KadamParth/Ncert_dataset".into(),
            config: "default".into(),
            split: "train".into(),
            offset: 0,
            limit: 100,
            query: None,
            default_grade: 10,
            default_subject: "SCI".into(),
            dry_run: false,
            hf_token: None,
        };
        let first = import_hf_jsonl_into_pool(&pool, &req, &jsonl, 2, Some(200), vec!["Question".into()], "https://datasets-server.huggingface.co/rows".into()).unwrap();
        assert_eq!(first.summary.imported_count, 2);
        assert_eq!(first.summary.skipped_duplicates, 0);

        let second = import_hf_jsonl_into_pool(&pool, &req, &jsonl, 2, Some(200), vec!["Question".into()], "https://datasets-server.huggingface.co/rows".into()).unwrap();
        assert_eq!(second.summary.imported_count, 0);
        assert_eq!(second.summary.skipped_duplicates, 2);

        // FoundryAILabs instruction/output + Bengali script detection + [INST] fallback
        let foundry_row = json!({
            "text": "<s>[INST] দুটি উদাহরণসহ 'নেটিকেট' ব্যাখ্যা করো। [/INST] নেটিকেট হলো অনলাইন আচরণের नियम।</s>",
            "instruction": "দুটি উদাহরণসহ 'নেটিকেট' ব্যাখ্যা করো।",
            "output": "নেটিকেট হলো অনলাইন আচরণের नियम।",
            "subject": "Computer Science",
            "grade": 10
        });
        let vf = hf_row_to_canonical_value("FoundryAILabs/k12-indian-curriculum-4.9m", &foundry_row, 10, "SCI").unwrap();
        assert_eq!(vf["language_code"], "bn");
        assert!(vf["stem"].as_str().unwrap().contains("নেটিকেট"));
        assert!(vf["answer_key"].as_str().unwrap().contains("অনলাইন"));

        let inst_only = json!({
            "text": "<s>[INST] State Boyle's law. [/INST] PV = constant at constant T.</s>"
        });
        let vi = hf_row_to_canonical_value("custom/inst", &inst_only, 11, "CHEM").unwrap();
        assert_eq!(vi["stem"], "State Boyle's law.");
        assert_eq!(vi["answer_key"], "PV = constant at constant T.");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
