pub(crate) mod about;
pub(crate) mod actions;
pub(crate) mod controls;
pub(crate) mod ffi;
pub(crate) mod helpers;
pub(crate) mod maintenance_actions;
pub(crate) mod modal;
pub(crate) mod plugin_actions;
pub(crate) mod plugin_dialogs;
pub(crate) mod theme;
pub(crate) mod uia_notify;
pub(crate) mod wndproc;

use std::ptr::{null, null_mut};

use crate::app::AppState;
use crate::catalog::load_catalog_from_cache;
use crate::command::resolve_workspace_path_input;
use crate::config::{load_config, resolve_data_paths};

use controls::{
    DEFAULT_CLIENT_H, DEFAULT_CLIENT_W, IDC_MODEL_REFRESH, IDC_PLUGIN_REFRESH,
    find_dropped_combo_for_focus, is_combo_dropped, is_ctrl_a_target,
};
use ffi::*;
use helpers::{HandleGuard, move_focus_next_tab_item, scale_dpi, show_error_dialog, to_wide};
use wndproc::{APP_STATE, destroy_ui_resources, get_handles_snapshot, with_state, wnd_proc};

const WINDOW_CLASS_NAME: &str = "AgyLauncherMainWindowClass";
const WINDOW_TITLE: &str = "agy-launcher";
pub(crate) const COPYDATA_SET_WORKSPACE: usize = 0x4147_5957;

pub(crate) const fn main_window_style() -> DWORD {
    WS_OVERLAPPED
        | WS_CAPTION
        | WS_SYSMENU
        | WS_THICKFRAME
        | WS_MINIMIZEBOX
        | WS_MAXIMIZEBOX
        | WS_CLIPCHILDREN
}

fn create_main_menu() -> HMENU {
    let h_menu = unsafe { CreateMenu() };
    if h_menu == 0 {
        return 0;
    }
    let h_help = unsafe { CreatePopupMenu() };
    if h_help == 0 {
        unsafe {
            DestroyMenu(h_menu);
        }
        return 0;
    }
    let portal_label = to_wide("公開ポータルサイトを開く(&P)...");
    let releases_label = to_wide("ダウンロード・リリースページを開く(&R)...");
    let about_label = to_wide("バージョン情報(&A)...");
    let help_label = to_wide("ヘルプ(&H)");
    let ok_portal =
        unsafe { AppendMenuW(h_help, MF_STRING, IDM_HELP_PORTAL, portal_label.as_ptr()) };
    let ok_releases = unsafe {
        AppendMenuW(
            h_help,
            MF_STRING,
            IDM_HELP_RELEASES,
            releases_label.as_ptr(),
        )
    };
    let ok_sep = unsafe { AppendMenuW(h_help, MF_SEPARATOR, 0, null()) };
    let ok_about = unsafe { AppendMenuW(h_help, MF_STRING, IDM_HELP_ABOUT, about_label.as_ptr()) };
    let ok_popup = unsafe { AppendMenuW(h_menu, MF_POPUP, h_help as usize, help_label.as_ptr()) };
    if ok_portal == 0 || ok_releases == 0 || ok_sep == 0 || ok_about == 0 || ok_popup == 0 {
        unsafe {
            if ok_popup == 0 {
                DestroyMenu(h_help);
            }
            DestroyMenu(h_menu);
        }
        return 0;
    }
    h_menu
}

pub(super) fn is_key_down(vk: i32) -> bool {
    unsafe { (GetKeyState(vk) as u16 & 0x8000) != 0 }
}

pub(crate) fn clamp_window_rect_to_work_area(
    saved: (i32, i32, i32, i32),
    min_w: i32,
    min_h: i32,
    work: RECT,
) -> (i32, i32, i32, i32) {
    let (sx, sy, sw, sh) = saved;
    let work_w = (work.right - work.left).max(1);
    let work_h = (work.bottom - work.top).max(1);
    let eff_min_w = min_w.max(1).min(work_w);
    let eff_min_h = min_h.max(1).min(work_h);
    let clamped_w = sw.clamp(eff_min_w, work_w);
    let clamped_h = sh.clamp(eff_min_h, work_h);
    let max_x = (work.right - clamped_w).max(work.left);
    let max_y = (work.bottom - clamped_h).max(work.top);
    (
        sx.clamp(work.left, max_x),
        sy.clamp(work.top, max_y),
        clamped_w,
        clamped_h,
    )
}

