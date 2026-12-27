use crate::error::AppError;
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const KEYRING_SERVICE: &str = "in.mcraft.lms";
const KEYRING_DEK_ACCOUNT: &str = "vault_dek_hex";
const FALLBACK_MAGIC: &[u8; 6] = b"MCSEC1";
const FALLBACK_SEED_FILE: &str = ".vault_seed";

/// Argon2id parameters per blueprint: m=65536 KiB, t=3, p=4
fn argon2_instance() -> Result<Argon2<'static>, AppError> {
    let params = Params::new(65536, 3, 4, Some(32))
        .map_err(|e| AppError::Security(format!("Argon2 params error: {e}")))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

/// Hash a master passphrase using Argon2id with a fresh random salt.
pub fn hash_passphrase(passphrase: &str) -> Result<String, AppError> {
    if passphrase.len() < 8 {
        return Err(AppError::Validation(
            "Master passphrase must be at least 8 characters".into(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = argon2_instance()?;
    let hash = argon2
        .hash_password(passphrase.as_bytes(), &salt)
        .map_err(|e| AppError::Security(format!("Passphrase hash failed: {e}")))?;
    Ok(hash.to_string())
}

/// Verify a master passphrase against a stored PHC string.
pub fn verify_passphrase(passphrase: &str, phc_hash: &str) -> Result<bool, AppError> {
    let parsed = PasswordHash::new(phc_hash)
        .map_err(|e| AppError::Security(format!("Invalid stored hash: {e}")))?;
    let argon2 = argon2_instance()?;
    Ok(argon2.verify_password(passphrase.as_bytes(), &parsed).is_ok())
}

/// Derive a 256-bit (64 hex char) SQLCipher key from a passphrase + 16-byte salt.
pub fn derive_sqlcipher_key_hex(passphrase: &str, salt_bytes: &[u8]) -> Result<String, AppError> {
    let mut output = [0u8; 32];
    let argon2 = argon2_instance()?;
    argon2
        .hash_password_into(passphrase.as_bytes(), salt_bytes, &mut output)
        .map_err(|e| AppError::Security(format!("Key derivation failed: {e}")))?;
    Ok(hex::encode(output))
}

/// Generate a fresh random 256-bit (64 hex char) Data Encryption Key (DEK).
pub fn generate_random_dek_hex() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Generate a random 16-byte salt as hex.
pub fn generate_salt_hex() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

// ---------------------------------------------------------------------------
// Cross-platform AES-256-GCM encrypted secret store:
// - macOS: Primary store for ad-hoc/unsigned desktop builds (gated by native
//   Touch ID / LocalAuthentication in `unlock_vault`), completely avoiding
//   macOS Login Keychain cdhash ACL rejection dialogs across rebuilds.
// - Windows & Linux: Automatic encrypted fallback whenever Windows Credential
//   Manager or D-Bus Secret Service is unavailable, locked, or blocked.
// ---------------------------------------------------------------------------

fn fallback_file_name(service: &str, account: &str) -> String {
    let digest = sha256_hex(format!("{service}\0{account}").as_bytes());
    format!("{}.bin", &digest[..32])
}

fn fallback_secrets_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let trimmed = local.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join("MCraft").join("secrets"));
            }
        }
        if let Ok(roaming) = std::env::var("APPDATA") {
            let trimmed = roaming.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join("MCraft").join("secrets"));
            }
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return Some(
                    PathBuf::from(trimmed)
                        .join("Library")
                        .join("Application Support")
                        .join("in.mcraft.lms")
                        .join("secrets"),
                );
            }
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            let trimmed = xdg.trim();
            if !trimmed.is_empty() {
                return Some(PathBuf::from(trimmed).join("mcraft").join("secrets"));
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            let trimmed = home.trim();
            if !trimmed.is_empty() {
                return Some(
                    PathBuf::from(trimmed)
                        .join(".config")
                        .join("mcraft")
                        .join("secrets"),
                );
            }
        }
        None
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        None
    }
}

fn machine_context_bytes() -> Vec<u8> {
    let mut ctx = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for var in ["COMPUTERNAME", "USERDOMAIN", "USERNAME"] {
            if let Ok(v) = std::env::var(var) {
                ctx.extend_from_slice(v.as_bytes());
            }
            ctx.push(0);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
            if let Ok(id) = std::fs::read_to_string(path) {
                ctx.extend_from_slice(id.trim().as_bytes());
                break;
            }
        }
        ctx.push(0);
        for var in ["USER", "LOGNAME", "HOME"] {
            if let Ok(v) = std::env::var(var) {
                ctx.extend_from_slice(v.as_bytes());
            }
            ctx.push(0);
        }
    }
    ctx
}

