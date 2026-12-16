use std::collections::BTreeSet;
use std::sync::OnceLock;

static CACHED_FONTS: OnceLock<Vec<String>> = OnceLock::new();

pub fn list_system_fonts() -> Vec<String> {
    CACHED_FONTS.get_or_init(enumerate_fonts_impl).clone()
}

#[cfg(target_os = "windows")]
fn enumerate_fonts_impl() -> Vec<String> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Gdi::{
        EnumFontFamiliesExW, GetDC, ReleaseDC, DEFAULT_CHARSET, LOGFONTW, TEXTMETRICW,
    };

    unsafe extern "system" fn enum_proc(
        lpelfe: *const LOGFONTW,
        _lpntme: *const TEXTMETRICW,
        _font_type: u32,
        lparam: LPARAM,
    ) -> i32 {
        if lpelfe.is_null() || lparam.0 == 0 {
            return 1;
        }
        let set = &mut *(lparam.0 as *mut BTreeSet<String>);
        let face = &(*lpelfe).lfFaceName;
        let len = face.iter().position(|&c| c == 0).unwrap_or(face.len());
        let name = String::from_utf16_lossy(&face[..len]);
        let trimmed = name.trim();
        if !trimmed.is_empty() && !trimmed.starts_with('@') {
            set.insert(trimmed.to_string());
        }
        1
    }

    let mut set = BTreeSet::new();
    unsafe {
        let hdc = GetDC(HWND::default());
        if !hdc.0.is_null() {
            let lf = LOGFONTW {
                lfCharSet: DEFAULT_CHARSET,
                ..Default::default()
            };
            let ptr = (&mut set as *mut BTreeSet<String>) as isize;
            let _ = EnumFontFamiliesExW(hdc, &lf, Some(enum_proc), LPARAM(ptr), 0);
            let _ = ReleaseDC(HWND::default(), hdc);
        }
    }

    let mut list: Vec<String> = Vec::with_capacity(set.len() + 3);
    list.push("system-ui".to_string());
    list.push("monospace".to_string());
    let mut rest: Vec<String> = set.into_iter().collect();
    rest.sort_by_key(|f| f.to_lowercase());
    list.extend(rest);
    list
}

#[cfg(not(target_os = "windows"))]
fn enumerate_fonts_impl() -> Vec<String> {
    vec![
        "system-ui".to_string(),
        "Segoe UI".to_string(),
        "Arial".to_string(),
        "Consolas".to_string(),
        "Georgia".to_string(),
        "monospace".to_string(),
    ]
}