fn resolve_initial_window_rect(
    saved: (Option<i32>, Option<i32>, Option<i32>, Option<i32>),
    default_w: i32,
    default_h: i32,
    min_w: i32,
    min_h: i32,
) -> (i32, i32, i32, i32) {
    if let (Some(sx), Some(sy), Some(sw), Some(sh)) = saved {
        let probe_w = sw.max(1);
        let probe_h = sh.max(1);
        let rc = RECT {
            left: sx,
            top: sy,
            right: sx.saturating_add(probe_w),
            bottom: sy.saturating_add(probe_h),
        };
        let h_mon = unsafe { MonitorFromRect(&raw const rc, MONITOR_DEFAULTTONEAREST) };
        if h_mon != 0 {
            let mut mi = MONITORINFO::default();
            if unsafe { GetMonitorInfoW(h_mon, &raw mut mi) } != 0 {
                return clamp_window_rect_to_work_area((sx, sy, sw, sh), min_w, min_h, mi.rcWork);
            }
        }
    }
    calc_centered_window_rect(default_w, default_h, min_w, min_h)
}

fn calc_centered_window_rect(
    win_w: i32,
    win_h: i32,
    min_w: i32,
    min_h: i32,
) -> (i32, i32, i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        GetCursorPos(&raw mut pt);
    }
    let h_mon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    if h_mon != 0 {
        let mut mi = MONITORINFO::default();
        if unsafe { GetMonitorInfoW(h_mon, &raw mut mi) } != 0 {
            let work = mi.rcWork;
            let work_w = (work.right - work.left).max(1);
            let work_h = (work.bottom - work.top).max(1);
            let eff_w = win_w.clamp(min_w.max(1).min(work_w), work_w);
            let eff_h = win_h.clamp(min_h.max(1).min(work_h), work_h);
            let raw_x = work.left + (work_w - eff_w) / 2;
            let raw_y = work.top + (work_h - eff_h) / 2;
            return clamp_window_rect_to_work_area(
                (raw_x, raw_y, eff_w, eff_h),
                min_w,
                min_h,
                work,
            );
        }
    }
    (CW_USEDEFAULT, CW_USEDEFAULT, win_w, win_h)
}