fn ensure_private_dir(dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dir)
        .map_err(|e| AppError::Security(format!("Failed to create secret store dir: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn write_private_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let tmp = path.with_extension(format!("tmp.{}", uuid::Uuid::new_v4()));
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| AppError::Security(format!("Failed to open secret file: {e}")))?;
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                AppError::Security(format!("Failed to write secret file: {e}"))
            })?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&tmp, bytes).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            AppError::Security(format!("Failed to write secret file: {e}"))
        })?;
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        AppError::Security(format!("Failed to finalize secret file: {e}"))
    })?;
    Ok(())
}

fn load_or_create_seed(dir: &Path, create_if_missing: bool) -> Result<Option<[u8; 32]>, AppError> {
    let seed_path = dir.join(FALLBACK_SEED_FILE);
    if seed_path.exists() {
        let raw = std::fs::read(&seed_path)
            .map_err(|e| AppError::Security(format!("Failed to read secret store seed: {e}")))?;
        if raw.len() != 32 {
            return Err(AppError::Security(
                "Corrupted secret store seed file length".into(),
            ));
        }
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&raw);
        return Ok(Some(seed));
    }
    if !create_if_missing {
        return Ok(None);
    }
    let mut seed = [0u8; 32];
    OsRng.fill_bytes(&mut seed);
    write_private_file_atomic(&seed_path, &seed)?;
    Ok(Some(seed))
}

fn derive_fallback_key(seed: &[u8; 32], service: &str, account: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"mcraft-secret-fallback-v1\0");
    hasher.update(seed);
    hasher.update([0u8]);
    hasher.update(machine_context_bytes());
    hasher.update([0u8]);
    hasher.update(service.as_bytes());
    hasher.update([0u8]);
    hasher.update(account.as_bytes());
    hasher.finalize().into()
}

fn fallback_store_secret_in(
    dir: &Path,
    service: &str,
    account: &str,
    secret: &str,
) -> Result<(), AppError> {
    ensure_private_dir(dir)?;
    let seed = load_or_create_seed(dir, true)?
        .ok_or_else(|| AppError::Security("Could not initialize fallback secret seed".into()))?;
    let key = derive_fallback_key(&seed, service, account);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| AppError::Security(format!("Fallback cipher init error: {e}")))?;
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce_bytes), secret.as_bytes())
        .map_err(|e| AppError::Security(format!("Fallback secret encrypt error: {e}")))?;

    let mut payload = Vec::with_capacity(FALLBACK_MAGIC.len() + nonce_bytes.len() + ciphertext.len());
    payload.extend_from_slice(FALLBACK_MAGIC);
    payload.extend_from_slice(&nonce_bytes);
    payload.extend_from_slice(&ciphertext);

    write_private_file_atomic(&dir.join(fallback_file_name(service, account)), &payload)
}

fn fallback_get_secret_in(
    dir: &Path,
    service: &str,
    account: &str,
) -> Result<Option<String>, AppError> {
    let path = dir.join(fallback_file_name(service, account));
    if !path.exists() {
        return Ok(None);
    }
    let Some(seed) = load_or_create_seed(dir, false)? else {
        return Ok(None);
    };
    let raw = std::fs::read(&path)
        .map_err(|e| AppError::Security(format!("Failed to read fallback secret: {e}")))?;
    let header_len = FALLBACK_MAGIC.len() + 12;
    if raw.len() < header_len || &raw[..FALLBACK_MAGIC.len()] != FALLBACK_MAGIC {
        return Err(AppError::Security("Corrupted fallback secret header".into()));
    }
    let nonce = Nonce::from_slice(&raw[FALLBACK_MAGIC.len()..header_len]);
    let key = derive_fallback_key(&seed, service, account);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|e| AppError::Security(format!("Fallback cipher init error: {e}")))?;
    let plaintext = cipher
        .decrypt(nonce, &raw[header_len..])
        .map_err(|_| AppError::Security("Fallback secret authentication failed".into()))?;
    let secret = String::from_utf8(plaintext)
        .map_err(|_| AppError::Security("Fallback secret is not valid UTF-8".into()))?;
    Ok(Some(secret))
}

fn fallback_delete_secret_in(dir: &Path, service: &str, account: &str) {
    let path = dir.join(fallback_file_name(service, account));
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
}

