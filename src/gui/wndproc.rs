use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::ptr::null_mut;

use crate::app::AppState;
use crate::catalog::load_catalog_from_cache;
use crate::process::{
    WM_APP_CATALOG_UPDATED, current_unix_secs, launch_terminal, spawn_refresh_cache_and_watch,
};

use super::controls::{
    ControlHandles, IDC_CLOSE_BTN, IDC_COPY_BTN, IDC_EFFORT_COMBO, IDC_MODE_COMBO, IDC_MODEL_COMBO,
    IDC_MODEL_REFRESH, IDC_OPEN_BTN, IDC_SANDBOX_CHK, IDC_SKIP_PERM_CHK, IDC_WS_BROWSE,
    IDC_WS_COMBO, apply_font, create_controls, get_combo_sel, is_any_catalog_combo_dropped,
    is_checkbox_checked, layout_controls, set_checkbox, set_combo_items, set_status_text,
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
            on_catalog_updated(hwnd, w_param != 0);
            0
        }
        WM_DPICHANGED => {
            on_dpi_changed(hwnd, w_param, l_param);
            0
        }
        WM_CLOSE => {
            save_current_config(hwnd);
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

    sync_all_controls_from_state(hwnd);

    if need_refresh {
        start_background_refresh(hwnd);
    }
}

fn sync_all_controls_from_state(hwnd: HWND) {
    let snapshot = with_state(|s| {
        let ws_items: Vec<String> = s.config.workspaces.clone();
        let model_names: Vec<String> = s
            .catalog
            .models
            .iter()
            .map(|m| m.base_name.clone())
            .collect();
        let effort_labels: Vec<String> = s
            .current_model()
            .map(|m| m.efforts.iter().map(|e| e.label.clone()).collect())
            .unwrap_or_default();
        let mode_labels: Vec<String> = s.modes.iter().map(|m| m.label.clone()).collect();
        (
            s.handles,
            ws_items,
            model_names,
            s.selected_model_idx,
            effort_labels,
            s.selected_effort_idx,
            mode_labels,
            s.selected_mode_idx,
            s.sandbox,
            s.dangerously_skip_permissions,
            s.initial_status_label(),
        )
    });

    let Some((
        handles,
        ws_items,
        model_names,
        model_idx,
        effort_labels,
        effort_idx,
        mode_labels,
        mode_idx,
        sandbox,
        skip_perm,
        status_label,
    )) = snapshot
    else {
        return;
    };

    let ws_refs: Vec<&str> = ws_items.iter().map(String::as_str).collect();
    set_combo_items(handles.ws_combo, &ws_refs, 0);

    let model_refs: Vec<&str> = model_names.iter().map(String::as_str).collect();
    set_combo_items(handles.model_combo, &model_refs, model_idx);

    let effort_refs: Vec<&str> = effort_labels.iter().map(String::as_str).collect();
    set_combo_items(handles.effort_combo, &effort_refs, effort_idx);

    let mode_refs: Vec<&str> = mode_labels.iter().map(String::as_str).collect();
    set_combo_items(handles.mode_combo, &mode_refs, mode_idx);

    set_checkbox(handles.sandbox_chk, sandbox);
    set_checkbox(handles.skip_perm_chk, skip_perm);
    set_status_text(&handles, &status_label);

    update_preview_control(hwnd);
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
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        set_combo_items(hwnd_combo, &refs, idx);
    }
}

fn update_preview_control(_hwnd: HWND) {
    let handles = with_state(|s| s.handles);
    let Some(handles) = handles else {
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
            return (false, Some((s.handles, s.status_text.clone())));
        }
        s.is_refreshing = true;
        s.set_live_status_prefix("モデル一覧: 最新情報を取得中...");
        (true, Some((s.handles, s.status_text.clone())))
    });

    if let Some((do_spawn, Some((handles, status)))) = started {
        set_status_text(&handles, &status);
        if do_spawn {
            spawn_refresh_cache_and_watch(hwnd);
        }
    }
}

fn on_catalog_updated(hwnd: HWND, success: bool) {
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
        Some((true, _)) => apply_reloaded_catalog(hwnd),
        Some((false, Some((handles, status)))) => set_status_text(&handles, &status),
        _ => {}
    }
}

fn apply_reloaded_catalog(hwnd: HWND) {
    let cache_path = with_state(|s| s.data_paths.cache_path.clone());
    let Some(cache_path) = cache_path else {
        return;
    };
    let new_catalog = load_catalog_from_cache(&cache_path);

    let ui_data = with_state_mut(|s| {
        s.pending_catalog_reload = false;
        s.reload_catalog(new_catalog);
        let model_names: Vec<String> = s
            .catalog
            .models
            .iter()
            .map(|m| m.base_name.clone())
            .collect();
        let effort_labels: Vec<String> = s
            .current_model()
            .map(|m| m.efforts.iter().map(|e| e.label.clone()).collect())
            .unwrap_or_default();
        let mode_labels: Vec<String> = s.modes.iter().map(|m| m.label.clone()).collect();
        (
            s.handles,
            model_names,
            s.selected_model_idx,
            effort_labels,
            s.selected_effort_idx,
            mode_labels,
            s.selected_mode_idx,
            s.status_text.clone(),
        )
    });

    if let Some((
        handles,
        model_names,
        model_idx,
        effort_labels,
        effort_idx,
        mode_labels,
        mode_idx,
        status,
    )) = ui_data
    {
        let m_refs: Vec<&str> = model_names.iter().map(String::as_str).collect();
        set_combo_items(handles.model_combo, &m_refs, model_idx);

        let e_refs: Vec<&str> = effort_labels.iter().map(String::as_str).collect();
        set_combo_items(handles.effort_combo, &e_refs, effort_idx);

        let md_refs: Vec<&str> = mode_labels.iter().map(String::as_str).collect();
        set_combo_items(handles.mode_combo, &md_refs, mode_idx);

        set_status_text(&handles, &status);
        update_preview_control(hwnd);
    }
}

