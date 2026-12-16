use std::collections::BTreeSet;

use rusqlite::{params, types::Value, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};

use crate::db::{now_unix_secs, sync_queue, window_state, Database};
use crate::error::{AppError, AppResult};
use crate::models::{
    CreateNoteInput, DistinctFilters, Note, NoteSearchFilter, NoteWithWindowState,
    ProgramFilterOption, UpdateNoteInput,
};

const NOTE_SELECT_COLUMNS: &str = "
    n.id, n.title, n.content_json, n.content_markdown, n.plain_text,
    n.is_lightweight, n.color_hex, n.texture_id, n.font_family, n.font_size,
    n.opacity, n.theme_preset_id, n.is_pinned, n.is_archived, n.tags_json,
    n.app_exe, n.app_friendly_name, n.app_window_title, n.auto_surface,
    n.base_hash, n.local_hash, n.drive_file_id, n.last_synced_revision_id,
    n.remote_pending_json, n.has_conflict, n.linked_doc_id,
    n.linked_doc_revision_id, n.linked_doc_url,
    n.created_at, n.updated_at, n.deleted_at
";

fn row_to_note(row: &Row<'_>) -> rusqlite::Result<Note> {
    let tags_raw: String = row.get(14)?;
    let tags: Vec<String> = serde_json::from_str(&tags_raw).unwrap_or_default();

    Ok(Note {
        id: row.get(0)?,
        title: row.get(1)?,
        content_json: row.get(2)?,
        content_markdown: row.get(3)?,
        plain_text: row.get(4)?,
        is_lightweight: row.get::<_, i64>(5)? != 0,
        color_hex: row.get(6)?,
        texture_id: row.get(7)?,
        font_family: row.get(8)?,
        font_size: row.get(9)?,
        opacity: row.get(10)?,
        theme_preset_id: row.get(11)?,
        is_pinned: row.get::<_, i64>(12)? != 0,
        is_archived: row.get::<_, i64>(13)? != 0,
        tags,
        app_exe: row.get(15)?,
        app_friendly_name: row.get(16)?,
        app_window_title: row.get(17)?,
        auto_surface: row.get::<_, i64>(18)? != 0,
        base_hash: row.get(19)?,
        local_hash: row.get(20)?,
        drive_file_id: row.get(21)?,
        last_synced_revision_id: row.get(22)?,
        remote_pending_json: row.get(23)?,
        has_conflict: row.get::<_, i64>(24)? != 0,
        linked_doc_id: row.get(25)?,
        linked_doc_revision_id: row.get(26)?,
        linked_doc_url: row.get(27)?,
        created_at: row.get(28)?,
        updated_at: row.get(29)?,
        deleted_at: row.get(30)?,
    })
}

/// Computes a deterministic SHA-256 hash over canonical synced note fields (excluding device-only window state).
pub fn compute_note_hash(note: &Note) -> String {
    let canonical = serde_json::json!({
        "title": note.title,
        "contentJson": note.content_json,
        "contentMarkdown": note.content_markdown,
        "plainText": note.plain_text,
        "isLightweight": note.is_lightweight,
        "colorHex": note.color_hex,
        "textureId": note.texture_id,
        "fontFamily": note.font_family,
        "fontSize": note.font_size,
        "opacity": note.opacity,
        "themePresetId": note.theme_preset_id,
        "isPinned": note.is_pinned,
        "isArchived": note.is_archived,
        "tags": note.tags,
        "appExe": note.app_exe,
        "appFriendlyName": note.app_friendly_name,
        "autoSurface": note.auto_surface,
        "deletedAt": note.deleted_at,
    });
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string().as_bytes());
    hex::encode(hasher.finalize())
}

fn plain_text_to_tiptap_json(plain_text: &str) -> String {
    let paragraphs: Vec<serde_json::Value> = if plain_text.is_empty() {
        vec![serde_json::json!({ "type": "paragraph" })]
    } else {
        plain_text
            .split('\n')
            .map(|line| {
                if line.is_empty() {
                    serde_json::json!({ "type": "paragraph" })
                } else {
                    serde_json::json!({
                        "type": "paragraph",
                        "content": [{ "type": "text", "text": line }]
                    })
                }
            })
            .collect()
    };

    serde_json::json!({
        "type": "doc",
        "content": paragraphs
    })
    .to_string()
}

