use crate::app::PendingDialog;
use crate::maintenance::MaintenanceOpKind;
use crate::process::{spawn_maintenance_operation, take_latest_maintenance_op_result};

use super::actions::{cancel_status_revert, schedule_status_revert};
use super::controls::{
    ControlHandles, IDC_MAINT_CLEAN_DRY_BTN, IDC_MAINT_CLEAN_EXEC_BTN, IDC_MAINT_COMPACT_DRY_BTN,
    IDC_MAINT_COMPACT_EXEC_BTN, IDC_MAINT_DEL_BACKUP_DRY_BTN, IDC_MAINT_DEL_BACKUP_EXEC_BTN,
    IDC_MAINT_OUTPUT_CLEAR_BTN, IDC_MAINT_OUTPUT_COPY_BTN, IDC_MAINT_RC_START_BTN,
    IDC_MAINT_RC_STATUS_BTN, IDC_MAINT_RC_STOP_BTN, IDC_MAINT_SRV_START_BTN,
    IDC_MAINT_SRV_STATUS_BTN, IDC_MAINT_SRV_STOP_BTN, IDC_MAINT_UPDATE_BTN,
};
use super::ffi::*;
use super::helpers::{
    ask_confirm_default_no, copy_text_to_clipboard, set_window_text, show_error_dialog,
};
use super::theme::StatusTone;
use super::uia_notify::announce_uia;
use super::wndproc::{get_handles_snapshot, invalidate_ctrl, with_state, with_state_mut};

pub(super) fn sync_maintenance_buttons_and_focus(handles: &ControlHandles, busy: bool) {
    let buttons = handles.maintenance_action_buttons();
    let cur_focus = unsafe { GetFocus() };
    let focus_will_be_disabled = busy
        && cur_focus != 0
        && (buttons.contains(&cur_focus) || cur_focus == handles.maint_output_clear_btn);
    if focus_will_be_disabled && handles.maint_output_edit != 0 {
        unsafe {
            SetFocus(handles.maint_output_edit);
        }
    }

    for btn in buttons {
        if btn != 0 {
            unsafe {
                EnableWindow(btn, i32::from(!busy));
            }
        }
    }
    if handles.maint_output_clear_btn != 0 {
        unsafe {
            EnableWindow(handles.maint_output_clear_btn, i32::from(!busy));
        }
    }
}

pub(super) fn on_maintenance_command(hwnd: HWND, ctrl_id: usize) {
    match ctrl_id {
        IDC_MAINT_UPDATE_BTN => request_maintenance_op(hwnd, MaintenanceOpKind::CliUpdate),
        IDC_MAINT_SRV_STATUS_BTN => request_maintenance_op(hwnd, MaintenanceOpKind::ServerStatus),
        IDC_MAINT_SRV_START_BTN => request_maintenance_op(hwnd, MaintenanceOpKind::ServerStart),
        IDC_MAINT_SRV_STOP_BTN => request_maintenance_op(hwnd, MaintenanceOpKind::ServerStop),
        IDC_MAINT_RC_STATUS_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::RemoteControlStatus);
        }
        IDC_MAINT_RC_START_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::RemoteControlStart);
        }
        IDC_MAINT_RC_STOP_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::RemoteControlStop);
        }
        IDC_MAINT_CLEAN_DRY_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsCleanDryRun);
        }
        IDC_MAINT_CLEAN_EXEC_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsCleanExecute);
        }
        IDC_MAINT_COMPACT_DRY_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsCompactDryRun);
        }
        IDC_MAINT_COMPACT_EXEC_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsCompactExecute);
        }
        IDC_MAINT_DEL_BACKUP_DRY_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsDeleteBackupsDryRun);
        }
        IDC_MAINT_DEL_BACKUP_EXEC_BTN => {
            request_maintenance_op(hwnd, MaintenanceOpKind::ConversationsDeleteBackupsExecute);
        }
        IDC_MAINT_OUTPUT_COPY_BTN => on_copy_maintenance_output(hwnd),
        IDC_MAINT_OUTPUT_CLEAR_BTN => on_clear_maintenance_output(hwnd),
        _ => {}
    }
}

fn request_maintenance_op(hwnd: HWND, op: MaintenanceOpKind) {
    if with_state(|s| s.maintenance_busy).unwrap_or(false) {
        return;
    }
    if let Some((title, message)) = op.confirm_prompt()
        && !ask_confirm_default_no(hwnd, title, &message)
    {
        return;
    }
    start_maintenance_op(hwnd, op);
}

