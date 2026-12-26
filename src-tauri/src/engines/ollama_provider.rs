//! Air-Gapped Local Ollama AI Provider (`http://127.0.0.1:11434/api/generate`).
//! Zero internet traffic; strictly loopback-only for curriculum-grounded question/rubric drafting.

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaGenerateRequest {
    pub model: String,
    pub prompt: String,
    #[serde(default)]
    pub system: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaGenerateResponse {
    pub model: String,
    pub response: String,
}

/// Restricts endpoint strictly to loopback hosts (`127.0.0.1` / `localhost`) to preserve privacy.
pub fn validate_loopback_endpoint(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.starts_with("http://127.0.0.1") || trimmed.starts_with("http://localhost") {
        Ok(trimmed.to_string())
    } else {
        Err(AppError::Security(
            "Local Ollama provider only permits http://127.0.0.1 or http://localhost endpoints"
                .into(),
        ))
    }
}

pub async fn call_ollama_local(
    req: &OllamaGenerateRequest,
) -> Result<OllamaGenerateResponse, AppError> {
    let base = validate_loopback_endpoint(
        req.endpoint
            .as_deref()
            .unwrap_or("http://127.0.0.1:11434"),
    )?;
    let url = format!("{base}/api/generate");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;

    let mut body = json!({
        "model": req.model,
        "prompt": req.prompt,
        "stream": false,
    });
    if let Some(sys) = &req.system {
        body["system"] = json!(sys);
    }

    let resp = client
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Network(format!("Ollama unreachable at {url}: {e}")))?;
    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(format!("Invalid Ollama JSON response: {e}")))?;
    let text = val
        .get("response")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Ok(OllamaGenerateResponse {
        model: req.model.clone(),
        response: text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ollama_rejects_remote_endpoints() {
        assert!(validate_loopback_endpoint("http://127.0.0.1:11434").is_ok());
        assert!(validate_loopback_endpoint("http://localhost:11434/").is_ok());
        assert!(validate_loopback_endpoint("https://evil.example.com").is_err());
    }
}
