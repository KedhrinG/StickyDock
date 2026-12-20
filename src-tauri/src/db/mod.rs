pub mod media;
pub mod notes;
pub mod settings;
pub mod sync_queue;
pub mod window_state;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use rusqlite::Connection;

use crate::error::{AppError, AppResult};

const SCHEMA_SQL: &str = include_str!("../../sql/schema.sql");

/// Thread-safe SQLite/SQLCipher database wrapper.
/// Holds `Option<Connection>` so locking the vault in Phase 2 can cleanly close and drop the DB handle.
pub struct Database {
    conn: Mutex<Option<Connection>>,
    is_encrypted: Mutex<bool>,
}

impl Database {
    /// Opens a file-backed SQLite/SQLCipher database, optionally applying a 256-bit hex key (`PRAGMA key`),
    /// enforces WAL mode + foreign keys, and applies `schema.sql`.
    pub fn open(path: &Path, key_hex: Option<&str>) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::configure_and_migrate(&conn, key_hex)?;
        Ok(Self {
            conn: Mutex::new(Some(conn)),
            is_encrypted: Mutex::new(key_hex.is_some()),
        })
    }

    /// Opens an in-memory database for unit tests.
    #[cfg(test)]
    pub fn open_in_memory(key_hex: Option<&str>) -> AppResult<Self> {
        let conn = Connection::open_in_memory()?;
        Self::configure_and_migrate(&conn, key_hex)?;
        Ok(Self {
            conn: Mutex::new(Some(conn)),
            is_encrypted: Mutex::new(key_hex.is_some()),
        })
    }

    fn configure_and_migrate(conn: &Connection, key_hex: Option<&str>) -> AppResult<()> {
        if let Some(hex_key) = key_hex {
            if hex_key.len() != 64 || !hex_key.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(AppError::InvalidInput(
                    "SQLCipher raw key must be 64 hexadecimal characters".to_string(),
                ));
            }
            conn.pragma_update(None, "key", format!("x'{hex_key}'"))?;
        }

        // Verify database readability before running migrations (catches wrong key immediately)
        conn.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA busy_timeout = 5000;",
        )?;

        conn.execute_batch(SCHEMA_SQL)?;
        conn.execute(
            "UPDATE theme_presets SET opacity = 1.0 WHERE opacity < 1.0",
            [],
        )?;
        Ok(())
    }

    /// Creates a locked database handle (no open SQLite connection) for encrypted vault startup.
    pub fn new_locked() -> Self {
        Self {
            conn: Mutex::new(None),
            is_encrypted: Mutex::new(true),
        }
    }

    /// Reopens a closed/locked database handle with an optional 64-hex-char SQLCipher key.
    pub fn reopen(&self, path: &Path, key_hex: Option<&str>) -> AppResult<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        Self::configure_and_migrate(&conn, key_hex)?;
        let mut conn_guard = self.conn.lock();
        *conn_guard = Some(conn);
        *self.is_encrypted.lock() = key_hex.is_some();
        Ok(())
    }

    /// Atomically migrates an open plaintext SQLite database into a SQLCipher AES-256 encrypted database.
    pub fn migrate_to_encrypted(&self, db_path: &Path, dek_hex: &str) -> AppResult<()> {
        if dek_hex.len() != 64 || !dek_hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AppError::InvalidInput(
                "SQLCipher DEK must be 64 hexadecimal characters".to_string(),
            ));
        }

        let tmp_path = sidecar_path(db_path, ".enc.tmp");
        let bak_path = sidecar_path(db_path, ".bak");
        remove_db_and_sidecars(&tmp_path);
        remove_db_and_sidecars(&bak_path);

        let expected_count: i64 = self.with_conn(|conn| {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?;
            let tmp_str = tmp_path.to_string_lossy().to_string();
            let key_expr = format!("x'{dek_hex}'");
            conn.execute(
                "ATTACH DATABASE ?1 AS encrypted KEY ?2",
                rusqlite::params![tmp_str, key_expr],
            )?;
            let export_res = conn
                .query_row("SELECT sqlcipher_export('encrypted')", [], |_| Ok(()))
                .and_then(|_| conn.execute_batch("DETACH DATABASE encrypted;"));
            if let Err(err) = export_res {
                let _ = conn.execute_batch("DETACH DATABASE encrypted;");
                remove_db_and_sidecars(&tmp_path);
                return Err(AppError::Db(err));
            }
            Ok(count)
        })?;

        // Verify the exported encrypted DB is readable with the DEK and preserves all notes
        {
            let verify_db = Database::open(&tmp_path, Some(dek_hex))?;
            let actual_count: i64 = verify_db.with_conn(|c| {
                Ok(c.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?)
            })?;
            if actual_count != expected_count {
                remove_db_and_sidecars(&tmp_path);
                return Err(AppError::Security(
                    "Encrypted database verification count mismatch".to_string(),
                ));
            }
        }

        // Drop active connection and swap files atomically
        self.close();
        remove_sidecars_only(db_path);
        remove_sidecars_only(&tmp_path);

        if db_path.exists() {
            std::fs::rename(db_path, &bak_path)?;
        }
        if let Err(err) = std::fs::rename(&tmp_path, db_path) {
            if bak_path.exists() {
                let _ = std::fs::rename(&bak_path, db_path);
            }
            return Err(AppError::Io(err));
        }

        if let Err(err) = self.reopen(db_path, Some(dek_hex)) {
            remove_db_and_sidecars(db_path);
            if bak_path.exists() {
                let _ = std::fs::rename(&bak_path, db_path);
                let _ = self.reopen(db_path, None);
            }
            return Err(err);
        }

        remove_db_and_sidecars(&bak_path);
        Ok(())
    }

    /// Atomically migrates an open SQLCipher encrypted database back to plaintext SQLite.
    pub fn migrate_to_plaintext(&self, db_path: &Path) -> AppResult<()> {
        let tmp_path = sidecar_path(db_path, ".plain.tmp");
        let bak_path = sidecar_path(db_path, ".bak");
        remove_db_and_sidecars(&tmp_path);
        remove_db_and_sidecars(&bak_path);

        let expected_count: i64 = self.with_conn(|conn| {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?;
            let tmp_str = tmp_path.to_string_lossy().to_string();
            conn.execute(
                "ATTACH DATABASE ?1 AS plaintext KEY ''",
                rusqlite::params![tmp_str],
            )?;
            let export_res = conn
                .query_row("SELECT sqlcipher_export('plaintext')", [], |_| Ok(()))
                .and_then(|_| conn.execute_batch("DETACH DATABASE plaintext;"));
            if let Err(err) = export_res {
                let _ = conn.execute_batch("DETACH DATABASE plaintext;");
                remove_db_and_sidecars(&tmp_path);
                return Err(AppError::Db(err));
            }
            Ok(count)
        })?;

        {
            let verify_db = Database::open(&tmp_path, None)?;
            let actual_count: i64 = verify_db.with_conn(|c| {
                Ok(c.query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))?)
            })?;
            if actual_count != expected_count {
                remove_db_and_sidecars(&tmp_path);
                return Err(AppError::Security(
                    "Plaintext database verification count mismatch".to_string(),
                ));
            }
        }

        self.close();
        remove_sidecars_only(db_path);
        remove_sidecars_only(&tmp_path);

        if db_path.exists() {
            std::fs::rename(db_path, &bak_path)?;
        }
        if let Err(err) = std::fs::rename(&tmp_path, db_path) {
            if bak_path.exists() {
                let _ = std::fs::rename(&bak_path, db_path);
            }
            return Err(AppError::Io(err));
        }

        if let Err(err) = self.reopen(db_path, None) {
            remove_db_and_sidecars(db_path);
            if bak_path.exists() {
                let _ = std::fs::rename(&bak_path, db_path);
            }
            return Err(err);
        }

        remove_db_and_sidecars(&bak_path);
        Ok(())
    }

    /// Executes a closure with an exclusive lock on the active database connection.
    pub fn with_conn<F, T>(&self, f: F) -> AppResult<T>
    where
        F: FnOnce(&Connection) -> AppResult<T>,
    {
        let guard = self.conn.lock();
        let conn = guard.as_ref().ok_or(AppError::VaultLocked)?;
        f(conn)
    }

    /// Closes and drops the database connection (used when locking the vault).
    pub fn close(&self) {
        let mut guard = self.conn.lock();
        *guard = None;
    }

    pub fn is_open(&self) -> bool {
        self.conn.lock().is_some()
    }

    pub fn is_encrypted(&self) -> bool {
        *self.is_encrypted.lock()
    }

    pub fn cipher_version(&self) -> AppResult<String> {
        self.with_conn(|conn| {
            let version: Option<String> = conn
                .query_row("PRAGMA cipher_version", [], |row| row.get(0))
                .ok();
            Ok(version.unwrap_or_default())
        })
    }

    pub fn journal_mode(&self) -> AppResult<String> {
        self.with_conn(|conn| {
            let mode: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
            Ok(mode)
        })
    }
}

pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sidecar_path(base: &Path, suffix: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{}{}", base.display(), suffix))
}

fn remove_sidecars_only(db_path: &Path) {
    let _ = std::fs::remove_file(sidecar_path(db_path, "-wal"));
    let _ = std::fs::remove_file(sidecar_path(db_path, "-shm"));
}

fn remove_db_and_sidecars(db_path: &Path) {
    let _ = std::fs::remove_file(db_path);
    remove_sidecars_only(db_path);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{CreateNoteInput, LocalWindowState, NoteSearchFilter, UpdateNoteInput, ZLayer};

    #[test]
    fn test_sqlcipher_active_and_wal() {
        let dir = std::env::temp_dir().join(format!("stickydock_test_wal_{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("test.db");

        let db = Database::open(&db_path, None).expect("open unencrypted db");
        let cipher = db.cipher_version().expect("cipher_version");
        let journal = db.journal_mode().expect("journal_mode");

        assert!(
            !cipher.is_empty(),
            "SQLCipher cipher_version must be non-empty"
        );
        assert_eq!(journal.to_lowercase(), "wal");

        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_sqlcipher_encryption_enforced() {
        let dir = std::env::temp_dir().join(format!("stickydock_test_enc_{}", uuid::Uuid::new_v4()));
        let db_path = dir.join("encrypted.db");
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

        {
            let db = Database::open(&db_path, Some(key)).expect("open encrypted db");
            notes::create_note(
                &db,
                CreateNoteInput {
                    title: Some("Secret Note".into()),
                    plain_text: Some("Confidential body".into()),
                    ..Default::default()
                },
            )
            .expect("create note in encrypted db");
        }

        // Opening without key must fail
        let wrong = Database::open(&db_path, None);
        assert!(wrong.is_err(), "Opening SQLCipher DB without key must fail");

        // Opening with wrong key must fail
        let bad_key = "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff";
        let wrong_key_res = Database::open(&db_path, Some(bad_key));
        assert!(wrong_key_res.is_err(), "Opening SQLCipher DB with wrong key must fail");

        // Opening with correct key succeeds
        let ok_db = Database::open(&db_path, Some(key)).expect("reopen with valid key");
        let list = notes::list_notes(&ok_db, &NoteSearchFilter::default()).expect("list notes");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].note.title, "Secret Note");

        drop(ok_db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_notes_crud_and_fts5_search() {
        let db = Database::open_in_memory(None).expect("open in-memory db");

        let n1 = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Architecture Notes".into()),
                plain_text: Some("Rust Tauri SQLCipher FTS5 engine".into()),
                tags: Some(vec!["rust".into(), "backend".into()]),
                app_exe: Some("Code.exe".into()),
                app_friendly_name: Some("Visual Studio Code".into()),
                ..Default::default()
            },
        )
        .expect("create n1");

        let _n2 = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Grocery List".into()),
                plain_text: Some("Coffee beans and oat milk".into()),
                tags: Some(vec!["personal".into()]),
                ..Default::default()
            },
        )
        .expect("create n2");

        // FTS5 match on body
        let res = notes::list_notes(
            &db,
            &NoteSearchFilter {
                query: Some("SQLCipher".into()),
                ..Default::default()
            },
        )
        .expect("fts query");
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].note.id, n1.id);

        // Update body and check FTS5 trigger updated index
        notes::update_note(
            &db,
            &n1.id,
            UpdateNoteInput {
                plain_text: Some("Svelte runes desktop UI".into()),
                ..Default::default()
            },
        )
        .expect("update n1");

        let old_res = notes::list_notes(
            &db,
            &NoteSearchFilter {
                query: Some("SQLCipher".into()),
                ..Default::default()
            },
        )
        .expect("old fts query");
        assert!(old_res.is_empty(), "Old body token should no longer match");

        let new_res = notes::list_notes(
            &db,
            &NoteSearchFilter {
                query: Some("Svelte".into()),
                ..Default::default()
            },
        )
        .expect("new fts query");
        assert_eq!(new_res.len(), 1);

        // Soft delete
        notes::soft_delete_note(&db, &n1.id).expect("soft delete");
        let remaining = notes::list_notes(&db, &NoteSearchFilter::default()).expect("list remaining");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].note.title, "Grocery List");
    }

    #[test]
    fn test_local_window_state_and_sync_queue() {
        let db = Database::open_in_memory(None).expect("open in-memory db");
        let note = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Windowed Note".into()),
                ..Default::default()
            },
        )
        .expect("create note");

        let pending = sync_queue::pending_count(&db).expect("pending count");
        assert_eq!(pending, 1);

        let state = LocalWindowState {
            note_id: note.id.clone(),
            is_open: true,
            x: 240.0,
            y: 180.0,
            width: 360.0,
            height: 400.0,
            expanded_height: 400.0,
            monitor_id: Some("DISPLAY1".into()),
            z_layer: ZLayer::Desktop,
            is_rolled_up: false,
            updated_at: now_unix_secs(),
        };
        window_state::upsert_window_state(&db, &state).expect("upsert window state");

        let loaded = window_state::get_window_state(&db, &note.id)
            .expect("get window state")
            .expect("some window state");
        assert_eq!(loaded.z_layer, ZLayer::Desktop);
        assert_eq!(loaded.x, 240.0);
        assert_eq!(loaded.monitor_id.as_deref(), Some("DISPLAY1"));
    }
}
