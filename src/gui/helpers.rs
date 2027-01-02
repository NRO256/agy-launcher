use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{copy_nonoverlapping, null, null_mut};
use std::time::Duration;

use crate::command::resolve_workspace_path_input;

use super::ffi::*;
use super::modal::{ModalOpenGuard, is_main_window, schedule_pending_dialog_flush};

fn acquire_main_modal_guard(hwnd: HWND) -> Option<ModalOpenGuard> {
    if is_main_window(hwnd) {
        ModalOpenGuard::acquire()
    } else {
        None
    }
}

pub(crate) fn is_allowed_external_url(url: &str) -> bool {
    crate::command::is_valid_url(url, false)
}

pub(crate) fn to_wide<S: AsRef<OsStr>>(s: S) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

pub(crate) struct HandleGuard(pub(crate) HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

/// # Safety
/// `ptr` must be null or a valid null-terminated UTF-16 pointer.
pub(crate) unsafe fn from_wide_ptr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0;
    unsafe {
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        String::from_utf16_lossy(slice)
    }
}

pub(crate) fn get_window_text(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    let len = unsafe { SendMessageW(hwnd, WM_GETTEXTLENGTH, 0, 0) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = unsafe { SendMessageW(hwnd, WM_GETTEXT, buf.len(), buf.as_mut_ptr() as LPARAM) };
    if copied <= 0 {
        return String::new();
    }
    let n = (copied as usize).min(buf.len());
    String::from_utf16_lossy(&buf[..n])
}

pub(crate) fn get_combo_item_text(hwnd_combo: HWND, idx: usize) -> Option<String> {
    if hwnd_combo == 0 {
        return None;
    }
    let len = unsafe { SendMessageW(hwnd_combo, CB_GETLBTEXTLEN, idx, 0) };
    if len == CB_ERR || len < 0 {
        return None;
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = unsafe { SendMessageW(hwnd_combo, CB_GETLBTEXT, idx, buf.as_mut_ptr() as LPARAM) };
    if copied == CB_ERR || copied < 0 {
        return None;
    }
    let n = (copied as usize).min(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
}

pub(crate) fn set_window_text(hwnd: HWND, text: &str) {
    if hwnd == 0 {
        return;
    }
    let wide = to_wide(text);
    unsafe {
        SendMessageW(hwnd, WM_SETTEXT, 0, wide.as_ptr() as LPARAM);
    }
}

pub(crate) fn show_error_dialog(hwnd: HWND, title: &str, msg: &str) {
    let guard = acquire_main_modal_guard(hwnd);
    let t = to_wide(title);
    let m = to_wide(msg);
    unsafe {
        MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
    if let Some(g) = guard {
        drop(g);
        schedule_pending_dialog_flush(hwnd);
    }
}

pub(crate) fn open_external_url(hwnd: HWND, title: &str, url: &str) {
    if !is_allowed_external_url(url) {
        show_error_dialog(
            hwnd,
            title,
            &format!("許可されていない URL スキームのため開けませんでした:\n{url}"),
        );
        return;
    }
    let verb = to_wide("open");
    let target = to_wide(url);
    let res = unsafe {
        ShellExecuteW(
            hwnd,
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if res <= 32 {
        show_error_dialog(
            hwnd,
            title,
            &format!("URL をブラウザで開けませんでした:\n{url}"),
        );
    }
}

pub(crate) fn ask_confirm_default_no(hwnd: HWND, title: &str, msg: &str) -> bool {
    let guard = acquire_main_modal_guard(hwnd);
    let t = to_wide(title);
    let m = to_wide(msg);
    let res = unsafe {
        MessageBoxW(
            hwnd,
            m.as_ptr(),
            t.as_ptr(),
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    if let Some(g) = guard {
        drop(g);
        schedule_pending_dialog_flush(hwnd);
    }
    res == IDYES
}

pub(crate) fn calc_modal_pos(parent: HWND, win_w: i32, win_h: i32) -> (i32, i32) {
    let mut parent_rc = RECT::default();
    let has_parent_rc = parent != 0 && unsafe { GetWindowRect(parent, &raw mut parent_rc) } != 0;

    let h_mon = if parent != 0 {
        unsafe { MonitorFromWindow(parent, MONITOR_DEFAULTTONEAREST) }
    } else {
        0
    };
    let mut mi = MONITORINFO::default();
    let has_mon = h_mon != 0 && unsafe { GetMonitorInfoW(h_mon, &raw mut mi) } != 0;

    if has_parent_rc && has_mon {
        let work = mi.rcWork;
        let center_x = parent_rc.left + (parent_rc.right - parent_rc.left - win_w) / 2;
        let center_y = parent_rc.top + (parent_rc.bottom - parent_rc.top - win_h) / 2;
        let max_x = (work.right - win_w).max(work.left);
        let max_y = (work.bottom - win_h).max(work.top);
        return (
            center_x.clamp(work.left, max_x),
            center_y.clamp(work.top, max_y),
        );
    }

    if has_mon {
        let work = mi.rcWork;
        let raw_x = work.left + (work.right - work.left - win_w) / 2;
        let raw_y = work.top + (work.bottom - work.top - win_h) / 2;
        let max_x = (work.right - win_w).max(work.left);
        let max_y = (work.bottom - win_h).max(work.top);
        return (raw_x.clamp(work.left, max_x), raw_y.clamp(work.top, max_y));
    }

    (CW_USEDEFAULT, CW_USEDEFAULT)
}

pub(crate) fn get_window_dpi(hwnd: HWND) -> u32 {
    if hwnd != 0 {
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        if dpi != 0 {
            return dpi;
        }
    }
    96
}

pub(crate) fn scale_dpi(px_at_96: i32, dpi: u32) -> i32 {
    let safe_dpi = if dpi == 0 { 96 } else { dpi } as i64;
    let round = if px_at_96 >= 0 { 48 } else { -48 };
    ((px_at_96 as i64 * safe_dpi + round) / 96) as i32
}

pub(crate) fn move_focus_next_tab_item(
    hwnd_dialog: HWND,
    hwnd_current: HWND,
    previous: bool,
) -> bool {
    if hwnd_dialog == 0 || hwnd_current == 0 {
        return false;
    }
    let next = unsafe { GetNextDlgTabItem(hwnd_dialog, hwnd_current, i32::from(previous)) };
    if next != 0 && next != hwnd_current {
        unsafe {
            SetFocus(next);
        }
        true
    } else {
        false
    }
}

struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

struct GlobalMemGuard(HANDLE);

impl Drop for GlobalMemGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                GlobalFree(self.0);
            }
        }
    }
}

pub(crate) fn copy_text_to_clipboard(hwnd: HWND, text: &str) -> Result<(), String> {
    let wide = to_wide(text);
    let bytes_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        let mut opened = false;
        for attempt in 0..3 {
            if OpenClipboard(hwnd) != 0 {
                opened = true;
                break;
            }
            if attempt < 2 {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
        if !opened {
            return Err("クリップボードを開けませんでした。".to_string());
        }
        let _clipboard_guard = ClipboardGuard;
        EmptyClipboard();

        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes_len);
        if h_mem == 0 {
            return Err("クリップボード用メモリ確保に失敗しました。".to_string());
        }
        let mut mem_guard = GlobalMemGuard(h_mem);

        let ptr = GlobalLock(h_mem);
        if ptr.is_null() {
            return Err("クリップボード用メモリのロックに失敗しました。".to_string());
        }
        copy_nonoverlapping(wide.as_ptr(), ptr.cast::<u16>(), wide.len());
        GlobalUnlock(h_mem);

        if SetClipboardData(CF_UNICODETEXT, h_mem) == 0 {
            return Err("クリップボードへの設定に失敗しました。".to_string());
        }
        // SetClipboardData 成功後はクリップボードがメモリ所有権を引き継ぐため解放しない
        mem_guard.0 = 0;
    }
    Ok(())
}

struct ComUninitGuard(bool);

impl Drop for ComUninitGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

struct FileOpenDialogGuard(*mut IFileOpenDialog);

impl Drop for FileOpenDialogGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ((*(*self.0).lpVtbl).Release)(self.0.cast());
            }
        }
    }
}

