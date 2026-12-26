//! Local vault JSON backups, external Markdown folder mounting, and sync-folder export.

use crate::domain::prepare_notes::{BackupEntry, ExternalMdFile};
use crate::engines::wordcraft_engine::{atomic_write_file, notes_vault_root};
use crate::error::AppError;
use chrono::{DateTime, Utc};
use std::fs;
use std::path::{Path, PathBuf};

pub fn backups_dir(vault_root: &Path) -> PathBuf {
    notes_vault_root(vault_root).join("backups")
}

pub fn create_notes_backup(vault_root: &Path, snapshot_json: &str) -> Result<BackupEntry, AppError> {
    let dir = backups_dir(vault_root);
    fs::create_dir_all(&dir)?;
    let ts = Utc::now().format("%Y%m%d-%H%M%S").to_string();
    let filename = format!("backup-{ts}.json");
    let path = dir.join(&filename);
    atomic_write_file(&path, snapshot_json.as_bytes())?;
    let bytes = fs::metadata(&path)?.len();
    Ok(BackupEntry {
        filename,
        path: path.to_string_lossy().to_string(),
        bytes,
        created_at: Utc::now().to_rfc3339(),
    })
}

pub fn list_notes_backups(vault_root: &Path) -> Result<Vec<BackupEntry>, AppError> {
    let dir = backups_dir(vault_root);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut entries = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let meta = entry.metadata()?;
        let modified: DateTime<Utc> = meta
            .modified()
            .map(DateTime::from)
            .unwrap_or_else(|_| Utc::now());
        entries.push(BackupEntry {
            filename: entry.file_name().to_string_lossy().to_string(),
            path: path.to_string_lossy().to_string(),
            bytes: meta.len(),
            created_at: modified.to_rfc3339(),
        });
    }
    entries.sort_by(|a, b| b.filename.cmp(&a.filename));
    Ok(entries)
}

pub fn read_notes_backup(vault_root: &Path, filename: &str) -> Result<String, AppError> {
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err(AppError::Validation("Invalid backup filename".into()));
    }
    let path = backups_dir(vault_root).join(filename);
    if !path.is_file() {
        return Err(AppError::NotFound(format!("Backup not found: {filename}")));
    }
    fs::read_to_string(&path).map_err(AppError::Io)
}

pub fn scan_external_markdown_folder(folder_path: &Path) -> Result<Vec<ExternalMdFile>, AppError> {
    if !folder_path.is_dir() {
        return Err(AppError::NotFound(format!(
            "Folder not found: {}",
            folder_path.display()
        )));
    }
    let canonical_root = folder_path.canonicalize()?;
    let mut out = Vec::new();
    for entry in fs::read_dir(&canonical_root)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        // Reject symlink escapes outside the mounted directory
        let canon = match path.canonicalize() {
            Ok(c) => c,
            Err(_) => continue,
        };
        if !canon.starts_with(&canonical_root) {
            continue;
        }
        let is_md = canon
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
        if !is_md {
            continue;
        }
        let content = fs::read_to_string(&canon).unwrap_or_default();
        let meta = entry.metadata()?;
        let modified_at: DateTime<Utc> = meta
            .modified()
            .map(DateTime::from)
            .unwrap_or_else(|_| Utc::now());
        let title = canon
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled")
            .to_string();
        out.push(ExternalMdFile {
            title,
            path: canon.to_string_lossy().to_string(),
            modified_at: modified_at.to_rfc3339(),
            content,
        });
    }
    out.sort_by_key(|a| a.title.to_lowercase());
    Ok(out)
}

pub fn write_external_markdown_file(file_path: &Path, content: &str) -> Result<(), AppError> {
    atomic_write_file(file_path, content.as_bytes())
}

pub fn sync_notes_to_folder(dest_folder: &Path, snapshot_json: &str) -> Result<String, AppError> {
    if !dest_folder.is_dir() {
        fs::create_dir_all(dest_folder)?;
    }
    let out_path = dest_folder.join("mcraft-notes-sync.json");
    atomic_write_file(&out_path, snapshot_json.as_bytes())?;
    Ok(out_path.to_string_lossy().to_string())
}
