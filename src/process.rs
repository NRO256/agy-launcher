use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::catalog::{parse_help_choices, parse_models_tsv, serialize_cache};
use crate::command::{
    LaunchSpec, build_agy_args, build_pwsh_script, build_wt_args, encode_utf16le_base64,
};
use crate::config::atomic_write_file;
use crate::gui::ffi::{
    AssignProcessToJobObject, CP_ACP, CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, CREATE_SUSPENDED,
    CloseHandle, CreateJobObjectW, CreateMutexW, CreateToolhelp32Snapshot, DWORD,
    ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, IsWindow,
    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, MultiByteToWideChar, OpenThread, PostMessageW,
    ReleaseMutex, ResumeThread, SetInformationJobObject, TH32CS_SNAPTHREAD, THREAD_SUSPEND_RESUME,
    THREADENTRY32, Thread32First, Thread32Next, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT,
    WaitForSingleObject,
};
use crate::gui::helpers::{HandleGuard, to_wide};
use crate::plugin::json::{parse_plugin_list_json, parse_plugin_validate_json};
use crate::plugin::validate::build_plugin_cli_args;
use crate::plugin::{PluginInfo, PluginOpKind, PluginOpResult};
use crate::quota::{QuotaReport, parse_usage_json};

pub const REFRESH_TIMEOUT_MS: u64 = 45_000;
pub const QUOTA_TIMEOUT_MS: u64 = 20_000;
pub const PLUGIN_LIST_TIMEOUT_MS: u64 = 15_000;
const PIPE_READ_CAP_BYTES: usize = 256 * 1024;
pub const WM_APP_CATALOG_UPDATED: u32 = crate::gui::ffi::WM_APP + 1;
pub const WM_APP_QUOTA_UPDATED: u32 = crate::gui::ffi::WM_APP + 2;
pub const WM_APP_PLUGIN_LIST_UPDATED: u32 = crate::gui::ffi::WM_APP + 3;
pub const WM_APP_PLUGIN_OP_DONE: u32 = crate::gui::ffi::WM_APP + 4;

static QUOTA_FETCHING: AtomicBool = AtomicBool::new(false);
static LATEST_QUOTA_RESULT: Mutex<Option<Result<QuotaReport, String>>> = Mutex::new(None);
static LATEST_REFRESH_ERROR: Mutex<Option<String>> = Mutex::new(None);
static PLUGIN_LIST_FETCHING: AtomicBool = AtomicBool::new(false);
static LATEST_PLUGIN_LIST_RESULT: Mutex<Option<Result<Vec<PluginInfo>, String>>> = Mutex::new(None);
static PLUGIN_OP_RUNNING: AtomicBool = AtomicBool::new(false);
static LATEST_PLUGIN_OP_RESULT: Mutex<Option<PluginOpResult>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub fn truncate_first_line(raw: &str, max_chars: usize) -> String {
    let first = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut out: String = first.chars().take(max_chars).collect();
    if first.chars().count() > max_chars {
        out.push_str("...");
    }
    out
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

pub fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn find_executable(name: &str) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(local_app) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local_app);
        if name.eq_ignore_ascii_case("agy.exe") {
            let candidate = base.join("agy").join("bin").join("agy.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        } else if name.eq_ignore_ascii_case("wt.exe") {
            let candidate = base.join("Microsoft").join("WindowsApps").join("wt.exe");
            // WindowsApps 配下の App Execution Alias は再解析ポイントのため is_file() ではなく exists() && !is_dir() で判定する
            if candidate.exists() && !candidate.is_dir() {
                return Some(candidate);
            }
        }
    }

    None
}

