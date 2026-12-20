pub mod tray;
pub mod win32;

use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tauri::{
    window::Color, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Position, Size,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

use crate::db::{notes, now_unix_secs, settings, window_state};
use crate::error::{AppError, AppResult};
use crate::models::{
    CreateNoteInput, LocalWindowState, NotesChangedEvent, UpdateNoteInput, ZLayer,
};
use crate::AppState;

pub const DOCK_LABEL: &str = "dock";
pub const TRAY_POPUP_LABEL: &str = "tray-popup";
pub const ROLLED_UP_HEIGHT: f64 = 38.0;
const SNAP_THRESHOLD_PX: f64 = 14.0;
const GEOMETRY_DEBOUNCE_MS: u64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchAction {
    OpenDock,
    NewNote,
    Minimized,
}

pub fn parse_launch_action<I, S>(args: I) -> LaunchAction
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut minimized = false;
    for arg in args {
        match arg.as_ref() {
            "--new-note" => return LaunchAction::NewNote,
            "--minimized" => minimized = true,
            _ => {}
        }
    }
    if minimized {
        LaunchAction::Minimized
    } else {
        LaunchAction::OpenDock
    }
}

pub fn create_and_open_quick_note(app: &AppHandle) {
    let st = app.state::<AppState>();
    if !st.db.is_open() {
        let _ = show_dock_window(app);
        return;
    }
    let lightweight = settings::get_settings(&st.db)
        .map(|s| s.global_lightweight_mode)
        .unwrap_or(false);
    let input = CreateNoteInput {
        is_lightweight: Some(lightweight),
        ..Default::default()
    };
    let enriched = crate::commands::notes::enrich_create_input_with_program(&st, input);
    if let Ok(note) = notes::create_note(&st.db, enriched) {
        let _ = open_note_window(app, &note.id);
        emit_notes_changed(app, "created", Some(&note.id));
        st.auto_sync.trigger();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorRect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub is_primary: bool,
}

impl MonitorRect {
    pub fn width(self) -> f64 {
        (self.right - self.left).max(1.0)
    }

    pub fn height(self) -> f64 {
        (self.bottom - self.top).max(1.0)
    }
}

/// Validates that a window's titlebar grab zone is reachable on at least one active monitor,
/// shrinking oversized windows and relocating off-screen windows to the primary monitor work area.
pub fn clamp_rect_to_monitors(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    monitors: &[MonitorRect],
) -> (f64, f64, f64, f64, bool) {
    if monitors.is_empty() {
        return (x, y, w, h, false);
    }

    let grab_h = h.clamp(28.0, ROLLED_UP_HEIGHT);
    let min_vis_w = 80.0_f64.min(w * 0.5);
    let min_vis_h = 28.0_f64.min(grab_h);

    let mut best_visible_area = 0.0_f64;
    let mut visible_monitor: Option<MonitorRect> = None;

    for m in monitors {
        let overlap_w = (x + w).min(m.right) - x.max(m.left);
        let overlap_h = (y + grab_h).min(m.bottom) - y.max(m.top);
        if overlap_w >= min_vis_w && overlap_h >= min_vis_h {
            let area = overlap_w * overlap_h;
            if area > best_visible_area {
                best_visible_area = area;
                visible_monitor = Some(*m);
            }
        }
    }

    let target = visible_monitor
        .or_else(|| monitors.iter().copied().find(|m| m.is_primary))
        .unwrap_or(monitors[0]);

    let max_w = (target.width() - 24.0).max(200.0);
    let max_h = (target.height() - 24.0).max(36.0);
    let nw = w.clamp(200.0, max_w);
    let nh = h.clamp(36.0, max_h);

    let mut nx = x;
    let mut ny = y;
    if visible_monitor.is_none() || nw != w || nh != h {
        let pad = 16.0;
        let min_x = target.left + pad;
        let max_x = (target.right - nw - pad).max(min_x);
        let min_y = target.top + pad;
        let max_y = (target.bottom - nh - pad).max(min_y);
        nx = x.clamp(min_x, max_x);
        ny = y.clamp(min_y, max_y);
    }

    let adjusted = (nx - x).abs() > 0.5
        || (ny - y).abs() > 0.5
        || (nw - w).abs() > 0.5
        || (nh - h).abs() > 0.5;
    (nx, ny, nw, nh, adjusted)
}

fn monitor_to_rect(mon: &tauri::Monitor, is_primary: bool) -> MonitorRect {
    let scale = mon.scale_factor();
    let area = mon.work_area();
    let left = area.position.x as f64 / scale;
    let top = area.position.y as f64 / scale;
    let right = left + (area.size.width as f64 / scale);
    let bottom = top + (area.size.height as f64 / scale);
    MonitorRect {
        left,
        top,
        right,
        bottom,
        is_primary,
    }
}

pub fn collect_monitor_rects(app: &AppHandle) -> Vec<MonitorRect> {
    let primary_name = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    let primary_pos = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| *m.position());

    let Ok(monitors) = app.available_monitors() else {
        return Vec::new();
    };
    monitors
        .iter()
        .enumerate()
        .map(|(idx, m)| {
            let is_primary = match (&primary_name, m.name()) {
                (Some(a), Some(b)) => a == b,
                _ => primary_pos
                    .map(|p| p == *m.position())
                    .unwrap_or(idx == 0),
            };
            monitor_to_rect(m, is_primary)
        })
        .collect()
}

