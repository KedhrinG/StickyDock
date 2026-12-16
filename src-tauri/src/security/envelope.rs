use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use bip39::{Language, Mnemonic};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::db::now_unix_secs;
use crate::error::{AppError, AppResult};

pub const VAULT_HEADER_VERSION: u32 = 1;
pub const DEFAULT_ARGON2_M_COST_KIB: u32 = 65_536; // 64 MiB
pub const DEFAULT_ARGON2_T_COST: u32 = 3;
pub const DEFAULT_ARGON2_P_COST: u32 = 1;

const AAD_PASSWORD_SLOT: &[u8] = b"StickyDock-PasswordSlot-v1";
const AAD_RECOVERY_SLOT: &[u8] = b"StickyDock-RecoverySlot-v1";
const AAD_PASSKEY_PRF_SLOT: &[u8] = b"StickyDock-PasskeyPrfSlot-v1";
const AAD_GOOGLE_RECOVERY_SLOT: &[u8] = b"StickyDock-GoogleRecoverySlot-v1";
const AAD_MEDIA_BLOB: &[u8] = b"StickyDock-MediaBlob-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PasskeyKind {
    WebauthnPrf,
    WindowsHelloDpapi,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordSlot {
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasskeySlot {
    pub kind: PasskeyKind,
    pub credential_id_b64: Option<String>,
    pub prf_salt_b64: Option<String>,
    pub nonce_b64: Option<String>,
    pub wrapped_dek_b64: String,
    pub enrolled_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryPhraseSlot {
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleRecoverySlot {
    pub drive_file_id: Option<String>,
    pub nonce_b64: String,
    pub wrapped_dek_b64: String,
    #[serde(default)]
    pub oauth_client_id: Option<String>,
    #[serde(default)]
    pub oauth_client_secret: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultHeader {
    pub version: u32,
    pub encrypted: bool,
    pub kdf_version: u32,
    pub password_slot: Option<PasswordSlot>,
    pub passkey_slot: Option<PasskeySlot>,
    pub recovery_phrase_slot: Option<RecoveryPhraseSlot>,
    pub google_recovery_slot: Option<GoogleRecoverySlot>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl VaultHeader {
    pub fn new_encrypted(
        password_slot: PasswordSlot,
        recovery_phrase_slot: RecoveryPhraseSlot,
    ) -> Self {
        let now = now_unix_secs();
        Self {
            version: VAULT_HEADER_VERSION,
            encrypted: true,
            kdf_version: 1,
            password_slot: Some(password_slot),
            passkey_slot: None,
            recovery_phrase_slot: Some(recovery_phrase_slot),
            google_recovery_slot: None,
            created_at: now,
            updated_at: now,
        }
    }
}

pub fn generate_dek() -> Zeroizing<[u8; 32]> {
    let mut dek = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *dek);
    dek
}

pub fn dek_to_hex(dek: &[u8; 32]) -> Zeroizing<String> {
    Zeroizing::new(hex::encode(dek))
}

pub fn derive_argon2id_kek(
    secret: &[u8],
    salt: &[u8],
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let params = Params::new(m_cost_kib, t_cost, p_cost, Some(32))
        .map_err(|e| AppError::Security(format!("Invalid Argon2id params: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut kek = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(secret, salt, &mut *kek)
        .map_err(|e| AppError::Security(format!("Argon2id KDF failed: {e}")))?;
    Ok(kek)
}

pub fn wrap_dek_aes_gcm(
    dek: &[u8; 32],
    kek: &[u8; 32],
    aad: &[u8],
) -> AppResult<(String, String)> {
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);

    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|e| AppError::Security(format!("AES-256-GCM key init failed: {e}")))?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload { msg: dek, aad },
        )
        .map_err(|e| AppError::Security(format!("DEK wrap failed: {e}")))?;

    Ok((B64.encode(nonce_bytes), B64.encode(ct)))
}

pub fn unwrap_dek_aes_gcm(
    nonce_b64: &str,
    ct_b64: &str,
    kek: &[u8; 32],
    aad: &[u8],
) -> AppResult<Zeroizing<[u8; 32]>> {
    let nonce_bytes = B64
        .decode(nonce_b64)
        .map_err(|e| AppError::Security(format!("Invalid nonce base64: {e}")))?;
    if nonce_bytes.len() != 12 {
        return Err(AppError::Security("Invalid AES-GCM nonce length".to_string()));
    }
    let ct_bytes = B64
        .decode(ct_b64)
        .map_err(|e| AppError::Security(format!("Invalid ciphertext base64: {e}")))?;

    let cipher = Aes256Gcm::new_from_slice(kek)
        .map_err(|e| AppError::Security(format!("AES-256-GCM key init failed: {e}")))?;
    let pt = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &ct_bytes,
                    aad,
                },
            )
            .map_err(|_| AppError::Security("Incorrect credentials or corrupted slot".to_string()))?,
    );

    if pt.len() != 32 {
        return Err(AppError::Security("Unwrapped DEK length mismatch".to_string()));
    }
    let mut dek = Zeroizing::new([0u8; 32]);
    dek.copy_from_slice(&pt);
    Ok(dek)
}

pub fn create_password_slot_with_params(
    dek: &[u8; 32],
    password: &str,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> AppResult<PasswordSlot> {
    if password.is_empty() {
        return Err(AppError::InvalidInput(
            "Master password cannot be empty".to_string(),
        ));
    }
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let kek = derive_argon2id_kek(password.as_bytes(), &salt, m_cost_kib, t_cost, p_cost)?;
    let (nonce_b64, ciphertext_b64) = wrap_dek_aes_gcm(dek, &kek, AAD_PASSWORD_SLOT)?;

    Ok(PasswordSlot {
        salt_b64: B64.encode(salt),
        nonce_b64,
        ciphertext_b64,
        m_cost_kib,
        t_cost,
        p_cost,
    })
}

pub fn create_password_slot(dek: &[u8; 32], password: &str) -> AppResult<PasswordSlot> {
    create_password_slot_with_params(
        dek,
        password,
        DEFAULT_ARGON2_M_COST_KIB,
        DEFAULT_ARGON2_T_COST,
        DEFAULT_ARGON2_P_COST,
    )
}

pub fn unwrap_password_slot(
    slot: &PasswordSlot,
    password: &str,
) -> AppResult<Zeroizing<[u8; 32]>> {
    if password.is_empty() {
        return Err(AppError::Security("Master password is required".to_string()));
    }
    let salt = B64
        .decode(&slot.salt_b64)
        .map_err(|e| AppError::Security(format!("Invalid password salt: {e}")))?;
    let kek = derive_argon2id_kek(
        password.as_bytes(),
        &salt,
        slot.m_cost_kib,
        slot.t_cost,
        slot.p_cost,
    )?;
    unwrap_dek_aes_gcm(&slot.nonce_b64, &slot.ciphertext_b64, &kek, AAD_PASSWORD_SLOT)
}

pub fn generate_recovery_phrase() -> AppResult<Zeroizing<String>> {
    let mut entropy = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(&mut *entropy);
    let mnemonic = Mnemonic::from_entropy(&*entropy)
        .map_err(|e| AppError::Security(format!("Failed to generate BIP39 phrase: {e}")))?;
    Ok(Zeroizing::new(mnemonic.to_string()))
}

pub fn normalize_recovery_phrase(phrase: &str) -> AppResult<Zeroizing<String>> {
    let lower = Zeroizing::new(phrase.trim().to_lowercase());
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, &lower)
        .map_err(|e| AppError::InvalidInput(format!("Invalid 24-word recovery phrase: {e}")))?;
    Ok(Zeroizing::new(mnemonic.to_string()))
}

pub fn create_recovery_phrase_slot_with_params(
    dek: &[u8; 32],
    phrase: &str,
    m_cost_kib: u32,
    t_cost: u32,
    p_cost: u32,
) -> AppResult<RecoveryPhraseSlot> {
    let normalized = normalize_recovery_phrase(phrase)?;
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let kek = derive_argon2id_kek(normalized.as_bytes(), &salt, m_cost_kib, t_cost, p_cost)?;
    let (nonce_b64, ciphertext_b64) = wrap_dek_aes_gcm(dek, &kek, AAD_RECOVERY_SLOT)?;

    Ok(RecoveryPhraseSlot {
        salt_b64: B64.encode(salt),
        nonce_b64,
        ciphertext_b64,
        m_cost_kib,
        t_cost,
        p_cost,
    })
}

pub fn create_recovery_phrase_slot(
    dek: &[u8; 32],
    phrase: &str,
) -> AppResult<RecoveryPhraseSlot> {
    create_recovery_phrase_slot_with_params(
        dek,
        phrase,
        DEFAULT_ARGON2_M_COST_KIB,
        DEFAULT_ARGON2_T_COST,
        DEFAULT_ARGON2_P_COST,
    )
}

pub fn unwrap_recovery_phrase_slot(
    slot: &RecoveryPhraseSlot,
    phrase: &str,
) -> AppResult<Zeroizing<[u8; 32]>> {
    let normalized = normalize_recovery_phrase(phrase)?;
    let salt = B64
        .decode(&slot.salt_b64)
        .map_err(|e| AppError::Security(format!("Invalid recovery salt: {e}")))?;
    let kek = derive_argon2id_kek(
        normalized.as_bytes(),
        &salt,
        slot.m_cost_kib,
        slot.t_cost,
        slot.p_cost,
    )?;
    unwrap_dek_aes_gcm(&slot.nonce_b64, &slot.ciphertext_b64, &kek, AAD_RECOVERY_SLOT)
}

pub fn wrap_dek_with_prf_secret(
    dek: &[u8; 32],
    prf_secret: &[u8; 32],
) -> AppResult<(String, String)> {
    wrap_dek_aes_gcm(dek, prf_secret, AAD_PASSKEY_PRF_SLOT)
}

pub fn unwrap_dek_with_prf_secret(
    nonce_b64: &str,
    wrapped_dek_b64: &str,
    prf_secret: &[u8; 32],
) -> AppResult<Zeroizing<[u8; 32]>> {
    unwrap_dek_aes_gcm(nonce_b64, wrapped_dek_b64, prf_secret, AAD_PASSKEY_PRF_SLOT)
}

pub fn wrap_dek_for_google_recovery(
    dek: &[u8; 32],
) -> AppResult<(Zeroizing<[u8; 32]>, String, String)> {
    let recovery_key = generate_dek();
    let (nonce_b64, wrapped_dek_b64) =
        wrap_dek_aes_gcm(dek, &recovery_key, AAD_GOOGLE_RECOVERY_SLOT)?;
    Ok((recovery_key, nonce_b64, wrapped_dek_b64))
}

pub fn unwrap_dek_from_google_recovery(
    slot: &GoogleRecoverySlot,
    recovery_key: &[u8; 32],
) -> AppResult<Zeroizing<[u8; 32]>> {
    unwrap_dek_aes_gcm(
        &slot.nonce_b64,
        &slot.wrapped_dek_b64,
        recovery_key,
        AAD_GOOGLE_RECOVERY_SLOT,
    )
}

/// Encrypts arbitrary bytes (such as local cached media blobs) with the vault DEK.
pub fn encrypt_bytes_with_dek(dek: &[u8; 32], plaintext: &[u8]) -> AppResult<Vec<u8>> {
    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let cipher = Aes256Gcm::new_from_slice(dek)
        .map_err(|e| AppError::Security(format!("AES-256-GCM init failed: {e}")))?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext,
                aad: AAD_MEDIA_BLOB,
            },
        )
        .map_err(|e| AppError::Security(format!("Media encryption failed: {e}")))?;
    let mut out = Vec::with_capacity(12 + ct.len());
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Decrypts bytes encrypted by `encrypt_bytes_with_dek`.
pub fn decrypt_bytes_with_dek(dek: &[u8; 32], blob: &[u8]) -> AppResult<Vec<u8>> {
    if blob.len() < 12 + 16 {
        return Err(AppError::Security("Encrypted media blob too short".to_string()));
    }
    let (nonce_bytes, ct) = blob.split_at(12);
    let cipher = Aes256Gcm::new_from_slice(dek)
        .map_err(|e| AppError::Security(format!("AES-256-GCM init failed: {e}")))?;
    cipher
        .decrypt(
            Nonce::from_slice(nonce_bytes),
            Payload {
                msg: ct,
                aad: AAD_MEDIA_BLOB,
            },
        )
        .map_err(|_| AppError::Security("Failed to decrypt media blob".to_string()))
}

pub fn load_header(path: &Path) -> AppResult<Option<VaultHeader>> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    let header: VaultHeader = serde_json::from_str(&raw)?;
    Ok(Some(header))
}

pub fn save_header(path: &Path, header: &VaultHeader) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = Path::new(&format!("{}.tmp", path.display())).to_path_buf();
    let json = serde_json::to_string_pretty(header)?;
    std::fs::write(&tmp, json)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}
