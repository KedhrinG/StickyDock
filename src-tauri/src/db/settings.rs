use rusqlite::{params, OptionalExtension};

use crate::db::{now_unix_secs, sync_queue, Database};
use crate::error::{AppError, AppResult};
use crate::models::{AppSettings, CustomTexture, SaveThemePresetInput, ThemePack, ThemePreset};

const SETTINGS_KEY: &str = "app_settings_v1";
const TASKBAR_MIGRATION_KEY: &str = "taskbar_default_migrated_v1";

pub fn normalize_hex_color(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() == 3 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        let expanded: String = trimmed
            .chars()
            .flat_map(|c| [c, c])
            .collect::<String>()
            .to_uppercase();
        return Ok(format!("#{expanded}"));
    }
    if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(format!("#{}", trimmed.to_uppercase()));
    }
    Err(AppError::InvalidInput(format!("Invalid HEX color: {raw}")))
}

pub fn get_settings(db: &Database) -> AppResult<AppSettings> {
    db.with_conn(|conn| {
        let json: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                params![SETTINGS_KEY],
                |row| row.get(0),
            )
            .optional()?;

        let mut cfg: AppSettings = match json {
            Some(raw) => serde_json::from_str(&raw).unwrap_or_default(),
            None => AppSettings::default(),
        };

        let migrated: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                params![TASKBAR_MIGRATION_KEY],
                |row| row.get(0),
            )
            .optional()?;

        if migrated.is_none() {
            let now = now_unix_secs();
            cfg.show_notes_in_taskbar = true;
            let updated_json = serde_json::to_string(&cfg)?;
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
                params![SETTINGS_KEY, updated_json, now],
            )?;
            conn.execute(
                "INSERT INTO app_settings (key, value_json, updated_at)
                 VALUES (?1, '1', ?2)
                 ON CONFLICT(key) DO UPDATE SET value_json = '1', updated_at = excluded.updated_at",
                params![TASKBAR_MIGRATION_KEY, now],
            )?;
        }

        Ok(cfg)
    })
}

pub fn save_settings(db: &Database, settings: &AppSettings) -> AppResult<()> {
    let now = now_unix_secs();
    let json = serde_json::to_string(settings)?;
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
            params![SETTINGS_KEY, json, now],
        )?;
        Ok(())
    })
}

pub fn list_theme_presets(db: &Database) -> AppResult<Vec<ThemePreset>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, color_hex, texture_id, font_family, font_size, opacity, default_lightweight, is_builtin, sort_order, updated_at
             FROM theme_presets
             WHERE deleted_at IS NULL
             ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ThemePreset {
                id: row.get(0)?,
                name: row.get(1)?,
                color_hex: row.get(2)?,
                texture_id: row.get(3)?,
                font_family: row.get(4)?,
                font_size: row.get(5)?,
                opacity: row.get(6)?,
                default_lightweight: row.get::<_, i64>(7)? != 0,
                is_builtin: row.get::<_, i64>(8)? != 0,
                sort_order: row.get(9)?,
                updated_at: row.get(10)?,
            })
        })?;
        let mut presets = Vec::new();
        for row in rows {
            presets.push(row?);
        }
        Ok(presets)
    })
}

pub fn save_theme_preset(db: &Database, input: SaveThemePresetInput) -> AppResult<ThemePreset> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::InvalidInput(
            "Preset name cannot be empty".to_string(),
        ));
    }
    let color_hex = normalize_hex_color(&input.color_hex)?;
    let font_size = input.font_size.clamp(10, 32);
    let _ = input.opacity;
    let opacity = 1.0;
    let texture_id = if input.texture_id.trim().is_empty() {
        "none".to_string()
    } else {
        input.texture_id.trim().to_string()
    };
    let font_family = if input.font_family.trim().is_empty() {
        "system-ui".to_string()
    } else {
        input.font_family.trim().to_string()
    };

    let now = now_unix_secs();
    let id = input
        .id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("preset-{}", uuid::Uuid::new_v4()));

    let sort_order: i64 = db.with_conn(|conn| {
        let existing_sort: Option<i64> = conn
            .query_row(
                "SELECT sort_order FROM theme_presets WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(s) = existing_sort {
            return Ok(s);
        }
        let max_sort: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 10) FROM theme_presets",
                [],
                |r| r.get(0),
            )
            .unwrap_or(10);
        Ok(max_sort + 1)
    })?;

    let is_builtin: bool = db.with_conn(|conn| {
        let b: Option<i64> = conn
            .query_row(
                "SELECT is_builtin FROM theme_presets WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(b.unwrap_or(0) != 0)
    })?;

    let preset = ThemePreset {
        id,
        name,
        color_hex,
        texture_id,
        font_family,
        font_size,
        opacity,
        default_lightweight: input.default_lightweight,
        is_builtin,
        sort_order,
        updated_at: now,
    };

    upsert_theme_preset(db, &preset)?;
    Ok(preset)
}

