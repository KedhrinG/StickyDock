-- StickyDock Complete 6-Phase SQLite / SQLCipher Schema
-- Local-first datastore with WAL mode, FTS5 full-text search,
-- strict device-only window state separation, and offline sync queue.

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);

INSERT OR IGNORE INTO schema_migrations (version, applied_at)
VALUES (1, unixepoch());

-- ============================================================================
-- 1. Notes (Synced Entity)
-- ============================================================================
CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    content_json TEXT NOT NULL DEFAULT '{}',
    content_markdown TEXT NOT NULL DEFAULT '',
    plain_text TEXT NOT NULL DEFAULT '',
    is_lightweight INTEGER NOT NULL DEFAULT 0,

    -- Styling & Theme
    color_hex TEXT NOT NULL DEFAULT '#FEF08A',
    texture_id TEXT NOT NULL DEFAULT 'none',
    font_family TEXT NOT NULL DEFAULT 'system-ui',
    font_size INTEGER NOT NULL DEFAULT 14,
    opacity REAL NOT NULL DEFAULT 1.0,
    theme_preset_id TEXT,

    -- Organization & Program Context
    is_pinned INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    tags_json TEXT NOT NULL DEFAULT '[]',
    app_exe TEXT,
    app_friendly_name TEXT,
    app_window_title TEXT,
    auto_surface INTEGER NOT NULL DEFAULT 0,

    -- Offline-First Sync & Conflict Resolution
    base_hash TEXT,
    local_hash TEXT NOT NULL DEFAULT '',
    drive_file_id TEXT,
    last_synced_revision_id TEXT,
    remote_pending_json TEXT,
    has_conflict INTEGER NOT NULL DEFAULT 0,

    -- Google Docs Mirror
    linked_doc_id TEXT,
    linked_doc_revision_id TEXT,
    linked_doc_url TEXT,

    -- Timestamps & Soft-Delete Tombstone (purged after 30 days)
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_notes_active_updated
    ON notes(deleted_at, is_pinned DESC, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_notes_app_exe
    ON notes(app_exe);
CREATE INDEX IF NOT EXISTS idx_notes_color
    ON notes(color_hex);
CREATE INDEX IF NOT EXISTS idx_notes_pinned
    ON notes(is_pinned);
CREATE INDEX IF NOT EXISTS idx_notes_drive_file
    ON notes(drive_file_id);

-- ============================================================================
-- 2. FTS5 Full-Text Search Virtual Table & Sync Triggers
-- ============================================================================
CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
    title,
    plain_text,
    tags_json,
    app_friendly_name,
    app_exe,
    content='notes',
    content_rowid='rowid',
    tokenize='unicode61 remove_diacritics 2'
);

CREATE TRIGGER IF NOT EXISTS notes_ai AFTER INSERT ON notes BEGIN
    INSERT INTO notes_fts(rowid, title, plain_text, tags_json, app_friendly_name, app_exe)
    VALUES (new.rowid, new.title, new.plain_text, new.tags_json, new.app_friendly_name, new.app_exe);
END;

CREATE TRIGGER IF NOT EXISTS notes_ad AFTER DELETE ON notes BEGIN
    INSERT INTO notes_fts(notes_fts, rowid, title, plain_text, tags_json, app_friendly_name, app_exe)
    VALUES ('delete', old.rowid, old.title, old.plain_text, old.tags_json, old.app_friendly_name, old.app_exe);
END;

CREATE TRIGGER IF NOT EXISTS notes_au AFTER UPDATE ON notes BEGIN
    INSERT INTO notes_fts(notes_fts, rowid, title, plain_text, tags_json, app_friendly_name, app_exe)
    VALUES ('delete', old.rowid, old.title, old.plain_text, old.tags_json, old.app_friendly_name, old.app_exe);
    INSERT INTO notes_fts(rowid, title, plain_text, tags_json, app_friendly_name, app_exe)
    VALUES (new.rowid, new.title, new.plain_text, new.tags_json, new.app_friendly_name, new.app_exe);
