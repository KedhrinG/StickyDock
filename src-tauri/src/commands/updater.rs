use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use crate::error::{AppError, AppResult};

const GITHUB_REPO: &str = "KedhrinG/StickyDock";
const KEYRING_SERVICE: &str = "StickyDock";
const KEYRING_UPDATER_TOKEN: &str = "github_updater_token";
const USER_AGENT: &str = "StickyDock-Updater/1.0";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub using_private_token: bool,
    pub auth_source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterAuthInfo {
    pub has_saved_token: bool,
    pub has_gh_cli_token: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProgressEvent {
    pub event: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubAsset {
    id: u64,
    name: String,
    url: String,
    browser_download_url: String,
}

fn load_updater_token() -> Option<String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_UPDATER_TOKEN)
        .ok()
        .and_then(|e| e.get_password().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn detect_gh_cli_token() -> Option<String> {
    let mut cmd = std::process::Command::new("gh");
    cmd.args(["auth", "token"]);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let output = cmd.output().ok()?;
    if !output.status.success() {
        return None;
    }
    let token = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

#[tauri::command]
pub fn get_app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub fn get_updater_token_status() -> UpdaterAuthInfo {
    UpdaterAuthInfo {
        has_saved_token: load_updater_token().is_some(),
        has_gh_cli_token: detect_gh_cli_token().is_some(),
    }
}

#[tauri::command]
pub fn set_updater_token(token: String) -> AppResult<bool> {
    let trimmed = token.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(
            "GitHub token cannot be empty".to_string(),
        ));
    }
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_UPDATER_TOKEN)
        .map_err(|e| AppError::Security(format!("Keyring init failed: {e}")))?;
    entry
        .set_password(&trimmed)
        .map_err(|e| AppError::Security(format!("Failed to save GitHub updater token: {e}")))?;
    Ok(true)
}

#[tauri::command]
pub fn clear_updater_token() -> AppResult<bool> {
    if let Ok(entry) = keyring::Entry::new(KEYRING_SERVICE, KEYRING_UPDATER_TOKEN) {
        let _ = entry.delete_credential();
    }
    Ok(false)
}

fn build_http_client() -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| AppError::Platform(format!("HTTP client error: {e}")))
}

async fn resolve_github_asset_url(
    token: &str,
    asset_api_url: &str,
) -> AppResult<reqwest::Response> {
    // Request GitHub's asset API endpoint with auto-redirect disabled so the
    // Bearer token is never forwarded to GitHub's pre-signed Azure/S3 CDN URL.
    let no_redirect = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| AppError::Platform(format!("HTTP client error: {e}")))?;

    let resp = no_redirect
        .get(asset_api_url)
        .bearer_auth(token)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("GitHub asset request failed: {e}")))?;

    if resp.status().is_redirection() {
        let loc = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AppError::Platform("GitHub asset redirect missing Location header".to_string())
            })?
            .to_string();

        let http = build_http_client()?;
        let cdn_resp = http
            .get(&loc)
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Release asset download failed: {e}")))?;

        if !cdn_resp.status().is_success() {
            return Err(AppError::Platform(format!(
                "Release asset CDN returned HTTP {}",
                cdn_resp.status()
            )));
        }
        return Ok(cdn_resp);
    }

    if !resp.status().is_success() {
        let code = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!(
            "GitHub asset error {code}: {body}"
        )));
    }

    Ok(resp)
}

async fn fetch_private_release_and_manifest(
    http: &reqwest::Client,
    token: &str,
) -> AppResult<(GitHubRelease, serde_json::Value)> {
    let release_api = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
    let rel_resp = http
        .get(&release_api)
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("GitHub releases API failed: {e}")))?;

    if !rel_resp.status().is_success() {
        let code = rel_resp.status();
        let body = rel_resp.text().await.unwrap_or_default();
        return Err(AppError::Platform(format!(
            "GitHub API returned {code}: {body}"
        )));
    }

    let release: GitHubRelease = rel_resp
        .json()
        .await
        .map_err(|e| AppError::Platform(format!("Invalid GitHub release payload: {e}")))?;

    let latest_asset = release
        .assets
        .iter()
        .find(|a| a.name == "latest.json")
        .ok_or_else(|| {
            let tag = release.tag_name.as_deref().unwrap_or("latest");
            AppError::Platform(format!(
                "Release '{tag}' is still building or missing updater manifest latest.json"
            ))
        })?;

    let manifest_resp = resolve_github_asset_url(token, &latest_asset.url).await?;
    let manifest_bytes = manifest_resp
        .bytes()
        .await
        .map_err(|e| AppError::Platform(format!("Failed reading latest.json: {e}")))?;
    let manifest_json: serde_json::Value = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| AppError::Platform(format!("Invalid latest.json format: {e}")))?;

    Ok((release, manifest_json))
}

