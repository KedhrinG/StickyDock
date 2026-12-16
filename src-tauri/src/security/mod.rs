pub mod envelope;
pub mod session_lock;
pub mod windows_auth;

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

use crate::db::{now_unix_secs, settings, Database};
use crate::error::{AppError, AppResult};
use crate::security::envelope::{
    create_password_slot, create_recovery_phrase_slot, decrypt_bytes_with_dek, dek_to_hex,
    encrypt_bytes_with_dek, generate_dek, generate_recovery_phrase, load_header, save_header,
    unwrap_dek_from_google_recovery, unwrap_password_slot, unwrap_recovery_phrase_slot,
    GoogleRecoverySlot, PasskeyKind, VaultHeader,
};
use crate::security::session_lock::IdleMonitor;
use crate::security::windows_auth::{
    capabilities, enroll_passkey_slot, unlock_passkey_slot, AuthCapabilities,
};
use crate::{windowing, AppState};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub encrypted: bool,
    pub is_locked: bool,
    pub has_password_slot: bool,
    pub has_passkey_slot: bool,
    pub passkey_kind: Option<PasskeyKind>,
    pub has_recovery_phrase_slot: bool,
    pub has_google_recovery_slot: bool,
    pub auth_capabilities: AuthCapabilities,
    pub db_header_encrypted: bool,
    pub db_path_display: String,
}

fn is_db_file_header_encrypted(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 16];
    let Ok(n) = f.read(&mut header) else {
        return false;
    };
    n >= 16 && &header != b"SQLite format 3\0"
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnableVaultResult {
    pub status: VaultStatus,
    pub recovery_phrase: String,
}

pub struct VaultManager {
    header_path: PathBuf,
    db_path: PathBuf,
    active_dek: Mutex<Option<Zeroizing<[u8; 32]>>>,
    header: Mutex<Option<VaultHeader>>,
    idle_monitor: Arc<IdleMonitor>,
}

impl Drop for VaultManager {
    fn drop(&mut self) {
        self.clear_dek();
        self.idle_monitor.shutdown();
    }
}

