use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::{null, null_mut};

use crate::app::{AppState, QuotaState};
use crate::catalog::{load_catalog_from_cache, load_catalog_from_cache_as_live};
use crate::command::resolve_workspace_path_input;
use crate::process::{
    WM_APP_CATALOG_UPDATED, WM_APP_QUOTA_UPDATED, current_unix_secs, launch_terminal,
    spawn_quota_fetch_and_watch, spawn_refresh_cache_and_watch, take_latest_quota_result,
    take_latest_refresh_error, truncate_first_line,
};

use super::controls::{
    ControlHandles, IDC_CLOSE_BTN, IDC_CONTINUE_CHK, IDC_COPY_BTN, IDC_EFFORT_COMBO,
    IDC_MODE_COMBO, IDC_MODEL_COMBO, IDC_MODEL_REFRESH, IDC_OPEN_BTN, IDC_SANDBOX_CHK,
    IDC_SKIP_PERM_CHK, IDC_WS_BROWSE, IDC_WS_COMBO, MIN_CLIENT_H, MIN_CLIENT_W, apply_fonts,
    create_controls, get_combo_sel, is_any_catalog_combo_dropped, is_checkbox_checked,
    layout_controls, set_checkbox, set_combo_items, set_quota_text, set_status_text,
};
use super::ffi::*;
use super::helpers::{
    ask_confirm_default_no, copy_text_to_clipboard, get_combo_item_text, get_window_dpi,
    get_window_text, pick_folder_dialog, scale_dpi, set_window_text, show_error_dialog,
};
use super::theme::{
    AppIcons, CLR_DANGER_BG, CLR_DANGER_TEXT, CLR_WARN_BG, CLR_WARN_TEXT, QuotaTone, ThemeBrushes,
    classify_quota_tone, create_mono_font, create_ui_font, is_high_contrast,
};
use super::{COPYDATA_SET_WORKSPACE, main_window_style};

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

