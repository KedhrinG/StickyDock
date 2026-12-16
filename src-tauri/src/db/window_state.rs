use rusqlite::{params, Connection, OptionalExtension};

use crate::db::{now_unix_secs, Database};
use crate::error::AppResult;
use crate::models::{LocalWindowState, ZLayer};

pub fn get_window_state_in_conn(
    conn: &Connection,
    note_id: &str,
) -> AppResult<Option<LocalWindowState>> {
    let res = conn
        .query_row(
            "SELECT note_id, is_open, x, y, width, height, expanded_height, monitor_id, z_layer, is_rolled_up, updated_at
             FROM local_window_state
             WHERE note_id = ?1",
            params![note_id],
            |row| {
                let z_str: String = row.get(8)?;
                Ok(LocalWindowState {
                    note_id: row.get(0)?,
                    is_open: row.get::<_, i64>(1)? != 0,
                    x: row.get(2)?,
                    y: row.get(3)?,
                    width: row.get(4)?,
                    height: row.get(5)?,
                    expanded_height: row.get(6)?,
                    monitor_id: row.get(7)?,
                    z_layer: ZLayer::from_db(&z_str),
                    is_rolled_up: row.get::<_, i64>(9)? != 0,
                    updated_at: row.get(10)?,
                })
            },
        )
        .optional()?;
    Ok(res)
}

pub fn get_window_state(db: &Database, note_id: &str) -> AppResult<Option<LocalWindowState>> {
    db.with_conn(|conn| get_window_state_in_conn(conn, note_id))
}

pub fn upsert_window_state(db: &Database, state: &LocalWindowState) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO local_window_state (
                note_id, is_open, x, y, width, height, expanded_height, monitor_id, z_layer, is_rolled_up, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(note_id) DO UPDATE SET
                is_open = excluded.is_open,
                x = excluded.x,
                y = excluded.y,
                width = excluded.width,
                height = excluded.height,
                expanded_height = excluded.expanded_height,
                monitor_id = excluded.monitor_id,
                z_layer = excluded.z_layer,
                is_rolled_up = excluded.is_rolled_up,
                updated_at = excluded.updated_at",
            params![
                state.note_id,
                i64::from(state.is_open),
                state.x,
                state.y,
                state.width,
                state.height,
                state.expanded_height,
                state.monitor_id,
                state.z_layer.as_str(),
                i64::from(state.is_rolled_up),
                now,
            ],
        )?;
        Ok(())
    })
}

pub fn set_window_open(db: &Database, note_id: &str, is_open: bool) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE local_window_state SET is_open = ?1, updated_at = ?2 WHERE note_id = ?3",
            params![i64::from(is_open), now, note_id],
        )?;
        Ok(())
    })
}

pub fn list_open_window_states(db: &Database) -> AppResult<Vec<LocalWindowState>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT l.note_id, l.is_open, l.x, l.y, l.width, l.height, l.expanded_height, l.monitor_id, l.z_layer, l.is_rolled_up, l.updated_at
             FROM local_window_state l
             INNER JOIN notes n ON n.id = l.note_id
             WHERE l.is_open = 1 AND n.deleted_at IS NULL AND n.is_archived = 0
             ORDER BY l.updated_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let z_str: String = row.get(8)?;
            Ok(LocalWindowState {
                note_id: row.get(0)?,
                is_open: row.get::<_, i64>(1)? != 0,
                x: row.get(2)?,
                y: row.get(3)?,
                width: row.get(4)?,
                height: row.get(5)?,
                expanded_height: row.get(6)?,
                monitor_id: row.get(7)?,
                z_layer: ZLayer::from_db(&z_str),
                is_rolled_up: row.get::<_, i64>(9)? != 0,
                updated_at: row.get(10)?,
            })
        })?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    })
}

pub fn list_all_window_states(db: &Database) -> AppResult<Vec<LocalWindowState>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT l.note_id, l.is_open, l.x, l.y, l.width, l.height, l.expanded_height, l.monitor_id, l.z_layer, l.is_rolled_up, l.updated_at
             FROM local_window_state l
             INNER JOIN notes n ON n.id = l.note_id
             WHERE n.deleted_at IS NULL AND n.is_archived = 0
             ORDER BY l.updated_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let z_str: String = row.get(8)?;
            Ok(LocalWindowState {
                note_id: row.get(0)?,
                is_open: row.get::<_, i64>(1)? != 0,
                x: row.get(2)?,
                y: row.get(3)?,
                width: row.get(4)?,
                height: row.get(5)?,
                expanded_height: row.get(6)?,
                monitor_id: row.get(7)?,
                z_layer: ZLayer::from_db(&z_str),
                is_rolled_up: row.get::<_, i64>(9)? != 0,
                updated_at: row.get(10)?,
            })
        })?;

        let mut list = Vec::new();
        for row in rows {
            list.push(row?);
        }
        Ok(list)
    })
}