END;

-- ============================================================================
-- 3. Local Window State (Device-Only — NEVER Synced to Google Drive)
-- ============================================================================
CREATE TABLE IF NOT EXISTS local_window_state (
    note_id TEXT PRIMARY KEY NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    is_open INTEGER NOT NULL DEFAULT 1,
    x REAL NOT NULL DEFAULT 120.0,
    y REAL NOT NULL DEFAULT 120.0,
    width REAL NOT NULL DEFAULT 320.0,
    height REAL NOT NULL DEFAULT 340.0,
    expanded_height REAL NOT NULL DEFAULT 340.0,
    monitor_id TEXT,
    z_layer TEXT NOT NULL DEFAULT 'normal' CHECK (z_layer IN ('top', 'normal', 'desktop')),
    is_rolled_up INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

-- ============================================================================
-- 4. Content-Addressed Media Cache & Note References (Phase 3 / Phase 6)
-- ============================================================================
CREATE TABLE IF NOT EXISTS media_assets (
    sha256 TEXT PRIMARY KEY NOT NULL,
    ext TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    byte_size INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    poster_sha256 TEXT,
    is_encrypted INTEGER NOT NULL DEFAULT 0,
    drive_file_id TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS note_media (
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    media_sha256 TEXT NOT NULL REFERENCES media_assets(sha256) ON DELETE CASCADE,
    PRIMARY KEY (note_id, media_sha256)
);

-- ============================================================================
-- 5. Theme Presets & Custom Textures (Phase 1 & Phase 4)
-- ============================================================================
CREATE TABLE IF NOT EXISTS theme_presets (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    color_hex TEXT NOT NULL,
    texture_id TEXT NOT NULL DEFAULT 'none',
    font_family TEXT NOT NULL DEFAULT 'system-ui',
    font_size INTEGER NOT NULL DEFAULT 14,
    opacity REAL NOT NULL DEFAULT 1.0,
    default_lightweight INTEGER NOT NULL DEFAULT 0,
    is_builtin INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

INSERT OR IGNORE INTO theme_presets
    (id, name, color_hex, texture_id, font_family, font_size, opacity, default_lightweight, is_builtin, sort_order, updated_at)
VALUES
    ('preset-butter',   'Warm Butter',   '#FEF08A', 'none', 'system-ui', 14, 1.0, 0, 1, 1, 1700000000),
    ('preset-mint',     'Mint Breeze',   '#BBF7D0', 'none', 'system-ui', 14, 1.0, 0, 1, 2, 1700000000),
    ('preset-sky',      'Soft Sky',      '#BAE6FD', 'none', 'system-ui', 14, 1.0, 0, 1, 3, 1700000000),
    ('preset-rose',     'Rose Quartz',   '#FECDD3', 'none', 'system-ui', 14, 1.0, 0, 1, 4, 1700000000),
    ('preset-lavender', 'Lavender Mist', '#DDD6FE', 'none', 'system-ui', 14, 1.0, 0, 1, 5, 1700000000),
    ('preset-slate',    'Charcoal Slate','#1E293B', 'none', 'system-ui', 14, 0.96, 0, 1, 6, 1700000000);

CREATE TABLE IF NOT EXISTS custom_textures (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    ext TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

-- ============================================================================
-- 6. Offline Sync Outbox, Sync Metadata & App Settings
-- ============================================================================
CREATE TABLE IF NOT EXISTS sync_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    op TEXT NOT NULL CHECK (op IN ('upsert', 'delete')),
    retry_count INTEGER NOT NULL DEFAULT 0,
    next_retry_at INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at INTEGER NOT NULL,
    UNIQUE (entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_sync_queue_retry
    ON sync_queue(next_retry_at);

CREATE TABLE IF NOT EXISTS sync_meta (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
