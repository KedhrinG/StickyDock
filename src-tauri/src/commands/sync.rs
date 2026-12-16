use std::path::PathBuf;
use std::sync::atomic::Ordering;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{now_unix_secs, settings as db_settings};
use crate::error::{AppError, AppResult};
use crate::models::{
    AppSettings, ConflictResolution, GoogleAuthStatus, MirrorDocResult, MirrorMode, Note,
    ShareDocResult, ShareRole, SyncReport,
};
use crate::security::envelope::{wrap_dek_for_google_recovery, GoogleRecoverySlot};
use crate::security::VaultStatus;
use crate::sync::{docs, drive, folder, merge, run_pull_before_push_sync};
use crate::{windowing, AppState};

fn resolve_broker_url(state: &AppState) -> Option<String> {
    let cfg = if state.db.is_open() {
        db_settings::get_settings(&state.db).unwrap_or_default()
    } else {
        Default::default()
    };
    let custom = cfg.auth_broker_url.trim().to_string();
    if !custom.is_empty() {
        return Some(custom);
    }
    option_env!("STICKYDOCK_AUTH_BROKER_URL")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub(crate) async fn get_google_access_token_auto(
    state: &AppState,
    client_id_override: Option<String>,
    client_secret_override: Option<String>,
) -> AppResult<String> {
    if let Some(broker_url) = resolve_broker_url(state) {
        return state.google_auth.refresh_via_broker(&broker_url).await;
    }
    let (cid, csec) = resolve_oauth_creds(state, client_id_override, client_secret_override)?;
    state
        .google_auth
        .get_valid_access_token(&cid, csec.as_deref())
        .await
}

fn resolve_oauth_creds(
    state: &AppState,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> AppResult<(String, Option<String>)> {
    let cfg = if state.db.is_open() {
        db_settings::get_settings(&state.db).unwrap_or_default()
    } else {
        Default::default()
    };

    let builtin_id = option_env!("STICKYDOCK_GOOGLE_CLIENT_ID")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let builtin_secret = option_env!("STICKYDOCK_GOOGLE_CLIENT_SECRET")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let slot_creds = state.vault.google_recovery_slot();
    let cid = client_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.google_client_id.trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        })
        .or_else(|| slot_creds.as_ref().and_then(|s| s.oauth_client_id.clone()))
        .or(builtin_id)
        .ok_or_else(|| {
            AppError::InvalidInput(
                "One-time Google setup needed: open \"OAuth Setup\" below to paste your Desktop Client ID, then click Sign in with Google.".to_string(),
            )
        })?;

    let csec = client_secret
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let s = cfg.google_client_secret.trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        })
        .or_else(|| slot_creds.and_then(|s| s.oauth_client_secret))
        .or(builtin_secret);

    Ok((cid, csec))
}

#[tauri::command]
pub fn get_google_auth_status(state: State<'_, AppState>) -> GoogleAuthStatus {
    let has_client_id = if state.db.is_open() {
        db_settings::get_settings(&state.db)
            .map(|s| !s.google_client_id.trim().is_empty())
            .unwrap_or(false)
    } else {
        state
            .vault
            .google_recovery_slot()
            .and_then(|s| s.oauth_client_id)
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    };
    let has_broker = resolve_broker_url(&state).is_some();
    state.google_auth.status(has_client_id, has_broker)
}

