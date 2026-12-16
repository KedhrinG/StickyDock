use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

use crate::db::{notes, settings};
use crate::error::{AppError, AppResult};
use crate::models::CreateNoteInput;
use crate::windowing;
use crate::AppState;

pub fn setup_tray(app: &AppHandle) -> AppResult<()> {
    let new_note = MenuItem::with_id(app, "new_note", "New Sticky Note (Ctrl+Alt+N)", true, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    let toggle_dock = MenuItem::with_id(app, "toggle_dock", "Toggle Dock Mode (Ctrl+Alt+D)", true, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    let toggle_all = MenuItem::with_id(app, "toggle_all", "Show / Hide All Notes (Ctrl+Alt+H)", true, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    let toggle_lightweight = MenuItem::with_id(
        app,
        "toggle_lightweight",
        "Toggle Super Lightweight Mode (Ctrl+Alt+L)",
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::Window(e.to_string()))?;
    let sep1 = PredefinedMenuItem::separator(app).map_err(|e| AppError::Window(e.to_string()))?;
    let lock_vault = MenuItem::with_id(app, "lock_vault", "Lock Vault (Ctrl+Alt+Shift+L)", true, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;
    let sep2 = PredefinedMenuItem::separator(app).map_err(|e| AppError::Window(e.to_string()))?;
    let quit = MenuItem::with_id(app, "quit", "Quit StickyDock", true, None::<&str>)
        .map_err(|e| AppError::Window(e.to_string()))?;

    let menu = Menu::with_items(
        app,
        &[
            &new_note,
            &toggle_dock,
            &toggle_all,
            &toggle_lightweight,
            &sep1,
            &lock_vault,
            &sep2,
            &quit,
        ],
    )
    .map_err(|e| AppError::Window(e.to_string()))?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("StickyDock")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "new_note" => {
                let st = app.state::<AppState>();
                if !st.db.is_open() {
                    if let Some(dock) = app.get_webview_window(windowing::DOCK_LABEL) {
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
                    let _ = windowing::open_note_window(app, &note.id);
                    windowing::emit_notes_changed(app, "created", Some(&note.id));
                }
            }
            "toggle_dock" => {
                let _ = windowing::toggle_dock(app);
            }
            "toggle_all" => {
                let _ = windowing::show_hide_all_notes(app);
            }
            "toggle_lightweight" => {
                let st = app.state::<AppState>();
                if !st.db.is_open() {
                    return;
                }
                if let Ok(mut cfg) = settings::get_settings(&st.db) {
                    cfg.global_lightweight_mode = !cfg.global_lightweight_mode;
                    if settings::save_settings(&st.db, &cfg).is_ok() {
                        let _ = app.emit("settings:changed", cfg);
                    }
                }
            }
            "lock_vault" => {
                let _ = windowing::lock_vault_ui(app);
            }
            "quit" => {
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                let _ = windowing::toggle_tray_popup(
                    tray.app_handle(),
                    Some((position.x, position.y)),
                );
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder
        .build(app)
        .map_err(|e| AppError::Window(e.to_string()))?;
    Ok(())
}