struct ShellItemGuard(*mut IShellItem);

impl Drop for ShellItemGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                ((*(*self.0).lpVtbl).Release)(self.0.cast());
            }
        }
    }
}

pub(crate) fn pick_folder_dialog(
    hwnd_owner: HWND,
    initial_dir: Option<&str>,
) -> Result<Option<String>, String> {
    pick_folder_dialog_with_title(hwnd_owner, "ワークスペースのフォルダを選択", initial_dir)
}

pub(crate) fn pick_folder_dialog_with_title(
    hwnd_owner: HWND,
    dialog_title: &str,
    initial_dir: Option<&str>,
) -> Result<Option<String>, String> {
    let guard = acquire_main_modal_guard(hwnd_owner);
    let result = pick_folder_dialog_inner(hwnd_owner, dialog_title, initial_dir);
    if let Some(g) = guard {
        drop(g);
        schedule_pending_dialog_flush(hwnd_owner);
    }
    result
}

fn pick_folder_dialog_inner(
    hwnd_owner: HWND,
    dialog_title: &str,
    initial_dir: Option<&str>,
) -> Result<Option<String>, String> {
    let hr_init = unsafe { CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED) };
    let need_uninit = if hr_init >= 0 {
        true
    } else if hr_init == RPC_E_CHANGED_MODE {
        false
    } else {
        return Err(format!("COM初期化に失敗しました: 0x{hr_init:08X}"));
    };
    let _com_guard = ComUninitGuard(need_uninit);

    let clsid = CLSID_FILE_OPEN_DIALOG;
    let iid = IID_IFILE_OPEN_DIALOG;
    let mut raw_dialog: *mut std::ffi::c_void = null_mut();
    let hr_create = unsafe {
        CoCreateInstance(
            &raw const clsid,
            null_mut(),
            CLSCTX_INPROC_SERVER,
            &raw const iid,
            &raw mut raw_dialog,
        )
    };
    if hr_create < 0 || raw_dialog.is_null() {
        return Err(format!(
            "フォルダ選択ダイアログの作成に失敗しました: 0x{hr_create:08X}"
        ));
    }
    let dialog = FileOpenDialogGuard(raw_dialog.cast::<IFileOpenDialog>());

    unsafe {
        let mut opts: DWORD = 0;
        let hr_get = ((*(*dialog.0).lpVtbl).GetOptions)(dialog.0.cast(), &raw mut opts);
        if hr_get >= 0 {
            let new_opts =
                opts | FOS_NOCHANGEDIR | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
            ((*(*dialog.0).lpVtbl).SetOptions)(dialog.0.cast(), new_opts);
        }
        if let Some(dir) = initial_dir.and_then(resolve_workspace_path_input) {
            let dir_w = to_wide(&dir);
            let iid_item = IID_ISHELL_ITEM;
            let mut raw_folder: *mut std::ffi::c_void = null_mut();
            let hr_item = SHCreateItemFromParsingName(
                dir_w.as_ptr(),
                null_mut(),
                &raw const iid_item,
                &raw mut raw_folder,
            );
            if hr_item >= 0 && !raw_folder.is_null() {
                let folder_item = ShellItemGuard(raw_folder.cast::<IShellItem>());
                let _ = ((*(*dialog.0).lpVtbl).SetFolder)(dialog.0.cast(), folder_item.0);
            }
        }
        let title = to_wide(dialog_title);
        ((*(*dialog.0).lpVtbl).SetTitle)(dialog.0.cast(), title.as_ptr());

        let hr_show = ((*(*dialog.0).lpVtbl).Show)(dialog.0.cast(), hwnd_owner);
        if hr_show == HRESULT_CANCELLED {
            return Ok(None);
        }
        if hr_show < 0 {
            return Err(format!("フォルダ選択ダイアログ表示エラー: 0x{hr_show:08X}"));
        }

        let mut raw_item: *mut IShellItem = null_mut();
        let hr_res = ((*(*dialog.0).lpVtbl).GetResult)(dialog.0.cast(), &raw mut raw_item);
        if hr_res < 0 || raw_item.is_null() {
            return Err("選択されたフォルダの取得に失敗しました。".to_string());
        }
        let item = ShellItemGuard(raw_item);

        let mut path_ptr: *mut u16 = null_mut();
        let hr_name = ((*(*item.0).lpVtbl).GetDisplayName)(
            item.0.cast(),
            SIGDN_FILESYSPATH,
            &raw mut path_ptr,
        );
        if hr_name < 0 || path_ptr.is_null() {
            return Err("選択パスの変換に失敗しました。".to_string());
        }
        let path = from_wide_ptr(path_ptr);
        CoTaskMemFree(path_ptr.cast());
        Ok(Some(path))
    }
}

#[cfg(test)]
mod tests {
    use super::is_allowed_external_url;

    #[test]
    fn test_is_allowed_external_url() {
        assert!(is_allowed_external_url("https://nro256.github.io/portal/"));
        assert!(is_allowed_external_url(
            "HTTPS://github.com/NRO256/agy-launcher/releases"
        ));
        assert!(!is_allowed_external_url("https:///"));
        assert!(!is_allowed_external_url("https://:443/path"));
        assert!(!is_allowed_external_url("https://example.com/a b"));
        assert!(!is_allowed_external_url("https://example.com/\"x\""));
        assert!(!is_allowed_external_url("https://example.com/\n"));
        assert!(!is_allowed_external_url("http://example.com"));
        assert!(!is_allowed_external_url("file:///C:/Windows/win.ini"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
        assert!(!is_allowed_external_url(""));
    }
}