impl VaultManager {
    pub fn init(app_data_dir: &Path) -> AppResult<Self> {
        std::fs::create_dir_all(app_data_dir)?;
        let header_path = app_data_dir.join("vault_header.json");
        let db_path = app_data_dir.join("stickydock.db");
        let header = load_header(&header_path)?;

        Ok(Self {
            header_path,
            db_path,
            active_dek: Mutex::new(None),
            header: Mutex::new(header),
            idle_monitor: IdleMonitor::new(),
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn idle_monitor(&self) -> Arc<IdleMonitor> {
        Arc::clone(&self.idle_monitor)
    }

    pub fn is_vault_encrypted(&self) -> bool {
        self.header
            .lock()
            .as_ref()
            .map(|h| h.encrypted)
            .unwrap_or(false)
    }

    pub fn is_locked(&self) -> bool {
        self.is_vault_encrypted() && self.active_dek.lock().is_none()
    }

    pub fn clear_dek(&self) {
        let mut guard = self.active_dek.lock();
        *guard = None;
    }

    pub fn notify_idle_config(&self, timeout_minutes: u32) {
        let unlocked_encrypted = self.is_vault_encrypted() && self.active_dek.lock().is_some();
        self.idle_monitor.update(unlocked_encrypted, timeout_minutes);
    }

    pub fn encrypt_media_if_vault_active(&self, bytes: &[u8]) -> AppResult<(Vec<u8>, bool)> {
        if !self.is_vault_encrypted() {
            return Ok((bytes.to_vec(), false));
        }
        let guard = self.active_dek.lock();
        let dek = guard.as_ref().ok_or(AppError::VaultLocked)?;
        let enc = encrypt_bytes_with_dek(dek, bytes)?;
        Ok((enc, true))
    }

    pub fn decrypt_media_bytes(&self, bytes: &[u8]) -> AppResult<Vec<u8>> {
        let guard = self.active_dek.lock();
        let dek = guard.as_ref().ok_or(AppError::VaultLocked)?;
        decrypt_bytes_with_dek(dek, bytes)
    }

    pub fn active_dek_copy(&self) -> AppResult<Zeroizing<[u8; 32]>> {
        let guard = self.active_dek.lock();
        guard.clone().ok_or(AppError::VaultLocked)
    }

    pub fn google_recovery_slot(&self) -> Option<GoogleRecoverySlot> {
        self.header
            .lock()
            .as_ref()
            .and_then(|h| h.google_recovery_slot.clone())
    }

    pub fn set_google_recovery_slot(
        &self,
        slot: Option<GoogleRecoverySlot>,
    ) -> AppResult<VaultStatus> {
        if self.is_locked() {
            return Err(AppError::VaultLocked);
        }
        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Enable Vault Encryption first".to_string()))?;

        header.google_recovery_slot = slot;
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);
        Ok(self.status())
    }

    pub fn unlock_with_google_recovery_key(
        &self,
        db: &Database,
        recovery_key: &[u8; 32],
        new_password: &str,
    ) -> AppResult<VaultStatus> {
        if new_password.len() < 8 {
            return Err(AppError::InvalidInput(
                "New master password must be at least 8 characters".to_string(),
            ));
        }
        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let slot = header
            .google_recovery_slot
            .as_ref()
            .ok_or_else(|| {
                AppError::Security("Google Account recovery is not enabled for this vault".to_string())
            })?;

        let dek = unwrap_dek_from_google_recovery(slot, recovery_key)?;
        header.password_slot = Some(create_password_slot(&dek, new_password)?);
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);

        self.finish_unlock(db, dek)
    }

    pub fn status(&self) -> VaultStatus {
        let guard = self.header.lock();
        let active = self.active_dek.lock().is_some();
        let auth_capabilities = capabilities();
        let db_header_encrypted = is_db_file_header_encrypted(&self.db_path);
        let db_path_display = self.db_path.to_string_lossy().into_owned();

        match guard.as_ref() {
            Some(h) if h.encrypted => VaultStatus {
                encrypted: true,
                is_locked: !active,
                has_password_slot: h.password_slot.is_some(),
                has_passkey_slot: h.passkey_slot.is_some(),
                passkey_kind: h.passkey_slot.as_ref().map(|p| p.kind),
                has_recovery_phrase_slot: h.recovery_phrase_slot.is_some(),
                has_google_recovery_slot: h.google_recovery_slot.is_some(),
                auth_capabilities,
                db_header_encrypted,
                db_path_display,
            },
            _ => VaultStatus {
                encrypted: false,
                is_locked: false,
                has_password_slot: false,
                has_passkey_slot: false,
                passkey_kind: None,
                has_recovery_phrase_slot: false,
                has_google_recovery_slot: false,
                auth_capabilities,
                db_header_encrypted,
                db_path_display,
            },
        }
    }

    pub fn enable_encryption(
        &self,
        db: &Database,
        password: &str,
    ) -> AppResult<EnableVaultResult> {
        if self.is_vault_encrypted() {
            return Err(AppError::InvalidInput(
                "Vault encryption is already enabled".to_string(),
            ));
        }
        if password.len() < 8 {
            return Err(AppError::InvalidInput(
                "Master password must be at least 8 characters".to_string(),
            ));
        }

        let dek = generate_dek();
        let recovery_phrase = generate_recovery_phrase()?;
        let password_slot = create_password_slot(&dek, password)?;
        let recovery_slot = create_recovery_phrase_slot(&dek, &recovery_phrase)?;
        let header = VaultHeader::new_encrypted(password_slot, recovery_slot);

        let dek_hex = dek_to_hex(&dek);
        db.migrate_to_encrypted(&self.db_path, &dek_hex)?;

        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);
        *self.active_dek.lock() = Some(dek);

        let auto_lock = settings::get_settings(db)
            .map(|s| s.auto_lock_minutes)
            .unwrap_or(0);
        self.idle_monitor.update(true, auto_lock);

        Ok(EnableVaultResult {
            status: self.status(),
            recovery_phrase: recovery_phrase.to_string(),
        })
    }

