//! Offline Ed25519 Verifiable Credentials Signer & Verifier (Sunbird RC pattern).
//! Uses RFC 8032 Ed25519 via already-cached `ring::signature` + `base64` (zero blockchain,
//! zero network calls, zero extra crates).

use crate::domain::sunbird::IssuedCredentialPayload;
use crate::error::AppError;
use crate::storage::db::DbPool;
use crate::storage::repo::{get_app_setting_json, set_app_setting_json};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use rand::Rng;
use ring::rand::SystemRandom;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};
use serde_json::json;

const SETTING_SIGNING_KEY: &str = "school_ed25519_signing_key";
const CERT_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredKeyRecord {
    pub pkcs8_b64: String,
    pub public_key_b64: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IssuerKeySummary {
    pub algorithm: String,
    pub public_key_b64: String,
    pub created_at: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialVerificationResult {
    pub valid: bool,
    pub status: String, // "valid" | "revoked" | "invalid_signature" | "not_found"
    pub reason: String,
    pub cert_code: String,
    pub recipient_name: Option<String>,
    pub title: Option<String>,
    pub issuer_name: Option<String>,
    pub issued_at: Option<String>,
    pub credential_type: Option<String>,
}

fn fingerprint_pubkey(pubkey_bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(pubkey_bytes);
    hex::encode(&digest[..8]).to_ascii_uppercase()
}

pub fn generate_cert_code(prefix: &str) -> String {
    let mut rng = rand::thread_rng();
    let seg = |n: usize, rng: &mut rand::rngs::ThreadRng| -> String {
        (0..n)
            .map(|_| CERT_ALPHABET[rng.gen_range(0..CERT_ALPHABET.len())] as char)
            .collect()
    };
    let p = prefix
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(3)
        .collect::<String>()
        .to_ascii_uppercase();
    let p = if p.is_empty() { "CRT".to_string() } else { p };
    format!("MC-{p}-{}-{}", seg(4, &mut rng), seg(4, &mut rng))
}

/// Ensures the school's Ed25519 signing keypair exists inside the encrypted SQLCipher vault
/// (and mirrors the public key metadata for offline verification).
pub fn ensure_school_keypair(pool: &DbPool) -> Result<IssuerKeySummary, AppError> {
    if let Some(existing) = get_app_setting_json::<StoredKeyRecord>(pool, SETTING_SIGNING_KEY)? {
        let pk_bytes = B64
            .decode(&existing.public_key_b64)
            .map_err(|e| AppError::Security(format!("Corrupt public key encoding: {e}")))?;
        return Ok(IssuerKeySummary {
            algorithm: "Ed25519".into(),
            public_key_b64: existing.public_key_b64,
            created_at: existing.created_at,
            fingerprint: fingerprint_pubkey(&pk_bytes),
        });
    }

    let rng = SystemRandom::new();
    let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| AppError::Security("Failed to generate Ed25519 keypair.".into()))?;
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref())
        .map_err(|_| AppError::Security("Failed to parse generated Ed25519 PKCS#8.".into()))?;
    let pk_b64 = B64.encode(pair.public_key().as_ref());
    let rec = StoredKeyRecord {
        pkcs8_b64: B64.encode(pkcs8.as_ref()),
        public_key_b64: pk_b64.clone(),
        created_at: Utc::now().to_rfc3339(),
    };
    set_app_setting_json(pool, SETTING_SIGNING_KEY, &rec)?;

    Ok(IssuerKeySummary {
        algorithm: "Ed25519".into(),
        public_key_b64: pk_b64,
        created_at: rec.created_at,
        fingerprint: fingerprint_pubkey(pair.public_key().as_ref()),
    })
}

fn load_keypair(pool: &DbPool) -> Result<Ed25519KeyPair, AppError> {
    let _ = ensure_school_keypair(pool)?;
    let rec = get_app_setting_json::<StoredKeyRecord>(pool, SETTING_SIGNING_KEY)?
        .ok_or_else(|| AppError::Security("School signing key unavailable.".into()))?;
    let pkcs8_bytes = B64
        .decode(&rec.pkcs8_b64)
        .map_err(|e| AppError::Security(format!("Invalid stored key bytes: {e}")))?;
    Ed25519KeyPair::from_pkcs8(&pkcs8_bytes)
        .map_err(|_| AppError::Security("Failed to load Ed25519 keypair.".into()))
}