fn invalidate_ctrl(hwnd: HWND) {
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
        DM_GETDEFID => (DC_HASDEFID << 16) | (IDC_OPEN_BTN as LRESULT),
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
        WM_DPICHANGED => {
            on_dpi_changed(hwnd, w_param, l_param);
            0
        }
        WM_DROPFILES => {
            on_drop_files(w_param);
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
    let client_w = if unsafe { GetClientRect(hwnd, &raw mut rc) } != 0 && rc.right > rc.left {
        rc.right - rc.left
    } else {
        scale_dpi(super::controls::DEFAULT_CLIENT_W, dpi)
    };
    layout_controls(&handles, client_w, dpi);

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
    start_quota_fetch(hwnd);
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
        AdjustWindowRectExForDpi(&raw mut min_rect, main_window_style(), 0, 0, dpi);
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
    if client_w > 0
        && let Some(handles) = get_handles_snapshot()
    {
        layout_controls(&handles, client_w, get_window_dpi(hwnd));
    }
}

fn on_copy_data(_hwnd: HWND, l_param: LPARAM) -> LRESULT {
    if l_param == 0 {
        return 0;
    }
    let cds = unsafe { &*(l_param as *const COPYDATASTRUCT) };
    if cds.dwData != COPYDATA_SET_WORKSPACE
        || cds.lpData.is_null()
        || cds.cbData == 0
        || cds.cbData > 65_536
        || (cds.cbData % 2) != 0
    {
        return 0;
    }
    let wide =
        unsafe { std::slice::from_raw_parts(cds.lpData.cast::<u16>(), (cds.cbData as usize) / 2) };
    let raw = String::from_utf16_lossy(wide);
    let trimmed = raw.trim_end_matches('\0');
    let Some(resolved) = resolve_workspace_path_input(trimmed) else {
        return 0;
    };
    if let Some(handles) = get_handles_snapshot() {
        set_window_text(handles.ws_combo, &resolved);
        update_preview_with_ws(&handles, &resolved);
        if let Some(status) = with_state_mut(|s| {
            s.set_live_status_prefix("外部引数からワークスペースを設定しました");
            s.status_text.clone()
        }) {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
        }
    }
    1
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
        let status_warn =
            s.status_text.contains("失敗") || s.status_text.contains("認識できませんでした");
        (
            s.handles,
            quota_tone,
            s.preview_has_error,
            status_warn,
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

struct CatalogComboSnapshot {
    handles: ControlHandles,
    model_names: Vec<String>,
    model_idx: usize,
    effort_labels: Vec<String>,
    effort_idx: usize,
    mode_labels: Vec<String>,
    mode_idx: usize,
    status_text: String,
}

impl CatalogComboSnapshot {
    fn from_state(s: &AppState, status_text: String) -> Self {
        let model_names = s
            .catalog
            .models
            .iter()
            .map(|m| m.base_name.clone())
            .collect();
        let effort_labels = s
            .current_model()
            .map(|m| m.efforts.iter().map(|e| e.label.clone()).collect())
            .unwrap_or_default();
        let mode_labels = s.modes.iter().map(|m| m.label.clone()).collect();
        Self {
            handles: s.handles,
            model_names,
            model_idx: s.selected_model_idx,
            effort_labels,
            effort_idx: s.selected_effort_idx,
            mode_labels,
            mode_idx: s.selected_mode_idx,
            status_text,
        }
    }

    fn apply_to_controls(&self) {
        set_combo_items(self.handles.model_combo, &self.model_names, self.model_idx);
        set_combo_items(
            self.handles.effort_combo,
            &self.effort_labels,
            self.effort_idx,
        );
        set_combo_items(self.handles.mode_combo, &self.mode_labels, self.mode_idx);
        set_status_text(&self.handles, &self.status_text);
        invalidate_ctrl(self.handles.status_edit);
    }
}

fn sync_all_controls_from_state() {
    let snapshot = with_state(|s| {
        (
            CatalogComboSnapshot::from_state(s, s.initial_status_label()),
            s.config.workspaces.clone(),
            s.continue_session,
            s.sandbox,
            s.dangerously_skip_permissions,
        )
    });

    let Some((catalog_ui, ws_items, continue_session, sandbox, skip_perm)) = snapshot else {
        return;
    };

    set_combo_items(catalog_ui.handles.ws_combo, &ws_items, 0);
    catalog_ui.apply_to_controls();
    set_checkbox(catalog_ui.handles.continue_chk, continue_session);
    set_checkbox(catalog_ui.handles.sandbox_chk, sandbox);
    set_checkbox(catalog_ui.handles.skip_perm_chk, skip_perm);
    update_quota_control();
    update_preview_control();
}

fn update_quota_control() {
    let data = with_state(|s| (s.handles, s.format_current_quota_text()));
    if let Some((handles, text)) = data {
        set_quota_text(&handles, &text);
        invalidate_ctrl(handles.quota_edit);
    }
}

fn start_quota_fetch(hwnd: HWND) {
    if spawn_quota_fetch_and_watch(hwnd) {
        with_state_mut(|s| {
            s.quota_state = QuotaState::Loading;
        });
        update_quota_control();
    }
}

fn on_quota_updated() {
    let Some(res) = take_latest_quota_result() else {
        return;
    };
    with_state_mut(|s| {
        s.quota_state = match res {
            Ok(report) => QuotaState::Loaded(report),
            Err(err) => QuotaState::Failed(truncate_first_line(&err, 80)),
        };
    });
    update_quota_control();
}

fn sync_effort_combo_only() {
    let data = with_state(|s| {
        let labels: Vec<String> = s
            .current_model()
            .map(|m| m.efforts.iter().map(|e| e.label.clone()).collect())
            .unwrap_or_default();
        (s.handles.effort_combo, labels, s.selected_effort_idx)
    });
    if let Some((hwnd_combo, labels, idx)) = data {
        set_combo_items(hwnd_combo, &labels, idx);
    }
}

fn update_preview_with_ws(handles: &ControlHandles, ws_text: &str) {
    let preview = with_state_mut(|s| {
        s.preview_has_error = s.has_preview_error(ws_text);
        s.build_preview_text(ws_text)
    })
    .unwrap_or_default();
    set_window_text(handles.preview_edit, &preview);
    invalidate_ctrl(handles.preview_edit);
}

fn update_preview_control() {
    let Some(handles) = get_handles_snapshot() else {
        return;
    };
    let ws_text = get_window_text(handles.ws_combo);
    update_preview_with_ws(&handles, &ws_text);
}

fn start_background_refresh(hwnd: HWND) {
    let started = with_state_mut(|s| {
        if s.is_refreshing {
            s.set_live_status_prefix("モデル一覧: 現在バックグラウンドで更新中です");
            return (false, s.handles, s.status_text.clone());
        }
        s.is_refreshing = true;
        s.set_live_status_prefix("モデル一覧: 最新情報を取得中...");
        (true, s.handles, s.status_text.clone())
    });

    if let Some((do_spawn, handles, status)) = started {
        set_status_text(&handles, &status);
        invalidate_ctrl(handles.status_edit);
        if do_spawn {
            spawn_refresh_cache_and_watch(hwnd);
        }
    }
}

fn on_catalog_updated(success: bool) {
    let refresh_err = if success {
        None
    } else {
        take_latest_refresh_error()
    };
    let info = with_state_mut(|s| {
        s.is_refreshing = false;
        if !success {
            let prefix = match refresh_err.as_deref() {
                Some(reason) if !reason.is_empty() => {
                    format!("モデル一覧: 更新失敗（{reason}）— キャッシュ使用中")
                }
                _ => "モデル一覧: 更新に失敗したためキャッシュを使用中".to_string(),
            };
            s.set_live_status_prefix(&prefix);
            return (false, Some((s.handles, s.status_text.clone())));
        }
        if is_any_catalog_combo_dropped(&s.handles) {
            s.pending_catalog_reload = true;
            return (false, None);
        }
        (true, None)
    });

    match info {
        Some((true, _)) => apply_reloaded_catalog(true),
        Some((false, Some((handles, status)))) => {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
        }
        _ => {}
    }
}

fn apply_reloaded_catalog(mark_live: bool) {
    let Some(cache_path) = with_state(|s| s.data_paths.cache_path.clone()) else {
        return;
    };
    let new_catalog = if mark_live {
        load_catalog_from_cache_as_live(&cache_path)
    } else {
        load_catalog_from_cache(&cache_path)
    };

    let ui_data = with_state_mut(|s| {
        s.pending_catalog_reload = false;
        s.reload_catalog(new_catalog);
        CatalogComboSnapshot::from_state(s, s.status_text.clone())
    });

    if let Some(catalog_ui) = ui_data {
        catalog_ui.apply_to_controls();
        update_quota_control();
        update_preview_control();
    }
}

fn on_command(hwnd: HWND, w_param: WPARAM) {
    let ctrl_id = w_param & 0xFFFF;
    let notify = ((w_param >> 16) & 0xFFFF) as u16;

    match (ctrl_id, notify) {
        (IDC_WS_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.ws_combo)
                && let Some(ws) = get_combo_item_text(handles.ws_combo, idx)
            {
                update_preview_with_ws(&handles, &ws);
            }
        }
        (IDC_WS_COMBO, CBN_EDITCHANGE) => {
            update_preview_control();
        }
        (IDC_WS_COMBO, CBN_SELENDCANCEL) => {
            update_preview_control();
        }
        (IDC_WS_BROWSE, BN_CLICKED) => {
            on_browse_workspace(hwnd);
        }
        (IDC_MODEL_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.model_combo)
            {
                with_state_mut(|s| s.select_model(idx));
                sync_effort_combo_only();
                update_quota_control();
                update_preview_control();
            }
        }
        (IDC_MODEL_COMBO, CBN_SELENDCANCEL) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.model_combo)
            {
                let changed = with_state(|s| s.selected_model_idx != idx).unwrap_or(false);
                if changed {
                    with_state_mut(|s| s.select_model(idx));
                }
                sync_effort_combo_only();
                update_quota_control();
                update_preview_control();
            }
            if with_state(|s| s.pending_catalog_reload && !is_any_catalog_combo_dropped(&s.handles))
                .unwrap_or(false)
            {
                apply_reloaded_catalog(true);
            }
        }
        (IDC_MODEL_COMBO | IDC_EFFORT_COMBO | IDC_MODE_COMBO, CBN_CLOSEUP) => {
            if with_state(|s| s.pending_catalog_reload).unwrap_or(false) {
                apply_reloaded_catalog(true);
            }
        }
        (IDC_EFFORT_COMBO, CBN_SELCHANGE | CBN_SELENDCANCEL) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.effort_combo)
            {
                with_state_mut(|s| s.selected_effort_idx = idx);
                update_preview_control();
            }
            if notify == CBN_SELENDCANCEL
                && with_state(|s| {
                    s.pending_catalog_reload && !is_any_catalog_combo_dropped(&s.handles)
                })
                .unwrap_or(false)
            {
                apply_reloaded_catalog(true);
            }
        }
        (IDC_MODEL_REFRESH, BN_CLICKED) => {
            start_background_refresh(hwnd);
            start_quota_fetch(hwnd);
        }
        (IDC_MODE_COMBO, CBN_SELCHANGE | CBN_SELENDCANCEL) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.mode_combo)
            {
                with_state_mut(|s| s.selected_mode_idx = idx);
                update_preview_control();
            }
            if notify == CBN_SELENDCANCEL
                && with_state(|s| {
                    s.pending_catalog_reload && !is_any_catalog_combo_dropped(&s.handles)
                })
                .unwrap_or(false)
            {
                apply_reloaded_catalog(true);
            }
        }
        (IDC_CONTINUE_CHK, BN_CLICKED) => {
            if let Some(handles) = get_handles_snapshot() {
                let checked = is_checkbox_checked(handles.continue_chk);
                with_state_mut(|s| s.continue_session = checked);
                update_preview_control();
            }
        }
        (IDC_SANDBOX_CHK, BN_CLICKED) => {
            if let Some(handles) = get_handles_snapshot() {
                let checked = is_checkbox_checked(handles.sandbox_chk);
                with_state_mut(|s| s.sandbox = checked);
                update_preview_control();
            }
        }
        (IDC_SKIP_PERM_CHK, BN_CLICKED) => {
            if let Some(handles) = get_handles_snapshot() {
                let checked = is_checkbox_checked(handles.skip_perm_chk);
                with_state_mut(|s| s.dangerously_skip_permissions = checked);
                invalidate_ctrl(handles.skip_perm_chk);
                update_preview_control();
            }
        }
        (IDC_COPY_BTN, BN_CLICKED) => {
            on_copy_preview(hwnd);
        }
        (IDC_OPEN_BTN, BN_CLICKED) => {
            on_open_terminal(hwnd);
        }
        (IDC_CLOSE_BTN, BN_CLICKED) => {
            save_current_config();
            unsafe {
                DestroyWindow(hwnd);
            }
        }
        _ => {}
    }
}

