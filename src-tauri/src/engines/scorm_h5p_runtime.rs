//! Offline SCORM 1.2 / H5P Runtime Helpers & Open Badges v3 JSON-LD Exporter.

use crate::error::AppError;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScormPackagePayload {
    pub class_id: String,
    pub title: String,
    pub package_kind: String, // "scorm_1_2" | "h5p"
    pub entry_relpath: String,
    #[serde(default)]
    pub max_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScormCmiSummary {
    pub lesson_status: String, // "passed" | "completed" | "incomplete" | "failed"
    pub raw_score: Option<f64>,
    pub max_score: Option<f64>,
}

/// Guards against zip-slip path traversal when unpacking `.scorm.zip` / `.h5p` archives.
pub fn safe_package_join(root: &Path, entry_path: &str) -> Result<PathBuf, AppError> {
    let rel = Path::new(entry_path);
    if rel.is_absolute() {
        return Err(AppError::Security("Absolute paths forbidden in SCORM/H5P package".into()));
    }
    let mut clean = PathBuf::from(root);
    for comp in rel.components() {
        match comp {
            Component::Normal(p) => clean.push(p),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(AppError::Security("Path traversal detected in SCORM/H5P package".into()));
            }
        }
    }
    Ok(clean)
}

/// Normalizes SCORM 1.2 CMI key-value map into MCraft gradebook/completion fields.
pub fn normalize_scorm_cmi(cmi: &HashMap<String, String>) -> ScormCmiSummary {
    let status = cmi
        .get("cmi.core.lesson_status")
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "passed" | "completed" | "failed" | "incomplete"))
        .unwrap_or_else(|| "in_progress".to_string());
    let raw_score = cmi.get("cmi.core.score.raw").and_then(|s| s.trim().parse::<f64>().ok());
    let max_score = cmi.get("cmi.core.score.max").and_then(|s| s.trim().parse::<f64>().ok());
    ScormCmiSummary {
        lesson_status: status,
        raw_score,
        max_score,
    }
}

/// Generates an Open Badges v3 compliant JSON-LD assertion for offline verification & sharing.
pub fn build_open_badge_v3_assertion(
    assertion_id: &str,
    badge_name: &str,
    badge_description: &str,
    recipient_display: &str,
    issuer_school_name: &str,
) -> Value {
    let issued_on = Utc::now().to_rfc3339();
    json!({
        "@context": [
            "https://www.w3.org/2018/credentials/v1",
            "https://purl.imsglobal.org/spec/ob/v3p0/context-3.0.3.json"
        ],
        "id": format!("urn:uuid:{assertion_id}"),
        "type": ["VerifiableCredential", "OpenBadgeCredential"],
        "issuer": {
            "id": "urn:mcraft:issuer:local",
            "type": ["Profile"],
            "name": issuer_school_name
        },
        "issuanceDate": issued_on,
        "name": badge_name,
        "credentialSubject": {
            "type": ["AchievementSubject"],
            "name": recipient_display,
            "achievement": {
                "type": ["Achievement"],
                "name": badge_name,
                "description": badge_description
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zip_slip_guard_and_open_badge_v3() {
        let root = Path::new("/tmp/mcraft_vault");
        assert!(safe_package_join(root, "../../etc/passwd").is_err());
        assert!(safe_package_join(root, "/abs/path.html").is_err());
        assert!(safe_package_join(root, "lesson/index.html").is_ok());

        let mut cmi = HashMap::new();
        cmi.insert("cmi.core.lesson_status".into(), "passed".into());
        cmi.insert("cmi.core.score.raw".into(), "88".into());
        cmi.insert("cmi.core.score.max".into(), "100".into());
        let norm = normalize_scorm_cmi(&cmi);
        assert_eq!(norm.lesson_status, "passed");
        assert_eq!(norm.raw_score, Some(88.0));

        let badge = build_open_badge_v3_assertion("b1", "Math Mastery", "Scored >= 90%", "Aarav", "MCraft School");
        assert_eq!(badge["type"][1], "OpenBadgeCredential");
    }
}
