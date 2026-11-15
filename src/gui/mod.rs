pub(crate) mod controls;
pub(crate) mod ffi;
pub(crate) mod helpers;
pub(crate) mod wndproc;

use std::ptr::null_mut;

use crate::app::AppState;
use crate::catalog::load_catalog_from_cache;
use crate::config::{load_config, resolve_data_paths};

use controls::find_dropped_combo_for_focus;
use ffi::*;
use helpers::{scale_dpi, show_error_dialog, to_wide};
use wndproc::{APP_STATE, get_handles_snapshot, wnd_proc};

const WINDOW_CLASS_NAME: &str = "AgyLauncherMainWindowClass";
const WINDOW_TITLE: &str = "agy-launcher";

struct MutexHandleGuard(HANDLE);

impl Drop for MutexHandleGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub fn run_gui() -> Result<(), String> {
    // 多重起動防止と既存ウィンドウの前面化
    let mutex_name = to_wide("Local\\AgyLauncherGuiMutex");
    let h_mutex = unsafe { CreateMutexW(null_mut(), 0, mutex_name.as_ptr()) };
    let _mutex_guard = MutexHandleGuard(h_mutex);
    if h_mutex != 0 && unsafe { GetLastError() == ERROR_ALREADY_EXISTS } {
        let cls = to_wide(WINDOW_CLASS_NAME);
        let title = to_wide(WINDOW_TITLE);
        let existing = unsafe { FindWindowW(cls.as_ptr(), title.as_ptr()) };
        if existing != 0 {
            unsafe {
                if IsIconic(existing) != 0 {
                    ShowWindow(existing, SW_RESTORE);
                }
                SetForegroundWindow(existing);
            }
            return Ok(());
        }
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as DWORD,
            dwICC: ICC_STANDARD_CLASSES,
        };
        InitCommonControlsEx(&raw const icc);
    }

    let data_paths = resolve_data_paths();
    let config = load_config(&data_paths.config_path);
    let catalog = load_catalog_from_cache(&data_paths.cache_path);

    APP_STATE.with(|cell| {
        *cell.borrow_mut() = Some(AppState::new(config, catalog, data_paths));
    });

    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let class_w = to_wide(WINDOW_CLASS_NAME);
    let title_w = to_wide(WINDOW_TITLE);

    let wc = WNDCLASSEXW {
        lpfnWndProc: Some(wnd_proc),
        hInstance: h_inst,
        hIcon: unsafe { LoadIconW(0, IDI_APPLICATION as *const u16) },
        hCursor: unsafe { LoadCursorW(0, IDC_ARROW as *const u16) },
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
        lpszClassName: class_w.as_ptr(),
        hIconSm: unsafe { LoadIconW(0, IDI_APPLICATION as *const u16) },
        ..Default::default()
    };

    if unsafe { RegisterClassExW(&raw const wc) } == 0 {
        return Err("ウィンドウクラスの登録に失敗しました。".to_string());
    }

    let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let sys_dpi = unsafe { GetDpiForSystem() };
    let client_w = scale_dpi(620, sys_dpi);
    let client_h = scale_dpi(480, sys_dpi);
    let mut win_rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        AdjustWindowRectExForDpi(&raw mut win_rect, style, 0, 0, sys_dpi);
    }

    let hwnd_main = unsafe {
        CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            win_rect.right - win_rect.left,
            win_rect.bottom - win_rect.top,
            0,
            0,
            h_inst,
            null_mut(),
        )
    };

    if hwnd_main == 0 {
        return Err("メインウィンドウの作成に失敗しました。".to_string());
    }

    unsafe {
        ShowWindow(hwnd_main, SW_SHOW);
        UpdateWindow(hwnd_main);
    }

    if let Some(handles) = get_handles_snapshot() {
        unsafe {
            SetFocus(handles.ws_combo);
        }
    }

    let mut msg = MSG::default();
    loop {
        let ret = unsafe { GetMessageW(&raw mut msg, 0, 0, 0) };
        if ret <= 0 {
            break;
        }

        // コンボボックスのドロップダウン展開中の Enter は確定・閉鎖のみ行い誤起動を防ぐ
        if msg.message == WM_KEYDOWN
            && msg.wParam == VK_RETURN
            && let Some(handles) = get_handles_snapshot()
        {
            let focus = unsafe { GetFocus() };
            if let Some(combo) = find_dropped_combo_for_focus(&handles, focus) {
                unsafe {
                    SendMessageW(combo, CB_SHOWDROPDOWN, 0, 0);
                }
                continue;
            }
        }

        // Esc キーでウィンドウを閉じる（ドロップダウン展開時は閉鎖に譲る）
        if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE {
            if let Some(handles) = get_handles_snapshot() {
                let focus = unsafe { GetFocus() };
                if let Some(combo) = find_dropped_combo_for_focus(&handles, focus) {
                    unsafe {
                        SendMessageW(combo, CB_SHOWDROPDOWN, 0, 0);
                    }
                    continue;
                }
            }
            unsafe {
                PostMessageW(hwnd_main, WM_CLOSE, 0, 0);
            }
            continue;
        }

        if unsafe { IsDialogMessageW(hwnd_main, &raw mut msg) } == 0 {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
    }

    Ok(())
}

pub fn show_fatal_error(title: &str, msg: &str) {
    show_error_dialog(0, title, msg);
}
