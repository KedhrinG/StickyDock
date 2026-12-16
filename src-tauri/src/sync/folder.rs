use std::collections::HashSet;
use std::path::Path;

use crate::db::{media as db_media, notes, now_unix_secs, sync_queue, Database};
use crate::error::{AppError, AppResult};
use crate::media;
use crate::models::SyncReport;
use crate::security::VaultManager;
use crate::sync::merge::{reconcile_note, MergeOutcome, RemoteNotePayload};

fn mime_from_ext(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "webp" => "image/webp",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        _ => "application/octet-stream",
    }
}

fn import_folder_media_if_missing(
    folder_media: &Path,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
) -> AppResult<()> {
    let Ok(entries) = std::fs::read_dir(folder_media) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(fname) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some((sha, ext)) = fname.split_once('.') else {
            continue;
        };
        if sha.len() != 64 || !sha.chars().all(|c| c.is_ascii_hexdigit()) || ext == "tmp" {
            continue;
        }
        let sha_lower = sha.to_ascii_lowercase();
        if db_media::get_media_asset(db, &sha_lower)?.is_some() {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if !bytes.is_empty() {
                let _ = media::save_media_asset(
                    media_dir,
                    db,
                    vault,
                    None,
                    &bytes,
                    ext,
                    mime_from_ext(ext),
                    None,
                    None,
                    None,
                );
            }
        }
    }
    Ok(())
}

fn export_note_media_to_folder(
    folder_media: &Path,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    note_id: &str,
) -> AppResult<()> {
    let hashes = db_media::list_media_for_note(db, note_id)?;
    for item in hashes {
        if let Ok((asset, bytes)) = media::load_media_bytes(media_dir, db, vault, &item.sha256) {
            let dest = folder_media.join(format!("{}.{}", asset.sha256, asset.ext));
            if !dest.exists() {
                let tmp = folder_media.join(format!("{}.tmp", asset.sha256));
                std::fs::write(&tmp, &bytes)?;
                std::fs::rename(&tmp, &dest)?;
            }
        }
    }
    Ok(())
}

