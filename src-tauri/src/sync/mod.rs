pub mod docs;
pub mod drive;
pub mod folder;
pub mod merge;
pub mod oauth;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::{Mutex, Notify};

use crate::db::{now_unix_secs, settings as db_settings, sync_queue, Database};
use crate::error::AppResult;
use crate::models::SyncReport;
use crate::security::VaultManager;
use crate::AppState;

const TOMBSTONE_RETENTION_SECS: i64 = 30 * 24 * 60 * 60;

pub struct AutoSyncController {
    notify: Notify,
    dirty: AtomicBool,
    sync_lock: Mutex<()>,
}

impl AutoSyncController {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            notify: Notify::new(),
            dirty: AtomicBool::new(false),
            sync_lock: Mutex::new(()),
        })
    }

    pub fn trigger(&self) {
        self.dirty.store(true, Ordering::SeqCst);
        self.notify.notify_one();
    }

    pub fn sync_lock(&self) -> &Mutex<()> {
        &self.sync_lock
    }

    pub fn spawn_worker(self: &Arc<Self>, app: AppHandle) {
        let controller = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(4)).await;
            loop {
                tokio::select! {
                    _ = controller.notify.notified() => {}
                    _ = tokio::time::sleep(Duration::from_secs(90)) => {}
                }

                // Coalesce burst edits and wait until no note editor is mid-typing
                if controller.dirty.swap(false, Ordering::SeqCst) {
                    let mut waited_cycles = 0u8;
                    loop {
                        tokio::select! {
                            _ = controller.notify.notified() => {
                                controller.dirty.store(false, Ordering::SeqCst);
                                continue;
                            }
                            _ = tokio::time::sleep(Duration::from_millis(1500)) => {
                                let has_active = !app.state::<AppState>().active_edit_notes.lock().is_empty();
                                if has_active && waited_cycles < 4 {
                                    waited_cycles += 1;
                                    continue;
                                }
                                break;
                            }
                        }
                    }
                }

                let st = app.state::<AppState>();
                if !st.db.is_open() {
                    continue;
                }
                let Ok(cfg) = db_settings::get_settings(&st.db) else {
                    continue;
                };
                let folder_path = cfg.local_sync_folder.trim().to_string();
                let do_folder = !folder_path.is_empty() && cfg.auto_sync_local_folder;
                let do_google = st.google_auth.is_signed_in();
                if !do_folder && !do_google {
                    continue;
                }

                let _guard = controller.sync_lock.lock().await;
                let _ = app.emit("sync:status", true);

                let mut pulled_or_conflicts = false;

                if do_folder {
                    let sync_root = PathBuf::from(&folder_path);
                    let active_edits = st.active_edit_notes.lock().clone();
                    let app_clone = app.clone();
                    let folder_res = tauri::async_runtime::spawn_blocking(move || {
                        let st_inner = app_clone.state::<AppState>();
                        folder::run_local_folder_sync(
                            &sync_root,
                            &st_inner.db,
                            &st_inner.media_dir,
                            &st_inner.vault,
                            &active_edits,
                        )
                    })
                    .await;
                    if let Ok(Ok(report)) = folder_res {
                        if report.pulled > 0 || report.conflicts > 0 {
                            pulled_or_conflicts = true;
                        }
                        let _ = app.emit("sync:completed", report);
                    }
                }

                if do_google && st.db.is_open() {
                    if let Ok(token) =
                        crate::commands::sync::get_google_access_token_auto(&st, None, None).await
                    {
                        let active_edits = st.active_edit_notes.lock().clone();
                        if let Ok(report) = run_pull_before_push_sync(
                            &st.google_auth.http,
                            &token,
                            &st.db,
                            &st.media_dir,
                            &st.vault,
                            &active_edits,
                        )
                        .await
                        {
                            if report.pulled > 0 || report.conflicts > 0 {
                                pulled_or_conflicts = true;
                            }
                            let _ = app.emit("sync:completed", report);
                        }
                    }
                }

                if pulled_or_conflicts {
                    crate::windowing::emit_notes_changed(&app, "synced", None);
                }
                let _ = app.emit("sync:status", false);
            }
        });
    }
}

