use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};

use crate::app::{ActiveTab, AppState, QuotaState};
use crate::process::{
    WM_APP_CATALOG_UPDATED, WM_APP_PLUGIN_LIST_UPDATED, WM_APP_PLUGIN_OP_DONE,
    WM_APP_QUOTA_UPDATED, current_unix_secs,
};

use super::actions::{
    cancel_status_revert, on_catalog_updated, on_command, on_copy_data, on_drop_files,
    on_quota_updated, save_current_config, start_background_refresh, start_quota_fetch,
    sync_all_controls_from_state,
};
use super::controls::{
    ControlHandles, IDC_MAIN_TAB, IDC_OPEN_BTN, IDC_PLUGIN_LISTVIEW, MIN_CLIENT_H, MIN_CLIENT_W,
    apply_fonts, apply_theme_to_controls, create_controls, layout_controls, set_status_text,
};
use super::ffi::*;
use super::helpers::{ask_confirm_default_no, get_window_dpi, scale_dpi};
use super::main_window_style;
use super::theme::{
    AppIcons, QuotaTone, StatusTone, ThemeBrushes, ThemePalette, apply_window_dwm_attributes,
    classify_quota_tone, create_label_font, create_mono_font, create_ui_font, is_dark_mode,
    is_high_contrast,
};

pub(crate) const IDT_STATUS_REVERT: usize = 1;