pub fn upsert_theme_preset(db: &Database, preset: &ThemePreset) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO theme_presets (
                id, name, color_hex, texture_id, font_family, font_size, opacity, default_lightweight, is_builtin, sort_order, updated_at, deleted_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                color_hex = excluded.color_hex,
                texture_id = excluded.texture_id,
                font_family = excluded.font_family,
                font_size = excluded.font_size,
                opacity = excluded.opacity,
                default_lightweight = excluded.default_lightweight,
                sort_order = excluded.sort_order,
                updated_at = excluded.updated_at,
                deleted_at = NULL",
            params![
                preset.id,
                preset.name,
                preset.color_hex,
                preset.texture_id,
                preset.font_family,
                preset.font_size,
                preset.opacity,
                i64::from(preset.default_lightweight),
                i64::from(preset.is_builtin),
                preset.sort_order,
                now,
            ],
        )?;
        sync_queue::enqueue_in_conn(conn, "theme_preset", &preset.id, "upsert")?;
        Ok(())
    })
}

pub fn delete_theme_preset(db: &Database, preset_id: &str) -> AppResult<()> {
    let now = now_unix_secs();
    db.with_conn(|conn| {
        let changed = conn.execute(
            "UPDATE theme_presets SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2 AND is_builtin = 0",
            params![now, preset_id],
        )?;
        if changed > 0 {
            sync_queue::enqueue_in_conn(conn, "theme_preset", preset_id, "delete")?;
        }
        Ok(())
    })
}

pub fn export_theme_pack(db: &Database, include_builtin: bool) -> AppResult<String> {
    let all = list_theme_presets(db)?;
    let presets: Vec<ThemePreset> = all
        .into_iter()
        .filter(|p| include_builtin || !p.is_builtin)
        .collect();
    let pack = ThemePack {
        schema_version: 1,
        name: "StickyDock Theme Pack".to_string(),
        exported_at: now_unix_secs(),
        presets,
    };
    Ok(serde_json::to_string_pretty(&pack)?)
}

pub fn import_theme_pack(db: &Database, pack_json: &str) -> AppResult<Vec<ThemePreset>> {
    let pack: ThemePack = serde_json::from_str(pack_json)
        .map_err(|e| AppError::InvalidInput(format!("Invalid theme pack JSON: {e}")))?;

    let mut imported = Vec::new();
    for raw in pack.presets {
        let color_hex = normalize_hex_color(&raw.color_hex)?;
        let name = raw.name.trim().to_string();
        if name.is_empty() {
            continue;
        }

        // Prevent overwriting built-in presets on import
        let is_builtin_collision = db.with_conn(|conn| {
            let b: Option<i64> = conn
                .query_row(
                    "SELECT is_builtin FROM theme_presets WHERE id = ?1",
                    params![raw.id],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(b.unwrap_or(0) != 0)
        })?;

        let target_id = if raw.id.trim().is_empty() || is_builtin_collision {
            format!("preset-{}", uuid::Uuid::new_v4())
        } else {
            raw.id.trim().to_string()
        };

        let saved = save_theme_preset(
            db,
            SaveThemePresetInput {
                id: Some(target_id),
                name,
                color_hex,
                texture_id: raw.texture_id,
                font_family: raw.font_family,
                font_size: raw.font_size,
                opacity: raw.opacity,
                default_lightweight: raw.default_lightweight,
            },
        )?;
        imported.push(saved);
    }

    Ok(imported)
}

pub fn list_custom_textures(db: &Database) -> AppResult<Vec<CustomTexture>> {
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, sha256, ext, created_at
             FROM custom_textures
             ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(CustomTexture {
                id: row.get(0)?,
                name: row.get(1)?,
                sha256: row.get(2)?,
                ext: row.get(3)?,
                created_at: row.get(4)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    })
}

pub fn insert_custom_texture(db: &Database, tex: &CustomTexture) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO custom_textures (id, name, sha256, ext, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![tex.id, tex.name, tex.sha256, tex.ext, tex.created_at],
        )?;
        Ok(())
    })
}

