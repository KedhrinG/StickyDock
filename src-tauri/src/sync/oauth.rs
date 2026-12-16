use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use parking_lot::Mutex;
use rand::rngs::OsRng;
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::db::now_unix_secs;
use crate::error::{AppError, AppResult};
use crate::models::GoogleAuthStatus;

const KEYRING_SERVICE: &str = "StickyDock";
const KEYRING_REFRESH_USER: &str = "google_oauth_refresh_token";
const KEYRING_EMAIL_USER: &str = "google_oauth_account_email";

const GOOGLE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_USERINFO_ENDPOINT: &str = "https://www.googleapis.com/oauth2/v2/userinfo";
const OAUTH_SCOPES: &str = "https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/drive.appdata https://www.googleapis.com/auth/userinfo.email";

#[derive(Clone)]
struct CachedAccessToken {
    access_token: String,
    expires_at: i64,
}

#[derive(Deserialize)]
struct BrokerRefreshResponse {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct UserInfoResponse {
    email: Option<String>,
}

pub struct GoogleAuthManager {
    pub http: reqwest::Client,
    cached_token: Mutex<Option<CachedAccessToken>>,
    next_login_id: AtomicU64,
    pending_cancel: Mutex<Option<(u64, oneshot::Sender<()>)>>,
}

impl Default for GoogleAuthManager {
    fn default() -> Self {
        Self::new()
    }
}

impl GoogleAuthManager {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            cached_token: Mutex::new(None),
            next_login_id: AtomicU64::new(1),
            pending_cancel: Mutex::new(None),
        }
    }

    fn begin_login_attempt(&self) -> (u64, oneshot::Receiver<()>) {
        let id = self.next_login_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        let prev = self.pending_cancel.lock().replace((id, tx));
        if let Some((_, old_tx)) = prev {
            let _ = old_tx.send(());
        }
        (id, rx)
    }

    fn finish_login_attempt(&self, id: u64) {
        let mut guard = self.pending_cancel.lock();
        if let Some((cur_id, _)) = guard.as_ref() {
            if *cur_id == id {
                *guard = None;
            }
        }
    }

    pub fn cancel_pending_sign_in(&self) {
        let pending = self.pending_cancel.lock().take();
        if let Some((_, tx)) = pending {
            let _ = tx.send(());
        }
    }

    pub fn is_signed_in(&self) -> bool {
        self.cached_token.lock().is_some()
            || read_keyring(KEYRING_REFRESH_USER)
                .ok()
                .flatten()
                .is_some()
    }

    pub fn status(&self, has_client_id: bool, has_auth_broker: bool) -> GoogleAuthStatus {
        let refresh = read_keyring(KEYRING_REFRESH_USER).ok().flatten();
        let email = read_keyring(KEYRING_EMAIL_USER).ok().flatten();
        let has_builtin_client = option_env!("STICKYDOCK_GOOGLE_CLIENT_ID")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let eff_client_id = has_client_id || has_builtin_client;
        GoogleAuthStatus {
            signed_in: refresh.is_some(),
            email,
            has_client_id: eff_client_id,
            has_builtin_client,
            has_auth_broker,
            ready: has_auth_broker || eff_client_id,
        }
    }

    pub fn sign_out(&self, has_client_id: bool, has_auth_broker: bool) -> GoogleAuthStatus {
        *self.cached_token.lock() = None;
        let _ = delete_keyring(KEYRING_REFRESH_USER);
        let _ = delete_keyring(KEYRING_EMAIL_USER);
        let has_builtin_client = option_env!("STICKYDOCK_GOOGLE_CLIENT_ID")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let eff_client_id = has_client_id || has_builtin_client;
        GoogleAuthStatus {
            signed_in: false,
            email: None,
            has_client_id: eff_client_id,
            has_builtin_client,
            has_auth_broker,
            ready: has_auth_broker || eff_client_id,
        }
    }

    /// 1-click Google OAuth via StickyDock's stateless Vercel Auth Broker.
    /// Keeps Google Client Secret server-side so no secret ships in public binaries.
    pub async fn sign_in_via_broker(&self, broker_url: &str) -> AppResult<GoogleAuthStatus> {
        let clean_broker = broker_url.trim().trim_end_matches('/');
        if !clean_broker.starts_with("https://") && !clean_broker.starts_with("http://") {
            return Err(AppError::InvalidInput(
                "Auth broker URL must start with https://".to_string(),
            ));
        }

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();

        let mut nonce_bytes = [0u8; 24];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = URL_SAFE_NO_PAD.encode(nonce_bytes);

        let start_url = format!(
            "{clean_broker}/api/auth/google/start?port={port}&nonce={}",
            urlencoding::encode(&nonce)
        );
        let (attempt_id, cancel_rx) = self.begin_login_attempt();
        if let Err(err) = open_browser_url(&start_url) {
            self.finish_login_attempt(attempt_id);
            return Err(err);
        }

        let wait_res = wait_for_broker_callback(listener, &nonce, cancel_rx).await;
        self.finish_login_attempt(attempt_id);
        let (access_token, refresh_token, expires_in, email) = wait_res?;

        if !refresh_token.is_empty() {
            write_keyring(KEYRING_REFRESH_USER, &refresh_token)?;
        }
        let expires_at = now_unix_secs() + expires_in;
        *self.cached_token.lock() = Some(CachedAccessToken {
            access_token,
            expires_at,
        });
        if let Some(ref em) = email {
            if !em.trim().is_empty() {
                let _ = write_keyring(KEYRING_EMAIL_USER, em);
            }
        }

        let has_builtin_client = option_env!("STICKYDOCK_GOOGLE_CLIENT_ID")
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        Ok(GoogleAuthStatus {
            signed_in: true,
            email,
            has_client_id: has_builtin_client,
            has_builtin_client,
            has_auth_broker: true,
            ready: true,
        })
    }

    pub async fn refresh_via_broker(&self, broker_url: &str) -> AppResult<String> {
        let now = now_unix_secs();
        if let Some(cached) = self.cached_token.lock().clone() {
            if cached.expires_at > now + 60 {
                return Ok(cached.access_token);
            }
        }

        let clean_broker = broker_url.trim().trim_end_matches('/');
        let refresh_token = read_keyring(KEYRING_REFRESH_USER)?
            .ok_or_else(|| AppError::Security("Not signed in to Google".to_string()))?;

        let resp = self
            .http
            .post(format!("{clean_broker}/api/auth/google/refresh"))
            .json(&serde_json::json!({ "refresh_token": refresh_token }))
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Auth broker refresh failed: {e}")))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Security(format!(
                "Google session expired or revoked: {body}"
            )));
        }

        let data: BrokerRefreshResponse = resp
            .json()
            .await
            .map_err(|e| AppError::Platform(format!("Invalid broker refresh payload: {e}")))?;

        if let Some(ref new_refresh) = data.refresh_token {
            let _ = write_keyring(KEYRING_REFRESH_USER, new_refresh);
        }

        let expires_at = now_unix_secs() + data.expires_in.unwrap_or(3600);
        *self.cached_token.lock() = Some(CachedAccessToken {
            access_token: data.access_token.clone(),
            expires_at,
        });
        Ok(data.access_token)
    }

    pub async fn sign_in(
        &self,
        client_id: &str,
        client_secret: Option<&str>,
    ) -> AppResult<GoogleAuthStatus> {
        let clean_id = client_id.trim();
        if clean_id.is_empty() {
            return Err(AppError::InvalidInput(
                "Google OAuth Client ID is required (see docs/GOOGLE_OAUTH_SETUP.md)".to_string(),
            ));
        }

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let redirect_uri = format!("http://127.0.0.1:{port}/callback");

        let (verifier, challenge) = generate_pkce();
        let mut state_bytes = [0u8; 16];
        OsRng.fill_bytes(&mut state_bytes);
        let state_token = URL_SAFE_NO_PAD.encode(state_bytes);

        let auth_url = format!(
            "{GOOGLE_AUTH_ENDPOINT}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent&state={}",
            urlencoding::encode(clean_id),
            urlencoding::encode(&redirect_uri),
            urlencoding::encode(OAUTH_SCOPES),
            urlencoding::encode(&challenge),
            urlencoding::encode(&state_token),
        );

        let (attempt_id, cancel_rx) = self.begin_login_attempt();
        if let Err(err) = open_browser_url(&auth_url) {
            self.finish_login_attempt(attempt_id);
            return Err(err);
        }

        let code_res = wait_for_oauth_callback(listener, &state_token, cancel_rx).await;
        self.finish_login_attempt(attempt_id);
        let code = code_res?;

        let mut form: Vec<(&str, &str)> = vec![
            ("client_id", clean_id),
            ("code", &code),
            ("code_verifier", &verifier),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &redirect_uri),
        ];
        if let Some(sec) = client_secret.map(str::trim).filter(|s| !s.is_empty()) {
            form.push(("client_secret", sec));
        }

        let resp = self
            .http
            .post(GOOGLE_TOKEN_ENDPOINT)
            .form(&form)
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Google token exchange failed: {e}")))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Platform(format!(
                "Google token exchange rejected: {body}"
            )));
        }

        let token_data: TokenResponse = resp
            .json()
            .await
            .map_err(|e| AppError::Platform(format!("Invalid token response: {e}")))?;

        if let Some(ref refresh) = token_data.refresh_token {
            write_keyring(KEYRING_REFRESH_USER, refresh)?;
        }

        let expires_at = now_unix_secs() + token_data.expires_in.unwrap_or(3600);
        *self.cached_token.lock() = Some(CachedAccessToken {
            access_token: token_data.access_token.clone(),
            expires_at,
        });

        let email = fetch_google_email(&self.http, &token_data.access_token).await;
        if let Some(ref em) = email {
            let _ = write_keyring(KEYRING_EMAIL_USER, em);
        }

        Ok(GoogleAuthStatus {
            signed_in: true,
            email,
            has_client_id: true,
            has_builtin_client: option_env!("STICKYDOCK_GOOGLE_CLIENT_ID")
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false),
            has_auth_broker: false,
            ready: true,
        })
    }

    pub async fn get_valid_access_token(
        &self,
        client_id: &str,
        client_secret: Option<&str>,
    ) -> AppResult<String> {
        let now = now_unix_secs();
        if let Some(cached) = self.cached_token.lock().clone() {
            if cached.expires_at > now + 60 {
                return Ok(cached.access_token);
            }
        }

        let clean_id = client_id.trim();
        if clean_id.is_empty() {
            return Err(AppError::InvalidInput(
                "Google OAuth Client ID is not configured".to_string(),
            ));
        }

        let refresh_token = read_keyring(KEYRING_REFRESH_USER)?
            .ok_or_else(|| AppError::Security("Not signed in to Google".to_string()))?;

        let mut form: Vec<(&str, &str)> = vec![
            ("client_id", clean_id),
            ("refresh_token", &refresh_token),
            ("grant_type", "refresh_token"),
        ];
        if let Some(sec) = client_secret.map(str::trim).filter(|s| !s.is_empty()) {
            form.push(("client_secret", sec));
        }

        let resp = self
            .http
            .post(GOOGLE_TOKEN_ENDPOINT)
            .form(&form)
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Google token refresh failed: {e}")))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Security(format!(
                "Google session expired or revoked: {body}"
            )));
        }

        let token_data: TokenResponse = resp
            .json()
            .await
            .map_err(|e| AppError::Platform(format!("Invalid refresh response: {e}")))?;

        if let Some(ref new_refresh) = token_data.refresh_token {
            let _ = write_keyring(KEYRING_REFRESH_USER, new_refresh);
        }

        let expires_at = now_unix_secs() + token_data.expires_in.unwrap_or(3600);
        *self.cached_token.lock() = Some(CachedAccessToken {
            access_token: token_data.access_token.clone(),
            expires_at,
        });

        Ok(token_data.access_token)
    }
}

