use std::os::windows::process::CommandExt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use crate::catalog::{parse_help_choices, parse_models_tsv, serialize_cache};
use crate::command::{
    LaunchSpec, build_agy_args, build_pwsh_script, build_wt_args, encode_utf16le_base64,
};
use crate::config::atomic_write_file;
use crate::gui::ffi::{
    CREATE_NEW_CONSOLE, CloseHandle, CreateMutexW, DWORD, ERROR_ALREADY_EXISTS, GetLastError,
    HANDLE, HWND, ReleaseMutex, WAIT_ABANDONED, WAIT_OBJECT_0, WaitForSingleObject,
};
use crate::gui::helpers::to_wide;
use crate::quota::{QuotaReport, parse_usage_json};

use super::{
    AtomicFlagGuard, current_unix_secs, find_executable, post_app_message,
    run_command_capture_exit_with_options, run_command_with_timeout, truncate_first_line,
};

pub const REFRESH_TIMEOUT_MS: u64 = 45_000;
pub const REFRESH_WATCH_TIMEOUT_MS: u64 = REFRESH_TIMEOUT_MS * 2 + 30_000;
pub const QUOTA_TIMEOUT_MS: u64 = 20_000;
pub const WM_APP_CATALOG_UPDATED: u32 = crate::gui::ffi::WM_APP + 1;
pub const WM_APP_QUOTA_UPDATED: u32 = crate::gui::ffi::WM_APP + 2;

static REFRESH_WATCHING: AtomicBool = AtomicBool::new(false);
static QUOTA_FETCHING: AtomicBool = AtomicBool::new(false);
static LATEST_QUOTA_RESULT: Mutex<Option<Result<QuotaReport, String>>> = Mutex::new(None);
static LATEST_REFRESH_ERROR: Mutex<Option<String>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshSpawnResult {
    Started,
    AlreadyRunning,
    Failed(String),
}

struct OwnedMutexGuard {
    handle: HANDLE,
    owned: bool,
}

