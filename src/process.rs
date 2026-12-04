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
    AssignProcessToJobObject, CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, CREATE_SUSPENDED, CloseHandle,
    CreateJobObjectW, CreateMutexW, CreateToolhelp32Snapshot, DWORD, ERROR_ALREADY_EXISTS,
    GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE, IsWindow,
    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, OpenThread, PostMessageW, ReleaseMutex, ResumeThread,
    SetInformationJobObject, TH32CS_SNAPTHREAD, THREAD_SUSPEND_RESUME, THREADENTRY32,
    Thread32First, Thread32Next, WAIT_ABANDONED, WAIT_OBJECT_0, WAIT_TIMEOUT, WaitForSingleObject,
};
use crate::gui::helpers::{HandleGuard, to_wide};
use crate::quota::{QuotaReport, parse_usage_json};

pub const REFRESH_TIMEOUT_MS: u64 = 45_000;
pub const QUOTA_TIMEOUT_MS: u64 = 20_000;
pub const WM_APP_CATALOG_UPDATED: u32 = crate::gui::ffi::WM_APP + 1;
pub const WM_APP_QUOTA_UPDATED: u32 = crate::gui::ffi::WM_APP + 2;

static QUOTA_FETCHING: AtomicBool = AtomicBool::new(false);
static LATEST_QUOTA_RESULT: Mutex<Option<Result<QuotaReport, String>>> = Mutex::new(None);
static LATEST_REFRESH_ERROR: Mutex<Option<String>> = Mutex::new(None);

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
            if candidate.exists() {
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

pub fn run_command_with_timeout(
    exe: &Path,
    args: &[&str],
    timeout_ms: u64,
) -> Result<String, String> {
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
        let mut buf = Vec::new();
        if let Some(mut s) = stdout_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
    });
    let err_handle = std::thread::spawn(move || -> Vec<u8> {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr_pipe {
            let _ = s.read_to_end(&mut buf);
        }
        buf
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
    let stdout_str = String::from_utf8_lossy(&stdout_bytes).into_owned();
    let stderr_str = String::from_utf8_lossy(&stderr_bytes).into_owned();

    if !status.success() {
        let detail = if !stderr_str.trim().is_empty() {
            stderr_str.trim().to_string()
        } else {
            stdout_str.trim().to_string()
        };
        return Err(format!(
            "{} がエラー終了しました ({}): {}",
            exe.display(),
            status,
            detail
        ));
    }

    if stdout_str.trim().is_empty() && !stderr_str.trim().is_empty() {
        Ok(stderr_str)
    } else {
        Ok(stdout_str)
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
        // 先行ワーカーが完了するまで待機（正常終了時は二重取得を回避、放棄時は引き継ぐ）
        let wait_ms = (REFRESH_TIMEOUT_MS + 15_000).min(DWORD::MAX as u64) as DWORD;
        let wait_res = unsafe { WaitForSingleObject(h_mutex, wait_ms) };
        match wait_res {
            WAIT_OBJECT_0 => {
                mutex_guard.owned = true;
                return Ok(());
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
        let mut err_buf = Vec::new();
        if let Some(mut stderr_pipe) = child.stderr.take() {
            let _ = stderr_pipe.read_to_end(&mut err_buf);
        }
        let success = child.wait().is_ok_and(|st| st.success());
        if !success {
            let msg = truncate_first_line(&String::from_utf8_lossy(&err_buf), 120);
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

fn fetch_quota_sync() -> Result<QuotaReport, String> {
    let agy_exe = find_executable("agy.exe")
        .ok_or_else(|| "agy.exe が PATH 上に見つかりません。".to_string())?;
    let out = run_command_with_timeout(
        &agy_exe,
        &["-p", "/usage", "--output-format", "json"],
        QUOTA_TIMEOUT_MS,
    )?;
    parse_usage_json(&out, current_unix_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
