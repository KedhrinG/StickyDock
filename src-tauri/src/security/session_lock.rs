use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use tauri::{AppHandle, WebviewWindow};

#[derive(Debug, Clone, Copy)]
struct IdleState {
    enabled: bool,
    timeout_minutes: u32,
    stop: bool,
}

/// Zero-polling dynamic-sleep idle timeout monitor.
/// Parks indefinitely on a Condvar when disabled or locked; sleeps until exact remaining idle deadline otherwise.
pub struct IdleMonitor {
    state: Mutex<IdleState>,
    cv: Condvar,
}

impl IdleMonitor {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(IdleState {
                enabled: false,
                timeout_minutes: 0,
                stop: false,
            }),
            cv: Condvar::new(),
        })
    }

    pub fn update(self: &Arc<Self>, unlocked_encrypted: bool, timeout_minutes: u32) {
        let mut guard = self.state.lock().expect("idle mutex poisoned");
        guard.enabled = unlocked_encrypted && timeout_minutes > 0;
        guard.timeout_minutes = timeout_minutes;
        self.cv.notify_all();
    }

    pub fn shutdown(self: &Arc<Self>) {
        let mut guard = self.state.lock().expect("idle mutex poisoned");
        guard.stop = true;
        self.cv.notify_all();
    }

    pub fn spawn_worker(self: &Arc<Self>, app: AppHandle) {
        let monitor = Arc::clone(self);
        std::thread::Builder::new()
            .name("stickydock-idle-lock".to_string())
            .spawn(move || {
                let mut guard = monitor.state.lock().expect("idle mutex poisoned");
                loop {
                    if guard.stop {
                        break;
                    }
                    if !guard.enabled || guard.timeout_minutes == 0 {
                        guard = monitor.cv.wait(guard).expect("idle mutex poisoned");
                        continue;
                    }

                    let timeout_ms = u64::from(guard.timeout_minutes) * 60 * 1000;
                    let idle_ms = system_idle_ms();

                    if idle_ms >= timeout_ms {
                        guard.enabled = false;
                        drop(guard);
                        let _ = crate::security::lock_vault(&app);
                        guard = monitor.state.lock().expect("idle mutex poisoned");
                        continue;
                    }

                    let remaining_ms = (timeout_ms - idle_ms).max(1000);
                    let (next_guard, _) = monitor
                        .cv
                        .wait_timeout(guard, Duration::from_millis(remaining_ms))
                        .expect("idle mutex poisoned");
                    guard = next_guard;
                }
            })
            .ok();
    }
}

#[cfg(target_os = "windows")]
fn system_idle_ms() -> u64 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut lii = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe {
        if GetLastInputInfo(&mut lii).as_bool() {
            let now_ticks = GetTickCount();
            u64::from(now_ticks.wrapping_sub(lii.dwTime))
        } else {
            0
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn system_idle_ms() -> u64 {
    0
}

#[cfg(target_os = "windows")]
mod wts_imp {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};

    const WTS_SUBCLASS_ID: usize = 0x5344_5754;
    const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
    const WTS_SESSION_LOCK: usize = 7;
    const WM_DISPLAYCHANGE: u32 = 0x007E;
    const WM_DPICHANGED: u32 = 0x02E0;
    static DISPLAY_GEN: AtomicU64 = AtomicU64::new(0);

    unsafe extern "system" fn session_lock_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid_subclass: usize,
        dw_ref_data: usize,
    ) -> LRESULT {
        if dw_ref_data != 0 {
            if msg == WM_WTSSESSION_CHANGE && wparam.0 == WTS_SESSION_LOCK {
                let app_ptr = dw_ref_data as *const AppHandle;
                let app = (*app_ptr).clone();
                std::thread::spawn(move || {
                    let _ = crate::security::lock_vault(&app);
                });
            } else if msg == WM_DISPLAYCHANGE || msg == WM_DPICHANGED {
                let app_ptr = dw_ref_data as *const AppHandle;
                let app = (*app_ptr).clone();
                let gen = DISPLAY_GEN.fetch_add(1, Ordering::SeqCst) + 1;
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(450)).await;
                    if DISPLAY_GEN.load(Ordering::SeqCst) == gen {
                        crate::windowing::revalidate_all_open_windows(&app);
                    }
                });
            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    pub fn install_session_lock_listener(window: &WebviewWindow, app: AppHandle) {
        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);
        let boxed = Box::new(app);
        let ref_data = Box::into_raw(boxed) as usize;

        unsafe {
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            let _ = SetWindowSubclass(
                hwnd,
                Some(session_lock_subclass_proc),
                WTS_SUBCLASS_ID,
                ref_data,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod wts_imp {
    use super::*;
    pub fn install_session_lock_listener(_window: &WebviewWindow, _app: AppHandle) {}
}

pub use wts_imp::install_session_lock_listener;
