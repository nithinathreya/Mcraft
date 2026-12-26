use crate::error::AppError;
use std::path::{Path, PathBuf};

pub const MAX_PDF_BYTES: usize = 50 * 1024 * 1024; // 50 MB
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024; // 20 MB

/// Strip dangerous HTML/scripts from external board feeds using ammonia.
pub fn sanitize_html_to_safe(html: &str) -> String {
    ammonia::clean(html)
}

/// Strip all HTML tags to plain text for safe display and FTS5 indexing.
pub fn strip_html_to_text(html: &str) -> String {
    ammonia::Builder::new()
        .tags(std::collections::HashSet::new())
        .clean(html)
        .to_string()
}

/// Validate magic bytes for PDF (`%PDF-`).
pub fn validate_pdf_bytes(bytes: &[u8]) -> Result<(), AppError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(AppError::Validation(format!(
            "PDF exceeds maximum size of {} MB",
            MAX_PDF_BYTES / (1024 * 1024)
        )));
    }
    if bytes.len() < 5 || &bytes[..5] != b"%PDF-" {
        return Err(AppError::Validation(
            "Invalid PDF file: missing %PDF- magic header".into(),
        ));
    }
    Ok(())
}

/// Validate magic bytes for JPEG (`FF D8 FF`) or PNG (`89 50 4E 47`).
pub fn validate_image_bytes(bytes: &[u8]) -> Result<&'static str, AppError> {
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(AppError::Validation(format!(
            "Image exceeds maximum size of {} MB",
            MAX_IMAGE_BYTES / (1024 * 1024)
        )));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok("jpg");
    }
    if bytes.len() >= 4 && bytes[0] == 0x89 && bytes[1] == 0x50 && bytes[2] == 0x4E && bytes[3] == 0x47
    {
        return Ok("png");
    }
    Err(AppError::Validation(
        "Unsupported image format: expected JPEG or PNG magic bytes".into(),
    ))
}

/// Canonicalize a relative path inside `vault_root` and prevent path traversal.
pub fn safe_vault_join(vault_root: &Path, rel_path: &str) -> Result<PathBuf, AppError> {
    if rel_path.contains("..") || Path::new(rel_path).is_absolute() {
        return Err(AppError::Security(
            "Invalid vault path: traversal or absolute path rejected".into(),
        ));
    }
    let joined = vault_root.join(rel_path);
    if let Some(parent) = joined.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let canon_root = vault_root
        .canonicalize()
        .unwrap_or_else(|_| vault_root.to_path_buf());
    let canon_parent = joined
        .parent()
        .and_then(|p| p.canonicalize().ok())
        .unwrap_or_else(|| joined.clone());
    if !canon_parent.starts_with(&canon_root) {
        return Err(AppError::Security(
            "Path escapes vault root boundary".into(),
        ));
    }
    Ok(joined)
}