fn find_matching_asset_id(release: &GitHubRelease, download_url: &str) -> Option<u64> {
    if let Some(exact) = release
        .assets
        .iter()
        .find(|a| a.browser_download_url == download_url)
    {
        return Some(exact.id);
    }
    let fname = download_url.rsplit('/').next().unwrap_or("");
    if !fname.is_empty() {
        if let Some(by_name) = release.assets.iter().find(|a| a.name == fname) {
            return Some(by_name.id);
        }
    }
    None
}

async fn download_private_installer_with_progress(
    app: &AppHandle,
    token: &str,
    asset_id: u64,
) -> AppResult<Vec<u8>> {
    let asset_api_url =
        format!("https://api.github.com/repos/{GITHUB_REPO}/releases/assets/{asset_id}");
    let mut resp = resolve_github_asset_url(token, &asset_api_url).await?;
    let total = resp.content_length();
    let mut downloaded: u64 = 0;
    let mut bytes = Vec::with_capacity(total.unwrap_or(0) as usize);

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| AppError::Platform(format!("Installer download stream error: {e}")))?
    {
        downloaded += chunk.len() as u64;
        bytes.extend_from_slice(&chunk);
        let percent = total
            .filter(|&len| len > 0)
            .map(|len| ((downloaded.saturating_mul(100)) / len).min(100) as u8);
        let _ = app.emit(
            "updater:progress",
            UpdateProgressEvent {
                event: "progress".to_string(),
                downloaded,
                total,
                percent,
            },
        );
    }

    Ok(bytes)
}

struct ResolvedUpdate {
    update: Option<tauri_plugin_updater::Update>,
    private_ctx: Option<(String, GitHubRelease)>,
    auth_source: String,
}

async fn check_update_inner(app: &AppHandle) -> AppResult<ResolvedUpdate> {
    let updater = app
        .updater()
        .map_err(|e| AppError::Platform(format!("Updater init failed: {e}")))?;

    if let Some(tok) = load_updater_token() {
        let http = build_http_client()?;
        let (release, manifest) = fetch_private_release_and_manifest(&http, &tok).await?;
        let update = updater
            .restore_update(manifest)
            .map_err(|e| AppError::Platform(format!("Update check failed: {e}")))?;
        return Ok(ResolvedUpdate {
            update,
            private_ctx: Some((tok, release)),
            auth_source: "saved_token".to_string(),
        });
    }

    match updater.check().await {
        Ok(update) => Ok(ResolvedUpdate {
            update,
            private_ctx: None,
            auth_source: "public".to_string(),
        }),
        Err(public_err) => {
            if let Some(gh_tok) = detect_gh_cli_token() {
                let http = build_http_client()?;
                let (release, manifest) =
                    fetch_private_release_and_manifest(&http, &gh_tok).await?;
                let update = updater
                    .restore_update(manifest)
                    .map_err(|e| AppError::Platform(format!("Update check failed: {e}")))?;
                return Ok(ResolvedUpdate {
                    update,
                    private_ctx: Some((gh_tok, release)),
                    auth_source: "gh_cli".to_string(),
                });
            }

            let msg = public_err.to_string();
            if msg.contains("release JSON") || msg.contains("404") || msg.contains("Not Found") {
                Err(AppError::Platform(
                    "Could not fetch release manifest from GitHub. While KedhrinG/StickyDock is private, sign in with GitHub CLI (`gh auth login`) or paste a read-only GitHub token in Settings."
                        .to_string(),
                ))
            } else {
                Err(AppError::Platform(format!("Update check failed: {msg}")))
            }
        }
    }
}