pub fn note_window_label(note_id: &str) -> String {
    format!("note-{note_id}")
}

pub fn format_note_window_title(title: &str) -> String {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        "Untitled Note — StickyDock".to_string()
    } else {
        format!("{trimmed} — StickyDock")
    }
}

pub fn parse_hex_to_color(hex: &str) -> Color {
    let trimmed = hex.trim().trim_start_matches('#');
    let expanded = if trimmed.len() == 3 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        trimmed
            .chars()
            .flat_map(|c| [c, c])
            .collect::<String>()
    } else if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        trimmed.to_string()
    } else {
        return Color(0xFE, 0xF0, 0x8A, 255);
    };

    let r = u8::from_str_radix(&expanded[0..2], 16).unwrap_or(0xFE);
    let g = u8::from_str_radix(&expanded[2..4], 16).unwrap_or(0xF0);
    let b = u8::from_str_radix(&expanded[4..6], 16).unwrap_or(0x8A);
    Color(r, g, b, 255)
}

pub fn update_note_window_title(app: &AppHandle, note_id: &str, title: &str) {
    if let Some(win) = app.get_webview_window(&note_window_label(note_id)) {
        let _ = win.set_title(&format_note_window_title(title));
    }
}

pub fn update_note_window_background(app: &AppHandle, note_id: &str, color_hex: &str) {
    if let Some(win) = app.get_webview_window(&note_window_label(note_id)) {
        let _ = win.set_background_color(Some(parse_hex_to_color(color_hex)));
    }
}

fn disable_auto_surface_on_close(app: &AppHandle, note_id: &str) {
    let st = app.state::<AppState>();
    if st.locking_in_progress.load(Ordering::SeqCst) || !st.db.is_open() {
        return;
    }
    if let Ok(Some(note)) = notes::get_note_optional(&st.db, note_id) {
        if note.auto_surface {
            let _ = notes::update_note(
                &st.db,
                note_id,
                UpdateNoteInput {
                    auto_surface: Some(false),
                    ..Default::default()
                },
            );
            st.auto_sync.trigger();
            emit_notes_changed(app, "updated", Some(note_id));
        }
    }
}

pub fn emit_notes_changed(app: &AppHandle, kind: &str, note_id: Option<&str>) {
    let _ = app.emit(
        "notes:changed",
        NotesChangedEvent {
            kind: kind.to_string(),
            note_id: note_id.map(str::to_string),
        },
    );
}

fn emit_window_state_changed(app: &AppHandle, state: &LocalWindowState) {
    let _ = app.emit("note:window_state", state.clone());
}

fn default_window_state(app: &AppHandle, note_id: &str) -> LocalWindowState {
    // Stagger new notes slightly so multiple created notes don't stack invisibly
    let open_count = app
        .webview_windows()
        .keys()
        .filter(|k| k.starts_with("note-"))
        .count() as f64;
    let offset = (open_count % 8.0) * 28.0;

    LocalWindowState {
        note_id: note_id.to_string(),
        is_open: true,
        x: 120.0 + offset,
        y: 100.0 + offset,
        width: 320.0,
        height: 340.0,
        expanded_height: 340.0,
        monitor_id: None,
        z_layer: ZLayer::Normal,
        is_rolled_up: false,
        updated_at: now_unix_secs(),
    }
}

