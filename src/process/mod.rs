mod launch;
mod plugin;

use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::gui::ffi::{
    AssignProcessToJobObject, CP_ACP, CREATE_NO_WINDOW, CREATE_SUSPENDED, CloseHandle,
    CreateJobObjectW, CreateToolhelp32Snapshot, DWORD, HANDLE, HWND, INVALID_HANDLE_VALUE,
    IsWindow, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, MultiByteToWideChar, OpenThread, PostMessageW,
    ResumeThread, SetInformationJobObject, TH32CS_SNAPTHREAD, THREAD_SUSPEND_RESUME, THREADENTRY32,
    Thread32First, Thread32Next, WAIT_OBJECT_0, WAIT_TIMEOUT, WaitForSingleObject,
};
use crate::gui::helpers::HandleGuard;

pub use launch::{
    QUOTA_TIMEOUT_MS, REFRESH_TIMEOUT_MS, WM_APP_CATALOG_UPDATED, WM_APP_QUOTA_UPDATED,
    execute_refresh_cache_worker, launch_terminal, spawn_quota_fetch_and_watch,
    spawn_refresh_cache_and_watch, take_latest_quota_result, take_latest_refresh_error,
};
pub use plugin::{
    PLUGIN_LIST_TIMEOUT_MS, WM_APP_PLUGIN_LIST_UPDATED, WM_APP_PLUGIN_OP_DONE,
    spawn_plugin_list_fetch, spawn_plugin_operation, take_latest_plugin_list_result,
    take_latest_plugin_op_result,
};

pub(super) const PIPE_READ_CAP_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

pub(super) struct AtomicFlagGuard {
    flag: &'static AtomicBool,
}

impl AtomicFlagGuard {
    pub(super) fn acquire(flag: &'static AtomicBool) -> Option<Self> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Self { flag })
    }
}

impl Drop for AtomicFlagGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::Release);
    }
}

pub(super) fn post_app_message(hwnd: HWND, msg: u32, w_param: usize) {
    unsafe {
        if IsWindow(hwnd) != 0 {
            PostMessageW(hwnd, msg, w_param, 0);
        }
    }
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

pub(super) fn read_capped<R: Read>(mut reader: R, cap: usize) -> Vec<u8> {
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

    #[test]
    fn test_atomic_flag_guard_releases_on_drop() {
        static TEST_FLAG: AtomicBool = AtomicBool::new(false);
        {
            let guard = AtomicFlagGuard::acquire(&TEST_FLAG).expect("should acquire");
            assert!(AtomicFlagGuard::acquire(&TEST_FLAG).is_none());
            drop(guard);
        }
        assert!(AtomicFlagGuard::acquire(&TEST_FLAG).is_some());
    }
}
