use crate::domain::indic_ime::{IndicCandidate, IndicLanguageInfo};
use crate::domain::ncert::NcertBookPayload;
use crate::engines::indic_ime;
use crate::engines::indic_proofread::{
    self, ProofreadPageRequest, ProofreadPageResult, ProofreadTextResult,
};
use crate::error::AppError;
use crate::state::AppState;
use crate::storage::repo::{get_json, JsonDocument, Table};
use std::path::PathBuf;
use tauri::State;

pub(crate) async fn indic_list_languages_lan_core(state: &AppState) -> Result<Vec<IndicLanguageInfo>, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || indic_ime::list_languages(pool_opt.as_ref()))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Indic language list failed: {e}")))?
}

#[tauri::command]
pub async fn indic_list_languages(
    state: State<'_, AppState>,
) -> Result<Vec<IndicLanguageInfo>, AppError> {
    crate::commands::indic_ime_cmd::indic_list_languages_lan_core(&state).await
}

pub(crate) async fn indic_transliterate_lan_core(state: &AppState, lang_code: String, input: String, limit: Option<u32>) -> Result<Vec<IndicCandidate>, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || match pool_opt {
        Some(pool) => indic_ime::transliterate(&pool, &lang_code, &input, limit),
        None => {
            let cap = limit.unwrap_or(9).clamp(1, 20) as usize;
            let algo = indic_ime::transliterate_pure(&lang_code, &input, cap);
            Ok(indic_ime::candidate_ranker::rank_candidates(Vec::new(), algo, cap))
        }
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Indic transliteration failed: {e}")))?
}

#[tauri::command]
pub async fn indic_transliterate(
    state: State<'_, AppState>,
    lang_code: String,
    input: String,
    limit: Option<u32>,
) -> Result<Vec<IndicCandidate>, AppError> {
    crate::commands::indic_ime_cmd::indic_transliterate_lan_core(&state, lang_code, input, limit).await
}

pub(crate) async fn indic_reverse_transliterate_lan_core(lang_code: String, indic_text: String) -> Result<String, AppError> {
    indic_ime::reverse_transliterate(&lang_code, &indic_text)
}

#[tauri::command]
pub async fn indic_reverse_transliterate(
    lang_code: String,
    indic_text: String,
) -> Result<String, AppError> {
    crate::commands::indic_ime_cmd::indic_reverse_transliterate_lan_core(lang_code, indic_text).await
}

pub(crate) async fn indic_learn_word_lan_core(state: &AppState, lang_code: String, roman_key: String, indic_word: String) -> Result<(), AppError> {
    let res = state.with_pool(|pool| indic_ime::learn_word(pool, &lang_code, &roman_key, &indic_word, "user"));
    if res.is_ok() {
        indic_proofread::invalidate_lexicon_cache(Some(&lang_code));
    }
    res
}

#[tauri::command]
pub async fn indic_learn_word(
    state: State<'_, AppState>,
    lang_code: String,
    roman_key: String,
    indic_word: String,
) -> Result<(), AppError> {
    crate::commands::indic_ime_cmd::indic_learn_word_lan_core(&state, lang_code, roman_key, indic_word).await
}

pub(crate) async fn indic_unlearn_word_lan_core(state: &AppState, lang_code: String, indic_word: String) -> Result<(), AppError> {
    let res = state.with_pool(|pool| indic_ime::unlearn_word(pool, &lang_code, &indic_word));
    if res.is_ok() {
        indic_proofread::invalidate_lexicon_cache(Some(&lang_code));
    }
    res
}

#[tauri::command]
pub async fn indic_unlearn_word(
    state: State<'_, AppState>,
    lang_code: String,
    indic_word: String,
) -> Result<(), AppError> {
    crate::commands::indic_ime_cmd::indic_unlearn_word_lan_core(&state, lang_code, indic_word).await
}

pub(crate) async fn indic_recent_learned_lan_core(state: &AppState, lang_code: String, page: u32, page_size: u32) -> Result<Vec<IndicCandidate>, AppError> {
    state.with_pool(|pool| indic_ime::recent_learned(pool, &lang_code, page, page_size))
}

#[tauri::command]
pub async fn indic_recent_learned(
    state: State<'_, AppState>,
    lang_code: String,
    page: u32,
    page_size: u32,
) -> Result<Vec<IndicCandidate>, AppError> {
    crate::commands::indic_ime_cmd::indic_recent_learned_lan_core(&state, lang_code, page, page_size).await
}

