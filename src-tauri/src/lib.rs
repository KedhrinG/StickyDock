pub mod commands;
pub mod db;
pub mod error;
pub mod fonts;
pub mod hotkeys;
pub mod media;
pub mod models;
pub mod security;
pub mod sync;
pub mod tracker;
pub mod windowing;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use parking_lot::Mutex;
use tauri::{Manager, RunEvent, WindowEvent};

use crate::db::{settings, Database};
use crate::models::AppSettings;
use crate::security::session_lock::install_session_lock_listener;
use crate::security::VaultManager;
use crate::sync::oauth::GoogleAuthManager;
use crate::sync::AutoSyncController;
use crate::tracker::ProgramTracker;

pub struct AppState {
    pub db: Database,
    pub vault: VaultManager,
    pub tracker: ProgramTracker,
    pub google_auth: GoogleAuthManager,
    pub auto_sync: Arc<AutoSyncController>,
    pub active_edit_notes: Mutex<HashSet<String>>,
    pub media_dir: PathBuf,
    pub notes_hidden: AtomicBool,
    pub locking_in_progress: AtomicBool,
    pub geometry_debounce: Mutex<HashMap<String, Instant>>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    windowing::win32::set_process_app_user_model_id();
    if windowing::win32::try_forward_to_existing_instance() {
        std::process::exit(0);
    }
    windowing::win32::attach_parent_console_in_debug();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            let action = windowing::parse_launch_action(args.iter().skip(1));
            let handle = app.clone();
            std::thread::spawn(move || {
                let main_handle = handle.clone();
                let _ = handle.run_on_main_thread(move || match action {
                    windowing::LaunchAction::NewNote => {
                        windowing::create_and_open_quick_note(&main_handle);
                    }
                    windowing::LaunchAction::OpenDock => {
                        let _ = windowing::show_dock_window(&main_handle);
                    }
                    windowing::LaunchAction::Minimized => {}
                });
            });
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .register_uri_scheme_protocol("sdmedia", |ctx, request| {
            media::handle_sdmedia_protocol(ctx.app_handle(), request)
        })
        .setup(|app| {
            windowing::win32::allow_single_instance_uipi();

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve StickyDock app data directory");

            let media_dir = app_data_dir.join("media");
            std::fs::create_dir_all(&media_dir)
                .expect("Failed to create StickyDock media directory");

            let vault = VaultManager::init(&app_data_dir)
                .expect("Failed to initialize StickyDock VaultManager");

            let is_encrypted = vault.is_vault_encrypted();
            let db = if is_encrypted {
                Database::new_locked()
            } else {
                Database::open(vault.db_path(), None)
                    .expect("Failed to initialize StickyDock SQLite/SQLCipher database")
            };

            let initial_settings = if db.is_open() {
                settings::get_settings(&db).unwrap_or_default()
            } else {
                AppSettings::default()
            };

            let idle_monitor = vault.idle_monitor();
            let tracker = ProgramTracker::new(&initial_settings);
            let auto_sync = AutoSyncController::new();
            app.manage(AppState {
                db,
                vault,
                tracker,
                google_auth: GoogleAuthManager::new(),
                auto_sync: Arc::clone(&auto_sync),
                active_edit_notes: Mutex::new(HashSet::new()),
                media_dir,
                notes_hidden: AtomicBool::new(is_encrypted),
                locking_in_progress: AtomicBool::new(false),
                geometry_debounce: Mutex::new(HashMap::new()),
            });

            idle_monitor.spawn_worker(app.handle().clone());
            app.state::<AppState>().tracker.start(app.handle().clone());
            auto_sync.spawn_worker(app.handle().clone());
            commands::settings::apply_window_theme(app.handle(), &initial_settings.app_theme);

            let launch_action = windowing::parse_launch_action(std::env::args().skip(1));

            if let Some(dock_win) = app.get_webview_window(windowing::DOCK_LABEL) {
                install_session_lock_listener(&dock_win, app.handle().clone());

                let should_hide_dock = launch_action == windowing::LaunchAction::Minimized
                    || (launch_action == windowing::LaunchAction::NewNote && !is_encrypted);
                if should_hide_dock {
                    let _ = dock_win.hide();
                }

                let app_handle = app.handle().clone();
                let dock_clone = dock_win.clone();
                dock_win.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let st = app_handle.state::<AppState>();
                        let minimize_to_tray = if st.db.is_open() {
                            settings::get_settings(&st.db)
                                .map(|s| s.minimize_to_tray)
                                .unwrap_or(true)
                        } else {
                            true
                        };
                        if minimize_to_tray {
                            api.prevent_close();
                            let _ = dock_clone.hide();
                        }
                    }
                });
            }

            if let Err(err) = windowing::tray::setup_tray(app.handle()) {
                eprintln!("[StickyDock] Tray setup warning: {err}");
            }

            std::thread::spawn(|| {
                if let Err(err) = windowing::win32::register_taskbar_jump_list() {
                    eprintln!("[StickyDock] Jump List setup warning: {err}");
                }
            });

            hotkeys::register_hotkeys(app.handle(), &initial_settings.hotkeys);
            if !is_encrypted {
                windowing::restore_open_notes(app.handle());
                if launch_action == windowing::LaunchAction::NewNote {
                    windowing::create_and_open_quick_note(app.handle());
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::notes::list_notes,
            commands::notes::get_note,
            commands::notes::create_note,
            commands::notes::update_note,
            commands::notes::delete_note,
            commands::notes::restore_note,
            commands::notes::duplicate_note,
            commands::notes::list_distinct_filters,
            commands::notes::flatten_note_to_plain_text,
            commands::media::list_system_fonts,
            commands::media::store_media_asset,
            commands::media::sync_note_media,
            commands::windows::open_note_window,
            commands::windows::close_note_window,
            commands::windows::toggle_roll_up,
            commands::windows::set_note_z_layer,
            commands::windows::get_note_window_state,
            commands::windows::snap_note_window,
            commands::windows::toggle_dock,
            commands::windows::open_dock_window,
            commands::windows::toggle_tray_popup,
            commands::windows::toggle_all_notes,
            commands::windows::lock_vault_now,
            commands::windows::reset_note_position,
            commands::windows::reset_all_note_positions,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::set_auto_lock_minutes,
            commands::settings::get_launch_on_startup,
            commands::settings::set_launch_on_startup,
            commands::settings::open_external_url,
            commands::settings::get_last_active_program,
            commands::settings::list_theme_presets,
            commands::settings::save_theme_preset,
            commands::settings::delete_theme_preset,
            commands::settings::export_theme_pack,
            commands::settings::import_theme_pack,
            commands::settings::list_custom_textures,
            commands::settings::import_custom_texture,
            commands::settings::delete_custom_texture,
            commands::settings::get_system_status,
            commands::security::get_vault_status,
            commands::security::enable_vault_encryption,
            commands::security::unlock_vault_password,
            commands::security::unlock_vault_passkey,
            commands::security::unlock_vault_recovery_phrase,
            commands::security::change_master_password,
            commands::security::enroll_passkey,
            commands::security::remove_passkey,
            commands::security::disable_vault_encryption,
            commands::sync::get_google_auth_status,
            commands::sync::google_sign_in,
            commands::sync::cancel_google_sign_in,
            commands::sync::google_sign_out,
            commands::sync::sync_now,
            commands::sync::set_note_editing_state,
            commands::sync::resolve_note_conflict,
            commands::sync::enable_google_recovery,
            commands::sync::disable_google_recovery,
            commands::sync::recover_vault_via_google,
            commands::sync::mirror_note_to_google_doc,
            commands::sync::set_doc_share_permission,
            commands::sync::pick_local_sync_folder,
            commands::sync::clear_local_sync_folder,
            commands::sync::sync_local_folder_now,
            commands::updater::get_app_version,
            commands::updater::check_for_update,
            commands::updater::download_and_install_update,
            commands::updater::get_updater_token_status,
            commands::updater::set_updater_token,
            commands::updater::clear_updater_token,
        ])
        .build(tauri::generate_context!())
        .expect("error while building StickyDock");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(st) = app_handle.try_state::<AppState>() {
                st.tracker.stop();
                st.db.close();
                st.vault.clear_dek();
                st.vault.idle_monitor().shutdown();
            }
        }
    });
}
