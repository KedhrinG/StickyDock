use tauri::WebviewWindow;

use crate::error::{AppError, AppResult};
use crate::models::ZLayer;

pub const APP_USER_MODEL_ID: &str = "com.stickydock.desktop";

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use windows::core::{GUID, HSTRING, Interface, PROPVARIANT};
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
        DWM_WINDOW_CORNER_PREFERENCE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PROPERTYKEY};
    use windows::Win32::UI::Shell::{
        DefSubclassProc, DestinationList, EnumerableObjectCollection, ICustomDestinationList,
        IShellLinkW, RemoveWindowSubclass, SetCurrentProcessExplicitAppUserModelID,
        SetWindowSubclass, ShellLink,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, ChangeWindowMessageFilterEx, FindWindowW,
        GetWindowThreadProcessId, SendMessageTimeoutW, SetWindowPos, HWND_BOTTOM, HWND_NOTOPMOST,
        HWND_TOPMOST, MSGFLT_ALLOW, SMTO_NORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, WINDOWPOS, WM_COPYDATA, WM_WINDOWPOSCHANGING,
    };

    const DESKTOP_PIN_SUBCLASS_ID: usize = 0x5344_4B50;
    const SINGLE_INSTANCE_CLASS: &str = "com.stickydock.desktop-sic";
    const SINGLE_INSTANCE_WINDOW: &str = "com.stickydock.desktop-siw";
    const WMCOPYDATA_SINGLE_INSTANCE_DATA_NUL: usize = 1543;
    const PKEY_TITLE: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xf29f85e0_4ff9_1068_ab91_08002b27b3d9),
        pid: 2,
    };

    struct ComInitGuard {
        should_uninit: bool,
    }

    impl Drop for ComInitGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    pub fn set_process_app_user_model_id() {
        unsafe {
            let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_USER_MODEL_ID));
        }
    }

    pub fn attach_parent_console_in_debug() {
        #[cfg(debug_assertions)]
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(
                windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }

    pub fn allow_single_instance_uipi() {
        unsafe {
            let Ok(hwnd) = FindWindowW(
                &HSTRING::from(SINGLE_INSTANCE_CLASS),
                &HSTRING::from(SINGLE_INSTANCE_WINDOW),
            ) else {
                return;
            };
            if hwnd.0.is_null() {
                return;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == std::process::id() {
                let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
            }
        }
    }

    pub fn try_forward_to_existing_instance() -> bool {
        unsafe {
            let Ok(hwnd) = FindWindowW(
                &HSTRING::from(SINGLE_INSTANCE_CLASS),
                &HSTRING::from(SINGLE_INSTANCE_WINDOW),
            ) else {
                return false;
            };
            if hwnd.0.is_null() {
                return false;
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == std::process::id() {
                return false;
            }

            let _ = AllowSetForegroundWindow(pid);

            let mut data = std::env::current_dir()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            for arg in std::env::args_os() {
                data.push('\0');
                data.push_str(&arg.to_string_lossy());
            }

            let bytes = data.as_bytes();
            let cds = COPYDATASTRUCT {
                dwData: WMCOPYDATA_SINGLE_INSTANCE_DATA_NUL,
                cbData: bytes.len() as u32,
                lpData: bytes.as_ptr() as *mut core::ffi::c_void,
            };

            let mut result: usize = 0;
            let sent = SendMessageTimeoutW(
                hwnd,
                WM_COPYDATA,
                WPARAM(0),
                LPARAM(&cds as *const COPYDATASTRUCT as isize),
                SMTO_NORMAL,
                5_000,
                Some(&mut result),
            );
            sent.0 != 0
        }
    }

    pub fn register_taskbar_jump_list() -> AppResult<()> {
        let exe_path = std::env::current_exe()
            .map_err(|e| AppError::Platform(format!("Failed to resolve exe path: {e}")))?;
        let exe_str = exe_path.to_string_lossy().to_string();
        let work_dir = exe_path.parent().map(|p| p.to_string_lossy().to_string());

        unsafe {
            let co_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let _com_guard = ComInitGuard {
                should_uninit: co_hr.is_ok(),
            };

            let list: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| AppError::Platform(format!("DestinationList init failed: {e}")))?;

            list.SetAppID(&HSTRING::from(APP_USER_MODEL_ID))
                .map_err(|e| AppError::Platform(format!("SetAppID failed: {e}")))?;

            let mut min_slots: u32 = 0;
            let _removed: IObjectArray = list
                .BeginList(&mut min_slots)
                .map_err(|e| AppError::Platform(format!("BeginList failed: {e}")))?;

            let result: AppResult<()> = (|| {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| AppError::Platform(format!("ShellLink init failed: {e}")))?;

                link.SetPath(&HSTRING::from(&exe_str))
                    .map_err(|e| AppError::Platform(format!("SetPath failed: {e}")))?;
                link.SetArguments(&HSTRING::from("--new-note"))
                    .map_err(|e| AppError::Platform(format!("SetArguments failed: {e}")))?;
                if let Some(dir) = work_dir.as_deref() {
                    link.SetWorkingDirectory(&HSTRING::from(dir)).map_err(|e| {
                        AppError::Platform(format!("SetWorkingDirectory failed: {e}"))
                    })?;
                }
                link.SetIconLocation(&HSTRING::from(&exe_str), 0)
                    .map_err(|e| AppError::Platform(format!("SetIconLocation failed: {e}")))?;
                link.SetDescription(&HSTRING::from("Create a new floating sticky note"))
                    .map_err(|e| AppError::Platform(format!("SetDescription failed: {e}")))?;

                let store: IPropertyStore = link
                    .cast()
                    .map_err(|e| AppError::Platform(format!("IPropertyStore cast failed: {e}")))?;
                let prop_val = PROPVARIANT::from("New Sticky Note");
                store
                    .SetValue(&PKEY_TITLE, &prop_val)
                    .map_err(|e| AppError::Platform(format!("SetValue(PKEY_Title) failed: {e}")))?;
                store
                    .Commit()
                    .map_err(|e| AppError::Platform(format!("PropertyStore commit failed: {e}")))?;

                let collection: IObjectCollection =
                    CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| {
                            AppError::Platform(format!("ObjectCollection init failed: {e}"))
                        })?;
                collection
                    .AddObject(&link)
                    .map_err(|e| AppError::Platform(format!("AddObject failed: {e}")))?;

                let tasks: IObjectArray = collection
                    .cast()
                    .map_err(|e| AppError::Platform(format!("IObjectArray cast failed: {e}")))?;
                list.AddUserTasks(&tasks)
                    .map_err(|e| AppError::Platform(format!("AddUserTasks failed: {e}")))?;
                list.CommitList()
                    .map_err(|e| AppError::Platform(format!("CommitList failed: {e}")))?;

                Ok(())
            })();

            if result.is_err() {
                let _ = list.AbortList();
            }

            result
        }
    }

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

    pub fn set_process_app_user_model_id() {}

    pub fn attach_parent_console_in_debug() {}

    pub fn allow_single_instance_uipi() {}

    pub fn try_forward_to_existing_instance() -> bool {
        false
    }

    pub fn register_taskbar_jump_list() -> AppResult<()> {
        Ok(())
    }
}

pub use imp::{
    allow_single_instance_uipi, apply_z_layer, attach_parent_console_in_debug,
    disable_rounded_corners, raise_window_no_activate, register_taskbar_jump_list,
    set_process_app_user_model_id, try_forward_to_existing_instance,
};