#[allow(clippy::too_many_arguments)]
pub fn sign_credential_with_pool(
    pool: &DbPool,
    cert_code: &str,
    credential_type: &str,
    recipient_type: &str,
    recipient_id: &str,
    recipient_name: &str,
    issuer_name: &str,
    title: &str,
    description: &str,
    source_batch_id: Option<String>,
    source_collection_id: Option<String>,
    score_percent: Option<f64>,
    cpd_hours: Option<f64>,
) -> Result<IssuedCredentialPayload, AppError> {
    let pair = load_keypair(pool)?;
    let issued_at = Utc::now().to_rfc3339();
    let canonical = build_canonical_claim(
        cert_code,
        credential_type,
        recipient_type,
        recipient_id,
        recipient_name,
        issuer_name,
        title,
        score_percent,
        cpd_hours,
        &issued_at,
    );
    let sig = pair.sign(canonical.as_bytes());
    Ok(IssuedCredentialPayload {
        cert_code: cert_code.to_string(),
        credential_type: credential_type.to_string(),
        recipient_type: recipient_type.to_string(),
        recipient_id: recipient_id.to_string(),
        recipient_name: recipient_name.to_string(),
        issuer_name: issuer_name.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        source_batch_id,
        source_collection_id,
        score_percent,
        cpd_hours,
        issued_at,
        public_key_b64: B64.encode(pair.public_key().as_ref()),
        canonical_json: canonical,
        signature_b64: B64.encode(sig.as_ref()),
        revoked: false,
        revoked_reason: None,
        revoked_at: None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn build_canonical_claim(
    cert_code: &str,
    credential_type: &str,
    recipient_type: &str,
    recipient_id: &str,
    recipient_name: &str,
    issuer_name: &str,
    title: &str,
    score_percent: Option<f64>,
    cpd_hours: Option<f64>,
    issued_at: &str,
) -> String {
    json!({
        "@context": "https://www.w3.org/2018/credentials/v1",
        "cert_code": cert_code,
        "credential_type": credential_type,
        "issued_at": issued_at,
        "issuer": issuer_name,
        "recipient_id": recipient_id,
        "recipient_name": recipient_name,
        "recipient_type": recipient_type,
        "score_percent": score_percent,
        "cpd_hours": cpd_hours,
        "title": title,
    })
    .to_string()
}

/// Cryptographically verifies a credential's Ed25519 signature and revocation flag.
pub fn verify_credential_payload(cred: &IssuedCredentialPayload) -> CredentialVerificationResult {
    if cred.revoked {
        return CredentialVerificationResult {
            valid: false,
            status: "revoked".into(),
            reason: cred
                .revoked_reason
                .clone()
                .unwrap_or_else(|| "This credential has been revoked by the school.".into()),
            cert_code: cred.cert_code.clone(),
            recipient_name: Some(cred.recipient_name.clone()),
            title: Some(cred.title.clone()),
            issuer_name: Some(cred.issuer_name.clone()),
            issued_at: Some(cred.issued_at.clone()),
            credential_type: Some(cred.credential_type.clone()),
        };
    }

    let pk_bytes = match B64.decode(&cred.public_key_b64) {
        Ok(b) => b,
        Err(_) => {
            return CredentialVerificationResult {
                valid: false,
                status: "invalid_signature".into(),
                reason: "Invalid public key encoding.".into(),
                cert_code: cred.cert_code.clone(),
                recipient_name: Some(cred.recipient_name.clone()),
                title: Some(cred.title.clone()),
                issuer_name: Some(cred.issuer_name.clone()),
                issued_at: Some(cred.issued_at.clone()),
                credential_type: Some(cred.credential_type.clone()),
            };
        }
    };
    let sig_bytes = match B64.decode(&cred.signature_b64) {
        Ok(b) => b,
        Err(_) => {
            return CredentialVerificationResult {
                valid: false,
                status: "invalid_signature".into(),
                reason: "Invalid signature encoding.".into(),
                cert_code: cred.cert_code.clone(),
                recipient_name: Some(cred.recipient_name.clone()),
                title: Some(cred.title.clone()),
                issuer_name: Some(cred.issuer_name.clone()),
                issued_at: Some(cred.issued_at.clone()),
                credential_type: Some(cred.credential_type.clone()),
            };
        }
    };

    let verifier = UnparsedPublicKey::new(&ED25519, &pk_bytes);
    if verifier
        .verify(cred.canonical_json.as_bytes(), &sig_bytes)
        .is_ok()
    {
        CredentialVerificationResult {
            valid: true,
            status: "valid".into(),
            reason: "Offline Ed25519 signature verified.".into(),
            cert_code: cred.cert_code.clone(),
            recipient_name: Some(cred.recipient_name.clone()),
            title: Some(cred.title.clone()),
            issuer_name: Some(cred.issuer_name.clone()),
            issued_at: Some(cred.issued_at.clone()),
            credential_type: Some(cred.credential_type.clone()),
        }
    } else {
        CredentialVerificationResult {
            valid: false,
            status: "invalid_signature".into(),
            reason: "Signature mismatch — credential may have been tampered with.".into(),
            cert_code: cred.cert_code.clone(),
            recipient_name: Some(cred.recipient_name.clone()),
            title: Some(cred.title.clone()),
            issuer_name: Some(cred.issuer_name.clone()),
            issued_at: Some(cred.issued_at.clone()),
            credential_type: Some(cred.credential_type.clone()),
        }
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Renders a clean printable Warm Archival Paper SVG certificate markup (offline, MIT-safe).
pub fn render_certificate_svg(cred: &IssuedCredentialPayload, verify_url: &str) -> String {
    let badge_label = match cred.credential_type.as_str() {
        "merit" => "CERTIFICATE OF MERIT",
        "cpd" => "NEP 2020 CPD CERTIFICATE",
        "participation" => "CERTIFICATE OF PARTICIPATION",
        _ => "CERTIFICATE OF COMPLETION",
    };
    let score_line = if let Some(pct) = cred.score_percent {
        format!("Achieved {pct:.1}%")
    } else if let Some(hrs) = cred.cpd_hours {
        format!("Completed {hrs:.1} NEP 2020 CPD Hours")
    } else {
        "Successfully completed all requirements".to_string()
    };
    let sig_short = cred.signature_b64.chars().take(18).collect::<String>();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1120 790" width="1120" height="790">
  <rect width="1120" height="790" fill="#F7F5F0"/>
  <rect x="28" y="28" width="1064" height="734" fill="none" stroke="#1E513B" stroke-width="4" rx="12"/>
  <rect x="42" y="42" width="1036" height="706" fill="none" stroke="#B89B5E" stroke-width="1.5" rx="8"/>
  <text x="560" y="120" text-anchor="middle" font-family="Georgia, serif" font-size="20" fill="#1E513B" letter-spacing="4">{issuer}</text>
  <text x="560" y="185" text-anchor="middle" font-family="Georgia, serif" font-size="40" font-weight="bold" fill="#1C1917">{badge}</text>
  <text x="560" y="245" text-anchor="middle" font-family="system-ui, sans-serif" font-size="18" fill="#57534E">This is to certify that</text>
  <text x="560" y="330" text-anchor="middle" font-family="Georgia, serif" font-size="46" font-weight="bold" fill="#1E513B">{recipient}</text>
  <line x1="280" y1="352" x2="840" y2="352" stroke="#D6D3D1" stroke-width="1.5"/>
  <text x="560" y="410" text-anchor="middle" font-family="system-ui, sans-serif" font-size="20" fill="#44403C">{desc}</text>
  <text x="560" y="468" text-anchor="middle" font-family="Georgia, serif" font-size="28" font-weight="bold" fill="#1C1917">{title}</text>
  <text x="560" y="518" text-anchor="middle" font-family="system-ui, sans-serif" font-size="18" fill="#1E513B">{score_line}</text>
  <rect x="86" y="610" width="948" height="92" fill="#EDE9DF" rx="8"/>
  <text x="116" y="646" font-family="monospace" font-size="14" fill="#1C1917">Certificate Code: {code}</text>
  <text x="116" y="672" font-family="monospace" font-size="12" fill="#57534E">Ed25519 Signature: {sig}…</text>
  <text x="116" y="692" font-family="system-ui, sans-serif" font-size="11" fill="#57534E">Verify offline: {verify_url}</text>
  <text x="1004" y="654" text-anchor="end" font-family="system-ui, sans-serif" font-size="13" fill="#44403C">Issued: {issued}</text>
  <text x="1004" y="678" text-anchor="end" font-family="system-ui, sans-serif" font-size="11" fill="#1E513B">MCraft Offline Verifiable Credential</text>
</svg>"##,
        issuer = escape_xml(&cred.issuer_name.to_uppercase()),
        badge = badge_label,
        recipient = escape_xml(&cred.recipient_name),
        desc = escape_xml(if cred.description.is_empty() {
            "has fulfilled the academic requirements for"
        } else {
            &cred.description
        }),
        title = escape_xml(&cred.title),
        score_line = escape_xml(&score_line),
        code = escape_xml(&cred.cert_code),
        sig = escape_xml(&sig_short),
        verify_url = escape_xml(verify_url),
        issued = escape_xml(&cred.issued_at.chars().take(10).collect::<String>()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::db::init_pool;
    use uuid::Uuid;

    #[test]
    fn ed25519_sign_verify_tamper_and_revoke() {
        let db = std::env::temp_dir().join(format!("mcraft_cred_{}.db", Uuid::new_v4()));
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string();
        let pool = init_pool(&db, key).expect("init pool");

        let code = generate_cert_code("MRT");
        let mut cred = sign_credential_with_pool(
            &pool,
            &code,
            "merit",
            "student",
            "stu_01",
            "Aarav Sharma",
            "Vidya Public School",
            "Class 10 Science Mastery",
            "Completed with distinction",
            Some("batch_01".into()),
            Some("col_01".into()),
            Some(88.5),
            None,
        )
        .expect("sign");

        let ok = verify_credential_payload(&cred);
        assert!(ok.valid);
        assert_eq!(ok.status, "valid");

        // Tamper detection
        let mut tampered = cred.clone();
        tampered.canonical_json = tampered.canonical_json.replace("88.5", "99.9");
        let bad = verify_credential_payload(&tampered);
        assert!(!bad.valid);
        assert_eq!(bad.status, "invalid_signature");

        // Revocation
        cred.revoked = true;
        cred.revoked_reason = Some("Issued in error".into());
        let rev = verify_credential_payload(&cred);
        assert!(!rev.valid);
        assert_eq!(rev.status, "revoked");

        let svg = render_certificate_svg(&cred, "http://192.168.1.5:8421/verify/MC-MRT");
        assert!(svg.contains("Aarav Sharma"));
        let _ = std::fs::remove_file(&db);
    }
}
