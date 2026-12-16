use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};

use crate::db::{media as db_media, now_unix_secs, Database};
use crate::error::{AppError, AppResult};
use crate::models::MediaAsset;
use crate::security::VaultManager;
use crate::AppState;

fn sanitize_ext(ext: &str) -> String {
    let cleaned: String = ext
        .trim()
        .trim_start_matches('.')
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if cleaned.is_empty() {
        "bin".to_string()
    } else {
        cleaned
    }
}

fn is_valid_sha256(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn media_blob_path(media_dir: &Path, sha256: &str, ext: &str, is_encrypted: bool) -> PathBuf {
    if is_encrypted {
        media_dir.join(format!("{sha256}.enc"))
    } else {
        media_dir.join(format!("{sha256}.{ext}"))
    }
}

#[allow(clippy::too_many_arguments)]
pub fn save_media_asset(
    media_dir: &Path,
    db: &Database,
    vault: &VaultManager,
    note_id: Option<&str>,
    bytes: &[u8],
    ext: &str,
    mime_type: &str,
    width: Option<i64>,
    height: Option<i64>,
    poster_sha256: Option<String>,
) -> AppResult<MediaAsset> {
    if bytes.is_empty() {
        return Err(AppError::InvalidInput("Media payload is empty".to_string()));
    }
    std::fs::create_dir_all(media_dir)?;

    let clean_ext = sanitize_ext(ext);
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256 = hex::encode(hasher.finalize());

    let (disk_bytes, is_encrypted) = vault.encrypt_media_if_vault_active(bytes)?;
    let target_path = media_blob_path(media_dir, &sha256, &clean_ext, is_encrypted);

    if !target_path.exists() {
        let tmp_path = media_dir.join(format!("{sha256}.tmp"));
        std::fs::write(&tmp_path, &disk_bytes)?;
        std::fs::rename(&tmp_path, &target_path)?;
    }

    let asset = MediaAsset {
        sha256: sha256.clone(),
        ext: clean_ext,
        mime_type: mime_type.trim().to_string(),
        byte_size: bytes.len() as i64,
        width,
        height,
        poster_sha256,
        is_encrypted,
        created_at: now_unix_secs(),
    };

    db_media::upsert_media_asset(db, &asset)?;
    if let Some(nid) = note_id {
        db_media::link_note_media(db, nid, &sha256)?;
    }
    if let (Some(nid), Some(ref poster)) = (note_id, &asset.poster_sha256) {
        if is_valid_sha256(poster) {
            let _ = db_media::link_note_media(db, nid, poster);
        }
    }

    Ok(asset)
}

pub fn load_media_bytes(
    media_dir: &Path,
    db: &Database,
    vault: &VaultManager,
    sha256: &str,
) -> AppResult<(MediaAsset, Vec<u8>)> {
    if !is_valid_sha256(sha256) {
        return Err(AppError::InvalidInput("Invalid media SHA-256".to_string()));
    }
    let asset = db_media::get_media_asset(db, sha256)?
        .ok_or_else(|| AppError::NotFound(format!("Media {sha256}")))?;

    let enc_path = media_dir.join(format!("{sha256}.enc"));
    let plain_path = media_dir.join(format!("{sha256}.{}", asset.ext));

    if asset.is_encrypted || enc_path.exists() {
        let disk = std::fs::read(&enc_path)?;
        let decrypted = vault.decrypt_media_bytes(&disk)?;
        return Ok((asset, decrypted));
    }

    let plain = std::fs::read(&plain_path)?;
    Ok((asset, plain))
}

fn parse_byte_range(range_header: &str, total_len: usize) -> Option<(usize, usize)> {
    let spec = range_header.strip_prefix("bytes=")?;
    let first_range = spec.split(',').next()?.trim();
    let (start_str, end_str) = first_range.split_once('-')?;
    if total_len == 0 {
        return None;
    }

    if start_str.is_empty() {
        let suffix: usize = end_str.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }

    let start: usize = start_str.parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        end_str.parse::<usize>().ok()?.min(total_len - 1)
    };
    if start > end {
        return None;
    }
    Some((start, end))
}

fn text_response(status: u16, msg: &str) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(msg.as_bytes().to_vec())
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