fn normalize_tags(tags: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in tags {
        let trimmed = raw.trim().to_string();
        if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
            out.push(trimmed);
        }
    }
    out
}

fn build_fts_query(raw: &str) -> Option<String> {
    let tokens: Vec<String> = raw
        .split_whitespace()
        .filter_map(|word| {
            let cleaned: String = word
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if cleaned.is_empty() {
                None
            } else {
                Some(format!("\"{cleaned}\"*"))
            }
        })
        .collect();

    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

pub fn create_note(db: &Database, input: CreateNoteInput) -> AppResult<Note> {
    let now = now_unix_secs();
    let id = uuid::Uuid::new_v4().to_string();
    let plain_text = input.plain_text.unwrap_or_default();
    let content_markdown = input
        .content_markdown
        .unwrap_or_else(|| plain_text.clone());
    let content_json = input
        .content_json
        .unwrap_or_else(|| plain_text_to_tiptap_json(&plain_text));
    let tags = normalize_tags(input.tags.unwrap_or_default());

    let mut note = Note {
        id,
        title: input.title.unwrap_or_default(),
        content_json,
        content_markdown,
        plain_text,
        is_lightweight: input.is_lightweight.unwrap_or(false),
        color_hex: input.color_hex.unwrap_or_else(|| "#FEF08A".to_string()),
        texture_id: input.texture_id.unwrap_or_else(|| "none".to_string()),
        font_family: input.font_family.unwrap_or_else(|| "system-ui".to_string()),
        font_size: input.font_size.unwrap_or(14).clamp(10, 32),
        opacity: input.opacity.unwrap_or(1.0).clamp(0.2, 1.0),
        theme_preset_id: input.theme_preset_id,
        is_pinned: input.is_pinned.unwrap_or(false),
        is_archived: false,
        tags,
        app_exe: input.app_exe,
        app_friendly_name: input.app_friendly_name,
        app_window_title: input.app_window_title,
        auto_surface: input.auto_surface.unwrap_or(false),
        base_hash: None,
        local_hash: String::new(),
        drive_file_id: None,
        last_synced_revision_id: None,
        remote_pending_json: None,
        has_conflict: false,
        linked_doc_id: None,
        linked_doc_revision_id: None,
        linked_doc_url: None,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    note.local_hash = compute_note_hash(&note);

    let tags_json = serde_json::to_string(&note.tags)?;

    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO notes (
                id, title, content_json, content_markdown, plain_text,
                is_lightweight, color_hex, texture_id, font_family, font_size,
                opacity, theme_preset_id, is_pinned, is_archived, tags_json,
                app_exe, app_friendly_name, app_window_title, auto_surface,
                base_hash, local_hash, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)",
            params![
                note.id,
                note.title,
                note.content_json,
                note.content_markdown,
                note.plain_text,
                i64::from(note.is_lightweight),
                note.color_hex,
                note.texture_id,
                note.font_family,
                note.font_size,
                note.opacity,
                note.theme_preset_id,
                i64::from(note.is_pinned),
                i64::from(note.is_archived),
                tags_json,
                note.app_exe,
                note.app_friendly_name,
                note.app_window_title,
                i64::from(note.auto_surface),
                note.base_hash,
                note.local_hash,
                note.created_at,
                note.updated_at,
            ],
        )?;

        sync_queue::enqueue_in_conn(conn, "note", &note.id, "upsert")?;
        Ok(())
    })?;

    Ok(note)
}

pub fn get_note_in_conn(conn: &Connection, note_id: &str) -> AppResult<Note> {
    let sql = format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes n WHERE n.id = ?1");
    conn.query_row(&sql, params![note_id], row_to_note)
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => AppError::NotFound(format!("Note {note_id}")),
            other => AppError::Db(other),
        })
}

pub fn get_note(db: &Database, note_id: &str) -> AppResult<Note> {
    db.with_conn(|conn| get_note_in_conn(conn, note_id))
}

