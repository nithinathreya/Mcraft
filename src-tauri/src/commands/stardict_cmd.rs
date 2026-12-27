//! Tauri IPC commands for MCraft's pure-Rust StarDict dictionary engine & pack manager.

use crate::engines::stardict::{
    self, StarDictCatalogItem, StarDictLookupEntry, StarDictPackRecord, StarDictSuggestion,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::State;

pub(crate) async fn stardict_list_catalog_lan_core(state: &AppState) -> Result<Vec<StarDictCatalogItem>, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || match pool_opt {
        Some(pool) => stardict::list_catalog(&pool),
        None => Ok(stardict::catalog::INDIC_DICT_CATALOG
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
                installed: false,
            })
            .collect()),
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict catalog failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_list_catalog(
    state: State<'_, AppState>,
) -> Result<Vec<StarDictCatalogItem>, AppError> {
    crate::commands::stardict_cmd::stardict_list_catalog_lan_core(&state).await
}

pub(crate) async fn stardict_list_installed_packs_lan_core(state: &AppState) -> Result<Vec<StarDictPackRecord>, AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    tokio::task::spawn_blocking(move || stardict::list_installed_packs(&pool))
        .await
        .map_err(|e| AppError::ExternalTool(format!("StarDict list failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_list_installed_packs(
    state: State<'_, AppState>,
) -> Result<Vec<StarDictPackRecord>, AppError> {
    crate::commands::stardict_cmd::stardict_list_installed_packs_lan_core(&state).await
}

#[tauri::command]
pub async fn stardict_install_pack(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<StarDictPackRecord, AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    let vault_root = state.vault_root.clone();
    stardict::install_catalog_pack(pool, vault_root, &pack_id).await
}

#[tauri::command]
pub async fn stardict_import_local_pack(
    state: State<'_, AppState>,
    source_path: String,
    lang_code: String,
    target_lang_code: String,
) -> Result<StarDictPackRecord, AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    let vault_root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || {
        stardict::import_local_pack(&pool, &vault_root, &source_path, &lang_code, &target_lang_code)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict import failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_scan_system_packs(
    state: State<'_, AppState>,
) -> Result<Vec<StarDictPackRecord>, AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    tokio::task::spawn_blocking(move || stardict::scan_system_packs(&pool))
        .await
        .map_err(|e| AppError::ExternalTool(format!("StarDict system scan failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_toggle_pack(
    state: State<'_, AppState>,
    pack_id: String,
    enabled: bool,
    proofread_enabled: bool,
) -> Result<(), AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    tokio::task::spawn_blocking(move || {
        stardict::toggle_pack(&pool, &pack_id, enabled, proofread_enabled)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict toggle failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_remove_pack(
    state: State<'_, AppState>,
    pack_id: String,
) -> Result<(), AppError> {
    let pool = state.with_pool(|p| Ok(p.clone()))?;
    let vault_root = state.vault_root.clone();
    tokio::task::spawn_blocking(move || stardict::remove_pack(&pool, &vault_root, &pack_id))
        .await
        .map_err(|e| AppError::ExternalTool(format!("StarDict remove failed: {e}")))?
}

pub(crate) async fn stardict_lookup_word_lan_core(state: &AppState, query: String, lang_code: Option<String>, limit: Option<u32>) -> Result<Vec<StarDictLookupEntry>, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    let Some(pool) = pool_opt else {
        return Ok(Vec::new());
    };
    tokio::task::spawn_blocking(move || {
        stardict::lookup_word(&pool, &query, lang_code.as_deref(), limit)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict lookup failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_lookup_word(
    state: State<'_, AppState>,
    query: String,
    lang_code: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<StarDictLookupEntry>, AppError> {
    crate::commands::stardict_cmd::stardict_lookup_word_lan_core(&state, query, lang_code, limit).await
}

pub(crate) async fn stardict_suggest_headwords_lan_core(state: &AppState, prefix: String, lang_code: Option<String>, limit: Option<u32>) -> Result<Vec<StarDictSuggestion>, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    let Some(pool) = pool_opt else {
        return Ok(Vec::new());
    };
    tokio::task::spawn_blocking(move || {
        stardict::suggest_headwords(&pool, &prefix, lang_code.as_deref(), limit)
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("StarDict suggest failed: {e}")))?
}

#[tauri::command]
pub async fn stardict_suggest_headwords(
    state: State<'_, AppState>,
    prefix: String,
    lang_code: Option<String>,
    limit: Option<u32>,
) -> Result<Vec<StarDictSuggestion>, AppError> {
    crate::commands::stardict_cmd::stardict_suggest_headwords_lan_core(&state, prefix, lang_code, limit).await
}
