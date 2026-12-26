//! Pure-Rust Sarvam AI translation client (`reqwest` + rustls).
//!
//! Keeps `sarvam_api_key` strictly inside Rust/SQLCipher memory so it never has to
//! cross IPC into WebView JavaScript for routine translation requests.

use crate::error::AppError;
use crate::storage::db::DbPool;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const SARVAM_API_KEY_SETTING: &str = "sarvam_api_key";
const SARVAM_TRANSLATE_ENDPOINT: &str = "https://api.sarvam.ai/translate";

#[derive(Debug, Clone, Deserialize)]
pub struct SarvamTranslateRequest {
    pub input: String,
    #[serde(default = "default_auto")]
    pub source_language_code: String,
    pub target_language_code: String,
    pub mode: Option<String>,
    pub model: Option<String>,
    pub speaker_gender: Option<String>,
    pub enable_preprocessing: Option<bool>,
    /// Optional explicit key override (only used during initial key verification before saving).
    pub api_key_override: Option<String>,
}

fn default_auto() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize)]
pub struct SarvamTranslateResponse {
    pub translated_text: String,
    pub source_language_code: Option<String>,
}

pub fn to_sarvam_language_code(short_code: &str) -> &'static str {
    match short_code.trim().to_ascii_lowercase().as_str() {
        "en" | "en-in" => "en-IN",
        "hi" | "hi-in" => "hi-IN",
        "kn" | "kn-in" => "kn-IN",
        "ta" | "ta-in" => "ta-IN",
        "te" | "te-in" => "te-IN",
        "mr" | "mr-in" => "mr-IN",
        "bn" | "bn-in" => "bn-IN",
        "gu" | "gu-in" => "gu-IN",
        "ml" | "ml-in" => "ml-IN",
        "pa" | "pa-in" => "pa-IN",
        "or" | "od" | "od-in" => "od-IN",
        "as" | "as-in" => "as-IN",
        "ur" | "ur-in" => "ur-IN",
        "sa" | "sa-in" => "sa-IN",
        "ks" | "ks-in" => "ks-IN",
        "sd" | "sd-in" => "sd-IN",
        _ => "hi-IN",
    }
}

pub fn load_stored_sarvam_key(pool: &DbPool) -> Result<String, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let raw_payload: Option<String> = conn
        .query_row(
            "SELECT payload FROM app_settings WHERE key = ?1",
            [SARVAM_API_KEY_SETTING],
            |r| r.get(0),
        )
        .ok();
    let parsed = raw_payload
        .as_deref()
        .and_then(|s| serde_json::from_str::<String>(s).ok())
        .or(raw_payload)
        .unwrap_or_default();
    let key = parsed.trim().to_string();
    if key.is_empty() {
        return Err(AppError::Validation(
            "Sarvam AI API key is not configured. Save your key in Settings first.".into(),
        ));
    }
    Ok(key)
}

#[derive(Debug, Serialize)]
struct SarvamWireBody<'a> {
    input: &'a str,
    source_language_code: &'a str,
    target_language_code: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speaker_gender: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enable_preprocessing: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct SarvamWireResponse {
    translated_text: Option<String>,
    source_language_code: Option<String>,
}

pub async fn translate_with_sarvam(
    api_key: &str,
    req: &SarvamTranslateRequest,
) -> Result<SarvamTranslateResponse, AppError> {
    let trimmed = req.input.trim();
    if trimmed.is_empty() {
        return Ok(SarvamTranslateResponse {
            translated_text: req.input.clone(),
            source_language_code: Some(req.source_language_code.clone()),
        });
    }

    let target = to_sarvam_language_code(&req.target_language_code);
    let src = if req.source_language_code.trim().is_empty()
        || req.source_language_code.eq_ignore_ascii_case("auto")
    {
        "auto"
    } else {
        to_sarvam_language_code(&req.source_language_code)
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("MCraft-Desktop/0.1 (Sarvam Translate)")
        .build()
        .map_err(|e| AppError::ExternalTool(format!("HTTP client init failed: {e}")))?;

    let body = SarvamWireBody {
        input: trimmed,
        source_language_code: src,
        target_language_code: target,
        mode: req.mode.as_deref(),
        model: req.model.as_deref(),
        speaker_gender: req.speaker_gender.as_deref(),
        enable_preprocessing: req.enable_preprocessing,
    };

    let resp = client
        .post(SARVAM_TRANSLATE_ENDPOINT)
        .header("api-subscription-key", api_key.trim())
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Sarvam translation network error: {e}")))?;

    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err(AppError::ExternalTool(
            "Sarvam API key was rejected (HTTP 401/403). Please verify your key.".into(),
        ));
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(AppError::ExternalTool(
            "Sarvam API rate limit reached (HTTP 429). Please wait or use Offline Script Conversion."
                .into(),
        ));
    }
    if !status.is_success() {
        let err_body = resp.text().await.unwrap_or_default();
        return Err(AppError::ExternalTool(format!(
            "Sarvam translation failed (HTTP {status}): {err_body}"
        )));
    }

    let parsed: SarvamWireResponse = resp
        .json()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Invalid Sarvam JSON response: {e}")))?;

    Ok(SarvamTranslateResponse {
        translated_text: parsed
            .translated_text
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| req.input.clone()),
        source_language_code: parsed.source_language_code,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sarvam_language_code_mapping() {
        assert_eq!(to_sarvam_language_code("kn"), "kn-IN");
        assert_eq!(to_sarvam_language_code("hi"), "hi-IN");
        assert_eq!(to_sarvam_language_code("or"), "od-IN");
        assert_eq!(to_sarvam_language_code("en"), "en-IN");
        assert_eq!(to_sarvam_language_code("unknown"), "hi-IN");
    }
}