fn persist_live_geometry(app: &AppHandle, window: &WebviewWindow, note_id: &str, force: bool) {
    let state_handle = app.state::<AppState>();
    if !force {
        let mut map = state_handle.geometry_debounce.lock();
        let now = Instant::now();
        if let Some(prev) = map.get(note_id) {
            if now.duration_since(*prev) < Duration::from_millis(GEOMETRY_DEBOUNCE_MS) {
                return;
            }
        }
        map.insert(note_id.to_string(), now);
    }

    let scale = window.scale_factor().unwrap_or(1.0);
    let Ok(pos) = window.outer_position() else {
        return;
    };
    let Ok(size) = window.inner_size() else {
        return;
    };

    let logical_x = pos.x as f64 / scale;
    let logical_y = pos.y as f64 / scale;
    let logical_w = (size.width as f64 / scale).max(200.0);
    let logical_h = (size.height as f64 / scale).max(36.0);

    // Ignore Windows minimized / offscreen sentinel coordinates
    if logical_x <= -10000.0 || logical_y <= -10000.0 {
        return;
    }

    let monitor_id = window
        .current_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());

    let Ok(existing) = window_state::get_window_state(&state_handle.db, note_id) else {
        return;
    };

    let mut ws = existing.unwrap_or_else(|| default_window_state(app, note_id));
    ws.is_open = true;
    ws.x = logical_x;
    ws.y = logical_y;
    ws.width = logical_w;
    ws.height = logical_h;
    if !ws.is_rolled_up && logical_h >= 100.0 {
        ws.expanded_height = logical_h;
    }
    if monitor_id.is_some() {
        ws.monitor_id = monitor_id;
    }
    ws.updated_at = now_unix_secs();

    let _ = window_state::upsert_window_state(&state_handle.db, &ws);
}

pub fn open_note_window(app: &AppHandle, note_id: &str) -> AppResult<LocalWindowState> {
    open_note_window_impl(app, note_id, true)
}

pub fn open_note_window_no_focus(app: &AppHandle, note_id: &str) -> AppResult<LocalWindowState> {
    open_note_window_impl(app, note_id, false)
}

fn open_note_window_impl(
    app: &AppHandle,
    note_id: &str,
    focus: bool,
) -> AppResult<LocalWindowState> {
    let app_state = app.state::<AppState>();
    let label = note_window_label(note_id);

    let mut ws = window_state::get_window_state(&app_state.db, note_id)?
        .unwrap_or_else(|| default_window_state(app, note_id));
    let show_in_taskbar = settings::get_settings(&app_state.db)
        .map(|s| s.show_notes_in_taskbar)
        .unwrap_or(true);
    let note_opt = notes::get_note_optional(&app_state.db, note_id)
        .ok()
        .flatten();
    let win_title = note_opt
        .as_ref()
        .map(|n| format_note_window_title(&n.title))
        .unwrap_or_else(|| format_note_window_title(""));
    let bg_color = note_opt
        .as_ref()
        .map(|n| parse_hex_to_color(&n.color_hex))
        .unwrap_or_else(|| parse_hex_to_color("#FEF08A"));

    let mut restored_from_desktop = false;
    if focus && ws.z_layer == ZLayer::Desktop {
        // Explicit user open/restore rescues desktop-pinned notes back to Normal
        // so they are never stranded behind maximized windows.
        ws.z_layer = ZLayer::Normal;
        restored_from_desktop = true;
    }

    let monitors = collect_monitor_rects(app);
    let target_h = if ws.is_rolled_up {
        ROLLED_UP_HEIGHT
    } else {
        ws.height.max(180.0)
    };
    let (vx, vy, vw, vh, clamped) = clamp_rect_to_monitors(
        ws.x,
        ws.y,
        ws.width.max(220.0),
        target_h,
        &monitors,
    );
    if clamped {
        ws.x = vx;
        ws.y = vy;
        ws.width = vw;
        ws.height = vh;
        if !ws.is_rolled_up && vh >= 100.0 {
            ws.expanded_height = vh;
        }
    }

    ws.is_open = true;
    ws.updated_at = now_unix_secs();
    window_state::upsert_window_state(&app_state.db, &ws)?;

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.set_title(&win_title);
        let _ = existing.set_background_color(Some(bg_color));
        let _ = existing.set_skip_taskbar(!show_in_taskbar);
        if clamped {
            let _ = existing.set_position(Position::Logical(LogicalPosition::new(vx, vy)));
            let _ = existing.set_size(Size::Logical(LogicalSize::new(vw, vh)));
        }
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = win32::apply_z_layer(&existing, ws.z_layer);
        if focus {
            let _ = existing.set_focus();
        } else if ws.z_layer == ZLayer::Normal {
            let _ = win32::raise_window_no_activate(&existing);
        }
        app_state.notes_hidden.store(false, Ordering::SeqCst);
        if restored_from_desktop || clamped {
            emit_window_state_changed(app, &ws);
        }
        emit_notes_changed(app, "window_changed", Some(note_id));
        return Ok(ws);
    }

    let route = format!("index.html#/note/{note_id}");
    let window = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(route.into()))
        .title(&win_title)
        .decorations(false)
        .transparent(false)
        .background_color(bg_color)
        .skip_taskbar(!show_in_taskbar)
        .resizable(true)
        .focused(focus)
        .inner_size(ws.width.max(220.0), vh)
        .min_inner_size(200.0, 36.0)
        .position(ws.x, ws.y)
        .visible(true)
        .build()
        .map_err(|e| AppError::Window(e.to_string()))?;

    win32::disable_rounded_corners(&window);
    win32::apply_z_layer(&window, ws.z_layer)?;
    if ws.z_layer == ZLayer::Normal {
        let _ = win32::raise_window_no_activate(&window);
    }
    if focus {
        let _ = window.set_focus();
    }
    app_state.notes_hidden.store(false, Ordering::SeqCst);
    if restored_from_desktop {
        emit_window_state_changed(app, &ws);
    }

    let app_clone = app.clone();
    let id_clone = note_id.to_string();
    let win_clone = window.clone();

    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            persist_live_geometry(&app_clone, &win_clone, &id_clone, false);
        }
        WindowEvent::CloseRequested { .. } => {
            let st = app_clone.state::<AppState>();
            if st.locking_in_progress.load(Ordering::SeqCst) {
                return;
            }
            disable_auto_surface_on_close(&app_clone, &id_clone);
            persist_live_geometry(&app_clone, &win_clone, &id_clone, true);
            let _ = window_state::set_window_open(&st.db, &id_clone, false);
            emit_notes_changed(&app_clone, "window_changed", Some(&id_clone));
        }
        _ => {}
    });

    emit_notes_changed(app, "window_changed", Some(note_id));
    Ok(ws)
}

