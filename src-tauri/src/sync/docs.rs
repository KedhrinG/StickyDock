use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::db::{media as db_media, notes, Database};
use crate::error::{AppError, AppResult};
use crate::models::{MirrorDocResult, MirrorMode, Note, ShareDocResult, ShareRole};
use crate::security::VaultManager;
use crate::sync::drive::{ensure_folders, DriveFolders};

const DOCS_API_BASE: &str = "https://docs.googleapis.com/v1/documents";
const DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveHeadCheck {
    head_revision_id: Option<String>,
    web_view_link: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CreatedDoc {
    document_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocRead {
    body: Option<DocBody>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocBody {
    content: Vec<DocStructuralElement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DocStructuralElement {
    end_index: Option<i64>,
}

#[derive(Deserialize)]
struct DrivePermissionsList {
    permissions: Vec<DrivePermission>,
}

#[derive(Deserialize)]
struct DrivePermission {
    id: String,
    #[serde(rename = "type")]
    perm_type: String,
}

#[derive(Deserialize)]
struct TipTapNode {
    #[serde(rename = "type")]
    node_type: String,
    attrs: Option<serde_json::Value>,
    marks: Option<Vec<TipTapMark>>,
    text: Option<String>,
    content: Option<Vec<TipTapNode>>,
}

#[derive(Deserialize)]
struct TipTapMark {
    #[serde(rename = "type")]
    mark_type: String,
    attrs: Option<serde_json::Value>,
}

fn extract_sha_from_src(src: &str) -> Option<String> {
    for prefix in ["http://sdmedia.localhost/", "sdmedia://", "sdmedia:"] {
        if let Some(rest) = src.strip_prefix(prefix) {
            let sha = rest.chars().take(64).collect::<String>().to_lowercase();
            if sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
                return Some(sha);
            }
        }
    }
    None
}

/// Converts a StickyDock Note (TipTap JSON or plain text) into Google Docs API v1 `batchUpdate` requests.
/// Inline images use public/Drive URLs when available; embedded videos become clickable Drive links.
pub fn build_docs_requests_from_note(
    note: &Note,
    media_drive_urls: &HashMap<String, String>,
) -> Vec<serde_json::Value> {
    let mut requests: Vec<serde_json::Value> = Vec::new();
    let mut cursor: i64 = 1; // Google Docs body begins at index 1

    let parsed = serde_json::from_str::<TipTapNode>(&note.content_json).ok();
    let blocks: Vec<TipTapNode> = match parsed {
        Some(doc) if doc.node_type == "doc" => doc.content.unwrap_or_default(),
        _ => note
            .plain_text
            .lines()
            .map(|line| TipTapNode {
                node_type: "paragraph".to_string(),
                attrs: None,
                marks: None,
                text: None,
                content: if line.is_empty() {
                    None
                } else {
                    Some(vec![TipTapNode {
                        node_type: "text".to_string(),
                        attrs: None,
                        marks: None,
                        text: Some(line.to_string()),
                        content: None,
                    }])
                },
            })
            .collect(),
    };

    for block in blocks {
        match block.node_type.as_str() {
            "heading" => {
                let level = block
                    .attrs
                    .as_ref()
                    .and_then(|a| a.get("level"))
                    .and_then(|v| v.as_i64())
                    .unwrap_or(1)
                    .clamp(1, 3);
                let start = cursor;
                cursor = append_inline_runs(&mut requests, cursor, block.content.as_deref());
                cursor = insert_text(&mut requests, cursor, "\n");
                let named_style = match level {
                    1 => "HEADING_1",
                    2 => "HEADING_2",
                    _ => "HEADING_3",
                };
                requests.push(serde_json::json!({
                    "updateParagraphStyle": {
                        "range": { "startIndex": start, "endIndex": cursor },
                        "paragraphStyle": { "namedStyleType": named_style },
                        "fields": "namedStyleType"
                    }
                }));
            }
            "bulletList" | "orderedList" | "taskList" => {
                let is_task = block.node_type == "taskList";
                let is_ordered = block.node_type == "orderedList";
                for item in block.content.unwrap_or_default() {
                    let start = cursor;
                    if is_task {
                        let checked = item
                            .attrs
                            .as_ref()
                            .and_then(|a| a.get("checked"))
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        cursor = insert_text(
                            &mut requests,
                            cursor,
                            if checked { "☑ " } else { "☐ " },
                        );
                    }
                    for child in item.content.unwrap_or_default() {
                        cursor = append_inline_runs(&mut requests, cursor, child.content.as_deref());
                    }
                    cursor = insert_text(&mut requests, cursor, "\n");
                    if !is_task {
                        requests.push(serde_json::json!({
                            "createParagraphBullets": {
                                "range": { "startIndex": start, "endIndex": cursor },
                                "bulletPreset": if is_ordered { "NUMBERED_DECIMAL_ALPHA_ROMAN" } else { "BULLET_DISC_CIRCLE_SQUARE" }
                            }
                        }));
                    }
                }
            }
            "codeBlock" => {
                let start = cursor;
                cursor = append_inline_runs(&mut requests, cursor, block.content.as_deref());
                cursor = insert_text(&mut requests, cursor, "\n");
                if cursor > start + 1 {
                    requests.push(serde_json::json!({
                        "updateTextStyle": {
                            "range": { "startIndex": start, "endIndex": cursor - 1 },
                            "textStyle": {
                                "weightedFontFamily": { "fontFamily": "Consolas" }
                            },
                            "fields": "weightedFontFamily"
                        }
                    }));
                }
            }
            "image" => {
                let src = block
                    .attrs
                    .as_ref()
                    .and_then(|a| a.get("src"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if let Some(sha) = extract_sha_from_src(src) {
                    if let Some(drive_url) = media_drive_urls.get(&sha) {
                        let label = "[Embedded Image — View in Google Drive]";
                        let start = cursor;
                        cursor = insert_text(&mut requests, cursor, label);
                        let end = cursor;
                        cursor = insert_text(&mut requests, cursor, "\n");
                        requests.push(serde_json::json!({
                            "updateTextStyle": {
                                "range": { "startIndex": start, "endIndex": end },
                                "textStyle": { "link": { "url": drive_url } },
                                "fields": "link"
                            }
                        }));
                    }
                }
            }
            "stickyVideo" => {
                let sha = block
                    .attrs
                    .as_ref()
                    .and_then(|a| a.get("sha256"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let title = block
                    .attrs
                    .as_ref()
                    .and_then(|a| a.get("title"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Video");
                let label = format!("🎬 Watch Video ({title})");
                let start = cursor;
                cursor = insert_text(&mut requests, cursor, &label);
                let end = cursor;
                cursor = insert_text(&mut requests, cursor, "\n");
                if let Some(drive_url) = media_drive_urls.get(&sha) {
                    requests.push(serde_json::json!({
                        "updateTextStyle": {
                            "range": { "startIndex": start, "endIndex": end },
                            "textStyle": { "link": { "url": drive_url } },
                            "fields": "link"
                        }
                    }));
                }
            }
            "horizontalRule" => {
                cursor = insert_text(&mut requests, cursor, "────────────────────\n");
            }
            _ => {
                cursor = append_inline_runs(&mut requests, cursor, block.content.as_deref());
                cursor = insert_text(&mut requests, cursor, "\n");
            }
        }
    }

    requests
}

fn insert_text(requests: &mut Vec<serde_json::Value>, index: i64, text: &str) -> i64 {
    if text.is_empty() {
        return index;
    }
    let utf16_len = text.encode_utf16().count() as i64;
    requests.push(serde_json::json!({
        "insertText": {
            "location": { "index": index },
            "text": text
        }
    }));
    index + utf16_len
}

fn append_inline_runs(
    requests: &mut Vec<serde_json::Value>,
    mut cursor: i64,
    nodes: Option<&[TipTapNode]>,
) -> i64 {
    let Some(list) = nodes else {
        return cursor;
    };

    for node in list {
        if node.node_type == "hardBreak" {
            cursor = insert_text(requests, cursor, "\n");
            continue;
        }
        if node.node_type != "text" {
            cursor = append_inline_runs(requests, cursor, node.content.as_deref());
            continue;
        }

        let text = node.text.as_deref().unwrap_or("");
        if text.is_empty() {
            continue;
        }
        let start = cursor;
        cursor = insert_text(requests, cursor, text);
        let end = cursor;

        if let Some(ref marks) = node.marks {
            let mut style = serde_json::Map::new();
            let mut fields: Vec<&str> = Vec::new();
            for m in marks {
                match m.mark_type.as_str() {
                    "bold" => {
                        style.insert("bold".into(), serde_json::json!(true));
                        fields.push("bold");
                    }
                    "italic" => {
                        style.insert("italic".into(), serde_json::json!(true));
                        fields.push("italic");
                    }
                    "underline" => {
                        style.insert("underline".into(), serde_json::json!(true));
                        fields.push("underline");
                    }
                    "strike" => {
                        style.insert("strikethrough".into(), serde_json::json!(true));
                        fields.push("strikethrough");
                    }
                    "link" => {
                        if let Some(href) = m
                            .attrs
                            .as_ref()
                            .and_then(|a| a.get("href"))
                            .and_then(|v| v.as_str())
                        {
                            style.insert("link".into(), serde_json::json!({ "url": href }));
                            fields.push("link");
                        }
                    }
                    _ => {}
                }
            }
            if !fields.is_empty() {
                requests.push(serde_json::json!({
                    "updateTextStyle": {
                        "range": { "startIndex": start, "endIndex": end },
                        "textStyle": serde_json::Value::Object(style),
                        "fields": fields.join(",")
                    }
                }));
            }
        }
    }
    cursor
}

async fn ensure_media_drive_links(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    folders: &DriveFolders,
    note_id: &str,
) -> AppResult<HashMap<String, String>> {
    let mut map = HashMap::new();
    let media_items = db_media::list_media_for_note(db, note_id)?;
    for item in media_items {
        let drive_id = match db_media::get_media_drive_id(db, &item.sha256)? {
            Some(id) => id,
            None => {
                // Upload missing media blob before mirroring doc
                let (asset, bytes) =
                    crate::media::load_media_bytes(media_dir, db, vault, &item.sha256)?;
                let part_meta = reqwest::multipart::Part::text(
                    serde_json::json!({
                        "name": format!("{}.{}", asset.sha256, asset.ext),
                        "parents": [folders.media_id],
                    })
                    .to_string(),
                )
                .mime_str("application/json; charset=UTF-8")
                .map_err(|e| AppError::Platform(e.to_string()))?;
                let part_file = reqwest::multipart::Part::bytes(bytes)
                    .mime_str(&asset.mime_type)
                    .map_err(|e| AppError::Platform(e.to_string()))?;
                let form = reqwest::multipart::Form::new()
                    .part("metadata", part_meta)
                    .part("file", part_file);
                let resp = http
                    .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id")
                    .bearer_auth(token)
                    .multipart(form)
                    .send()
                    .await
                    .map_err(|e| AppError::Platform(format!("Media upload failed: {e}")))?;
                if !resp.status().is_success() {
                    continue;
                }
                #[derive(Deserialize)]
                struct IdOnly {
                    id: String,
                }
                let parsed: IdOnly = resp
                    .json()
                    .await
                    .map_err(|e| AppError::Platform(e.to_string()))?;
                db_media::set_media_drive_id(db, &item.sha256, &parsed.id)?;
                parsed.id
            }
        };
        map.insert(
            item.sha256,
            format!("https://drive.google.com/file/d/{drive_id}/view"),
        );
    }
    Ok(map)
}

pub async fn mirror_note_to_google_doc(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    media_dir: &Path,
    vault: &VaultManager,
    note_id: &str,
    mode: MirrorMode,
) -> AppResult<MirrorDocResult> {
    let note = notes::get_note(db, note_id)?;
    let folders = ensure_folders(http, token, db).await?;
    let media_links =
        ensure_media_drive_links(http, token, db, media_dir, vault, &folders, note_id).await?;

    let mut target_doc_id = match mode {
        MirrorMode::CreateNew => None,
        MirrorMode::Auto | MirrorMode::OverwriteExisting => note.linked_doc_id.clone(),
    };

    if let Some(ref existing_id) = target_doc_id {
        let head_resp = http
            .get(format!("{DRIVE_FILES_URL}/{existing_id}"))
            .bearer_auth(token)
            .query(&[("fields", "headRevisionId,webViewLink")])
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Doc revision check failed: {e}")))?;

        if head_resp.status().as_u16() == 404 {
            target_doc_id = None;
        } else if head_resp.status().is_success() {
            let head: DriveHeadCheck = head_resp
                .json()
                .await
                .map_err(|e| AppError::Platform(e.to_string()))?;

            if mode == MirrorMode::Auto
                && note.linked_doc_revision_id.is_some()
                && head.head_revision_id.as_deref() != note.linked_doc_revision_id.as_deref()
            {
                return Ok(MirrorDocResult {
                    status: "external_edit_detected".to_string(),
                    doc_id: existing_id.clone(),
                    doc_url: head.web_view_link.unwrap_or_else(|| {
                        format!("https://docs.google.com/document/d/{existing_id}/edit")
                    }),
                    revision_id: head.head_revision_id,
                });
            }
        }
    }

    let doc_id = match target_doc_id {
        Some(existing_id) => {
            // Clear existing doc body before writing fresh content
            let doc_resp = http
                .get(format!("{DOCS_API_BASE}/{existing_id}"))
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| AppError::Platform(format!("Failed to read Google Doc: {e}")))?;

            if doc_resp.status().is_success() {
                if let Ok(doc_read) = doc_resp.json::<DocRead>().await {
                    let max_end = doc_read
                        .body
                        .map(|b| {
                            b.content
                                .into_iter()
                                .filter_map(|el| el.end_index)
                                .max()
                                .unwrap_or(1)
                        })
                        .unwrap_or(1);
                    if max_end > 2 {
                        let clear_req = serde_json::json!({
                            "requests": [{
                                "deleteContentRange": {
                                    "range": { "startIndex": 1, "endIndex": max_end - 1 }
                                }
                            }]
                        });
                        let _ = http
                            .post(format!("{DOCS_API_BASE}/{existing_id}:batchUpdate"))
                            .bearer_auth(token)
                            .json(&clear_req)
                            .send()
                            .await;
                    }
                }
            }
            existing_id
        }
        None => {
            let title = if note.title.trim().is_empty() {
                "StickyDock Note".to_string()
            } else {
                note.title.clone()
            };
            let create_resp = http
                .post(DOCS_API_BASE)
                .bearer_auth(token)
                .json(&serde_json::json!({ "title": title }))
                .send()
                .await
                .map_err(|e| AppError::Platform(format!("Google Docs create failed: {e}")))?;

            if !create_resp.status().is_success() {
                let body = create_resp.text().await.unwrap_or_default();
                return Err(AppError::Platform(format!("Google Docs create error: {body}")));
            }
            let created: CreatedDoc = create_resp
                .json()
                .await
                .map_err(|e| AppError::Platform(e.to_string()))?;
            created.document_id
        }
    };

    let requests = build_docs_requests_from_note(&note, &media_links);
    if !requests.is_empty() {
        let batch_resp = http
            .post(format!("{DOCS_API_BASE}/{doc_id}:batchUpdate"))
            .bearer_auth(token)
            .json(&serde_json::json!({ "requests": requests }))
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Google Docs batchUpdate failed: {e}")))?;
        if !batch_resp.status().is_success() {
            let body = batch_resp.text().await.unwrap_or_default();
            return Err(AppError::Platform(format!(
                "Google Docs batchUpdate error: {body}"
            )));
        }
    }

    let head_resp = http
        .get(format!("{DRIVE_FILES_URL}/{doc_id}"))
        .bearer_auth(token)
        .query(&[("fields", "headRevisionId,webViewLink")])
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Failed to read mirrored Doc metadata: {e}")))?;

    let head: DriveHeadCheck = if head_resp.status().is_success() {
        head_resp.json().await.unwrap_or(DriveHeadCheck {
            head_revision_id: None,
            web_view_link: None,
        })
    } else {
        DriveHeadCheck {
            head_revision_id: None,
            web_view_link: None,
        }
    };

    let doc_url = head
        .web_view_link
        .unwrap_or_else(|| format!("https://docs.google.com/document/d/{doc_id}/edit"));

    notes::update_note_linked_doc(
        db,
        note_id,
        &doc_id,
        head.head_revision_id.as_deref(),
        &doc_url,
    )?;

    Ok(MirrorDocResult {
        status: "mirrored".to_string(),
        doc_id,
        doc_url,
        revision_id: head.head_revision_id,
    })
}

pub async fn set_doc_share_permission(
    http: &reqwest::Client,
    token: &str,
    db: &Database,
    note_id: &str,
    role: ShareRole,
) -> AppResult<ShareDocResult> {
    let note = notes::get_note(db, note_id)?;
    let doc_id = note.linked_doc_id.ok_or_else(|| {
        AppError::InvalidInput("Mirror the note to a Google Doc before sharing".to_string())
    })?;
    let doc_url = note
        .linked_doc_url
        .unwrap_or_else(|| format!("https://docs.google.com/document/d/{doc_id}/edit"));

    // Remove existing public 'anyone' permission first
    let list_resp = http
        .get(format!("{DRIVE_FILES_URL}/{doc_id}/permissions"))
        .bearer_auth(token)
        .query(&[("fields", "permissions(id,type)")])
        .send()
        .await
        .map_err(|e| AppError::Platform(format!("Failed to list permissions: {e}")))?;

    if list_resp.status().is_success() {
        if let Ok(list) = list_resp.json::<DrivePermissionsList>().await {
            for perm in list.permissions {
                if perm.perm_type == "anyone" {
                    let _ = http
                        .delete(format!("{DRIVE_FILES_URL}/{doc_id}/permissions/{}", perm.id))
                        .bearer_auth(token)
                        .send()
                        .await;
                }
            }
        }
    }

    let drive_role = match role {
        ShareRole::Private => None,
        ShareRole::Reader => Some("reader"),
        ShareRole::Commenter => Some("commenter"),
        ShareRole::Writer => Some("writer"),
    };

    if let Some(r) = drive_role {
        let resp = http
            .post(format!("{DRIVE_FILES_URL}/{doc_id}/permissions"))
            .bearer_auth(token)
            .json(&serde_json::json!({
                "type": "anyone",
                "role": r
            }))
            .send()
            .await
            .map_err(|e| AppError::Platform(format!("Failed to set share permission: {e}")))?;

        if !resp.status().is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Platform(format!("Share permission error: {body}")));
        }
    }

    Ok(ShareDocResult {
        doc_id,
        doc_url,
        role,
    })
}
