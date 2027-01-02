use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};

use crate::app::{ActiveTab, AppState, QuotaState};
use crate::process::{
    WM_APP_CATALOG_UPDATED, WM_APP_MAINTENANCE_OP_DONE, WM_APP_PLUGIN_LIST_UPDATED,
    WM_APP_PLUGIN_OP_DONE, WM_APP_QUOTA_UPDATED, current_unix_secs,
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
use super::helpers::{ask_confirm_default_no, from_wide_ptr, get_window_dpi, scale_dpi};
use super::main_window_style;
use super::theme::{
    AppIcons, QuotaTone, StatusTone, ThemeBrushes, ThemePalette, apply_window_dwm_attributes,
    classify_quota_tone, create_label_font, create_mono_font, create_ui_font,
    extract_app_icons_for_dpi, is_dark_mode, is_high_contrast,
};

pub(crate) const IDT_STATUS_REVERT: usize = 1;
pub(crate) const WM_APP_FLUSH_PENDING_DIALOGS: u32 = WM_APP + 6;

#[derive(Clone, Copy, Default)]
pub(crate) struct PaintThemeSnapshot {
    pub dark_mode: bool,
    pub high_contrast: bool,
    pub bg: HBRUSH,
    pub tab_bg: HBRUSH,
    pub surface: HBRUSH,
    pub readonly_bg: HBRUSH,
    pub border: HBRUSH,
    pub warn_bg: HBRUSH,
    pub danger_bg: HBRUSH,
    pub ok_bg: HBRUSH,
    pub h_ui_font: HFONT,
    pub handles: ControlHandles,
    pub quota_tone: QuotaTone,
    pub preview_tone: QuotaTone,
    pub status_tone: StatusTone,
    pub skip_perm: bool,
}

#[derive(Default)]
struct UiResources {
    h_ui_font: HFONT,
    h_label_font: HFONT,
    h_mono_font: HFONT,
    icons: AppIcons,
    dark_mode: bool,
    high_contrast: bool,
    brushes: ThemeBrushes,
}

thread_local! {
    pub(crate) static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
    static UI_RESOURCES: RefCell<UiResources> = RefCell::new(UiResources::default());
    static PAINT_SNAPSHOT: Cell<PaintThemeSnapshot> = Cell::new(PaintThemeSnapshot::default());
}

pub(crate) fn get_paint_snapshot() -> PaintThemeSnapshot {
    PAINT_SNAPSHOT.with(Cell::get)
}

fn sync_paint_snapshot_from_state(s: &AppState) {
    let mut snap = PAINT_SNAPSHOT.with(Cell::get);
    snap.handles = s.handles;
    snap.quota_tone = classify_quota_tone(
        s.current_quota_min_pct(),
        matches!(s.quota_state, QuotaState::Failed(_)),
    );
    snap.preview_tone = s.preview_tone;
    snap.status_tone = s.status_tone;
    snap.skip_perm = s.dangerously_skip_permissions;
    PAINT_SNAPSHOT.with(|c| c.set(snap));
}

fn sync_paint_snapshot_resources(
    dark_mode: bool,
    high_contrast: bool,
    brushes: &ThemeBrushes,
    h_ui_font: HFONT,
) {
    let mut snap = PAINT_SNAPSHOT.with(Cell::get);
    snap.dark_mode = dark_mode;
    snap.high_contrast = high_contrast;
    snap.bg = brushes.bg;
    snap.tab_bg = brushes.tab_bg;
    snap.surface = brushes.surface;
    snap.readonly_bg = brushes.readonly_bg;
    snap.border = brushes.border;
    snap.warn_bg = brushes.warn_bg;
    snap.danger_bg = brushes.danger_bg;
    snap.ok_bg = brushes.ok_bg;
    snap.h_ui_font = h_ui_font;
    PAINT_SNAPSHOT.with(|c| c.set(snap));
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
    PAINT_SNAPSHOT.with(|c| c.set(PaintThemeSnapshot::default()));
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
        cell.try_borrow_mut().ok().and_then(|mut guard| {
            guard.as_mut().map(|s| {
                let result = f(s);
                sync_paint_snapshot_from_state(s);
                result
            })
        })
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
            if with_state(|s| s.active_tab) == Some(ActiveTab::Launch) {
                (DC_HASDEFID << 16) | (IDC_OPEN_BTN as LRESULT)
            } else {
                0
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
        WM_APP_MAINTENANCE_OP_DONE => {
            super::maintenance_actions::on_maintenance_op_done(hwnd);
            0
        }
        WM_APP_FLUSH_PENDING_DIALOGS => {
            super::plugin_actions::flush_one_pending_dialog(hwnd);
            0
        }
        WM_DPICHANGED => {
            on_dpi_changed(hwnd, w_param, l_param);
            0
        }
        WM_SYSCOLORCHANGE => {
            refresh_theme(hwnd);
            0
        }
        WM_SETTINGCHANGE => {
            if should_refresh_theme_on_setting_change(w_param, l_param) {
                refresh_theme(hwnd);
            }
            0
        }
        WM_DROPFILES => {
            on_drop_files(hwnd, w_param);
            0
        }
        WM_CLOSE => {
            if with_state(|s| s.modal_open).unwrap_or(false)
                || unsafe { IsWindowEnabled(hwnd) } == 0
            {
                let popup = unsafe { GetLastActivePopup(hwnd) };
                if popup != 0 && popup != hwnd {
                    unsafe {
                        SetForegroundWindow(popup);
                    }
                }
                return 0;
            }
            let busy_msg = with_state(|s| match (s.plugin_op_busy, s.maintenance_busy) {
                (true, true) => Some(
                    "プラグインおよび管理処理を実行中です。\nこのまま終了してもよろしいですか？",
                ),
                (true, false) => {
                    Some("プラグインの処理を実行中です。\nこのまま終了してもよろしいですか？")
                }
                (false, true) => Some("管理処理を実行中です。\nこのまま終了してもよろしいですか？"),
                (false, false) => None,
            })
            .flatten();
            if let Some(msg) = busy_msg
                && !ask_confirm_default_no(hwnd, "処理中の終了確認", msg)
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
            unsafe {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, 0);
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, 0);
            }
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

    let new_brushes = ThemeBrushes::new(&palette);
    sync_paint_snapshot_resources(dark_mode, high_contrast, &new_brushes, h_ui_font);

    let new_icons = extract_app_icons_for_dpi(dpi);
    new_icons.apply_to_window(hwnd);

    UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.h_ui_font = h_ui_font;
            res.h_label_font = h_label_font;
            res.h_mono_font = h_mono_font;
            res.dark_mode = dark_mode;
            res.high_contrast = high_contrast;
            let mut old_brushes = std::mem::replace(&mut res.brushes, new_brushes);
            old_brushes.destroy();
            res.icons.destroy();
            res.icons = new_icons;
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

pub(super) fn should_refresh_theme_on_setting_change(w_param: WPARAM, l_param: LPARAM) -> bool {
    if w_param == SPI_SETHIGHCONTRAST as usize || l_param == 0 {
        return true;
    }
    let section = unsafe { from_wide_ptr(l_param as *const u16) };
    section.eq_ignore_ascii_case("ImmersiveColorSet")
        || section.eq_ignore_ascii_case("WindowsThemeElement")
        || section.eq_ignore_ascii_case("HighContrast")
        || section.eq_ignore_ascii_case("Policy")
}

pub(super) fn refresh_theme(hwnd: HWND) {
    let high_contrast = is_high_contrast();
    let dark_mode = is_dark_mode(high_contrast);
    let palette = ThemePalette::for_mode(dark_mode);
    apply_window_dwm_attributes(hwnd, dark_mode);

    let new_brushes = ThemeBrushes::new(&palette);
    let h_ui_font = UI_RESOURCES.with(|cell| cell.try_borrow().map(|r| r.h_ui_font).unwrap_or(0));
    sync_paint_snapshot_resources(dark_mode, high_contrast, &new_brushes, h_ui_font);

    let mut old_brushes = UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            res.dark_mode = dark_mode;
            res.high_contrast = high_contrast;
            std::mem::replace(&mut res.brushes, new_brushes)
        } else {
            new_brushes
        }
    });
    old_brushes.destroy();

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
    let snap = get_paint_snapshot();
    if snap.high_contrast {
        return unsafe { DefWindowProcW(hwnd, WM_ERASEBKGND, w_param, 0) };
    }
    if snap.bg != 0 {
        let hdc = w_param as HDC;
        let mut rc = RECT::default();
        if unsafe { GetClientRect(hwnd, &raw mut rc) } != 0 {
            unsafe {
                FillRect(hdc, &raw const rc, snap.bg);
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
    }
    let mut min_w = min_rect.right - min_rect.left;
    let mut min_h = min_rect.bottom - min_rect.top;
    let h_mon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    if h_mon != 0 {
        let mut mi = MONITORINFO::default();
        if unsafe { GetMonitorInfoW(h_mon, &raw mut mi) } != 0 {
            let floor = scale_dpi(320, dpi);
            let work_w = (mi.rcWork.right - mi.rcWork.left).max(floor);
            let work_h = (mi.rcWork.bottom - mi.rcWork.top).max(floor);
            min_w = min_w.min(work_w);
            min_h = min_h.min(work_h);
        }
    }
    unsafe {
        let mmi = &mut *(l_param as *mut MINMAXINFO);
        mmi.ptMinTrackSize.x = min_w;
        mmi.ptMinTrackSize.y = min_h;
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
            NM_DBLCLK => {
                let act = unsafe { &*(l_param as *const NMITEMACTIVATE) };
                if act.iItem >= 0 {
                    super::plugin_actions::on_plugin_list_activate(hwnd);
                }
                return 0;
            }
            NM_RETURN => {
                super::plugin_actions::on_plugin_list_activate(hwnd);
                return 0;
            }
            NM_CUSTOMDRAW => {
                let snap = get_paint_snapshot();
                return super::plugin_actions::on_plugin_list_custom_draw(
                    l_param,
                    snap.dark_mode,
                    snap.high_contrast,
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
        if s.is_any_operation_busy()
            || s.plugin_list_loading
            || s.is_refreshing
            || s.status_tone == StatusTone::Error
        {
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
    let snap = get_paint_snapshot();
    if snap.high_contrast {
        return unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) };
    }
    if snap.surface != 0 {
        let palette = ThemePalette::for_mode(snap.dark_mode);
        let hdc = w_param as HDC;
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.surface_color);
        }
        return snap.surface;
    }
    unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
}

fn on_ctl_color_btn(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    let snap = get_paint_snapshot();
    if snap.high_contrast {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORBTN, w_param, l_param) };
    }
    let ctrl = l_param as HWND;
    let palette = ThemePalette::for_mode(snap.dark_mode);
    let in_tab = snap.handles.is_tab_page_static_or_check(ctrl);
    let (brush, bk_color) = if in_tab && snap.tab_bg != 0 {
        (snap.tab_bg, palette.tab_bg_color)
    } else {
        (snap.bg, palette.bg_color)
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
    let snap = get_paint_snapshot();
    if snap.high_contrast {
        return unsafe { DefWindowProcW(hwnd, WM_CTLCOLORSTATIC, w_param, l_param) };
    }
    let ctrl = l_param as HWND;
    let hdc = w_param as HDC;
    let palette = ThemePalette::for_mode(snap.dark_mode);
    let handles = snap.handles;

    if ctrl == handles.quota_edit {
        match snap.quota_tone {
            QuotaTone::Danger if snap.danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return snap.danger_bg;
            }
            QuotaTone::Warning if snap.warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return snap.warn_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.preview_edit {
        match snap.preview_tone {
            QuotaTone::Danger if snap.danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return snap.danger_bg;
            }
            QuotaTone::Warning if snap.warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return snap.warn_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.status_edit {
        match snap.status_tone {
            StatusTone::Error if snap.danger_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.danger_text);
                    SetBkColor(hdc, palette.danger_bg);
                }
                return snap.danger_bg;
            }
            StatusTone::Warning if snap.warn_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.warn_text);
                    SetBkColor(hdc, palette.warn_bg);
                }
                return snap.warn_bg;
            }
            StatusTone::Success if snap.ok_bg != 0 => {
                unsafe {
                    SetTextColor(hdc, palette.ok_text);
                    SetBkColor(hdc, palette.ok_bg);
                }
                return snap.ok_bg;
            }
            _ => {}
        }
    } else if ctrl == handles.skip_perm_chk && snap.skip_perm && snap.tab_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.danger_text);
            SetBkColor(hdc, palette.tab_bg_color);
        }
        return snap.tab_bg;
    }

    if ctrl == handles.remote_proj_edit
        && unsafe { IsWindowEnabled(ctrl) } == 0
        && snap.readonly_bg != 0
    {
        unsafe {
            SetTextColor(hdc, palette.muted_text_color);
            SetBkColor(hdc, palette.readonly_bg_color);
        }
        return snap.readonly_bg;
    }

    if handles.is_readonly_edit(ctrl) && snap.readonly_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.readonly_bg_color);
        }
        return snap.readonly_bg;
    }

    if handles.is_tab_page_static_or_check(ctrl) && snap.tab_bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.tab_bg_color);
        }
        return snap.tab_bg;
    }

    if snap.bg != 0 {
        unsafe {
            SetTextColor(hdc, palette.text_color);
            SetBkColor(hdc, palette.bg_color);
        }
        return snap.bg;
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

    if active_ui != 0 {
        let mut snap = get_paint_snapshot();
        snap.h_ui_font = active_ui;
        PAINT_SNAPSHOT.with(|c| c.set(snap));
    }

    let new_icons = extract_app_icons_for_dpi(new_dpi);
    new_icons.apply_to_window(hwnd);
    set_ui_icons(new_icons);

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