pub fn close_note_window(app: &AppHandle, note_id: &str) -> AppResult<()> {
    let app_state = app.state::<AppState>();
    disable_auto_surface_on_close(app, note_id);
    window_state::set_window_open(&app_state.db, note_id, false)?;
    let label = note_window_label(note_id);
    if let Some(win) = app.get_webview_window(&label) {
        persist_live_geometry(app, &win, note_id, true);
        let _ = window_state::set_window_open(&app_state.db, note_id, false);
        win.close().map_err(|e| AppError::Window(e.to_string()))?;
    }
    emit_notes_changed(app, "window_changed", Some(note_id));
    Ok(())
}

pub fn revalidate_all_open_windows(app: &AppHandle) {
    let monitors = collect_monitor_rects(app);
    if monitors.is_empty() {
        return;
    }
    let st = app.state::<AppState>();

    for (label, win) in app.webview_windows() {
        if !label.starts_with("note-") && label != DOCK_LABEL {
            continue;
        }
        if win.is_minimized().unwrap_or(false) {
            continue;
        }
        let scale = win.scale_factor().unwrap_or(1.0);
        let (Ok(pos), Ok(size)) = (win.outer_position(), win.inner_size()) else {
            continue;
        };
        let x = pos.x as f64 / scale;
        let y = pos.y as f64 / scale;
        let w = (size.width as f64 / scale).max(200.0);
        let h = (size.height as f64 / scale).max(36.0);
        if x <= -10000.0 || y <= -10000.0 {
            continue;
        }
        let (nx, ny, nw, nh, adjusted) = clamp_rect_to_monitors(x, y, w, h, &monitors);
        if adjusted {
            let _ = win.set_position(Position::Logical(LogicalPosition::new(nx, ny)));
            if (nw - w).abs() > 0.5 || (nh - h).abs() > 0.5 {
                let _ = win.set_size(Size::Logical(LogicalSize::new(nw, nh)));
            }
            if let Some(note_id) = label.strip_prefix("note-") {
                if st.db.is_open() {
                    persist_live_geometry(app, &win, note_id, true);
                }
            }
        }
    }
}

