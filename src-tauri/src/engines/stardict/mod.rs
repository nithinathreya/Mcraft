//! Pure-Rust clean-room StarDict dictionary engine, pack manager & SQLCipher bridge
//! powering MCraft's `indic_proofread` and `prepare-notes` offline reference tools.

pub mod catalog;
pub mod manager;
pub mod reader;

#[cfg(test)]
mod tests;

use crate::engines::indic_ime;
use crate::engines::indic_proofread;
use crate::engines::indic_proofread::akshara::{classify_token_script, lang_to_script};
use crate::error::AppError;
use crate::storage::db::DbPool;
use catalog::{find_catalog_entry, INDIC_DICT_CATALOG};
use manager::{
    download_pack_archive, extract_tar_gz_safe, find_ifo_files, index_pack_into_db,
    scan_system_stardict_dirs,
};
use reader::{fold_headword, normalize_headword, resolve_stardict_files, DictZipReader};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StarDictPackRecord {
    pub id: String,
    pub lang_code: String,
    pub target_lang_code: String,
    pub bookname: String,
    pub repo_source: String,
    pub license_label: String,
    pub word_count: u64,
    pub disk_bytes: u64,
    pub enabled: bool,
    pub proofread_enabled: bool,
    pub installed_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StarDictCatalogItem {
    pub id: String,
    pub lang_code: String,
    pub target_lang_code: String,
    pub title: String,
    pub description: String,
    pub repo_source: String,
    pub download_url: String,
    pub approx_size_mb: f32,
    pub license_label: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StarDictLookupEntry {
    pub pack_id: String,
    pub bookname: String,
    pub lang_code: String,
    pub target_lang_code: String,
    pub headword: String,
    pub matched_via: String, // "exact" | "synonym" | "stem_fallback"
    pub phonetic_guide: Option<String>,
    pub plain_text: String,
    pub safe_html: String,
    pub synonyms: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StarDictSuggestion {
    pub headword: String,
    pub lang_code: String,
    pub pack_count: u32,
}

// Lazy cache of open DictZipReader handles (keyed by pack_id) — zero startup cost.
type ReaderCache = HashMap<String, Arc<DictZipReader>>;
static READER_CACHE: OnceLock<RwLock<ReaderCache>> = OnceLock::new();

fn reader_cache() -> &'static RwLock<ReaderCache> {
    READER_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

fn evict_reader(pack_id: &str) {
    if let Ok(mut guard) = reader_cache().write() {
        guard.remove(pack_id);
    }
}

fn get_or_open_reader(
    pack_id: &str,
    local_dir: &str,
    ifo_filename: &str,
) -> Result<Arc<DictZipReader>, AppError> {
    if let Ok(guard) = reader_cache().read() {
        if let Some(r) = guard.get(pack_id) {
            return Ok(Arc::clone(r));
        }
    }
    let ifo_path = Path::new(local_dir).join(ifo_filename);
    let files = resolve_stardict_files(&ifo_path)?;
    let info = reader::parse_ifo(&files.ifo)?;
    let reader = Arc::new(DictZipReader::open(&files.dict, info.sametypesequence)?);
    if let Ok(mut guard) = reader_cache().write() {
        guard.insert(pack_id.to_string(), Arc::clone(&reader));
    }
    Ok(reader)
}

pub fn list_installed_packs(pool: &DbPool) -> Result<Vec<StarDictPackRecord>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let mut stmt = conn.prepare_cached(
        "SELECT id, lang_code, target_lang_code, bookname, repo_source, license_label,
                word_count, disk_bytes, enabled, proofread_enabled, installed_at
         FROM stardict_packs
         ORDER BY lang_code ASC, bookname ASC",
    )?;
    let rows = stmt
        .query_map([], |row| {
            Ok(StarDictPackRecord {
                id: row.get(0)?,
                lang_code: row.get(1)?,
                target_lang_code: row.get(2)?,
                bookname: row.get(3)?,
                repo_source: row.get(4)?,
                license_label: row.get(5)?,
                word_count: row.get::<_, i64>(6)?.max(0) as u64,
                disk_bytes: row.get::<_, i64>(7)?.max(0) as u64,
                enabled: row.get::<_, i64>(8)? != 0,
                proofread_enabled: row.get::<_, i64>(9)? != 0,
                installed_at: row.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn list_catalog(pool: &DbPool) -> Result<Vec<StarDictCatalogItem>, AppError> {
    let installed_ids: HashSet<String> = list_installed_packs(pool)?
        .into_iter()
        .map(|p| p.id)
        .collect();
    Ok(INDIC_DICT_CATALOG
        .iter()
        .map(|c| StarDictCatalogItem {
            id: c.id.to_string(),
            lang_code: c.lang_code.to_string(),
            target_lang_code: c.target_lang_code.to_string(),
            title: c.title.to_string(),
            description: c.description.to_string(),
            repo_source: c.repo_source.to_string(),
            download_url: c.download_url.to_string(),
            approx_size_mb: c.approx_size_mb,
            license_label: c.license_label.to_string(),
            installed: installed_ids.contains(c.id),
        })
        .collect())
}

pub async fn install_catalog_pack(
    pool: DbPool,
    vault_root: PathBuf,
    pack_id: &str,
) -> Result<StarDictPackRecord, AppError> {
    let entry = find_catalog_entry(pack_id)
        .ok_or_else(|| AppError::NotFound(format!("Unknown StarDict catalog pack '{pack_id}'")))?;

    let base_dir = vault_root
        .join("dictionaries")
        .join("stardict")
        .join(entry.lang_code)
        .join(entry.id);
    let archive_path = base_dir.join("_download.tar.gz");

    download_pack_archive(entry.download_url, &archive_path).await?;

    let pack_id_owned = entry.id.to_string();
    let lang = entry.lang_code.to_string();
    let target = entry.target_lang_code.to_string();
    let repo = entry.repo_source.to_string();
    let url = entry.download_url.to_string();
    let license = entry.license_label.to_string();

    let rec = tokio::task::spawn_blocking(move || -> Result<StarDictPackRecord, AppError> {
        extract_tar_gz_safe(&archive_path, &base_dir)?;
        let _ = std::fs::remove_file(&archive_path);
        let ifos = find_ifo_files(&base_dir, 4);
        let ifo_path = ifos.into_iter().next().ok_or_else(|| {
            AppError::Validation("Downloaded archive did not contain a valid .ifo file".into())
        })?;
        index_pack_into_db(
            &pool,
            &pack_id_owned,
            &lang,
            &target,
            &repo,
            &url,
            &license,
            &ifo_path,
        )
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict install task failed: {e}")))??;

    evict_reader(&rec.id);
    indic_proofread::invalidate_lexicon_cache(Some(&rec.lang_code));
    Ok(rec)
}

pub fn import_local_pack(
    pool: &DbPool,
    vault_root: &Path,
    source_path: &str,
    lang_code: &str,
    target_lang_code: &str,
) -> Result<StarDictPackRecord, AppError> {
    let src = Path::new(source_path);
    if !src.exists() {
        return Err(AppError::NotFound(format!(
            "Local StarDict source not found: {source_path}"
        )));
    }
    let lang_norm = lang_code.trim().to_ascii_lowercase();
    let target_norm = target_lang_code.trim().to_ascii_lowercase();
    let short_id = &Uuid::new_v4().simple().to_string()[..8];

    let ifo_path = if src.is_file() {
        let lower = source_path.to_ascii_lowercase();
        if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
            let dest_dir = vault_root
                .join("dictionaries")
                .join("stardict")
                .join(&lang_norm)
                .join(format!("local_{short_id}"));
            extract_tar_gz_safe(src, &dest_dir)?;
            find_ifo_files(&dest_dir, 4)
                .into_iter()
                .next()
                .ok_or_else(|| {
                    AppError::Validation("Archive did not contain a StarDict .ifo file".into())
                })?
        } else if lower.ends_with(".ifo") {
            src.to_path_buf()
        } else {
            return Err(AppError::Validation(
                "Please select a .tar.gz, .tgz, .ifo file, or a StarDict folder".into(),
            ));
        }
    } else {
        find_ifo_files(src, 4).into_iter().next().ok_or_else(|| {
            AppError::Validation("Selected folder does not contain a StarDict .ifo file".into())
        })?
    };

    let stem = ifo_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("dict")
        .to_ascii_lowercase()
        .replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let pack_id = format!("local_{lang_norm}_{stem}_{short_id}");

    let rec = index_pack_into_db(
        pool,
        &pack_id,
        &lang_norm,
        &target_norm,
        "local_import",
        source_path,
        "Local Import (see pack .ifo)",
        &ifo_path,
    )?;
    evict_reader(&rec.id);
    indic_proofread::invalidate_lexicon_cache(Some(&rec.lang_code));
    Ok(rec)
}

pub fn scan_system_packs(pool: &DbPool) -> Result<Vec<StarDictPackRecord>, AppError> {
    let packs = scan_system_stardict_dirs(pool)?;
    if !packs.is_empty() {
        indic_proofread::invalidate_lexicon_cache(None);
    }
    Ok(packs)
}

pub fn toggle_pack(
    pool: &DbPool,
    pack_id: &str,
    enabled: bool,
    proofread_enabled: bool,
) -> Result<(), AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let lang_opt: Option<String> = conn
        .query_row(
            "SELECT lang_code FROM stardict_packs WHERE id = ?1",
            params![pack_id],
            |r| r.get(0),
        )
        .ok();
    conn.execute(
        "UPDATE stardict_packs SET enabled = ?1, proofread_enabled = ?2 WHERE id = ?3",
        params![enabled as i64, proofread_enabled as i64, pack_id],
    )?;
    if !enabled {
        evict_reader(pack_id);
    }
    if let Some(lc) = lang_opt {
        indic_proofread::invalidate_lexicon_cache(Some(&lc));
    } else {
        indic_proofread::invalidate_lexicon_cache(None);
    }
    Ok(())
}

pub fn remove_pack(pool: &DbPool, vault_root: &Path, pack_id: &str) -> Result<(), AppError> {
    evict_reader(pack_id);
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT lang_code, local_dir FROM stardict_packs WHERE id = ?1",
            params![pack_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();

    conn.execute(
        "DELETE FROM stardict_headwords WHERE pack_id = ?1",
        params![pack_id],
    )?;
    conn.execute("DELETE FROM stardict_packs WHERE id = ?1", params![pack_id])?;

    if let Some((lang_code, local_dir)) = row {
        // Only delete files managed inside MCraft's vault_root/dictionaries/stardict/
        let managed_root = vault_root.join("dictionaries").join("stardict");
        let pack_path = Path::new(&local_dir);
        if pack_path.starts_with(&managed_root) && pack_path.exists() {
            let _ = std::fs::remove_dir_all(pack_path);
        }
        indic_proofread::invalidate_lexicon_cache(Some(&lang_code));
    } else {
        indic_proofread::invalidate_lexicon_cache(None);
    }
    Ok(())
}

/// Generate candidate base stems by stripping common Indic agglutinative suffixes.
fn candidate_indic_stems(word: &str, lang_hint: Option<&str>) -> Vec<String> {
    let sc = lang_hint
        .and_then(lang_to_script)
        .unwrap_or_else(|| classify_token_script(word));
    let suffixes: &[&str] = match sc {
        indic_proofread::akshara::IndicScript::Kannada => &[
            "ಗಳಿಂದ", "ಗಳನ್ನು", "ಗಳಿಗೆ", "ಗಳೇ", "ಗಳೂ", "ಗಳು", "ಗಳ", "ಯಲ್ಲಿ", "ವಲ್ಲಿ", "ನಲ್ಲಿ",
            "ಅಲ್ಲಿ", "ಯಿಂದ", "ದಿಂದ", "ಇಂದ", "ಅನ್ನು", "ನ್ನು", "ಕ್ಕೆ", "ಇಗೆ", "ಗೆ", "ಆಗಿ",
            "ವಾಗಿ", "ದ", "ಯ", "ವ",
        ],
        indic_proofread::akshara::IndicScript::Tamil => &[
            "களுக்கு", "களை", "களால்", "களில்", "கள்", "இருந்து", "உக்கு", "க்கு", "இல்",
            "உடன்", "ஓடு", "ஆல்", "இன்", "ஐ",
        ],
        indic_proofread::akshara::IndicScript::Telugu => &[
            "లను", "లకు", "లలో", "నుండి", "నుంచి", "యొక్క", "లు", "లో", "కు", "కి", "ని",
            "ను", "తో",
        ],
        indic_proofread::akshara::IndicScript::Malayalam => &[
            "കൾക്ക്", "കളെ", "കളിൽ", "കൾ", "നിന്ന്", "ഉടെ", "ഉക്ക്", "ക്ക്", "ഇൽ", "നെ",
        ],
        indic_proofread::akshara::IndicScript::Devanagari => &[
            "याँ", "ओं", "एं", "वाला", "वाली", "वाले", "मध्ये", "तून", "च्या", "ला", "ने",
            "ची", "चा", "चे", "ता", "त्व", "पन",
        ],
        indic_proofread::akshara::IndicScript::Bengali => {
            &["গুলো", "গুলি", "দের", "থেকে", "দিয়ে", "এরা", "রা", "কে", "তে", "এর"]
        }
        _ => &[],
    };

    let mut stems = Vec::new();
    for sfx in suffixes {
        if let Some(stem) = word.strip_suffix(sfx) {
            if stem.chars().count() >= 2 && !stems.contains(&stem.to_string()) {
                stems.push(stem.to_string());
            }
        }
    }
    stems
}

fn clean_lookup_term(raw: &str) -> String {
    raw.trim_matches(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '.' | ',' | ';' | ':' | '!' | '?' | '"' | '\'' | '(' | ')' | '[' | ']' | '`'
                    | '।' | '॥' | '۔' | '؟' | '“' | '”' | '‘' | '’'
            )
    })
    .to_string()
}

pub fn lookup_word(
    pool: &DbPool,
    query: &str,
    lang_code: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<StarDictLookupEntry>, AppError> {
    let cleaned = clean_lookup_term(query);
    if cleaned.is_empty() {
        return Ok(Vec::new());
    }
    let nfc = normalize_headword(&cleaned);
    let folded = fold_headword(&nfc);
    let cap = limit.unwrap_or(20).clamp(1, 50) as usize;
    let lang_filter = lang_code
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all");

    let mut results = query_headword_matches(pool, &nfc, &folded, lang_filter.as_deref(), cap)?;

    // Indic morphological stem fallback if no exact/synonym hit was found
    if results.is_empty() {
        for stem in candidate_indic_stems(&nfc, lang_filter.as_deref()) {
            let stem_fold = fold_headword(&stem);
            let mut hits =
                query_headword_matches(pool, &stem, &stem_fold, lang_filter.as_deref(), cap)?;
            for h in &mut hits {
                h.matched_via = "stem_fallback".to_string();
            }
            if !hits.is_empty() {
                results.extend(hits);
                if results.len() >= cap {
                    results.truncate(cap);
                    break;
                }
            }
        }
    }

    Ok(results)
}

fn query_headword_matches(
    pool: &DbPool,
    nfc: &str,
    folded: &str,
    lang_filter: Option<&str>,
    limit: usize,
) -> Result<Vec<StarDictLookupEntry>, AppError> {
    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;

    #[allow(clippy::type_complexity)]
    let raw_hits: Vec<(String, String, String, String, String, String, String, i64, i64, i64)> =
        if let Some(lc) = lang_filter {
            let mut stmt = conn.prepare_cached(
                "SELECT h.pack_id, p.bookname, p.lang_code, p.target_lang_code,
                        p.local_dir, p.ifo_filename, h.headword,
                        h.dict_offset, h.dict_size, h.is_synonym
                 FROM stardict_headwords h
                 INNER JOIN stardict_packs p ON p.id = h.pack_id
                 WHERE p.enabled = 1
                   AND h.lang_code = ?1
                   AND (h.headword = ?2 OR h.headword_folded = ?3)
                 ORDER BY h.is_synonym ASC, p.bookname ASC
                 LIMIT ?4",
            )?;
            let rows = stmt
                .query_map(params![lc, nfc, folded, limit as i64], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        } else {
            let mut stmt = conn.prepare_cached(
                "SELECT h.pack_id, p.bookname, p.lang_code, p.target_lang_code,
                        p.local_dir, p.ifo_filename, h.headword,
                        h.dict_offset, h.dict_size, h.is_synonym
                 FROM stardict_headwords h
                 INNER JOIN stardict_packs p ON p.id = h.pack_id
                 WHERE p.enabled = 1
                   AND (h.headword = ?1 OR h.headword_folded = ?2)
                 ORDER BY h.is_synonym ASC, p.bookname ASC
                 LIMIT ?3",
            )?;
            let rows = stmt
                .query_map(params![nfc, folded, limit as i64], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

    let mut out = Vec::with_capacity(raw_hits.len());
    for (pack_id, bookname, lc, tlc, local_dir, ifo_fn, hw, off, sz, is_syn) in raw_hits {
        let reader = match get_or_open_reader(&pack_id, &local_dir, &ifo_fn) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let def = match reader.read_formatted_entry(off.max(0) as u64, sz.max(0) as u32) {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Gather sibling synonyms sharing the same (pack_id, dict_offset)
        let synonyms: Vec<String> = conn
            .prepare_cached(
                "SELECT headword FROM stardict_headwords
                 WHERE pack_id = ?1 AND dict_offset = ?2 AND headword != ?3
                 LIMIT 12",
            )
            .ok()
            .and_then(|mut s| {
                s.query_map(params![pack_id, off, hw], |r| r.get::<_, String>(0))
                    .ok()
                    .map(|it| it.flatten().collect())
            })
            .unwrap_or_default();

        let phonetic_guide = if lc != "en" {
            indic_ime::reverse_transliterate(&lc, &hw)
                .ok()
                .filter(|s| !s.is_empty())
        } else {
            None
        };

        out.push(StarDictLookupEntry {
            pack_id,
            bookname,
            lang_code: lc,
            target_lang_code: tlc,
            headword: hw,
            matched_via: if is_syn != 0 {
                "synonym".to_string()
            } else {
                "exact".to_string()
            },
            phonetic_guide,
            plain_text: def.plain_text,
            safe_html: def.safe_html,
            synonyms,
        });
    }
    Ok(out)
}

pub fn suggest_headwords(
    pool: &DbPool,
    prefix: &str,
    lang_code: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<StarDictSuggestion>, AppError> {
    let trimmed = prefix.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let nfc = normalize_headword(trimmed);
    let folded_pat = format!("{}%", fold_headword(&nfc));
    let cap = limit.unwrap_or(10).clamp(1, 30) as i64;
    let lang_filter = lang_code
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s != "all");

    let conn = pool.get().map_err(|e| AppError::Database(e.to_string()))?;
    if let Some(lc) = lang_filter {
        let mut stmt = conn.prepare_cached(
            "SELECT h.headword, h.lang_code, COUNT(DISTINCT h.pack_id) AS cnt
             FROM stardict_headwords h
             INNER JOIN stardict_packs p ON p.id = h.pack_id
             WHERE p.enabled = 1
               AND h.lang_code = ?1
               AND h.headword_folded LIKE ?2
             GROUP BY h.headword, h.lang_code
             ORDER BY length(h.headword) ASC, cnt DESC
             LIMIT ?3",
        )?;
        let rows = stmt
            .query_map(params![lc, folded_pat, cap], |r| {
                Ok(StarDictSuggestion {
                    headword: r.get(0)?,
                    lang_code: r.get(1)?,
                    pack_count: r.get::<_, i64>(2)?.max(1) as u32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    } else {
        let mut stmt = conn.prepare_cached(
            "SELECT h.headword, h.lang_code, COUNT(DISTINCT h.pack_id) AS cnt
             FROM stardict_headwords h
             INNER JOIN stardict_packs p ON p.id = h.pack_id
             WHERE p.enabled = 1
               AND h.headword_folded LIKE ?1
             GROUP BY h.headword, h.lang_code
             ORDER BY length(h.headword) ASC, cnt DESC
             LIMIT ?2",
        )?;
        let rows = stmt
            .query_map(params![folded_pat, cap], |r| {
                Ok(StarDictSuggestion {
                    headword: r.get(0)?,
                    lang_code: r.get(1)?,
                    pack_count: r.get::<_, i64>(2)?.max(1) as u32,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }
}