fn start_maintenance_op(hwnd: HWND, op: MaintenanceOpKind) {
    cancel_status_revert(hwnd);
    let prep = with_state_mut(|s| {
        if s.maintenance_busy {
            return None;
        }
        if !spawn_maintenance_operation(hwnd, op) {
            return None;
        }
        s.maintenance_busy = true;
        s.maintenance_running_op = Some(op);
        let running_text = format!(
            "[実行中] {}\r\nコマンド: {}\r\n----------------------------------------\r\n処理を実行しています。完了までお待ちください...",
            op.label_ja(),
            op.command_preview()
        );
        s.maintenance_output_text = running_text;
        s.set_live_status_prefix(&format!("{}を実行中...", op.label_ja()));
        Some((
            s.handles,
            s.status_text.clone(),
            s.maintenance_output_text.clone(),
        ))
    })
    .flatten();

    let Some((handles, status_text, output_text)) = prep else {
        return;
    };

    set_window_text(handles.status_edit, &status_text);
    invalidate_ctrl(handles.status_edit);
    set_window_text(handles.maint_output_edit, &output_text);
    sync_maintenance_buttons_and_focus(&handles, true);
    announce_uia(hwnd, &format!("{}を実行しています", op.label_ja()));
}

pub(super) fn on_maintenance_op_done(hwnd: HWND) {
    let Some(res) = take_latest_maintenance_op_result() else {
        return;
    };

    let op_tone = if res.success {
        StatusTone::Success
    } else {
        StatusTone::Error
    };
    let op_summary = res.summary.clone();
    let pending_error = if !res.success {
        Some(PendingDialog::Error {
            title: format!("{}エラー", res.op.label_ja()),
            message: res.summary.clone(),
        })
    } else {
        None
    };

    let prep = with_state_mut(|s| {
        s.apply_maintenance_result(res);
        s.set_live_status_with_tone(&op_summary, op_tone);
        let immediate_dialog = if s.modal_open {
            if let Some(dlg) = pending_error {
                s.push_pending_dialog(dlg);
            }
            None
        } else {
            pending_error
        };
        (
            s.handles,
            s.status_text.clone(),
            s.maintenance_output_text.clone(),
            immediate_dialog,
        )
    });

    let Some((handles, status_text, output_text, immediate_dialog)) = prep else {
        return;
    };

    set_window_text(handles.status_edit, &status_text);
    invalidate_ctrl(handles.status_edit);
    set_window_text(handles.maint_output_edit, &output_text);
    sync_maintenance_buttons_and_focus(&handles, false);
    announce_uia(hwnd, &op_summary);

    if op_tone == StatusTone::Success {
        schedule_status_revert(hwnd);
    } else {
        cancel_status_revert(hwnd);
    }

    if let Some(PendingDialog::Error { title, message }) = immediate_dialog {
        show_error_dialog(hwnd, &title, &message);
    }
}

fn on_copy_maintenance_output(hwnd: HWND) {
    let Some(handles) = get_handles_snapshot() else {
        return;
    };
    let Some(text) = with_state(|s| s.maintenance_output_text.clone()) else {
        return;
    };
    match copy_text_to_clipboard(hwnd, &text) {
        Ok(()) => {
            if let Some(status) = with_state_mut(|s| {
                s.set_live_status_with_tone(
                    "実行結果をクリップボードにコピーしました",
                    StatusTone::Success,
                );
                s.status_text.clone()
            }) {
                set_window_text(handles.status_edit, &status);
                invalidate_ctrl(handles.status_edit);
                schedule_status_revert(hwnd);
                announce_uia(hwnd, "実行結果をクリップボードにコピーしました");
            }
        }
        Err(e) => show_error_dialog(hwnd, "コピーエラー", &e),
    }
}

fn on_clear_maintenance_output(hwnd: HWND) {
    let prep = with_state_mut(|s| {
        if s.maintenance_busy {
            return None;
        }
        s.clear_maintenance_output();
        s.set_live_status_prefix("管理: 実行結果をクリアしました");
        Some((
            s.handles,
            s.status_text.clone(),
            s.maintenance_output_text.clone(),
        ))
    })
    .flatten();

    if let Some((handles, status_text, output_text)) = prep {
        set_window_text(handles.maint_output_edit, &output_text);
        set_window_text(handles.status_edit, &status_text);
        invalidate_ctrl(handles.status_edit);
        schedule_status_revert(hwnd);
        announce_uia(hwnd, "実行結果をクリアしました");
    }
}