#[tauri::command]
pub async fn google_sign_in(
    app: AppHandle,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> AppResult<GoogleAuthStatus> {
    let st = app.state::<AppState>();
    let status = if let Some(broker_url) = resolve_broker_url(&st) {
        st.google_auth.sign_in_via_broker(&broker_url).await?
    } else {
        let (cid, csec) = resolve_oauth_creds(&st, client_id, client_secret)?;

        if st.db.is_open() {
            if let Ok(mut cfg) = db_settings::get_settings(&st.db) {
                if cfg.google_client_id.trim() != cid {
                    cfg.google_client_id = cid.clone();
                    if let Some(ref sec) = csec {
                        cfg.google_client_secret = sec.clone();
                    }
                    let _ = db_settings::save_settings(&st.db, &cfg);
                    let _ = app.emit("settings:changed", cfg);
                }
            }
        }

        st.google_auth.sign_in(&cid, csec.as_deref()).await?
    };

    let _ = app.emit("google_auth:changed", status.clone());
    st.auto_sync.trigger();
    Ok(status)
}

#[tauri::command]
pub fn cancel_google_sign_in(state: State<'_, AppState>) {
    state.google_auth.cancel_pending_sign_in();
}

#[tauri::command]
pub fn google_sign_out(app: AppHandle, state: State<'_, AppState>) -> GoogleAuthStatus {
    let has_client_id = if state.db.is_open() {
        db_settings::get_settings(&state.db)
            .map(|s| !s.google_client_id.trim().is_empty())
            .unwrap_or(false)
    } else {
        false
    };
    let has_broker = resolve_broker_url(&state).is_some();
    let status = state.google_auth.sign_out(has_client_id, has_broker);
    let _ = app.emit("google_auth:changed", status.clone());
    status
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> AppResult<SyncReport> {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        return Err(AppError::VaultLocked);
    }
    let _guard = st.auto_sync.sync_lock().lock().await;
    let _ = app.emit("sync:status", true);
    let res = async {
        let token = get_google_access_token_auto(&st, None, None).await?;
        let active_edits = st.active_edit_notes.lock().clone();
        run_pull_before_push_sync(
            &st.google_auth.http,
            &token,
            &st.db,
            &st.media_dir,
            &st.vault,
            &active_edits,
        )
        .await
    }
    .await;
    let _ = app.emit("sync:status", false);

    let report = res?;
    if report.pulled > 0 || report.conflicts > 0 {
        windowing::emit_notes_changed(&app, "synced", None);
    }
    let _ = app.emit("sync:completed", report.clone());
    Ok(report)
}

#[tauri::command]
pub fn set_note_editing_state(state: State<'_, AppState>, note_id: String, editing: bool) {
    let mut guard = state.active_edit_notes.lock();
    if editing {
        guard.insert(note_id);
    } else {
        guard.remove(&note_id);
    }
}

#[tauri::command]
pub fn resolve_note_conflict(
    app: AppHandle,
    state: State<'_, AppState>,
    note_id: String,
    resolution: ConflictResolution,
) -> AppResult<Note> {
    let note = merge::resolve_note_conflict(&state.db, &note_id, resolution)?;
    windowing::emit_notes_changed(&app, "updated", Some(&note.id));
    state.auto_sync.trigger();
    Ok(note)
}

#[tauri::command]
pub async fn enable_google_recovery(app: AppHandle) -> AppResult<VaultStatus> {
    let st = app.state::<AppState>();
    let dek = st.vault.active_dek_copy()?;
    let token = get_google_access_token_auto(&st, None, None).await?;
    let opt_creds = resolve_oauth_creds(&st, None, None).ok();

    let (recovery_key, nonce_b64, wrapped_dek_b64) = wrap_dek_for_google_recovery(&dek)?;
    let existing_id = st
        .vault
        .google_recovery_slot()
        .and_then(|s| s.drive_file_id);

    let drive_file_id = drive::upload_recovery_key_to_appdata(
        &st.google_auth.http,
        &token,
        existing_id.as_deref(),
        &recovery_key,
    )
    .await?;

    let slot = GoogleRecoverySlot {
        drive_file_id: Some(drive_file_id),
        nonce_b64,
        wrapped_dek_b64,
        oauth_client_id: opt_creds.as_ref().map(|(c, _)| c.clone()),
        oauth_client_secret: opt_creds.and_then(|(_, s)| s),
        updated_at: now_unix_secs(),
    };
    let status = st.vault.set_google_recovery_slot(Some(slot))?;
    let _ = app.emit("vault:status_changed", status.clone());
    Ok(status)
}

#[tauri::command]
pub async fn disable_google_recovery(app: AppHandle) -> AppResult<VaultStatus> {
    let st = app.state::<AppState>();
    let existing_id = st
        .vault
        .google_recovery_slot()
        .and_then(|s| s.drive_file_id);

    if let Some(fid) = existing_id {
        if let Ok(token) = get_google_access_token_auto(&st, None, None).await {
            let _ = drive::delete_recovery_key_from_appdata(
                &st.google_auth.http,
                &token,
                &fid,
            )
            .await;
        }
    }

    let status = st.vault.set_google_recovery_slot(None)?;
    let _ = app.emit("vault:status_changed", status.clone());
    Ok(status)
}

#[tauri::command]
pub async fn recover_vault_via_google(
    app: AppHandle,
    new_password: String,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> AppResult<VaultStatus> {
    let st = app.state::<AppState>();
    let slot = st.vault.google_recovery_slot().ok_or_else(|| {
        AppError::Security("Google Account recovery is not enabled for this vault".to_string())
    })?;

    if let Some(broker_url) = resolve_broker_url(&st) {
        let _ = st.google_auth.sign_in_via_broker(&broker_url).await?;
    } else {
        let (cid, csec) = resolve_oauth_creds(&st, client_id.clone(), client_secret.clone())?;
        let _ = st.google_auth.sign_in(&cid, csec.as_deref()).await?;
    }
    let token = get_google_access_token_auto(&st, client_id, client_secret).await?;

    let recovery_key = drive::download_recovery_key_from_appdata(
        &st.google_auth.http,
        &token,
        slot.drive_file_id.as_deref(),
    )
    .await?;

    let status = st
        .vault
        .unlock_with_google_recovery_key(&st.db, &recovery_key, &new_password)?;

    if let Ok(cfg) = db_settings::get_settings(&st.db) {
        st.tracker.sync_settings(&cfg);
    }
    st.notes_hidden.store(false, Ordering::SeqCst);
    windowing::restore_open_notes(&app);
    let _ = app.emit("vault:unlocked", ());
    windowing::emit_notes_changed(&app, "unlocked", None);
    Ok(status)
}

#[tauri::command]
pub async fn mirror_note_to_google_doc(
    app: AppHandle,
    note_id: String,
    mode: Option<MirrorMode>,
) -> AppResult<MirrorDocResult> {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        return Err(AppError::VaultLocked);
    }
    let token = get_google_access_token_auto(&st, None, None).await?;

    let res = docs::mirror_note_to_google_doc(
        &st.google_auth.http,
        &token,
        &st.db,
        &st.media_dir,
        &st.vault,
        &note_id,
        mode.unwrap_or(MirrorMode::Auto),
    )
    .await?;

    if res.status == "mirrored" {
        windowing::emit_notes_changed(&app, "updated", Some(&note_id));
    }
    Ok(res)
}

#[tauri::command]
pub async fn set_doc_share_permission(
    app: AppHandle,
    note_id: String,
    role: ShareRole,
) -> AppResult<ShareDocResult> {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        return Err(AppError::VaultLocked);
    }
    let token = get_google_access_token_auto(&st, None, None).await?;

    docs::set_doc_share_permission(&st.google_auth.http, &token, &st.db, &note_id, role).await
}

