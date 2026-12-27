use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Security error: {0}")]
    Security(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Vault is locked")]
    VaultLocked,

    #[error("Access denied: {0}")]
    Forbidden(String),

    #[error("External tool error: {0}")]
    ExternalTool(String),

    #[error("Network error: {0}")]
    Network(String),
}

impl From<rusqlite::Error> for AppError {
    fn from(err: rusqlite::Error) -> Self {
        AppError::Database(err.to_string())
    }
}

#[derive(Debug, Serialize)]
pub struct IpcErrorPayload {
    pub code: &'static str,
    pub message: String,
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let code = match self {
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Serialization(_) => "SERIALIZATION_ERROR",
            AppError::Io(_) => "IO_ERROR",
            AppError::Security(_) => "SECURITY_ERROR",
            AppError::Validation(_) => "VALIDATION_ERROR",
            AppError::NotFound(_) => "NOT_FOUND",
            AppError::VaultLocked => "VAULT_LOCKED",
            AppError::Forbidden(_) => "FORBIDDEN",
            AppError::ExternalTool(_) => "EXTERNAL_TOOL_ERROR",
            AppError::Network(_) => "NETWORK_ERROR",
        };
        IpcErrorPayload {
            code,
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}