    fn finish_unlock(&self, db: &Database, dek: Zeroizing<[u8; 32]>) -> AppResult<VaultStatus> {
        let dek_hex = dek_to_hex(&dek);
        db.reopen(&self.db_path, Some(&dek_hex))?;
        *self.active_dek.lock() = Some(dek);

        let auto_lock = settings::get_settings(db)
            .map(|s| s.auto_lock_minutes)
            .unwrap_or(0);
        self.idle_monitor.update(true, auto_lock);

        Ok(self.status())
    }

    pub fn unlock_with_password(&self, db: &Database, password: &str) -> AppResult<VaultStatus> {
        let header_opt = self.header.lock().clone();
        let header = header_opt
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let slot = header
            .password_slot
            .as_ref()
            .ok_or_else(|| AppError::Security("Password slot missing".to_string()))?;

        let dek = unwrap_password_slot(slot, password)?;
        self.finish_unlock(db, dek)
    }

    pub fn unlock_with_passkey(&self, db: &Database, hwnd: isize) -> AppResult<VaultStatus> {
        let header_opt = self.header.lock().clone();
        let header = header_opt
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let slot = header
            .passkey_slot
            .as_ref()
            .ok_or_else(|| AppError::Security("Passkey / Windows Hello is not enrolled".to_string()))?;

        let dek = unlock_passkey_slot(hwnd, slot)?;
        self.finish_unlock(db, dek)
    }

    pub fn unlock_with_recovery_phrase(
        &self,
        db: &Database,
        phrase: &str,
        new_password: &str,
    ) -> AppResult<VaultStatus> {
        if new_password.len() < 8 {
            return Err(AppError::InvalidInput(
                "New master password must be at least 8 characters".to_string(),
            ));
        }

        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let slot = header
            .recovery_phrase_slot
            .as_ref()
            .ok_or_else(|| AppError::Security("Recovery phrase slot missing".to_string()))?;

        let dek = unwrap_recovery_phrase_slot(slot, phrase)?;
        let new_pw_slot = create_password_slot(&dek, new_password)?;

        header.password_slot = Some(new_pw_slot);
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);

        self.finish_unlock(db, dek)
    }

    pub fn change_master_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> AppResult<VaultStatus> {
        if new_password.len() < 8 {
            return Err(AppError::InvalidInput(
                "New master password must be at least 8 characters".to_string(),
            ));
        }
        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let current_slot = header
            .password_slot
            .as_ref()
            .ok_or_else(|| AppError::Security("Password slot missing".to_string()))?;

        let dek = unwrap_password_slot(current_slot, current_password)?;
        header.password_slot = Some(create_password_slot(&dek, new_password)?);
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);

        Ok(self.status())
    }

    pub fn enroll_passkey(&self, hwnd: isize) -> AppResult<VaultStatus> {
        let dek = self
            .active_dek
            .lock()
            .clone()
            .ok_or(AppError::VaultLocked)?;
        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Enable Vault Encryption first".to_string()))?;

        let slot = enroll_passkey_slot(hwnd, &dek)?;
        header.passkey_slot = Some(slot);
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);

        Ok(self.status())
    }

    pub fn remove_passkey(&self) -> AppResult<VaultStatus> {
        if self.is_locked() {
            return Err(AppError::VaultLocked);
        }
        let mut header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;

        header.passkey_slot = None;
        header.updated_at = now_unix_secs();
        save_header(&self.header_path, &header)?;
        *self.header.lock() = Some(header);

        Ok(self.status())
    }

    pub fn disable_encryption(&self, db: &Database, password: &str) -> AppResult<VaultStatus> {
        let header = self
            .header
            .lock()
            .clone()
            .filter(|h| h.encrypted)
            .ok_or_else(|| AppError::InvalidInput("Vault is not encrypted".to_string()))?;
        let slot = header
            .password_slot
            .as_ref()
            .ok_or_else(|| AppError::Security("Password slot missing".to_string()))?;

        // Verify password before decrypting database to plaintext
        let _dek = unwrap_password_slot(slot, password)?;
        if !db.is_open() {
            return Err(AppError::VaultLocked);
        }

        db.migrate_to_plaintext(&self.db_path)?;
        if self.header_path.exists() {
            let _ = std::fs::remove_file(&self.header_path);
        }
        *self.header.lock() = None;
        self.clear_dek();
        self.idle_monitor.update(false, 0);

        Ok(self.status())
    }
}