pub(crate) async fn indic_train_from_ncert_book_lan_core(state: &AppState, lang_code: String, book_id: String) -> Result<u64, AppError> {
    let book: JsonDocument<NcertBookPayload> = state.with_pool(|pool| {
        get_json(pool, Table::NcertBooks, &book_id)?
            .ok_or_else(|| AppError::NotFound("NCERT book not found".into()))
    })?;
    let mut corpus = String::new();
    corpus.push_str(&book.payload.book_title);
    corpus.push(' ');
    for ch in &book.payload.chapters {
        corpus.push_str(&ch.title);
        corpus.push(' ');
    }
    for h in &book.payload.highlights {
        corpus.push_str(&h.text);
        corpus.push(' ');
    }
    for n in &book.payload.annotations {
        corpus.push_str(&n.note_text);
        corpus.push(' ');
    }
    let count = state.with_pool(|pool| indic_ime::train_from_text(pool, &lang_code, &corpus))?;
    indic_proofread::invalidate_lexicon_cache(Some(&lang_code));
    Ok(count)
}

#[tauri::command]
pub async fn indic_train_from_ncert_book(
    state: State<'_, AppState>,
    lang_code: String,
    book_id: String,
) -> Result<u64, AppError> {
    crate::commands::indic_ime_cmd::indic_train_from_ncert_book_lan_core(&state, lang_code, book_id).await
}

#[tauri::command]
pub async fn indic_export_glossary(
    state: State<'_, AppState>,
    lang_code: String,
    dest_path: String,
) -> Result<u64, AppError> {
    let p = PathBuf::from(dest_path);
    state.with_pool(|pool| indic_ime::export_glossary(pool, &lang_code, &p))
}

#[tauri::command]
pub async fn indic_import_glossary(
    state: State<'_, AppState>,
    lang_code: String,
    source_path: String,
) -> Result<u64, AppError> {
    let p = PathBuf::from(source_path);
    let count = state.with_pool(|pool| indic_ime::import_glossary(pool, &lang_code, &p))?;
    indic_proofread::invalidate_lexicon_cache(Some(&lang_code));
    Ok(count)
}

pub(crate) async fn proofread_indic_page_layout_lan_core(state: &AppState, req: ProofreadPageRequest) -> Result<ProofreadPageResult, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || Ok(indic_proofread::proofread_page_layout(pool_opt.as_ref(), &req)))
        .await
        .map_err(|e| AppError::ExternalTool(format!("Indic page proofreading failed: {e}")))?
}

#[tauri::command]
pub async fn proofread_indic_page_layout(
    state: State<'_, AppState>,
    req: ProofreadPageRequest,
) -> Result<ProofreadPageResult, AppError> {
    crate::commands::indic_ime_cmd::proofread_indic_page_layout_lan_core(&state, req).await
}

pub(crate) async fn proofread_indic_text_lan_core(state: &AppState, lang_code: Option<String>, text: String) -> Result<ProofreadTextResult, AppError> {
    let pool_opt = state.pool.lock().ok().and_then(|g| g.clone());
    tokio::task::spawn_blocking(move || {
        Ok(indic_proofread::proofread_plain_text(
            pool_opt.as_ref(),
            lang_code.as_deref(),
            &text,
        ))
    })
    .await
    .map_err(|e| AppError::ExternalTool(format!("Indic text proofreading failed: {e}")))?
}

#[tauri::command]
pub async fn proofread_indic_text(
    state: State<'_, AppState>,
    lang_code: Option<String>,
    text: String,
) -> Result<ProofreadTextResult, AppError> {
    crate::commands::indic_ime_cmd::proofread_indic_text_lan_core(&state, lang_code, text).await
}

pub(crate) async fn save_indic_proofread_override_lan_core(state: &AppState, lang_code: String, surface_form: String, resolved_form: String, action: String) -> Result<(), AppError> {
    state.with_pool(|pool| {
        indic_proofread::save_override(pool, &lang_code, &surface_form, &resolved_form, &action)
    })
}

#[tauri::command]
pub async fn save_indic_proofread_override(
    state: State<'_, AppState>,
    lang_code: String,
    surface_form: String,
    resolved_form: String,
    action: String,
) -> Result<(), AppError> {
    crate::commands::indic_ime_cmd::save_indic_proofread_override_lan_core(&state, lang_code, surface_form, resolved_form, action).await
}

pub(crate) async fn translate_text_sarvam_lan_core(state: &AppState, req: crate::engines::sarvam_translate::SarvamTranslateRequest) -> Result<crate::engines::sarvam_translate::SarvamTranslateResponse, AppError> {
    let api_key = match req
        .api_key_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(k) => k.to_string(),
        None => state.with_pool(crate::engines::sarvam_translate::load_stored_sarvam_key)?,
    };
    crate::engines::sarvam_translate::translate_with_sarvam(&api_key, &req).await
}

#[tauri::command]
pub async fn translate_text_sarvam(
    state: State<'_, AppState>,
    req: crate::engines::sarvam_translate::SarvamTranslateRequest,
) -> Result<crate::engines::sarvam_translate::SarvamTranslateResponse, AppError> {
    crate::commands::indic_ime_cmd::translate_text_sarvam_lan_core(&state, req).await
}