pub fn generate_pkce() -> (String, String) {
    let mut verifier_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut verifier_bytes);
    let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

async fn fetch_google_email(http: &reqwest::Client, access_token: &str) -> Option<String> {
    let resp = http
        .get(GOOGLE_USERINFO_ENDPOINT)
        .bearer_auth(access_token)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<UserInfoResponse>().await.ok()?.email
}

async fn accept_with_cancel(
    listener: &TcpListener,
    mut cancel_rx: oneshot::Receiver<()>,
) -> AppResult<tokio::net::TcpStream> {
    tokio::select! {
        res = tokio::time::timeout(Duration::from_secs(180), listener.accept()) => {
            let accept_res = res.map_err(|_| {
                AppError::Platform("Google sign-in timed out after 3 minutes".to_string())
            })?;
            let (stream, _) = accept_res?;
            Ok(stream)
        }
        _ = &mut cancel_rx => {
            Err(AppError::Security("Google sign-in cancelled.".to_string()))
        }
    }
}

async fn wait_for_oauth_callback(
    listener: TcpListener,
    expected_state: &str,
    cancel_rx: oneshot::Receiver<()>,
) -> AppResult<String> {
    let mut stream = accept_with_cancel(&listener, cancel_rx).await?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).await?;
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("");
    let query = path_and_query.split_once('?').map(|(_, q)| q).unwrap_or("");

    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let val = urlencoding::decode(v).unwrap_or_default().into_owned();
            match k {
                "code" => code = Some(val),
                "state" => state = Some(val),
                "error" => error = Some(val),
                _ => {}
            }
        }
    }

    let ok = error.is_none()
        && code.is_some()
        && state.as_deref() == Some(expected_state);

    let html = if ok {
        "<html><body style='font-family:system-ui;padding:32px;background:#0f172a;color:#f8fafc;'><h2>StickyDock Connected</h2><p>You may close this tab and return to StickyDock.</p></body></html>"
    } else {
        "<html><body style='font-family:system-ui;padding:32px;background:#0f172a;color:#fecaca;'><h2>Google Sign-In Cancelled or Failed</h2><p>Please close this tab and try again in StickyDock.</p></body></html>"
    };

    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(http_resp.as_bytes()).await;
    let _ = stream.flush().await;

    if let Some(err) = error {
        return Err(AppError::Security(format!("Google OAuth error: {err}")));
    }
    if state.as_deref() != Some(expected_state) {
        return Err(AppError::Security("Google OAuth state mismatch".to_string()));
    }
    code.ok_or_else(|| AppError::Security("Missing OAuth authorization code".to_string()))
}