pub fn reset_note_position(app: &AppHandle, note_id: &str) -> AppResult<LocalWindowState> {
    let app_state = app.state::<AppState>();
    let monitors = collect_monitor_rects(app);
    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first().copied())
        .unwrap_or(MonitorRect {
            left: 0.0,
            top: 0.0,
            right: 1280.0,
            bottom: 800.0,
            is_primary: true,
        });

    let mut ws = window_state::get_window_state(&app_state.db, note_id)?
        .unwrap_or_else(|| default_window_state(app, note_id));

    let target_w = ws.width.clamp(280.0, (primary.width() - 48.0).max(280.0));
    let target_h = ws
        .expanded_height
        .clamp(260.0, (primary.height() - 48.0).max(260.0));
    let (nx, ny, nw, nh, _) = clamp_rect_to_monitors(
        primary.left + 80.0,
        primary.top + 80.0,
        target_w,
        target_h,
        &[primary],
    );

    ws.x = nx;
    ws.y = ny;
    ws.width = nw;
    ws.height = nh;
    ws.expanded_height = nh;
    ws.is_rolled_up = false;
    ws.z_layer = ZLayer::Normal;
    ws.is_open = true;
    ws.updated_at = now_unix_secs();
    window_state::upsert_window_state(&app_state.db, &ws)?;

    if let Some(win) = app.get_webview_window(&note_window_label(note_id)) {
        let _ = win.set_position(Position::Logical(LogicalPosition::new(nx, ny)));
        let _ = win.set_size(Size::Logical(LogicalSize::new(nw, nh)));
        let _ = win32::apply_z_layer(&win, ZLayer::Normal);
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    } else {
        return open_note_window(app, note_id);
    }

    emit_window_state_changed(app, &ws);
    emit_notes_changed(app, "window_changed", Some(note_id));
    Ok(ws)
}

pub fn reset_all_note_positions(app: &AppHandle) -> AppResult<usize> {
    let app_state = app.state::<AppState>();
    let monitors = collect_monitor_rects(app);
    let primary = monitors
        .iter()
        .copied()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first().copied())
        .unwrap_or(MonitorRect {
            left: 0.0,
            top: 0.0,
            right: 1280.0,
            bottom: 800.0,
            is_primary: true,
        });

    let states = window_state::list_all_window_states(&app_state.db)?;
    let count = states.len();
    for (idx, mut ws) in states.into_iter().enumerate() {
        let step = (idx % 8) as f64 * 32.0;
        let col_shift = ((idx / 8) % 4) as f64 * 48.0;
        let target_w = ws.width.clamp(280.0, (primary.width() - 48.0).max(280.0));
        let target_h = ws
            .expanded_height
            .clamp(260.0, (primary.height() - 48.0).max(260.0));
        let (nx, ny, nw, nh, _) = clamp_rect_to_monitors(
            primary.left + 60.0 + step + col_shift,
            primary.top + 60.0 + step,
            target_w,
            target_h,
            &[primary],
        );

        ws.x = nx;
        ws.y = ny;
        ws.width = nw;
        ws.height = nh;
        ws.expanded_height = nh;
        ws.is_rolled_up = false;
        if ws.z_layer == ZLayer::Desktop {
            ws.z_layer = ZLayer::Normal;
        }
        ws.updated_at = now_unix_secs();
        window_state::upsert_window_state(&app_state.db, &ws)?;

        if let Some(win) = app.get_webview_window(&note_window_label(&ws.note_id)) {
            let _ = win.set_position(Position::Logical(LogicalPosition::new(nx, ny)));
            let _ = win.set_size(Size::Logical(LogicalSize::new(nw, nh)));
            let _ = win32::apply_z_layer(&win, ws.z_layer);
            emit_window_state_changed(app, &ws);
        }
    }
    emit_notes_changed(app, "window_changed", None);
    Ok(count)
}

pub fn toggle_roll_up(app: &AppHandle, note_id: &str) -> AppResult<LocalWindowState> {
    let app_state = app.state::<AppState>();
    let label = note_window_label(note_id);
    let mut ws = window_state::get_window_state(&app_state.db, note_id)?
        .unwrap_or_else(|| default_window_state(app, note_id));

    let win = app.get_webview_window(&label);

    if !ws.is_rolled_up {
        if let Some(ref w) = win {
            let scale = w.scale_factor().unwrap_or(1.0);
            if let Ok(size) = w.inner_size() {
                let logical_h = size.height as f64 / scale;
                if logical_h >= 100.0 {
                    ws.expanded_height = logical_h;
                }
                ws.width = (size.width as f64 / scale).max(200.0);
            }
            let _ = w.set_size(Size::Logical(LogicalSize::new(
                ws.width.max(200.0),
                ROLLED_UP_HEIGHT,
            )));
        }
        ws.is_rolled_up = true;
        ws.height = ROLLED_UP_HEIGHT;
    } else {
        let target_h = ws.expanded_height.max(180.0);
        ws.is_rolled_up = false;
        ws.height = target_h;
        if let Some(ref w) = win {
            let _ = w.set_size(Size::Logical(LogicalSize::new(
                ws.width.max(200.0),
                target_h,
            )));
        }
    }

    ws.updated_at = now_unix_secs();
    window_state::upsert_window_state(&app_state.db, &ws)?;
    emit_window_state_changed(app, &ws);
    emit_notes_changed(app, "window_changed", Some(note_id));
    Ok(ws)
}

