use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;
use std::sync::Once;

use crate::plugin::validate::{validate_import_source, validate_install_target};

use super::controls::{get_combo_sel, is_combo_dropped, set_combo_items};
use super::ffi::*;
use super::helpers::{
    calc_modal_pos, copy_text_to_clipboard, get_combo_item_text, get_window_dpi, get_window_text,
    move_focus_next_tab_item, pick_folder_dialog_with_title, scale_dpi, set_window_text,
    show_error_dialog, to_wide,
};
use super::is_key_down;
use super::theme::create_ui_font;
use super::wndproc::APP_STATE;

const PLUGIN_MODAL_CLASS: &str = "AgyLauncherPluginModalClass";
static REGISTER_MODAL_CLASS: Once = Once::new();

const IDC_MODAL_INPUT: usize = 4001;
const IDC_MODAL_BROWSE: usize = 4002;
const IDC_MODAL_COPY: usize = 4003;

pub(crate) struct ModalOpenGuard;

impl ModalOpenGuard {
    pub fn acquire() -> Option<Self> {
        let ok = APP_STATE.with(|cell| {
            let Ok(mut guard) = cell.try_borrow_mut() else {
                return false;
            };
            match guard.as_mut() {
                Some(state) => {
                    if state.modal_open {
                        false
                    } else {
                        state.modal_open = true;
                        true
                    }
                }
                None => true,
            }
        });
        ok.then_some(Self)
    }
}

impl Drop for ModalOpenGuard {
    fn drop(&mut self) {
        APP_STATE.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut()
                && let Some(state) = guard.as_mut()
            {
                state.modal_open = false;
            }
        });
    }
}

#[derive(Clone, Copy)]
enum ModalKind {
    Install,
    Import,
    ValidateResult,
}

struct ModalDialogState {
    kind: ModalKind,
    closed: Cell<bool>,
    input_hwnd: HWND,
    result_text: RefCell<Option<String>>,
    copy_source: String,
}