pub async fn run_pull_before_push_sync(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    active_edits: &HashSet<String>,
) -> AppResult<SyncReport> {
    let folders = drive::ensure_folders(http, token, db).await?;

    // 1. Pull-Before-Push via Drive v3 changes.list
    let (pulled, pull_conflicts) =
        drive::pull_changes(http, token, db, &folders, active_edits).await?;

    // 2. Push outbox items (media first, pre-flight headRevisionId check on notes)
    let (pushed, push_conflicts, errors) =
        drive::push_outbox(http, token, db, media_dir, vault, &folders, active_edits).await?;

    // 3. Purge soft-delete tombstones older than 30 days once synced
    let now = now_unix_secs();
    let _ = sync_queue::purge_old_tombstones(db, now - TOMBSTONE_RETENTION_SECS);
    let _ = sync_queue::set_sync_meta(db, "last_synced_at", &now.to_string());

    let pending_remaining = sync_queue::pending_count(db).unwrap_or(0);

    Ok(SyncReport {
        pulled,
        pushed,
        conflicts: pull_conflicts + push_conflicts,
        pending_remaining,
        last_synced_at: now,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use crate::db::{notes, Database};
    use crate::models::{ConflictResolution, CreateNoteInput, UpdateNoteInput};
    use crate::security::envelope::{
        unwrap_dek_from_google_recovery, wrap_dek_for_google_recovery, GoogleRecoverySlot,
    };
    use crate::sync::docs::build_docs_requests_from_note;
    use crate::sync::merge::{reconcile_note, resolve_note_conflict, MergeOutcome, RemoteNotePayload};

    #[test]
    fn test_three_way_reconcile_and_conflict_resolution() {
        let db = Database::open_in_memory(None).expect("open mem db");
        let n = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Sprint Plan".into()),
                plain_text: Some("Base body".into()),
                color_hex: Some("#FEF08A".into()),
                ..Default::default()
            },
        )
        .unwrap();

        // Simulate baseline synced state
        notes::update_note_sync_state(
            &db,
            &n.id,
            Some("drive-1"),
            Some("rev-1"),
            Some(&n.local_hash),
            None,
            false,
        )
        .unwrap();
        let base_note = notes::get_note(&db, &n.id).unwrap();

        // 1. Mid-edit safety: actively edited note parks remote update instead of overwriting
        let mut remote_edit = RemoteNotePayload::from_note(&base_note);
        remote_edit.plain_text = "Server updated body".into();
        remote_edit.updated_at += 10;
        let mut temp_note = base_note.clone();
        temp_note.plain_text = "Server updated body".into();
        remote_edit.content_hash = notes::compute_note_hash(&temp_note);

        assert_eq!(
            reconcile_note(&base_note, &remote_edit, true),
            MergeOutcome::ParkPendingMidEdit
        );

        // 2. Clean fast-forward when local is unmodified
        match reconcile_note(&base_note, &remote_edit, false) {
            MergeOutcome::FastForwardRemote(ff) => {
                assert_eq!(ff.plain_text, "Server updated body");
            }
            other => panic!("Expected FastForwardRemote, got {other:?}"),
        }

        // 3. Non-overlapping metadata auto-merge (same body, remote changed color)
        let mut remote_meta = RemoteNotePayload::from_note(&base_note);
        remote_meta.color_hex = "#BBF7D0".into();
        remote_meta.updated_at += 20;
        let mut meta_note = base_note.clone();
        meta_note.color_hex = "#BBF7D0".into();
        remote_meta.content_hash = notes::compute_note_hash(&meta_note);

        let local_pinned = notes::update_note(
            &db,
            &n.id,
            UpdateNoteInput {
                is_pinned: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        match reconcile_note(&local_pinned, &remote_meta, false) {
            MergeOutcome::AutoMerged(merged) => {
                assert_eq!(merged.color_hex, "#BBF7D0");
                assert_eq!(merged.plain_text, "Base body");
            }
            other => panic!("Expected AutoMerged, got {other:?}"),
        }

        // 4. True body conflict -> KeepBoth preserves both local and server copies
        let local_dirty = notes::update_note(
            &db,
            &n.id,
            UpdateNoteInput {
                plain_text: Some("My local body edit".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            reconcile_note(&local_dirty, &remote_edit, false),
            MergeOutcome::ConflictBody
        );

        let pending_json = serde_json::to_string(&remote_edit).unwrap();
        notes::update_note_sync_state(
            &db,
            &n.id,
            Some("drive-1"),
            Some("rev-2"),
            None,
            Some(&pending_json),
            true,
        )
        .unwrap();

        let resolved = resolve_note_conflict(&db, &n.id, ConflictResolution::KeepBoth)
            .expect("resolve KeepBoth");
        assert_eq!(resolved.plain_text, "Server updated body");
        assert!(!resolved.has_conflict);

        let all = notes::list_notes(&db, &Default::default()).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all
            .iter()
            .any(|item| item.note.title.contains("(Conflict Copy)")
                && item.note.plain_text == "My local body edit"));
    }

    #[test]
    fn test_backoff_and_tombstone_purge() {
        assert_eq!(sync_queue::compute_backoff_secs(0), 15);
        assert_eq!(sync_queue::compute_backoff_secs(1), 30);
        assert_eq!(sync_queue::compute_backoff_secs(2), 60);
        assert_eq!(sync_queue::compute_backoff_secs(10), 3600);

        let db = Database::open_in_memory(None).unwrap();
        let n = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Old Deleted".into()),
                ..Default::default()
            },
        )
        .unwrap();
        notes::soft_delete_note(&db, &n.id).unwrap();

        // Set deleted_at to 31 days ago
        let old_ts = now_unix_secs() - (31 * 24 * 60 * 60);
        db.with_conn(|c| {
            c.execute(
                "UPDATE notes SET deleted_at = ?1 WHERE id = ?2",
                rusqlite::params![old_ts, n.id],
            )?;
            Ok(())
        })
        .unwrap();

        // Still queued -> must NOT purge yet
        assert_eq!(
            sync_queue::purge_old_tombstones(&db, now_unix_secs() - TOMBSTONE_RETENTION_SECS).unwrap(),
            0
        );

        // Once sync_queue finishes -> purges cleanly
        sync_queue::mark_done(&db, "note", &n.id).unwrap();
        assert_eq!(
            sync_queue::purge_old_tombstones(&db, now_unix_secs() - TOMBSTONE_RETENTION_SECS).unwrap(),
            1
        );
    }

    #[test]
    fn test_google_recovery_slot_and_vault_unlock() {
        let dir = std::env::temp_dir().join(format!("stickydock_grec_{}", uuid::Uuid::new_v4()));
        let vault = VaultManager::init(&dir).unwrap();
        let db = Database::open(vault.db_path(), None).unwrap();

        notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Recoverable Note".into()),
                ..Default::default()
            },
        )
        .unwrap();

        vault.enable_encryption(&db, "OriginalPw123!").unwrap();
        let dek = vault.active_dek_copy().unwrap();
        let (rec_key, nonce_b64, wrapped_dek_b64) =
            wrap_dek_for_google_recovery(&dek).expect("wrap dek for google recovery");

        let slot = GoogleRecoverySlot {
            drive_file_id: Some("appdata-file-1".into()),
            nonce_b64,
            wrapped_dek_b64,
            oauth_client_id: Some("test-client-id".into()),
            oauth_client_secret: None,
            updated_at: now_unix_secs(),
        };
        assert_eq!(
            &*unwrap_dek_from_google_recovery(&slot, &rec_key).unwrap(),
            &*dek
        );
        vault.set_google_recovery_slot(Some(slot)).unwrap();

        // Lock vault
        db.close();
        vault.clear_dek();
        assert!(vault.is_locked());

        // Unlock with Google recovery key + rotate password
        let unlocked = vault
            .unlock_with_google_recovery_key(&db, &rec_key, "BrandNewPw999!")
            .expect("unlock via google recovery key");
        assert!(!unlocked.is_locked);
        assert_eq!(notes::count_active_notes(&db).unwrap(), 1);

        drop(db);
        drop(vault);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_google_docs_requests_builder() {
        let sha = "a".repeat(64);
        let mut note = notes::create_note(
            &Database::open_in_memory(None).unwrap(),
            CreateNoteInput {
                title: Some("Mirror Doc Test".into()),
                content_json: Some(
                    serde_json::json!({
                        "type": "doc",
                        "content": [
                            { "type": "heading", "attrs": { "level": 1 }, "content": [{ "type": "text", "text": "Project Alpha" }] },
                            { "type": "paragraph", "content": [{ "type": "text", "text": "Important", "marks": [{ "type": "bold" }] }] },
                            { "type": "taskList", "content": [{ "type": "taskItem", "attrs": { "checked": true }, "content": [{ "type": "paragraph", "content": [{ "type": "text", "text": "Ship Phase 6" }] }] }] },
                            { "type": "stickyVideo", "attrs": { "sha256": sha, "title": "demo.mp4" } }
                        ]
                    })
                    .to_string(),
                ),
                ..Default::default()
            },
        )
        .unwrap();
        note.linked_doc_id = None;

        let mut links = HashMap::new();
        links.insert(sha, "https://drive.google.com/file/d/vid123/view".to_string());

        let reqs = build_docs_requests_from_note(&note, &links);
        let serialized = serde_json::to_string(&reqs).unwrap();
        assert!(serialized.contains("Project Alpha"));
        assert!(serialized.contains("HEADING_1"));
        assert!(serialized.contains("Ship Phase 6"));
        assert!(serialized.contains("https://drive.google.com/file/d/vid123/view"));
    }
}