pub fn delete_custom_texture(db: &Database, texture_id: &str) -> AppResult<()> {
    db.with_conn(|conn| {
        conn.execute("DELETE FROM custom_textures WHERE id = ?1", params![texture_id])?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_theme_presets_crud_and_pack_import_export() {
        let db1 = Database::open_in_memory(None).expect("open db1");
        let initial = list_theme_presets(&db1).expect("list builtin presets");
        assert!(initial.len() >= 6);
        assert!(initial.iter().all(|p| (p.opacity - 1.0).abs() < f64::EPSILON));

        let created = save_theme_preset(
            &db1,
            SaveThemePresetInput {
                id: None,
                name: "Neon Synth".to_string(),
                color_hex: "#0f172a".to_string(),
                texture_id: "carbon_weave".to_string(),
                font_family: "Consolas".to_string(),
                font_size: 15,
                opacity: 0.92,
                default_lightweight: false,
            },
        )
        .expect("save custom preset");
        assert_eq!(created.color_hex, "#0F172A");
        assert_eq!(created.opacity, 1.0);
        assert!(!created.is_builtin);
        assert_eq!(sync_queue::pending_count(&db1).unwrap(), 1);

        // Export only custom presets
        let pack_json = export_theme_pack(&db1, false).expect("export pack");
        let parsed: ThemePack = serde_json::from_str(&pack_json).expect("parse exported pack");
        assert_eq!(parsed.presets.len(), 1);
        assert_eq!(parsed.presets[0].name, "Neon Synth");

        // Import into a second fresh DB
        let db2 = Database::open_in_memory(None).expect("open db2");
        let imported = import_theme_pack(&db2, &pack_json).expect("import pack");
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].texture_id, "carbon_weave");

        // Invalid HEX fails cleanly
        assert!(save_theme_preset(
            &db1,
            SaveThemePresetInput {
                id: None,
                name: "Bad Color".into(),
                color_hex: "not-a-hex".into(),
                texture_id: "none".into(),
                font_family: "system-ui".into(),
                font_size: 14,
                opacity: 1.0,
                default_lightweight: false,
            }
        )
        .is_err());

        // Delete custom preset
        delete_theme_preset(&db1, &created.id).expect("delete custom preset");
        let after_delete = list_theme_presets(&db1).expect("list after delete");
        assert!(!after_delete.iter().any(|p| p.id == created.id));

        // Custom textures CRUD
        let tex = CustomTexture {
            id: "custom-tex-1".to_string(),
            name: "Grid Tile".to_string(),
            sha256: "a".repeat(64),
            ext: "png".to_string(),
            created_at: now_unix_secs(),
        };
        insert_custom_texture(&db1, &tex).expect("insert custom texture");
        assert_eq!(list_custom_textures(&db1).unwrap().len(), 1);
        delete_custom_texture(&db1, &tex.id).expect("delete custom texture");
        assert_eq!(list_custom_textures(&db1).unwrap().len(), 0);
    }

    #[test]
    fn test_auto_hide_format_toolbar_default_and_persistence() {
        assert!(AppSettings::default().auto_hide_format_toolbar);

        // Legacy settings JSON missing autoHideFormatToolbar should default to true
        let legacy_json = r#"{
            "globalLightweightMode": false,
            "minimizeToTray": true,
            "autoCategorizeProgram": false,
            "contextAutoSurface": false,
            "excludedApps": [],
            "autoLockMinutes": 0,
            "dockViewMode": "masonry",
            "hotkeys": {
                "newNote": "Ctrl+Alt+N",
                "toggleDock": "Ctrl+Alt+D",
                "toggleLightweight": "Ctrl+Alt+L",
                "toggleAllNotes": "Ctrl+Alt+H",
                "lockVault": "Ctrl+Alt+Shift+L"
            }
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).expect("parse legacy settings");
        assert!(parsed.auto_hide_format_toolbar);

        // Saving false persists through SQLite
        let db = Database::open_in_memory(None).expect("open db");
        let mut cfg = get_settings(&db).expect("get default settings");
        assert!(cfg.auto_hide_format_toolbar);
        cfg.auto_hide_format_toolbar = false;
        save_settings(&db, &cfg).expect("save settings");

        let loaded = get_settings(&db).expect("reload settings");
        assert!(!loaded.auto_hide_format_toolbar);
    }
}
