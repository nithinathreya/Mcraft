//! StarDict pack manager: download, safe `.tar.gz` extraction, local offline import,
//! Linux/macOS system folder scan, and single-transaction SQLCipher headword indexing.

use super::catalog::guess_lang_from_path;
use super::reader::{parse_idx, parse_ifo, parse_syn, resolve_stardict_files};
use super::StarDictPackRecord;
use crate::error::AppError;
use crate::storage::db::DbPool;
use chrono::Utc;
use flate2::read::GzDecoder;
use rusqlite::params;
use std::fs::File;
use std::io::BufReader;
use std::path::{Component, Path, PathBuf};
use tar::Archive;

/// Recursively find the first `.ifo` file inside `dir` (up to depth 4).
pub fn find_ifo_files(dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_ifo(dir, 0, max_depth, &mut out);
    out
}

fn collect_ifo(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<PathBuf>) {
    if depth > max_depth || !dir.is_dir() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_ifo(&path, depth + 1, max_depth, out);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ifo"))
        {
            out.push(path);
        }
    }
}

/// Safely extract a `.tar.gz` archive into `dest_dir` (preventing zip-slip / path traversal).
pub fn extract_tar_gz_safe(archive_path: &Path, dest_dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| AppError::ExternalTool(format!("Failed to create pack dir: {e}")))?;
    let file = File::open(archive_path)
        .map_err(|e| AppError::ExternalTool(format!("Failed to open archive: {e}")))?;
    let gz = GzDecoder::new(BufReader::new(file));
    let mut archive = Archive::new(gz);

    let entries = archive
        .entries()
        .map_err(|e| AppError::ExternalTool(format!("Invalid tar.gz archive: {e}")))?;

    for entry_res in entries {
        let mut entry =
            entry_res.map_err(|e| AppError::ExternalTool(format!("Corrupt tar entry: {e}")))?;
        let raw_path = entry
            .path()
            .map_err(|e| AppError::ExternalTool(format!("Invalid tar entry path: {e}")))?
            .into_owned();

        // Reject any path containing `..`, root dir, or prefix (zip-slip protection)
        let mut safe_rel = PathBuf::new();
        let mut rejected = false;
        for comp in raw_path.components() {
            match comp {
                Component::Normal(part) => safe_rel.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    rejected = true;
                    break;
                }
            }
        }
        if rejected || safe_rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest_dir.join(safe_rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::ExternalTool(format!("Failed to create subdir: {e}")))?;
        }
        entry
            .unpack(&target)
            .map_err(|e| AppError::ExternalTool(format!("Failed to unpack tar entry: {e}")))?;
    }
    Ok(())
}

/// Compute total disk bytes of files directly inside a directory.
pub fn dir_disk_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Ok(meta) = e.metadata() {
                if meta.is_file() {
                    total += meta.len();
                }
            }
        }
    }
    total
}

