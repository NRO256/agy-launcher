use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use crate::gui::ffi::HWND;
use crate::maintenance::{
    MaintenanceOpKind, MaintenanceOpResult, strip_ansi_and_normalize_newlines,
};

use super::{
    AtomicFlagGuard, CommandOutput, combine_raw_output, find_executable, post_app_message,
    run_command_capture_exit_with_options, truncate_first_line,
};

pub const WM_APP_MAINTENANCE_OP_DONE: u32 = crate::gui::ffi::WM_APP + 5;

static MAINTENANCE_OP_RUNNING: AtomicBool = AtomicBool::new(false);
static LATEST_MAINTENANCE_OP_RESULT: Mutex<Option<MaintenanceOpResult>> = Mutex::new(None);

pub(crate) fn build_maintenance_result_from_output(
    op: MaintenanceOpKind,
    out: &CommandOutput,
) -> MaintenanceOpResult {
    let raw_output = combine_raw_output(out);
    let clean_for_summary = strip_ansi_and_normalize_newlines(&raw_output);
    if out.success {
        let detail = truncate_first_line(&clean_for_summary, 120);
        let summary = if detail.is_empty() {
            format!("{}が完了しました。", op.label_ja())
        } else {
            format!("{}が完了しました: {detail}", op.label_ja())
        };
        MaintenanceOpResult {
            op,
            success: true,
            exit_code: out.exit_code,
            summary,
            raw_output,
        }
    } else {
        let err_source = if !out.stderr.trim().is_empty() {
            strip_ansi_and_normalize_newlines(&out.stderr)
        } else {
            clean_for_summary
        };
        let detail = truncate_first_line(&err_source, 140);
        let code_info = out
            .exit_code
            .map(|c| format!("終了コード {c}"))
            .unwrap_or_else(|| "異常終了".to_string());
        let summary = if detail.is_empty() {
            format!("{}に失敗しました ({code_info})。", op.label_ja())
        } else {
            format!("{}に失敗しました ({code_info}): {detail}", op.label_ja())
        };
        MaintenanceOpResult {
            op,
            success: false,
            exit_code: out.exit_code,
            summary,
            raw_output,
        }
    }
}

fn execute_maintenance_op_sync(op: MaintenanceOpKind) -> MaintenanceOpResult {
    let Some(agy_exe) = find_executable("agy.exe") else {
        let msg = "agy.exe が PATH 上に見つかりません。".to_string();
        return MaintenanceOpResult {
            op,
            success: false,
            exit_code: None,
            summary: msg.clone(),
            raw_output: msg,
        };
    };

    let out = match run_command_capture_exit_with_options(
        &agy_exe,
        op.cli_args(),
        op.timeout_ms(),
        !op.spawns_background_daemon(),
    ) {
        Ok(o) => o,
        Err(err) => {
            return MaintenanceOpResult {
                op,
                success: false,
                exit_code: None,
                summary: err.clone(),
                raw_output: err,
            };
        }
    };

    build_maintenance_result_from_output(op, &out)
}

pub fn take_latest_maintenance_op_result() -> Option<MaintenanceOpResult> {
    LATEST_MAINTENANCE_OP_RESULT
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

pub fn spawn_maintenance_operation(hwnd: HWND, op: MaintenanceOpKind) -> bool {
    let Some(flag_guard) = AtomicFlagGuard::acquire(&MAINTENANCE_OP_RUNNING) else {
        return false;
    };

    std::thread::Builder::new()
        .spawn(move || {
            let _flag_guard = flag_guard;
            let result = catch_unwind(AssertUnwindSafe(|| execute_maintenance_op_sync(op)))
                .unwrap_or_else(|_| {
                    let msg = format!("{}中に内部エラーが発生しました。", op.label_ja());
                    MaintenanceOpResult {
                        op,
                        success: false,
                        exit_code: None,
                        summary: msg.clone(),
                        raw_output: msg,
                    }
                });
            if let Ok(mut guard) = LATEST_MAINTENANCE_OP_RESULT.lock() {
                *guard = Some(result);
            }
            drop(_flag_guard);
            post_app_message(hwnd, WM_APP_MAINTENANCE_OP_DONE, 0);
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_maintenance_result_success_and_error() {
        let ok_out = CommandOutput {
            exit_code: Some(0),
            success: true,
            stdout: "\x1b[32mMatched 3 conversations (12 MB)\x1b[0m\n".to_string(),
            stderr: String::new(),
        };
        let res = build_maintenance_result_from_output(
            MaintenanceOpKind::ConversationsCleanDryRun,
            &ok_out,
        );
        assert!(res.success);
        assert_eq!(res.exit_code, Some(0));
        assert!(
            res.summary
                .contains("古い会話の削除（プレビュー）が完了しました")
        );
        assert!(res.summary.contains("Matched 3 conversations"));

        let err_out = CommandOutput {
            exit_code: Some(1),
            success: false,
            stdout: String::new(),
            stderr: "Error: permission denied\n".to_string(),
        };
        let err_res = build_maintenance_result_from_output(
            MaintenanceOpKind::ConversationsCompactExecute,
            &err_out,
        );
        assert!(!err_res.success);
        assert_eq!(err_res.exit_code, Some(1));
        assert!(err_res.summary.contains("終了コード 1"));
        assert!(err_res.summary.contains("permission denied"));
    }
}