pub fn set_note_z_layer(
    app: &AppHandle,
    note_id: &str,
    layer: ZLayer,
) -> AppResult<LocalWindowState> {
    let app_state = app.state::<AppState>();
    let mut ws = window_state::get_window_state(&app_state.db, note_id)?
        .unwrap_or_else(|| default_window_state(app, note_id));
    ws.z_layer = layer;
    ws.updated_at = now_unix_secs();
    window_state::upsert_window_state(&app_state.db, &ws)?;

    if let Some(win) = app.get_webview_window(&note_window_label(note_id)) {
        win32::apply_z_layer(&win, layer)?;
    }

    emit_window_state_changed(app, &ws);
    emit_notes_changed(app, "window_changed", Some(note_id));
    Ok(ws)
}

pub fn snap_note_window(app: &AppHandle, note_id: &str) -> AppResult<LocalWindowState> {
    let app_state = app.state::<AppState>();
    let label = note_window_label(note_id);
    let win = app
        .get_webview_window(&label)
        .ok_or_else(|| AppError::NotFound(format!("Window {label}")))?;

    let scale = win.scale_factor().unwrap_or(1.0);
    let pos = win
        .outer_position()
        .map_err(|e| AppError::Window(e.to_string()))?;
    let size = win
        .inner_size()
        .map_err(|e| AppError::Window(e.to_string()))?;

    let mut x = pos.x as f64 / scale;
    let mut y = pos.y as f64 / scale;
    let w = size.width as f64 / scale;
    let h = size.height as f64 / scale;

    // 1. Snap to current monitor work area edges
    if let Ok(Some(monitor)) = win.current_monitor() {
        let m_scale = monitor.scale_factor();
        let area = monitor.work_area();
        let left = area.position.x as f64 / m_scale;
        let top = area.position.y as f64 / m_scale;
        let right = left + (area.size.width as f64 / m_scale);
        let bottom = top + (area.size.height as f64 / m_scale);

        if (x - left).abs() <= SNAP_THRESHOLD_PX {
            x = left;
        } else if ((x + w) - right).abs() <= SNAP_THRESHOLD_PX {
            x = right - w;
        }

        if (y - top).abs() <= SNAP_THRESHOLD_PX {
            y = top;
        } else if ((y + h) - bottom).abs() <= SNAP_THRESHOLD_PX {
            y = bottom - h;
        }
    }

    // 2. Snap to adjacent open floating sticky note windows
    for (other_label, other_win) in app.webview_windows() {
        if other_label == label || !other_label.starts_with("note-") {
            continue;
        }
        let Ok(false) = other_win.is_minimized() else {
            continue;
        };
        let o_scale = other_win.scale_factor().unwrap_or(1.0);
        let (Ok(o_pos), Ok(o_size)) = (other_win.outer_position(), other_win.inner_size()) else {
            continue;
        };
        let ox = o_pos.x as f64 / o_scale;
        let oy = o_pos.y as f64 / o_scale;
        let ow = o_size.width as f64 / o_scale;
        let oh = o_size.height as f64 / o_scale;

        let vertical_overlap = y < oy + oh + SNAP_THRESHOLD_PX && y + h + SNAP_THRESHOLD_PX > oy;
        let horizontal_overlap = x < ox + ow + SNAP_THRESHOLD_PX && x + w + SNAP_THRESHOLD_PX > ox;

        if vertical_overlap {
            if (x - (ox + ow)).abs() <= SNAP_THRESHOLD_PX {
                x = ox + ow;
            } else if ((x + w) - ox).abs() <= SNAP_THRESHOLD_PX {
                x = ox - w;
            }
        }
        if horizontal_overlap {
            if (y - (oy + oh)).abs() <= SNAP_THRESHOLD_PX {
                y = oy + oh;
            } else if ((y + h) - oy).abs() <= SNAP_THRESHOLD_PX {
                y = oy - h;
            }
        }
    }

    let _ = win.set_position(Position::Logical(LogicalPosition::new(x, y)));
    persist_live_geometry(app, &win, note_id, true);

    let ws = window_state::get_window_state(&app_state.db, note_id)?
        .unwrap_or_else(|| default_window_state(app, note_id));
    Ok(ws)
}