async fn wait_for_broker_callback(
    listener: TcpListener,
    expected_nonce: &str,
    cancel_rx: oneshot::Receiver<()>,
) -> AppResult<(String, String, i64, Option<String>)> {
    let mut stream = accept_with_cancel(&listener, cancel_rx).await?;
    let mut buf = [0u8; 8192];
    let n = stream.read(&mut buf).await?;
    let req_str = String::from_utf8_lossy(&buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("");
    let query = path_and_query.split_once('?').map(|(_, q)| q).unwrap_or("");

    let mut nonce: Option<String> = None;
    let mut error: Option<String> = None;
    let mut access_token: Option<String> = None;
    let mut refresh_token = String::new();
    let mut expires_in: i64 = 3600;
    let mut email: Option<String> = None;

    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let val = urlencoding::decode(v).unwrap_or_default().into_owned();
            match k {
                "nonce" => nonce = Some(val),
                "error" => error = Some(val),
                "access_token" => access_token = Some(val),
                "refresh_token" => refresh_token = val,
                "expires_in" => {
                    if let Ok(sec) = val.parse::<i64>() {
                        expires_in = sec;
                    }
                }
                "email" if !val.trim().is_empty() => email = Some(val),
                _ => {}
            }
        }
    }

    let ok = error.is_none()
        && access_token.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
        && nonce.as_deref() == Some(expected_nonce);

    let html = if ok {
        "<html><body style='font-family:system-ui;padding:32px;background:#0f172a;color:#f8fafc;'><h2>StickyDock Connected</h2><p>You may close this tab and return to StickyDock.</p></body></html>"
    } else {
        "<html><body style='font-family:system-ui;padding:32px;background:#0f172a;color:#fecaca;'><h2>Google Sign-In Cancelled or Failed</h2><p>Please close this tab and try again in StickyDock.</p></body></html>"
    };

    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(http_resp.as_bytes()).await;
    let _ = stream.flush().await;

    if let Some(err) = error {
        return Err(AppError::Security(format!("Google OAuth error: {err}")));
    }
    if nonce.as_deref() != Some(expected_nonce) {
        return Err(AppError::Security("Google OAuth nonce mismatch".to_string()));
    }
    let at = access_token
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::Security("Missing Google access token".to_string()))?;
    Ok((at, refresh_token, expires_in, email))
}