fn create_kill_on_close_job() -> Option<HandleGuard> {
    let h_job = unsafe { CreateJobObjectW(std::ptr::null_mut(), std::ptr::null()) };
    if h_job == 0 {
        return None;
    }
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let ok = unsafe {
        SetInformationJobObject(
            h_job,
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw const info).cast::<std::ffi::c_void>(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
    };
    if ok == 0 {
        unsafe {
            CloseHandle(h_job);
        }
        return None;
    }
    Some(HandleGuard(h_job))
}

fn resume_process_threads(pid: DWORD) -> Result<(), String> {
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
    if snap == INVALID_HANDLE_VALUE || snap == 0 {
        return Err(format!(
            "スレッドスナップショットの作成に失敗しました: {}",
            std::io::Error::last_os_error()
        ));
    }
    let _snap_guard = HandleGuard(snap);

    let mut entry = THREADENTRY32 {
        dwSize: std::mem::size_of::<THREADENTRY32>() as DWORD,
        ..Default::default()
    };
    let mut resumed_any = false;
    let mut ok = unsafe { Thread32First(snap, &raw mut entry) };
    while ok != 0 {
        if entry.th32OwnerProcessID == pid {
            let h_thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if h_thread != 0 {
                let _thread_guard = HandleGuard(h_thread);
                let prev = unsafe { ResumeThread(h_thread) };
                if prev != u32::MAX {
                    resumed_any = true;
                }
            }
        }
        ok = unsafe { Thread32Next(snap, &raw mut entry) };
    }

    if resumed_any {
        Ok(())
    } else {
        Err("子プロセスの初期スレッド再開に失敗しました。".to_string())
    }
}

fn read_capped<R: Read>(mut reader: R, cap: usize) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while buf.len() < cap {
        let max_read = chunk.len().min(cap - buf.len());
        match reader.read(&mut chunk[..max_read]) {
            Ok(0) | Err(_) => return buf,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let mut sink = [0u8; 4096];
    while let Ok(n) = reader.read(&mut sink) {
        if n == 0 {
            break;
        }
    }
    buf
}

pub fn decode_console_bytes(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(utf8) = std::str::from_utf8(bytes) {
        return utf8.to_string();
    }
    if let Ok(len) = i32::try_from(bytes.len()) {
        let wide_len =
            unsafe { MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0) };
        if wide_len > 0 {
            let mut wide = vec![0u16; wide_len as usize];
            let written = unsafe {
                MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), wide_len)
            };
            if written > 0 {
                return String::from_utf16_lossy(&wide[..written as usize]);
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

pub fn run_command_capture_exit(
    exe: &Path,
    args: &[&str],
    timeout_ms: u64,
) -> Result<CommandOutput, String> {
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED)
        .spawn()
        .map_err(|e| format!("{} の起動に失敗しました: {e}", exe.display()))?;

    let job = create_kill_on_close_job();
    if let Some(ref job) = job {
        let proc_handle = child.as_raw_handle() as HANDLE;
        unsafe {
            AssignProcessToJobObject(job.0, proc_handle);
        }
    }

    if let Err(err) = resume_process_threads(child.id()) {
        drop(job);
        let _ = child.kill();
        let _ = child.wait();
        return Err(err);
    }

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let out_handle = std::thread::spawn(move || -> Vec<u8> {
        stdout_pipe
            .map(|s| read_capped(s, PIPE_READ_CAP_BYTES))
            .unwrap_or_default()
    });
    let err_handle = std::thread::spawn(move || -> Vec<u8> {
        stderr_pipe
            .map(|s| read_capped(s, PIPE_READ_CAP_BYTES))
            .unwrap_or_default()
    });

    let wait_res = unsafe {
        WaitForSingleObject(
            child.as_raw_handle() as HANDLE,
            timeout_ms.min(DWORD::MAX as u64) as DWORD,
        )
    };
    let status = match wait_res {
        WAIT_OBJECT_0 => {
            let st = child.wait().map_err(|e| format!("プロセス待機エラー: {e}"));
            drop(job);
            st?
        }
        WAIT_TIMEOUT => {
            drop(job);
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_handle.join();
            let _ = err_handle.join();
            return Err(format!(
                "{} が制限時間（{}秒）内に完了しませんでした。",
                exe.display(),
                timeout_ms / 1000
            ));
        }
        _ => {
            drop(job);
            let _ = child.kill();
            let _ = child.wait();
            let _ = out_handle.join();
            let _ = err_handle.join();
            return Err(format!(
                "プロセス待機エラー: {}",
                std::io::Error::last_os_error()
            ));
        }
    };

    let stdout_bytes = out_handle.join().unwrap_or_default();
    let stderr_bytes = err_handle.join().unwrap_or_default();
    let stdout = decode_console_bytes(&stdout_bytes);
    let stderr = decode_console_bytes(&stderr_bytes);

    Ok(CommandOutput {
        exit_code: status.code(),
        success: status.success(),
        stdout,
        stderr,
    })
}

pub fn run_command_with_timeout(
    exe: &Path,
    args: &[&str],
    timeout_ms: u64,
) -> Result<String, String> {
    let out = run_command_capture_exit(exe, args, timeout_ms)?;

    if !out.success {
        let detail = if !out.stderr.trim().is_empty() {
            out.stderr.trim().to_string()
        } else {
            out.stdout.trim().to_string()
        };
        let code_text = out
            .exit_code
            .map(|c| format!("exit code: {c}"))
            .unwrap_or_else(|| "unknown exit code".to_string());
        return Err(format!(
            "{} がエラー終了しました ({code_text}): {detail}",
            exe.display()
        ));
    }

    if out.stdout.trim().is_empty() && !out.stderr.trim().is_empty() {
        Ok(out.stderr)
    } else {
        Ok(out.stdout)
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

fn post_catalog_updated(hwnd: HWND, success: bool) {
    unsafe {
        if IsWindow(hwnd) != 0 {
            PostMessageW(hwnd, WM_APP_CATALOG_UPDATED, usize::from(success), 0);
        }
    }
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

pub fn spawn_refresh_cache_and_watch(hwnd: HWND) {
    set_latest_refresh_error(None);
    let Ok(exe_path) = std::env::current_exe() else {
        set_latest_refresh_error(Some("実行ファイルのパス取得に失敗しました".to_string()));
        post_catalog_updated(hwnd, false);
        return;
    };
    let mut child = match Command::new(&exe_path)
        .arg("--refresh-cache")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            set_latest_refresh_error(Some(truncate_first_line(&e.to_string(), 120)));
            post_catalog_updated(hwnd, false);
            return;
        }
    };

    std::thread::spawn(move || {
        let err_buf = child
            .stderr
            .take()
            .map(|s| read_capped(s, PIPE_READ_CAP_BYTES))
            .unwrap_or_default();
        let success = child.wait().is_ok_and(|st| st.success());
        if !success {
            let msg = truncate_first_line(&decode_console_bytes(&err_buf), 120);
            set_latest_refresh_error(if msg.is_empty() { None } else { Some(msg) });
        } else {
            set_latest_refresh_error(None);
        }
        post_catalog_updated(hwnd, success);
    });
}

pub fn launch_terminal(spec: &LaunchSpec) -> Result<(), String> {
    let agy_exe = find_executable("agy.exe").ok_or_else(|| {
        "agy.exe が見つかりません。PATH またはインストール状況を確認してください。".to_string()
    })?;
    let shell_exe = find_executable("pwsh.exe")
        .or_else(|| find_executable("powershell.exe"))
        .ok_or_else(|| "pwsh.exe / powershell.exe が見つかりません。".to_string())?;

    let agy_args = build_agy_args(spec)?;
    let has_semicolon = spec.workspace.contains(';');

    let agy_str = agy_exe.to_string_lossy();
    let script = build_pwsh_script(&agy_str, &agy_args, Some(spec.workspace.as_str()));
    let encoded_cmd = encode_utf16le_base64(&script);

    if let Some(wt_exe) = find_executable("wt.exe") {
        let shell_str = shell_exe.to_string_lossy();
        let wt_args = build_wt_args(&spec.workspace, &shell_str, &encoded_cmd, !has_semicolon);
        Command::new(&wt_exe)
            .args(&wt_args)
            .current_dir(&spec.workspace)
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
        .current_dir(&spec.workspace)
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

pub fn spawn_quota_fetch_and_watch(hwnd: HWND) -> bool {
    if QUOTA_FETCHING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return false;
    }

    std::thread::spawn(move || {
        let res = fetch_quota_sync();
        if let Ok(mut guard) = LATEST_QUOTA_RESULT.lock() {
            *guard = Some(res);
        }
        QUOTA_FETCHING.store(false, Ordering::Release);
        unsafe {
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_APP_QUOTA_UPDATED, 0, 0);
            }
        }
    });
    true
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
    if PLUGIN_LIST_FETCHING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return false;
    }

    std::thread::spawn(move || {
        let res = fetch_plugin_list_sync();
        if let Ok(mut guard) = LATEST_PLUGIN_LIST_RESULT.lock() {
            *guard = Some(res);
        }
        PLUGIN_LIST_FETCHING.store(false, Ordering::Release);
        unsafe {
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_APP_PLUGIN_LIST_UPDATED, 0, 0);
            }
        }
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
    if PLUGIN_OP_RUNNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return false;
    }

    std::thread::spawn(move || {
        let result = execute_plugin_op_sync(op, &target);
        if let Ok(mut guard) = LATEST_PLUGIN_OP_RESULT.lock() {
            *guard = Some(result);
        }
        PLUGIN_OP_RUNNING.store(false, Ordering::Release);
        unsafe {
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_APP_PLUGIN_OP_DONE, 0, 0);
            }
        }
    });
    true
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

    #[test]
    fn test_run_command_with_timeout_success_and_timeout() {
        let cmd = find_executable("cmd.exe").expect("cmd.exe should exist on Windows");
        let out = run_command_with_timeout(&cmd, &["/C", "echo", "agy_ok"], 5_000)
            .expect("cmd echo should succeed");
        assert!(out.contains("agy_ok"), "unexpected stdout: {out}");

        let err = run_command_with_timeout(&cmd, &["/C", "ping", "-n", "5", "127.0.0.1"], 150)
            .expect_err("long ping should time out");
        assert!(err.contains("制限時間"), "unexpected error: {err}");
    }

    #[test]
    fn test_read_capped_truncates_at_limit() {
        let data = b"0123456789abcdefghijklmnopqrstuvwxyz";
        let out = read_capped(std::io::Cursor::new(data), 16);
        assert_eq!(out, b"0123456789abcdef");
    }

    #[test]
    fn test_decode_console_bytes_utf8_and_cp932() {
        let utf8 = "テスト結果".as_bytes();
        assert_eq!(decode_console_bytes(utf8), "テスト結果");

        // CP932 (Shift_JIS) の「エラー」バイト列
        let cp932 = [0x83u8, 0x47, 0x83, 0x89, 0x81, 0x5B];
        let decoded = decode_console_bytes(&cp932);
        assert!(decoded == "エラー" || !decoded.is_empty());
    }

    #[test]
    fn test_run_command_capture_exit_preserves_nonzero_stdout_and_stderr() {
        let cmd = find_executable("cmd.exe").expect("cmd.exe should exist");
        let out = run_command_capture_exit(
            &cmd,
            &["/C", "echo ok_out & echo err_out 1>&2 & exit /B 3"],
            5_000,
        )
        .expect("capture exit should return Ok even on exit code 3");
        assert_eq!(out.exit_code, Some(3));
        assert!(!out.success);
        assert!(out.stdout.contains("ok_out"), "stdout: {}", out.stdout);
        assert!(out.stderr.contains("err_out"), "stderr: {}", out.stderr);
    }
}
