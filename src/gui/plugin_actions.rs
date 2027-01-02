use std::cell::Cell;
use std::path::Path;
use std::ptr::null;

use crate::app::{ActiveTab, PendingDialog};
use crate::plugin::validate::{detect_dropped_plugin_dir, validate_plugin_name};
use crate::plugin::{PluginInfo, PluginListState, PluginOpKind};
use crate::process::{
    spawn_plugin_list_fetch, spawn_plugin_operation, take_latest_plugin_list_result,
    take_latest_plugin_op_result, truncate_first_line,
};

use super::actions::{cancel_status_revert, schedule_status_revert};
use super::controls::{
    ControlHandles, IDC_PLUGIN_DISABLE, IDC_PLUGIN_ENABLE, IDC_PLUGIN_IMPORT, IDC_PLUGIN_INSTALL,
    IDC_PLUGIN_OPEN_DIR, IDC_PLUGIN_REFRESH, IDC_PLUGIN_UNINSTALL, IDC_PLUGIN_VALIDATE,
    show_tab_controls,
};
use super::ffi::*;
use super::helpers::{
    ask_confirm_default_no, get_window_dpi, scale_dpi, set_window_text, show_error_dialog, to_wide,
};
use super::plugin_dialogs::{
    show_import_plugin_dialog, show_install_plugin_dialog, show_validate_result_dialog,
};
use super::theme::{StatusTone, ThemePalette};
use super::uia_notify::announce_uia;
use super::wndproc::{
    get_handles_snapshot, get_paint_snapshot, invalidate_ctrl, with_state, with_state_mut,
};

thread_local! {
    static REPOPULATING_PLUGIN_LIST: Cell<bool> = const { Cell::new(false) };
}

struct RepopulatingGuard;

impl RepopulatingGuard {
    fn enter() -> Self {
        REPOPULATING_PLUGIN_LIST.with(|c| c.set(true));
        Self
    }
}

impl Drop for RepopulatingGuard {
    fn drop(&mut self) {
        REPOPULATING_PLUGIN_LIST.with(|c| c.set(false));
    }
}

fn is_repopulating_plugin_list() -> bool {
    REPOPULATING_PLUGIN_LIST.with(Cell::get)
}

