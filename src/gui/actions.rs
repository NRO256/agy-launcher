use std::cell::Cell;
use std::path::Path;
use std::ptr::{copy_nonoverlapping, null, null_mut};

use crate::app::{ActiveTab, AppState, LaunchSpecError, QuotaState};
use crate::catalog::{load_catalog_from_cache, load_catalog_from_cache_as_live};
use crate::command::{LaunchTarget, resolve_workspace_path_input};
use crate::process::{
    RefreshSpawnResult, is_quota_fetching, launch_terminal, spawn_quota_fetch_and_watch,
    spawn_refresh_cache_and_watch, take_latest_quota_result, take_latest_refresh_error,
    truncate_first_line,
};

use super::COPYDATA_SET_WORKSPACE;
use super::controls::{
    ControlHandles, IDC_CLOSE_BTN, IDC_CONTINUE_CHK, IDC_COPY_BTN, IDC_EFFORT_COMBO,
    IDC_MAINT_CLEAN_DRY_BTN, IDC_MAINT_CLEAN_EXEC_BTN, IDC_MAINT_COMPACT_DRY_BTN,
    IDC_MAINT_COMPACT_EXEC_BTN, IDC_MAINT_DEL_BACKUP_DRY_BTN, IDC_MAINT_DEL_BACKUP_EXEC_BTN,
    IDC_MAINT_OUTPUT_CLEAR_BTN, IDC_MAINT_OUTPUT_COPY_BTN, IDC_MAINT_RC_START_BTN,
    IDC_MAINT_RC_STATUS_BTN, IDC_MAINT_RC_STOP_BTN, IDC_MAINT_SRV_START_BTN,
    IDC_MAINT_SRV_STATUS_BTN, IDC_MAINT_SRV_STOP_BTN, IDC_MAINT_UPDATE_BTN, IDC_MODE_COMBO,
    IDC_MODEL_COMBO, IDC_MODEL_REFRESH, IDC_OPEN_BTN, IDC_PLUGIN_DISABLE, IDC_PLUGIN_ENABLE,
    IDC_PLUGIN_IMPORT, IDC_PLUGIN_INSTALL, IDC_PLUGIN_OPEN_DIR, IDC_PLUGIN_REFRESH,
    IDC_PLUGIN_UNINSTALL, IDC_PLUGIN_VALIDATE, IDC_REMOTE_AGENT_CHK, IDC_REMOTE_CTRL_CHK,
    IDC_REMOTE_PROJ_EDIT, IDC_SANDBOX_CHK, IDC_SKIP_PERM_CHK, IDC_TARGET_COMBO, IDC_WS_BROWSE,
    IDC_WS_COMBO, get_combo_sel, is_any_catalog_combo_dropped, is_checkbox_checked, set_checkbox,
    set_combo_items, set_quota_text, set_status_text,
};
use super::ffi::*;
use super::helpers::{
    ask_confirm_default_no, copy_text_to_clipboard, get_combo_item_text, get_window_text,
    open_external_url, pick_folder_dialog, set_window_text, show_error_dialog,
};
use super::theme::{QuotaTone, StatusTone, classify_quota_tone};
use super::uia_notify::announce_uia;
use super::wndproc::{
    IDT_STATUS_REVERT, get_handles_snapshot, invalidate_ctrl, with_state, with_state_mut,
};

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

#[derive(Clone, Copy)]
pub(super) struct LaunchEnableState {
    pub target: LaunchTarget,
    pub remote_agent: bool,
    pub skip_perm: bool,
    pub is_refreshing: bool,
}

impl LaunchEnableState {
    pub fn from_state(s: &AppState) -> Self {
        Self {
            target: s.launch_target,
            remote_agent: s.remote_agent,
            skip_perm: s.dangerously_skip_permissions,
            is_refreshing: s.is_refreshing,
        }
    }
}

