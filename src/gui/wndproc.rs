use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};

use crate::app::{ActiveTab, AppState, QuotaState};
use crate::process::{
    WM_APP_CATALOG_UPDATED, WM_APP_PLUGIN_LIST_UPDATED, WM_APP_PLUGIN_OP_DONE,
    WM_APP_QUOTA_UPDATED, current_unix_secs,
};

use super::actions::{
    on_catalog_updated, on_command, on_copy_data, on_drop_files, on_quota_updated,
    save_current_config, start_background_refresh, start_quota_fetch, sync_all_controls_from_state,
};
use super::controls::{
    ControlHandles, IDC_MAIN_TAB, IDC_OPEN_BTN, IDC_PLUGIN_LISTVIEW, MIN_CLIENT_H, MIN_CLIENT_W,
    apply_fonts, create_controls, layout_controls,
};
use super::ffi::*;
use super::helpers::{get_window_dpi, scale_dpi};
use super::main_window_style;
use super::theme::{
    AppIcons, CLR_DANGER_BG, CLR_DANGER_TEXT, CLR_WARN_BG, CLR_WARN_TEXT, QuotaTone, ThemeBrushes,
    classify_quota_tone, create_mono_font, create_ui_font, is_high_contrast,
};

#[derive(Default)]
struct UiResources {
    h_ui_font: HFONT,
    h_mono_font: HFONT,
    icons: AppIcons,
    brushes: ThemeBrushes,
}

thread_local! {
    pub(crate) static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static UI_RESOURCES: RefCell<UiResources> = RefCell::new(UiResources::default());
}

pub(crate) fn set_ui_icons(icons: AppIcons) {
    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.icons.destroy();
            res.icons = icons;
        }
    });
}

pub(crate) fn destroy_ui_resources() {
    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            unsafe {
                if res.h_ui_font != 0 {
                    DeleteObject(res.h_ui_font);
                    res.h_ui_font = 0;
                }
                if res.h_mono_font != 0 {
                    DeleteObject(res.h_mono_font);
                    res.h_mono_font = 0;
                }
            }
            res.brushes.destroy();
            res.icons.destroy();
        }
    });
}

pub(super) fn invalidate_ctrl(hwnd: HWND) {
    if hwnd != 0 {
        unsafe {
            InvalidateRect(hwnd, null(), 1);
        }
    }
}

pub(crate) fn with_state<R>(f: impl FnOnce(&AppState) -> R) -> Option<R> {
    APP_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|guard| guard.as_ref().map(f))
    })
}

pub(crate) fn with_state_mut<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    APP_STATE.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut guard| guard.as_mut().map(f))
    })
}