fn on_browse_workspace(hwnd: HWND) {
    let current_ws = get_handles_snapshot()
        .map(|h| get_window_text(h.ws_combo))
        .unwrap_or_default();
    match pick_folder_dialog(hwnd, Some(&current_ws)) {
        Ok(Some(folder)) => {
            if let Some(handles) = get_handles_snapshot() {
                set_window_text(handles.ws_combo, &folder);
                update_preview_with_ws(&handles, &folder);
            }
        }
        Ok(None) => {}
        Err(err) => {
            show_error_dialog(hwnd, "フォルダ選択エラー", &err);
        }
    }
}

fn on_copy_preview(hwnd: HWND) {
    let Some(handles) = get_handles_snapshot() else {
        return;
    };
    let ws_text = get_window_text(handles.ws_combo);
    let cmd = match with_state(|s| s.build_copy_command(&ws_text)) {
        Some(Ok(c)) => c,
        Some(Err(err)) => {
            show_error_dialog(hwnd, "コピーエラー", &err);
            return;
        }
        None => return,
    };
    match copy_text_to_clipboard(hwnd, &cmd) {
        Ok(()) => {
            if let Some(status) = with_state_mut(|s| {
                s.set_live_status_prefix("コマンドをクリップボードにコピーしました");
                s.status_text.clone()
            }) {
                set_status_text(&handles, &status);
                invalidate_ctrl(handles.status_edit);
            }
        }
        Err(e) => show_error_dialog(hwnd, "コピーエラー", &e),
    }
}

