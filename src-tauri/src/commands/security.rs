use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{AppError, AppResult};
use crate::security::{EnableVaultResult, VaultStatus};
use crate::{windowing, AppState};

fn dock_hwnd(app: &AppHandle) -> AppResult<isize> {
    #[cfg(target_os = "windows")]
    {
        if let Some(dock) = app.get_webview_window(windowing::DOCK_LABEL) {
            if let Ok(hwnd) = dock.hwnd() {
                return Ok(hwnd.0 as isize);
            }
        }
        Ok(0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        Ok(0)
    }
}

fn post_unlock_restore(app: &AppHandle) {
    let st = app.state::<AppState>();
    if let Ok(cfg) = crate::db::settings::get_settings(&st.db) {
        st.tracker.sync_settings(&cfg);
    }
    st.notes_hidden.store(false, Ordering::SeqCst);
    windowing::restore_open_notes(app);
    let _ = app.emit("vault:unlocked", ());
    windowing::emit_notes_changed(app, "unlocked", None);
}

#[tauri::command]
pub fn get_vault_status(state: State<'_, AppState>) -> VaultStatus {
    state.vault.status()
}

#[tauri::command]
pub async fn enable_vault_encryption(
    app: AppHandle,
    password: String,
) -> AppResult<EnableVaultResult> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let res = st.vault.enable_encryption(&st.db, &password)?;
        let _ = app.emit("vault:status_changed", res.status.clone());
        Ok(res)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub async fn unlock_vault_password(
    app: AppHandle,
    password: String,
) -> AppResult<VaultStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st.vault.unlock_with_password(&st.db, &password)?;
        post_unlock_restore(&app);
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub async fn unlock_vault_passkey(app: AppHandle) -> AppResult<VaultStatus> {
    let hwnd = dock_hwnd(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st.vault.unlock_with_passkey(&st.db, hwnd)?;
        post_unlock_restore(&app);
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub async fn unlock_vault_recovery_phrase(
    app: AppHandle,
    phrase: String,
    new_password: String,
) -> AppResult<VaultStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st
            .vault
            .unlock_with_recovery_phrase(&st.db, &phrase, &new_password)?;
        post_unlock_restore(&app);
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub async fn change_master_password(
    app: AppHandle,
    current_password: String,
    new_password: String,
) -> AppResult<VaultStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st
            .vault
            .change_master_password(&current_password, &new_password)?;
        let _ = app.emit("vault:status_changed", status.clone());
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub async fn enroll_passkey(app: AppHandle) -> AppResult<VaultStatus> {
    let hwnd = dock_hwnd(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st.vault.enroll_passkey(hwnd)?;
        let _ = app.emit("vault:status_changed", status.clone());
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}

#[tauri::command]
pub fn remove_passkey(app: AppHandle, state: State<'_, AppState>) -> AppResult<VaultStatus> {
    let status = state.vault.remove_passkey()?;
    let _ = app.emit("vault:status_changed", status.clone());
    Ok(status)
}

#[tauri::command]
pub async fn disable_vault_encryption(
    app: AppHandle,
    password: String,
) -> AppResult<VaultStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.state::<AppState>();
        let status = st.vault.disable_encryption(&st.db, &password)?;
        let _ = app.emit("vault:status_changed", status.clone());
        Ok(status)
    })
    .await
    .map_err(|e| AppError::Platform(e.to_string()))?
}