pub fn handle_sdmedia_protocol(
    app: &AppHandle,
    request: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        return text_response(403, "Vault is locked");
    }

    let path = request.uri().path().trim_matches('/');
    let sha = path.split('.').next().unwrap_or("");
    if !is_valid_sha256(sha) {
        return text_response(400, "Invalid media hash");
    }

    let (asset, bytes) = match load_media_bytes(&st.media_dir, &st.db, &st.vault, sha) {
        Ok(res) => res,
        Err(AppError::VaultLocked) => return text_response(403, "Vault is locked"),
        Err(AppError::NotFound(_)) => return text_response(404, "Media not found"),
        Err(err) => return text_response(500, &err.to_string()),
    };

    let total_len = bytes.len();
    if let Some(range_val) = request.headers().get("range").and_then(|v| v.to_str().ok()) {
        if let Some((start, end)) = parse_byte_range(range_val, total_len) {
            let chunk = bytes[start..=end].to_vec();
            return tauri::http::Response::builder()
                .status(206)
                .header("Content-Type", asset.mime_type)
                .header("Accept-Ranges", "bytes")
                .header(
                    "Content-Range",
                    format!("bytes {start}-{end}/{total_len}"),
                )
                .header("Content-Length", chunk.len().to_string())
                .header("Cache-Control", "private, max-age=31536000, immutable")
                .body(chunk)
                .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()));
        }
    }

    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", asset.mime_type)
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", total_len.to_string())
        .header("Cache-Control", "private, max-age=31536000, immutable")
        .body(bytes)
        .unwrap_or_else(|_| tauri::http::Response::new(Vec::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::notes;
    use crate::fonts::list_system_fonts;
    use crate::models::CreateNoteInput;

    #[test]
    fn test_media_sha256_dedup_and_encrypted_roundtrip() {
        let dir = std::env::temp_dir().join(format!("stickydock_media_{}", uuid::Uuid::new_v4()));
        let media_dir = dir.join("media");
        let vault = VaultManager::init(&dir).expect("init vault");
        let db = Database::open(vault.db_path(), None).expect("open plaintext db");

        let note = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Rich Media Note".into()),
                plain_text: Some("Check out image".into()),
                content_json: Some(
                    r#"{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Rich"}]}]}"#
                        .into(),
                ),
                ..Default::default()
            },
        )
        .expect("create note");

        let payload = b"fake-webp-binary-bytes-123456";
        let a1 = save_media_asset(
            &media_dir,
            &db,
            &vault,
            Some(&note.id),
            payload,
            "webp",
            "image/webp",
            Some(100),
            Some(80),
            None,
        )
        .expect("save media 1");

        // Second upload with same bytes yields identical SHA-256 & deduplicates on disk
        let a2 = save_media_asset(
            &media_dir,
            &db,
            &vault,
            Some(&note.id),
            payload,
            "webp",
            "image/webp",
            Some(100),
            Some(80),
            None,
        )
        .expect("save media 2");
        assert_eq!(a1.sha256, a2.sha256);
        assert!(!a1.is_encrypted);

        let (_, loaded_plain) =
            load_media_bytes(&media_dir, &db, &vault, &a1.sha256).expect("load plain");
        assert_eq!(loaded_plain, payload);

        // Enable vault encryption and store encrypted media (.enc)
        vault
            .enable_encryption(&db, "StrongMediaPass!2026")
            .expect("enable encryption");
        let secret_payload = b"encrypted-note-media-bytes";
        let enc_asset = save_media_asset(
            &media_dir,
            &db,
            &vault,
            Some(&note.id),
            secret_payload,
            "webp",
            "image/webp",
            Some(64),
            Some(64),
            None,
        )
        .expect("save encrypted media");
        assert!(enc_asset.is_encrypted);
        assert!(media_dir.join(format!("{}.enc", enc_asset.sha256)).exists());

        let (_, loaded_dec) =
            load_media_bytes(&media_dir, &db, &vault, &enc_asset.sha256).expect("load decrypted");
        assert_eq!(loaded_dec, secret_payload);

        // Flatten to plain text clears note_media links and marks lightweight
        let flattened =
            notes::flatten_note_to_plain_text(&db, &note.id).expect("flatten note to plain text");
        assert!(flattened.is_lightweight);

        let link_count: i64 = db
            .with_conn(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM note_media WHERE note_id = ?1",
                    rusqlite::params![note.id],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(link_count, 0);

        // Locking vault blocks encrypted media decryption
        db.close();
        vault.clear_dek();
        assert!(load_media_bytes(&media_dir, &db, &vault, &enc_asset.sha256).is_err());

        drop(db);
        drop(vault);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_list_system_fonts_non_empty() {
        let fonts = list_system_fonts();
        assert!(fonts.len() >= 3);
        assert!(fonts.iter().any(|f| f == "system-ui"));
    }
}
