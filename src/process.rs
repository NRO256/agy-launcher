use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::catalog::{
    CatalogSource, build_catalog, parse_help_choices, parse_models_tsv, serialize_cache,
};
use crate::command::{
    LaunchSpec, build_agy_args, build_pwsh_script, build_wt_args, encode_utf16le_base64,
};
use crate::config::atomic_write_file;
use crate::gui::ffi::{
    AssignProcessToJobObject, CREATE_NEW_CONSOLE, CREATE_NO_WINDOW, CloseHandle, CreateJobObjectW,
    CreateMutexW, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, IsWindow,
    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, PostMessageW, ReleaseMutex, SetInformationJobObject,
    WAIT_ABANDONED, WAIT_OBJECT_0, WaitForSingleObject,
};

pub const REFRESH_TIMEOUT_MS: u64 = 45_000;
pub const WM_APP_CATALOG_UPDATED: u32 = crate::gui::ffi::WM_APP + 1;

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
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

    if name.eq_ignore_ascii_case("agy.exe")
        && let Some(local_app) = std::env::var_os("LOCALAPPDATA")
    {
        let candidate = PathBuf::from(local_app)
            .join("agy")
            .join("bin")
            .join("agy.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if name.eq_ignore_ascii_case("wt.exe")
        && let Some(local_app) = std::env::var_os("LOCALAPPDATA")
    {
        let candidate = PathBuf::from(local_app)
            .join("Microsoft")
            .join("WindowsApps")
            .join("wt.exe");
        if candidate.exists() {
            return Some(candidate);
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
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("{} の起動に失敗しました: {e}", exe.display()))?;

    let _job = create_kill_on_close_job().inspect(|job| {
        let proc_handle = child.as_raw_handle() as HANDLE;
        unsafe {
            AssignProcessToJobObject(job.0, proc_handle);
        }
    });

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

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Ok(st),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(format!(
                        "{} が制限時間（{}秒）内に完了しませんでした。",
                        exe.display(),
                        timeout_ms / 1000
                    ));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                let _ = child.kill();
                break Err(format!("プロセス待機エラー: {e}"));
            }
        }
    }?;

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
    let mutex_name: Vec<u16> = "Local\\AgyLauncherRefreshMutex\0".encode_utf16().collect();
    let h_mutex = unsafe { CreateMutexW(std::ptr::null_mut(), 0, mutex_name.as_ptr()) };
    if h_mutex == 0 {
        return Err("更新排他ミューテックスの作成に失敗しました。".to_string());
    }
    let mut mutex_guard = OwnedMutexGuard {
        handle: h_mutex,
        owned: false,
    };

    let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
    if already_exists {
        // 先行ワーカーが完了するまで待機してから終了（二重取得を回避）
        let wait_res = unsafe { WaitForSingleObject(h_mutex, REFRESH_TIMEOUT_MS as u32) };
        if wait_res == WAIT_OBJECT_0 || wait_res == WAIT_ABANDONED {
            mutex_guard.owned = true;
        }
        return Ok(());
    }

    let wait_res = unsafe { WaitForSingleObject(h_mutex, 5_000) };
    if wait_res != WAIT_OBJECT_0 && wait_res != WAIT_ABANDONED {
        return Ok(());
    }
    mutex_guard.owned = true;

    let agy_exe = find_executable("agy.exe")
        .ok_or_else(|| "agy.exe が PATH 上に見つかりません。".to_string())?;

    let models_out = run_command_with_timeout(&agy_exe, &["models"], REFRESH_TIMEOUT_MS)?;
    let entries = parse_models_tsv(&models_out);
    if entries.is_empty() {
        return Err("agy models から有効なモデル一覧を取得できませんでした。".to_string());
    }

    let help_out = run_command_with_timeout(&agy_exe, &["--help"], 10_000).unwrap_or_default();
    let (help_efforts, help_modes) = parse_help_choices(&help_out);

    // パース妥当性を検証
    let now = current_unix_secs();
    let _catalog = build_catalog(
        &entries,
        help_efforts.clone(),
        help_modes.clone(),
        now,
        CatalogSource::Live,
    );

    let cache_text = serialize_cache(&entries, &help_efforts, &help_modes, now);
    atomic_write_file(cache_path, &cache_text)?;
    Ok(())
}

pub fn spawn_refresh_cache_and_watch(hwnd: HWND) {
    let Ok(exe_path) = std::env::current_exe() else {
        return;
    };
    let Ok(mut child) = Command::new(&exe_path)
        .arg("--refresh-cache")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        unsafe {
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_APP_CATALOG_UPDATED, 0, 0);
            }
        }
        return;
    };

    std::thread::spawn(move || {
        let success = match child.wait() {
            Ok(st) => st.success(),
            Err(_) => false,
        };
        unsafe {
            if IsWindow(hwnd) != 0 {
                PostMessageW(hwnd, WM_APP_CATALOG_UPDATED, if success { 1 } else { 0 }, 0);
            }
        }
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
    let cd_in_script = if has_semicolon {
        Some(spec.workspace.as_str())
    } else {
        None
    };

    let agy_str = agy_exe.to_string_lossy();
    let script = build_pwsh_script(&agy_str, &agy_args, cd_in_script);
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
