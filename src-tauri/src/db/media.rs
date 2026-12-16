use rusqlite::{params, OptionalExtension};

use crate::db::{sync_queue, Database};
use crate::error::AppResult;
use crate::models::MediaAsset;

pub fn upsert_media_asset(db: &Database, asset: &MediaAsset) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO media_assets (
                sha256, ext, mime_type, byte_size, width, height, poster_sha256, is_encrypted, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(sha256) DO UPDATE SET
                poster_sha256 = COALESCE(excluded.poster_sha256, media_assets.poster_sha256),
                is_encrypted = excluded.is_encrypted",
            params![
                asset.sha256,
                asset.ext,
                asset.mime_type,
                asset.byte_size,
                asset.width,
                asset.height,
                asset.poster_sha256,
                i64::from(asset.is_encrypted),
                asset.created_at,
            ],
        )?;
        sync_queue::enqueue_in_conn(conn, "media", &asset.sha256, "upsert")?;
        Ok(())
    })
}

pub fn get_media_asset(db: &Database, sha256: &str) -> AppResult<Option<MediaAsset>> {
    db.with_conn(|conn| {
        let res = conn
            .query_row(
                "SELECT sha256, ext, mime_type, byte_size, width, height, poster_sha256, is_encrypted, created_at
                 FROM media_assets
                 WHERE sha256 = ?1",
                params![sha256],
                |row| {
                    Ok(MediaAsset {
                        sha256: row.get(0)?,
                        ext: row.get(1)?,
                        mime_type: row.get(2)?,
                        byte_size: row.get(3)?,
                        width: row.get(4)?,
                        height: row.get(5)?,
                        poster_sha256: row.get(6)?,
                        is_encrypted: row.get::<_, i64>(7)? != 0,
                        created_at: row.get(8)?,
                    })
                },
            )
            .optional()?;
        Ok(res)
    })
}

pub fn link_note_media(db: &Database, note_id: &str, media_sha256: &str) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT OR IGNORE INTO note_media (note_id, media_sha256) VALUES (?1, ?2)",
            params![note_id, media_sha256],
        )?;
        Ok(())
    })
}

pub fn sync_note_media_links(db: &Database, note_id: &str, hashes: &[String]) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM note_media WHERE note_id = ?1", params![note_id])?;
        for hash in hashes {
            if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
                let exists: bool = conn
                    .query_row(
                        "SELECT 1 FROM media_assets WHERE sha256 = ?1",
                        params![hash],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false);
                if exists {
                    conn.execute(
                        "INSERT OR IGNORE INTO note_media (note_id, media_sha256) VALUES (?1, ?2)",
                        params![note_id, hash],
                    )?;
                }
            }
        }
        Ok(())
    })
}

pub fn list_media_for_note(db: &Database, note_id: &str) -> AppResult<Vec<MediaAsset>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT m.sha256, m.ext, m.mime_type, m.byte_size, m.width, m.height, m.poster_sha256, m.is_encrypted, m.created_at
             FROM media_assets m
             INNER JOIN note_media nm ON nm.media_sha256 = m.sha256
             WHERE nm.note_id = ?1",
        )?;
        let rows = stmt.query_map(params![note_id], |row| {
            Ok(MediaAsset {
                sha256: row.get(0)?,
                ext: row.get(1)?,
                mime_type: row.get(2)?,
                byte_size: row.get(3)?,
                width: row.get(4)?,
                height: row.get(5)?,
                poster_sha256: row.get(6)?,
                is_encrypted: row.get::<_, i64>(7)? != 0,
                created_at: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn get_media_drive_id(db: &Database, sha256: &str) -> AppResult<Option<String>> {
    db.with_conn(|conn| {
        let id: Option<String> = conn
            .query_row(
                "SELECT drive_file_id FROM media_assets WHERE sha256 = ?1",
                params![sha256],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok(id)
    })
}

pub fn set_media_drive_id(db: &Database, sha256: &str, drive_file_id: &str) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE media_assets SET drive_file_id = ?1 WHERE sha256 = ?2",
            params![drive_file_id, sha256],
        )?;
        Ok(())
    })
}