fn on_open_terminal(hwnd: HWND) {
    let Some(handles) = with_state(|s| s.handles) else {
        return;
    };
    let ws_raw = get_window_text(handles.ws_combo);
    let spec_res = with_state(|s| s.build_launch_spec(&ws_raw));
    let spec = match spec_res {
        Some(Ok(sp)) => sp,
        Some(Err(err)) => {
            show_error_dialog(hwnd, "入力確認", &err);
            unsafe {
                SetFocus(handles.ws_combo);
            }
            return;
        }
        None => return,
    };

    if !Path::new(&spec.workspace).is_dir() {
        show_error_dialog(
            hwnd,
            "ワークスペース確認",
            &format!(
                "指定されたワークスペースフォルダが見つかりません:\n{}",
                spec.workspace
            ),
        );
        unsafe {
            SetFocus(handles.ws_combo);
        }
        return;
    }

    if spec.dangerously_skip_permissions
        && !ask_confirm_default_no(
            hwnd,
            "権限確認スキップの警告",
            "すべてのツール権限確認をスキップ（--dangerously-skip-permissions）で起動します。\nこのまま開いてもよろしいですか？",
        )
    {
        return;
    }

    let _ = with_state_mut(|s| s.save_config(&spec.workspace));

    match launch_terminal(&spec) {
        Ok(()) => unsafe {
            DestroyWindow(hwnd);
        },
        Err(err) => {
            if let Some(workspaces) = with_state(|s| s.config.workspaces.clone()) {
                set_combo_items(handles.ws_combo, &workspaces, 0);
                set_window_text(handles.ws_combo, &spec.workspace);
            }
            show_error_dialog(hwnd, "起動エラー", &err);
        }
    }
}