impl Drop for OwnedMutexGuard {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                if self.owned {
                    ReleaseMutex(self.handle);
                }
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn execute_refresh_cache_worker(cache_path: &Path) -> Result<(), String> {
    let mutex_name = to_wide("Local\\AgyLauncherRefreshMutex");
    let h_mutex = unsafe { CreateMutexW(std::ptr::null_mut(), 1, mutex_name.as_ptr()) };
    if h_mutex == 0 {
        return Err("更新排他ミューテックスの作成に失敗しました。".to_string());
    }
    let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
    let mut mutex_guard = OwnedMutexGuard {
        handle: h_mutex,
        owned: !already_exists,
    };

    if already_exists {
        let before_mtime = std::fs::metadata(cache_path)
            .and_then(|m| m.modified())
            .ok();
        // 先行ワーカーが完了するまで待機（更新成功時のみ二重取得を回避、失敗時は自身で再取得）
        let wait_ms = (REFRESH_TIMEOUT_MS + 15_000).min(DWORD::MAX as u64) as DWORD;
        let wait_res = unsafe { WaitForSingleObject(h_mutex, wait_ms) };
        match wait_res {
            WAIT_OBJECT_0 => {
                mutex_guard.owned = true;
                let after_mtime = std::fs::metadata(cache_path)
                    .and_then(|m| m.modified())
                    .ok();
                if after_mtime.is_some() && after_mtime != before_mtime {
                    return Ok(());
                }
            }
            WAIT_ABANDONED => {
                mutex_guard.owned = true;
            }
            _ => {
                return Err("先行のモデル更新処理がタイムアウトしました。".to_string());
            }
        }
    }

    let agy_exe = find_executable("agy.exe")
        .ok_or_else(|| "agy.exe が PATH 上に見つかりません。".to_string())?;

    let models_out = run_command_with_timeout(&agy_exe, &["models"], REFRESH_TIMEOUT_MS)?;
    let entries = parse_models_tsv(&models_out);
    if entries.is_empty() {
        let snippet = truncate_first_line(&models_out, 80);
        if snippet.is_empty() {
            return Err("agy models から有効なモデル一覧を取得できませんでした。".to_string());
        }
        return Err(format!(
            "agy models から有効なモデル一覧を取得できませんでした（出力先頭: {snippet}）。"
        ));
    }

    let help_out = run_command_with_timeout(&agy_exe, &["--help"], 10_000).unwrap_or_default();
    let (help_efforts, help_modes) = parse_help_choices(&help_out);

    let now = current_unix_secs();
    let cache_text = serialize_cache(&entries, &help_efforts, &help_modes, now);
    atomic_write_file(cache_path, &cache_text)?;
    Ok(())
}

pub fn take_latest_refresh_error() -> Option<String> {
    LATEST_REFRESH_ERROR
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

fn set_latest_refresh_error(err: Option<String>) {
    if let Ok(mut guard) = LATEST_REFRESH_ERROR.lock() {
        *guard = err;
    }
}

pub fn spawn_refresh_cache_and_watch(hwnd: HWND) -> RefreshSpawnResult {
    let Some(flag_guard) = AtomicFlagGuard::acquire(&REFRESH_WATCHING) else {
        return RefreshSpawnResult::AlreadyRunning;
    };
    set_latest_refresh_error(None);
    let Ok(exe_path) = std::env::current_exe() else {
        return RefreshSpawnResult::Failed("実行ファイルのパス取得に失敗しました".to_string());
    };

    match std::thread::Builder::new().spawn(move || {
        let _flag_guard = flag_guard;
        let success = catch_unwind(AssertUnwindSafe(
            || match run_command_capture_exit_with_options(
                &exe_path,
                &["--refresh-cache"],
                REFRESH_WATCH_TIMEOUT_MS,
                true,
            ) {
                Ok(out) if out.success => {
                    set_latest_refresh_error(None);
                    true
                }
                Ok(out) => {
                    let src = if !out.stderr.trim().is_empty() {
                        &out.stderr
                    } else {
                        &out.stdout
                    };
                    let msg = truncate_first_line(src, 120);
                    set_latest_refresh_error(if msg.is_empty() { None } else { Some(msg) });
                    false
                }
                Err(err) => {
                    set_latest_refresh_error(Some(truncate_first_line(&err, 120)));
                    false
                }
            },
        ))
        .unwrap_or_else(|_| {
            set_latest_refresh_error(Some(
                "更新ワーカー監視中に内部エラーが発生しました".to_string(),
            ));
            false
        });
        drop(_flag_guard);
        post_app_message(hwnd, WM_APP_CATALOG_UPDATED, usize::from(success));
    }) {
        Ok(_) => RefreshSpawnResult::Started,
        Err(e) => RefreshSpawnResult::Failed(truncate_first_line(&e.to_string(), 120)),
    }
}

pub fn launch_terminal(spec: &LaunchSpec) -> Result<(), String> {
    let agy_exe = find_executable("agy.exe").ok_or_else(|| {
        "agy.exe が見つかりません。PATH またはインストール状況を確認してください。".to_string()
    })?;
    let shell_exe = find_executable("pwsh.exe")
        .or_else(|| find_executable("powershell.exe"))
        .ok_or_else(|| "pwsh.exe / powershell.exe が見つかりません。".to_string())?;

    let agy_args = build_agy_args(spec)?;
    let has_valid_ws = !spec.workspace.trim().is_empty() && Path::new(&spec.workspace).is_dir();
    let launch_dir = if has_valid_ws {
        spec.workspace.clone()
    } else {
        std::env::var("USERPROFILE")
            .ok()
            .filter(|p| Path::new(p).is_dir())
            .or_else(|| {
                std::env::current_dir()
                    .ok()
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .unwrap_or_else(|| "C:\\".to_string())
    };
    let use_wt_dir_flag = has_valid_ws
        && !launch_dir.contains(';')
        && !launch_dir.ends_with('\\')
        && !launch_dir.ends_with('/');

    let agy_str = agy_exe.to_string_lossy();
    let script = build_pwsh_script(
        &agy_str,
        &agy_args,
        has_valid_ws.then_some(spec.workspace.as_str()),
    );
    let encoded_cmd = encode_utf16le_base64(&script);

    if let Some(wt_exe) = find_executable("wt.exe") {
        let shell_str = shell_exe.to_string_lossy();
        let wt_args = build_wt_args(&launch_dir, &shell_str, &encoded_cmd, use_wt_dir_flag);
        Command::new(&wt_exe)
            .args(&wt_args)
            .current_dir(&launch_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Windows Terminal (wt.exe) の起動に失敗しました: {e}"))?;
        return Ok(());
    }

    // wt.exe 不在時のフォールバック: PowerShell コンソール直接起動
    Command::new(&shell_exe)
        .args(["-NoLogo", "-NoProfile", "-EncodedCommand", &encoded_cmd])
        .current_dir(&launch_dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map_err(|e| format!("ターミナルの起動に失敗しました: {e}"))?;

    Ok(())
}

pub fn take_latest_quota_result() -> Option<Result<QuotaReport, String>> {
    LATEST_QUOTA_RESULT
        .lock()
        .ok()
        .and_then(|mut guard| guard.take())
}

pub fn is_quota_fetching() -> bool {
    QUOTA_FETCHING.load(std::sync::atomic::Ordering::Acquire)
}

pub fn spawn_quota_fetch_and_watch(hwnd: HWND) -> bool {
    let Some(flag_guard) = AtomicFlagGuard::acquire(&QUOTA_FETCHING) else {
        return false;
    };

    std::thread::Builder::new()
        .spawn(move || {
            let _flag_guard = flag_guard;
            let res = catch_unwind(AssertUnwindSafe(fetch_quota_sync))
                .unwrap_or_else(|_| Err("残量取得中に内部エラーが発生しました。".to_string()));
            if let Ok(mut guard) = LATEST_QUOTA_RESULT.lock() {
                *guard = Some(res);
            }
            drop(_flag_guard);
            post_app_message(hwnd, WM_APP_QUOTA_UPDATED, 0);
        })
        .is_ok()
}

fn should_fallback_to_prompt_usage(err: &str) -> bool {
    !err.contains("制限時間")
}

fn fetch_quota_sync() -> Result<QuotaReport, String> {
    let agy_exe = find_executable("agy.exe")
        .ok_or_else(|| "agy.exe が PATH 上に見つかりません。".to_string())?;
    let now = current_unix_secs();

    match run_command_with_timeout(
        &agy_exe,
        &["usage", "--output-format", "json"],
        QUOTA_TIMEOUT_MS,
    ) {
        Ok(out) => match parse_usage_json(&out, now) {
            Ok(report) => Ok(report),
            Err(parse_err) => {
                // 新コマンドの出力解析に失敗した場合は旧コマンド形式へフォールバックを試みる
                if let Ok(fallback_out) = run_command_with_timeout(
                    &agy_exe,
                    &["-p", "/usage", "--output-format", "json"],
                    QUOTA_TIMEOUT_MS,
                ) && let Ok(report) = parse_usage_json(&fallback_out, current_unix_secs())
                {
                    return Ok(report);
                }
                Err(parse_err)
            }
        },
        Err(primary_err) => {
            if !should_fallback_to_prompt_usage(&primary_err) {
                return Err(primary_err);
            }
            match run_command_with_timeout(
                &agy_exe,
                &["-p", "/usage", "--output-format", "json"],
                QUOTA_TIMEOUT_MS,
            ) {
                Ok(out) => parse_usage_json(&out, current_unix_secs()),
                Err(_) => Err(primary_err),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_should_fallback_to_prompt_usage() {
        assert!(should_fallback_to_prompt_usage(
            "agy.exe がエラー終了しました (exit code: 1): unknown command \"usage\""
        ));
        assert!(!should_fallback_to_prompt_usage(
            "agy.exe が制限時間（20秒）内に完了しませんでした。"
        ));
    }
}
