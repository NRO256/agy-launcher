use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};
use std::sync::Once;

use super::ffi::*;
use super::helpers::{
    copy_text_to_clipboard, get_window_dpi, scale_dpi, show_error_dialog, to_wide,
};
use super::theme::create_ui_font;

const ABOUT_WINDOW_CLASS: &str = "AgyLauncherAboutDialogClass";
const ABOUT_TITLE: &str = "バージョン情報";

pub(crate) const APP_NAME: &str = "agy-launcher";
pub(crate) const APP_AUTHOR: &str = "NRO / Antigravity";
pub(crate) const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub(crate) const APP_DOWNLOAD_URL: &str = "https://github.com/NRO256/agy-launcher/releases";

const IDC_ABOUT_INFO_EDIT: usize = 3001;
const IDC_ABOUT_OPEN_URL: usize = 3002;
const IDC_ABOUT_COPY_URL: usize = 3003;
const IDC_ABOUT_CLOSE: usize = 3004;

const ABOUT_CLIENT_W: i32 = 480;
const ABOUT_CLIENT_H: i32 = 176;

static REGISTER_ABOUT_CLASS: Once = Once::new();

struct AboutDialogState {
    closed: Cell<bool>,
}

/// バージョン情報ダイアログに表示する 4 項目（ソフトウェア名・作成者・バージョン・ダウンロード先）を生成する。
pub(crate) fn format_about_info_text() -> String {
    format!(
        "ソフトウェア名: {APP_NAME}\r\n作成者: {APP_AUTHOR}\r\nバージョン: {APP_VERSION}\r\nダウンロード先: {APP_DOWNLOAD_URL}"
    )
}