fn save_current_config() {
    let handles = with_state(|s| s.handles);
    if let Some(h) = handles {
        let ws = get_window_text(h.ws_combo);
        let _ = with_state_mut(|s| s.save_config(&ws));
    }
}

fn on_drop_files(h_drop: WPARAM) {
    let len = unsafe { DragQueryFileW(h_drop, 0, null_mut(), 0) };
    let dropped = if len > 0 {
        let mut buf = vec![0u16; (len as usize) + 1];
        let copied = unsafe { DragQueryFileW(h_drop, 0, buf.as_mut_ptr(), len + 1) };
        if copied > 0 {
            let n = (copied as usize).min(buf.len());
            Some(String::from_utf16_lossy(&buf[..n]))
        } else {
            None
        }
    } else {
        None
    };
    unsafe {
        DragFinish(h_drop);
    }

    let Some(raw_path) = dropped else {
        return;
    };
    let Some(resolved_dir) = resolve_workspace_path_input(&raw_path) else {
        if let Some(handles) = get_handles_snapshot()
            && let Some(status) = with_state_mut(|s| {
                s.set_live_status_prefix(
                    "ドロップされた項目を有効なフォルダとして認識できませんでした",
                );
                s.status_text.clone()
            })
        {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
        }
        return;
    };

    if let Some(handles) = get_handles_snapshot() {
        set_window_text(handles.ws_combo, &resolved_dir);
        update_preview_with_ws(&handles, &resolved_dir);
        if let Some(status) = with_state_mut(|s| {
            s.set_live_status_prefix("ドロップされたフォルダをワークスペースに設定しました");
            s.status_text.clone()
        }) {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
        }
    }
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
    let client_w = if unsafe { GetClientRect(hwnd, &raw mut client_rect) } != 0
        && client_rect.right > client_rect.left
    {
        client_rect.right - client_rect.left
    } else {
        scale_dpi(super::controls::DEFAULT_CLIENT_W, new_dpi)
    };

    let new_ui_font = create_ui_font(new_dpi);
    let new_mono_font = create_mono_font(new_dpi);
    let (active_ui_font, active_mono_font) = UI_RESOURCES.with(|cell| {
        if let Ok(mut res) = cell.try_borrow_mut() {
            if new_ui_font != 0 {
                if res.h_ui_font != 0 {
                    unsafe {
                        DeleteObject(res.h_ui_font);
                    }
                }
                res.h_ui_font = new_ui_font;
            }
            if new_mono_font != 0 {
                if res.h_mono_font != 0 {
                    unsafe {
                        DeleteObject(res.h_mono_font);
                    }
                }
                res.h_mono_font = new_mono_font;
            }
            (res.h_ui_font, res.h_mono_font)
        } else {
            (new_ui_font, new_mono_font)
        }
    });

    if let Some(handles) = get_handles_snapshot() {
        apply_fonts(&handles, active_ui_font, active_mono_font);
        layout_controls(&handles, client_w, new_dpi);
    }
}

pub(crate) fn get_handles_snapshot() -> Option<ControlHandles> {
    with_state(|s| s.handles)
}
