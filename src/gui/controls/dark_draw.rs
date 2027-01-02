use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;

use super::super::ffi::*;
use super::super::helpers::{get_window_dpi, get_window_text, scale_dpi, to_wide};
use super::super::theme::ThemePalette;
use super::super::wndproc::{PaintThemeSnapshot, get_paint_snapshot};

pub(super) const LISTVIEW_HEADER_DARK_SUBCLASS_ID: usize = 2;
pub(super) const DISABLED_STATIC_DARK_SUBCLASS_ID: usize = 3;
pub(super) const DISABLED_CHECKBOX_DARK_SUBCLASS_ID: usize = 4;

pub(super) unsafe extern "system" fn listview_header_dark_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, listview_header_dark_subclass_proc, u_id_subclass);
            return DefSubclassProc(hwnd, msg, w_param, l_param);
        }
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        if msg != WM_NOTIFY || l_param == 0 {
            return None;
        }
        let snap = get_paint_snapshot();
        if !snap.dark_mode || snap.high_contrast {
            return None;
        }
        let nm = unsafe { &*(l_param as *const NMHDR) };
        let hwnd_header = unsafe { SendMessageW(hwnd, LVM_GETHEADER, 0, 0) } as HWND;
        if hwnd_header == 0 || nm.hwndFrom != hwnd_header || nm.code != NM_CUSTOMDRAW {
            return None;
        }
        Some(paint_dark_listview_header(hwnd, hwnd_header, l_param, snap))
    }));
    match result {
        Ok(Some(res)) => res,
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn paint_dark_listview_header(
    hwnd_lv: HWND,
    hwnd_header: HWND,
    l_param: LPARAM,
    snap: PaintThemeSnapshot,
) -> LRESULT {
    let cd = unsafe { &*(l_param as *const NMCUSTOMDRAW) };
    let palette = ThemePalette::for_mode(true);
    match cd.dwDrawStage {
        CDDS_PREPAINT => {
            let mut hdr_rc = RECT::default();
            if unsafe { GetClientRect(hwnd_header, &raw mut hdr_rc) } != 0 {
                if snap.tab_bg != 0 {
                    unsafe {
                        FillRect(cd.hdc, &raw const hdr_rc, snap.tab_bg);
                    }
                }
                if snap.border != 0 && hdr_rc.bottom > hdr_rc.top {
                    let bottom_line = RECT {
                        left: hdr_rc.left,
                        top: hdr_rc.bottom - 1,
                        right: hdr_rc.right,
                        bottom: hdr_rc.bottom,
                    };
                    unsafe {
                        FillRect(cd.hdc, &raw const bottom_line, snap.border);
                    }
                }
            }
            CDRF_NOTIFYITEMDRAW
        }
        CDDS_ITEMPREPAINT => {
            let dpi = get_window_dpi(hwnd_header);
            let item_rc = cd.rc;
            if snap.tab_bg != 0 {
                unsafe {
                    FillRect(cd.hdc, &raw const item_rc, snap.tab_bg);
                }
            }
            if snap.border != 0 {
                if item_rc.right > item_rc.left {
                    let right_line = RECT {
                        left: item_rc.right - 1,
                        top: item_rc.top + scale_dpi(3, dpi).max(2),
                        right: item_rc.right,
                        bottom: (item_rc.bottom - scale_dpi(3, dpi).max(2)).max(item_rc.top),
                    };
                    unsafe {
                        FillRect(cd.hdc, &raw const right_line, snap.border);
                    }
                }
                if item_rc.bottom > item_rc.top {
                    let bottom_line = RECT {
                        left: item_rc.left,
                        top: item_rc.bottom - 1,
                        right: item_rc.right,
                        bottom: item_rc.bottom,
                    };
                    unsafe {
                        FillRect(cd.hdc, &raw const bottom_line, snap.border);
                    }
                }
            }

            let mut text_buf = [0u16; 128];
            let mut lvc = LVCOLUMNW {
                mask: LVCF_TEXT,
                pszText: text_buf.as_mut_ptr(),
                cchTextMax: text_buf.len() as i32,
                ..Default::default()
            };
            let got_text = unsafe {
                SendMessageW(
                    hwnd_lv,
                    LVM_GETCOLUMNW,
                    cd.dwItemSpec,
                    (&raw mut lvc) as LPARAM,
                )
            } != 0;
            if got_text {
                let h_font = unsafe { SendMessageW(hwnd_header, WM_GETFONT, 0, 0) } as HFONT;
                let use_font = if h_font != 0 { h_font } else { snap.h_ui_font };
                let old_font = if use_font != 0 {
                    unsafe { SelectObject(cd.hdc, use_font) }
                } else {
                    0
                };
                let pad_x = scale_dpi(6, dpi).max(4);
                let mut text_rc = RECT {
                    left: item_rc.left + pad_x,
                    top: item_rc.top,
                    right: (item_rc.right - pad_x).max(item_rc.left + pad_x),
                    bottom: (item_rc.bottom - 1).max(item_rc.top),
                };
                unsafe {
                    SetBkMode(cd.hdc, TRANSPARENT);
                    SetTextColor(cd.hdc, palette.text_color);
                    DrawTextW(
                        cd.hdc,
                        text_buf.as_ptr(),
                        -1,
                        &raw mut text_rc,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    if old_font != 0 {
                        SelectObject(cd.hdc, old_font);
                    }
                }
            }
            CDRF_SKIPDEFAULT
        }
        _ => CDRF_DODEFAULT,
    }
}

pub(super) unsafe extern "system" fn disabled_static_dark_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, disabled_static_dark_subclass_proc, u_id_subclass);
            return DefSubclassProc(hwnd, msg, w_param, l_param);
        }
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let snap = get_paint_snapshot();
        if !snap.dark_mode || snap.high_contrast || unsafe { IsWindowEnabled(hwnd) } != 0 {
            return None;
        }
        match msg {
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                paint_disabled_static_dark(hwnd, snap);
                Some(0)
            }
            _ => None,
        }
    }));
    match result {
        Ok(Some(res)) => res,
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn paint_disabled_static_dark(hwnd: HWND, snap: PaintThemeSnapshot) {
    let palette = ThemePalette::for_mode(true);
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
    if hdc == 0 {
        return;
    }

    let mut rc = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &raw mut rc) != 0 {
            if snap.tab_bg != 0 {
                FillRect(hdc, &raw const rc, snap.tab_bg);
            }
            let h_font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
            let use_font = if h_font != 0 { h_font } else { snap.h_ui_font };
            let old_font = if use_font != 0 {
                SelectObject(hdc, use_font)
            } else {
                0
            };

            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as DWORD;
            let ui_state = SendMessageW(hwnd, WM_QUERYUISTATE, 0, 0) as usize;
            let mut flags = DT_LEFT | DT_SINGLELINE;
            if (style & SS_CENTERIMAGE) != 0 {
                flags |= DT_VCENTER;
            }
            if (ui_state & UISF_HIDEACCEL) != 0 {
                flags |= DT_HIDEPREFIX;
            }

            let text = get_window_text(hwnd);
            if !text.is_empty() {
                let wide = to_wide(&text);
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, palette.muted_text_color);
                DrawTextW(hdc, wide.as_ptr(), -1, &raw mut rc, flags);
            }

            if old_font != 0 {
                SelectObject(hdc, old_font);
            }
        }
        EndPaint(hwnd, &raw const ps);
    }
}