pub fn show_dock_window(app: &AppHandle) -> AppResult<()> {
    if let Some(dock) = app.get_webview_window(DOCK_LABEL) {
        let _ = dock.unminimize();
        dock.show().map_err(|e| AppError::Window(e.to_string()))?;
        dock.set_focus()
            .map_err(|e| AppError::Window(e.to_string()))?;
        return Ok(());
    }

    let dock = WebviewWindowBuilder::new(app, DOCK_LABEL, WebviewUrl::App("index.html#/dock".into()))
        .title("StickyDock")
        .inner_size(1080.0, 720.0)
        .min_inner_size(680.0, 480.0)
        .center()
        .build()
        .map_err(|e| AppError::Window(e.to_string()))?;
    let _ = dock.set_focus();
    Ok(())
}

fn compute_popup_position(app: &AppHandle, width: f64, height: f64, click_pos: Option<(f64, f64)>) -> (f64, f64) {
    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| app.available_monitors().ok().and_then(|m| m.into_iter().next()));

    if let Some(mon) = monitor {
        let scale = mon.scale_factor();
        let area = mon.work_area();
        let left = area.position.x as f64 / scale;
        let top = area.position.y as f64 / scale;
        let right = left + (area.size.width as f64 / scale);
        let bottom = top + (area.size.height as f64 / scale);

        let raw_x = if let Some((cx, _cy)) = click_pos {
            (cx / scale) - (width / 2.0)
        } else {
            right - width - 12.0
        };
        let raw_y = bottom - height - 10.0;

        let x = raw_x.clamp(left + 8.0, (right - width - 8.0).max(left + 8.0));
        let y = raw_y.clamp(top + 8.0, (bottom - height - 8.0).max(top + 8.0));
        (x, y)
    } else {
        (900.0, 420.0)
    }
}

pub fn toggle_tray_popup(app: &AppHandle, click_pos: Option<(f64, f64)>) -> AppResult<()> {
    let popup_w = 360.0;
    let popup_h = 490.0;
    let (px, py) = compute_popup_position(app, popup_w, popup_h, click_pos);

    if let Some(existing) = app.get_webview_window(TRAY_POPUP_LABEL) {
        let visible = existing.is_visible().unwrap_or(false);
        if visible {
            existing.hide().map_err(|e| AppError::Window(e.to_string()))?;
        } else {
            let _ = existing.set_position(Position::Logical(LogicalPosition::new(px, py)));
            existing.show().map_err(|e| AppError::Window(e.to_string()))?;
            existing
                .set_focus()
                .map_err(|e| AppError::Window(e.to_string()))?;
        }
        return Ok(());
    }

    let popup = WebviewWindowBuilder::new(
        app,
        TRAY_POPUP_LABEL,
        WebviewUrl::App("index.html#/popup".into()),
    )
    .title("StickyDock Quick View")
    .decorations(false)
    .transparent(true)
    .skip_taskbar(true)
    .resizable(false)
    .always_on_top(true)
    .inner_size(popup_w, popup_h)
    .position(px, py)
    .visible(true)
    .focused(true)
    .build()
    .map_err(|e| AppError::Window(e.to_string()))?;

    let popup_clone = popup.clone();
    popup.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            let _ = popup_clone.hide();
        }
    });
    let _ = popup.set_focus();
    Ok(())
}

pub fn toggle_dock(app: &AppHandle) -> AppResult<()> {
    if let Some(dock) = app.get_webview_window(DOCK_LABEL) {
        let visible = dock.is_visible().unwrap_or(false);
        let minimized = dock.is_minimized().unwrap_or(false);
        if visible && !minimized {
            dock.hide().map_err(|e| AppError::Window(e.to_string()))?;
        } else {
            let _ = dock.unminimize();
            dock.show().map_err(|e| AppError::Window(e.to_string()))?;
            dock.set_focus()
                .map_err(|e| AppError::Window(e.to_string()))?;
        }
        return Ok(());
    }

    show_dock_window(app)
}

