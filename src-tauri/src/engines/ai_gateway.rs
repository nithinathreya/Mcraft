use crate::error::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettings {
    pub enabled: bool,
    pub provider: String, // "ollama_local" | "byok_openai_compat"
    pub ollama_endpoint: String,
    pub model_name: String,
    pub enabled_class_ids: Vec<String>,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "ollama_local".into(),
            ollama_endpoint: "http://127.0.0.1:11434".into(),
            model_name: "llama3.2".into(),
            enabled_class_ids: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiActionRequest {
    pub action: String, // "generate_competency_questions_from_ncert" | "summarize_board_circular" | "draft_parakh_hpc_remarks" | "translate_to_indic_language"
    pub class_id: Option<String>,
    pub input_text: String,
    pub target_language: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiActionResponse {
    pub ai_generated: bool,
    pub provider: String,
    pub model: String,
    pub output_text: String,
}

pub async fn execute_ai_action(
    settings: &AiSettings,
    req: &AiActionRequest,
) -> Result<AiActionResponse, AppError> {
    if !settings.enabled {
        return Err(AppError::Validation(
            "Local AI Gateway is disabled in Settings".into(),
        ));
    }
    if let Some(ref cid) = req.class_id {
        if !settings.enabled_class_ids.is_empty() && !settings.enabled_class_ids.contains(cid) {
            return Err(AppError::Security(format!(
                "AI actions are not enabled for class {cid}"
            )));
        }
    }

    let system_prompt = match req.action.as_str() {
        "generate_competency_questions_from_ncert" => {
            "Generate CBSE/NCF-SE competency-based questions (MCQ, Assertion-Reason, Case Study) from the NCERT excerpt."
        }
        "summarize_board_circular" => {
            "Summarize this Indian education board circular into concise bullet points with key dates and action items for teachers."
        }
        "draft_parakh_hpc_remarks" => {
            "Draft warm, non-punitive PARAKH 360-degree Holistic Progress Card teacher observations."
        }
        "translate_to_indic_language" => {
            "Translate the educational content accurately into the requested Indian language preserving academic terminology."
        }
        _ => "Assist the teacher concisely.",
    };

    let prompt = format!(
        "{system_prompt}\nTarget Language: {}\n\n{}",
        req.target_language.as_deref().unwrap_or("en"),
        req.input_text
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Network(e.to_string()))?;

    let url = format!("{}/api/generate", settings.ollama_endpoint.trim_end_matches('/'));
    let resp = client
        .post(&url)
        .json(&serde_json::json!({
            "model": settings.model_name,
            "prompt": prompt,
            "stream": false
        }))
        .send()
        .await
        .map_err(|e| {
            AppError::Network(format!(
                "Local Ollama unreachable at {} ({e}). Ensure Ollama is running locally.",
                settings.ollama_endpoint
            ))
        })?;

    let json_val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| AppError::Network(e.to_string()))?;
    let output_text = json_val
        .get("response")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    Ok(AiActionResponse {
        ai_generated: true,
        provider: settings.provider.clone(),
        model: settings.model_name.clone(),
        output_text,
    })
}

/// Optional fallback hook for deterministic Study Bot flows when local Ollama is explicitly enabled.
pub async fn run_bot_fallback_if_enabled(
    settings: &AiSettings,
    user_query: &str,
) -> Option<String> {
    if !settings.enabled || user_query.trim().is_empty() {
        return None;
    }
    let req = AiActionRequest {
        action: "study_bot_fallback".into(),
        class_id: None,
        input_text: user_query.to_string(),
        target_language: None,
    };
    execute_ai_action(settings, &req)
        .await
        .ok()
        .map(|r| r.output_text)
        .filter(|s| !s.trim().is_empty())
}
