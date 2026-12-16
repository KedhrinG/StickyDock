use rusqlite::{params, Connection, OptionalExtension};

use crate::db::{now_unix_secs, Database};
use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct SyncQueueEntry {
    pub id: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub op: String,
    pub retry_count: i64,
    pub next_retry_at: i64,
    pub last_error: Option<String>,
    pub created_at: i64,
}

pub fn enqueue_in_conn(
    conn: &Connection,
    entity_type: &str,
    entity_id: &str,
    op: &str,
) -> AppResult<()> {
    let now = now_unix_secs();
    conn.execute(
        "INSERT INTO sync_queue (entity_type, entity_id, op, retry_count, next_retry_at, last_error, created_at)
         VALUES (?1, ?2, ?3, 0, 0, NULL, ?4)
         ON CONFLICT(entity_type, entity_id) DO UPDATE SET
            op = excluded.op,
            retry_count = 0,
            next_retry_at = 0,
            last_error = NULL",
        params![entity_type, entity_id, op, now],
    )?;
    Ok(())
}

pub fn pending_count(db: &Database) -> AppResult<i64> {
    db.with_conn(|conn| {
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM sync_queue", [], |row| row.get(0))?;
        Ok(count)
    })
}

pub fn list_due_items(db: &Database, now: i64) -> AppResult<Vec<SyncQueueEntry>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, entity_type, entity_id, op, retry_count, next_retry_at, last_error, created_at
             FROM sync_queue
             WHERE next_retry_at <= ?1
             ORDER BY CASE entity_type WHEN 'media' THEN 0 WHEN 'theme_preset' THEN 1 ELSE 2 END, id ASC",
        )?;
        let rows = stmt.query_map(params![now], |row| {
            Ok(SyncQueueEntry {
                id: row.get(0)?,
                entity_type: row.get(1)?,
                entity_id: row.get(2)?,
                op: row.get(3)?,
                retry_count: row.get(4)?,
                next_retry_at: row.get(5)?,
                last_error: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    })
}

pub fn mark_done(db: &Database, entity_type: &str, entity_id: &str) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "DELETE FROM sync_queue WHERE entity_type = ?1 AND entity_id = ?2",
            params![entity_type, entity_id],
        )?;
        Ok(())
    })
}

pub fn compute_backoff_secs(retry_count: i64) -> i64 {
    let shift = retry_count.clamp(0, 10) as u32;
    (15i64.saturating_mul(1i64 << shift)).min(3600)
}

pub fn mark_retry_backoff(
    db: &Database,
    entity_type: &str,
    entity_id: &str,
    err_msg: &str,
    now: i64,
) -> AppResult<i64> {
    db.with_conn(|conn| {
        let current_retry: i64 = conn
            .query_row(
                "SELECT retry_count FROM sync_queue WHERE entity_type = ?1 AND entity_id = ?2",
                params![entity_type, entity_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let next_retry = current_retry + 1;
        let delay = compute_backoff_secs(current_retry);
        let next_at = now + delay;
        conn.execute(
            "UPDATE sync_queue
             SET retry_count = ?1, next_retry_at = ?2, last_error = ?3
             WHERE entity_type = ?4 AND entity_id = ?5",
            params![next_retry, next_at, err_msg, entity_type, entity_id],
        )?;
        Ok(next_at)
    })
}

pub fn get_sync_meta(db: &Database, key: &str) -> AppResult<Option<String>> {
    db.with_conn(|conn| {
        let val = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(val)
    })
}

pub fn set_sync_meta(db: &Database, key: &str, value: &str) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO sync_meta (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now],
        )?;
        Ok(())
    })
}

/// Purges soft-deleted note tombstones older than `cutoff_unix_secs` (30 days)
/// that are no longer queued for remote deletion.
pub fn purge_old_tombstones(db: &Database, cutoff_unix_secs: i64) -> AppResult<usize> {
    db.with_conn(|conn| {
        let purged = conn.execute(
            "DELETE FROM notes
             WHERE deleted_at IS NOT NULL
               AND deleted_at < ?1
               AND id NOT IN (SELECT entity_id FROM sync_queue WHERE entity_type = 'note')",
            params![cutoff_unix_secs],
        )?;
        Ok(purged)
    })
}
