use std::path::Path;

use super::ffi::*;
use super::helpers::{scale_dpi, to_wide};

pub(crate) const CLR_WARN_TEXT: DWORD = rgb(140, 70, 0);
pub(crate) const CLR_WARN_BG: DWORD = rgb(255, 248, 224);
pub(crate) const CLR_DANGER_TEXT: DWORD = rgb(168, 0, 0);
pub(crate) const CLR_DANGER_BG: DWORD = rgb(255, 238, 238);

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> DWORD {
    (r as DWORD) | ((g as DWORD) << 8) | ((b as DWORD) << 16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaTone {
    Normal,
    Warning,
    Danger,
}

pub fn classify_quota_tone(min_pct: Option<u32>, is_failed: bool) -> QuotaTone {
    if is_failed {
        return QuotaTone::Danger;
    }
    match min_pct {
        Some(pct) if pct <= 20 => QuotaTone::Danger,
        Some(pct) if pct <= 40 => QuotaTone::Warning,
        _ => QuotaTone::Normal,
    }
}

pub(crate) fn is_high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            (&raw mut hc).cast::<std::ffi::c_void>(),
            0,
        )
    };
    ok != 0 && (hc.dwFlags & HCF_HIGHCONTRASTON) != 0
}

unsafe extern "system" fn enum_font_callback(
    _lpelfe: *const LOGFONTW,
    _lpntme: *const std::ffi::c_void,
    _font_type: DWORD,
    l_param: LPARAM,
) -> i32 {
    if l_param != 0 {
        unsafe {
            *(l_param as *mut bool) = true;
        }
    }
    0
}

fn fill_logfont_face(lf: &mut LOGFONTW, face: &str) {
    let max_chars = lf.lfFaceName.len() - 1;
    for (dst, unit) in lf.lfFaceName[..max_chars]
        .iter_mut()
        .zip(face.encode_utf16())
    {
        *dst = unit;
    }
}

pub(crate) fn font_exists(face: &str) -> bool {
    let hdc = unsafe { GetDC(0) };
    if hdc == 0 {
        return false;
    }
    let mut lf = LOGFONTW {
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    fill_logfont_face(&mut lf, face);
    let mut found = false;
    unsafe {
        EnumFontFamiliesExW(
            hdc,
            &raw const lf,
            enum_font_callback,
            (&raw mut found) as LPARAM,
            0,
        );
        ReleaseDC(0, hdc);
    }
    found
}

fn create_font_by_face(face: &str, dpi: u32) -> HFONT {
    let height = -scale_dpi(15, dpi);
    let mut lf = LOGFONTW {
        lfHeight: height,
        lfWeight: FW_NORMAL,
        lfCharSet: DEFAULT_CHARSET,
        lfOutPrecision: OUT_DEFAULT_PRECIS,
        lfClipPrecision: CLIP_DEFAULT_PRECIS,
        lfQuality: CLEARTYPE_QUALITY,
        lfPitchAndFamily: DEFAULT_PITCH,
        ..Default::default()
    };
    fill_logfont_face(&mut lf, face);
    unsafe { CreateFontIndirectW(&raw const lf) }
}

fn create_first_available_font(faces: &[&str], dpi: u32) -> HFONT {
    for &face in faces {
        if font_exists(face) {
            let h_font = create_font_by_face(face, dpi);
            if h_font != 0 {
                return h_font;
            }
        }
    }
    for &face in faces {
        let h_font = create_font_by_face(face, dpi);
        if h_font != 0 {
            return h_font;
        }
    }
    0
}

pub(crate) fn create_ui_font(dpi: u32) -> HFONT {
    create_first_available_font(&["BIZ UDPゴシック", "Yu Gothic UI", "Segoe UI"], dpi)
}

pub(crate) fn create_mono_font(dpi: u32) -> HFONT {
    create_first_available_font(&["BIZ UDゴシック", "Cascadia Mono", "Consolas"], dpi)
}

#[derive(Default)]
pub(crate) struct AppIcons {
    pub large: HICON,
    pub small: HICON,
    pub owned: bool,
}

impl AppIcons {
    pub fn destroy(&mut self) {
        if self.owned {
            unsafe {
                if self.large != 0 {
                    DestroyIcon(self.large);
                }
                if self.small != 0 && self.small != self.large {
                    DestroyIcon(self.small);
                }
            }
        }
        self.large = 0;
        self.small = 0;
        self.owned = false;
    }
}

fn try_extract_icon(dll_path: &Path, index: i32) -> Option<(HICON, HICON)> {
    let path_w = to_wide(dll_path.as_os_str());
    let mut large: HICON = 0;
    let mut small: HICON = 0;
    let count =
        unsafe { ExtractIconExW(path_w.as_ptr(), index, &raw mut large, &raw mut small, 1) };
    if count > 0 && count != u32::MAX && (large != 0 || small != 0) {
        Some((large, small))
    } else {
        unsafe {
            if large != 0 {
                DestroyIcon(large);
            }
            if small != 0 {
                DestroyIcon(small);
            }
        }
        None
    }
}

pub(crate) fn extract_app_icons() -> AppIcons {
    let mut buf = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len > 0 && (len as usize) < buf.len() {
        let sys_dir = String::from_utf16_lossy(&buf[..len as usize]);
        let sys_path = Path::new(&sys_dir);
        let candidates = [
            ("imageres.dll", 109),
            ("imageres.dll", 15),
            ("shell32.dll", 24),
            ("shell32.dll", 21),
        ];
        for (dll, idx) in candidates {
            if let Some((large, small)) = try_extract_icon(&sys_path.join(dll), idx) {
                return AppIcons {
                    large,
                    small,
                    owned: true,
                };
            }
        }
    }
    let fallback = unsafe { LoadIconW(0, IDI_APPLICATION as *const u16) };
    AppIcons {
        large: fallback,
        small: fallback,
        owned: false,
    }
}

#[derive(Default)]
pub(crate) struct ThemeBrushes {
    pub warn_bg: HBRUSH,
    pub danger_bg: HBRUSH,
}

impl ThemeBrushes {
    pub fn new() -> Self {
        Self {
            warn_bg: unsafe { CreateSolidBrush(CLR_WARN_BG) },
            danger_bg: unsafe { CreateSolidBrush(CLR_DANGER_BG) },
        }
    }

    pub fn destroy(&mut self) {
        unsafe {
            if self.warn_bg != 0 {
                DeleteObject(self.warn_bg);
                self.warn_bg = 0;
            }
            if self.danger_bg != 0 {
                DeleteObject(self.danger_bg);
                self.danger_bg = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_quota_tone_boundaries() {
        assert_eq!(classify_quota_tone(None, true), QuotaTone::Danger);
        assert_eq!(classify_quota_tone(Some(100), true), QuotaTone::Danger);
        assert_eq!(classify_quota_tone(Some(0), false), QuotaTone::Danger);
        assert_eq!(classify_quota_tone(Some(20), false), QuotaTone::Danger);
        assert_eq!(classify_quota_tone(Some(21), false), QuotaTone::Warning);
        assert_eq!(classify_quota_tone(Some(40), false), QuotaTone::Warning);
        assert_eq!(classify_quota_tone(Some(41), false), QuotaTone::Normal);
        assert_eq!(classify_quota_tone(Some(100), false), QuotaTone::Normal);
        assert_eq!(classify_quota_tone(None, false), QuotaTone::Normal);
    }
}