pub fn show_hide_all_notes(app: &AppHandle) -> AppResult<bool> {
    let app_state = app.state::<AppState>();
    if !app_state.db.is_open() {
        if let Some(dock) = app.get_webview_window(DOCK_LABEL) {
            let _ = dock.show();
            let _ = dock.unminimize();
            let _ = dock.set_focus();
        }
        return Err(AppError::VaultLocked);
    }
    let currently_hidden = app_state.notes_hidden.load(Ordering::SeqCst);

    if currently_hidden {
        for (label, win) in app.webview_windows() {
            if label.starts_with("note-") {
                let _ = win.show();
            }
        }
        // Also ensure any DB-open notes not yet spawned are opened
        if let Ok(open_states) = window_state::list_open_window_states(&app_state.db) {
            for ws in open_states {
                if app.get_webview_window(&note_window_label(&ws.note_id)).is_none() {
                    let _ = open_note_window(app, &ws.note_id);
                }
            }
        }
        app_state.notes_hidden.store(false, Ordering::SeqCst);
        Ok(true)
    } else {
        for (label, win) in app.webview_windows() {
            if label.starts_with("note-") {
                let _ = win.hide();
            }
        }
        app_state.notes_hidden.store(true, Ordering::SeqCst);
        Ok(false)
    }
}

pub fn restore_open_notes(app: &AppHandle) {
    let app_state = app.state::<AppState>();
    if let Ok(open_states) = window_state::list_open_window_states(&app_state.db) {
        for ws in open_states {
            let _ = open_note_window(app, &ws.note_id);
        }
    }
}

pub fn lock_vault_ui(app: &AppHandle) -> AppResult<()> {
    crate::security::lock_vault(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_rect_to_monitors_handles_disconnected_and_shrink() {
        let primary = MonitorRect {
            left: 0.0,
            top: 0.0,
            right: 1920.0,
            bottom: 1040.0,
            is_primary: true,
        };

        // Visible note on primary stays untouched
        let (x, y, w, h, adj) = clamp_rect_to_monitors(200.0, 150.0, 320.0, 340.0, &[primary]);
        assert!(!adj);
        assert_eq!((x, y, w, h), (200.0, 150.0, 320.0, 340.0));

        // Note stranded on disconnected right-hand monitor gets pulled back onto primary
        let (x2, y2, w2, h2, adj2) = clamp_rect_to_monitors(2500.0, 300.0, 320.0, 340.0, &[primary]);
        assert!(adj2);
        assert!(x2 >= primary.left + 16.0 && x2 + w2 <= primary.right - 16.0);
        assert!(y2 >= primary.top + 16.0 && y2 + h2 <= primary.bottom - 16.0);

        // Oversized window when resolution drops gets clamped to fit monitor work area
        let small = MonitorRect {
            left: 0.0,
            top: 0.0,
            right: 800.0,
            bottom: 600.0,
            is_primary: true,
        };
        let (x3, y3, w3, h3, adj3) = clamp_rect_to_monitors(50.0, 50.0, 1200.0, 900.0, &[small]);
        assert!(adj3);
        assert!(w3 <= 800.0 - 24.0);
        assert!(h3 <= 600.0 - 24.0);
        assert!(x3 >= 16.0 && y3 >= 16.0);
    }

    #[test]
    fn test_parse_launch_action() {
        assert_eq!(parse_launch_action::<[&str; 0], _>([]), LaunchAction::OpenDock);
        assert_eq!(
            parse_launch_action(["--minimized"]),
            LaunchAction::Minimized
        );
        assert_eq!(parse_launch_action(["--new-note"]), LaunchAction::NewNote);
        assert_eq!(
            parse_launch_action(["--minimized", "--new-note"]),
            LaunchAction::NewNote
        );
        assert_eq!(
            parse_launch_action(["--unknown-flag"]),
            LaunchAction::OpenDock
        );
    }

    #[test]
    fn test_parse_hex_to_color() {
        assert_eq!(parse_hex_to_color("#1E293B"), Color(0x1E, 0x29, 0x3B, 255));
        assert_eq!(parse_hex_to_color("fef08a"), Color(0xFE, 0xF0, 0x8A, 255));
        assert_eq!(parse_hex_to_color("#abc"), Color(0xAA, 0xBB, 0xCC, 255));
        assert_eq!(parse_hex_to_color("invalid"), Color(0xFE, 0xF0, 0x8A, 255));
        assert_eq!(parse_hex_to_color("#1234"), Color(0xFE, 0xF0, 0x8A, 255));
    }
}
