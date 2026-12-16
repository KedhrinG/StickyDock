use serde::Serialize;
use zeroize::Zeroizing;

use crate::db::now_unix_secs;
use crate::error::{AppError, AppResult};
use crate::security::envelope::{
    unwrap_dek_with_prf_secret, wrap_dek_with_prf_secret, PasskeyKind, PasskeySlot,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthCapabilities {
    pub webauthn_api_version: u32,
    pub windows_hello_available: bool,
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::null_mut;

    use base64::engine::general_purpose::STANDARD as B64;
    use base64::Engine;
    use rand::rngs::OsRng;
    use rand::RngCore;
    use sha2::{Digest, Sha256};
    use windows::core::{s, w, GUID, HRESULT, HSTRING, PCWSTR};
    use windows::Foundation::IAsyncOperation;
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::{BOOL, HLOCAL, HWND, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::Win32::System::WinRT::{
        IUserConsentVerifierInterop, RoInitialize, RO_INIT_MULTITHREADED,
    };

    const DPAPI_ENTROPY: &[u8] = b"StickyDock-Vault-DPAPI-v1";
    const HRESULT_USER_CANCELLED_1: i32 = 0x800704C7u32 as i32; // ERROR_CANCELLED
    const HRESULT_USER_CANCELLED_2: i32 = 0x80090036u32 as i32; // NTE_USER_CANCELLED
    const RPC_E_CHANGED_MODE: i32 = 0x80010106u32 as i32;

    fn ensure_winrt_init() {
        unsafe {
            if let Err(err) = RoInitialize(RO_INIT_MULTITHREADED) {
                if err.code().0 != RPC_E_CHANGED_MODE {
                    eprintln!("[StickyDock] RoInitialize warning: {err}");
                }
            }
        }
    }

    pub fn dpapi_protect(plaintext: &[u8]) -> AppResult<Vec<u8>> {
        let mut input_copy = Zeroizing::new(plaintext.to_vec());
        let mut entropy_copy = DPAPI_ENTROPY.to_vec();

        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: input_copy.len() as u32,
            pbData: input_copy.as_mut_ptr(),
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_copy.len() as u32,
            pbData: entropy_copy.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        let res = unsafe {
            CryptProtectData(
                &in_blob,
                w!("StickyDock Vault DEK"),
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        res.map_err(|e| AppError::Security(format!("DPAPI CryptProtectData failed: {e}")))?;

        let out_bytes = unsafe {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let vec = slice.to_vec();
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            vec
        };

        Ok(out_bytes)
    }

    pub fn dpapi_unprotect(ciphertext: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
        let mut ct_copy = ciphertext.to_vec();
        let mut entropy_copy = DPAPI_ENTROPY.to_vec();

        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: ct_copy.len() as u32,
            pbData: ct_copy.as_mut_ptr(),
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: entropy_copy.len() as u32,
            pbData: entropy_copy.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        let res = unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };

        res.map_err(|e| AppError::Security(format!("DPAPI CryptUnprotectData failed: {e}")))?;

        let pt = unsafe {
            let slice = std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize);
            let vec = Zeroizing::new(slice.to_vec());
            // Zero Win32 allocated buffer before freeing
            slice.fill(0);
            let _ = LocalFree(HLOCAL(out_blob.pbData as *mut c_void));
            vec
        };

        Ok(pt)
    }

    pub fn is_windows_hello_available() -> bool {
        ensure_winrt_init();
        let Ok(op) = UserConsentVerifier::CheckAvailabilityAsync() else {
            return false;
        };
        matches!(op.get(), Ok(UserConsentVerifierAvailability::Available))
    }

    pub fn verify_windows_hello(hwnd: isize, message: &str) -> AppResult<()> {
        ensure_winrt_init();
        let interop: IUserConsentVerifierInterop =
            windows::core::factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
                .map_err(|e| AppError::Security(format!("Windows Hello unavailable: {e}")))?;

        let msg = HSTRING::from(message);
        let op: IAsyncOperation<UserConsentVerificationResult> = unsafe {
            interop
                .RequestVerificationForWindowAsync(HWND(hwnd as *mut c_void), &msg)
                .map_err(|e| AppError::Security(format!("Windows Hello request failed: {e}")))?
        };

        let result = op
            .get()
            .map_err(|e| AppError::Security(format!("Windows Hello verification error: {e}")))?;

        match result {
            UserConsentVerificationResult::Verified => Ok(()),
            UserConsentVerificationResult::Canceled => {
                Err(AppError::Security("Windows Hello verification cancelled".to_string()))
            }
            UserConsentVerificationResult::DeviceNotPresent
            | UserConsentVerificationResult::NotConfiguredForUser => Err(AppError::Security(
                "Windows Hello is not configured on this device".to_string(),
            )),
            other => Err(AppError::Security(format!(
                "Windows Hello verification failed (status {:?})",
                other.0
            ))),
        }
    }

    // =========================================================================
    // Native Windows 11 WebAuthn FFI (`webauthn.dll`) with HMAC-SECRET / PRF
    // =========================================================================

    #[repr(C)]
    struct WebAuthnRpEntityInformation {
        dw_version: u32,
        pwsz_id: PCWSTR,
        pwsz_name: PCWSTR,
        pwsz_icon: PCWSTR,
    }

    #[repr(C)]
    struct WebAuthnUserEntityInformation {
        dw_version: u32,
        cb_id: u32,
        pb_id: *mut u8,
        pwsz_name: PCWSTR,
        pwsz_icon: PCWSTR,
        pwsz_display_name: PCWSTR,
    }

    #[repr(C)]
    struct WebAuthnClientData {
        dw_version: u32,
        cb_client_data_json: u32,
        pb_client_data_json: *mut u8,
        pwsz_hash_alg_id: PCWSTR,
    }

    #[repr(C)]
    struct WebAuthnCoseCredentialParameter {
        dw_version: u32,
        pwsz_credential_type: PCWSTR,
        l_alg: i32,
    }

    #[repr(C)]
    struct WebAuthnCoseCredentialParameters {
        c_credential_parameters: u32,
        p_credential_parameters: *mut WebAuthnCoseCredentialParameter,
    }

    #[repr(C)]
    struct WebAuthnCredential {
        dw_version: u32,
        cb_id: u32,
        pb_id: *mut u8,
        pwsz_credential_type: PCWSTR,
    }

    #[repr(C)]
    struct WebAuthnCredentials {
        c_credentials: u32,
        p_credentials: *mut WebAuthnCredential,
    }

    #[repr(C)]
    struct WebAuthnExtension {
        pwsz_extension_identifier: PCWSTR,
        cb_extension: u32,
        pv_extension: *mut c_void,
    }

    #[repr(C)]
    struct WebAuthnExtensions {
        c_extensions: u32,
        p_extensions: *mut WebAuthnExtension,
    }

    #[repr(C)]
    struct WebAuthnHmacSecretSalt {
        cb_first: u32,
        pb_first: *mut u8,
        cb_second: u32,
        pb_second: *mut u8,
    }

    #[repr(C)]
    struct WebAuthnCredWithHmacSecretSalt {
        cb_cred_id: u32,
        pb_cred_id: *mut u8,
        p_hmac_secret_salt: *mut WebAuthnHmacSecretSalt,
    }

    #[repr(C)]
    struct WebAuthnHmacSecretSaltValues {
        p_global_hmac_salt: *mut WebAuthnHmacSecretSalt,
        c_cred_with_hmac_secret_salt_list: u32,
        p_cred_with_hmac_secret_salt_list: *mut WebAuthnCredWithHmacSecretSalt,
    }

    #[repr(C)]
    struct WebAuthnMakeCredentialOptionsV6 {
        dw_version: u32,
        dw_timeout_milliseconds: u32,
        credential_list: WebAuthnCredentials,
        extensions: WebAuthnExtensions,
        dw_authenticator_attachment: u32,
        b_require_resident_key: BOOL,
        dw_user_verification_requirement: u32,
        dw_attestation_conveyance_preference: u32,
        dw_flags: u32,
        p_cancellation_id: *mut GUID,
        p_exclude_credential_list: *mut c_void,
        dw_enterprise_attestation: u32,
        dw_large_blob_support: u32,
        b_prefer_resident_key: BOOL,
        b_browser_in_private_mode: BOOL,
        b_enable_prf: BOOL,
    }

    #[repr(C)]
    struct WebAuthnGetAssertionOptionsV6 {
        dw_version: u32,
        dw_timeout_milliseconds: u32,
        credential_list: WebAuthnCredentials,
        extensions: WebAuthnExtensions,
        dw_authenticator_attachment: u32,
        dw_user_verification_requirement: u32,
        dw_flags: u32,
        pwsz_u2f_app_id: PCWSTR,
        pb_u2f_app_id: *mut BOOL,
        p_cancellation_id: *mut GUID,
        p_allow_credential_list: *mut c_void,
        dw_cred_large_blob_operation: u32,
        cb_cred_large_blob: u32,
        pb_cred_large_blob: *mut u8,
        p_hmac_secret_salt_values: *mut WebAuthnHmacSecretSaltValues,
        b_browser_in_private_mode: BOOL,
    }

    #[repr(C)]
    struct WebAuthnCredentialAttestation {
        dw_version: u32,
        pwsz_format_type: PCWSTR,
        cb_authenticator_data: u32,
        pb_authenticator_data: *mut u8,
        cb_attestation: u32,
        pb_attestation: *mut u8,
        dw_attestation_decode_type: u32,
        pv_attestation_decode: *mut c_void,
        cb_attestation_object: u32,
        pb_attestation_object: *mut u8,
        cb_credential_id: u32,
        pb_credential_id: *mut u8,
        extensions: WebAuthnExtensions,
        dw_used_transport: u32,
        b_ep_att: BOOL,
        b_large_blob_supported: BOOL,
        b_resident_key: BOOL,
        b_prf_enabled: BOOL,
    }

    #[repr(C)]
    struct WebAuthnAssertion {
        dw_version: u32,
        cb_authenticator_data: u32,
        pb_authenticator_data: *mut u8,
        cb_signature: u32,
        pb_signature: *mut u8,
        credential: WebAuthnCredential,
        cb_user_id: u32,
        pb_user_id: *mut u8,
        extensions: WebAuthnExtensions,
        cb_cred_large_blob: u32,
        pb_cred_large_blob: *mut u8,
        dw_cred_large_blob_status: u32,
        p_hmac_secret: *mut WebAuthnHmacSecretSalt,
    }

    type FnGetApiVersion = unsafe extern "system" fn() -> u32;
    type FnMakeCredential = unsafe extern "system" fn(
        HWND,
        *const WebAuthnRpEntityInformation,
        *const WebAuthnUserEntityInformation,
        *const WebAuthnCoseCredentialParameters,
        *const WebAuthnClientData,
        *const WebAuthnMakeCredentialOptionsV6,
        *mut *mut WebAuthnCredentialAttestation,
    ) -> HRESULT;
    type FnGetAssertion = unsafe extern "system" fn(
        HWND,
        PCWSTR,
        *const WebAuthnClientData,
        *const WebAuthnGetAssertionOptionsV6,
        *mut *mut WebAuthnAssertion,
    ) -> HRESULT;
    type FnFreeAttestation = unsafe extern "system" fn(*const WebAuthnCredentialAttestation);
    type FnFreeAssertion = unsafe extern "system" fn(*const WebAuthnAssertion);

    struct WebAuthnApi {
        get_api_version: FnGetApiVersion,
        make_credential: FnMakeCredential,
        get_assertion: FnGetAssertion,
        free_attestation: FnFreeAttestation,
        free_assertion: FnFreeAssertion,
    }

    impl WebAuthnApi {
        unsafe fn load() -> Option<Self> {
            let hmod = LoadLibraryW(w!("webauthn.dll")).ok()?;
            let p_ver = GetProcAddress(hmod, s!("WebAuthNGetApiVersionNumber"))?;
            let p_make = GetProcAddress(hmod, s!("WebAuthNAuthenticatorMakeCredential"))?;
            let p_get = GetProcAddress(hmod, s!("WebAuthNAuthenticatorGetAssertion"))?;
            let p_free_att = GetProcAddress(hmod, s!("WebAuthNFreeCredentialAttestation"))?;
            let p_free_ass = GetProcAddress(hmod, s!("WebAuthNFreeAssertion"))?;

            type FarProcFn = unsafe extern "system" fn() -> isize;
            Some(Self {
                get_api_version: std::mem::transmute::<FarProcFn, FnGetApiVersion>(p_ver),
                make_credential: std::mem::transmute::<FarProcFn, FnMakeCredential>(p_make),
                get_assertion: std::mem::transmute::<FarProcFn, FnGetAssertion>(p_get),
                free_attestation: std::mem::transmute::<FarProcFn, FnFreeAttestation>(p_free_att),
                free_assertion: std::mem::transmute::<FarProcFn, FnFreeAssertion>(p_free_ass),
            })
        }
    }

    pub fn webauthn_api_version() -> u32 {
        unsafe {
            WebAuthnApi::load()
                .map(|api| (api.get_api_version)())
                .unwrap_or(0)
        }
    }

    fn is_user_cancelled(hr: HRESULT) -> bool {
        hr.0 == HRESULT_USER_CANCELLED_1 || hr.0 == HRESULT_USER_CANCELLED_2
    }

    fn webauthn_prf_get_secret(
        api: &WebAuthnApi,
        hwnd: HWND,
        credential_id: &[u8],
        prf_salt: &[u8; 32],
    ) -> Result<Zeroizing<[u8; 32]>, HRESULT> {
        let mut challenge = [0u8; 32];
        OsRng.fill_bytes(&mut challenge);
        let client_json = format!(
            "{{\"type\":\"webauthn.get\",\"challenge\":\"{}\",\"origin\":\"https://stickydock.local\"}}",
            B64.encode(challenge)
        );
        let mut client_bytes = client_json.into_bytes();

        let client_data = WebAuthnClientData {
            dw_version: 1,
            cb_client_data_json: client_bytes.len() as u32,
            pb_client_data_json: client_bytes.as_mut_ptr(),
            pwsz_hash_alg_id: w!("SHA-256"),
        };

        let mut cred_id_buf = credential_id.to_vec();
        let mut allow_cred = WebAuthnCredential {
            dw_version: 1,
            cb_id: cred_id_buf.len() as u32,
            pb_id: cred_id_buf.as_mut_ptr(),
            pwsz_credential_type: w!("public-key"),
        };

        let mut salt_buf = *prf_salt;
        let mut hmac_salt = WebAuthnHmacSecretSalt {
            cb_first: 32,
            pb_first: salt_buf.as_mut_ptr(),
            cb_second: 0,
            pb_second: null_mut(),
        };

        let mut cred_salt = WebAuthnCredWithHmacSecretSalt {
            cb_cred_id: cred_id_buf.len() as u32,
            pb_cred_id: cred_id_buf.as_mut_ptr(),
            p_hmac_secret_salt: &mut hmac_salt,
        };

        let mut salt_values = WebAuthnHmacSecretSaltValues {
            p_global_hmac_salt: &mut hmac_salt,
            c_cred_with_hmac_secret_salt_list: 1,
            p_cred_with_hmac_secret_salt_list: &mut cred_salt,
        };

        let options = WebAuthnGetAssertionOptionsV6 {
            dw_version: 6,
            dw_timeout_milliseconds: 60_000,
            credential_list: WebAuthnCredentials {
                c_credentials: 1,
                p_credentials: &mut allow_cred,
            },
            extensions: WebAuthnExtensions {
                c_extensions: 0,
                p_extensions: null_mut(),
            },
            dw_authenticator_attachment: 0, // any
            dw_user_verification_requirement: 3, // WEBAUTHN_USER_VERIFICATION_REQUIRED
            dw_flags: 0,
            pwsz_u2f_app_id: PCWSTR::null(),
            pb_u2f_app_id: null_mut(),
            p_cancellation_id: null_mut(),
            p_allow_credential_list: null_mut(),
            dw_cred_large_blob_operation: 0,
            cb_cred_large_blob: 0,
            pb_cred_large_blob: null_mut(),
            p_hmac_secret_salt_values: &mut salt_values,
            b_browser_in_private_mode: BOOL(0),
        };

        let mut assertion_ptr: *mut WebAuthnAssertion = null_mut();
        let hr = unsafe {
            (api.get_assertion)(
                hwnd,
                w!("stickydock.local"),
                &client_data,
                &options,
                &mut assertion_ptr,
            )
        };

        if hr.is_err() || assertion_ptr.is_null() {
            return Err(hr);
        }

        let res = unsafe {
            let assertion = &*assertion_ptr;
            if assertion.dw_version >= 3 && !assertion.p_hmac_secret.is_null() {
                let secret = &*assertion.p_hmac_secret;
                if secret.cb_first > 0 && !secret.pb_first.is_null() {
                    let raw = std::slice::from_raw_parts(secret.pb_first, secret.cb_first as usize);
                    let mut out = Zeroizing::new([0u8; 32]);
                    if raw.len() == 32 {
                        out.copy_from_slice(raw);
                    } else {
                        let digest = Sha256::digest(raw);
                        out.copy_from_slice(&digest);
                    }
                    Ok(out)
                } else {
                    Err(HRESULT(0x80090029u32 as i32)) // NTE_NOT_SUPPORTED
                }
            } else {
                Err(HRESULT(0x80090029u32 as i32))
            }
        };

        unsafe {
            (api.free_assertion)(assertion_ptr);
        }
        res
    }

    fn try_enroll_webauthn_prf(hwnd: HWND, dek: &[u8; 32]) -> Result<PasskeySlot, HRESULT> {
        let api = unsafe { WebAuthnApi::load() }.ok_or(HRESULT(0x80090029u32 as i32))?;
        let ver = unsafe { (api.get_api_version)() };
        if ver < 6 {
            return Err(HRESULT(0x80090029u32 as i32));
        }

        let mut challenge = [0u8; 32];
        OsRng.fill_bytes(&mut challenge);
        let client_json = format!(
            "{{\"type\":\"webauthn.create\",\"challenge\":\"{}\",\"origin\":\"https://stickydock.local\"}}",
            B64.encode(challenge)
        );
        let mut client_bytes = client_json.into_bytes();

        let rp = WebAuthnRpEntityInformation {
            dw_version: 1,
            pwsz_id: w!("stickydock.local"),
            pwsz_name: w!("StickyDock"),
            pwsz_icon: PCWSTR::null(),
        };

        let mut user_id = [0u8; 16];
        OsRng.fill_bytes(&mut user_id);
        let user = WebAuthnUserEntityInformation {
            dw_version: 1,
            cb_id: user_id.len() as u32,
            pb_id: user_id.as_mut_ptr(),
            pwsz_name: w!("StickyDock Vault"),
            pwsz_icon: PCWSTR::null(),
            pwsz_display_name: w!("StickyDock Local Vault"),
        };

        let mut cose_params = [
            WebAuthnCoseCredentialParameter {
                dw_version: 1,
                pwsz_credential_type: w!("public-key"),
                l_alg: -7, // ES256
            },
            WebAuthnCoseCredentialParameter {
                dw_version: 1,
                pwsz_credential_type: w!("public-key"),
                l_alg: -257, // RS256
            },
        ];
        let cose_list = WebAuthnCoseCredentialParameters {
            c_credential_parameters: cose_params.len() as u32,
            p_credential_parameters: cose_params.as_mut_ptr(),
        };

        let client_data = WebAuthnClientData {
            dw_version: 1,
            cb_client_data_json: client_bytes.len() as u32,
            pb_client_data_json: client_bytes.as_mut_ptr(),
            pwsz_hash_alg_id: w!("SHA-256"),
        };

        let mut hmac_ext_val = BOOL(1);
        let mut ext = WebAuthnExtension {
            pwsz_extension_identifier: w!("hmac-secret"),
            cb_extension: std::mem::size_of::<BOOL>() as u32,
            pv_extension: (&mut hmac_ext_val as *mut BOOL).cast::<c_void>(),
        };

        let options = WebAuthnMakeCredentialOptionsV6 {
            dw_version: 6,
            dw_timeout_milliseconds: 60_000,
            credential_list: WebAuthnCredentials {
                c_credentials: 0,
                p_credentials: null_mut(),
            },
            extensions: WebAuthnExtensions {
                c_extensions: 1,
                p_extensions: &mut ext,
            },
            dw_authenticator_attachment: 1, // WEBAUTHN_AUTHENTICATOR_ATTACHMENT_PLATFORM
            b_require_resident_key: BOOL(0),
            dw_user_verification_requirement: 3, // REQUIRED
            dw_attestation_conveyance_preference: 1, // NONE
            dw_flags: 0,
            p_cancellation_id: null_mut(),
            p_exclude_credential_list: null_mut(),
            dw_enterprise_attestation: 0,
            dw_large_blob_support: 0,
            b_prefer_resident_key: BOOL(1),
            b_browser_in_private_mode: BOOL(0),
            b_enable_prf: BOOL(1),
        };

        let mut att_ptr: *mut WebAuthnCredentialAttestation = null_mut();
        let hr = unsafe {
            (api.make_credential)(
                hwnd,
                &rp,
                &user,
                &cose_list,
                &client_data,
                &options,
                &mut att_ptr,
            )
        };
        if hr.is_err() || att_ptr.is_null() {
            return Err(hr);
        }

        let (cred_id, prf_ok) = unsafe {
            let att = &*att_ptr;
            let id = if att.cb_credential_id > 0 && !att.pb_credential_id.is_null() {
                std::slice::from_raw_parts(att.pb_credential_id, att.cb_credential_id as usize)
                    .to_vec()
            } else {
                Vec::new()
            };
            let prf = att.dw_version >= 5 && att.b_prf_enabled.as_bool();
            (id, prf)
        };
        unsafe {
            (api.free_attestation)(att_ptr);
        }

        if cred_id.is_empty() || !prf_ok {
            return Err(HRESULT(0x80090029u32 as i32));
        }

        let mut prf_salt = [0u8; 32];
        OsRng.fill_bytes(&mut prf_salt);
        let prf_secret = webauthn_prf_get_secret(&api, hwnd, &cred_id, &prf_salt)?;
        let (nonce_b64, wrapped_dek_b64) = wrap_dek_with_prf_secret(dek, &prf_secret)
            .map_err(|_| HRESULT(0x80004005u32 as i32))?;

        Ok(PasskeySlot {
            kind: PasskeyKind::WebauthnPrf,
            credential_id_b64: Some(B64.encode(&cred_id)),
            prf_salt_b64: Some(B64.encode(prf_salt)),
            nonce_b64: Some(nonce_b64),
            wrapped_dek_b64,
            enrolled_at: now_unix_secs(),
        })
    }

    pub fn enroll_passkey_slot(hwnd_raw: isize, dek: &[u8; 32]) -> AppResult<PasskeySlot> {
        let hwnd = HWND(hwnd_raw as *mut c_void);

        // 1. Prefer Windows 11 WebAuthn PRF (hmac-secret)
        match try_enroll_webauthn_prf(hwnd, dek) {
            Ok(slot) => return Ok(slot),
            Err(hr) if is_user_cancelled(hr) => {
                return Err(AppError::Security("Passkey enrollment cancelled".to_string()));
            }
            Err(_) => {
                // Gracefully fall back to Windows Hello + DPAPI
            }
        }

        // 2. Fallback: Windows Hello UserConsentVerifier + DPAPI
        verify_windows_hello(
            hwnd_raw,
            "Verify your identity to enable Windows Hello unlock for StickyDock",
        )?;
        let protected = dpapi_protect(dek)?;
        Ok(PasskeySlot {
            kind: PasskeyKind::WindowsHelloDpapi,
            credential_id_b64: None,
            prf_salt_b64: None,
            nonce_b64: None,
            wrapped_dek_b64: B64.encode(protected),
            enrolled_at: now_unix_secs(),
        })
    }

    pub fn unlock_passkey_slot(hwnd_raw: isize, slot: &PasskeySlot) -> AppResult<Zeroizing<[u8; 32]>> {
        match slot.kind {
            PasskeyKind::WebauthnPrf => {
                let api = unsafe { WebAuthnApi::load() }.ok_or_else(|| {
                    AppError::Security("webauthn.dll unavailable on this system".to_string())
                })?;
                let cred_id_b64 = slot
                    .credential_id_b64
                    .as_deref()
                    .ok_or_else(|| AppError::Security("Missing passkey credential ID".to_string()))?;
                let salt_b64 = slot
                    .prf_salt_b64
                    .as_deref()
                    .ok_or_else(|| AppError::Security("Missing passkey PRF salt".to_string()))?;
                let nonce_b64 = slot
                    .nonce_b64
                    .as_deref()
                    .ok_or_else(|| AppError::Security("Missing passkey nonce".to_string()))?;

                let cred_id = B64
                    .decode(cred_id_b64)
                    .map_err(|e| AppError::Security(format!("Invalid credential ID: {e}")))?;
                let salt_vec = B64
                    .decode(salt_b64)
                    .map_err(|e| AppError::Security(format!("Invalid PRF salt: {e}")))?;
                if salt_vec.len() != 32 {
                    return Err(AppError::Security("Invalid PRF salt length".to_string()));
                }
                let mut salt = [0u8; 32];
                salt.copy_from_slice(&salt_vec);

                let prf_secret =
                    webauthn_prf_get_secret(&api, HWND(hwnd_raw as *mut c_void), &cred_id, &salt)
                        .map_err(|hr| {
                            if is_user_cancelled(hr) {
                                AppError::Security("Passkey unlock cancelled".to_string())
                            } else {
                                AppError::Security(format!(
                                    "WebAuthn passkey assertion failed (0x{:08x})",
                                    hr.0 as u32
                                ))
                            }
                        })?;

                unwrap_dek_with_prf_secret(nonce_b64, &slot.wrapped_dek_b64, &prf_secret)
            }
            PasskeyKind::WindowsHelloDpapi => {
                verify_windows_hello(hwnd_raw, "Verify your identity to unlock StickyDock Vault")?;
                let ct = B64
                    .decode(&slot.wrapped_dek_b64)
                    .map_err(|e| AppError::Security(format!("Invalid DPAPI slot: {e}")))?;
                let pt = dpapi_unprotect(&ct)?;
                if pt.len() != 32 {
                    return Err(AppError::Security("DPAPI DEK length mismatch".to_string()));
                }
                let mut dek = Zeroizing::new([0u8; 32]);
                dek.copy_from_slice(&pt);
                Ok(dek)
            }
        }
    }

    pub fn capabilities() -> AuthCapabilities {
        AuthCapabilities {
            webauthn_api_version: webauthn_api_version(),
            windows_hello_available: is_windows_hello_available(),
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    pub fn enroll_passkey_slot(_hwnd: isize, _dek: &[u8; 32]) -> AppResult<PasskeySlot> {
        Err(AppError::Platform(
            "Windows Hello / WebAuthn is only supported on Windows".to_string(),
        ))
    }

    pub fn unlock_passkey_slot(_hwnd: isize, _slot: &PasskeySlot) -> AppResult<Zeroizing<[u8; 32]>> {
        Err(AppError::Platform(
            "Windows Hello / WebAuthn is only supported on Windows".to_string(),
        ))
    }

    pub fn capabilities() -> AuthCapabilities {
        AuthCapabilities {
            webauthn_api_version: 0,
            windows_hello_available: false,
        }
    }
}

pub use imp::{capabilities, enroll_passkey_slot, unlock_passkey_slot};

#[cfg(all(test, target_os = "windows"))]
pub(crate) use imp::{dpapi_protect, dpapi_unprotect};