#[derive(Default)]
struct UiResources {
    h_ui_font: HFONT,
    h_label_font: HFONT,
    h_mono_font: HFONT,
    icons: AppIcons,
    dark_mode: bool,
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

pub(crate) fn get_theme_brushes_snapshot() -> Option<(bool, HBRUSH, HBRUSH, HBRUSH)> {
    UI_RESOURCES.with(|cell| {
        cell.try_borrow().ok().map(|r| {
            (
                r.dark_mode,
                r.brushes.bg,
                r.brushes.surface,
                r.brushes.readonly_bg,
            )
        })
    })
}

pub(crate) fn destroy_ui_resources() {
    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            unsafe {
                if res.h_ui_font != 0 {
                    DeleteObject(res.h_ui_font);
                    res.h_ui_font = 0;
                }
                if res.h_label_font != 0 {
                    DeleteObject(res.h_label_font);
                    res.h_label_font = 0;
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
        WM_ERASEBKGND => on_erase_bkgnd(hwnd, w_param),
        WM_COPYDATA => on_copy_data(hwnd, l_param),
        WM_CTLCOLORSTATIC => on_ctl_color_static(hwnd, w_param, l_param),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => on_ctl_color_edit(hwnd, msg, w_param, l_param),
        WM_CTLCOLORBTN => on_ctl_color_btn(hwnd, w_param, l_param),
        WM_CONTEXTMENU => {
            on_context_menu(hwnd, w_param, l_param);
            0
        }
        WM_NOTIFY => on_notify(hwnd, l_param),
        WM_COMMAND => {
            on_command(hwnd, w_param);
            0
        }
        WM_TIMER => {
            if w_param == IDT_STATUS_REVERT {
                on_status_revert_timer(hwnd);
            }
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
            refresh_theme(hwnd);
            0
        }
        WM_DROPFILES => {
            on_drop_files(hwnd, w_param);
            0
        }
        WM_CLOSE => {
            let is_plugin_busy = with_state(|s| s.plugin_busy).unwrap_or(false);
            if is_plugin_busy
                && !ask_confirm_default_no(
                    hwnd,
                    "処理中の終了確認",
                    "プラグインの処理を実行中です。\nこのまま終了してもよろしいですか？",
                )
            {
                return 0;
            }
            cancel_status_revert(hwnd);
            save_current_config(hwnd);
            unsafe {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            cancel_status_revert(hwnd);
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
    let high_contrast = is_high_contrast();
    let dark_mode = is_dark_mode(high_contrast);
    let palette = ThemePalette::for_mode(dark_mode);
    apply_window_dwm_attributes(hwnd, dark_mode);

    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let handles = create_controls(hwnd, h_inst);
    let dpi = get_window_dpi(hwnd);
    let h_ui_font = create_ui_font(dpi);
    let h_label_font = create_label_font(dpi);
    let h_mono_font = create_mono_font(dpi);
    apply_fonts(&handles, h_ui_font, h_label_font, h_mono_font);
    apply_theme_to_controls(&handles, high_contrast, dark_mode);

    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.h_ui_font = h_ui_font;
            res.h_label_font = h_label_font;
            res.h_mono_font = h_mono_font;
            res.dark_mode = dark_mode;
            res.brushes.destroy();
            res.brushes = ThemeBrushes::new(&palette);
            res.icons.apply_to_window(hwnd);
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

fn refresh_theme(hwnd: HWND) {
    let high_contrast = is_high_contrast();
    let dark_mode = is_dark_mode(high_contrast);
    let palette = ThemePalette::for_mode(dark_mode);
    apply_window_dwm_attributes(hwnd, dark_mode);

    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.dark_mode = dark_mode;
            res.brushes.destroy();
            res.brushes = ThemeBrushes::new(&palette);
        }
    });

    if let Some(handles) = get_handles_snapshot() {
        apply_theme_to_controls(&handles, high_contrast, dark_mode);
    }

    unsafe {
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        RedrawWindow(
            hwnd,
            null(),
            0,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
    }
}

fn on_erase_bkgnd(hwnd: HWND, w_param: WPARAM) -> LRESULT {
    if is_high_contrast() {
        return unsafe { DefWindowProcW(hwnd, WM_ERASEBKGND, w_param, 0) };
    }
    let bg_brush = UI_RESOURCES.with(|cell| cell.try_borrow().map(|r| r.brushes.bg).unwrap_or(0));
    if bg_brush != 0 {
        let hdc = w_param as HDC;
        let mut rc = RECT::default();
        if unsafe { GetClientRect(hwnd, &raw mut rc) } != 0 {
            unsafe {
                FillRect(hdc, &raw const rc, bg_brush);
            }
            return 1;
        }
    }
    unsafe { DefWindowProcW(hwnd, WM_ERASEBKGND, w_param, 0) }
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

fn on_context_menu(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) {
    let target = w_param as HWND;
    if let Some(handles) = get_handles_snapshot()
        && target != 0
        && target == handles.plugin_listview
    {
        super::plugin_actions::on_plugin_list_context_menu(hwnd, l_param);
    }
}

fn on_notify(hwnd: HWND, l_param: LPARAM) -> LRESULT {
    if l_param == 0 {
        return 0;
    }
    let nmhdr = unsafe { &*(l_param as *const NMHDR) };
    if nmhdr.idFrom == IDC_MAIN_TAB && nmhdr.code == TCN_SELCHANGE {
        super::plugin_actions::on_main_tab_selchange(hwnd);
        return 0;
    }
    if nmhdr.idFrom == IDC_PLUGIN_LISTVIEW {
        match nmhdr.code {
            LVN_ITEMCHANGED => {
                super::plugin_actions::on_plugin_list_notify(hwnd, l_param);
                return 0;
            }
            NM_DBLCLK | NM_RETURN => {
                super::plugin_actions::on_plugin_list_activate(hwnd);
                return 0;
            }
            NM_CUSTOMDRAW => {
                let high_contrast = is_high_contrast();
                let dark_mode = UI_RESOURCES
                    .with(|cell| cell.try_borrow().map(|r| r.dark_mode).unwrap_or(false));
                return super::plugin_actions::on_plugin_list_custom_draw(
                    l_param,
                    dark_mode,
                    high_contrast,
                );
            }
            _ => {}
        }
    }
    0
}

fn on_status_revert_timer(hwnd: HWND) {
    cancel_status_revert(hwnd);
    let updated = with_state_mut(|s| {
        if s.plugin_busy || s.is_refreshing || s.status_tone == StatusTone::Error {
            return None;
        }
        s.restore_persistent_status();
        Some((s.handles, s.status_text.clone()))
    })
    .flatten();
    if let Some((handles, status)) = updated {
        set_status_text(&handles, &status);
        invalidate_ctrl(handles.status_edit);
    }
}

fn on_ctl_color_edit(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if is_high_contrast() {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    let (dark_mode, surface) = UI_RESOURCES.with(|cell| {
        cell.try_borrow()
            .map(|r| (r.dark_mode, r.brushes.surface))
            .unwrap_or((false, 0))
    });
    if surface != 0 {
        let palette = ThemePalette::for_mode(dark_mode);
        let hdc = w_param as HDC;
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.surface_color);
        }
        return surface;
    }
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

fn on_ctl_color_btn(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if is_high_contrast() {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORBTN, w_param, l_param) };
    }
    let ctrl = l_param as HWND;
    let (dark_mode, bg, tab_bg) = UI_RESOURCES.with(|cell| {
        cell.try_borrow()
            .map(|r| (r.dark_mode, r.brushes.bg, r.brushes.tab_bg))
            .unwrap_or((false, 0, 0))
    });
    let palette = ThemePalette::for_mode(dark_mode);
    let in_tab = get_handles_snapshot().is_some_and(|h| h.is_tab_page_static_or_check(ctrl));
    let (brush, bk_color) = if in_tab && tab_bg != 0 {
        (tab_bg, palette.tab_bg_color)
    } else {
        (bg, palette.bg_color)
    };
    if brush != 0 {
        let hdc = w_param as HDC;
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, bk_color);
        }
        return brush;
    }
    unsafe { DefWindowProcW(hwnd, WM_CTLCOLORBTN, w_param, l_param) }
}

fn on_ctl_color_static(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if is_high_contrast() {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) };
    }
    let ctrl = l_param as HWND;
    let hdc = w_param as HDC;

    let (dark_mode, bg, tab_bg, readonly_bg, warn_bg, danger_bg, ok_bg) =
        UI_RESOURCES.with(|cell| {
            cell.try_borrow()
                .map(|r| {
                    (
                        r.dark_mode,
                        r.brushes.bg,
                        r.brushes.tab_bg,
                        r.brushes.readonly_bg,
                        r.brushes.warn_bg,
                        r.brushes.danger_bg,
                        r.brushes.ok_bg,
                    )
                })
                .unwrap_or((false, 0, 0, 0, 0, 0, 0))
        });
    let palette = ThemePalette::for_mode(dark_mode);

    let info = with_state(|s| {
        let quota_tone = classify_quota_tone(
            s.current_quota_min_pct(),
            matches!(s.quota_state, QuotaState::Failed(_)),
        );
        (
            s.handles,
            quota_tone,
            s.preview_tone,
            s.status_tone,
            s.dangerously_skip_permissions,
        )
    });

    let Some((handles, quota_tone, preview_tone, status_tone, skip_perm)) = info else {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) };
    };

    if ctrl == handles.quota_edit {
        match quota_tone {
            QuotaTone::Danger if danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return danger_bg;
            }
            QuotaTone::Warning if warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return warn_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.preview_edit {
        match preview_tone {
            QuotaTone::Danger if danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return danger_bg;
            }
            QuotaTone::Warning if warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return warn_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.status_edit {
        match status_tone {
            StatusTone::Error if danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return danger_bg;
            }
            StatusTone::Warning if warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return warn_bg;
            }
            StatusTone::Success if ok_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.ok_text);
                    SetBkColor(hdc, palette.ok_bg);
                }
                return ok_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.skip_perm_chk && skip_perm && tab_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.danger_text);
            SetBkColor(hdc, palette.tab_bg_color);
        }
        return tab_bg;
    }

    if handles.is_readonly_edit(ctrl) && readonly_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.readonly_bg_color);
        }
        return readonly_bg;
    }

    if handles.is_tab_page_static_or_check(ctrl) && tab_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.tab_bg_color);
        }
        return tab_bg;
    }

    if bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.bg_color);
        }
        return bg;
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
    let new_label_font = create_label_font(new_dpi);
    let new_mono_font = create_mono_font(new_dpi);
    let (active_ui, active_label, active_mono, old_ui, old_label, old_mono) =
        UI_RESOURCES.with(|cell| {
            if let Ok(mut res) = cell.try_borrow_mut() {
                let old_ui = if new_ui_font != 0 {
                    std::mem::replace(&mut res.h_ui_font, new_ui_font)
                } else {
                    0
                };
                let old_label = if new_label_font != 0 {
                    std::mem::replace(&mut res.h_label_font, new_label_font)
                } else {
                    0
                };
                let old_mono = if new_mono_font != 0 {
                    std::mem::replace(&mut res.h_mono_font, new_mono_font)
                } else {
                    0
                };
                (
                    res.h_ui_font,
                    res.h_label_font,
                    res.h_mono_font,
                    old_ui,
                    old_label,
                    old_mono,
                )
            } else {
                unsafe {
                    if new_ui_font != 0 {
                        DeleteObject(new_ui_font);
                    }
                    if new_label_font != 0 {
                        DeleteObject(new_label_font);
                    }
                    if new_mono_font != 0 {
                        DeleteObject(new_mono_font);
                    }
                }
                (0, 0, 0, 0, 0, 0)
            }
        });

    if let Some(handles) = get_handles_snapshot() {
        apply_fonts(&handles, active_ui, active_label, active_mono);
        layout_controls(&handles, client_w, client_h, new_dpi);
    }

    // 全コントロールへ新フォントを適用した後に旧フォントを破棄する
    unsafe {
        if old_ui != 0 {
            DeleteObject(old_ui);
        }
        if old_label != 0 {
            DeleteObject(old_label);
        }
        if old_mono != 0 {
            DeleteObject(old_mono);
        }
    }
}

pub(crate) fn get_handles_snapshot() -> Option<ControlHandles> {
    with_state(|s| s.handles)
}