pub(crate) unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let result = catch_unwind(AssertUnwindSafe(|| {
        handle_message(hwnd, msg, w_param, l_param)
    }));
    match result {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn handle_message(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            on_create(hwnd);
            0
        }
        DM_GETDEFID => {
            if with_state(|s| s.active_tab) == Some(ActiveTab::Plugins) {
                0
            } else {
                (DC_HASDEFID << 16) | (IDC_OPEN_BTN as LRESULT)
            }
        }
        WM_GETMINMAXINFO => {
            on_get_minmax_info(hwnd, l_param);
            0
        }
        WM_SIZE => {
            on_size(hwnd, w_param, l_param);
            0
        }
        WM_COPYDATA => on_copy_data(hwnd, l_param),
        WM_CTLCOLORSTATIC => on_ctl_color_static(hwnd, w_param, l_param),
        WM_NOTIFY => {
            if l_param != 0 {
                let nmhdr = unsafe { &*(l_param as *const NMHDR) };
                if nmhdr.idFrom == IDC_MAIN_TAB && nmhdr.code == TCN_SELCHANGE {
                    super::plugin_actions::on_main_tab_selchange(hwnd);
                } else if nmhdr.idFrom == IDC_PLUGIN_LISTVIEW && nmhdr.code == LVN_ITEMCHANGED {
                    super::plugin_actions::on_plugin_list_notify(hwnd, l_param);
                }
            }
            0
        }
        WM_COMMAND => {
            on_command(hwnd, w_param);
            0
        }
        WM_APP_CATALOG_UPDATED => {
            on_catalog_updated(w_param != 0);
            0
        }
        WM_APP_QUOTA_UPDATED => {
            on_quota_updated();
            0
        }
        WM_APP_PLUGIN_LIST_UPDATED => {
            super::plugin_actions::on_plugin_list_updated(hwnd);
            0
        }
        WM_APP_PLUGIN_OP_DONE => {
            super::plugin_actions::on_plugin_op_done(hwnd);
            0
        }
        WM_DPICHANGED => {
            on_dpi_changed(hwnd, w_param, l_param);
            0
        }
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            unsafe {
                RedrawWindow(
                    hwnd,
                    null(),
                    0,
                    RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
                );
            }
            0
        }
        WM_DROPFILES => {
            on_drop_files(hwnd, w_param);
            0
        }
        WM_CLOSE => {
            save_current_config();
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            destroy_ui_resources();
            unsafe {
                PostQuitMessage(0);
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn on_create(hwnd: HWND) {
    unsafe {
        DragAcceptFiles(hwnd, 1);
    }
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let handles = create_controls(hwnd, h_inst);
    let dpi = get_window_dpi(hwnd);
    let h_ui_font = create_ui_font(dpi);
    let h_mono_font = create_mono_font(dpi);
    apply_fonts(&handles, h_ui_font, h_mono_font);

    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.h_ui_font = h_ui_font;
            res.h_mono_font = h_mono_font;
            res.brushes = ThemeBrushes::new();
        }
    });

    let mut rc = RECT::default();
    let (client_w, client_h) = if unsafe { GetClientRect(hwnd, &raw mut rc) } != 0
        && rc.right > rc.left
        && rc.bottom > rc.top
    {
        (rc.right - rc.left, rc.bottom - rc.top)
    } else {
        (
            scale_dpi(super::controls::DEFAULT_CLIENT_W, dpi),
            scale_dpi(super::controls::DEFAULT_CLIENT_H, dpi),
        )
    };
    layout_controls(&handles, client_w, client_h, dpi);

    let need_refresh = with_state_mut(|s| {
        s.hwnd_main = hwnd;
        s.handles = handles;
        s.catalog.is_expired(current_unix_secs())
    })
    .unwrap_or(false);

    sync_all_controls_from_state();

    if need_refresh {
        start_background_refresh(hwnd);
    }
    start_quota_fetch(hwnd, false);
}

fn on_get_minmax_info(hwnd: HWND, l_param: LPARAM) {
    if l_param == 0 {
        return;
    }
    let dpi = get_window_dpi(hwnd);
    let mut min_rect = RECT {
        left: 0,
        top: 0,
        right: scale_dpi(MIN_CLIENT_W, dpi),
        bottom: scale_dpi(MIN_CLIENT_H, dpi),
    };
    unsafe {
        AdjustWindowRectExForDpi(&raw mut min_rect, main_window_style(), 1, 0, dpi);
        let mmi = &mut *(l_param as *mut MINMAXINFO);
        mmi.ptMinTrackSize.x = min_rect.right - min_rect.left;
        mmi.ptMinTrackSize.y = min_rect.bottom - min_rect.top;
    }
}

fn on_size(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) {
    if w_param == SIZE_MINIMIZED {
        return;
    }
    let client_w = (l_param & 0xFFFF) as i16 as i32;
    let client_h = ((l_param >> 16) & 0xFFFF) as i16 as i32;
    if client_w > 0
        && client_h > 0
        && let Some(handles) = get_handles_snapshot()
    {
        layout_controls(&handles, client_w, client_h, get_window_dpi(hwnd));
    }
}