pub(super) fn switch_active_tab(hwnd: HWND, next_tab: ActiveTab, move_focus: bool) {
    let prep = with_state_mut(|s| {
        let changed = s.active_tab != next_tab;
        s.active_tab = next_tab;
        if changed && !s.is_any_operation_busy() && !s.plugin_list_loading && !s.is_refreshing {
            s.restore_persistent_status();
        }
        let need_lazy_load = next_tab == ActiveTab::Plugins && !s.plugin_loaded_once;
        let has_sel = s.selected_plugin().is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        (
            s.handles,
            changed,
            need_lazy_load,
            s.is_plugin_busy(),
            s.maintenance_busy,
            has_sel,
            enabled,
            s.plugin_detail_text.clone(),
            s.maintenance_output_text.clone(),
            s.status_text.clone(),
        )
    });

    let Some((
        handles,
        changed,
        need_lazy_load,
        plugin_busy,
        maint_busy,
        has_sel,
        enabled,
        detail_text,
        maint_output_text,
        status_text,
    )) = prep
    else {
        return;
    };

    show_tab_controls(&handles, next_tab);
    if hwnd != 0 {
        unsafe {
            RedrawWindow(
                hwnd,
                null(),
                0,
                RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }
    if changed {
        set_window_text(handles.status_edit, &status_text);
        invalidate_ctrl(handles.status_edit);
    }
    match next_tab {
        ActiveTab::Launch => {}
        ActiveTab::Plugins => {
            set_window_text(handles.plugin_detail_edit, &detail_text);
            sync_plugin_buttons_and_focus(&handles, plugin_busy, has_sel, enabled);
        }
        ActiveTab::Maintenance => {
            set_window_text(handles.maint_output_edit, &maint_output_text);
            super::maintenance_actions::sync_maintenance_buttons_and_focus(&handles, maint_busy);
        }
    }

    if move_focus {
        let focus_target = match next_tab {
            ActiveTab::Launch => handles.ws_combo,
            ActiveTab::Plugins => handles.plugin_listview,
            ActiveTab::Maintenance => {
                if maint_busy {
                    handles.maint_output_edit
                } else {
                    handles.maint_update_btn
                }
            }
        };
        if focus_target != 0 {
            unsafe {
                SetFocus(focus_target);
            }
        }
    }

    if changed {
        announce_uia(hwnd, next_tab.label_ja());
    }

    if need_lazy_load {
        start_plugin_list_fetch(hwnd, false);
    }
}

pub(super) fn on_main_tab_selchange(hwnd: HWND) {
    let Some(handles) = get_handles_snapshot() else {
        return;
    };
    if handles.tab_ctrl == 0 {
        return;
    }
    let idx = unsafe { SendMessageW(handles.tab_ctrl, TCM_GETCURSEL, 0, 0) };
    let next_tab = if idx >= 0 {
        ActiveTab::from_tab_index(idx as usize)
    } else {
        ActiveTab::Launch
    };
    switch_active_tab(hwnd, next_tab, false);
}

pub(super) fn sync_plugin_buttons_and_focus(
    handles: &ControlHandles,
    busy: bool,
    has_sel: bool,
    enabled: Option<bool>,
) {
    let is_enabled = enabled == Some(true);
    let is_disabled = enabled == Some(false);
    let rules = [
        (handles.plugin_enable_btn, !busy && has_sel && is_disabled),
        (handles.plugin_disable_btn, !busy && has_sel && is_enabled),
        (handles.plugin_validate_btn, !busy && has_sel),
        (handles.plugin_open_dir_btn, !busy && has_sel),
        (handles.plugin_uninstall_btn, !busy && has_sel),
        (handles.plugin_install_btn, !busy),
        (handles.plugin_import_btn, !busy),
        (handles.plugin_refresh_btn, !busy),
    ];

    let cur_focus = unsafe { GetFocus() };
    let focus_will_be_disabled = rules
        .iter()
        .any(|(btn, allow)| !allow && *btn != 0 && *btn == cur_focus);
    if focus_will_be_disabled && handles.plugin_listview != 0 {
        unsafe {
            SetFocus(handles.plugin_listview);
        }
    }

    for (btn, allow) in rules {
        if btn != 0 {
            unsafe {
                EnableWindow(btn, i32::from(allow));
            }
        }
    }
}

pub(super) fn start_plugin_list_fetch(hwnd: HWND, announce_on_start: bool) {
    cancel_status_revert(hwnd);
    let prep = with_state_mut(|s| {
        if s.is_plugin_busy() {
            return None;
        }
        if !spawn_plugin_list_fetch(hwnd) {
            return None;
        }
        s.plugin_list_loading = true;
        let should_show_loading = matches!(
            s.plugin_list_state,
            PluginListState::Idle | PluginListState::Failed(_)
        ) || matches!(&s.plugin_list_state, PluginListState::Loaded(list) if list.is_empty());
        if should_show_loading {
            s.plugin_list_state = PluginListState::Loading;
            s.refresh_plugin_detail_text();
        }
        s.set_live_status_prefix("プラグイン一覧を取得中...");
        let has_sel = s.selected_plugin().is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        Some((
            s.handles,
            s.status_text.clone(),
            s.plugin_detail_text.clone(),
            has_sel,
            enabled,
        ))
    })
    .flatten();

    let Some((handles, status_text, detail_text, has_sel, enabled)) = prep else {
        return;
    };

    set_window_text(handles.plugin_list_label, "プラグイン一覧(&L): 読込中...");
    set_window_text(handles.status_edit, &status_text);
    set_window_text(handles.plugin_detail_edit, &detail_text);
    invalidate_ctrl(handles.status_edit);
    invalidate_ctrl(handles.plugin_listview);
    sync_plugin_buttons_and_focus(&handles, true, has_sel, enabled);
    if announce_on_start {
        announce_uia(hwnd, "プラグイン一覧を取得しています");
    }
}

struct PluginListRow {
    name: String,
    status: &'static str,
    version: String,
    summary: String,
}

fn build_list_rows(plugins: &[PluginInfo]) -> Vec<PluginListRow> {
    plugins
        .iter()
        .map(|p| PluginListRow {
            name: p.name.clone(),
            status: p.status_label(),
            version: if p.version.trim().is_empty() {
                "-".to_string()
            } else {
                p.version.clone()
            },
            summary: p.components_summary(),
        })
        .collect()
}

fn populate_plugin_listview(listview: HWND, rows: &[PluginListRow], selected_idx: Option<usize>) {
    if listview == 0 {
        return;
    }
    let _repopulating = RepopulatingGuard::enter();
    unsafe {
        SendMessageW(listview, WM_SETREDRAW, 0, 0);
        SendMessageW(listview, LVM_DELETEALLITEMS, 0, 0);

        for (idx, row) in rows.iter().enumerate() {
            let mut name_w = to_wide(&row.name);
            let mut lvi = LVITEMW {
                mask: LVIF_TEXT,
                iItem: idx as i32,
                iSubItem: 0,
                pszText: name_w.as_mut_ptr(),
                ..Default::default()
            };
            let inserted = SendMessageW(listview, LVM_INSERTITEMW, 0, (&raw mut lvi) as LPARAM);
            if inserted >= 0 {
                set_listview_subitem(listview, inserted as i32, 1, row.status);
                set_listview_subitem(listview, inserted as i32, 2, &row.version);
                set_listview_subitem(listview, inserted as i32, 3, &row.summary);
            }
        }

        if let Some(sel) = selected_idx
            && sel < rows.len()
        {
            let mut state_item = LVITEMW {
                stateMask: LVIS_SELECTED | LVIS_FOCUSED,
                state: LVIS_SELECTED | LVIS_FOCUSED,
                ..Default::default()
            };
            SendMessageW(
                listview,
                LVM_SETITEMSTATE,
                sel,
                (&raw mut state_item) as LPARAM,
            );
            SendMessageW(listview, LVM_ENSUREVISIBLE, sel, 0);
        }

        SendMessageW(listview, WM_SETREDRAW, 1, 0);
        InvalidateRect(listview, null(), 1);
    }
}

unsafe fn set_listview_subitem(listview: HWND, row: i32, col: i32, text: &str) {
    let mut wide = to_wide(text);
    let mut lvi = LVITEMW {
        iSubItem: col,
        pszText: wide.as_mut_ptr(),
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            listview,
            LVM_SETITEMTEXTW,
            row as WPARAM,
            (&raw mut lvi) as LPARAM,
        );
    }
}

pub(super) fn on_plugin_list_updated(hwnd: HWND) {
    let Some(res) = take_latest_plugin_list_result() else {
        return;
    };

    let prep = with_state_mut(|s| {
        s.plugin_list_loading = false;
        let is_err = res.is_err();
        let err_msg = res.as_ref().err().cloned();
        s.apply_plugin_list_result(res);

        let count = s.plugins().len();
        let list_label = if is_err {
            "プラグイン一覧(&L): 取得失敗".to_string()
        } else {
            format!("プラグイン一覧(&L): {count}件")
        };

        let status_prefix = if let Some(ref e) = err_msg {
            format!(
                "プラグイン一覧の取得に失敗しました: {}",
                truncate_first_line(e, 80)
            )
        } else {
            format!("プラグイン一覧: {count}件")
        };
        let tone = if is_err {
            StatusTone::Error
        } else {
            StatusTone::Normal
        };
        s.set_live_status_with_tone(&status_prefix, tone);

        let rows = build_list_rows(s.plugins());
        let sel_idx = s.selected_plugin_index();
        let has_sel = sel_idx.is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        let uia_msg = if is_err {
            status_prefix
        } else {
            format!("プラグイン一覧を更新しました。{count}件")
        };
        let still_busy = s.is_plugin_busy();

        (
            s.handles,
            rows,
            sel_idx,
            list_label,
            s.status_text.clone(),
            s.plugin_detail_text.clone(),
            has_sel,
            enabled,
            still_busy,
            uia_msg,
        )
    });

    let Some((
        handles,
        rows,
        sel_idx,
        list_label,
        status_text,
        detail_text,
        has_sel,
        enabled,
        still_busy,
        uia_msg,
    )) = prep
    else {
        return;
    };

    populate_plugin_listview(handles.plugin_listview, &rows, sel_idx);
    set_window_text(handles.plugin_list_label, &list_label);
    set_window_text(handles.plugin_detail_edit, &detail_text);
    set_window_text(handles.status_edit, &status_text);
    invalidate_ctrl(handles.status_edit);
    sync_plugin_buttons_and_focus(&handles, still_busy, has_sel, enabled);
    announce_uia(hwnd, &uia_msg);
}

pub(super) fn on_plugin_list_notify(_hwnd: HWND, l_param: LPARAM) {
    if l_param == 0 || is_repopulating_plugin_list() {
        return;
    }
    let nm = unsafe { &*(l_param as *const NMLISTVIEW) };
    if (nm.uChanged & LVIF_STATE) == 0 || ((nm.uNewState ^ nm.uOldState) & LVIS_SELECTED) == 0 {
        return;
    }

    let handles = match get_handles_snapshot() {
        Some(h) => h,
        None => return,
    };

    let selected_idx = if (nm.uNewState & LVIS_SELECTED) != 0 && nm.iItem >= 0 {
        Some(nm.iItem as usize)
    } else {
        let cur = unsafe {
            SendMessageW(
                handles.plugin_listview,
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_SELECTED as LPARAM,
            )
        };
        if cur >= 0 { Some(cur as usize) } else { None }
    };

    let prep = with_state_mut(|s| {
        s.select_plugin_by_index(selected_idx);
        let has_sel = s.selected_plugin().is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        (
            s.handles,
            s.is_plugin_busy(),
            s.plugin_detail_text.clone(),
            has_sel,
            enabled,
        )
    });

    if let Some((h, busy, detail_text, has_sel, enabled)) = prep {
        set_window_text(h.plugin_detail_edit, &detail_text);
        sync_plugin_buttons_and_focus(&h, busy, has_sel, enabled);
    }
}

pub(super) fn on_plugin_list_activate(hwnd: HWND) {
    let can_validate =
        with_state(|s| !s.is_plugin_busy() && s.selected_plugin().is_some()).unwrap_or(false);
    if can_validate {
        on_plugin_validate(hwnd);
    }
}

pub(super) fn on_plugin_list_context_menu(hwnd: HWND, l_param: LPARAM) {
    let Some((handles, busy, has_sel, enabled)) = with_state(|s| {
        (
            s.handles,
            s.is_plugin_busy(),
            s.selected_plugin().is_some(),
            s.selected_plugin().map(|p| p.enabled),
        )
    }) else {
        return;
    };
    if handles.plugin_listview == 0 || busy {
        return;
    }

    let raw_x = (l_param & 0xFFFF) as i16 as i32;
    let raw_y = ((l_param >> 16) & 0xFFFF) as i16 as i32;
    let (screen_x, screen_y) = if raw_x == -1 && raw_y == -1 {
        let mut pt = POINT { x: 16, y: 24 };
        let sel = unsafe {
            SendMessageW(
                handles.plugin_listview,
                LVM_GETNEXTITEM,
                usize::MAX,
                LVNI_SELECTED as LPARAM,
            )
        };
        if sel >= 0 {
            unsafe {
                SendMessageW(handles.plugin_listview, LVM_ENSUREVISIBLE, sel as WPARAM, 0);
            }
            let mut rc = RECT {
                left: LVIR_BOUNDS,
                ..Default::default()
            };
            if unsafe {
                SendMessageW(
                    handles.plugin_listview,
                    LVM_GETITEMRECT,
                    sel as WPARAM,
                    (&raw mut rc) as LPARAM,
                )
            } != 0
            {
                pt.x = rc.left + 24;
                pt.y = rc.bottom;
            }
        }
        let mut client_rc = RECT::default();
        if unsafe { GetClientRect(handles.plugin_listview, &raw mut client_rc) } != 0 {
            let max_x = (client_rc.right - 1).max(client_rc.left);
            let max_y = (client_rc.bottom - 1).max(client_rc.top);
            pt.x = pt.x.clamp(client_rc.left, max_x);
            pt.y = pt.y.clamp(client_rc.top, max_y);
        }
        unsafe {
            ClientToScreen(handles.plugin_listview, &raw mut pt);
        }
        (pt.x, pt.y)
    } else {
        (raw_x, raw_y)
    };

    let h_menu = unsafe { CreatePopupMenu() };
    if h_menu == 0 {
        return;
    }

    let is_enabled = enabled == Some(true);
    let is_disabled = enabled == Some(false);
    let flag = |allow: bool| {
        if allow {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        }
    };

    let items: [Option<(usize, &str, bool)>; 6] = [
        Some((IDC_PLUGIN_ENABLE, "有効化(&E)", has_sel && is_disabled)),
        Some((IDC_PLUGIN_DISABLE, "無効化(&D)", has_sel && is_enabled)),
        Some((IDC_PLUGIN_VALIDATE, "検証(&V)", has_sel)),
        Some((IDC_PLUGIN_OPEN_DIR, "フォルダを開く(&F)", has_sel)),
        None,
        Some((IDC_PLUGIN_UNINSTALL, "アンインストール(&U)...", has_sel)),
    ];

    unsafe {
        for entry in items {
            match entry {
                Some((id, label, allow)) => {
                    let w = to_wide(label);
                    AppendMenuW(h_menu, flag(allow), id, w.as_ptr());
                }
                None => {
                    AppendMenuW(h_menu, MF_SEPARATOR, 0, null());
                }
            }
        }
        let chosen = TrackPopupMenu(
            h_menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
            screen_x,
            screen_y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(h_menu);
        if chosen > 0 {
            on_plugin_command(hwnd, chosen as usize);
        }
    }
}

pub(super) fn on_plugin_list_custom_draw(
    l_param: LPARAM,
    dark_mode: bool,
    high_contrast: bool,
) -> LRESULT {
    if l_param == 0 {
        return CDRF_DODEFAULT;
    }
    let cd = unsafe { &mut *(l_param as *mut NMLVCUSTOMDRAW) };
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT,
        CDDS_ITEMPREPAINT => {
            if high_contrast {
                return CDRF_DODEFAULT;
            }
            let idx = cd.nmcd.dwItemSpec;
            let is_disabled =
                with_state(|s| s.plugins().get(idx).is_some_and(|p| !p.enabled)).unwrap_or(false);
            if is_disabled {
                let palette = ThemePalette::for_mode(dark_mode);
                cd.clrText = palette.muted_text_color;
                CDRF_NEWFONT
            } else {
                CDRF_DODEFAULT
            }
        }
        CDDS_POSTPAINT => {
            let banner = with_state(|s| s.plugin_empty_banner_text()).flatten();
            if let Some(msg) = banner {
                let lv = cd.nmcd.hdr.hwndFrom;
                let dpi = get_window_dpi(lv);
                let mut rc = RECT::default();
                if unsafe { GetClientRect(lv, &raw mut rc) } != 0 {
                    let header_h = unsafe {
                        let h_hdr = SendMessageW(lv, LVM_GETHEADER, 0, 0) as HWND;
                        let mut h_rc = RECT::default();
                        if h_hdr != 0 && GetWindowRect(h_hdr, &raw mut h_rc) != 0 {
                            (h_rc.bottom - h_rc.top).max(0)
                        } else {
                            scale_dpi(28, dpi)
                        }
                    };
                    let pad_x = scale_dpi(16, dpi);
                    rc.top += header_h + scale_dpi(6, dpi);
                    rc.left += pad_x;
                    rc.right -= pad_x;
                    if rc.bottom > rc.top && rc.right > rc.left {
                        let palette = ThemePalette::for_mode(dark_mode);
                        let snap = get_paint_snapshot();
                        let wide = to_wide(msg);
                        unsafe {
                            let old_font = if snap.h_ui_font != 0 {
                                SelectObject(cd.nmcd.hdc, snap.h_ui_font)
                            } else {
                                0
                            };
                            SetBkMode(cd.nmcd.hdc, TRANSPARENT);
                            if !high_contrast {
                                SetTextColor(cd.nmcd.hdc, palette.muted_text_color);
                            }
                            let mut calc_rc = rc;
                            DrawTextW(
                                cd.nmcd.hdc,
                                wide.as_ptr(),
                                -1,
                                &raw mut calc_rc,
                                DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT,
                            );
                            let text_h = (calc_rc.bottom - calc_rc.top).max(0);
                            let avail_h = (rc.bottom - rc.top).max(0);
                            let mut draw_rc = rc;
                            draw_rc.top = rc.top + ((avail_h - text_h) / 2).max(0);
                            DrawTextW(
                                cd.nmcd.hdc,
                                wide.as_ptr(),
                                -1,
                                &raw mut draw_rc,
                                DT_CENTER | DT_WORDBREAK | DT_NOPREFIX,
                            );
                            if old_font != 0 {
                                SelectObject(cd.nmcd.hdc, old_font);
                            }
                        }
                    }
                }
            }
            CDRF_DODEFAULT
        }
        _ => CDRF_DODEFAULT,
    }
}

pub(super) fn on_plugin_command(hwnd: HWND, ctrl_id: usize) {
    match ctrl_id {
        IDC_PLUGIN_REFRESH => start_plugin_list_fetch(hwnd, true),
        IDC_PLUGIN_ENABLE => on_plugin_toggle(hwnd, true),
        IDC_PLUGIN_DISABLE => on_plugin_toggle(hwnd, false),
        IDC_PLUGIN_VALIDATE => on_plugin_validate(hwnd),
        IDC_PLUGIN_OPEN_DIR => on_plugin_open_dir(hwnd),
        IDC_PLUGIN_UNINSTALL => on_plugin_uninstall(hwnd),
        IDC_PLUGIN_INSTALL => on_plugin_install(hwnd, None),
        IDC_PLUGIN_IMPORT => on_plugin_import(hwnd),
        _ => {}
    }
}

fn start_plugin_op(hwnd: HWND, op: PluginOpKind, target: String) {
    cancel_status_revert(hwnd);
    let prep = with_state_mut(|s| {
        if s.is_plugin_busy() {
            return None;
        }
        if !spawn_plugin_operation(hwnd, op, target.clone()) {
            return None;
        }
        s.plugin_op_busy = true;
        s.set_live_status_prefix(&format!(
            "プラグイン「{target}」の{}を実行中...",
            op.label_ja()
        ));
        let has_sel = s.selected_plugin().is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        Some((s.handles, s.status_text.clone(), has_sel, enabled))
    })
    .flatten();

    let Some((handles, status_text, has_sel, enabled)) = prep else {
        return;
    };

    set_window_text(handles.status_edit, &status_text);
    invalidate_ctrl(handles.status_edit);
    sync_plugin_buttons_and_focus(&handles, true, has_sel, enabled);
}

fn on_plugin_toggle(hwnd: HWND, enable: bool) {
    let selected_name = with_state(|s| {
        if s.is_plugin_busy() {
            return None;
        }
        s.selected_plugin().map(|p| p.name.clone())
    })
    .flatten();

    let Some(raw_name) = selected_name else {
        return;
    };
    let name = match validate_plugin_name(&raw_name) {
        Ok(n) => n,
        Err(err) => {
            show_error_dialog(hwnd, "プラグイン操作エラー", &err);
            return;
        }
    };
    let op = if enable {
        PluginOpKind::Enable
    } else {
        PluginOpKind::Disable
    };
    start_plugin_op(hwnd, op, name);
}

fn on_plugin_validate(hwnd: HWND) {
    let selected = with_state(|s| {
        if s.is_plugin_busy() {
            return None;
        }
        s.selected_plugin()
            .map(|p| (p.name.clone(), p.path.clone()))
    })
    .flatten();

    let Some((name, path)) = selected else {
        return;
    };
    if path.trim().is_empty() || !Path::new(&path).exists() {
        show_error_dialog(
            hwnd,
            "検証エラー",
            &format!("プラグイン「{name}」のパスが存在しません:\n{path}"),
        );
        return;
    }
    start_plugin_op(hwnd, PluginOpKind::Validate, path);
}

fn on_plugin_open_dir(hwnd: HWND) {
    let selected = with_state(|s| {
        s.selected_plugin()
            .map(|p| (p.name.clone(), p.path.clone()))
    })
    .flatten();

    let Some((name, path)) = selected else {
        return;
    };
    if !Path::new(&path).is_dir() {
        show_error_dialog(
            hwnd,
            "フォルダを開く",
            &format!("プラグイン「{name}」のディレクトリが見つかりません:\n{path}"),
        );
        return;
    }

    let verb = to_wide("open");
    let target = to_wide(&path);
    let res = unsafe {
        ShellExecuteW(
            hwnd,
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if res <= 32 {
        show_error_dialog(
            hwnd,
            "フォルダを開く",
            &format!("エクスプローラでフォルダを開けませんでした:\n{path}"),
        );
    }
}

fn on_plugin_uninstall(hwnd: HWND) {
    let selected = with_state(|s| {
        if s.is_plugin_busy() {
            return None;
        }
        s.selected_plugin()
            .map(|p| (p.name.clone(), p.path.clone()))
    })
    .flatten();

    let Some((raw_name, path)) = selected else {
        return;
    };
    let name = match validate_plugin_name(&raw_name) {
        Ok(n) => n,
        Err(err) => {
            show_error_dialog(hwnd, "アンインストール確認", &err);
            return;
        }
    };

    let msg = format!(
        "プラグイン「{name}」をアンインストールしますか？\n\nインストールパス:\n{path}\n\nこの操作は agy plugin uninstall を実行します。"
    );
    if !ask_confirm_default_no(hwnd, "アンインストールの確認", &msg) {
        return;
    }
    start_plugin_op(hwnd, PluginOpKind::Uninstall, name);
}

pub(super) fn on_plugin_install(hwnd: HWND, initial_target: Option<&str>) {
    let is_busy = with_state(|s| s.is_plugin_busy()).unwrap_or(false);
    if is_busy {
        return;
    }
    if let Some(target) = show_install_plugin_dialog(hwnd, initial_target) {
        start_plugin_op(hwnd, PluginOpKind::Install, target);
    }
}

fn on_plugin_import(hwnd: HWND) {
    let is_busy = with_state(|s| s.is_plugin_busy()).unwrap_or(false);
    if is_busy {
        return;
    }
    if let Some(source) = show_import_plugin_dialog(hwnd) {
        start_plugin_op(hwnd, PluginOpKind::Import, source);
    }
}

pub(super) fn on_plugin_op_done(hwnd: HWND) {
    let Some(res) = take_latest_plugin_op_result() else {
        return;
    };

    let pending_dialog = if let Some(report) = res.validate_report.as_ref() {
        let label = report.name.clone().unwrap_or_else(|| res.target.clone());
        Some(PendingDialog::ValidateResult {
            label,
            report_text: report.format_full_report(),
        })
    } else if !res.success {
        Some(PendingDialog::Error {
            title: format!("{}エラー", res.op.label_ja()),
            message: res.summary.clone(),
        })
    } else {
        None
    };

    let should_refresh = res.success && res.op.requires_list_refresh();
    let has_validate_err = res
        .validate_report
        .as_ref()
        .is_some_and(|r| r.error_count() > 0);
    let op_tone = if !res.success {
        StatusTone::Error
    } else if has_validate_err {
        StatusTone::Warning
    } else {
        StatusTone::Success
    };
    let op_summary = res.summary.clone();

    let prep = with_state_mut(|s| {
        s.plugin_op_busy = false;
        if let Some(report) = res.validate_report {
            s.last_validate_report = Some(report);
            s.refresh_plugin_detail_text();
        } else if res.success
            && matches!(
                res.op,
                PluginOpKind::Install | PluginOpKind::Uninstall | PluginOpKind::Import
            )
        {
            s.clear_validate_report();
        }
        s.set_live_status_with_tone(&res.summary, op_tone);
        let immediate_dialog = if s.modal_open {
            if let Some(dlg) = pending_dialog {
                s.push_pending_dialog(dlg);
            }
            None
        } else {
            pending_dialog
        };
        let has_sel = s.selected_plugin().is_some();
        let enabled = s.selected_plugin().map(|p| p.enabled);
        let still_busy = s.is_plugin_busy();
        (
            s.handles,
            s.status_text.clone(),
            s.plugin_detail_text.clone(),
            has_sel,
            enabled,
            still_busy,
            immediate_dialog,
        )
    });

    let Some((handles, status_text, detail_text, has_sel, enabled, still_busy, immediate_dialog)) =
        prep
    else {
        return;
    };

    set_window_text(handles.status_edit, &status_text);
    invalidate_ctrl(handles.status_edit);
    set_window_text(handles.plugin_detail_edit, &detail_text);
    sync_plugin_buttons_and_focus(&handles, still_busy, has_sel, enabled);
    announce_uia(hwnd, &op_summary);

    if op_tone == StatusTone::Success && !should_refresh {
        schedule_status_revert(hwnd);
    } else {
        cancel_status_revert(hwnd);
    }

    if let Some(dlg) = immediate_dialog {
        present_plugin_dialog(hwnd, dlg);
    }

    if should_refresh {
        start_plugin_list_fetch(hwnd, false);
    }
}

fn present_plugin_dialog(hwnd: HWND, dialog: PendingDialog) {
    match dialog {
        PendingDialog::ValidateResult { label, report_text } => {
            show_validate_result_dialog(hwnd, &label, &report_text);
        }
        PendingDialog::Error { title, message } => {
            show_error_dialog(hwnd, &title, &message);
        }
    }
}

pub(super) fn flush_one_pending_dialog(hwnd: HWND) {
    if hwnd == 0 || unsafe { IsWindow(hwnd) } == 0 {
        return;
    }
    let next = with_state_mut(|s| {
        if s.modal_open {
            None
        } else {
            s.pop_pending_dialog()
        }
    })
    .flatten();
    if let Some(dlg) = next {
        present_plugin_dialog(hwnd, dlg);
    }
}

pub(super) fn on_drop_files_plugin_tab(hwnd: HWND, raw_path: &str) {
    if let Some(plugin_dir) = detect_dropped_plugin_dir(raw_path) {
        if let Some((handles, status_text)) = with_state_mut(|s| {
            s.set_live_status_prefix(&format!("プラグインフォルダを検出しました: {plugin_dir}"));
            (s.handles, s.status_text.clone())
        }) {
            set_window_text(handles.status_edit, &status_text);
            invalidate_ctrl(handles.status_edit);
        }
        on_plugin_install(hwnd, Some(&plugin_dir));
    } else if let Some((handles, status_text)) = with_state_mut(|s| {
        s.set_live_status_with_tone(
            "ドロップされた項目に plugin.json が見つかりませんでした",
            StatusTone::Warning,
        );
        (s.handles, s.status_text.clone())
    }) {
        set_window_text(handles.status_edit, &status_text);
        invalidate_ctrl(handles.status_edit);
        schedule_status_revert(hwnd);
        announce_uia(
            hwnd,
            "ドロップされた項目に plugin.json が見つかりませんでした",
        );
    }
}
