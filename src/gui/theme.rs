use std::mem::size_of;
use std::ptr::{null, null_mut};

use super::ffi::*;
use super::helpers::{scale_dpi, to_wide};

pub(crate) const fn rgb(r: u8, g: u8, b: u8) -> DWORD {
    (r as DWORD) | ((g as DWORD) << 8) | ((b as DWORD) << 16)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ThemePalette {
    pub bg_color: DWORD,
    pub tab_bg_color: DWORD,
    pub surface_color: DWORD,
    pub readonly_bg_color: DWORD,
    pub border_color: DWORD,
    pub accent_color: DWORD,
    pub text_color: DWORD,
    pub muted_text_color: DWORD,
    pub warn_text: DWORD,
    pub warn_bg: DWORD,
    pub danger_text: DWORD,
    pub danger_bg: DWORD,
    pub ok_text: DWORD,
    pub ok_bg: DWORD,
}

impl ThemePalette {
    pub const fn for_mode(dark_mode: bool) -> Self {
        if dark_mode {
            Self {
                bg_color: rgb(32, 32, 32),
                tab_bg_color: rgb(38, 38, 38),
                surface_color: rgb(43, 43, 43),
                readonly_bg_color: rgb(36, 36, 36),
                border_color: rgb(68, 68, 68),
                accent_color: rgb(96, 165, 250),
                text_color: rgb(240, 240, 240),
                muted_text_color: rgb(156, 163, 175),
                warn_text: rgb(255, 214, 128),
                warn_bg: rgb(72, 54, 16),
                danger_text: rgb(255, 150, 145),
                danger_bg: rgb(84, 28, 28),
                ok_text: rgb(134, 239, 172),
                ok_bg: rgb(22, 66, 44),
            }
        } else {
            Self {
                bg_color: rgb(243, 243, 243),
                tab_bg_color: rgb(255, 255, 255),
                surface_color: rgb(255, 255, 255),
                readonly_bg_color: rgb(248, 249, 251),
                border_color: rgb(200, 200, 200),
                accent_color: rgb(0, 103, 192),
                text_color: rgb(24, 24, 24),
                muted_text_color: rgb(100, 108, 120),
                warn_text: rgb(140, 70, 0),
                warn_bg: rgb(255, 248, 224),
                danger_text: rgb(168, 0, 0),
                danger_bg: rgb(255, 238, 238),
                ok_text: rgb(15, 110, 68),
                ok_bg: rgb(235, 248, 240),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuotaTone {
    #[default]
    Normal,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatusTone {
    #[default]
    Normal,
    Success,
    Warning,
    Error,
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

pub(crate) fn is_dark_mode(high_contrast: bool) -> bool {
    if high_contrast {
        return false;
    }
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let value_name = to_wide("AppsUseLightTheme");
    let mut data: DWORD = 1;
    let mut data_size = size_of::<DWORD>() as DWORD;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value_name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut data).cast(),
            &raw mut data_size,
        )
    };
    status == 0 && data == 0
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

fn create_font_by_face(face: &str, dpi: u32, weight: i32, px_96: i32) -> HFONT {
    let height = -scale_dpi(px_96, dpi);
    let mut lf = LOGFONTW {
        lfHeight: height,
        lfWeight: weight,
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

fn create_first_available_font(faces: &[&str], dpi: u32, weight: i32, px_96: i32) -> HFONT {
    for &face in faces {
        if font_exists(face) {
            let h_font = create_font_by_face(face, dpi, weight, px_96);
            if h_font != 0 {
                return h_font;
            }
        }
    }
    for &face in faces {
        let h_font = create_font_by_face(face, dpi, weight, px_96);
        if h_font != 0 {
            return h_font;
        }
    }
    0
}

pub(crate) fn create_ui_font(dpi: u32) -> HFONT {
    create_first_available_font(
        &["BIZ UDPゴシック", "Yu Gothic UI", "Segoe UI"],
        dpi,
        FW_NORMAL,
        15,
    )
}

pub(crate) fn create_label_font(dpi: u32) -> HFONT {
    create_first_available_font(
        &["BIZ UDPゴシック", "Yu Gothic UI", "Segoe UI"],
        dpi,
        FW_SEMIBOLD,
        15,
    )
}

pub(crate) fn create_mono_font(dpi: u32) -> HFONT {
    create_first_available_font(
        &["BIZ UDゴシック", "Cascadia Mono", "Consolas"],
        dpi,
        FW_NORMAL,
        15,
    )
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

    pub fn apply_to_window(&self, hwnd: HWND) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if self.large != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, self.large as LPARAM);
            }
            if self.small != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, self.small as LPARAM);
            }
        }
    }
}

pub(crate) fn extract_app_icons_for_dpi(dpi: u32) -> AppIcons {
    let safe_dpi = if dpi == 0 { 96 } else { dpi };
    unsafe {
        let hinst = GetModuleHandleW(null_mut());
        let icon_res_id = std::ptr::without_provenance::<u16>(1);
        let big_w = GetSystemMetricsForDpi(SM_CXICON, safe_dpi).max(32);
        let big_h = GetSystemMetricsForDpi(SM_CYICON, safe_dpi).max(32);
        let sm_w = GetSystemMetricsForDpi(SM_CXSMICON, safe_dpi).max(16);
        let sm_h = GetSystemMetricsForDpi(SM_CYSMICON, safe_dpi).max(16);
        let large = LoadImageW(
            hinst,
            icon_res_id,
            IMAGE_ICON,
            big_w,
            big_h,
            LR_DEFAULTCOLOR,
        ) as HICON;
        let small =
            LoadImageW(hinst, icon_res_id, IMAGE_ICON, sm_w, sm_h, LR_DEFAULTCOLOR) as HICON;
        if large != 0 && small != 0 {
            return AppIcons {
                large,
                small,
                owned: true,
            };
        }
        if large != 0 {
            DestroyIcon(large);
        }
        if small != 0 {
            DestroyIcon(small);
        }
        let fallback = LoadIconW(0, IDI_APPLICATION as *const u16);
        AppIcons {
            large: fallback,
            small: fallback,
            owned: false,
        }
    }
}

#[derive(Default)]
pub(crate) struct ThemeBrushes {
    pub bg: HBRUSH,
    pub tab_bg: HBRUSH,
    pub surface: HBRUSH,
    pub readonly_bg: HBRUSH,
    pub border: HBRUSH,
    pub warn_bg: HBRUSH,
    pub danger_bg: HBRUSH,
    pub ok_bg: HBRUSH,
}

impl ThemeBrushes {
    pub fn new(palette: &ThemePalette) -> Self {
        Self {
            bg: unsafe { CreateSolidBrush(palette.bg_color) },
            tab_bg: unsafe { CreateSolidBrush(palette.tab_bg_color) },
            surface: unsafe { CreateSolidBrush(palette.surface_color) },
            readonly_bg: unsafe { CreateSolidBrush(palette.readonly_bg_color) },
            border: unsafe { CreateSolidBrush(palette.border_color) },
            warn_bg: unsafe { CreateSolidBrush(palette.warn_bg) },
            danger_bg: unsafe { CreateSolidBrush(palette.danger_bg) },
            ok_bg: unsafe { CreateSolidBrush(palette.ok_bg) },
        }
    }

    pub fn destroy(&mut self) {
        let handles = [
            &mut self.bg,
            &mut self.tab_bg,
            &mut self.surface,
            &mut self.readonly_bg,
            &mut self.border,
            &mut self.warn_bg,
            &mut self.danger_bg,
            &mut self.ok_bg,
        ];
        unsafe {
            for h in handles {
                if *h != 0 {
                    DeleteObject(*h);
                    *h = 0;
                }
            }
        }
    }
}

pub(crate) fn apply_window_dwm_attributes(hwnd: HWND, dark_mode: bool) {
    if hwnd == 0 {
        return;
    }
    let corner = DWMWCP_ROUND;
    let dark_flag: i32 = i32::from(dark_mode);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size_of::<i32>() as DWORD,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_flag).cast(),
            size_of::<i32>() as DWORD,
        );
    }
}

