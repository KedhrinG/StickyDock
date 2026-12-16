use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use parking_lot::Mutex;
use tauri::{AppHandle, Emitter, Manager};

use crate::db::{notes, now_unix_secs};
use crate::models::{ActiveProgramInfo, AppSettings};
use crate::{windowing, AppState};

pub struct ProgramTracker {
    last_program: Mutex<Option<ActiveProgramInfo>>,
    excluded_apps: Mutex<Vec<String>>,
    auto_surface_enabled: AtomicBool,
    hook_thread_id: AtomicU32,
}

impl ProgramTracker {
    pub fn new(settings: &AppSettings) -> Self {
        Self {
            last_program: Mutex::new(None),
            excluded_apps: Mutex::new(normalize_exclusions(&settings.excluded_apps)),
            auto_surface_enabled: AtomicBool::new(settings.context_auto_surface),
            hook_thread_id: AtomicU32::new(0),
        }
    }

    pub fn sync_settings(&self, settings: &AppSettings) {
        *self.excluded_apps.lock() = normalize_exclusions(&settings.excluded_apps);
        self.auto_surface_enabled
            .store(settings.context_auto_surface, Ordering::SeqCst);
    }

    pub fn last_program(&self) -> Option<ActiveProgramInfo> {
        self.last_program.lock().clone()
    }

    pub fn is_excluded(&self, exe_name: &str) -> bool {
        let lower = exe_name.trim().to_lowercase();
        if lower.is_empty() || lower == "stickydock.exe" {
            return true;
        }
        self.excluded_apps
            .lock()
            .iter()
            .any(|ex| ex == &lower)
    }

    pub fn record_foreground(&self, app: &AppHandle, info: ActiveProgramInfo) {
        if self.is_excluded(&info.exe) {
            return;
        }
        let exe_for_surface = info.exe.clone();
        *self.last_program.lock() = Some(info.clone());
        let _ = app.emit("tracker:foreground_changed", info);

        let app_clone = app.clone();
        tauri::async_runtime::spawn(async move {
            apply_auto_surface(&app_clone, &exe_for_surface);
        });
    }

    pub fn start(&self, app: AppHandle) {
        imp::start_hook(self, app);
    }

    pub fn stop(&self) {
        imp::stop_hook(self);
    }
}