pub(super) fn sync_launch_control_enabled_states(handles: &ControlHandles, st: LaunchEnableState) {
    let uses_model = st.target.uses_model_options();
    let mode_enabled = uses_model && (st.remote_agent || !st.skip_perm);
    let remote_proj_enabled = st.remote_agent && uses_model;
    let local_perm_enabled = uses_model && !st.remote_agent;
    let remote_ctrl_enabled = st.target == LaunchTarget::Chat && !st.remote_agent;

    let cur_focus = unsafe { GetFocus() };
    let fallback_focus = if handles.target_combo != 0 {
        handles.target_combo
    } else {
        handles.ws_combo
    };
    let focus_disabled = cur_focus != 0
        && ((!uses_model
            && (cur_focus == handles.model_combo
                || cur_focus == handles.effort_combo
                || cur_focus == handles.continue_chk))
            || (!mode_enabled && cur_focus == handles.mode_combo)
            || (!remote_proj_enabled && cur_focus == handles.remote_proj_edit)
            || (!local_perm_enabled
                && (cur_focus == handles.sandbox_chk || cur_focus == handles.skip_perm_chk))
            || (!remote_ctrl_enabled && cur_focus == handles.remote_ctrl_chk)
            || (st.is_refreshing && cur_focus == handles.model_refresh));

    if focus_disabled && fallback_focus != 0 {
        let target_focus = if !mode_enabled
            && cur_focus == handles.mode_combo
            && handles.skip_perm_chk != 0
            && local_perm_enabled
        {
            handles.skip_perm_chk
        } else if st.is_refreshing
            && cur_focus == handles.model_refresh
            && handles.model_combo != 0
            && uses_model
        {
            handles.model_combo
        } else {
            fallback_focus
        };
        unsafe {
            SetFocus(target_focus);
        }
    }

    let set_en = |hwnd: HWND, enabled: bool| {
        if hwnd != 0 {
            unsafe {
                EnableWindow(hwnd, i32::from(enabled));
            }
        }
    };

    set_en(handles.remote_proj_label, remote_proj_enabled);
    set_en(handles.remote_proj_edit, remote_proj_enabled);
    set_en(handles.model_label, uses_model);
    set_en(handles.model_combo, uses_model);
    set_en(handles.model_refresh, !st.is_refreshing);
    set_en(handles.effort_label, uses_model);
    set_en(handles.effort_combo, uses_model);
    set_en(handles.continue_chk, uses_model);
    set_en(handles.remote_ctrl_chk, remote_ctrl_enabled);
    set_en(handles.mode_label, mode_enabled);
    set_en(handles.mode_combo, mode_enabled);
    set_en(handles.sandbox_chk, local_perm_enabled);
    set_en(handles.skip_perm_chk, local_perm_enabled);
}

pub(super) fn schedule_status_revert(hwnd: HWND) {
    if hwnd != 0 {
        unsafe {
            SetTimer(hwnd, IDT_STATUS_REVERT, 5_000, null());
        }
    }
}

pub(super) fn cancel_status_revert(hwnd: HWND) {
    if hwnd != 0 {
        unsafe {
            KillTimer(hwnd, IDT_STATUS_REVERT);
        }
    }
}

thread_local! {
    static SYNCING_CONTROLS: Cell<bool> = const { Cell::new(false) };
}

struct SyncingControlsGuard;

impl SyncingControlsGuard {
    fn enter() -> Self {
        SYNCING_CONTROLS.with(|c| c.set(true));
        Self
    }
}

impl Drop for SyncingControlsGuard {
    fn drop(&mut self) {
        SYNCING_CONTROLS.with(|c| c.set(false));
    }
}

fn is_syncing_controls() -> bool {
    SYNCING_CONTROLS.with(Cell::get)
}