/// Two-way pull-before-push sync with any local/cloud-mirrored folder (OneDrive, Dropbox,
/// Google Drive for Desktop, iCloud Drive, NAS, etc.). Strictly omits `local_window_state`.
pub fn run_local_folder_sync(
    sync_root: &Path,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    active_edits: &HashSet<String>,
) -> AppResult<SyncReport> {
    if sync_root.as_os_str().is_empty() {
        return Err(AppError::InvalidInput(
            "Local sync folder is not configured".to_string(),
        ));
    }

    let folder_notes = sync_root.join("notes");
    let folder_media = sync_root.join("media");
    std::fs::create_dir_all(&folder_notes)?;
    std::fs::create_dir_all(&folder_media)?;

    // Pull any new media blobs into local cache first so rich note previews always resolve cleanly
    import_folder_media_if_missing(&folder_media, db, media_dir, vault)?;

    let mut pulled = 0usize;
    let mut pushed = 0usize;
    let mut conflicts = 0usize;
    let mut errors = Vec::new();
    let mut folder_hashes: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();

    // 1. Pull phase: reconcile every `<sync_root>/notes/*.json` into local DB
    for entry in std::fs::read_dir(&folder_notes)?.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                errors.push(format!("Read {}: {e}", path.display()));
                continue;
            }
        };
        let remote: RemoteNotePayload = match serde_json::from_str(&raw) {
            Ok(p) => p,
            Err(e) => {
                errors.push(format!("Parse {}: {e}", path.display()));
                continue;
            }
        };
        folder_hashes.insert(remote.id.clone(), remote.content_hash.clone());

        let existing = notes::get_note_optional(db, &remote.id)?;
        let Some(local) = existing else {
            if remote.deleted_at.is_some() {
                continue;
            }
            let r_hash = remote.content_hash.clone();
            let note = remote.into_note(Some(r_hash), false);
            notes::apply_remote_note_row(db, &note)?;
            pulled += 1;
            continue;
        };

        let is_editing = active_edits.contains(&local.id);
        match reconcile_note(&local, &remote, is_editing) {
            MergeOutcome::NoChange => {}
            MergeOutcome::FastForwardRemote(ff) => {
                notes::apply_remote_note_row(db, &ff)?;
                let _ = sync_queue::mark_done(db, "note", &ff.id);
                pulled += 1;
            }
            MergeOutcome::AutoMerged(merged) => {
                notes::apply_remote_note_row(db, &merged)?;
                // Allow the push phase below to write the auto-merged state back out
                pulled += 1;
            }
            MergeOutcome::ParkPendingMidEdit => {
                let pending_json = serde_json::to_string(&remote)?;
                notes::update_note_sync_state(
                    db,
                    &local.id,
                    None,
                    None,
                    None,
                    Some(&pending_json),
                    false,
                )?;
                conflicts += 1;
            }
            MergeOutcome::ConflictBody => {
                let pending_json = serde_json::to_string(&remote)?;
                notes::update_note_sync_state(
                    db,
                    &local.id,
                    None,
                    None,
                    None,
                    Some(&pending_json),
                    true,
                )?;
                conflicts += 1;
            }
        }
    }

    // 2. Push phase: write new/changed local notes & tombstones back out to `<sync_root>/notes/`
    let local_notes = notes::list_all_notes_for_sync(db)?;
    for note in local_notes {
        if note.has_conflict || note.remote_pending_json.is_some() {
            continue;
        }
        let remote_hash = folder_hashes.get(&note.id).map(String::as_str);
        if remote_hash == Some(note.local_hash.as_str())
            && note.base_hash.as_deref() == Some(note.local_hash.as_str())
        {
            continue;
        }

        if let Err(e) = export_note_media_to_folder(&folder_media, db, media_dir, vault, &note.id) {
            errors.push(format!("Media export {}: {e}", note.id));
        }

        let payload = RemoteNotePayload::from_note(&note);
        let bytes = serde_json::to_vec_pretty(&payload)?;
        let dest = folder_notes.join(format!("{}.json", note.id));
        let tmp = folder_notes.join(format!("{}.tmp", note.id));
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &dest)?;

        notes::update_note_sync_state(
            db,
            &note.id,
            None,
            None,
            Some(&note.local_hash),
            None,
            false,
        )?;
        pushed += 1;
    }

    let now = now_unix_secs();
    let _ = sync_queue::set_sync_meta(db, "last_folder_synced_at", &now.to_string());

    Ok(SyncReport {
        pulled,
        pushed,
        conflicts,
        pending_remaining: 0,
        last_synced_at: now,
        errors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CreateNoteInput, UpdateNoteInput};

    #[test]
    fn test_local_folder_sync_roundtrip_and_conflict() {
        let root = std::env::temp_dir().join(format!("sd_folder_sync_{}", uuid::Uuid::new_v4()));
        let sync_dir = root.join("synced");
        let media_a = root.join("media_a");
        let media_b = root.join("media_b");
        let vault_a = VaultManager::init(&root.join("vault_a")).expect("vault a");
        let vault_b = VaultManager::init(&root.join("vault_b")).expect("vault b");

        let db_a = Database::open_in_memory(None).expect("db a");
        let db_b = Database::open_in_memory(None).expect("db b");
        let edits = HashSet::new();

        let created = notes::create_note(
            &db_a,
            CreateNoteInput {
                title: Some("Grocery List".to_string()),
                plain_text: Some("Milk".to_string()),
                ..Default::default()
            },
        )
        .expect("create note");

        // PC A pushes initial note to sync folder
        let rep_a1 = run_local_folder_sync(&sync_dir, &db_a, &media_a, &vault_a, &edits).unwrap();
        assert_eq!(rep_a1.pushed, 1);

        // PC B pulls initial note from sync folder
        let rep_b1 = run_local_folder_sync(&sync_dir, &db_b, &media_b, &vault_b, &edits).unwrap();
        assert_eq!(rep_b1.pulled, 1);
        let note_b = notes::get_note(&db_b, &created.id).expect("note on b");
        assert_eq!(note_b.plain_text, "Milk");

        // Concurrent body edit on both PCs -> conflict surfaced safely, never silently clobbered
        notes::update_note(
            &db_a,
            &created.id,
            UpdateNoteInput {
                plain_text: Some("Milk & Coffee".to_string()),
                ..Default::default()
            },
        )
        .unwrap();
        notes::update_note(
            &db_b,
            &created.id,
            UpdateNoteInput {
                plain_text: Some("Milk & Tea".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        run_local_folder_sync(&sync_dir, &db_a, &media_a, &vault_a, &edits).unwrap();
        let rep_b2 = run_local_folder_sync(&sync_dir, &db_b, &media_b, &vault_b, &edits).unwrap();
        assert_eq!(rep_b2.conflicts, 1);

        let conflicted = notes::get_note(&db_b, &created.id).unwrap();
        assert!(conflicted.has_conflict);
        assert!(conflicted.remote_pending_json.is_some());
        assert_eq!(conflicted.plain_text, "Milk & Tea");

        let _ = std::fs::remove_dir_all(&root);
    }
}
