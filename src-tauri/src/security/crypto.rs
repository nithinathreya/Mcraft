use crate::error::AppError;
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};

const KEYRING_SERVICE: &str = "in.mcraft.lms";
const KEYRING_DEK_ACCOUNT: &str = "vault_dek_hex";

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

/// Store a secret in the OS Keychain.
pub fn store_keychain_secret(account: &str, secret: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)
        .map_err(|e| AppError::Security(format!("Keychain entry error: {e}")))?;
    entry
        .set_password(secret)
        .map_err(|e| AppError::Security(format!("Keychain save failed: {e}")))?;
    Ok(())
}

/// Retrieve a secret from the OS Keychain.
pub fn get_keychain_secret(account: &str) -> Result<Option<String>, AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, account)
        .map_err(|e| AppError::Security(format!("Keychain entry error: {e}")))?;
    match entry.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::Security(format!("Keychain read failed: {e}"))),
    }
}

pub fn store_vault_dek(dek_hex: &str) -> Result<(), AppError> {
    store_keychain_secret(KEYRING_DEK_ACCOUNT, dek_hex)
}

pub fn load_vault_dek() -> Result<Option<String>, AppError> {
    get_keychain_secret(KEYRING_DEK_ACCOUNT)
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}
