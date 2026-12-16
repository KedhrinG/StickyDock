use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::{notes, now_unix_secs, sync_queue, Database};
use crate::error::{AppError, AppResult};
use crate::models::{ConflictResolution, Note};

/// Canonical cloud-synced note payload stored in Google Drive (`notes/<id>.json`).
/// Explicitly omits device-only `local_window_state`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteNotePayload {
    pub id: String,
    pub title: String,
    pub content_json: String,
    pub content_markdown: String,
    pub plain_text: String,
    pub is_lightweight: bool,
    pub color_hex: String,
    pub texture_id: String,
    pub font_family: String,
    pub font_size: i64,
    pub opacity: f64,
    pub theme_preset_id: Option<String>,
    pub is_pinned: bool,
    pub is_archived: bool,
    pub tags: Vec<String>,
    pub app_exe: Option<String>,
    pub app_friendly_name: Option<String>,
    pub auto_surface: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
    pub content_hash: String,
    #[serde(default)]
    pub drive_file_id: Option<String>,
    #[serde(default)]
    pub revision_id: Option<String>,
}

impl RemoteNotePayload {
    pub fn from_note(note: &Note) -> Self {
        Self {
            id: note.id.clone(),
            title: note.title.clone(),
            content_json: note.content_json.clone(),
            content_markdown: note.content_markdown.clone(),
            plain_text: note.plain_text.clone(),
            is_lightweight: note.is_lightweight,
            color_hex: note.color_hex.clone(),
            texture_id: note.texture_id.clone(),
            font_family: note.font_family.clone(),
            font_size: note.font_size,
            opacity: note.opacity,
            theme_preset_id: note.theme_preset_id.clone(),
            is_pinned: note.is_pinned,
            is_archived: note.is_archived,
            tags: note.tags.clone(),
            app_exe: note.app_exe.clone(),
            app_friendly_name: note.app_friendly_name.clone(),
            auto_surface: note.auto_surface,
            created_at: note.created_at,
            updated_at: note.updated_at,
            deleted_at: note.deleted_at,
            content_hash: notes::compute_note_hash(note),
            drive_file_id: note.drive_file_id.clone(),
            revision_id: note.last_synced_revision_id.clone(),
        }
    }

    pub fn into_note(self, base_hash: Option<String>, has_conflict: bool) -> Note {
        let mut note = Note {
            id: self.id,
            title: self.title,
            content_json: self.content_json,
            content_markdown: self.content_markdown,
            plain_text: self.plain_text,
            is_lightweight: self.is_lightweight,
            color_hex: self.color_hex,
            texture_id: self.texture_id,
            font_family: self.font_family,
            font_size: self.font_size,
            opacity: self.opacity,
            theme_preset_id: self.theme_preset_id,
            is_pinned: self.is_pinned,
            is_archived: self.is_archived,
            tags: self.tags,
            app_exe: self.app_exe,
            app_friendly_name: self.app_friendly_name,
            app_window_title: None,
            auto_surface: self.auto_surface,
            base_hash,
            local_hash: String::new(),
            drive_file_id: self.drive_file_id,
            last_synced_revision_id: self.revision_id,
            remote_pending_json: None,
            has_conflict,
            linked_doc_id: None,
            linked_doc_revision_id: None,
            linked_doc_url: None,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: self.deleted_at,
        };
        note.local_hash = notes::compute_note_hash(&note);
        note
    }
}

pub fn compute_body_hash_note(note: &Note) -> String {
    let val = serde_json::json!({
        "title": note.title,
        "contentJson": note.content_json,
        "contentMarkdown": note.content_markdown,
        "plainText": note.plain_text,
        "deletedAt": note.deleted_at,
    });
    hex::encode(Sha256::digest(val.to_string().as_bytes()))
}

pub fn compute_body_hash_remote(remote: &RemoteNotePayload) -> String {
    let val = serde_json::json!({
        "title": remote.title,
        "contentJson": remote.content_json,
        "contentMarkdown": remote.content_markdown,
        "plainText": remote.plain_text,
        "deletedAt": remote.deleted_at,
    });
    hex::encode(Sha256::digest(val.to_string().as_bytes()))
}

#[derive(Debug, Clone, PartialEq)]
pub enum MergeOutcome {
    NoChange,
    FastForwardRemote(Note),
    AutoMerged(Note),
    ParkPendingMidEdit,
    ConflictBody,
}