pub(super) fn sync_all_controls_from_state() {
    let _sync_guard = SyncingControlsGuard::enter();
    let snapshot = with_state(|s| {
        (
            CatalogComboSnapshot::from_state(s, s.initial_status_label()),
            s.config.workspaces.clone(),
            s.launch_target,
            s.remote_agent,
            s.remote_project.clone(),
            s.remote_control,
            s.continue_session,
            s.sandbox,
            s.dangerously_skip_permissions,
            LaunchEnableState::from_state(s),
            s.maintenance_output_text.clone(),
        )
    });

    let Some((
        catalog_ui,
        ws_items,
        launch_target,
        remote_agent,
        remote_project,
        remote_control,
        continue_session,
        sandbox,
        skip_perm,
        enable_state,
        maint_output,
    )) = snapshot
    else {
        return;
    };

    let target_labels: Vec<&str> = LaunchTarget::ALL.iter().map(|t| t.label_ja()).collect();
    set_combo_items(catalog_ui.handles.ws_combo, &ws_items, 0);
    set_combo_items(
        catalog_ui.handles.target_combo,
        &target_labels,
        launch_target.index(),
    );
    set_checkbox(catalog_ui.handles.remote_agent_chk, remote_agent);
    set_window_text(catalog_ui.handles.remote_proj_edit, &remote_project);
    catalog_ui.apply_to_controls();
    set_checkbox(catalog_ui.handles.continue_chk, continue_session);
    set_checkbox(catalog_ui.handles.remote_ctrl_chk, remote_control);
    set_checkbox(catalog_ui.handles.sandbox_chk, sandbox);
    set_checkbox(catalog_ui.handles.skip_perm_chk, skip_perm);
    set_window_text(catalog_ui.handles.maint_output_edit, &maint_output);
    sync_launch_control_enabled_states(&catalog_ui.handles, enable_state);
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

pub(super) fn start_quota_fetch(hwnd: HWND, announce_on_complete: bool) {
    if spawn_quota_fetch_and_watch(hwnd) {
        with_state_mut(|s| {
            s.quota_state = QuotaState::Loading;
            s.quota_announce_on_complete = announce_on_complete;
        });
        update_quota_control();
    } else if is_quota_fetching() {
        if announce_on_complete {
            with_state_mut(|s| {
                s.quota_announce_on_complete = true;
            });
        }
    } else {
        with_state_mut(|s| {
            s.quota_state = QuotaState::Failed("残量取得スレッドの起動に失敗しました".to_string());
            s.quota_announce_on_complete = false;
        });
        update_quota_control();
    }
}

pub(super) fn on_quota_updated() {
    let Some(res) = take_latest_quota_result() else {
        return;
    };
    let announce = with_state_mut(|s| {
        let was_manual = std::mem::take(&mut s.quota_announce_on_complete);
        let is_failed = res.is_err();
        s.quota_state = match res {
            Ok(report) => QuotaState::Loaded(report),
            Err(err) => QuotaState::Failed(truncate_first_line(&err, 80)),
        };
        let tone = classify_quota_tone(s.current_quota_min_pct(), is_failed);
        let should_announce = was_manual || is_failed || tone == QuotaTone::Danger;
        if should_announce {
            Some((
                s.hwnd_main,
                format!("残量: {}", s.format_current_quota_text()),
            ))
        } else {
            None
        }
    })
    .flatten();
    update_quota_control();
    if let Some((hwnd_main, msg)) = announce {
        announce_uia(hwnd_main, &msg);
    }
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
        let (text, tone) = s.build_preview_text_and_tone(ws_text);
        s.preview_tone = tone;
        text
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

pub(super) fn start_background_refresh(hwnd: HWND) {
    cancel_status_revert(hwnd);
    let started = with_state_mut(|s| {
        if s.is_refreshing {
            s.set_live_status_prefix("モデル一覧: 現在バックグラウンドで更新中です");
            return (
                false,
                s.handles,
                s.status_text.clone(),
                LaunchEnableState::from_state(s),
            );
        }
        s.is_refreshing = true;
        s.set_live_status_prefix("モデル一覧: 最新情報を取得中...");
        (
            true,
            s.handles,
            s.status_text.clone(),
            LaunchEnableState::from_state(s),
        )
    });

    if let Some((do_spawn, handles, status, enable_state)) = started {
        set_status_text(&handles, &status);
        invalidate_ctrl(handles.status_edit);
        sync_launch_control_enabled_states(&handles, enable_state);
        if do_spawn {
            match spawn_refresh_cache_and_watch(hwnd) {
                RefreshSpawnResult::Started => {}
                RefreshSpawnResult::AlreadyRunning => {
                    if let Some(status_text) = with_state_mut(|s| {
                        s.set_live_status_prefix("モデル一覧: 現在バックグラウンドで更新中です");
                        s.status_text.clone()
                    }) {
                        set_status_text(&handles, &status_text);
                        invalidate_ctrl(handles.status_edit);
                    }
                }
                RefreshSpawnResult::Failed(reason) => {
                    let prefix = format!("モデル一覧: 更新起動失敗（{reason}）— キャッシュ使用中");
                    if let Some((new_enable, status_text, hwnd_main)) = with_state_mut(|s| {
                        s.is_refreshing = false;
                        s.set_live_status_with_tone(&prefix, StatusTone::Warning);
                        (
                            LaunchEnableState::from_state(s),
                            s.status_text.clone(),
                            s.hwnd_main,
                        )
                    }) {
                        sync_launch_control_enabled_states(&handles, new_enable);
                        set_status_text(&handles, &status_text);
                        invalidate_ctrl(handles.status_edit);
                        announce_uia(hwnd_main, &prefix);
                    }
                }
            }
        }
    }
}

pub(super) fn on_catalog_updated(success: bool) {
    let refresh_err = if success {
        None
    } else {
        take_latest_refresh_error()
    };
    let info = with_state_mut(|s| {
        s.is_refreshing = false;
        let enable_state = LaunchEnableState::from_state(s);
        if !success {
            let prefix = match refresh_err.as_deref() {
                Some(reason) if !reason.is_empty() => {
                    format!("モデル一覧: 更新失敗（{reason}）— キャッシュ使用中")
                }
                _ => "モデル一覧: 更新に失敗したためキャッシュを使用中".to_string(),
            };
            s.set_live_status_with_tone(&prefix, StatusTone::Warning);
            return (
                false,
                s.handles,
                enable_state,
                Some((s.hwnd_main, s.handles, s.status_text.clone(), prefix)),
            );
        }
        if is_any_catalog_combo_dropped(&s.handles) {
            s.pending_catalog_reload = true;
            return (false, s.handles, enable_state, None);
        }
        (true, s.handles, enable_state, None)
    });

    match info {
        Some((true, handles, enable_state, _)) => {
            sync_launch_control_enabled_states(&handles, enable_state);
            apply_reloaded_catalog(true);
        }
        Some((false, handles, enable_state, Some((hwnd_main, _, status, prefix)))) => {
            sync_launch_control_enabled_states(&handles, enable_state);
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
            announce_uia(hwnd_main, &prefix);
        }
        Some((false, handles, enable_state, None)) => {
            sync_launch_control_enabled_states(&handles, enable_state);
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
        (
            s.hwnd_main,
            CatalogComboSnapshot::from_state(s, s.status_text.clone()),
        )
    });

    if let Some((hwnd_main, catalog_ui)) = ui_data {
        catalog_ui.apply_to_controls();
        update_quota_control();
        update_preview_control();
        if mark_live {
            announce_uia(hwnd_main, "モデル一覧を最新に更新しました");
        }
    }
}

pub(super) fn on_copy_data(hwnd: HWND, l_param: LPARAM) -> LRESULT {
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
    let byte_len = cds.cbData as usize;
    let mut wide = vec![0u16; byte_len / 2];
    unsafe {
        copy_nonoverlapping(
            cds.lpData.cast::<u8>(),
            wide.as_mut_ptr().cast::<u8>(),
            byte_len,
        );
    }
    let raw = String::from_utf16_lossy(&wide);
    let trimmed = raw.trim_end_matches('\0');
    let Some(resolved) = resolve_workspace_path_input(trimmed) else {
        return 0;
    };
    if let Some(handles) = get_handles_snapshot() {
        let (should_switch_to_launch, can_move_focus) = with_state(|s| {
            (
                s.active_tab != ActiveTab::Launch,
                !s.modal_open && unsafe { IsWindowEnabled(hwnd) } != 0,
            )
        })
        .unwrap_or((false, false));
        if should_switch_to_launch {
            if handles.tab_ctrl != 0 {
                unsafe {
                    SendMessageW(handles.tab_ctrl, TCM_SETCURSEL, 0, 0);
                }
            }
            super::plugin_actions::switch_active_tab(hwnd, ActiveTab::Launch, can_move_focus);
        }
        set_window_text(handles.ws_combo, &resolved);
        update_preview_with_ws(&handles, &resolved);
        if let Some((hwnd_main, status)) = with_state_mut(|s| {
            s.set_live_status_with_tone(
                "外部引数からワークスペースを設定しました",
                StatusTone::Success,
            );
            (s.hwnd_main, s.status_text.clone())
        }) {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
            schedule_status_revert(hwnd_main);
            announce_uia(hwnd_main, "外部引数からワークスペースを設定しました");
        }
    }
    1
}

pub(super) fn on_command(hwnd: HWND, w_param: WPARAM) {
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
        (IDC_TARGET_COMBO, CBN_SELCHANGE | CBN_SELENDCANCEL) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some(idx) = get_combo_sel(handles.target_combo)
            {
                let enable_state = with_state_mut(|s| {
                    s.launch_target = LaunchTarget::from_index(idx);
                    LaunchEnableState::from_state(s)
                });
                if let Some(st) = enable_state {
                    sync_launch_control_enabled_states(&handles, st);
                }
                update_preview_control();
            }
        }
        (IDC_REMOTE_AGENT_CHK, BN_CLICKED) => {
            if let Some(handles) = get_handles_snapshot() {
                let checked = is_checkbox_checked(handles.remote_agent_chk);
                let enable_state = with_state_mut(|s| {
                    s.remote_agent = checked;
                    LaunchEnableState::from_state(s)
                });
                if let Some(st) = enable_state {
                    sync_launch_control_enabled_states(&handles, st);
                }
                update_preview_control();
            }
        }
        (IDC_REMOTE_PROJ_EDIT, EN_CHANGE) => {
            if is_syncing_controls() {
                return;
            }
            if let Some(handles) = get_handles_snapshot() {
                let text = get_window_text(handles.remote_proj_edit);
                with_state_mut(|s| s.remote_project = text);
                update_preview_control();
            }
        }
        (IDC_REMOTE_CTRL_CHK, BN_CLICKED) => {
            if let Some(handles) = get_handles_snapshot() {
                let checked = is_checkbox_checked(handles.remote_ctrl_chk);
                with_state_mut(|s| s.remote_control = checked);
                update_preview_control();
            }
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
            if with_state(|s| s.pending_catalog_reload && !is_any_catalog_combo_dropped(&s.handles))
                .unwrap_or(false)
            {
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
            start_quota_fetch(hwnd, true);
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
                let enable_state = with_state_mut(|s| {
                    s.dangerously_skip_permissions = checked;
                    LaunchEnableState::from_state(s)
                });
                if let Some(st) = enable_state {
                    sync_launch_control_enabled_states(&handles, st);
                }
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
        (IDC_CLOSE_BTN, BN_CLICKED) => unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        },
        (
            IDC_PLUGIN_REFRESH | IDC_PLUGIN_ENABLE | IDC_PLUGIN_DISABLE | IDC_PLUGIN_VALIDATE
            | IDC_PLUGIN_OPEN_DIR | IDC_PLUGIN_UNINSTALL | IDC_PLUGIN_INSTALL | IDC_PLUGIN_IMPORT,
            BN_CLICKED,
        ) => {
            super::plugin_actions::on_plugin_command(hwnd, ctrl_id);
        }
        (
            IDC_MAINT_UPDATE_BTN
            | IDC_MAINT_SRV_STATUS_BTN
            | IDC_MAINT_SRV_START_BTN
            | IDC_MAINT_SRV_STOP_BTN
            | IDC_MAINT_RC_STATUS_BTN
            | IDC_MAINT_RC_START_BTN
            | IDC_MAINT_RC_STOP_BTN
            | IDC_MAINT_CLEAN_DRY_BTN
            | IDC_MAINT_CLEAN_EXEC_BTN
            | IDC_MAINT_COMPACT_DRY_BTN
            | IDC_MAINT_COMPACT_EXEC_BTN
            | IDC_MAINT_DEL_BACKUP_DRY_BTN
            | IDC_MAINT_DEL_BACKUP_EXEC_BTN
            | IDC_MAINT_OUTPUT_COPY_BTN
            | IDC_MAINT_OUTPUT_CLEAR_BTN,
            BN_CLICKED,
        ) => {
            super::maintenance_actions::on_maintenance_command(hwnd, ctrl_id);
        }
        (IDM_HELP_PORTAL, 0) => {
            open_external_url(hwnd, "公開ポータルサイト", super::about::APP_PORTAL_URL);
        }
        (IDM_HELP_RELEASES, 0) => {
            open_external_url(
                hwnd,
                "ダウンロード・リリースページ",
                super::about::APP_DOWNLOAD_URL,
            );
        }
        (IDM_HELP_ABOUT, 0) => {
            super::about::show_about_dialog(hwnd);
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
                s.set_live_status_with_tone(
                    "コマンドをクリップボードにコピーしました",
                    StatusTone::Success,
                );
                s.status_text.clone()
            }) {
                set_status_text(&handles, &status);
                invalidate_ctrl(handles.status_edit);
                schedule_status_revert(hwnd);
                announce_uia(hwnd, "コマンドをクリップボードにコピーしました");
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
    let proj_raw = get_window_text(handles.remote_proj_edit);
    let build_res = with_state_mut(|s| {
        s.remote_project = proj_raw;
        (
            s.requires_local_workspace(),
            s.build_launch_spec_detailed(&ws_raw),
        )
    });
    let (requires_ws, spec) = match build_res {
        Some((req, Ok(sp))) => (req, sp),
        Some((_, Err(err))) => {
            show_error_dialog(hwnd, "入力確認", err.message());
            match err {
                LaunchSpecError::Workspace(_) => unsafe {
                    SetFocus(handles.ws_combo);
                },
                LaunchSpecError::RemoteProject(_) => unsafe {
                    SetFocus(handles.remote_proj_edit);
                    SendMessageW(handles.remote_proj_edit, EM_SETSEL, 0, -1);
                },
                LaunchSpecError::Other(_) => {}
            }
            return;
        }
        None => return,
    };

    if requires_ws && !Path::new(&spec.workspace).is_dir() {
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

    let keep_open_while_busy = with_state(|s| s.is_any_operation_busy()).unwrap_or(false);
    if keep_open_while_busy
        && !ask_confirm_default_no(
            hwnd,
            "処理中の起動確認",
            "バックグラウンド処理を実行中です。このままターミナルを起動しますか？\n処理を継続するため、起動後もこのウィンドウは閉じずに開いたままにします。",
        )
    {
        return;
    }

    save_window_placement_to_state(hwnd);
    let _ = with_state_mut(|s| s.save_config(&spec.workspace));

    match launch_terminal(&spec) {
        Ok(()) => {
            if keep_open_while_busy {
                if let Some(workspaces) = with_state(|s| s.config.workspaces.clone()) {
                    set_combo_items(handles.ws_combo, &workspaces, 0);
                    set_window_text(handles.ws_combo, &spec.workspace);
                }
                let msg = "ターミナルを起動しました（処理継続のためウィンドウを維持します）";
                if let Some(status) = with_state_mut(|s| {
                    s.set_live_status_with_tone(msg, StatusTone::Success);
                    s.status_text.clone()
                }) {
                    set_status_text(&handles, &status);
                    invalidate_ctrl(handles.status_edit);
                    schedule_status_revert(hwnd);
                    announce_uia(hwnd, msg);
                }
            } else {
                unsafe {
                    DestroyWindow(hwnd);
                }
            }
        }
        Err(err) => {
            if let Some(workspaces) = with_state(|s| s.config.workspaces.clone()) {
                set_combo_items(handles.ws_combo, &workspaces, 0);
                set_window_text(handles.ws_combo, &spec.workspace);
            }
            show_error_dialog(hwnd, "起動エラー", &err);
        }
    }
}

pub(crate) fn should_save_as_maximized(show_cmd: UINT, flags: UINT) -> bool {
    show_cmd == SW_SHOWMAXIMIZED as UINT
        || (show_cmd == SW_SHOWMINIMIZED as UINT && (flags & WPF_RESTORETOMAXIMIZED) != 0)
}

pub(crate) fn workspace_rect_to_screen(rc_normal: RECT, rc_work: RECT, rc_monitor: RECT) -> RECT {
    let dx = rc_work.left - rc_monitor.left;
    let dy = rc_work.top - rc_monitor.top;
    RECT {
        left: rc_normal.left.saturating_add(dx),
        top: rc_normal.top.saturating_add(dy),
        right: rc_normal.right.saturating_add(dx),
        bottom: rc_normal.bottom.saturating_add(dy),
    }
}

pub(super) fn save_window_placement_to_state(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    let mut wp = WINDOWPLACEMENT::default();
    if unsafe { GetWindowPlacement(hwnd, &raw mut wp) } != 0 {
        let maximized = should_save_as_maximized(wp.showCmd, wp.flags);
        let iconic = unsafe { IsIconic(hwnd) } != 0;
        let rc = if !maximized && !iconic {
            let mut wr = RECT::default();
            if unsafe { GetWindowRect(hwnd, &raw mut wr) } != 0 {
                wr
            } else {
                wp.rcNormalPosition
            }
        } else {
            let h_mon = if iconic {
                unsafe { MonitorFromRect(&raw const wp.rcNormalPosition, MONITOR_DEFAULTTONEAREST) }
            } else {
                unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) }
            };
            let mut mi = MONITORINFO::default();
            if h_mon != 0 && unsafe { GetMonitorInfoW(h_mon, &raw mut mi) } != 0 {
                workspace_rect_to_screen(wp.rcNormalPosition, mi.rcWork, mi.rcMonitor)
            } else {
                wp.rcNormalPosition
            }
        };
        let w = rc.right - rc.left;
        let h = rc.bottom - rc.top;
        if w > 100 && h > 100 {
            with_state_mut(|s| {
                s.config.win_x = Some(rc.left);
                s.config.win_y = Some(rc.top);
                s.config.win_w = Some(w);
                s.config.win_h = Some(h);
                s.config.win_maximized = maximized;
            });
        }
    }
}

pub(super) fn save_current_config(hwnd: HWND) {
    save_window_placement_to_state(hwnd);
    let handles = with_state(|s| s.handles);
    if let Some(h) = handles {
        let ws = get_window_text(h.ws_combo);
        let proj = get_window_text(h.remote_proj_edit);
        let _ = with_state_mut(|s| {
            s.remote_project = proj;
            s.save_config(&ws)
        });
    }
}

pub(super) fn on_drop_files(hwnd: HWND, h_drop: WPARAM) {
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

    if with_state(|s| s.modal_open).unwrap_or(false) || unsafe { IsWindowEnabled(hwnd) } == 0 {
        return;
    }

    let Some(raw_path) = dropped else {
        return;
    };
    match with_state(|s| s.active_tab) {
        Some(ActiveTab::Plugins) => {
            super::plugin_actions::on_drop_files_plugin_tab(hwnd, &raw_path);
            return;
        }
        Some(ActiveTab::Maintenance) => {
            if let Some(handles) = get_handles_snapshot()
                && let Some((hwnd_main, status)) = with_state_mut(|s| {
                    s.set_live_status_with_tone(
                        "管理タブではファイルのドラッグ＆ドロップに対応していません",
                        StatusTone::Warning,
                    );
                    (s.hwnd_main, s.status_text.clone())
                })
            {
                set_status_text(&handles, &status);
                invalidate_ctrl(handles.status_edit);
                schedule_status_revert(hwnd_main);
                announce_uia(
                    hwnd_main,
                    "管理タブではファイルのドラッグ＆ドロップに対応していません",
                );
            }
            return;
        }
        _ => {}
    }
    let Some(resolved_dir) = resolve_workspace_path_input(&raw_path) else {
        if let Some(handles) = get_handles_snapshot()
            && let Some((hwnd_main, status)) = with_state_mut(|s| {
                s.set_live_status_with_tone(
                    "ドロップされた項目を有効なフォルダとして認識できませんでした",
                    StatusTone::Warning,
                );
                (s.hwnd_main, s.status_text.clone())
            })
        {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
            schedule_status_revert(hwnd_main);
            announce_uia(
                hwnd_main,
                "ドロップされた項目を有効なフォルダとして認識できませんでした",
            );
        }
        return;
    };

    if let Some(handles) = get_handles_snapshot() {
        set_window_text(handles.ws_combo, &resolved_dir);
        update_preview_with_ws(&handles, &resolved_dir);
        if let Some((hwnd_main, status)) = with_state_mut(|s| {
            s.set_live_status_with_tone(
                "ドロップされたフォルダをワークスペースに設定しました",
                StatusTone::Success,
            );
            (s.hwnd_main, s.status_text.clone())
        }) {
            set_status_text(&handles, &status);
            invalidate_ctrl(handles.status_edit);
            schedule_status_revert(hwnd_main);
            announce_uia(
                hwnd_main,
                "ドロップされたフォルダをワークスペースに設定しました",
            );
        }
    }
}