#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> AppResult<UpdateCheckResult> {
    let current_version = app.package_info().version.to_string();
    let resolved = check_update_inner(&app).await?;
    let using_private_token = resolved.auth_source != "public";

    match resolved.update {
        Some(update) => Ok(UpdateCheckResult {
            available: true,
            current_version,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            pub_date: update.date.map(|d| d.to_string()),
            using_private_token,
            auth_source: resolved.auth_source,
        }),
        None => Ok(UpdateCheckResult {
            available: false,
            current_version,
            version: None,
            notes: None,
            pub_date: None,
            using_private_token,
            auth_source: resolved.auth_source,
        }),
    }
}

#[tauri::command]
pub async fn download_and_install_update(app: AppHandle) -> AppResult<()> {
    let resolved = check_update_inner(&app).await?;
    let Some(update) = resolved.update else {
        return Err(AppError::Platform(
            "No update available to install".to_string(),
        ));
    };

    let _ = app.emit(
        "updater:progress",
        UpdateProgressEvent {
            event: "started".to_string(),
            downloaded: 0,
            total: None,
            percent: Some(0),
        },
    );

    if let Some((token, release)) = resolved.private_ctx {
        let asset_id =
            find_matching_asset_id(&release, update.download_url.as_str()).ok_or_else(|| {
                AppError::Platform(format!(
                    "Matching installer asset not found for target {}",
                    update.target
                ))
            })?;

        let bytes = download_private_installer_with_progress(&app, &token, asset_id).await?;
        let total = bytes.len() as u64;
        let _ = app.emit(
            "updater:progress",
            UpdateProgressEvent {
                event: "installing".to_string(),
                downloaded: total,
                total: Some(total),
                percent: Some(100),
            },
        );
        update
            .install(&bytes)
            .map_err(|e| AppError::Platform(format!("Update install failed: {e}")))?;
    } else {
        let downloaded_acc = Arc::new(AtomicU64::new(0));
        let app_for_progress = app.clone();
        let acc_for_progress = downloaded_acc.clone();
        let app_for_finish = app.clone();
        let acc_for_finish = downloaded_acc.clone();

        update
            .download_and_install(
                move |chunk_length, content_length| {
                    let total_dl =
                        acc_for_progress.fetch_add(chunk_length as u64, Ordering::SeqCst)
                            + chunk_length as u64;
                    let percent = content_length
                        .filter(|&len| len > 0)
                        .map(|len| ((total_dl.saturating_mul(100)) / len).min(100) as u8);
                    let _ = app_for_progress.emit(
                        "updater:progress",
                        UpdateProgressEvent {
                            event: "progress".to_string(),
                            downloaded: total_dl,
                            total: content_length,
                            percent,
                        },
                    );
                },
                move || {
                    let total_dl = acc_for_finish.load(Ordering::SeqCst);
                    let _ = app_for_finish.emit(
                        "updater:progress",
                        UpdateProgressEvent {
                            event: "installing".to_string(),
                            downloaded: total_dl,
                            total: Some(total_dl),
                            percent: Some(100),
                        },
                    );
                },
            )
            .await
            .map_err(|e| AppError::Platform(format!("Update install failed: {e}")))?;
    }

    app.restart();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_matching_asset_id_exact_and_filename() {
        let rel = GitHubRelease {
            tag_name: Some("v0.1.2".to_string()),
            assets: vec![
                GitHubAsset {
                    id: 101,
                    name: "latest.json".to_string(),
                    url: "https://api.github.com/repos/KedhrinG/StickyDock/releases/assets/101"
                        .to_string(),
                    browser_download_url: "https://github.com/KedhrinG/StickyDock/releases/download/v0.1.2/latest.json".to_string(),
                },
                GitHubAsset {
                    id: 202,
                    name: "StickyDock_0.1.2_x64-setup.exe".to_string(),
                    url: "https://api.github.com/repos/KedhrinG/StickyDock/releases/assets/202"
                        .to_string(),
                    browser_download_url: "https://github.com/KedhrinG/StickyDock/releases/download/v0.1.2/StickyDock_0.1.2_x64-setup.exe".to_string(),
                },
            ],
        };

        assert_eq!(
            find_matching_asset_id(
                &rel,
                "https://github.com/KedhrinG/StickyDock/releases/download/v0.1.2/StickyDock_0.1.2_x64-setup.exe"
            ),
            Some(202)
        );
        assert_eq!(
            find_matching_asset_id(&rel, "https://cdn.example.com/other/StickyDock_0.1.2_x64-setup.exe"),
            Some(202)
        );
        assert_eq!(find_matching_asset_id(&rel, "https://github.com/missing.exe"), None);
    }
}