pub fn list_notes(db: &Database, filter: &NoteSearchFilter) -> AppResult<Vec<NoteWithWindowState>> {
    db.with_conn(|conn| {
        let mut clauses = vec!["n.deleted_at IS NULL".to_string()];
        let mut bind_values: Vec<Value> = Vec::new();
        let mut use_fts = false;

        if !filter.include_archived.unwrap_or(false) {
            clauses.push("n.is_archived = 0".to_string());
        }

        if let Some(ref raw_query) = filter.query {
            if let Some(fts_query) = build_fts_query(raw_query) {
                use_fts = true;
                clauses.push("notes_fts MATCH ?".to_string());
                bind_values.push(Value::Text(fts_query));
            }
        }

        if filter.pinned_only.unwrap_or(false) {
            clauses.push("n.is_pinned = 1".to_string());
        }

        if let Some(ref color) = filter.color_hex {
            if !color.trim().is_empty() {
                clauses.push("LOWER(n.color_hex) = LOWER(?)".to_string());
                bind_values.push(Value::Text(color.trim().to_string()));
            }
        }

        if let Some(ref exe) = filter.app_exe {
            if !exe.trim().is_empty() {
                clauses.push("LOWER(n.app_exe) = LOWER(?)".to_string());
                bind_values.push(Value::Text(exe.trim().to_string()));
            }
        }

        if filter.mirrored_only.unwrap_or(false) {
            clauses.push("n.linked_doc_id IS NOT NULL".to_string());
        }

        let from_clause = if use_fts {
            "FROM notes n INNER JOIN notes_fts ON notes_fts.rowid = n.rowid"
        } else {
            "FROM notes n"
        };

        let sql = format!(
            "SELECT {NOTE_SELECT_COLUMNS} {from_clause} WHERE {} ORDER BY n.is_pinned DESC, n.updated_at DESC",
            clauses.join(" AND ")
        );

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(bind_values.iter()), row_to_note)?;

        let mut notes = Vec::new();
        for row in rows {
            let note = row?;
            if let Some(ref required_tag) = filter.tag {
                let req = required_tag.trim().to_lowercase();
                if !req.is_empty() && !note.tags.iter().any(|t| t.to_lowercase() == req) {
                    continue;
                }
            }
            let ws = window_state::get_window_state_in_conn(conn, &note.id)?;
            notes.push(NoteWithWindowState {
                note,
                window_state: ws,
            });
        }
        Ok(notes)
    })
}