pub fn run_gui() -> Result<(), String> {
    let initial_ws = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .and_then(|a| resolve_workspace_path_input(&a));

    // 多重起動防止と既存ウィンドウの前面化（引数があれば WM_COPYDATA で引き継ぐ）
    let mutex_name = to_wide("Local\\AgyLauncherGuiMutex");
    let h_mutex = unsafe { CreateMutexW(null_mut(), 0, mutex_name.as_ptr()) };
    let _mutex_guard = HandleGuard(h_mutex);
    if h_mutex != 0 && unsafe { GetLastError() == ERROR_ALREADY_EXISTS } {
        let cls = to_wide(WINDOW_CLASS_NAME);
        let mut existing = 0;
        for attempt in 0..20 {
            existing = unsafe { FindWindowW(cls.as_ptr(), null()) };
            if existing != 0 {
                break;
            }
            if attempt < 19 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        if existing != 0 {
            if let Some(ref ws) = initial_ws {
                let wide = to_wide(ws);
                let bytes_len = wide.len().saturating_mul(std::mem::size_of::<u16>());
                if let Ok(cb_data) = DWORD::try_from(bytes_len) {
                    let cds = COPYDATASTRUCT {
                        dwData: COPYDATA_SET_WORKSPACE,
                        cbData: cb_data,
                        lpData: wide.as_ptr().cast_mut().cast::<std::ffi::c_void>(),
                    };
                    let mut send_res: usize = 0;
                    unsafe {
                        SendMessageTimeoutW(
                            existing,
                            WM_COPYDATA,
                            0,
                            (&raw const cds) as LPARAM,
                            SMTO_ABORTIFHUNG,
                            3_000,
                            &raw mut send_res,
                        );
                    }
                }
            }
            unsafe {
                if IsIconic(existing) != 0 {
                    ShowWindow(existing, SW_RESTORE);
                }
                let popup = GetLastActivePopup(existing);
                let target = if popup != 0 { popup } else { existing };
                SetForegroundWindow(target);
            }
        }
        return Ok(());
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as DWORD,
            dwICC: ICC_STANDARD_CLASSES | ICC_TAB_CLASSES | ICC_LISTVIEW_CLASSES,
        };
        InitCommonControlsEx(&raw const icc);
    }

    let data_paths = resolve_data_paths();
    let mut config = load_config(&data_paths.config_path);
    if let Some(ws) = initial_ws {
        config.push_workspace(&ws);
    }
    let saved_win_rect = (config.win_x, config.win_y, config.win_w, config.win_h);
    let start_maximized = config.win_maximized;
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
        hIcon: 0,
        hCursor: unsafe { LoadCursorW(0, IDC_ARROW as *const u16) },
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
        lpszClassName: class_w.as_ptr(),
        hIconSm: 0,
        ..Default::default()
    };

    if unsafe { RegisterClassExW(&raw const wc) } == 0 {
        destroy_ui_resources();
        APP_STATE.with(|cell| {
            let _ = cell.borrow_mut().take();
        });
        return Err("ウィンドウクラスの登録に失敗しました。".to_string());
    }

    let h_menu = create_main_menu();
    let style = main_window_style();
    let sys_dpi = unsafe { GetDpiForSystem() };
    let client_w = scale_dpi(DEFAULT_CLIENT_W, sys_dpi);
    let client_h = scale_dpi(DEFAULT_CLIENT_H, sys_dpi);
    let mut win_rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        AdjustWindowRectExForDpi(
            &raw mut win_rect,
            style,
            if h_menu != 0 { 1 } else { 0 },
            0,
            sys_dpi,
        );
    }
    let win_w_def = win_rect.right - win_rect.left;
    let win_h_def = win_rect.bottom - win_rect.top;
    let mut min_rect = RECT {
        left: 0,
        top: 0,
        right: scale_dpi(controls::MIN_CLIENT_W, sys_dpi),
        bottom: scale_dpi(controls::MIN_CLIENT_H, sys_dpi),
    };
    unsafe {
        AdjustWindowRectExForDpi(
            &raw mut min_rect,
            style,
            if h_menu != 0 { 1 } else { 0 },
            0,
            sys_dpi,
        );
    }
    let min_w = min_rect.right - min_rect.left;
    let min_h = min_rect.bottom - min_rect.top;
    let (win_x, win_y, win_w, win_h) =
        resolve_initial_window_rect(saved_win_rect, win_w_def, win_h_def, min_w, min_h);

    let hwnd_main = unsafe {
        CreateWindowExW(
            0,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            win_x,
            win_y,
            win_w,
            win_h,
            0,
            h_menu,
            h_inst,
            null_mut(),
        )
    };

    if hwnd_main == 0 {
        if h_menu != 0 {
            unsafe {
                DestroyMenu(h_menu);
            }
        }
        destroy_ui_resources();
        APP_STATE.with(|cell| {
            let _ = cell.borrow_mut().take();
        });
        return Err("メインウィンドウの作成に失敗しました。".to_string());
    }

    unsafe {
        ShowWindow(
            hwnd_main,
            if start_maximized {
                SW_SHOWMAXIMIZED
            } else {
                SW_SHOW
            },
        );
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

        let main_enabled = unsafe { IsWindowEnabled(hwnd_main) } != 0;

        // コンボボックスのドロップダウン展開中の Enter / Esc は通常ディスパッチに任せ誤起動・誤終了を防ぐ
        if main_enabled && msg.message == WM_KEYDOWN && matches!(msg.wParam, VK_RETURN | VK_ESCAPE)
        {
            if let Some(handles) = get_handles_snapshot() {
                let focus = unsafe { GetFocus() };
                if let Some(combo) = find_dropped_combo_for_focus(&handles, focus) {
                    unsafe {
                        TranslateMessage(&raw const msg);
                        DispatchMessageW(&raw const msg);
                        if is_combo_dropped(combo) {
                            SendMessageW(combo, CB_SHOWDROPDOWN, 0, 0);
                        }
                    }
                    continue;
                }
            }
            if msg.wParam == VK_ESCAPE
                && !is_key_down(VK_CONTROL)
                && !is_key_down(VK_MENU)
                && !is_key_down(VK_SHIFT)
            {
                unsafe {
                    PostMessageW(hwnd_main, WM_CLOSE, 0, 0);
                }
                continue;
            }
        }

        if main_enabled
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_TAB
            && is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && let Some(handles) = get_handles_snapshot()
        {
            let cur_tab = with_state(|s| s.active_tab).unwrap_or_default();
            let next_tab = if is_key_down(VK_SHIFT) {
                cur_tab.prev()
            } else {
                cur_tab.next()
            };
            if handles.tab_ctrl != 0 {
                unsafe {
                    SendMessageW(handles.tab_ctrl, TCM_SETCURSEL, next_tab.tab_index(), 0);
                }
            }
            plugin_actions::switch_active_tab(hwnd_main, next_tab, true);
            continue;
        }

        if main_enabled
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_TAB
            && !is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && let Some(handles) = get_handles_snapshot()
        {
            let focus = unsafe { GetFocus() };
            if focus != 0
                && (focus == handles.plugin_detail_edit
                    || focus == handles.preview_edit
                    || focus == handles.maint_output_edit)
            {
                move_focus_next_tab_item(hwnd_main, focus, is_key_down(VK_SHIFT));
                continue;
            }
        }

        if main_enabled
            && msg.message == WM_CHAR
            && msg.wParam == 0x09
            && let Some(handles) = get_handles_snapshot()
            && (msg.hwnd == handles.plugin_detail_edit
                || msg.hwnd == handles.preview_edit
                || msg.hwnd == handles.maint_output_edit)
        {
            continue;
        }

        if main_enabled
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_F5
            && !is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && !is_key_down(VK_SHIFT)
        {
            let refresh_id = match with_state(|s| s.active_tab).unwrap_or_default() {
                crate::app::ActiveTab::Launch => Some(IDC_MODEL_REFRESH),
                crate::app::ActiveTab::Plugins => Some(IDC_PLUGIN_REFRESH),
                crate::app::ActiveTab::Maintenance => None,
            };
            if let Some(cmd_id) = refresh_id {
                unsafe {
                    PostMessageW(hwnd_main, WM_COMMAND, cmd_id, 0);
                }
            }
            continue;
        }

        if main_enabled
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_A
            && is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && !is_key_down(VK_SHIFT)
            && let Some(handles) = get_handles_snapshot()
        {
            let focus = unsafe { GetFocus() };
            if is_ctrl_a_target(&handles, focus) {
                unsafe {
                    SendMessageW(focus, EM_SETSEL, 0, -1);
                }
                continue;
            }
        }

        if main_enabled
            && msg.message == WM_CHAR
            && msg.wParam == 0x01
            && let Some(handles) = get_handles_snapshot()
            && is_ctrl_a_target(&handles, msg.hwnd)
        {
            continue;
        }

        // Alt 単押し / F10 / Alt+H は IsDialogMessageW に横取りさせずメニューバーへ渡す
        let is_menu_key = (matches!(msg.message, WM_SYSKEYDOWN | WM_SYSKEYUP)
            && (msg.wParam == VK_MENU as usize || msg.wParam == VK_F10))
            || (msg.message == WM_SYSCHAR
                && (msg.wParam == b'h' as usize || msg.wParam == b'H' as usize));

        if is_menu_key || unsafe { IsDialogMessageW(hwnd_main, &raw mut msg) } == 0 {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
    }

    Ok(())
}