/// Immediately hides/closes all floating note windows, closes SQLCipher handle,
/// zeroizes DEK from RAM, and navigates Dock to `/lock`.
pub fn lock_vault(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();

    st.locking_in_progress.store(true, Ordering::SeqCst);
    for (label, win) in app.webview_windows() {
        if label.starts_with("note-") {
            if st.vault.is_vault_encrypted() {
                // Close note webviews completely so zero decrypted DOM remains in memory
                let _ = win.close();
            } else {
                let _ = win.hide();
            }
        }
    }
    st.notes_hidden.store(true, Ordering::SeqCst);

    if st.vault.is_vault_encrypted() {
        st.db.close();
        st.vault.clear_dek();
        st.vault.idle_monitor().update(false, 0);
    }
    st.locking_in_progress.store(false, Ordering::SeqCst);

    if let Some(dock) = app.get_webview_window(windowing::DOCK_LABEL) {
        let _ = dock.show();
        let _ = dock.unminimize();
        let _ = dock.set_focus();
    }

    let _ = app.emit("vault:locked", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::notes;
    use crate::models::{CreateNoteInput, NoteSearchFilter};
    use crate::security::envelope::{
        create_password_slot_with_params, create_recovery_phrase_slot_with_params,
        decrypt_bytes_with_dek, encrypt_bytes_with_dek, normalize_recovery_phrase, GoogleRecoverySlot,
    };

    #[test]
    fn test_envelope_password_and_recovery_slots() {
        let dek = generate_dek();
        let pw_slot = create_password_slot_with_params(&dek, "CorrectHorseBattery99!", 4096, 1, 1)
            .expect("create password slot");

        let unwrapped = unwrap_password_slot(&pw_slot, "CorrectHorseBattery99!")
            .expect("unwrap with valid password");
        assert_eq!(&*unwrapped, &*dek);

        assert!(
            unwrap_password_slot(&pw_slot, "WrongPassword").is_err(),
            "Wrong password must fail AEAD verification"
        );

        let phrase = generate_recovery_phrase().expect("generate 24-word phrase");
        assert_eq!(phrase.split_whitespace().count(), 24);
        let messy_phrase = format!("  {}  ", phrase.to_uppercase());
        assert_eq!(
            normalize_recovery_phrase(&messy_phrase).unwrap().as_str(),
            phrase.as_str()
        );

        let rec_slot =
            create_recovery_phrase_slot_with_params(&dek, &phrase, 4096, 1, 1).expect("rec slot");
        let rec_unwrapped =
            unwrap_recovery_phrase_slot(&rec_slot, &messy_phrase).expect("unwrap via recovery");
        assert_eq!(&*rec_unwrapped, &*dek);
    }

    #[test]
    fn test_vault_header_persistence_and_media_encryption() {
        let dir = std::env::temp_dir().join(format!("stickydock_hdr_{}", uuid::Uuid::new_v4()));
        let hdr_path = dir.join("vault_header.json");

        let dek = generate_dek();
        let pw_slot = create_password_slot_with_params(&dek, "Pass1234!", 4096, 1, 1).unwrap();
        let phrase = generate_recovery_phrase().unwrap();
        let rec_slot = create_recovery_phrase_slot_with_params(&dek, &phrase, 4096, 1, 1).unwrap();

        let mut hdr = VaultHeader::new_encrypted(pw_slot, rec_slot);
        hdr.google_recovery_slot = Some(GoogleRecoverySlot {
            drive_file_id: Some("drive-123".into()),
            nonce_b64: "bm9uY2U=".into(),
            wrapped_dek_b64: "d3JhcA==".into(),
            oauth_client_id: Some("client-id".into()),
            oauth_client_secret: None,
            updated_at: 1700000000,
        });
        save_header(&hdr_path, &hdr).expect("save header");

        let loaded = load_header(&hdr_path)
            .expect("load header")
            .expect("some header");
        assert!(loaded.encrypted);
        assert!(loaded.google_recovery_slot.is_some());

        let media = b"hello encrypted sticky image bytes";
        let enc = encrypt_bytes_with_dek(&dek, media).expect("encrypt media");
        let dec = decrypt_bytes_with_dek(&dek, &enc).expect("decrypt media");
        assert_eq!(dec, media);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_live_sqlcipher_migration_lock_unlock_and_revert() {
        let dir = std::env::temp_dir().join(format!("stickydock_mig_{}", uuid::Uuid::new_v4()));
        let vault = VaultManager::init(&dir).expect("init vault");
        let db = Database::open(vault.db_path(), None).expect("open plaintext db");

        notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Pre-Encryption Note".into()),
                plain_text: Some("Sensitive roadmap details".into()),
                tags: Some(vec!["security".into()]),
                ..Default::default()
            },
        )
        .expect("create note");

        // 1. Migrate plaintext -> encrypted
        let enabled = vault
            .enable_encryption(&db, "StrongVaultPass!2026")
            .expect("enable encryption");
        assert!(enabled.status.encrypted);
        assert!(!enabled.status.is_locked);
        assert_eq!(enabled.recovery_phrase.split_whitespace().count(), 24);
        assert!(db.is_encrypted());

        // Verify FTS5 & notes work on newly migrated SQLCipher DB
        let found = notes::list_notes(
            &db,
            &NoteSearchFilter {
                query: Some("Sensitive".into()),
                ..Default::default()
            },
        )
        .expect("search encrypted db");
        assert_eq!(found.len(), 1);

        // 2. Simulate Lock: close DB & clear DEK
        db.close();
        vault.clear_dek();
        assert!(vault.is_locked());
        assert!(notes::list_notes(&db, &NoteSearchFilter::default()).is_err());

        // Plaintext open must fail
        assert!(Database::open(vault.db_path(), None).is_err());

        // 3. Wrong password fails
        assert!(vault.unlock_with_password(&db, "WrongPass123").is_err());
        assert!(vault.is_locked());

        // 4. Unlock via recovery phrase + rotate password
        let unlocked = vault
            .unlock_with_recovery_phrase(&db, &enabled.recovery_phrase, "RotatedPass!2026")
            .expect("unlock via recovery phrase");
        assert!(!unlocked.is_locked);

        let after_unlock =
            notes::list_notes(&db, &NoteSearchFilter::default()).expect("list after unlock");
        assert_eq!(after_unlock.len(), 1);
        assert_eq!(after_unlock[0].note.title, "Pre-Encryption Note");

        // 5. Disable encryption -> revert to plaintext
        let disabled = vault
            .disable_encryption(&db, "RotatedPass!2026")
            .expect("disable encryption");
        assert!(!disabled.encrypted);
        assert!(!db.is_encrypted());

        let after_plain =
            notes::list_notes(&db, &NoteSearchFilter::default()).expect("list after plaintext");
        assert_eq!(after_plain.len(), 1);

        drop(db);
        drop(vault);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_windows_dpapi_roundtrip() {
        let secret = generate_dek();
        let protected = windows_auth::dpapi_protect(&*secret).expect("dpapi protect");
        assert_ne!(protected.as_slice(), &*secret);
        let unprotected = windows_auth::dpapi_unprotect(&protected).expect("dpapi unprotect");
        assert_eq!(unprotected.as_slice(), &*secret);
    }
}