#[tauri::command]
pub async fn pick_local_sync_folder(app: AppHandle) -> AppResult<Option<String>> {
    let picked = rfd::AsyncFileDialog::new()
        .set_title("Choose StickyDock Sync Folder (OneDrive, Dropbox, Drive, etc.)")
        .pick_folder()
        .await;

    let Some(handle) = picked else {
        return Ok(None);
    };

    let path_str = handle.path().to_string_lossy().into_owned();
    let st = app.state::<AppState>();
    if st.db.is_open() {
        let mut cfg = db_settings::get_settings(&st.db)?;
        cfg.local_sync_folder = path_str.clone();
        db_settings::save_settings(&st.db, &cfg)?;
        let _ = app.emit("settings:changed", cfg);
    }
    Ok(Some(path_str))
}

#[tauri::command]
pub fn clear_local_sync_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<AppSettings> {
    let mut cfg = db_settings::get_settings(&state.db)?;
    cfg.local_sync_folder = String::new();
    db_settings::save_settings(&state.db, &cfg)?;
    let _ = app.emit("settings:changed", cfg.clone());
    Ok(cfg)
}

#[tauri::command]
pub async fn sync_local_folder_now(app: AppHandle) -> AppResult<SyncReport> {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        return Err(AppError::VaultLocked);
    }
    let _guard = st.auto_sync.sync_lock().lock().await;
    let _ = app.emit("sync:status", true);
    let cfg = db_settings::get_settings(&st.db)?;
    let sync_root = PathBuf::from(cfg.local_sync_folder.trim());
    let active_edits = st.active_edit_notes.lock().clone();

    let app_clone = app.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let st_inner = app_clone.state::<AppState>();
        folder::run_local_folder_sync(
            &sync_root,
            &st_inner.db,
            &st_inner.media_dir,
            &st_inner.vault,
            &active_edits,
        )
    })
    .await
    .map_err(|e| AppError::Platform(format!("Folder sync task failed: {e}")));
    let _ = app.emit("sync:status", false);

    let report = res??;
    if report.pulled > 0 || report.conflicts > 0 {
        windowing::emit_notes_changed(&app, "synced", None);
    }
    let _ = app.emit("sync:completed", report.clone());
    Ok(report)
}