pub(crate) fn apply_control_theme(hwnd: HWND, high_contrast: bool, dark_mode: bool) {
    if hwnd == 0 {
        return;
    }
    if high_contrast {
        let empty = to_wide("");
        unsafe {
            let _ = SetWindowTheme(hwnd, empty.as_ptr(), empty.as_ptr());
        }
    } else {
        let theme = if dark_mode {
            to_wide("DarkMode_Explorer")
        } else {
            to_wide("Explorer")
        };
        unsafe {
            let _ = SetWindowTheme(hwnd, theme.as_ptr(), null());
        }
    }
}

/// チェックボックス・グループボックス・タブのダークモード時黒文字固定を解除する。
pub(crate) fn apply_classic_on_dark_theme(hwnd: HWND, high_contrast: bool, dark_mode: bool) {
    if hwnd == 0 {
        return;
    }
    if high_contrast || dark_mode {
        let empty = to_wide("");
        unsafe {
            let _ = SetWindowTheme(hwnd, empty.as_ptr(), empty.as_ptr());
        }
    } else {
        unsafe {
            let _ = SetWindowTheme(hwnd, null(), null());
        }
    }
}

pub(crate) fn apply_combobox_theme(hwnd: HWND, high_contrast: bool, dark_mode: bool) {
    if hwnd == 0 {
        return;
    }
    let mut info = COMBOBOXINFO::default();
    let has_info = unsafe { GetComboBoxInfo(hwnd, &raw mut info) } != 0;
    if high_contrast {
        let empty = to_wide("");
        unsafe {
            let _ = SetWindowTheme(hwnd, empty.as_ptr(), empty.as_ptr());
            if has_info {
                if info.hwndList != 0 {
                    let _ = SetWindowTheme(info.hwndList, empty.as_ptr(), empty.as_ptr());
                }
                if info.hwndItem != 0 && info.hwndItem != hwnd {
                    let _ = SetWindowTheme(info.hwndItem, empty.as_ptr(), empty.as_ptr());
                }
            }
        }
    } else {
        let combo_theme = if dark_mode {
            to_wide("DarkMode_CFD")
        } else {
            to_wide("Explorer")
        };
        let sub_theme = if dark_mode {
            to_wide("DarkMode_Explorer")
        } else {
            to_wide("Explorer")
        };
        unsafe {
            let _ = SetWindowTheme(hwnd, combo_theme.as_ptr(), null());
            if has_info {
                if info.hwndList != 0 {
                    let _ = SetWindowTheme(info.hwndList, sub_theme.as_ptr(), null());
                }
                if info.hwndItem != 0 && info.hwndItem != hwnd {
                    let _ = SetWindowTheme(info.hwndItem, sub_theme.as_ptr(), null());
                }
            }
        }
    }
}

