use tauri::{AppHandle, State};

use crate::db::window_state;
use crate::error::AppResult;
use crate::models::{LocalWindowState, ZLayer};
use crate::windowing;
use crate::AppState;

#[tauri::command]
pub async fn open_note_window(app: AppHandle, note_id: String) -> AppResult<LocalWindowState> {
    windowing::open_note_window(&app, &note_id)
}

#[tauri::command]
pub async fn close_note_window(app: AppHandle, note_id: String) -> AppResult<()> {
    windowing::close_note_window(&app, &note_id)
}

#[tauri::command]
pub async fn toggle_roll_up(app: AppHandle, note_id: String) -> AppResult<LocalWindowState> {
    windowing::toggle_roll_up(&app, &note_id)
}

#[tauri::command]
pub async fn set_note_z_layer(
    app: AppHandle,
    note_id: String,
    layer: ZLayer,
) -> AppResult<LocalWindowState> {
    windowing::set_note_z_layer(&app, &note_id, layer)
}

#[tauri::command]
pub fn get_note_window_state(
    state: State<'_, AppState>,
    note_id: String,
) -> AppResult<Option<LocalWindowState>> {
    window_state::get_window_state(&state.db, &note_id)
}

#[tauri::command]
pub async fn snap_note_window(app: AppHandle, note_id: String) -> AppResult<LocalWindowState> {
    windowing::snap_note_window(&app, &note_id)
}

#[tauri::command]
pub async fn toggle_dock(app: AppHandle) -> AppResult<()> {
    windowing::toggle_dock(&app)
}

#[tauri::command]
pub async fn open_dock_window(app: AppHandle) -> AppResult<()> {
    windowing::show_dock_window(&app)
}

#[tauri::command]
pub async fn toggle_tray_popup(app: AppHandle) -> AppResult<()> {
    windowing::toggle_tray_popup(&app, None)
}

#[tauri::command]
pub async fn toggle_all_notes(app: AppHandle) -> AppResult<bool> {
    windowing::show_hide_all_notes(&app)
}

#[tauri::command]
pub async fn lock_vault_now(app: AppHandle) -> AppResult<()> {
    windowing::lock_vault_ui(&app)
}

#[tauri::command]
pub async fn reset_note_position(app: AppHandle, note_id: String) -> AppResult<LocalWindowState> {
    windowing::reset_note_position(&app, &note_id)
}

#[tauri::command]
pub async fn reset_all_note_positions(app: AppHandle) -> AppResult<usize> {
    windowing::reset_all_note_positions(&app)
}
