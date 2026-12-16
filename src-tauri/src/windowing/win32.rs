use tauri::WebviewWindow;

use crate::error::{AppError, AppResult};
use crate::models::ZLayer;

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DWM_WINDOW_CORNER_PREFERENCE,
    };
    use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS, WM_WINDOWPOSCHANGING,
    };

    const DESKTOP_PIN_SUBCLASS_ID: usize = 0x5344_4B50;

    unsafe extern "system" fn desktop_pin_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid_subclass: usize,
        _dw_ref_data: usize,
    ) -> LRESULT {
        if msg == WM_WINDOWPOSCHANGING && lparam.0 != 0 {
            let wp = &mut *(lparam.0 as *mut WINDOWPOS);
            wp.hwndInsertAfter = HWND_BOTTOM;
            wp.flags &= !SWP_NOZORDER;
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    pub fn apply_z_layer(window: &WebviewWindow, layer: ZLayer) -> AppResult<()> {
        let raw_hwnd = window
            .hwnd()
            .map_err(|e| AppError::Window(e.to_string()))?;
        let hwnd = HWND(raw_hwnd.0);

        match layer {
            ZLayer::Top => {
                unsafe {
                    let _ = RemoveWindowSubclass(
                        hwnd,
                        Some(desktop_pin_subclass_proc),
                        DESKTOP_PIN_SUBCLASS_ID,
                    );
                }
                window
                    .set_always_on_top(true)
                    .map_err(|e| AppError::Window(e.to_string()))?;
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            ZLayer::Normal => {
                unsafe {
                    let _ = RemoveWindowSubclass(
                        hwnd,
                        Some(desktop_pin_subclass_proc),
                        DESKTOP_PIN_SUBCLASS_ID,
                    );
                }
                window
                    .set_always_on_top(false)
                    .map_err(|e| AppError::Window(e.to_string()))?;
                unsafe {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            ZLayer::Desktop => {
                window
                    .set_always_on_top(false)
                    .map_err(|e| AppError::Window(e.to_string()))?;
                unsafe {
                    let _ = SetWindowSubclass(
                        hwnd,
                        Some(desktop_pin_subclass_proc),
                        DESKTOP_PIN_SUBCLASS_ID,
                        0,
                    );
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_BOTTOM,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
        }
        Ok(())
    }

    /// Surfaces a Normal-layer floating note visually in front of the current foreground
    /// app without stealing keyboard focus or making it sticky Always-on-Top.
    pub fn raise_window_no_activate(window: &WebviewWindow) -> AppResult<()> {
        let raw_hwnd = window
            .hwnd()
            .map_err(|e| AppError::Window(e.to_string()))?;
        let hwnd = HWND(raw_hwnd.0);
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
            let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        }
        Ok(())
    }

    pub fn disable_rounded_corners(window: &WebviewWindow) {
        let Ok(raw_hwnd) = window.hwnd() else {
            return;
        };
        let hwnd = HWND(raw_hwnd.0);
        let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_DONOTROUND;
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&pref as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
                std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::*;

    pub fn apply_z_layer(window: &WebviewWindow, layer: ZLayer) -> AppResult<()> {
        window
            .set_always_on_top(matches!(layer, ZLayer::Top))
            .map_err(|e| AppError::Window(e.to_string()))
    }

    pub fn raise_window_no_activate(_window: &WebviewWindow) -> AppResult<()> {
        Ok(())
    }

    pub fn disable_rounded_corners(_window: &WebviewWindow) {}
}

pub use imp::{apply_z_layer, disable_rounded_corners, raise_window_no_activate};
