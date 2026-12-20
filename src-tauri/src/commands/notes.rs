use tauri::{AppHandle, State};

use crate::db::{notes as db_notes, settings as db_settings};
use crate::error::AppResult;
use crate::models::{
    CreateNoteInput, DistinctFilters, Note, NoteSearchFilter, NoteWithWindowState, UpdateNoteInput,
};
use crate::windowing;
use crate::AppState;

#[tauri::command]
pub fn list_notes(
    state: State<'_, AppState>,
    filter: Option<NoteSearchFilter>,
) -> AppResult<Vec<NoteWithWindowState>> {
    db_notes::list_notes(&state.db, &filter.unwrap_or_default())
}

#[tauri::command]
pub fn get_note(state: State<'_, AppState>, note_id: String) -> AppResult<Note> {
    db_notes::get_note(&state.db, &note_id)
}

pub fn enrich_create_input_with_program(
    state: &AppState,
    mut input: CreateNoteInput,
) -> CreateNoteInput {
    if input.app_exe.is_some() {
        return input;
    }
    let cfg = db_settings::get_settings(&state.db).unwrap_or_default();
    if !cfg.auto_categorize_program {
        return input;
    }
    if let Some(prog) = state.tracker.last_program() {
        input.app_exe = Some(prog.exe);
        input.app_friendly_name = Some(prog.friendly_name);
        input.app_window_title = Some(prog.window_title);
        if input.auto_surface.is_none() {
            input.auto_surface = Some(cfg.context_auto_surface);
        }
    }
    input
}

#[tauri::command]
pub async fn create_note(
    app: AppHandle,
    state: State<'_, AppState>,
    input: Option<CreateNoteInput>,
    open_window: Option<bool>,
) -> AppResult<Note> {
    let enriched = enrich_create_input_with_program(&state, input.unwrap_or_default());
    let note = db_notes::create_note(&state.db, enriched)?;
    if open_window.unwrap_or(true) {
        let _ = windowing::open_note_window(&app, &note.id);
    }
    windowing::emit_notes_changed(&app, "created", Some(&note.id));
    state.auto_sync.trigger();
    Ok(note)
}

#[tauri::command]
pub fn update_note(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    patch: UpdateNoteInput,
) -> AppResult<Note> {
    let updated = db_notes::update_note(&state.db, &note_id, patch)?;
    windowing::update_note_window_title(&app, &updated.id, &updated.title);
    windowing::update_note_window_background(&app, &updated.id, &updated.color_hex);
    windowing::emit_notes_changed(&app, "updated", Some(&updated.id));
    state.auto_sync.trigger();
    Ok(updated)
}

#[tauri::command]
pub async fn delete_note(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
) -> AppResult<()> {
    let _ = windowing::close_note_window(&app, &note_id);
    db_notes::soft_delete_note(&state.db, &note_id)?;
    windowing::emit_notes_changed(&app, "deleted", Some(&note_id));
    state.auto_sync.trigger();
    Ok(())
}

#[tauri::command]
pub fn restore_note(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
) -> AppResult<Note> {
    let restored = db_notes::restore_note(&state.db, &note_id)?;
    windowing::emit_notes_changed(&app, "updated", Some(&restored.id));
    state.auto_sync.trigger();
    Ok(restored)
}

#[tauri::command]
pub async fn duplicate_note(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    open_window: Option<bool>,
) -> AppResult<Note> {
    let copy = db_notes::duplicate_note(&state.db, &note_id)?;
    if open_window.unwrap_or(true) {
        let _ = windowing::open_note_window(&app, &copy.id);
    }
    windowing::emit_notes_changed(&app, "created", Some(&copy.id));
    state.auto_sync.trigger();
    Ok(copy)
}

#[tauri::command]
pub fn list_distinct_filters(state: State<'_, AppState>) -> AppResult<DistinctFilters> {
    db_notes::list_distinct_filters(&state.db)
}

#[tauri::command]
pub fn flatten_note_to_plain_text(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
) -> AppResult<Note> {
    let flattened = db_notes::flatten_note_to_plain_text(&state.db, &note_id)?;
    windowing::emit_notes_changed(&app, "updated", Some(&flattened.id));
    state.auto_sync.trigger();
    Ok(flattened)
}
