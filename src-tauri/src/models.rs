use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ZLayer {
    Top,
    #[default]
    Normal,
    Desktop,
}

impl ZLayer {
    pub fn as_str(self) -> &'static str {
        match self {
            ZLayer::Top => "top",
            ZLayer::Normal => "normal",
            ZLayer::Desktop => "desktop",
        }
    }

    pub fn from_db(value: &str) -> Self {
        match value {
            "top" => ZLayer::Top,
            "desktop" => ZLayer::Desktop,
            _ => ZLayer::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub content_json: String,
    pub content_markdown: String,
    pub plain_text: String,
    pub is_lightweight: bool,
    pub color_hex: String,
    pub texture_id: String,
    pub font_family: String,
    pub font_size: i64,
    pub opacity: f64,
    pub theme_preset_id: Option<String>,
    pub is_pinned: bool,
    pub is_archived: bool,
    pub tags: Vec<String>,
    pub app_exe: Option<String>,
    pub app_friendly_name: Option<String>,
    pub app_window_title: Option<String>,
    pub auto_surface: bool,
    pub base_hash: Option<String>,
    pub local_hash: String,
    pub drive_file_id: Option<String>,
    pub last_synced_revision_id: Option<String>,
    pub remote_pending_json: Option<String>,
    pub has_conflict: bool,
    pub linked_doc_id: Option<String>,
    pub linked_doc_revision_id: Option<String>,
    pub linked_doc_url: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalWindowState {
    pub note_id: String,
    pub is_open: bool,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub expanded_height: f64,
    pub monitor_id: Option<String>,
    pub z_layer: ZLayer,
    pub is_rolled_up: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteWithWindowState {
    #[serde(flatten)]
    pub note: Note,
    pub window_state: Option<LocalWindowState>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateNoteInput {
    pub title: Option<String>,
    pub content_json: Option<String>,
    pub content_markdown: Option<String>,
    pub plain_text: Option<String>,
    pub is_lightweight: Option<bool>,
    pub color_hex: Option<String>,
    pub texture_id: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<i64>,
    pub opacity: Option<f64>,
    pub theme_preset_id: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_pinned: Option<bool>,
    pub app_exe: Option<String>,
    pub app_friendly_name: Option<String>,
    pub app_window_title: Option<String>,
    pub auto_surface: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNoteInput {
    pub title: Option<String>,
    pub content_json: Option<String>,
    pub content_markdown: Option<String>,
    pub plain_text: Option<String>,
    pub is_lightweight: Option<bool>,
    pub color_hex: Option<String>,
    pub texture_id: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<i64>,
    pub opacity: Option<f64>,
    pub theme_preset_id: Option<Option<String>>,
    pub is_pinned: Option<bool>,
    pub is_archived: Option<bool>,
    pub tags: Option<Vec<String>>,
    pub app_exe: Option<Option<String>>,
    pub app_friendly_name: Option<Option<String>>,
    pub auto_surface: Option<bool>,
    pub preserve_rich: Option<bool>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSearchFilter {
    pub query: Option<String>,
    pub pinned_only: Option<bool>,
    pub color_hex: Option<String>,
    pub app_exe: Option<String>,
    pub tag: Option<String>,
    pub mirrored_only: Option<bool>,
    pub include_archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistinctFilters {
    pub colors: Vec<String>,
    pub tags: Vec<String>,
    pub programs: Vec<ProgramFilterOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramFilterOption {
    pub exe: String,
    pub friendly_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePreset {
    pub id: String,
    pub name: String,
    pub color_hex: String,
    pub texture_id: String,
    pub font_family: String,
    pub font_size: i64,
    pub opacity: f64,
    pub default_lightweight: bool,
    pub is_builtin: bool,
    pub sort_order: i64,
    pub updated_at: i64,
}

fn default_full_opacity() -> f64 {
    1.0
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveThemePresetInput {
    pub id: Option<String>,
    pub name: String,
    pub color_hex: String,
    pub texture_id: String,
    pub font_family: String,
    pub font_size: i64,
    #[serde(default = "default_full_opacity")]
    pub opacity: f64,
    pub default_lightweight: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemePack {
    pub schema_version: u32,
    pub name: String,
    pub exported_at: i64,
    pub presets: Vec<ThemePreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomTexture {
    pub id: String,
    pub name: String,
    pub sha256: String,
    pub ext: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    pub new_note: String,
    pub toggle_dock: String,
    pub toggle_lightweight: String,
    pub toggle_all_notes: String,
    pub lock_vault: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            new_note: "Ctrl+Alt+N".to_string(),
            toggle_dock: "Ctrl+Alt+D".to_string(),
            toggle_lightweight: "Ctrl+Alt+L".to_string(),
            toggle_all_notes: "Ctrl+Alt+H".to_string(),
            lock_vault: "Ctrl+Alt+Shift+L".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub sha256: String,
    pub ext: String,
    pub mime_type: String,
    pub byte_size: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub poster_sha256: Option<String>,
    pub is_encrypted: bool,
    pub created_at: i64,
}

fn default_true() -> bool {
    true
}

fn default_webp_quality() -> f32 {
    0.85
}

fn default_app_theme() -> String {
    "system".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub global_lightweight_mode: bool,
    pub minimize_to_tray: bool,
    pub auto_categorize_program: bool,
    pub context_auto_surface: bool,
    pub excluded_apps: Vec<String>,
    pub auto_lock_minutes: u32,
    pub dock_view_mode: String,
    pub hotkeys: HotkeyConfig,
    #[serde(default = "default_true")]
    pub compress_images_to_webp: bool,
    #[serde(default = "default_webp_quality")]
    pub webp_quality: f32,
    #[serde(default)]
    pub google_client_id: String,
    #[serde(default)]
    pub google_client_secret: String,
    #[serde(default = "default_true")]
    pub show_notes_in_taskbar: bool,
    #[serde(default)]
    pub auth_broker_url: String,
    #[serde(default)]
    pub local_sync_folder: String,
    #[serde(default = "default_true")]
    pub auto_sync_local_folder: bool,
    #[serde(default = "default_app_theme")]
    pub app_theme: String,
    #[serde(default = "default_true")]
    pub auto_hide_format_toolbar: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            global_lightweight_mode: false,
            minimize_to_tray: true,
            auto_categorize_program: false,
            context_auto_surface: false,
            excluded_apps: vec![
                "explorer.exe".to_string(),
                "ShellExperienceHost.exe".to_string(),
                "SearchHost.exe".to_string(),
            ],
            auto_lock_minutes: 0,
            dock_view_mode: "masonry".to_string(),
            hotkeys: HotkeyConfig::default(),
            compress_images_to_webp: true,
            webp_quality: 0.85,
            google_client_id: String::new(),
            google_client_secret: String::new(),
            show_notes_in_taskbar: true,
            auth_broker_url: String::new(),
            local_sync_folder: String::new(),
            auto_sync_local_folder: true,
            app_theme: default_app_theme(),
            auto_hide_format_toolbar: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveProgramInfo {
    pub exe: String,
    pub friendly_name: String,
    pub window_title: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesChangedEvent {
    pub kind: String,
    pub note_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub cipher_version: String,
    pub journal_mode: String,
    pub note_count: i64,
    pub open_window_count: i64,
    pub pending_sync_count: i64,
    pub is_encrypted_vault: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAuthStatus {
    pub signed_in: bool,
    pub email: Option<String>,
    pub has_client_id: bool,
    pub has_builtin_client: bool,
    pub has_auth_broker: bool,
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub pulled: usize,
    pub pushed: usize,
    pub conflicts: usize,
    pub pending_remaining: i64,
    pub last_synced_at: i64,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolution {
    KeepMine,
    KeepServer,
    KeepBoth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MirrorMode {
    #[default]
    Auto,
    OverwriteExisting,
    CreateNew,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MirrorDocResult {
    pub status: String,
    pub doc_id: String,
    pub doc_url: String,
    pub revision_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareRole {
    Private,
    Reader,
    Commenter,
    Writer,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShareDocResult {
    pub doc_id: String,
    pub doc_url: String,
    pub role: ShareRole,
}
