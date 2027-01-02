use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};

use super::super::ffi::*;
use super::super::helpers::{get_window_dpi, scale_dpi};
use super::super::theme::ThemePalette;
use super::super::wndproc::{PaintThemeSnapshot, get_paint_snapshot};

pub(super) const TAB_DARK_SUBCLASS_ID: usize = 1;

pub(super) unsafe extern "system" fn tab_dark_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, tab_dark_subclass_proc, u_id_subclass);
            return DefSubclassProc(hwnd, msg, w_param, l_param);
        }
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let snap = get_paint_snapshot();
        if snap.high_contrast || !snap.dark_mode {
            return None;
        }
        match msg {
            WM_SETFOCUS | WM_KILLFOCUS => {
                unsafe {
                    InvalidateRect(hwnd, null(), 0);
                }
                None
            }
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                paint_dark_tab_control(hwnd, snap);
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

fn paint_dark_tab_control(hwnd: HWND, snap: PaintThemeSnapshot) {
    let palette = ThemePalette::for_mode(true);
    let dpi = get_window_dpi(hwnd);
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
    if hdc == 0 {
        return;
    }

    let mut client_rc = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &raw mut client_rc) == 0 {
            EndPaint(hwnd, &raw const ps);
            return;
        }
        if snap.bg != 0 {
            FillRect(hdc, &raw const client_rc, snap.bg);
        }

        let mut page_rc = client_rc;
        SendMessageW(hwnd, TCM_ADJUSTRECT, 0, (&raw mut page_rc) as LPARAM);
        page_rc.left = (page_rc.left - 2).max(client_rc.left);
        page_rc.top = (page_rc.top - 2).max(client_rc.top);
        page_rc.right = (page_rc.right + 2).min(client_rc.right);
        page_rc.bottom = (page_rc.bottom + 2).min(client_rc.bottom);

        let border_pen = CreatePen(PS_SOLID, 1, palette.border_color);
        let accent_pen = CreatePen(PS_SOLID, scale_dpi(2, dpi).max(2), palette.accent_color);
        let old_pen = if border_pen != 0 {
            SelectObject(hdc, border_pen)
        } else {
            0
        };
        let old_brush = if snap.tab_bg != 0 {
            SelectObject(hdc, snap.tab_bg)
        } else {
            0
        };
        let old_font = if snap.h_ui_font != 0 {
            SelectObject(hdc, snap.h_ui_font)
        } else {
            0
        };

        if snap.tab_bg != 0 {
            Rectangle(
                hdc,
                page_rc.left,
                page_rc.top,
                page_rc.right,
                page_rc.bottom,
            );
        }

        let count = SendMessageW(hwnd, TCM_GETITEMCOUNT, 0, 0).max(0) as usize;
        let cur_sel = SendMessageW(hwnd, TCM_GETCURSEL, 0, 0);
        SetBkMode(hdc, TRANSPARENT);

        for i in 0..count {
            let mut item_rc = RECT::default();
            if SendMessageW(hwnd, TCM_GETITEMRECT, i, (&raw mut item_rc) as LPARAM) == 0 {
                continue;
            }
            let is_sel = cur_sel == i as LRESULT;
            let mut draw_rc = item_rc;
            if is_sel {
                draw_rc.bottom = page_rc.top + 1;
                if snap.tab_bg != 0 {
                    FillRect(hdc, &raw const draw_rc, snap.tab_bg);
                }
                if border_pen != 0 {
                    SelectObject(hdc, border_pen);
                    MoveToEx(hdc, draw_rc.left, draw_rc.bottom, null_mut());
                    LineTo(hdc, draw_rc.left, draw_rc.top);
                    MoveToEx(hdc, draw_rc.right - 1, draw_rc.top, null_mut());
                    LineTo(hdc, draw_rc.right - 1, draw_rc.bottom);
                }
                if accent_pen != 0 {
                    SelectObject(hdc, accent_pen);
                    let accent_y = draw_rc.top + 1;
                    MoveToEx(hdc, draw_rc.left + 1, accent_y, null_mut());
                    LineTo(hdc, draw_rc.right - 1, accent_y);
                }
                SetTextColor(hdc, palette.text_color);
            } else {
                draw_rc.bottom = draw_rc.bottom.min(page_rc.top);
                if snap.bg != 0 {
                    FillRect(hdc, &raw const draw_rc, snap.bg);
                }
                if border_pen != 0 {
                    SelectObject(hdc, border_pen);
                    MoveToEx(hdc, draw_rc.left, draw_rc.bottom, null_mut());
                    LineTo(hdc, draw_rc.left, draw_rc.top);
                    LineTo(hdc, draw_rc.right - 1, draw_rc.top);
                    LineTo(hdc, draw_rc.right - 1, draw_rc.bottom);
                }
                SetTextColor(hdc, palette.muted_text_color);
            }

            let mut text_buf = [0u16; 64];
            let mut tci = TCITEMW {
                mask: TCIF_TEXT,
                pszText: text_buf.as_mut_ptr(),
                cchTextMax: text_buf.len() as i32,
                ..Default::default()
            };
            if SendMessageW(hwnd, TCM_GETITEMW, i, (&raw mut tci) as LPARAM) != 0 {
                let mut text_rc = item_rc;
                DrawTextW(
                    hdc,
                    text_buf.as_ptr(),
                    -1,
                    &raw mut text_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            if is_sel && GetFocus() == hwnd {
                let pad_x = scale_dpi(3, dpi).max(2);
                let pad_top = scale_dpi(4, dpi).max(3);
                let pad_bottom = scale_dpi(3, dpi).max(2);
                let focus_rc = RECT {
                    left: draw_rc.left + pad_x,
                    top: draw_rc.top + pad_top,
                    right: draw_rc.right - pad_x,
                    bottom: draw_rc.bottom - pad_bottom,
                };
                if focus_rc.right > focus_rc.left && focus_rc.bottom > focus_rc.top {
                    SetBkColor(hdc, palette.tab_bg_color);
                    SetTextColor(hdc, palette.text_color);
                    DrawFocusRect(hdc, &raw const focus_rc);
                }
            }
        }

        if old_font != 0 {
            SelectObject(hdc, old_font);
        }
        if old_brush != 0 {
            SelectObject(hdc, old_brush);
        }
        if old_pen != 0 {
            SelectObject(hdc, old_pen);
        }
        if border_pen != 0 {
            DeleteObject(border_pen);
        }
        if accent_pen != 0 {
            DeleteObject(accent_pen);
        }
        EndPaint(hwnd, &raw const ps);
    }
}
