use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{notes, now_unix_secs, settings as db_settings, sync_queue};
use crate::error::{AppError, AppResult};
use crate::hotkeys;
use crate::media;
use crate::models::{
    ActiveProgramInfo, AppSettings, CustomTexture, SaveThemePresetInput, SystemStatus, ThemePreset,
};
use crate::AppState;

pub fn apply_window_theme(app: &AppHandle, app_theme: &str) {
    let target = match app_theme.trim() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    };
    for label in [crate::windowing::DOCK_LABEL, crate::windowing::TRAY_POPUP_LABEL] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = win.set_theme(target);
        }
    }
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    db_settings::get_settings(&state.db)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> AppResult<AppSettings> {
    db_settings::save_settings(&state.db, &settings)?;
    hotkeys::register_hotkeys(&app, &settings.hotkeys);
    state.vault.notify_idle_config(settings.auto_lock_minutes);
    state.tracker.sync_settings(&settings);
    apply_window_theme(&app, &settings.app_theme);
    for (label, win) in app.webview_windows() {
        if label.starts_with("note-") {
            let _ = win.set_skip_taskbar(!settings.show_notes_in_taskbar);
        }
    }
    let _ = app.emit("settings:changed", settings.clone());
    Ok(settings)
}

#[tauri::command]
pub fn set_auto_lock_minutes(
    app: AppHandle,
    state: State<'_, AppState>,
    minutes: u32,
) -> AppResult<AppSettings> {
    let mut cfg = db_settings::get_settings(&state.db)?;
    cfg.auto_lock_minutes = minutes;
    db_settings::save_settings(&state.db, &cfg)?;
    state.vault.notify_idle_config(minutes);
    let _ = app.emit("settings:changed", cfg.clone());
    Ok(cfg)
}

#[cfg(target_os = "windows")]
mod startup_imp {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APP_VAL: &str = "StickyDock";

    fn wide_z(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_enabled() -> bool {
        let subkey = wide_z(RUN_KEY);
        let val_name = wide_z(APP_VAL);
        let mut hkey = HKEY::default();
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_READ, &mut hkey) };
        if rc != ERROR_SUCCESS {
            return false;
        }
        let q = unsafe {
            RegQueryValueExW(
                hkey,
                PCWSTR(val_name.as_ptr()),
                None,
                None,
                None,
                None,
            )
        };
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        q == ERROR_SUCCESS
    }

    pub fn set_enabled(enabled: bool) -> AppResult<bool> {
        let subkey = wide_z(RUN_KEY);
        let val_name = wide_z(APP_VAL);
        let mut hkey = HKEY::default();
        let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_WRITE, &mut hkey) };
        if rc != ERROR_SUCCESS {
            return Err(AppError::Platform(format!(
                "Unable to open Windows Run registry key (code {})",
                rc.0
            )));
        }

        let res = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| AppError::Platform(format!("Cannot locate StickyDock.exe: {e}")))?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            let wcmd = wide_z(&cmd);
            let bytes = unsafe {
                std::slice::from_raw_parts(wcmd.as_ptr().cast::<u8>(), wcmd.len() * 2)
            };
            unsafe { RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)) }
        } else {
            let del = unsafe { RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr())) };
            if del == ERROR_SUCCESS || del.0 == 2 {
                ERROR_SUCCESS
            } else {
                del
            }
        };

        unsafe {
            let _ = RegCloseKey(hkey);
        }

        if res != ERROR_SUCCESS {
            return Err(AppError::Platform(format!(
                "Failed updating Windows startup entry (code {})",
                res.0
            )));
        }
        Ok(enabled)
    }
}

#[cfg(not(target_os = "windows"))]
mod startup_imp {
    use super::*;
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set_enabled(_enabled: bool) -> AppResult<bool> {
        Ok(false)
    }
}

#[tauri::command]
pub fn get_launch_on_startup() -> bool {
    startup_imp::is_enabled()
}

#[tauri::command]
pub fn set_launch_on_startup(enabled: bool) -> AppResult<bool> {
    startup_imp::set_enabled(enabled)
}

#[tauri::command]
pub fn open_external_url(url: String) -> AppResult<()> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        return Err(AppError::InvalidInput(
            "Only http:// or https:// URLs can be opened externally".to_string(),
        ));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| AppError::Platform(format!("Failed to open browser: {e}")))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(AppError::Platform(format!(
            "External browser launch unsupported on this OS for {trimmed}"
        )))
    }
}