pub fn init_dll_search_policy() {
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

pub fn show_fatal_error(title: &str, msg: &str) {
    show_error_dialog(0, title, msg);
}

#[cfg(test)]
mod tests {
    use super::actions::{should_save_as_maximized, workspace_rect_to_screen};
    use super::clamp_window_rect_to_work_area;
    use super::ffi::{
        RECT, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED, SW_SHOWNORMAL, UINT, WPF_RESTORETOMAXIMIZED,
    };

    #[test]
    fn test_should_save_as_maximized() {
        assert!(should_save_as_maximized(SW_SHOWMAXIMIZED as UINT, 0));
        assert!(should_save_as_maximized(
            SW_SHOWMINIMIZED as UINT,
            WPF_RESTORETOMAXIMIZED
        ));
        assert!(!should_save_as_maximized(SW_SHOWMINIMIZED as UINT, 0));
        assert!(!should_save_as_maximized(
            SW_SHOWNORMAL as UINT,
            WPF_RESTORETOMAXIMIZED
        ));
    }

    #[test]
    fn test_workspace_rect_to_screen_offset() {
        // 上部40px・左部60pxにタスクバーがあるワークエリア
        let monitor = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let work = RECT {
            left: 60,
            top: 40,
            right: 1920,
            bottom: 1080,
        };
        let normal = RECT {
            left: 100,
            top: 200,
            right: 860,
            bottom: 940,
        };
        let screen = workspace_rect_to_screen(normal, work, monitor);
        assert_eq!(screen.left, 160);
        assert_eq!(screen.top, 240);
        assert_eq!(screen.right, 920);
        assert_eq!(screen.bottom, 980);
    }

    #[test]
    fn test_clamp_window_rect_to_narrow_work_area() {
        // ワークエリアが最小サイズ(660x700)より狭い場合でもパニックせず収まること
        let narrow_work = RECT {
            left: 40,
            top: 30,
            right: 540,
            bottom: 530,
        };
        let (x, y, w, h) =
            clamp_window_rect_to_work_area((-500, 9999, 800, 900), 660, 700, narrow_work);
        assert_eq!(w, 500);
        assert_eq!(h, 500);
        assert_eq!(x, 40);
        assert_eq!(y, 30);
    }
}