pub(crate) fn apply_listview_theme(hwnd_lv: HWND, high_contrast: bool, dark_mode: bool) {
    if hwnd_lv == 0 {
        return;
    }
    let hwnd_header = unsafe { SendMessageW(hwnd_lv, LVM_GETHEADER, 0, 0) } as HWND;
    if high_contrast {
        const CLR_DEFAULT: LPARAM = 0xFF00_0000u32 as LPARAM;
        let empty = to_wide("");
        unsafe {
            let _ = SetWindowTheme(hwnd_lv, empty.as_ptr(), empty.as_ptr());
            if hwnd_header != 0 {
                let _ = SetWindowTheme(hwnd_header, empty.as_ptr(), empty.as_ptr());
            }
            SendMessageW(hwnd_lv, LVM_SETBKCOLOR, 0, CLR_DEFAULT);
            SendMessageW(hwnd_lv, LVM_SETTEXTBKCOLOR, 0, CLR_DEFAULT);
            SendMessageW(hwnd_lv, LVM_SETTEXTCOLOR, 0, CLR_DEFAULT);
        }
    } else {
        let palette = ThemePalette::for_mode(dark_mode);
        let theme = if dark_mode {
            to_wide("DarkMode_Explorer")
        } else {
            to_wide("Explorer")
        };
        let header_theme = if dark_mode {
            to_wide("DarkMode_ItemsView")
        } else {
            to_wide("Explorer")
        };
        unsafe {
            let _ = SetWindowTheme(hwnd_lv, theme.as_ptr(), null());
            if hwnd_header != 0 {
                let _ = SetWindowTheme(hwnd_header, header_theme.as_ptr(), null());
            }
            SendMessageW(hwnd_lv, LVM_SETBKCOLOR, 0, palette.surface_color as LPARAM);
            SendMessageW(
                hwnd_lv,
                LVM_SETTEXTBKCOLOR,
                0,
                palette.surface_color as LPARAM,
            );
            SendMessageW(hwnd_lv, LVM_SETTEXTCOLOR, 0, palette.text_color as LPARAM);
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

    #[test]
    fn test_theme_palettes_differ_between_light_and_dark() {
        let light = ThemePalette::for_mode(false);
        let dark = ThemePalette::for_mode(true);
        assert_ne!(light.bg_color, dark.bg_color);
        assert_ne!(light.tab_bg_color, dark.tab_bg_color);
        assert_ne!(light.text_color, dark.text_color);
        assert_ne!(light.warn_bg, dark.warn_bg);
        assert_ne!(light.danger_bg, dark.danger_bg);
        assert_ne!(light.ok_bg, dark.ok_bg);
    }
}