pub fn update_note(db: &Database, note_id: &str, patch: UpdateNoteInput) -> AppResult<Note> {
    db.with_conn(|conn| {
        let mut note = get_note_in_conn(conn, note_id)?;

        if let Some(title) = patch.title {
            note.title = title;
        }
        if let Some(plain_text) = patch.plain_text {
            note.plain_text = plain_text;
            let preserve = patch.preserve_rich.unwrap_or(false);
            if !preserve {
                if patch.content_markdown.is_none() {
                    note.content_markdown = note.plain_text.clone();
                }
                if patch.content_json.is_none() {
                    note.content_json = plain_text_to_tiptap_json(&note.plain_text);
                }
            }
        }
        if let Some(content_markdown) = patch.content_markdown {
            note.content_markdown = content_markdown;
        }
        if let Some(content_json) = patch.content_json {
            note.content_json = content_json;
        }
        if let Some(is_lightweight) = patch.is_lightweight {
            note.is_lightweight = is_lightweight;
        }
        if let Some(color_hex) = patch.color_hex {
            note.color_hex = color_hex;
        }
        if let Some(texture_id) = patch.texture_id {
            note.texture_id = texture_id;
        }
        if let Some(font_family) = patch.font_family {
            note.font_family = font_family;
        }
        if let Some(font_size) = patch.font_size {
            note.font_size = font_size.clamp(10, 32);
        }
        if let Some(opacity) = patch.opacity {
            note.opacity = opacity.clamp(0.2, 1.0);
        }
        if let Some(theme_preset_id) = patch.theme_preset_id {
            note.theme_preset_id = theme_preset_id;
        }
        if let Some(is_pinned) = patch.is_pinned {
            note.is_pinned = is_pinned;
        }
        if let Some(is_archived) = patch.is_archived {
            note.is_archived = is_archived;
        }
        if let Some(tags) = patch.tags {
            note.tags = normalize_tags(tags);
        }
        if let Some(app_exe) = patch.app_exe {
            note.app_exe = app_exe;
        }
        if let Some(app_friendly_name) = patch.app_friendly_name {
            note.app_friendly_name = app_friendly_name;
        }
        if let Some(auto_surface) = patch.auto_surface {
            note.auto_surface = auto_surface;
        }

        note.updated_at = now_unix_secs();
        note.local_hash = compute_note_hash(&note);
        let tags_json = serde_json::to_string(&note.tags)?;

        conn.execute(
            "UPDATE notes SET
                title = ?1,
                content_json = ?2,
                content_markdown = ?3,
                plain_text = ?4,
                is_lightweight = ?5,
                color_hex = ?6,
                texture_id = ?7,
                font_family = ?8,
                font_size = ?9,
                opacity = ?10,
                theme_preset_id = ?11,
                is_pinned = ?12,
                is_archived = ?13,
                tags_json = ?14,
                app_exe = ?15,
                app_friendly_name = ?16,
                auto_surface = ?17,
                local_hash = ?18,
                updated_at = ?19
            WHERE id = ?20",
            params![
                note.title,
                note.content_json,
                note.content_markdown,
                note.plain_text,
                i64::from(note.is_lightweight),
                note.color_hex,
                note.texture_id,
                note.font_family,
                note.font_size,
                note.opacity,
                note.theme_preset_id,
                i64::from(note.is_pinned),
                i64::from(note.is_archived),
                tags_json,
                note.app_exe,
                note.app_friendly_name,
                i64::from(note.auto_surface),
                note.local_hash,
                note.updated_at,
                note.id,
            ],
        )?;

        sync_queue::enqueue_in_conn(conn, "note", &note.id, "upsert")?;
        Ok(note)
    })
}

pub fn flatten_note_to_plain_text(db: &Database, note_id: &str) -> AppResult<Note> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        let mut note = get_note_in_conn(conn, note_id)?;
        note.content_markdown = note.plain_text.clone();
        note.content_json = plain_text_to_tiptap_json(&note.plain_text);
        note.is_lightweight = true;
        note.updated_at = now;
        note.local_hash = compute_note_hash(&note);

        conn.execute(
            "UPDATE notes SET
                content_json = ?1,
                content_markdown = ?2,
                is_lightweight = 1,
                local_hash = ?3,
                updated_at = ?4
            WHERE id = ?5",
            params![
                note.content_json,
                note.content_markdown,
                note.local_hash,
                note.updated_at,
                note.id,
            ],
        )?;
        conn.execute("DELETE FROM note_media WHERE note_id = ?1", params![note.id])?;
        sync_queue::enqueue_in_conn(conn, "note", &note.id, "upsert")?;
        Ok(note)
    })
}

pub fn soft_delete_note(db: &Database, note_id: &str) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        let mut note = get_note_in_conn(conn, note_id)?;
        note.deleted_at = Some(now);
        note.updated_at = now;
        note.local_hash = compute_note_hash(&note);

        conn.execute(
            "UPDATE notes SET deleted_at = ?1, updated_at = ?2, local_hash = ?3 WHERE id = ?4",
            params![now, now, note.local_hash, note_id],
        )?;
        conn.execute(
            "UPDATE local_window_state SET is_open = 0, updated_at = ?1 WHERE note_id = ?2",
            params![now, note_id],
        )?;
        sync_queue::enqueue_in_conn(conn, "note", note_id, "delete")?;
        Ok(())
    })
}

pub fn restore_note(db: &Database, note_id: &str) -> AppResult<Note> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        let mut note = get_note_in_conn(conn, note_id)?;
        note.deleted_at = None;
        note.updated_at = now;
        note.local_hash = compute_note_hash(&note);

        conn.execute(
            "UPDATE notes SET deleted_at = NULL, updated_at = ?1, local_hash = ?2 WHERE id = ?3",
            params![now, note.local_hash, note_id],
        )?;
        sync_queue::enqueue_in_conn(conn, "note", note_id, "upsert")?;
        Ok(note)
    })
}