fn open_browser_url(url: &str) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
            .map_err(|e| AppError::Platform(format!("Failed to open browser: {e}")))?;
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = url;
        Err(AppError::Platform(
            "Browser launch is implemented for Windows".to_string(),
        ))
    }
}

fn write_keyring(user: &str, secret: &str) -> AppResult<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|e| AppError::Platform(format!("Keyring error: {e}")))?;
    entry
        .set_password(secret)
        .map_err(|e| AppError::Platform(format!("Failed to store credential: {e}")))
}

fn read_keyring(user: &str) -> AppResult<Option<String>> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|e| AppError::Platform(format!("Keyring error: {e}")))?;
    match entry.get_password() {
        Ok(val) => Ok(Some(val)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::Platform(format!("Failed to read credential: {err}"))),
    }
}

fn delete_keyring(user: &str) -> AppResult<()> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user)
        .map_err(|e| AppError::Platform(format!("Keyring error: {e}")))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AppError::Platform(format!("Failed to delete credential: {err}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    async fn test_cancel_pending_broker_sign_in() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback listener");
        let (tx, rx) = oneshot::channel();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(25)).await;
            let _ = tx.send(());
        });

        let started = Instant::now();
        let res = wait_for_broker_callback(listener, "expected-nonce", rx).await;
        assert!(started.elapsed() < Duration::from_secs(1));
        match res {
            Err(AppError::Security(msg)) => assert!(msg.contains("cancelled"), "unexpected msg: {msg}"),
            other => panic!("expected cancelled security error, got: {other:?}"),
        }
    }
}
