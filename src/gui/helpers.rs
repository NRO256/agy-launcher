use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{copy_nonoverlapping, null_mut};

use super::ffi::*;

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
    String::from_utf16_lossy(&buf[..(copied as usize)])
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
    let t = to_wide(title);
    let m = to_wide(msg);
    unsafe {
        MessageBoxW(hwnd, m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

pub(crate) fn ask_confirm_default_no(hwnd: HWND, title: &str, msg: &str) -> bool {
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
    res == IDYES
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
    ((px_at_96 as i64 * dpi as i64) + 48) as i32 / 96
}

pub(crate) fn create_ui_font(dpi: u32) -> HFONT {
    let height = -scale_dpi(15, dpi);
    for face in ["BIZ UDゴシック", "Yu Gothic UI", "Segoe UI"] {
        let mut lf = LOGFONTW {
            lfHeight: height,
            lfWeight: FW_NORMAL,
            lfCharSet: DEFAULT_CHARSET,
            lfOutPrecision: OUT_DEFAULT_PRECIS,
            lfClipPrecision: CLIP_DEFAULT_PRECIS,
            lfQuality: CLEARTYPE_QUALITY,
            lfPitchAndFamily: DEFAULT_PITCH,
            ..Default::default()
        };
        let max_chars = lf.lfFaceName.len() - 1;
        for (dst, unit) in lf.lfFaceName[..max_chars]
            .iter_mut()
            .zip(face.encode_utf16())
        {
            *dst = unit;
        }
        let h_font = unsafe { CreateFontIndirectW(&raw const lf) };
        if h_font != 0 {
            return h_font;
        }
    }
    0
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
        if OpenClipboard(hwnd) == 0 {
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

pub(crate) fn pick_folder_dialog(hwnd_owner: HWND) -> Result<Option<String>, String> {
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
            let new_opts = opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST;
            ((*(*dialog.0).lpVtbl).SetOptions)(dialog.0.cast(), new_opts);
        }
        let title = to_wide("ワークスペースのフォルダを選択");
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
