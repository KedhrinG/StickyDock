use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::db::{notes, settings};
use crate::models::{CreateNoteInput, HotkeyConfig};
use crate::windowing;
use crate::AppState;

fn register_one<F>(app: &AppHandle, shortcut_str: &str, handler: F)
where
    F: Fn(&AppHandle) + Send + Sync + 'static,
{
    let trimmed = shortcut_str.trim();
    if trimmed.is_empty() {
        return;
    }
    let gs = app.global_shortcut();
    if let Err(err) = gs.on_shortcut(trimmed, move |app_handle, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            handler(app_handle);
        }
    }) {
        eprintln!("[StickyDock] Could not register hotkey '{trimmed}': {err}");
    }
}

pub fn register_hotkeys(app: &AppHandle, config: &HotkeyConfig) {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    register_one(app, &config.new_note, |app_handle| {
        let st = app_handle.state::<AppState>();
        if !st.db.is_open() {
            if let Some(dock) = app_handle.get_webview_window(windowing::DOCK_LABEL) {
                let _ = dock.show();
                let _ = dock.set_focus();
            }
            return;
        }
        let enriched = crate::commands::notes::enrich_create_input_with_program(
            &st,
            CreateNoteInput::default(),
        );
        if let Ok(note) = notes::create_note(&st.db, enriched) {
            let _ = windowing::open_note_window(app_handle, &note.id);
            windowing::emit_notes_changed(app_handle, "created", Some(&note.id));
        }
    });

    register_one(app, &config.toggle_dock, |app_handle| {
        let _ = windowing::toggle_dock(app_handle);
    });

    register_one(app, &config.toggle_all_notes, |app_handle| {
        let _ = windowing::show_hide_all_notes(app_handle);
    });

    register_one(app, &config.toggle_lightweight, |app_handle| {
        let st = app_handle.state::<AppState>();
        if !st.db.is_open() {
            return;
        }
        if let Ok(mut cfg) = settings::get_settings(&st.db) {
            cfg.global_lightweight_mode = !cfg.global_lightweight_mode;
            if settings::save_settings(&st.db, &cfg).is_ok() {
                let _ = app_handle.emit("settings:changed", cfg);
            }
        }
    });

    register_one(app, &config.lock_vault, |app_handle| {
        let _ = windowing::lock_vault_ui(app_handle);
    });
}
