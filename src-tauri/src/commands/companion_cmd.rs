//! Tauri commands for optional 1-click download of DeckCraft CLI and WordCraft CLI
//! from their official GitHub releases (Setup Wizard & Settings).

use crate::engines::companion_installer::{
    get_companion_engines_status as get_status_core, install_companion_engine as install_core,
    CompanionEngineId, CompanionEnginesStatus,
};
use crate::error::AppError;
use serde_json::json;
use tauri::Emitter;

#[tauri::command]
pub fn get_companion_engines_status() -> CompanionEnginesStatus {
    get_status_core()
}

#[tauri::command]
pub async fn install_companion_engine(
    app: tauri::AppHandle,
    engine: CompanionEngineId,
) -> Result<CompanionEnginesStatus, AppError> {
    let engine_key = engine.binary_stem().to_string();
    install_core(engine, |stage, message, percent| {
        let _ = app.emit(
            "companion-engine:progress",
            json!({
                "engine": engine_key,
                "stage": stage,
                "message": message,
                "percent": percent,
            }),
        );
    })
    .await
}