unsafe extern "system" fn plugin_modal_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    let result = catch_unwind(AssertUnwindSafe(|| {
        handle_modal_message(hwnd, msg, w_param, l_param)
    }));
    match result {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn handle_modal_message(hwnd: HWND, msg: UINT, w_param: WPARAM, _l_param: LPARAM) -> LRESULT {
    match msg {
        DM_GETDEFID => (DC_HASDEFID << 16) | (IDOK as LRESULT),
        WM_CLOSE => {
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ModalDialogState;
            if !ptr.is_null() {
                unsafe {
                    (*ptr).closed.set(true);
                }
            }
            0
        }
        WM_COMMAND => {
            let ctrl_id = w_param & 0xFFFF;
            let notify = ((w_param >> 16) & 0xFFFF) as u16;
            let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ModalDialogState;
            if ptr.is_null() {
                return 0;
            }
            let st = unsafe { &*ptr };
            match (ctrl_id, notify) {
                (IDC_MODAL_BROWSE, BN_CLICKED) => {
                    let current = get_window_text(st.input_hwnd);
                    let dialog_title = match st.kind {
                        ModalKind::Install => "インストール対象のプラグインフォルダを選択",
                        ModalKind::Import => "インポート元のフォルダを選択",
                        ModalKind::ValidateResult => "フォルダを選択",
                    };
                    match pick_folder_dialog_with_title(hwnd, dialog_title, Some(&current)) {
                        Ok(Some(folder)) => {
                            set_window_text(st.input_hwnd, &folder);
                            unsafe {
                                SetFocus(st.input_hwnd);
                            }
                        }
                        Ok(None) => {}
                        Err(err) => show_error_dialog(hwnd, "フォルダ選択エラー", &err),
                    }
                }
                (IDC_MODAL_COPY, BN_CLICKED) => {
                    match copy_text_to_clipboard(hwnd, &st.copy_source) {
                        Ok(()) => {
                            let title = to_wide("検証結果");
                            let msg = to_wide("検証結果をクリップボードにコピーしました。");
                            unsafe {
                                MessageBoxW(
                                    hwnd,
                                    msg.as_ptr(),
                                    title.as_ptr(),
                                    MB_OK | MB_ICONINFORMATION,
                                );
                            }
                        }
                        Err(err) => show_error_dialog(hwnd, "コピーエラー", &err),
                    }
                }
                (IDOK, _) => match st.kind {
                    ModalKind::ValidateResult => {
                        st.closed.set(true);
                    }
                    ModalKind::Install => {
                        let raw = get_window_text(st.input_hwnd);
                        match validate_install_target(&raw) {
                            Ok(valid) => {
                                *st.result_text.borrow_mut() = Some(valid);
                                st.closed.set(true);
                            }
                            Err(err) => {
                                show_error_dialog(hwnd, "入力確認", &err);
                                unsafe {
                                    SetFocus(st.input_hwnd);
                                }
                            }
                        }
                    }
                    ModalKind::Import => {
                        let raw = if let Some(idx) = get_combo_sel(st.input_hwnd) {
                            let typed = get_window_text(st.input_hwnd);
                            if typed.trim().is_empty() {
                                get_combo_item_text(st.input_hwnd, idx).unwrap_or(typed)
                            } else {
                                typed
                            }
                        } else {
                            get_window_text(st.input_hwnd)
                        };
                        match validate_import_source(&raw) {
                            Ok(valid) => {
                                *st.result_text.borrow_mut() = Some(valid);
                                st.closed.set(true);
                            }
                            Err(err) => {
                                show_error_dialog(hwnd, "入力確認", &err);
                                unsafe {
                                    SetFocus(st.input_hwnd);
                                }
                            }
                        }
                    }
                },
                (IDCANCEL, _) => {
                    st.closed.set(true);
                }
                _ => {}
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, _l_param) },
    }
}

fn ensure_modal_class(h_inst: HINSTANCE) -> Vec<u16> {
    let class_w = to_wide(PLUGIN_MODAL_CLASS);
    REGISTER_MODAL_CLASS.call_once(|| {
        let wc = WNDCLASSEXW {
            lpfnWndProc: Some(plugin_modal_wnd_proc),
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
    class_w
}

struct ModalCtx {
    parent: HWND,
    h_inst: HINSTANCE,
    font: HFONT,
}

impl ModalCtx {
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

fn is_modal_ctrl_a_target(kind: ModalKind, input_hwnd: HWND, focus: HWND) -> bool {
    if focus == 0 || input_hwnd == 0 {
        return false;
    }
    match kind {
        ModalKind::Install | ModalKind::ValidateResult => focus == input_hwnd,
        ModalKind::Import => {
            let mut info = COMBOBOXINFO::default();
            unsafe { GetComboBoxInfo(input_hwnd, &raw mut info) != 0 && info.hwndItem == focus }
        }
    }
}

fn run_modal_dialog<F>(
    parent: HWND,
    kind: ModalKind,
    title: &str,
    client_size_96: (i32, i32),
    copy_source: String,
    build_controls: F,
) -> Option<String>
where
    F: FnOnce(&ModalCtx, i32, i32) -> (HWND, HWND),
{
    let _modal_guard = ModalOpenGuard::acquire()?;
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let class_w = ensure_modal_class(h_inst);
    let prev_focus = unsafe { GetFocus() };
    let dpi = get_window_dpi(parent);
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex_style = WS_EX_DLGMODALFRAME;

    let client_w = scale_dpi(client_size_96.0, dpi);
    let client_h = scale_dpi(client_size_96.1, dpi);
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

    let title_w = to_wide(title);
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
        return None;
    }

    let h_font = create_ui_font(dpi);
    let ctx = ModalCtx {
        parent: dlg,
        h_inst,
        font: h_font,
    };
    let (input_hwnd, initial_focus) = build_controls(&ctx, client_w, client_h);

    let state = ModalDialogState {
        kind,
        closed: Cell::new(false),
        input_hwnd,
        result_text: RefCell::new(None),
        copy_source,
    };

    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&raw const state) as isize);
        if parent != 0 {
            EnableWindow(parent, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        UpdateWindow(dlg);
        if initial_focus != 0 {
            SetFocus(initial_focus);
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
        if matches!(kind, ModalKind::Import)
            && msg.message == WM_KEYDOWN
            && matches!(msg.wParam, VK_RETURN | VK_ESCAPE)
            && is_combo_dropped(input_hwnd)
        {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
                if is_combo_dropped(input_hwnd) {
                    SendMessageW(input_hwnd, CB_SHOWDROPDOWN, 0, 0);
                }
            }
            continue;
        }
        if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE {
            break;
        }
        if matches!(kind, ModalKind::ValidateResult)
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_TAB
            && !is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && input_hwnd != 0
            && unsafe { GetFocus() } == input_hwnd
        {
            move_focus_next_tab_item(dlg, input_hwnd, is_key_down(VK_SHIFT));
            continue;
        }
        if matches!(kind, ModalKind::ValidateResult)
            && msg.message == WM_CHAR
            && msg.wParam == 0x09
            && msg.hwnd == input_hwnd
        {
            continue;
        }
        if msg.message == WM_KEYDOWN
            && msg.wParam == VK_A
            && is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && !is_key_down(VK_SHIFT)
        {
            let focus = unsafe { GetFocus() };
            if is_modal_ctrl_a_target(kind, input_hwnd, focus) {
                unsafe {
                    SendMessageW(focus, EM_SETSEL, 0, -1);
                }
                continue;
            }
        }
        if msg.message == WM_CHAR
            && msg.wParam == 0x01
            && is_modal_ctrl_a_target(kind, input_hwnd, msg.hwnd)
        {
            continue;
        }
        if unsafe { IsDialogMessageW(dlg, &raw mut msg) } == 0 {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
    }

    let out = state.result_text.borrow_mut().take();

    // モーダル終了順序: EnableWindow(parent, TRUE) -> GWLP_USERDATA=0 -> DestroyWindow -> SetForegroundWindow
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

    out
}

pub(crate) fn show_install_plugin_dialog(
    parent: HWND,
    initial_target: Option<&str>,
) -> Option<String> {
    let dpi = get_window_dpi(parent);
    let s = |v: i32| scale_dpi(v, dpi);
    let init_val = initial_target.unwrap_or("").to_string();

    run_modal_dialog(
        parent,
        ModalKind::Install,
        "プラグインのインストール",
        (560, 148),
        String::new(),
        |ctx, cw, _ch| {
            let margin = s(14);
            let content_w = cw - margin * 2;
            let browse_w = s(124);
            let gap = s(8);
            let edit_w = content_w - browse_w - gap;
            let label_h = s(22);
            let ctrl_h = s(28);
            let btn_w = s(132);
            let cancel_w = s(112);
            let btn_h = s(32);

            let _lbl = ctx.create_child(
                0,
                "STATIC",
                "対象（プラグイン名、plugin@marketplace、フォルダ、URL）(&T):",
                SS_LEFT,
                (margin, margin, content_w, label_h),
                0,
            );
            let row_y = margin + label_h + s(4);
            let input_edit = ctx.create_child(
                WS_EX_CLIENTEDGE,
                "EDIT",
                &init_val,
                WS_TABSTOP | ES_AUTOHSCROLL,
                (margin, row_y, edit_w, ctrl_h),
                IDC_MODAL_INPUT,
            );
            let _browse = ctx.create_child(
                0,
                "BUTTON",
                "フォルダ参照(&B)...",
                WS_TABSTOP | BS_PUSHBUTTON,
                (margin + edit_w + gap, row_y, browse_w, ctrl_h),
                IDC_MODAL_BROWSE,
            );

            let btn_y = row_y + ctrl_h + s(18);
            let _ok = ctx.create_child(
                0,
                "BUTTON",
                "インストール(&I)",
                WS_TABSTOP | BS_DEFPUSHBUTTON,
                (cw - margin - cancel_w - gap - btn_w, btn_y, btn_w, btn_h),
                IDOK,
            );
            let _cancel = ctx.create_child(
                0,
                "BUTTON",
                "キャンセル(&C)",
                WS_TABSTOP | BS_PUSHBUTTON,
                (cw - margin - cancel_w, btn_y, cancel_w, btn_h),
                IDCANCEL,
            );
            unsafe {
                SendMessageW(input_edit, EM_SETSEL, 0, -1);
            }
            (input_edit, input_edit)
        },
    )
}

pub(crate) fn show_import_plugin_dialog(parent: HWND) -> Option<String> {
    let dpi = get_window_dpi(parent);
    let s = |v: i32| scale_dpi(v, dpi);

    run_modal_dialog(
        parent,
        ModalKind::Import,
        "プラグインのインポート",
        (540, 148),
        String::new(),
        |ctx, cw, _ch| {
            let margin = s(14);
            let content_w = cw - margin * 2;
            let browse_w = s(124);
            let gap = s(8);
            let combo_w = content_w - browse_w - gap;
            let label_h = s(22);
            let ctrl_h = s(28);
            let btn_w = s(132);
            let cancel_w = s(112);
            let btn_h = s(32);

            let _lbl = ctx.create_child(
                0,
                "STATIC",
                "取り込み元（gemini、claude、またはフォルダパス）(&S):",
                SS_LEFT,
                (margin, margin, content_w, label_h),
                0,
            );
            let row_y = margin + label_h + s(4);
            let combo = ctx.create_child(
                0,
                "COMBOBOX",
                "",
                WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN | CBS_AUTOHSCROLL,
                (margin, row_y, combo_w, s(180)),
                IDC_MODAL_INPUT,
            );
            set_combo_items(combo, &["gemini", "claude"], 0);
            let _browse = ctx.create_child(
                0,
                "BUTTON",
                "フォルダ参照(&B)...",
                WS_TABSTOP | BS_PUSHBUTTON,
                (margin + combo_w + gap, row_y, browse_w, ctrl_h),
                IDC_MODAL_BROWSE,
            );

            let btn_y = row_y + ctrl_h + s(18);
            let _ok = ctx.create_child(
                0,
                "BUTTON",
                "インポート(&M)",
                WS_TABSTOP | BS_DEFPUSHBUTTON,
                (cw - margin - cancel_w - gap - btn_w, btn_y, btn_w, btn_h),
                IDOK,
            );
            let _cancel = ctx.create_child(
                0,
                "BUTTON",
                "キャンセル(&C)",
                WS_TABSTOP | BS_PUSHBUTTON,
                (cw - margin - cancel_w, btn_y, cancel_w, btn_h),
                IDCANCEL,
            );
            (combo, combo)
        },
    )
}

pub(crate) fn show_validate_result_dialog(parent: HWND, plugin_label: &str, report_text: &str) {
    let dpi = get_window_dpi(parent);
    let s = |v: i32| scale_dpi(v, dpi);
    let title = format!("検証結果 - {plugin_label}");
    let body = report_text.to_string();

    let _ = run_modal_dialog(
        parent,
        ModalKind::ValidateResult,
        &title,
        (600, 380),
        body.clone(),
        |ctx, cw, ch| {
            let margin = s(14);
            let content_w = cw - margin * 2;
            let btn_h = s(32);
            let copy_w = s(112);
            let ok_w = s(96);
            let gap = s(8);
            let btn_y = ch - margin - btn_h;
            let edit_h = (btn_y - margin - s(12)).max(s(120));

            let edit = ctx.create_child(
                WS_EX_CLIENTEDGE,
                "EDIT",
                &body,
                WS_TABSTOP | WS_VSCROLL | WS_HSCROLL | ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL,
                (margin, margin, content_w, edit_h),
                IDC_MODAL_INPUT,
            );
            unsafe {
                SendMessageW(edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
                SendMessageW(edit, EM_SETSEL, 0, 0);
            }

            let _copy_btn = ctx.create_child(
                0,
                "BUTTON",
                "コピー(&Y)",
                WS_TABSTOP | BS_PUSHBUTTON,
                (cw - margin - ok_w - gap - copy_w, btn_y, copy_w, btn_h),
                IDC_MODAL_COPY,
            );
            let _ok_btn = ctx.create_child(
                0,
                "BUTTON",
                "OK",
                WS_TABSTOP | BS_DEFPUSHBUTTON,
                (cw - margin - ok_w, btn_y, ok_w, btn_h),
                IDOK,
            );
            (edit, edit)
        },
    );
}