fn calc_modal_pos(parent: HWND, win_w: i32, win_h: i32) -> (i32, i32) {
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

unsafe extern "system" fn about_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let result = catch_unwind(AssertUnwindSafe(|| {
        handle_about_message(hwnd, msg, w_param, l_param)
    }));
    match result {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn mark_about_closed(hwnd: HWND) {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const AboutDialogState;
    if !ptr.is_null() {
        unsafe {
            (*ptr).closed.set(true);
        }
    }
}

fn open_download_url(hwnd: HWND) {
    let verb = to_wide("open");
    let url = to_wide(APP_DOWNLOAD_URL);
    let res = unsafe {
        ShellExecuteW(
            hwnd,
            verb.as_ptr(),
            url.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if res <= 32 {
        show_error_dialog(
            hwnd,
            ABOUT_TITLE,
            "ダウンロード先 URL をブラウザで開けませんでした。",
        );
    }
}

fn copy_download_url(hwnd: HWND) {
    match copy_text_to_clipboard(hwnd, APP_DOWNLOAD_URL) {
        Ok(()) => {
            let title = to_wide(ABOUT_TITLE);
            let msg = to_wide("ダウンロード先 URL をクリップボードにコピーしました。");
            unsafe {
                MessageBoxW(
                    hwnd,
                    msg.as_ptr(),
                    title.as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
        }
        Err(err) => show_error_dialog(hwnd, ABOUT_TITLE, &err),
    }
}

fn handle_about_message(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    match msg {
        DM_GETDEFID => (DC_HASDEFID << 16) | (IDC_ABOUT_CLOSE as LRESULT),
        WM_COMMAND => {
            let ctrl_id = w_param & 0xFFFF;
            let notify = ((w_param >> 16) & 0xFFFF) as u16;
            match (ctrl_id, notify) {
                (IDC_ABOUT_OPEN_URL, BN_CLICKED) => open_download_url(hwnd),
                (IDC_ABOUT_COPY_URL, BN_CLICKED) => copy_download_url(hwnd),
                (IDC_ABOUT_CLOSE, BN_CLICKED) | (IDOK, _) | (IDCANCEL, _) => {
                    mark_about_closed(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            mark_about_closed(hwnd);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

struct AboutDialogCtx {
    parent: HWND,
    h_inst: HINSTANCE,
    font: HFONT,
}

impl AboutDialogCtx {
    fn create_child(
        &self,
        ex_style: DWORD,
        class_name: &str,
        text: &str,
        style: DWORD,
        rect: (i32, i32, i32, i32),
        id: usize,
    ) -> HWND {
        let cls = to_wide(class_name);
        let txt = to_wide(text);
        let child = unsafe {
            CreateWindowExW(
                ex_style,
                cls.as_ptr(),
                txt.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                rect.0,
                rect.1,
                rect.2,
                rect.3,
                self.parent,
                id as HMENU,
                self.h_inst,
                null_mut(),
            )
        };
        if child != 0 && self.font != 0 {
            unsafe {
                SendMessageW(child, WM_SETFONT, self.font as WPARAM, 1);
            }
        }
        child
    }
}

pub(crate) fn show_about_dialog(parent: HWND) {
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let class_w = to_wide(ABOUT_WINDOW_CLASS);

    REGISTER_ABOUT_CLASS.call_once(|| {
        let wc = WNDCLASSEXW {
            lpfnWndProc: Some(about_wnd_proc),
            hInstance: h_inst,
            hCursor: unsafe { LoadCursorW(0, IDC_ARROW as *const u16) },
            hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
            lpszClassName: class_w.as_ptr(),
            ..Default::default()
        };
        unsafe {
            let _ = RegisterClassExW(&raw const wc);
        }
    });

    let prev_focus = unsafe { GetFocus() };
    let dpi = get_window_dpi(parent);
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex_style = WS_EX_DLGMODALFRAME;

    let client_w = scale_dpi(ABOUT_CLIENT_W, dpi);
    let client_h = scale_dpi(ABOUT_CLIENT_H, dpi);
    let mut win_rect = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    unsafe {
        AdjustWindowRectExForDpi(&raw mut win_rect, style, 0, ex_style, dpi);
    }
    let win_w = win_rect.right - win_rect.left;
    let win_h = win_rect.bottom - win_rect.top;
    let (win_x, win_y) = calc_modal_pos(parent, win_w, win_h);

    let title_w = to_wide(ABOUT_TITLE);
    let dlg = unsafe {
        CreateWindowExW(
            ex_style,
            class_w.as_ptr(),
            title_w.as_ptr(),
            style,
            win_x,
            win_y,
            win_w,
            win_h,
            parent,
            0,
            h_inst,
            null_mut(),
        )
    };
    if dlg == 0 {
        return;
    }

    let h_font = create_ui_font(dpi);
    let s = |v: i32| scale_dpi(v, dpi);
    let margin = s(14);
    let info_w = client_w - margin * 2;
    let info_h = s(104);
    let btn_y = margin + info_h + s(12);
    let btn_h = s(30);
    let btn_gap = s(8);
    let open_w = s(174);
    let copy_w = s(112);
    let close_w = s(96);

    let ctx = AboutDialogCtx {
        parent: dlg,
        h_inst,
        font: h_font,
    };
    let info_text = format_about_info_text();
    let info_edit = ctx.create_child(
        WS_EX_CLIENTEDGE,
        "EDIT",
        &info_text,
        WS_TABSTOP | ES_MULTILINE | ES_READONLY | ES_AUTOHSCROLL,
        (margin, margin, info_w, info_h),
        IDC_ABOUT_INFO_EDIT,
    );
    let _open_btn = ctx.create_child(
        0,
        "BUTTON",
        "ダウンロード先を開く(&D)",
        WS_TABSTOP | BS_PUSHBUTTON,
        (margin, btn_y, open_w, btn_h),
        IDC_ABOUT_OPEN_URL,
    );
    let _copy_btn = ctx.create_child(
        0,
        "BUTTON",
        "URLコピー(&C)",
        WS_TABSTOP | BS_PUSHBUTTON,
        (margin + open_w + btn_gap, btn_y, copy_w, btn_h),
        IDC_ABOUT_COPY_URL,
    );
    let _close_btn = ctx.create_child(
        0,
        "BUTTON",
        "閉じる(&X)",
        WS_TABSTOP | BS_DEFPUSHBUTTON,
        (client_w - margin - close_w, btn_y, close_w, btn_h),
        IDC_ABOUT_CLOSE,
    );

    let state = AboutDialogState {
        closed: Cell::new(false),
    };
    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&raw const state) as isize);
        if parent != 0 {
            EnableWindow(parent, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        UpdateWindow(dlg);
        if info_edit != 0 {
            SetFocus(info_edit);
            SendMessageW(info_edit, EM_SETSEL, 0, 0);
        }
    }

    let mut msg = MSG::default();
    let mut quit_code: Option<i32> = None;
    while !state.closed.get() {
        let ret = unsafe { GetMessageW(&raw mut msg, 0, 0, 0) };
        if ret == 0 {
            quit_code = Some(msg.wParam as i32);
            break;
        }
        if ret < 0 {
            break;
        }
        if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE {
            break;
        }
        if unsafe { IsDialogMessageW(dlg, &raw mut msg) } == 0 {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
    }

    // モーダル終了手順: 親を再有効化してから自身を破棄し、前面化・フォーカス復元・WM_QUIT再送を行う
    unsafe {
        if parent != 0 {
            EnableWindow(parent, 1);
        }
        SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
        DestroyWindow(dlg);
        if h_font != 0 {
            DeleteObject(h_font);
        }
        if parent != 0 && IsWindow(parent) != 0 {
            SetForegroundWindow(parent);
        }
        if prev_focus != 0 && IsWindow(prev_focus) != 0 {
            SetFocus(prev_focus);
        }
        if let Some(code) = quit_code {
            PostQuitMessage(code);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn extract_access_key(label: &str) -> Option<char> {
        let mut chars = label.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '&' {
                match chars.peek().copied() {
                    Some('&') => {
                        chars.next();
                    }
                    Some(k) if k.is_ascii_alphanumeric() => {
                        return Some(k.to_ascii_uppercase());
                    }
                    _ => {}
                }
            }
        }
        None
    }

    #[test]
    fn test_about_info_text_has_only_four_required_fields() {
        let text = format_about_info_text();
        let lines: Vec<&str> = text.split("\r\n").collect();
        assert_eq!(lines.len(), 4, "About dialog must contain exactly 4 lines");
        assert_eq!(lines[0], format!("ソフトウェア名: {APP_NAME}"));
        assert_eq!(lines[1], format!("作成者: {APP_AUTHOR}"));
        assert_eq!(
            lines[2],
            format!("バージョン: v{}", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(lines[3], format!("ダウンロード先: {APP_DOWNLOAD_URL}"));
    }

    #[test]
    fn test_no_accelerator_conflicts_in_main_and_about_ui() {
        let main_labels = [
            "ヘルプ(&H)",
            "ワークスペース(&W):",
            "参照(&B)...",
            "モデル(&M):",
            "更新(&R)",
            "残量(&Q):",
            "推論の深さ(&E):",
            "実行モード(&P):",
            "前回セッションを続行(&U) (--continue)",
            "サンドボックス有効(&S) (--sandbox)",
            "すべてのツール権限確認をスキップ(&D) (--dangerously-skip-permissions)",
            "コマンドプレビュー(&V):",
            "コピー(&Y)",
            "状態(&T):",
            "ターミナルで開く(&O)",
            "閉じる(&C)",
        ];

        let mut seen = HashSet::new();
        for label in main_labels {
            let key = extract_access_key(label)
                .unwrap_or_else(|| panic!("missing access key in: {label}"));
            assert!(
                seen.insert(key),
                "duplicate main window accelerator '&{key}' in: {label}"
            );
        }

        let about_buttons = ["ダウンロード先を開く(&D)", "URLコピー(&C)", "閉じる(&X)"];
        let mut about_seen = HashSet::new();
        for label in about_buttons {
            let key = extract_access_key(label)
                .unwrap_or_else(|| panic!("missing access key in: {label}"));
            assert!(
                about_seen.insert(key),
                "duplicate about dialog accelerator '&{key}' in: {label}"
            );
        }
    }
}
