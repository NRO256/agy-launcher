use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::null_mut;

use crate::app::{AppState, QuotaState};
use crate::catalog::load_catalog_from_cache;
use crate::command::resolve_workspace_path_input;
use crate::process::{
    WM_APP_CATALOG_UPDATED, WM_APP_QUOTA_UPDATED, current_unix_secs, launch_terminal,
    spawn_quota_fetch_and_watch, spawn_refresh_cache_and_watch, take_latest_quota_result,
};

use super::controls::{
    ControlHandles, IDC_CLOSE_BTN, IDC_CONTINUE_CHK, IDC_COPY_BTN, IDC_EFFORT_COMBO,
    IDC_MODE_COMBO, IDC_MODEL_COMBO, IDC_MODEL_REFRESH, IDC_OPEN_BTN, IDC_SANDBOX_CHK,
    IDC_SKIP_PERM_CHK, IDC_WS_BROWSE, IDC_WS_COMBO, apply_font, create_controls, get_combo_sel,
    is_any_catalog_combo_dropped, is_checkbox_checked, layout_controls, set_checkbox,
    set_combo_items, set_quota_text, set_status_text,
};
use super::ffi::*;
use super::helpers::{
    ask_confirm_default_no, copy_text_to_clipboard, create_ui_font, get_window_dpi,
    get_window_text, pick_folder_dialog, set_window_text, show_error_dialog,
};

thread_local! {
    pub(crate) static APP_STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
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
            let h_font = with_state_mut(|s| {
                let f = s.h_font;
                s.h_font = 0;
                f
            })
            .unwrap_or(0);
            if h_font != 0 {
                unsafe {
                    DeleteObject(h_font);
                }
            }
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
    let h_font = create_ui_font(dpi);
    apply_font(&handles, h_font);

    let client_w = super::helpers::scale_dpi(620, dpi);
    layout_controls(&handles, client_w, dpi);

    let need_refresh = with_state_mut(|s| {
        s.hwnd_main = hwnd;
        s.handles = handles;
        s.h_font = h_font;
        s.catalog.is_expired(current_unix_secs())
    })
    .unwrap_or(false);

    sync_all_controls_from_state();

    if need_refresh {
        start_background_refresh(hwnd);
    }
    start_quota_fetch(hwnd);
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
            Err(_) => QuotaState::Failed,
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

fn update_preview_control() {
    let Some(handles) = get_handles_snapshot() else {
        return;
    };
    let ws_text = get_window_text(handles.ws_combo);
    let preview = with_state(|s| s.build_preview_text(&ws_text)).unwrap_or_default();
    set_window_text(handles.preview_edit, &preview);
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
        if do_spawn {
            spawn_refresh_cache_and_watch(hwnd);
        }
    }
}

fn on_catalog_updated(success: bool) {
    let info = with_state_mut(|s| {
        s.is_refreshing = false;
        if !success {
            s.set_live_status_prefix("モデル一覧: 更新に失敗したためキャッシュを使用中");
            return (false, Some((s.handles, s.status_text.clone())));
        }
        if is_any_catalog_combo_dropped(&s.handles) {
            s.pending_catalog_reload = true;
            return (false, None);
        }
        (true, None)
    });

    match info {
        Some((true, _)) => apply_reloaded_catalog(),
        Some((false, Some((handles, status)))) => set_status_text(&handles, &status),
        _ => {}
    }
}

fn apply_reloaded_catalog() {
    let Some(cache_path) = with_state(|s| s.data_paths.cache_path.clone()) else {
        return;
    };
    let new_catalog = load_catalog_from_cache(&cache_path);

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
                && let Some(ws) = with_state(|s| s.config.workspaces.get(idx).cloned()).flatten()
            {
                set_window_text(handles.ws_combo, &ws);
            }
            update_preview_control();
        }
        (IDC_WS_COMBO, CBN_EDITCHANGE) => {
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
        (IDC_MODEL_COMBO | IDC_EFFORT_COMBO, CBN_CLOSEUP) => {
            if with_state(|s| s.pending_catalog_reload).unwrap_or(false) {
                apply_reloaded_catalog();
            }
        }
        (IDC_EFFORT_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.effort_combo)
            {
                with_state_mut(|s| s.selected_effort_idx = idx);
                update_preview_control();
            }
        }
        (IDC_MODEL_REFRESH, BN_CLICKED) => {
            start_background_refresh(hwnd);
            start_quota_fetch(hwnd);
        }
        (IDC_MODE_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.mode_combo)
            {
                with_state_mut(|s| s.selected_mode_idx = idx);
                update_preview_control();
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
    match pick_folder_dialog(hwnd) {
        Ok(Some(folder)) => {
            if let Some(handles) = get_handles_snapshot() {
                set_window_text(handles.ws_combo, &folder);
                update_preview_control();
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
    let text = get_window_text(handles.preview_edit);
    if text.trim().is_empty() {
        return;
    }
    match copy_text_to_clipboard(hwnd, &text) {
        Ok(()) => {
            if let Some(status) = with_state_mut(|s| {
                s.set_live_status_prefix("コマンドをクリップボードにコピーしました");
                s.status_text.clone()
            }) {
                set_status_text(&handles, &status);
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
            Some(String::from_utf16_lossy(&buf[..(copied as usize)]))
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
        }
        return;
    };

    if let Some(handles) = get_handles_snapshot() {
        set_window_text(handles.ws_combo, &resolved_dir);
        update_preview_control();
        if let Some(status) = with_state_mut(|s| {
            s.set_live_status_prefix("ドロップされたフォルダをワークスペースに設定しました");
            s.status_text.clone()
        }) {
            set_status_text(&handles, &status);
        }
    }
}

fn on_dpi_changed(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) {
    let new_dpi = (w_param & 0xFFFF) as u32;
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
        super::helpers::scale_dpi(620, new_dpi)
    };

    let new_font = create_ui_font(new_dpi);
    let data = with_state_mut(|s| {
        let old_font = s.h_font;
        s.h_font = new_font;
        (s.handles, old_font)
    });
    if let Some((handles, old_font)) = data {
        apply_font(&handles, new_font);
        if old_font != 0 {
            unsafe {
                DeleteObject(old_font);
            }
        }
        layout_controls(&handles, client_w, new_dpi);
    }
}

pub(crate) fn get_handles_snapshot() -> Option<ControlHandles> {
    with_state(|s| s.handles)
}