pub fn duplicate_note(db: &Database, note_id: &str) -> AppResult<Note> {
    let source = get_note(db, note_id)?;
    let title = if source.title.trim().is_empty() {
        "Copy of Note".to_string()
    } else {
        format!("{} (Copy)", source.title)
    };
    create_note(
        db,
        CreateNoteInput {
            title: Some(title),
            content_json: Some(source.content_json),
            content_markdown: Some(source.content_markdown),
            plain_text: Some(source.plain_text),
            is_lightweight: Some(source.is_lightweight),
            color_hex: Some(source.color_hex),
            texture_id: Some(source.texture_id),
            font_family: Some(source.font_family),
            font_size: Some(source.font_size),
            opacity: Some(source.opacity),
            theme_preset_id: source.theme_preset_id,
            tags: Some(source.tags),
            is_pinned: Some(false),
            app_exe: source.app_exe,
            app_friendly_name: source.app_friendly_name,
            app_window_title: source.app_window_title,
            auto_surface: Some(source.auto_surface),
        },
    )
}

pub fn list_distinct_filters(db: &Database) -> AppResult<DistinctFilters> {
    db.with_conn(|conn| {
        let mut colors = BTreeSet::new();
        let mut tags = BTreeSet::new();
        let mut programs: Vec<ProgramFilterOption> = Vec::new();
        let mut seen_exes = BTreeSet::new();

        let mut stmt = conn.prepare(
            "SELECT color_hex, tags_json, app_exe, app_friendly_name
             FROM notes
             WHERE deleted_at IS NULL AND is_archived = 0",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;

        for row in rows {
            let (color, tags_json, exe_opt, friendly_opt) = row?;
            colors.insert(color.to_uppercase());
            if let Ok(parsed_tags) = serde_json::from_str::<Vec<String>>(&tags_json) {
                for t in parsed_tags {
                    if !t.trim().is_empty() {
                        tags.insert(t);
                    }
                }
            }
            if let Some(exe) = exe_opt {
                let key = exe.to_lowercase();
                if !key.is_empty() && seen_exes.insert(key) {
                    programs.push(ProgramFilterOption {
                        friendly_name: friendly_opt.unwrap_or_else(|| exe.clone()),
                        exe,
                    });
                }
            }
        }

        programs.sort_by_key(|a| a.friendly_name.to_lowercase());

        Ok(DistinctFilters {
            colors: colors.into_iter().collect(),
            tags: tags.into_iter().collect(),
            programs,
        })
    })
}

pub fn count_active_notes(db: &Database) -> AppResult<i64> {
    db.with_conn(|conn| {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )?;
        Ok(count)
    })
}

pub fn list_auto_surface_notes(db: &Database) -> AppResult<Vec<(String, String)>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, app_exe
             FROM notes
             WHERE deleted_at IS NULL
               AND is_archived = 0
               AND auto_surface = 1
               AND app_exe IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

pub fn list_all_notes_for_sync(db: &Database) -> AppResult<Vec<Note>> {
    db.with_conn(|conn| {
        let sql = format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes n ORDER BY n.updated_at ASC");
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_note)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn get_note_optional(db: &Database, note_id: &str) -> AppResult<Option<Note>> {
    db.with_conn(|conn| {
        let sql = format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes n WHERE n.id = ?1");
        let res = conn
            .query_row(&sql, params![note_id], row_to_note)
            .optional()?;
        Ok(res)
    })
}

pub fn get_note_by_drive_file_id(db: &Database, drive_file_id: &str) -> AppResult<Option<Note>> {
    db.with_conn(|conn| {
        let sql = format!("SELECT {NOTE_SELECT_COLUMNS} FROM notes n WHERE n.drive_file_id = ?1");
        let res = conn
            .query_row(&sql, params![drive_file_id], row_to_note)
            .optional()?;
        Ok(res)
    })
}

pub fn update_note_sync_state(
    db: &Database,
    note_id: &str,
    drive_file_id: Option<&str>,
    last_synced_revision_id: Option<&str>,
    base_hash: Option<&str>,
    remote_pending_json: Option<&str>,
    has_conflict: bool,
) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE notes SET
                drive_file_id = COALESCE(?1, drive_file_id),
                last_synced_revision_id = COALESCE(?2, last_synced_revision_id),
                base_hash = COALESCE(?3, base_hash),
                remote_pending_json = ?4,
                has_conflict = ?5
             WHERE id = ?6",
            params![
                drive_file_id,
                last_synced_revision_id,
                base_hash,
                remote_pending_json,
                i64::from(has_conflict),
                note_id,
            ],
        )?;
        Ok(())
    })
}