pub(super) unsafe extern "system" fn disabled_checkbox_dark_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, disabled_checkbox_dark_subclass_proc, u_id_subclass);
            return DefSubclassProc(hwnd, msg, w_param, l_param);
        }
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let snap = get_paint_snapshot();
        if !snap.dark_mode || snap.high_contrast || unsafe { IsWindowEnabled(hwnd) } != 0 {
            return None;
        }
        match msg {
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                paint_disabled_checkbox_dark(hwnd, snap);
                Some(0)
            }
            _ => None,
        }
    }));
    match result {
        Ok(Some(res)) => res,
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn paint_disabled_checkbox_dark(hwnd: HWND, snap: PaintThemeSnapshot) {
    let palette = ThemePalette::for_mode(true);
    let dpi = get_window_dpi(hwnd);
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
    if hdc == 0 {
        return;
    }

    let mut rc = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &raw mut rc) != 0 {
            if snap.tab_bg != 0 {
                FillRect(hdc, &raw const rc, snap.tab_bg);
            }

            let box_sz = scale_dpi(13, dpi).max(12);
            let box_top = rc.top + ((rc.bottom - rc.top - box_sz) / 2).max(0);
            let box_rc = RECT {
                left: rc.left,
                top: box_top,
                right: rc.left + box_sz,
                bottom: box_top + box_sz,
            };
            if snap.readonly_bg != 0 {
                FillRect(hdc, &raw const box_rc, snap.readonly_bg);
            }
            if snap.border != 0 {
                FrameRect(hdc, &raw const box_rc, snap.border);
            }

            let checked = SendMessageW(hwnd, BM_GETCHECK, 0, 0) as usize == BST_CHECKED;
            if checked {
                let pen_w = scale_dpi(2, dpi).max(1);
                let pen = CreatePen(PS_SOLID, pen_w, palette.muted_text_color);
                if pen != 0 {
                    let old_pen = SelectObject(hdc, pen);
                    let x1 = box_rc.left + scale_dpi(3, dpi).max(2);
                    let y1 = box_rc.top + (box_sz / 2);
                    let x2 = box_rc.left + (box_sz * 5 / 12);
                    let y2 = box_rc.bottom - scale_dpi(3, dpi).max(2);
                    let x3 = box_rc.right - scale_dpi(3, dpi).max(2);
                    let y3 = box_rc.top + scale_dpi(3, dpi).max(2);
                    MoveToEx(hdc, x1, y1, null_mut());
                    LineTo(hdc, x2, y2);
                    LineTo(hdc, x3, y3);
                    if old_pen != 0 {
                        SelectObject(hdc, old_pen);
                    }
                    DeleteObject(pen);
                }
            }

            let h_font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HFONT;
            let use_font = if h_font != 0 { h_font } else { snap.h_ui_font };
            let old_font = if use_font != 0 {
                SelectObject(hdc, use_font)
            } else {
                0
            };

            let ui_state = SendMessageW(hwnd, WM_QUERYUISTATE, 0, 0) as usize;
            let mut flags = DT_LEFT | DT_VCENTER | DT_SINGLELINE;
            if (ui_state & UISF_HIDEACCEL) != 0 {
                flags |= DT_HIDEPREFIX;
            }

            let text = get_window_text(hwnd);
            if !text.is_empty() {
                let wide = to_wide(&text);
                let mut text_rc = RECT {
                    left: box_rc.right + scale_dpi(6, dpi).max(4),
                    top: rc.top,
                    right: rc.right,
                    bottom: rc.bottom,
                };
                if text_rc.right > text_rc.left {
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, palette.muted_text_color);
                    DrawTextW(hdc, wide.as_ptr(), -1, &raw mut text_rc, flags);
                }
            }

            if old_font != 0 {
                SelectObject(hdc, old_font);
            }
        }
        EndPaint(hwnd, &raw const ps);
    }
}