/// Index an extracted StarDict pack (`.ifo` + `.idx`/`.idx.gz` + optional `.syn`)
/// into SQLCipher `stardict_packs` and `stardict_headwords` inside a single transaction.
#[allow(clippy::too_many_arguments)]
pub fn index_pack_into_db(
    pool: &DbPool,
    pack_id: &str,
    lang_code: &str,
    target_lang_code: &str,
    repo_source: &str,
    source_url: &str,
    license_label: &str,
    ifo_path: &Path,
) -> Result<StarDictPackRecord, AppError> {
    let files = resolve_stardict_files(ifo_path)?;
    let info = parse_ifo(&files.ifo)?;
    let idx_entries = parse_idx(&files.idx, info.idxoffsetbits)?;
    let syn_entries = if let Some(syn_path) = &files.syn {
        parse_syn(syn_path)?
    } else {
        Vec::new()
    };

    let local_dir = files
        .ifo
        .parent()
        .ok_or_else(|| AppError::Validation("Invalid pack directory".into()))?;
    let ifo_filename = files
        .ifo
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| AppError::Validation("Invalid .ifo filename".into()))?
        .to_string();
    let disk_bytes = dir_disk_bytes(local_dir);
    let now = Utc::now().to_rfc3339();
    let lang_norm = lang_code.trim().to_ascii_lowercase();
    let target_norm = target_lang_code.trim().to_ascii_lowercase();
    let word_count = idx_entries.len() as u64;

    let mut conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|e| AppError::Database(format!("Failed to start StarDict index tx: {e}")))?;

    tx.execute(
        "DELETE FROM stardict_headwords WHERE pack_id = ?1",
        params![pack_id],
    )?;

    tx.execute(
        "INSERT OR REPLACE INTO stardict_packs (
            id, lang_code, target_lang_code, bookname, repo_source, source_url,
            license_label, local_dir, ifo_filename, word_count, disk_bytes,
            enabled, proofread_enabled, installed_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 1, 1, ?12)",
        params![
            pack_id,
            lang_norm,
            target_norm,
            info.bookname,
            repo_source,
            source_url,
            license_label,
            local_dir.to_string_lossy().to_string(),
            ifo_filename,
            word_count as i64,
            disk_bytes as i64,
            now
        ],
    )?;

    {
        let mut stmt = tx.prepare_cached(
            "INSERT OR IGNORE INTO stardict_headwords (
                pack_id, lang_code, headword, headword_folded, dict_offset, dict_size, is_synonym
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;

        for entry in &idx_entries {
            stmt.execute(params![
                pack_id,
                lang_norm,
                entry.headword,
                entry.headword_folded,
                entry.dict_offset as i64,
                entry.dict_size as i64,
                0i64
            ])?;
        }

        for syn in &syn_entries {
            let Some(target) = idx_entries.get(syn.word_index as usize) else {
                continue;
            };
            stmt.execute(params![
                pack_id,
                lang_norm,
                syn.synonym,
                syn.synonym_folded,
                target.dict_offset as i64,
                target.dict_size as i64,
                1i64
            ])?;
        }
    }

    tx.commit()
        .map_err(|e| AppError::Database(format!("Failed to commit StarDict index tx: {e}")))?;

    Ok(StarDictPackRecord {
        id: pack_id.to_string(),
        lang_code: lang_norm,
        target_lang_code: target_norm,
        bookname: info.bookname,
        repo_source: repo_source.to_string(),
        license_label: license_label.to_string(),
        word_count,
        disk_bytes,
        enabled: true,
        proofread_enabled: true,
        installed_at: now,
    })
}

/// Download a `.tar.gz` pack URL to a temporary file using `reqwest` (rustls).
pub async fn download_pack_archive(url: &str, dest_file: &Path) -> Result<(), AppError> {
    let client = reqwest::Client::builder()
        .user_agent("MCraft-Desktop/0.1 (StarDict Indic Pack Manager)")
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| AppError::ExternalTool(format!("HTTP client init failed: {e}")))?;

    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Download failed for {url}: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::ExternalTool(format!(
            "Download returned HTTP {} for {url}",
            resp.status()
        )));
    }
    let bytes = resp
        .bytes()
        .await
        .map_err(|e| AppError::ExternalTool(format!("Failed reading download body: {e}")))?;
    if bytes.is_empty() {
        return Err(AppError::ExternalTool(
            "Downloaded StarDict archive is empty".into(),
        ));
    }
    if let Some(parent) = dest_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| AppError::ExternalTool(format!("Failed to create download dir: {e}")))?;
    }
    std::fs::write(dest_file, &bytes)
        .map_err(|e| AppError::ExternalTool(format!("Failed to write archive: {e}")))?;
    Ok(())
}

/// Scan standard system StarDict directories (Arch AUR `stardict-indic-update-aur`, Linux, macOS)
/// and index any discovered valid packs in-place without duplicating files.
pub fn scan_system_stardict_dirs(pool: &DbPool) -> Result<Vec<StarDictPackRecord>, AppError> {
    let candidates = [
        "/usr/share/dictionaries",
        "/usr/share/stardict/dic",
        "/usr/local/share/stardict/dic",
        "/opt/homebrew/share/stardict/dic",
    ];
    let mut imported = Vec::new();
    for root_str in candidates {
        let root = Path::new(root_str);
        if !root.is_dir() {
            continue;
        }
        for ifo in find_ifo_files(root, 4) {
            let stem = ifo
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("dict")
                .to_ascii_lowercase()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
            let lang = guess_lang_from_path(&ifo.to_string_lossy());
            let pack_id = format!("sys_{lang}_{stem}");
            if let Ok(rec) = index_pack_into_db(
                pool,
                &pack_id,
                &lang,
                "en",
                "system_scan",
                &ifo.to_string_lossy(),
                "System StarDict (see pack .ifo)",
                &ifo,
            ) {
                imported.push(rec);
            }
        }
    }
    Ok(imported)
}