fn normalize_exclusions(list: &[String]) -> Vec<String> {
    list.iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub fn apply_auto_surface(app: &AppHandle, active_exe: &str) {
    let st = app.state::<AppState>();
    if !st.db.is_open() || st.notes_hidden.load(Ordering::SeqCst) {
        return;
    }

    let Ok(auto_notes) = notes::list_auto_surface_notes(&st.db) else {
        return;
    };

    for (note_id, note_exe) in auto_notes {
        let label = windowing::note_window_label(&note_id);
        let matches = note_exe.eq_ignore_ascii_case(active_exe);

        if matches {
            let _ = windowing::open_note_window_no_focus(app, &note_id);
        } else if let Some(win) = app.get_webview_window(&label) {
            if win.is_visible().unwrap_or(false) {
                let _ = win.hide();
            }
        }
    }
}

pub fn fallback_friendly_name(exe_name: &str) -> String {
    let lower = exe_name.trim().to_lowercase();
    match lower.as_str() {
        "code.exe" => "Visual Studio Code".to_string(),
        "chrome.exe" => "Google Chrome".to_string(),
        "msedge.exe" => "Microsoft Edge".to_string(),
        "firefox.exe" => "Mozilla Firefox".to_string(),
        "devenv.exe" => "Visual Studio".to_string(),
        "windowsterminal.exe" => "Windows Terminal".to_string(),
        "cmd.exe" => "Command Prompt".to_string(),
        "powershell.exe" | "pwsh.exe" => "PowerShell".to_string(),
        "notepad.exe" => "Notepad".to_string(),
        "notepad++.exe" => "Notepad++".to_string(),
        "slack.exe" => "Slack".to_string(),
        "discord.exe" => "Discord".to_string(),
        "teams.exe" | "ms-teams.exe" => "Microsoft Teams".to_string(),
        "obs64.exe" => "OBS Studio".to_string(),
        "blender.exe" => "Blender".to_string(),
        "unrealeditor.exe" => "Unreal Editor".to_string(),
        "spotify.exe" => "Spotify".to_string(),
        "winword.exe" => "Microsoft Word".to_string(),
        "excel.exe" => "Microsoft Excel".to_string(),
        _ => {
            let stem = Path::new(exe_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(exe_name);
            let mut chars = stem.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => exe_name.to_string(),
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Mutex as StdMutex;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND};
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::System::Threading::{
        GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Accessibility::{
        SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, GetWindowTextW, GetWindowThreadProcessId,
        PostThreadMessageW, TranslateMessage, EVENT_SYSTEM_FOREGROUND, MSG,
        WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_QUIT,
    };

    static TRACKER_APP: StdMutex<Option<AppHandle>> = StdMutex::new(None);

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn read_wide_z(ptr: *const u16) -> String {
        if ptr.is_null() {
            return String::new();
        }
        unsafe {
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 512 {
                len += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
                .trim()
                .to_string()
        }
    }

    fn query_pe_friendly_name(full_path: &str) -> Option<String> {
        let wide_path = to_wide_null(full_path);
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(wide_path.as_ptr()), None) };
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let ok = unsafe {
            GetFileVersionInfoW(
                PCWSTR(wide_path.as_ptr()),
                0,
                size,
                buf.as_mut_ptr().cast::<c_void>(),
            )
        };
        if ok.is_err() {
            return None;
        }

        let mut trans_ptr: *mut c_void = std::ptr::null_mut();
        let mut trans_len: u32 = 0;
        let var_query = to_wide_null("\\VarFileInfo\\Translation");
        let has_trans = unsafe {
            VerQueryValueW(
                buf.as_ptr().cast::<c_void>(),
                PCWSTR(var_query.as_ptr()),
                &mut trans_ptr,
                &mut trans_len,
            )
            .as_bool()
        };

        let mut locales = Vec::new();
        if has_trans && !trans_ptr.is_null() && trans_len >= 4 {
            let pair = unsafe { std::slice::from_raw_parts(trans_ptr.cast::<u16>(), 2) };
            locales.push(format!("{:04x}{:04x}", pair[0], pair[1]));
        }
        locales.push("040904b0".to_string());
        locales.push("040904e4".to_string());

        for locale in locales {
            for field in ["FileDescription", "ProductName"] {
                let sub = to_wide_null(&format!("\\StringFileInfo\\{locale}\\{field}"));
                let mut val_ptr: *mut c_void = std::ptr::null_mut();
                let mut val_len: u32 = 0;
                let ok_val = unsafe {
                    VerQueryValueW(
                        buf.as_ptr().cast::<c_void>(),
                        PCWSTR(sub.as_ptr()),
                        &mut val_ptr,
                        &mut val_len,
                    )
                    .as_bool()
                };
                if ok_val && !val_ptr.is_null() && val_len > 1 {
                    let s = read_wide_z(val_ptr.cast::<u16>());
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        None
    }

    fn resolve_hwnd_program(hwnd: HWND) -> Option<ActiveProgramInfo> {
        if hwnd.0.is_null() {
            return None;
        }

        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 {
            return None;
        }

        let mut title_buf = [0u16; 256];
        let title_len = unsafe { GetWindowTextW(hwnd, &mut title_buf) };
        let window_title = if title_len > 0 {
            String::from_utf16_lossy(&title_buf[..title_len as usize])
                .trim()
                .to_string()
        } else {
            String::new()
        };

        let proc = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        let mut path_buf = [0u16; 1024];
        let mut len = path_buf.len() as u32;
        let q_res = unsafe {
            QueryFullProcessImageNameW(
                proc,
                PROCESS_NAME_WIN32,
                windows::core::PWSTR(path_buf.as_mut_ptr()),
                &mut len,
            )
        };
        unsafe {
            let _ = CloseHandle(proc);
        }
        q_res.ok()?;

        let full_path = String::from_utf16_lossy(&path_buf[..len as usize]);
        let exe = Path::new(&full_path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if exe.is_empty() {
            return None;
        }

        let friendly_name =
            query_pe_friendly_name(&full_path).unwrap_or_else(|| fallback_friendly_name(&exe));

        Some(ActiveProgramInfo {
            exe,
            friendly_name,
            window_title,
            updated_at: now_unix_secs(),
        })
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        _id_object: i32,
        _id_child: i32,
        _id_event_thread: u32,
        _time_ms: u32,
    ) {
        if event != EVENT_SYSTEM_FOREGROUND {
            return;
        }
        let Some(app) = TRACKER_APP.lock().ok().and_then(|g| g.clone()) else {
            return;
        };
        if let Some(info) = resolve_hwnd_program(hwnd) {
            let st = app.state::<AppState>();
            st.tracker.record_foreground(&app, info);
        }
    }

    pub fn start_hook(_tracker: &ProgramTracker, app: AppHandle) {
        if let Ok(mut guard) = TRACKER_APP.lock() {
            *guard = Some(app.clone());
        }

        std::thread::Builder::new()
            .name("stickydock-win-tracker".to_string())
            .spawn(move || {
                let tid = unsafe { GetCurrentThreadId() };
                let st = app.state::<AppState>();
                st.tracker.hook_thread_id.store(tid, Ordering::SeqCst);

                let hook = unsafe {
                    SetWinEventHook(
                        EVENT_SYSTEM_FOREGROUND,
                        EVENT_SYSTEM_FOREGROUND,
                        None,
                        Some(win_event_proc),
                        0,
                        0,
                        WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                    )
                };

                let mut msg = MSG::default();
                unsafe {
                    while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    if !hook.is_invalid() {
                        let _ = UnhookWinEvent(hook);
                    }
                }
            })
            .ok();
    }

    pub fn stop_hook(tracker: &ProgramTracker) {
        let tid = tracker.hook_thread_id.swap(0, Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(
                    tid,
                    WM_QUIT,
                    windows::Win32::Foundation::WPARAM(0),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
        if let Ok(mut guard) = TRACKER_APP.lock() {
            *guard = None;
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;
    pub fn start_hook(_tracker: &ProgramTracker, _app: AppHandle) {}
    pub fn stop_hook(_tracker: &ProgramTracker) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::models::CreateNoteInput;

    #[test]
    fn test_exclusion_list_and_friendly_name_resolution() {
        let settings = AppSettings::default();
        let tracker = ProgramTracker::new(&settings);

        assert!(tracker.is_excluded("explorer.exe"));
        assert!(tracker.is_excluded("EXPLORER.EXE"));
        assert!(tracker.is_excluded("ShellExperienceHost.exe"));
        assert!(tracker.is_excluded("SearchHost.exe"));
        assert!(tracker.is_excluded("StickyDock.exe"));
        assert!(!tracker.is_excluded("Code.exe"));

        assert_eq!(fallback_friendly_name("code.exe"), "Visual Studio Code");
        assert_eq!(fallback_friendly_name("customtool.exe"), "Customtool");

        let db = Database::open_in_memory(None).expect("open mem db");
        let n1 = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("VS Code Todo".into()),
                app_exe: Some("Code.exe".into()),
                app_friendly_name: Some("Visual Studio Code".into()),
                auto_surface: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        let _n2 = notes::create_note(
            &db,
            CreateNoteInput {
                title: Some("Manual Note".into()),
                app_exe: Some("Code.exe".into()),
                auto_surface: Some(false),
                ..Default::default()
            },
        )
        .unwrap();

        let auto_notes = notes::list_auto_surface_notes(&db).expect("list auto surface");
        assert_eq!(auto_notes.len(), 1);
        assert_eq!(auto_notes[0].0, n1.id);
        assert_eq!(auto_notes[0].1, "Code.exe");

        // Turning Auto-Surface off stops auto-reopening while keeping the app association
        notes::update_note(
            &db,
            &n1.id,
            crate::models::UpdateNoteInput {
                auto_surface: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(notes::list_auto_surface_notes(&db).unwrap().is_empty());
        assert_eq!(
            notes::get_note(&db, &n1.id).unwrap().app_exe.as_deref(),
            Some("Code.exe")
        );

        notes::update_note(
            &db,
            &n1.id,
            crate::models::UpdateNoteInput {
                auto_surface: Some(true),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(notes::list_auto_surface_notes(&db).unwrap().len(), 1);
    }
}