/// Store a secret in the platform secure store:
/// - macOS: `0o600` AES-256-GCM store under `~/Library/Application Support/in.mcraft.lms/secrets`
///   (gated by native Touch ID / `LAContext` on vault unlock, avoiding broken ad-hoc `cdhash`
///   Login Keychain ACL dialogs across app rebuilds)
/// - Windows: Credential Manager (`windows-native`), falling back to AES-256-GCM file under `%LOCALAPPDATA%\MCraft\secrets`
/// - Linux: Freedesktop Secret Service (`sync-secret-service`), falling back to `0o600` AES-256-GCM file under `$XDG_CONFIG_HOME/mcraft/secrets`
pub fn store_platform_secret(service: &str, account: &str, secret: &str) -> Result<(), AppError> {
    #[cfg(target_os = "macos")]
    {
        let dir = fallback_secrets_dir()
            .ok_or_else(|| AppError::Security("Could not resolve macOS secret store dir".into()))?;
        return fallback_store_secret_in(&dir, service, account, secret);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let keyring_err = match keyring::Entry::new(service, account) {
            Ok(entry) => match entry.set_password(secret) {
                Ok(()) => {
                    if let Some(dir) = fallback_secrets_dir() {
                        fallback_delete_secret_in(&dir, service, account);
                    }
                    return Ok(());
                }
                Err(e) => e.to_string(),
            },
            Err(e) => e.to_string(),
        };

        if let Some(dir) = fallback_secrets_dir() {
            return fallback_store_secret_in(&dir, service, account, secret).map_err(|fb_err| {
                AppError::Security(format!(
                    "OS keyring save failed ({keyring_err}); fallback store also failed ({fb_err})"
                ))
            });
        }

        Err(AppError::Security(format!(
            "Keychain save failed: {keyring_err}"
        )))
    }
}

/// Retrieve a secret from the platform secure store (never triggering a macOS Keychain ACL dialog).
pub fn get_platform_secret(service: &str, account: &str) -> Result<Option<String>, AppError> {
    #[cfg(target_os = "macos")]
    {
        let Some(dir) = fallback_secrets_dir() else {
            return Ok(None);
        };
        return fallback_get_secret_in(&dir, service, account);
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _keyring_err: Option<String> = match keyring::Entry::new(service, account) {
            Ok(entry) => match entry.get_password() {
                Ok(secret) => {
                    if let Some(dir) = fallback_secrets_dir() {
                        fallback_delete_secret_in(&dir, service, account);
                    }
                    return Ok(Some(secret));
                }
                Err(keyring::Error::NoEntry) => None,
                Err(e) => Some(e.to_string()),
            },
            Err(e) => Some(e.to_string()),
        };

        if let Some(dir) = fallback_secrets_dir() {
            if let Ok(Some(secret)) = fallback_get_secret_in(&dir, service, account) {
                return Ok(Some(secret));
            }
        }
        Ok(None)
    }
}

/// Delete a secret from the platform secure store (and any Windows/Linux fallback file).
pub fn delete_platform_secret(service: &str, account: &str) {
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(entry) = keyring::Entry::new(service, account) {
            let _ = entry.delete_credential();
        }
    }
    if let Some(dir) = fallback_secrets_dir() {
        fallback_delete_secret_in(&dir, service, account);
    }
}

/// Store a secret in the default MCraft OS Keychain service.
pub fn store_keychain_secret(account: &str, secret: &str) -> Result<(), AppError> {
    store_platform_secret(KEYRING_SERVICE, account, secret)
}

/// Retrieve a secret from the default MCraft OS Keychain service.
pub fn get_keychain_secret(account: &str) -> Result<Option<String>, AppError> {
    get_platform_secret(KEYRING_SERVICE, account)
}

pub fn store_vault_dek(dek_hex: &str) -> Result<(), AppError> {
    store_keychain_secret(KEYRING_DEK_ACCOUNT, dek_hex)
}

pub fn load_vault_dek() -> Result<Option<String>, AppError> {
    get_keychain_secret(KEYRING_DEK_ACCOUNT)
}

pub fn delete_vault_dek() {
    delete_platform_secret(KEYRING_SERVICE, KEYRING_DEK_ACCOUNT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_secret_round_trip_and_isolation() {
        let dir = std::env::temp_dir().join(format!("mcraft_secret_test_{}", uuid::Uuid::new_v4()));
        fallback_store_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex", "deadbeef0123")
            .expect("store fallback secret");

        let loaded = fallback_get_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex")
            .expect("read fallback secret");
        assert_eq!(loaded.as_deref(), Some("deadbeef0123"));

        // Different account/service must not collide or read the same secret
        assert!(fallback_get_secret_in(&dir, "in.mcraft.cloudflare", "vault_dek_hex")
            .expect("read other service")
            .is_none());

        // Overwrite works cleanly
        fallback_store_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex", "cafebabe9999")
            .expect("overwrite fallback secret");
        assert_eq!(
            fallback_get_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex")
                .expect("re-read")
                .as_deref(),
            Some("cafebabe9999")
        );

        // Tampering with ciphertext fails authentication
        let fpath = dir.join(fallback_file_name("in.mcraft.lms", "vault_dek_hex"));
        let mut raw = std::fs::read(&fpath).expect("read raw");
        let last = raw.len() - 1;
        raw[last] ^= 0xFF;
        std::fs::write(&fpath, &raw).expect("write tampered");
        assert!(fallback_get_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex").is_err());

        // Deletion clears entry
        fallback_delete_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex");
        assert!(fallback_get_secret_in(&dir, "in.mcraft.lms", "vault_dek_hex")
            .expect("read deleted")
            .is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