fn on_command(hwnd: HWND, w_param: WPARAM) {
    let ctrl_id = w_param & 0xFFFF;
    let notify = ((w_param >> 16) & 0xFFFF) as u16;

    match (ctrl_id, notify) {
        (IDC_WS_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = with_state(|s| s.handles)
                && let Some(idx) = get_combo_sel(handles.ws_combo)
                && let Some(ws) = with_state(|s| s.config.workspaces.get(idx).cloned()).flatten()
            {
                set_window_text(handles.ws_combo, &ws);
            }
            update_preview_control(hwnd);
        }
        (IDC_WS_COMBO, CBN_EDITCHANGE) => {
            update_preview_control(hwnd);
        }
        (IDC_WS_BROWSE, BN_CLICKED) => {
            on_browse_workspace(hwnd);
        }
        (IDC_MODEL_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = with_state(|s| s.handles)
                && let Some(idx) = get_combo_sel(handles.model_combo)
            {
                with_state_mut(|s| s.select_model(idx));
                sync_effort_combo_only();
                update_preview_control(hwnd);
            }
        }
        (IDC_MODEL_COMBO | IDC_EFFORT_COMBO, CBN_CLOSEUP) => {
            let pending = with_state(|s| s.pending_catalog_reload).unwrap_or(false);
            if pending {
                apply_reloaded_catalog(hwnd);
            }
        }
        (IDC_EFFORT_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = with_state(|s| s.handles)
                && let Some(idx) = get_combo_sel(handles.effort_combo)
            {
                with_state_mut(|s| s.selected_effort_idx = idx);
                update_preview_control(hwnd);
            }
        }
        (IDC_MODEL_REFRESH, BN_CLICKED) => {
            start_background_refresh(hwnd);
        }
        (IDC_MODE_COMBO, CBN_SELCHANGE) => {
            if let Some(handles) = with_state(|s| s.handles)
                && let Some(idx) = get_combo_sel(handles.mode_combo)
            {
                with_state_mut(|s| s.selected_mode_idx = idx);
                update_preview_control(hwnd);
            }
        }
        (IDC_SANDBOX_CHK, BN_CLICKED) => {
            if let Some(handles) = with_state(|s| s.handles) {
                let checked = is_checkbox_checked(handles.sandbox_chk);
                with_state_mut(|s| s.sandbox = checked);
                update_preview_control(hwnd);
            }
        }
        (IDC_SKIP_PERM_CHK, BN_CLICKED) => {
            if let Some(handles) = with_state(|s| s.handles) {
                let checked = is_checkbox_checked(handles.skip_perm_chk);
                with_state_mut(|s| s.dangerously_skip_permissions = checked);
                update_preview_control(hwnd);
            }
        }
        (IDC_COPY_BTN, BN_CLICKED) => {
            on_copy_preview(hwnd);
        }
        (IDC_OPEN_BTN, BN_CLICKED) => {
            on_open_terminal(hwnd);
        }
        (IDC_CLOSE_BTN, BN_CLICKED) => {
            save_current_config(hwnd);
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
            if let Some(handles) = with_state(|s| s.handles) {
                set_window_text(handles.ws_combo, &folder);
                update_preview_control(hwnd);
            }
        }
        Ok(None) => {}
        Err(err) => {
            show_error_dialog(hwnd, "フォルダ選択エラー", &err);
        }
    }
}

fn on_copy_preview(hwnd: HWND) {
    let Some(handles) = with_state(|s| s.handles) else {
        return;
    };
    let text = get_window_text(handles.preview_edit);
    if text.trim().is_empty() {
        return;
    }
    match copy_text_to_clipboard(hwnd, &text) {
        Ok(()) => {
            with_state_mut(|s| {
                s.set_live_status_prefix("コマンドをクリップボードにコピーしました")
            });
            if let Some(status) = with_state(|s| s.status_text.clone()) {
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

fn save_current_config(hwnd: HWND) {
    let _ = hwnd;
    let handles = with_state(|s| s.handles);
    if let Some(h) = handles {
        let ws = get_window_text(h.ws_combo);
        let _ = with_state_mut(|s| s.save_config(&ws));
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
        layout_controls(&handles, new_rect.right - new_rect.left, new_dpi);
    }
}

pub(crate) fn get_handles_snapshot() -> Option<ControlHandles> {
    with_state(|s| s.handles)
}