pub fn update_note_linked_doc(
    db: &Database,
    note_id: &str,
    doc_id: &str,
    revision_id: Option<&str>,
    doc_url: &str,
) -> AppResult<Note> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE notes SET
                linked_doc_id = ?1,
                linked_doc_revision_id = ?2,
                linked_doc_url = ?3,
                updated_at = ?4
             WHERE id = ?5",
            params![doc_id, revision_id, doc_url, now, note_id],
        )?;
        get_note_in_conn(conn, note_id)
    })
}

/// Inserts or updates a note from a remote sync payload WITHOUT enqueueing `sync_queue`.
pub fn apply_remote_note_row(db: &Database, note: &Note) -> AppResult<()> {
    let tags_json = serde_json::to_string(&note.tags)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO notes (
                id, title, content_json, content_markdown, plain_text,
                is_lightweight, color_hex, texture_id, font_family, font_size,
                opacity, theme_preset_id, is_pinned, is_archived, tags_json,
                app_exe, app_friendly_name, app_window_title, auto_surface,
                base_hash, local_hash, drive_file_id, last_synced_revision_id,
                remote_pending_json, has_conflict,
                linked_doc_id, linked_doc_revision_id, linked_doc_url,
                created_at, updated_at, deleted_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14, ?15,
                ?16, ?17, ?18, ?19,
                ?20, ?21, ?22, ?23,
                ?24, ?25,
                ?26, ?27, ?28,
                ?29, ?30, ?31
             )
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                content_json = excluded.content_json,
                content_markdown = excluded.content_markdown,
                plain_text = excluded.plain_text,
                is_lightweight = excluded.is_lightweight,
                color_hex = excluded.color_hex,
                texture_id = excluded.texture_id,
                font_family = excluded.font_family,
                font_size = excluded.font_size,
                opacity = excluded.opacity,
                theme_preset_id = excluded.theme_preset_id,
                is_pinned = excluded.is_pinned,
                is_archived = excluded.is_archived,
                tags_json = excluded.tags_json,
                app_exe = excluded.app_exe,
                app_friendly_name = excluded.app_friendly_name,
                auto_surface = excluded.auto_surface,
                base_hash = excluded.base_hash,
                local_hash = excluded.local_hash,
                drive_file_id = excluded.drive_file_id,
                last_synced_revision_id = excluded.last_synced_revision_id,
                remote_pending_json = excluded.remote_pending_json,
                has_conflict = excluded.has_conflict,
                updated_at = excluded.updated_at,
                deleted_at = excluded.deleted_at",
            params![
                note.id,
                note.title,
                note.content_json,
                note.content_markdown,
                note.plain_text,
                i64::from(note.is_lightweight),
                note.color_hex,
                note.texture_id,
                note.font_family,
                note.font_size,
                note.opacity,
                note.theme_preset_id,
                i64::from(note.is_pinned),
                i64::from(note.is_archived),
                tags_json,
                note.app_exe,
                note.app_friendly_name,
                note.app_window_title,
                i64::from(note.auto_surface),
                note.base_hash,
                note.local_hash,
                note.drive_file_id,
                note.last_synced_revision_id,
                note.remote_pending_json,
                i64::from(note.has_conflict),
                note.linked_doc_id,
                note.linked_doc_revision_id,
                note.linked_doc_url,
                note.created_at,
                note.updated_at,
                note.deleted_at,
            ],
        )?;
        Ok(())
    })
}