#[tauri::command]
pub fn get_last_active_program(state: State<'_, AppState>) -> Option<ActiveProgramInfo> {
    state.tracker.last_program()
}

#[tauri::command]
pub fn list_theme_presets(state: State<'_, AppState>) -> AppResult<Vec<ThemePreset>> {
    db_settings::list_theme_presets(&state.db)
}

#[tauri::command]
pub fn save_theme_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    input: SaveThemePresetInput,
) -> AppResult<ThemePreset> {
    let preset = db_settings::save_theme_preset(&state.db, input)?;
    let _ = app.emit("presets:changed", ());
    Ok(preset)
}

#[tauri::command]
pub fn delete_theme_preset(
    app: AppHandle,
    state: State<'_, AppState>,
    preset_id: String,
) -> AppResult<()> {
    db_settings::delete_theme_preset(&state.db, &preset_id)?;
    let _ = app.emit("presets:changed", ());
    Ok(())
}

#[tauri::command]
pub fn export_theme_pack(
    state: State<'_, AppState>,
    include_builtin: Option<bool>,
) -> AppResult<String> {
    db_settings::export_theme_pack(&state.db, include_builtin.unwrap_or(false))
}

#[tauri::command]
pub fn import_theme_pack(
    app: AppHandle,
    state: State<'_, AppState>,
    pack_json: String,
) -> AppResult<Vec<ThemePreset>> {
    let imported = db_settings::import_theme_pack(&state.db, &pack_json)?;
    let _ = app.emit("presets:changed", ());
    Ok(imported)
}

#[tauri::command]
pub fn list_custom_textures(state: State<'_, AppState>) -> AppResult<Vec<CustomTexture>> {
    db_settings::list_custom_textures(&state.db)
}

#[tauri::command]
pub fn import_custom_texture(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    data_base64: String,
    ext: String,
    mime_type: String,
) -> AppResult<CustomTexture> {
    let clean_name = name.trim().to_string();
    if clean_name.is_empty() {
        return Err(AppError::InvalidInput(
            "Texture name cannot be empty".to_string(),
        ));
    }
    let bytes = B64
        .decode(data_base64.trim())
        .map_err(|e| AppError::InvalidInput(format!("Invalid texture base64: {e}")))?;

    let asset = media::save_media_asset(
        &state.media_dir,
        &state.db,
        &state.vault,
        None,
        &bytes,
        &ext,
        &mime_type,
        None,
        None,
        None,
    )?;

    let tex = CustomTexture {
        id: format!("custom-{}", uuid::Uuid::new_v4()),
        name: clean_name,
        sha256: asset.sha256,
        ext: asset.ext,
        created_at: now_unix_secs(),
    };

    db_settings::insert_custom_texture(&state.db, &tex)?;
    let _ = app.emit("textures:changed", ());
    Ok(tex)
}

#[tauri::command]
pub fn delete_custom_texture(
    app: AppHandle,
    state: State<'_, AppState>,
    texture_id: String,
) -> AppResult<()> {
    db_settings::delete_custom_texture(&state.db, &texture_id)?;
    let _ = app.emit("textures:changed", ());
    Ok(())
}

#[tauri::command]
pub fn get_system_status(app: AppHandle, state: State<'_, AppState>) -> AppResult<SystemStatus> {
    if !state.db.is_open() {
        return Ok(SystemStatus {
            cipher_version: String::new(),
            journal_mode: "locked".to_string(),
            note_count: 0,
            open_window_count: 0,
            pending_sync_count: 0,
            is_encrypted_vault: state.vault.is_vault_encrypted(),
        });
    }

    let cipher_version = state.db.cipher_version()?;
    let journal_mode = state.db.journal_mode()?;
    let note_count = notes::count_active_notes(&state.db)?;
    let pending_sync_count = sync_queue::pending_count(&state.db)?;
    let open_window_count = app
        .webview_windows()
        .keys()
        .filter(|k| k.starts_with("note-"))
        .count() as i64;

    Ok(SystemStatus {
        cipher_version,
        journal_mode,
        note_count,
        open_window_count,
        pending_sync_count,
        is_encrypted_vault: state.db.is_encrypted(),
    })
}