/// 3-way reconciliation protecting actively edited buffers and auto-merging non-overlapping metadata.
pub fn reconcile_note(
    local: &Note,
    remote: &RemoteNotePayload,
    is_actively_edited: bool,
) -> MergeOutcome {
    if local.local_hash == remote.content_hash {
        return MergeOutcome::NoChange;
    }

    if is_actively_edited {
        return MergeOutcome::ParkPendingMidEdit;
    }

    // No local modifications since last sync -> safe fast-forward to remote
    if local.base_hash.as_deref() == Some(&local.local_hash) {
        let mut ff = remote.clone().into_note(Some(remote.content_hash.clone()), false);
        ff.linked_doc_id = local.linked_doc_id.clone();
        ff.linked_doc_revision_id = local.linked_doc_revision_id.clone();
        ff.linked_doc_url = local.linked_doc_url.clone();
        ff.app_window_title = local.app_window_title.clone();
        return MergeOutcome::FastForwardRemote(ff);
    }

    // Remote has not moved since base -> local is strictly ahead
    if local.base_hash.as_deref() == Some(&remote.content_hash) {
        return MergeOutcome::NoChange;
    }

    // Both changed: if body matches (only non-overlapping metadata like color/pin/tags changed), auto-merge!
    if compute_body_hash_note(local) == compute_body_hash_remote(remote) {
        let mut merged = local.clone();
        // Take newer timestamp's metadata cleanly
        if remote.updated_at >= local.updated_at {
            merged.color_hex = remote.color_hex.clone();
            merged.texture_id = remote.texture_id.clone();
            merged.font_family = remote.font_family.clone();
            merged.font_size = remote.font_size;
            merged.opacity = remote.opacity;
            merged.theme_preset_id = remote.theme_preset_id.clone();
            merged.is_pinned = remote.is_pinned;
            merged.is_archived = remote.is_archived;
            merged.tags = remote.tags.clone();
            merged.app_exe = remote.app_exe.clone();
            merged.app_friendly_name = remote.app_friendly_name.clone();
            merged.auto_surface = remote.auto_surface;
        }
        merged.drive_file_id = remote.drive_file_id.clone().or(local.drive_file_id.clone());
        merged.last_synced_revision_id = remote.revision_id.clone();
        merged.base_hash = Some(remote.content_hash.clone());
        merged.remote_pending_json = None;
        merged.has_conflict = false;
        merged.updated_at = merged.updated_at.max(remote.updated_at);
        merged.local_hash = notes::compute_note_hash(&merged);
        return MergeOutcome::AutoMerged(merged);
    }

    MergeOutcome::ConflictBody
}

pub fn resolve_note_conflict(
    db: &Database,
    note_id: &str,
    strategy: ConflictResolution,
) -> AppResult<Note> {
    let local = notes::get_note(db, note_id)?;
    let pending_raw = local
        .remote_pending_json
        .as_deref()
        .ok_or_else(|| AppError::InvalidInput("Note has no pending remote update".to_string()))?;
    let remote: RemoteNotePayload = serde_json::from_str(pending_raw)?;

    match strategy {
        ConflictResolution::KeepMine => {
            db.with_conn(|conn| {
                conn.execute(
                    "UPDATE notes SET
                        drive_file_id = COALESCE(?1, drive_file_id),
                        last_synced_revision_id = COALESCE(?2, last_synced_revision_id),
                        base_hash = ?3,
                        remote_pending_json = NULL,
                        has_conflict = 0,
                        updated_at = ?4
                     WHERE id = ?5",
                    rusqlite::params![
                        remote.drive_file_id,
                        remote.revision_id,
                        remote.content_hash,
                        now_unix_secs(),
                        note_id,
                    ],
                )?;
                sync_queue::enqueue_in_conn(conn, "note", note_id, "upsert")?;
                Ok(())
            })?;
            notes::get_note(db, note_id)
        }
        ConflictResolution::KeepServer => {
            let mut server_note = remote.clone().into_note(Some(remote.content_hash), false);
            server_note.linked_doc_id = local.linked_doc_id;
            server_note.linked_doc_revision_id = local.linked_doc_revision_id;
            server_note.linked_doc_url = local.linked_doc_url;
            server_note.app_window_title = local.app_window_title;
            notes::apply_remote_note_row(db, &server_note)?;
            sync_queue::mark_done(db, "note", note_id)?;
            notes::get_note(db, note_id)
        }
        ConflictResolution::KeepBoth => {
            // Preserve local copy as a brand-new Conflict Copy note
            let copy_title = if local.title.trim().is_empty() {
                "Conflict Copy".to_string()
            } else {
                format!("{} (Conflict Copy)", local.title)
            };
            notes::create_note(
                db,
                crate::models::CreateNoteInput {
                    title: Some(copy_title),
                    content_json: Some(local.content_json.clone()),
                    content_markdown: Some(local.content_markdown.clone()),
                    plain_text: Some(local.plain_text.clone()),
                    is_lightweight: Some(local.is_lightweight),
                    color_hex: Some(local.color_hex.clone()),
                    texture_id: Some(local.texture_id.clone()),
                    font_family: Some(local.font_family.clone()),
                    font_size: Some(local.font_size),
                    opacity: Some(local.opacity),
                    theme_preset_id: local.theme_preset_id.clone(),
                    tags: Some(local.tags.clone()),
                    is_pinned: Some(local.is_pinned),
                    app_exe: local.app_exe.clone(),
                    app_friendly_name: local.app_friendly_name.clone(),
                    app_window_title: local.app_window_title.clone(),
                    auto_surface: Some(local.auto_surface),
                },
            )?;

            // Apply server version to original note
            let mut server_note = remote.clone().into_note(Some(remote.content_hash), false);
            server_note.linked_doc_id = local.linked_doc_id;
            server_note.linked_doc_revision_id = local.linked_doc_revision_id;
            server_note.linked_doc_url = local.linked_doc_url;
            notes::apply_remote_note_row(db, &server_note)?;
            sync_queue::mark_done(db, "note", note_id)?;
            notes::get_note(db, note_id)
        }
    }
}