fn on_ctl_color_static(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if is_high_contrast() {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) };
    }
    let ctrl = l_param as HWND;
    let hdc = w_param as HDC;

    let (warn_bg, danger_bg) = UI_RESOURCES.with(|cell| {
        cell.try_borrow()
            .map(|r| (r.brushes.warn_bg, r.brushes.danger_bg))
            .unwrap_or((0, 0))
    });

    let info = with_state(|s| {
        let quota_tone = classify_quota_tone(
            s.current_quota_min_pct(),
            matches!(s.quota_state, QuotaState::Failed(_)),
        );
        (
            s.handles,
            quota_tone,
            s.preview_has_error,
            s.status_is_warn,
            s.dangerously_skip_permissions,
        )
    });

    let Some((handles, quota_tone, preview_err, status_warn, skip_perm)) = info else {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) };
    };

    if ctrl == handles.quota_edit {
        match quota_tone {
            QuotaTone::Danger if danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, CLR_DANGER_TEXT);
                    SetBkColor(hdc, CLR_DANGER_BG);
                }
                return danger_bg;
            }
            QuotaTone::Warning if warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, CLR_WARN_TEXT);
                    SetBkColor(hdc, CLR_WARN_BG);
                }
                return warn_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.preview_edit && preview_err && danger_bg != 0 {
        unsafe {
            SetTextColor(hdc, CLR_DANGER_TEXT);
            SetBkColor(hdc, CLR_DANGER_BG);
        }
        return danger_bg;
    } else if ctrl == handles.status_edit && status_warn && warn_bg != 0 {
        unsafe {
            SetTextColor(hdc, CLR_WARN_TEXT);
            SetBkColor(hdc, CLR_WARN_BG);
        }
        return warn_bg;
    } else if ctrl == handles.skip_perm_chk && skip_perm {
        unsafe {
            SetTextColor(hdc, CLR_DANGER_TEXT);
            SetBkMode(hdc, TRANSPARENT);
            return GetSysColorBrush(COLOR_BTNFACE);
        }
    }

    unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) }
}

fn on_dpi_changed(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) {
    if l_param == 0 {
        return;
    }
    let raw_dpi = (w_param & 0xFFFF) as u32;
    let new_dpi = if raw_dpi == 0 { 96 } else { raw_dpi };
    let new_rect = unsafe { *(l_param as *const RECT) };
    unsafe {
        MoveWindow(
            hwnd,
            new_rect.left,
            new_rect.top,
            new_rect.right - new_rect.left,
            new_rect.bottom - new_rect.top,
            1,
        );
    }

    let mut client_rect = RECT::default();
    let (client_w, client_h) = if unsafe { GetClientRect(hwnd, &raw mut client_rect) } != 0
        && client_rect.right > client_rect.left
        && client_rect.bottom > client_rect.top
    {
        (
            client_rect.right - client_rect.left,
            client_rect.bottom - client_rect.top,
        )
    } else {
        (
            scale_dpi(super::controls::DEFAULT_CLIENT_W, new_dpi),
            scale_dpi(super::controls::DEFAULT_CLIENT_H, new_dpi),
        )
    };

    let new_ui_font = create_ui_font(new_dpi);
    let new_mono_font = create_mono_font(new_dpi);
    let (active_ui_font, active_mono_font, old_ui_font, old_mono_font) =
        UI_RESOURCES.with(|cell| {
            if let Ok(mut res) = cell.try_borrow_mut() {
                let old_ui = if new_ui_font != 0 {
                    std::mem::replace(&mut res.h_ui_font, new_ui_font)
                } else {
                    0
                };
                let old_mono = if new_mono_font != 0 {
                    std::mem::replace(&mut res.h_mono_font, new_mono_font)
                } else {
                    0
                };
                (res.h_ui_font, res.h_mono_font, old_ui, old_mono)
            } else {
                unsafe {
                    if new_ui_font != 0 {
                        DeleteObject(new_ui_font);
                    }
                    if new_mono_font != 0 {
                        DeleteObject(new_mono_font);
                    }
                }
                (0, 0, 0, 0)
            }
        });

    if let Some(handles) = get_handles_snapshot() {
        apply_fonts(&handles, active_ui_font, active_mono_font);
        layout_controls(&handles, client_w, client_h, new_dpi);
    }

    // 全コントロールへ新フォントを適用した後に旧フォントを破棄する
    unsafe {
        if old_ui_font != 0 {
            DeleteObject(old_ui_font);
        }
        if old_mono_font != 0 {
            DeleteObject(old_mono_font);
        }
    }
}

pub(crate) fn get_handles_snapshot() -> Option<ControlHandles> {
    with_state(|s| s.handles)
}
