use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use crate::gui::ffi::HWND;
use crate::plugin::json::{parse_plugin_list_json, parse_plugin_validate_json};
use crate::plugin::validate::build_plugin_cli_args;
use crate::plugin::{PluginInfo, PluginOpKind, PluginOpResult};

use super::{
    AtomicFlagGuard, CommandOutput, find_executable, post_app_message, run_command_capture_exit,
    run_command_with_timeout, truncate_first_line,
};

pub const PLUGIN_LIST_TIMEOUT_MS: u64 = 15_000;
pub const WM_APP_PLUGIN_LIST_UPDATED: u32 = crate::gui::ffi::WM_APP + 3;
pub const WM_APP_PLUGIN_OP_DONE: u32 = crate::gui::ffi::WM_APP + 4;

static PLUGIN_LIST_FETCHING: AtomicBool = AtomicBool::new(false);
static LATEST_PLUGIN_LIST_RESULT: Mutex<Option<Result<Vec<PluginInfo>, String>>> = Mutex::new(None);
static PLUGIN_OP_RUNNING: AtomicBool = AtomicBool::new(false);
static LATEST_PLUGIN_OP_RESULT: Mutex<Option<PluginOpResult>> = Mutex::new(None);

fn fetch_plugin_list_sync() -> Result<Vec<PluginInfo>, String> {
    let agy_exe = find_executable("agy.exe")
        .ok_or_else(|| "agy.exe が PATH 上に見つかりません。".to_string())?;
    let out = run_command_with_timeout(
        &agy_exe,
        &["plugin", "list", "--json"],
        PLUGIN_LIST_TIMEOUT_MS,
    )?;
    parse_plugin_list_json(&out)
}

pub fn take_latest_plugin_list_result() -> Option<Result<Vec<PluginInfo>, String>> {
    LATEST_PLUGIN_LIST_RESULT
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

pub fn spawn_plugin_list_fetch(hwnd: HWND) -> bool {
    let Some(flag_guard) = AtomicFlagGuard::acquire(&PLUGIN_LIST_FETCHING) else {
        return false;
    };

    std::thread::spawn(move || {
        let _flag_guard = flag_guard;
        let res = catch_unwind(AssertUnwindSafe(fetch_plugin_list_sync)).unwrap_or_else(|_| {
            Err("プラグイン一覧取得中に内部エラーが発生しました。".to_string())
        });
        if let Ok(mut guard) = LATEST_PLUGIN_LIST_RESULT.lock() {
            *guard = Some(res);
        }
        drop(_flag_guard);
        post_app_message(hwnd, WM_APP_PLUGIN_LIST_UPDATED, 0);
    });
    true
}

fn combine_raw_output(out: &CommandOutput) -> String {
    let mut parts = Vec::new();
    if !out.stdout.trim().is_empty() {
        parts.push(out.stdout.trim().to_string());
    }
    if !out.stderr.trim().is_empty() {
        parts.push(out.stderr.trim().to_string());
    }
    parts.join("\r\n")
}

fn execute_plugin_op_sync(op: PluginOpKind, target: &str) -> PluginOpResult {
    let args = match build_plugin_cli_args(op, target) {
        Ok(a) => a,
        Err(err) => {
            return PluginOpResult {
                op,
                target: target.to_string(),
                success: false,
                summary: err.clone(),
                validate_report: None,
                raw_output: err,
            };
        }
    };

    let Some(agy_exe) = find_executable("agy.exe") else {
        let msg = "agy.exe が PATH 上に見つかりません。".to_string();
        return PluginOpResult {
            op,
            target: target.to_string(),
            success: false,
            summary: msg.clone(),
            validate_report: None,
            raw_output: msg,
        };
    };

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = match run_command_capture_exit(&agy_exe, &arg_refs, op.timeout_ms()) {
        Ok(o) => o,
        Err(err) => {
            return PluginOpResult {
                op,
                target: target.to_string(),
                success: false,
                summary: err.clone(),
                validate_report: None,
                raw_output: err,
            };
        }
    };

    let raw_output = combine_raw_output(&out);
    if op == PluginOpKind::Validate {
        match parse_plugin_validate_json(&out.stdout) {
            Ok(report) => {
                let success = out.success && report.error_count() == 0;
                let summary = report.format_summary_line();
                return PluginOpResult {
                    op,
                    target: target.to_string(),
                    success,
                    summary,
                    validate_report: Some(report),
                    raw_output,
                };
            }
            Err(parse_err) => {
                let fallback = truncate_first_line(&raw_output, 120);
                let summary = if fallback.is_empty() {
                    parse_err
                } else {
                    format!("{parse_err} ({fallback})")
                };
                return PluginOpResult {
                    op,
                    target: target.to_string(),
                    success: false,
                    summary,
                    validate_report: None,
                    raw_output,
                };
            }
        }
    }

    if out.success {
        let detail = truncate_first_line(&raw_output, 120);
        let summary = if detail.is_empty() {
            format!("「{target}」の{}が完了しました。", op.label_ja())
        } else {
            format!("「{target}」の{}が完了しました: {detail}", op.label_ja())
        };
        PluginOpResult {
            op,
            target: target.to_string(),
            success: true,
            summary,
            validate_report: None,
            raw_output,
        }
    } else {
        let detail = if !out.stderr.trim().is_empty() {
            truncate_first_line(&out.stderr, 140)
        } else {
            truncate_first_line(&out.stdout, 140)
        };
        let code_info = out
            .exit_code
            .map(|c| format!("終了コード {c}"))
            .unwrap_or_else(|| "異常終了".to_string());
        let summary = if detail.is_empty() {
            format!("{}に失敗しました ({code_info})。", op.label_ja())
        } else {
            format!("{}に失敗しました ({code_info}): {detail}", op.label_ja())
        };
        PluginOpResult {
            op,
            target: target.to_string(),
            success: false,
            summary,
            validate_report: None,
            raw_output,
        }
    }
}

pub fn take_latest_plugin_op_result() -> Option<PluginOpResult> {
    LATEST_PLUGIN_OP_RESULT
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

pub fn spawn_plugin_operation(hwnd: HWND, op: PluginOpKind, target: String) -> bool {
    let Some(flag_guard) = AtomicFlagGuard::acquire(&PLUGIN_OP_RUNNING) else {
        return false;
    };

    std::thread::spawn(move || {
        let _flag_guard = flag_guard;
        let result = catch_unwind(AssertUnwindSafe(|| execute_plugin_op_sync(op, &target)))
            .unwrap_or_else(|_| {
                let msg = format!("{}中に内部エラーが発生しました。", op.label_ja());
                PluginOpResult {
                    op,
                    target,
                    success: false,
                    summary: msg.clone(),
                    validate_report: None,
                    raw_output: msg,
                }
            });
        if let Ok(mut guard) = LATEST_PLUGIN_OP_RESULT.lock() {
            *guard = Some(result);
        }
        drop(_flag_guard);
        post_app_message(hwnd, WM_APP_PLUGIN_OP_DONE, 0);
    });
    true
}
