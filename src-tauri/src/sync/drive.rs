use std::collections::HashSet;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use reqwest::multipart::{Form, Part};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::db::{media as db_media, notes, now_unix_secs, sync_queue, Database};
use crate::error::{AppError, AppResult};
use crate::media;
use crate::security::VaultManager;
use crate::sync::merge::{reconcile_note, MergeOutcome, RemoteNotePayload};

const DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
const DRIVE_CHANGES_URL: &str = "https://www.googleapis.com/drive/v3/changes";

const META_ROOT_FOLDER: &str = "drive_root_folder_id";
const META_NOTES_FOLDER: &str = "drive_notes_folder_id";
const META_MEDIA_FOLDER: &str = "drive_media_folder_id";
const META_START_PAGE_TOKEN: &str = "drive_start_page_token";

#[derive(Deserialize)]
struct DriveFileList {
    files: Vec<DriveFileRef>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveFileRef {
    id: String,
    name: Option<String>,
    head_revision_id: Option<String>,
    trashed: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveFileMeta {
    id: String,
    head_revision_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveStartPageToken {
    start_page_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveChangesList {
    changes: Vec<DriveChange>,
    next_page_token: Option<String>,
    new_start_page_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveChange {
    removed: Option<bool>,
    file: Option<DriveFileRef>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecoveryKeyDoc {
    version: u32,
    recovery_key_b64: String,
    created_at: i64,
}

pub struct DriveFolders {
    pub root_id: String,
    pub notes_id: String,
    pub media_id: String,
}

async fn find_or_create_folder(
    http: &reqwest::Client,
    token: &str,
    name: &str,
    parent_id: Option<&str>,
) -> AppResult<String> {
    let mut q = format!(
        "mimeType = 'application/vnd.google-apps.folder' and name = '{name}' and trashed = false"
    );
    if let Some(pid) = parent_id {
        q.push_str(&format!(" and '{pid}' in parents"));
    }

    let resp = http
        .get(DRIVE_FILES_URL)
        .bearer_auth(token)
        .query(&[("q", q.as_str()), ("fields", "files(id,name)"), ("spaces", "drive")])
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Drive folder lookup failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Drive folder query error: {body}")));
    }

    let list: DriveFileList = resp
        .json()
        .await
        .map_err(|e| AppError::Platform(format!("Drive folder parse error: {e}")))?;

    if let Some(first) = list.files.into_iter().next() {
        return Ok(first.id);
    }

    let meta = match parent_id {
        Some(pid) => serde_json::json!({
            "name": name,
            "mimeType": "application/vnd.google-apps.folder",
            "parents": [pid]
        }),
        None => serde_json::json!({
            "name": name,
            "mimeType": "application/vnd.google-apps.folder"
        }),
    };

    let create_resp = http
        .post(DRIVE_FILES_URL)
        .bearer_auth(token)
        .json(&meta)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Drive folder create failed: {e}")))?;

    if !create_resp.status().is_success() {
        let body = create_resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Drive folder create error: {body}")));
    }

    let created: DriveFileMeta = create_resp
        .json()
        .await
        .map_err(|e| AppError::Platform(format!("Drive folder meta parse error: {e}")))?;
    Ok(created.id)
}

pub async fn ensure_folders(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
) -> AppResult<DriveFolders> {
    if let (Ok(Some(root_id)), Ok(Some(notes_id)), Ok(Some(media_id))) = (
        sync_queue::get_sync_meta(db, META_ROOT_FOLDER),
        sync_queue::get_sync_meta(db, META_NOTES_FOLDER),
        sync_queue::get_sync_meta(db, META_MEDIA_FOLDER),
    ) {
        return Ok(DriveFolders {
            root_id,
            notes_id,
            media_id,
        });
    }

    let root_id = find_or_create_folder(http, token, "StickyDock", None).await?;
    let notes_id = find_or_create_folder(http, token, "notes", Some(&root_id)).await?;
    let media_id = find_or_create_folder(http, token, "media", Some(&root_id)).await?;

    sync_queue::set_sync_meta(db, META_ROOT_FOLDER, &root_id)?;
    sync_queue::set_sync_meta(db, META_NOTES_FOLDER, &notes_id)?;
    sync_queue::set_sync_meta(db, META_MEDIA_FOLDER, &media_id)?;

    Ok(DriveFolders {
        root_id,
        notes_id,
        media_id,
    })
}

async fn upload_multipart(
    http: &reqwest::Client,
    token: &str,
    existing_file_id: Option<&str>,
    meta_json: serde_json::Value,
    mime_type: &str,
    bytes: Vec<u8>,
) -> AppResult<DriveFileMeta> {
    let meta_part = Part::text(meta_json.to_string())
        .mime_str("application/json; charset=UTF-8")
        .map_err(|e| AppError::Platform(e.to_string()))?;
    let data_part = Part::bytes(bytes)
        .mime_str(mime_type)
        .map_err(|e| AppError::Platform(e.to_string()))?;

    let form = Form::new()
        .part("metadata", meta_part)
        .part("file", data_part);

    let req = if let Some(fid) = existing_file_id {
        http.patch(format!(
            "{DRIVE_UPLOAD_URL}/{fid}?uploadType=multipart&fields=id,headRevisionId"
        ))
    } else {
        http.post(format!(
            "{DRIVE_UPLOAD_URL}?uploadType=multipart&fields=id,headRevisionId"
        ))
    };

    let resp = req
        .bearer_auth(token)
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Drive upload failed: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Drive HTTP {status}: {body}")));
    }

    resp.json::<DriveFileMeta>()
        .await
        .map_err(|e| AppError::Platform(format!("Drive upload parse error: {e}")))
}

async fn download_note_payload(
    http: &reqwest::Client,
    token: &str,
    file_id: &str,
    revision_id: Option<String>,
) -> AppResult<RemoteNotePayload> {
    let resp = http
        .get(format!("{DRIVE_FILES_URL}/{file_id}?alt=media"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Drive download failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Drive download error: {body}")));
    }

    let mut payload: RemoteNotePayload = resp
        .json()
        .await
        .map_err(|e| AppError::Platform(format!("Invalid remote note JSON: {e}")))?;
    payload.drive_file_id = Some(file_id.to_string());
    if revision_id.is_some() {
        payload.revision_id = revision_id;
    }
    Ok(payload)
}

async fn fetch_head_revision(
    http: &reqwest::Client,
    token: &str,
    file_id: &str,
) -> AppResult<Option<String>> {
    let resp = http
        .get(format!("{DRIVE_FILES_URL}/{file_id}"))
        .bearer_auth(token)
        .query(&[("fields", "id,headRevisionId,modifiedTime")])
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Drive pre-flight failed: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Drive pre-flight error: {body}")));
    }

    let meta: DriveFileMeta = resp
        .json()
        .await
        .map_err(|e| AppError::Platform(format!("Drive pre-flight parse error: {e}")))?;
    Ok(meta.head_revision_id)
}

fn apply_reconciled_remote(
    db: &Database,
    remote: RemoteNotePayload,
    active_edits: &HashSet<String>,
) -> AppResult<(bool /* pulled */, bool /* conflict */)> {
    let existing = match notes::get_note_optional(db, &remote.id)? {
        Some(n) => Some(n),
        None => match remote.drive_file_id.as_deref() {
            Some(fid) => notes::get_note_by_drive_file_id(db, fid)?,
            None => None,
        },
    };

    let Some(local) = existing else {
        if remote.deleted_at.is_some() {
            return Ok((false, false));
        }
        let remote_hash = remote.content_hash.clone();
        let note = remote.into_note(Some(remote_hash), false);
        notes::apply_remote_note_row(db, &note)?;
        return Ok((true, false));
    };

    let is_editing = active_edits.contains(&local.id);
    match reconcile_note(&local, &remote, is_editing) {
        MergeOutcome::NoChange => Ok((false, false)),
        MergeOutcome::FastForwardRemote(ff) => {
            notes::apply_remote_note_row(db, &ff)?;
            let _ = sync_queue::mark_done(db, "note", &ff.id);
            Ok((true, false))
        }
        MergeOutcome::AutoMerged(merged) => {
            notes::apply_remote_note_row(db, &merged)?;
            // Enqueue merged note so Drive receives the merged metadata too
            db.with_conn(|conn| sync_queue::enqueue_in_conn(conn, "note", &merged.id, "upsert"))?;
            Ok((true, false))
        }
        MergeOutcome::ParkPendingMidEdit => {
            let pending_json = serde_json::to_string(&remote)?;
            notes::update_note_sync_state(
                db,
                &local.id,
                remote.drive_file_id.as_deref(),
                remote.revision_id.as_deref(),
                None,
                Some(&pending_json),
                false,
            )?;
            Ok((false, true))
        }
        MergeOutcome::ConflictBody => {
            let pending_json = serde_json::to_string(&remote)?;
            notes::update_note_sync_state(
                db,
                &local.id,
                remote.drive_file_id.as_deref(),
                remote.revision_id.as_deref(),
                None,
                Some(&pending_json),
                true,
            )?;
            Ok((false, true))
        }
    }
}

pub async fn pull_changes(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    folders: &DriveFolders,
    active_edits: &HashSet<String>,
) -> AppResult<(usize /* pulled */, usize /* conflicts */)> {
    let mut pulled = 0usize;
    let mut conflicts = 0usize;

    let saved_token = sync_queue::get_sync_meta(db, META_START_PAGE_TOKEN)?;
    let mut page_token = match saved_token {
        Some(t) if !t.is_empty() => t,
        _ => {
            // Initial bootstrap: list existing files in StickyDock/notes and capture startPageToken
            let list_resp = http
                .get(DRIVE_FILES_URL)
                .bearer_auth(token)
                .query(&[
                    (
                        "q",
                        format!("'{}' in parents and trashed = false", folders.notes_id).as_str(),
                    ),
                    ("fields", "files(id,name,headRevisionId,trashed)"),
                    ("pageSize", "200"),
                ])
                .send()
                .await
                .map_err(|e| AppError::Platform(format!("Drive initial list failed: {e}")))?;

            if list_resp.status().is_success() {
                if let Ok(list) = list_resp.json::<DriveFileList>().await {
                    for f in list.files {
                        if f.name.as_deref().unwrap_or("").ends_with(".json") {
                            if let Ok(remote) =
                                download_note_payload(http, token, &f.id, f.head_revision_id).await
                            {
                                let (p, c) = apply_reconciled_remote(db, remote, active_edits)?;
                                if p {
                                    pulled += 1;
                                }
                                if c {
                                    conflicts += 1;
                                }
                            }
                        }
                    }
                }
            }

            let tok_resp = http
                .get(format!("{DRIVE_CHANGES_URL}/startPageToken"))
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| AppError::Platform(format!("Drive startPageToken failed: {e}")))?;
            if tok_resp.status().is_success() {
                let start: DriveStartPageToken = tok_resp
                    .json()
                    .await
                    .map_err(|e| AppError::Platform(e.to_string()))?;
                sync_queue::set_sync_meta(db, META_START_PAGE_TOKEN, &start.start_page_token)?;
            }
            return Ok((pulled, conflicts));
        }
    };

    loop {
        let resp = http
            .get(DRIVE_CHANGES_URL)
            .bearer_auth(token)
            .query(&[
                ("pageToken", page_token.as_str()),
                (
                    "fields",
                    "nextPageToken,newStartPageToken,changes(removed,file(id,name,headRevisionId,trashed))",
                ),
                ("spaces", "drive"),
            ])
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Drive changes.list failed: {e}")))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Platform(format!("Drive changes error: {body}")));
        }

        let batch: DriveChangesList = resp
            .json()
            .await
            .map_err(|e| AppError::Platform(format!("Drive changes parse error: {e}")))?;

        for ch in batch.changes {
            if ch.removed.unwrap_or(false) {
                continue;
            }
            let Some(file) = ch.file else {
                continue;
            };
            if file.trashed.unwrap_or(false) {
                continue;
            }
            if !file.name.as_deref().unwrap_or("").ends_with(".json") {
                continue;
            }
            if let Some(ref head_rev) = file.head_revision_id {
                if let Ok(Some(local)) = notes::get_note_by_drive_file_id(db, &file.id) {
                    if local.last_synced_revision_id.as_deref() == Some(head_rev.as_str()) {
                        continue;
                    }
                }
            }
            if let Ok(remote) =
                download_note_payload(http, token, &file.id, file.head_revision_id).await
            {
                let (p, c) = apply_reconciled_remote(db, remote, active_edits)?;
                if p {
                    pulled += 1;
                }
                if c {
                    conflicts += 1;
                }
            }
        }

        if let Some(next) = batch.next_page_token {
            page_token = next;
        } else {
            if let Some(new_start) = batch.new_start_page_token {
                sync_queue::set_sync_meta(db, META_START_PAGE_TOKEN, &new_start)?;
            }
            break;
        }
    }

    Ok((pulled, conflicts))
}

async fn ensure_media_uploaded(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    folders: &DriveFolders,
    sha256: &str,
) -> AppResult<String> {
    if let Some(existing) = db_media::get_media_drive_id(db, sha256)? {
        return Ok(existing);
    }

    let (asset, bytes) = media::load_media_bytes(media_dir, db, vault, sha256)?;
    let filename = format!("{}.{}", asset.sha256, asset.ext);
    let meta = serde_json::json!({
        "name": filename,
        "parents": [folders.media_id],
    });
    let uploaded = upload_multipart(http, token, None, meta, &asset.mime_type, bytes).await?;
    db_media::set_media_drive_id(db, sha256, &uploaded.id)?;
    Ok(uploaded.id)
}

pub async fn push_outbox(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    folders: &DriveFolders,
    active_edits: &HashSet<String>,
) -> AppResult<(usize /* pushed */, usize /* conflicts */, Vec<String>)> {
    let now = now_unix_secs();
    let due = sync_queue::list_due_items(db, now)?;
    let mut pushed = 0usize;
    let mut conflicts = 0usize;
    let mut errors = Vec::new();

    for entry in due {
        match entry.entity_type.as_str() {
            "media" => {
                match ensure_media_uploaded(
                    http,
                    token,
                    db,
                    media_dir,
                    vault,
                    folders,
                    &entry.entity_id,
                )
                .await
                {
                    Ok(_) => {
                        sync_queue::mark_done(db, "media", &entry.entity_id)?;
                        pushed += 1;
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let _ = sync_queue::mark_retry_backoff(
                            db,
                            "media",
                            &entry.entity_id,
                            &msg,
                            now,
                        );
                        errors.push(msg);
                    }
                }
            }
            "note" => {
                let Ok(Some(note)) = notes::get_note_optional(db, &entry.entity_id) else {
                    sync_queue::mark_done(db, "note", &entry.entity_id)?;
                    continue;
                };

                // Always upload missing referenced media blobs BEFORE pushing referencing note JSON
                if let Ok(media_list) = db_media::list_media_for_note(db, &note.id) {
                    let mut media_err = false;
                    for m in media_list {
                        if let Err(err) = ensure_media_uploaded(
                            http,
                            token,
                            db,
                            media_dir,
                            vault,
                            folders,
                            &m.sha256,
                        )
                        .await
                        {
                            let msg = err.to_string();
                            let _ = sync_queue::mark_retry_backoff(
                                db,
                                "note",
                                &note.id,
                                &msg,
                                now,
                            );
                            errors.push(msg);
                            media_err = true;
                            break;
                        }
                    }
                    if media_err {
                        continue;
                    }
                }

                // Pre-flight headRevisionId check before updating an existing Drive file
                if let Some(ref fid) = note.drive_file_id {
                    match fetch_head_revision(http, token, fid).await {
                        Ok(Some(head_rev))
                            if note.last_synced_revision_id.as_deref() != Some(head_rev.as_str()) =>
                        {
                            if let Ok(remote) =
                                download_note_payload(http, token, fid, Some(head_rev)).await
                            {
                                let (_, has_conf) =
                                    apply_reconciled_remote(db, remote, active_edits)?;
                                if has_conf {
                                    conflicts += 1;
                                    continue;
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(err) => {
                            let msg = err.to_string();
                            let _ =
                                sync_queue::mark_retry_backoff(db, "note", &note.id, &msg, now);
                            errors.push(msg);
                            continue;
                        }
                    }
                }

                let refreshed = notes::get_note(db, &note.id)?;
                if refreshed.has_conflict {
                    conflicts += 1;
                    continue;
                }

                let payload = RemoteNotePayload::from_note(&refreshed);
                let json_bytes = serde_json::to_vec_pretty(&payload)?;
                let meta = if refreshed.drive_file_id.is_some() {
                    serde_json::json!({ "name": format!("{}.json", refreshed.id) })
                } else {
                    serde_json::json!({
                        "name": format!("{}.json", refreshed.id),
                        "parents": [folders.notes_id],
                    })
                };

                match upload_multipart(
                    http,
                    token,
                    refreshed.drive_file_id.as_deref(),
                    meta,
                    "application/json",
                    json_bytes,
                )
                .await
                {
                    Ok(uploaded) => {
                        notes::update_note_sync_state(
                            db,
                            &refreshed.id,
                            Some(&uploaded.id),
                            uploaded.head_revision_id.as_deref(),
                            Some(&refreshed.local_hash),
                            None,
                            false,
                        )?;
                        sync_queue::mark_done(db, "note", &refreshed.id)?;
                        pushed += 1;
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let _ =
                            sync_queue::mark_retry_backoff(db, "note", &refreshed.id, &msg, now);
                        errors.push(msg);
                    }
                }
            }
            other => {
                // Theme preset or auxiliary entity: mark done cleanly when online
                sync_queue::mark_done(db, other, &entry.entity_id)?;
            }
        }
    }

    Ok((pushed, conflicts, errors))
}

// ============================================================================
// Hidden appDataFolder Google Recovery Key Helpers
// ============================================================================

pub async fn upload_recovery_key_to_appdata(
    http: &reqwest::Client,
    token: &str,
    existing_file_id: Option<&str>,
    recovery_key: &[u8; 32],
) -> AppResult<String> {
    let doc = RecoveryKeyDoc {
        version: 1,
        recovery_key_b64: B64.encode(recovery_key),
        created_at: now_unix_secs(),
    };
    let bytes = serde_json::to_vec(&doc)?;
    let meta = if existing_file_id.is_some() {
        serde_json::json!({ "name": "recovery_key.json" })
    } else {
        serde_json::json!({
            "name": "recovery_key.json",
            "parents": ["appDataFolder"]
        })
    };

    let uploaded =
        upload_multipart(http, token, existing_file_id, meta, "application/json", bytes).await?;
    Ok(uploaded.id)
}

pub async fn download_recovery_key_from_appdata(
    http: &reqwest::Client,
    token: &str,
    preferred_file_id: Option<&str>,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let file_id = match preferred_file_id {
        Some(id) if !id.trim().is_empty() => id.to_string(),
        _ => {
            let resp = http
                .get(DRIVE_FILES_URL)
                .bearer_auth(token)
                .query(&[
                    ("spaces", "appDataFolder"),
                    ("q", "name = 'recovery_key.json' and trashed = false"),
                    ("fields", "files(id,name)"),
                ])
                .send()
                .await
                .map_err(|e| AppError::Platform(format!("appDataFolder query failed: {e}")))?;
            if !resp.status().is_success() {
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::Platform(format!(
                    "appDataFolder query error: {body}"
                )));
            }
            let list: DriveFileList = resp
                .json()
                .await
                .map_err(|e| AppError::Platform(e.to_string()))?;
            list.files
                .into_iter()
                .next()
                .map(|f| f.id)
                .ok_or_else(|| {
                    AppError::NotFound(
                        "No recovery_key.json found in this Google Account's appDataFolder"
                            .to_string(),
                    )
                })?
        }
    };

    let resp = http
        .get(format!("{DRIVE_FILES_URL}/{file_id}?alt=media"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Failed to download recovery key: {e}")))?;

    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Security(format!(
            "Failed to read recovery_key.json: {body}"
        )));
    }

    let doc: RecoveryKeyDoc = resp
        .json()
        .await
        .map_err(|e| AppError::Security(format!("Invalid recovery_key.json: {e}")))?;
    let raw = Zeroizing::new(
        B64.decode(&doc.recovery_key_b64)
            .map_err(|e| AppError::Security(format!("Invalid recovery key base64: {e}")))?,
    );
    if raw.len() != 32 {
        return Err(AppError::Security("Recovery key length mismatch".to_string()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&raw);
    Ok(key)
}

pub async fn delete_recovery_key_from_appdata(
    http: &reqwest::Client,
    token: &str,
    file_id: &str,
) -> AppResult<()> {
    let resp = http
        .delete(format!("{DRIVE_FILES_URL}/{file_id}"))
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Failed to delete recovery key: {e}")))?;
    if !resp.status().is_success() && resp.status().as_u16() != 404 {
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!("Delete error: {body}")));
    }
    Ok(())
}
