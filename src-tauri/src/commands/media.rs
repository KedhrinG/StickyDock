use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use tauri::State;

use crate::db::media as db_media;
use crate::error::{AppError, AppResult};
use crate::fonts;
use crate::media;
use crate::models::MediaAsset;
use crate::AppState;

#[tauri::command]
pub fn list_system_fonts() -> Vec<String> {
    fonts::list_system_fonts()
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn store_media_asset(
    state: State<'_, AppState>,
    note_id: Option<String>,
    data_base64: String,
    ext: String,
    mime_type: String,
    width: Option<i64>,
    height: Option<i64>,
    poster_sha256: Option<String>,
) -> AppResult<MediaAsset> {
    let bytes = B64
        .decode(data_base64.trim())
        .map_err(|e| AppError::InvalidInput(format!("Invalid media base64: {e}")))?;

    let asset = media::save_media_asset(
        &state.media_dir,
        &state.db,
        &state.vault,
        note_id.as_deref(),
        &bytes,
        &ext,
        &mime_type,
        width,
        height,
        poster_sha256,
    )?;
    state.auto_sync.trigger();
    Ok(asset)
}

#[tauri::command]
pub fn sync_note_media(
    state: State<'_, AppState>,
    note_id: String,
    hashes: Vec<String>,
) -> AppResult<()> {
    db_media::sync_note_media_links(&state.db, &note_id, &hashes)?;
    state.auto_sync.trigger();
    Ok(())
}
