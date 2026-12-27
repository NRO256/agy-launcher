use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;
use std::sync::Once;

use crate::plugin::validate::{validate_import_source, validate_install_target};

use super::controls::{get_combo_sel, set_combo_items};
use super::ffi::*;
use super::helpers::{
    copy_text_to_clipboard, get_combo_item_text, get_window_dpi, get_window_text,
    pick_folder_dialog_with_title, scale_dpi, set_window_text, show_error_dialog, to_wide,
};
use super::modal::{
    ModalCtx, ModalLoopOptions, ModalWindowSpec, handle_modal_theme_message, run_modal_window,
};
use super::uia_notify::announce_uia;

const PLUGIN_MODAL_CLASS: &str = "AgyLauncherPluginModalClass";
static REGISTER_MODAL_CLASS: Once = Once::new();

const IDC_MODAL_INPUT: usize = 4001;
const IDC_MODAL_BROWSE: usize = 4002;
const IDC_MODAL_COPY: usize = 4003;
const IDC_MODAL_COPY_STATUS: usize = 4004;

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
    copy_status_hwnd: HWND,
    copy_btn_hwnd: HWND,
    ok_btn_hwnd: HWND,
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

fn layout_validate_modal(hwnd: HWND, st: &ModalDialogState, cw: i32, ch: i32) {
    let dpi = get_window_dpi(hwnd);
    let s = |v: i32| scale_dpi(v, dpi);
    let margin = s(14);
    let content_w = (cw - margin * 2).max(s(240));
    let btn_h = s(32);
    let copy_w = s(112);
    let ok_w = s(96);
    let gap = s(8);
    let btn_y = (ch - margin - btn_h).max(margin + s(132));
    let edit_h = (btn_y - margin - s(12)).max(s(120));
    let status_w = (content_w - ok_w - copy_w - gap * 2).max(s(80));

    unsafe {
        if st.input_hwnd != 0 {
            MoveWindow(st.input_hwnd, margin, margin, content_w, edit_h, 1);
        }
        if st.copy_status_hwnd != 0 {
            MoveWindow(
                st.copy_status_hwnd,
                margin,
                btn_y + s(4),
                status_w,
                s(24),
                1,
            );
        }
        if st.copy_btn_hwnd != 0 {
            MoveWindow(
                st.copy_btn_hwnd,
                cw - margin - ok_w - gap - copy_w,
                btn_y,
                copy_w,
                btn_h,
                1,
            );
        }
        if st.ok_btn_hwnd != 0 {
            MoveWindow(st.ok_btn_hwnd, cw - margin - ok_w, btn_y, ok_w, btn_h, 1);
        }
    }
}

fn handle_modal_message(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if let Some(res) = handle_modal_theme_message(hwnd, msg, w_param, l_param) {
        return res;
    }
    match msg {
        DM_GETDEFID => (DC_HASDEFID << 16) | (IDOK as LRESULT),
        WM_GETMINMAXINFO => {
            if l_param != 0 {
                let ptr =
                    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ModalDialogState;
                if !ptr.is_null() && matches!(unsafe { (*ptr).kind }, ModalKind::ValidateResult) {
                    let dpi = get_window_dpi(hwnd);
                    let mut min_rc = RECT {
                        left: 0,
                        top: 0,
                        right: scale_dpi(460, dpi),
                        bottom: scale_dpi(280, dpi),
                    };
                    let style = WS_POPUP
                        | WS_CAPTION
                        | WS_SYSMENU
                        | WS_THICKFRAME
                        | WS_MAXIMIZEBOX
                        | WS_CLIPCHILDREN;
                    unsafe {
                        AdjustWindowRectExForDpi(&raw mut min_rc, style, 0, 0, dpi);
                        let mmi = &mut *(l_param as *mut MINMAXINFO);
                        mmi.ptMinTrackSize.x = min_rc.right - min_rc.left;
                        mmi.ptMinTrackSize.y = min_rc.bottom - min_rc.top;
                    }
                }
            }
            0
        }
        WM_SIZE => {
            if w_param != SIZE_MINIMIZED {
                let ptr =
                    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ModalDialogState;
                if !ptr.is_null() {
                    let st = unsafe { &*ptr };
                    if matches!(st.kind, ModalKind::ValidateResult) {
                        let cw = (l_param & 0xFFFF) as i16 as i32;
                        let ch = ((l_param >> 16) & 0xFFFF) as i16 as i32;
                        if cw > 0 && ch > 0 {
                            layout_validate_modal(hwnd, st, cw, ch);
                        }
                    }
                }
            }
            0
        }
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
                            if st.copy_status_hwnd != 0 {
                                set_window_text(
                                    st.copy_status_hwnd,
                                    "クリップボードにコピーしました",
                                );
                            }
                            announce_uia(hwnd, "検証結果をクリップボードにコピーしました");
                        }
                        Err(err) => show_error_dialog(hwnd, "コピーエラー", &err),
                    }
                }
                (IDOK, BN_CLICKED) => match st.kind {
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
                (IDCANCEL, BN_CLICKED) => {
                    st.closed.set(true);
                }
                _ => {}
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

fn ensure_modal_class() -> Vec<u16> {
    let class_w = to_wide(PLUGIN_MODAL_CLASS);
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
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

fn run_plugin_modal<F>(
    parent: HWND,
    kind: ModalKind,
    title: &str,
    client_size_96: (i32, i32),
    resizable: bool,
    copy_source: String,
    build_controls: F,
) -> Option<String>
where
    F: FnOnce(&ModalCtx, i32, i32) -> (HWND, HWND, HWND, HWND, HWND),
{
    let class_w = ensure_modal_class();
    run_modal_window(
        ModalWindowSpec {
            parent,
            class_w: &class_w,
            title,
            client_size_96,
            resizable,
        },
        |ctx, cw, ch| {
            let (input_hwnd, initial_focus, copy_status_hwnd, copy_btn_hwnd, ok_btn_hwnd) =
                build_controls(ctx, cw, ch);
            let opts = match kind {
                ModalKind::Install => ModalLoopOptions {
                    initial_focus,
                    multiline_tab_escape_hwnd: 0,
                    ctrl_a_edit_hwnd: input_hwnd,
                    ctrl_a_combo_hwnd: 0,
                },
                ModalKind::Import => ModalLoopOptions {
                    initial_focus,
                    multiline_tab_escape_hwnd: 0,
                    ctrl_a_edit_hwnd: 0,
                    ctrl_a_combo_hwnd: input_hwnd,
                },
                ModalKind::ValidateResult => ModalLoopOptions {
                    initial_focus,
                    multiline_tab_escape_hwnd: input_hwnd,
                    ctrl_a_edit_hwnd: input_hwnd,
                    ctrl_a_combo_hwnd: 0,
                },
            };
            (
                ModalDialogState {
                    kind,
                    closed: Cell::new(false),
                    input_hwnd,
                    copy_status_hwnd,
                    copy_btn_hwnd,
                    ok_btn_hwnd,
                    result_text: RefCell::new(None),
                    copy_source,
                },
                opts,
            )
        },
        |state| state.closed.get(),
        |state| state.result_text.into_inner(),
    )
    .flatten()
}

pub(crate) fn show_install_plugin_dialog(
    parent: HWND,
    initial_target: Option<&str>,
) -> Option<String> {
    let init_val = initial_target.unwrap_or("").to_string();

    run_plugin_modal(
        parent,
        ModalKind::Install,
        "プラグインのインストール",
        (560, 148),
        false,
        String::new(),
        |ctx, cw, _ch| {
            let margin = ctx.s(14);
            let content_w = cw - margin * 2;
            let browse_w = ctx.s(124);
            let gap = ctx.s(8);
            let edit_w = content_w - browse_w - gap;
            let label_h = ctx.s(22);
            let ctrl_h = ctx.s(28);
            let btn_w = ctx.s(132);
            let cancel_w = ctx.s(112);
            let btn_h = ctx.s(32);

            let _lbl = ctx.create_child(
                0,
                "STATIC",
                "対象（プラグイン名、plugin@marketplace、フォルダ、URL）(&T):",
                SS_LEFT,
                (margin, margin, content_w, label_h),
                0,
            );
            let row_y = margin + label_h + ctx.s(4);
            let input_edit = ctx.create_child(
                0,
                "EDIT",
                &init_val,
                WS_TABSTOP | ES_AUTOHSCROLL | WS_BORDER,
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

            let btn_y = row_y + ctrl_h + ctx.s(18);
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
            (input_edit, input_edit, 0, 0, 0)
        },
    )
}

pub(crate) fn show_import_plugin_dialog(parent: HWND) -> Option<String> {
    run_plugin_modal(
        parent,
        ModalKind::Import,
        "プラグインのインポート",
        (540, 148),
        false,
        String::new(),
        |ctx, cw, _ch| {
            let margin = ctx.s(14);
            let content_w = cw - margin * 2;
            let browse_w = ctx.s(124);
            let gap = ctx.s(8);
            let combo_w = content_w - browse_w - gap;
            let label_h = ctx.s(22);
            let ctrl_h = ctx.s(28);
            let btn_w = ctx.s(132);
            let cancel_w = ctx.s(112);
            let btn_h = ctx.s(32);

            let _lbl = ctx.create_child(
                0,
                "STATIC",
                "取り込み元（gemini、claude、またはフォルダパス）(&S):",
                SS_LEFT,
                (margin, margin, content_w, label_h),
                0,
            );
            let row_y = margin + label_h + ctx.s(4);
            let combo = ctx.create_child(
                0,
                "COMBOBOX",
                "",
                WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWN | CBS_AUTOHSCROLL,
                (margin, row_y, combo_w, ctx.s(180)),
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

            let btn_y = row_y + ctrl_h + ctx.s(18);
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
            (combo, combo, 0, 0, 0)
        },
    )
}

pub(crate) fn show_validate_result_dialog(parent: HWND, plugin_label: &str, report_text: &str) {
    let title = format!("検証結果 - {plugin_label}");
    let body = report_text.to_string();

    let _ = run_plugin_modal(
        parent,
        ModalKind::ValidateResult,
        &title,
        (600, 380),
        true,
        body.clone(),
        |ctx, cw, ch| {
            let margin = ctx.s(14);
            let content_w = cw - margin * 2;
            let btn_h = ctx.s(32);
            let copy_w = ctx.s(112);
            let ok_w = ctx.s(96);
            let gap = ctx.s(8);
            let btn_y = ch - margin - btn_h;
            let edit_h = (btn_y - margin - ctx.s(12)).max(ctx.s(120));
            let status_w = (content_w - ok_w - copy_w - gap * 2).max(ctx.s(80));

            let edit = ctx.create_child(
                0,
                "EDIT",
                "",
                WS_TABSTOP
                    | WS_VSCROLL
                    | WS_HSCROLL
                    | ES_MULTILINE
                    | ES_READONLY
                    | ES_AUTOVSCROLL
                    | WS_BORDER,
                (margin, margin, content_w, edit_h),
                IDC_MODAL_INPUT,
            );
            unsafe {
                SendMessageW(edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
            }
            set_window_text(edit, &body);
            unsafe {
                SendMessageW(edit, EM_SETSEL, 0, 0);
            }

            let copy_status = ctx.create_child(
                0,
                "STATIC",
                "",
                SS_LEFT | SS_CENTERIMAGE,
                (margin, btn_y + ctx.s(4), status_w, ctx.s(24)),
                IDC_MODAL_COPY_STATUS,
            );
            let copy_btn = ctx.create_child(
                0,
                "BUTTON",
                "コピー(&Y)",
                WS_TABSTOP | BS_PUSHBUTTON,
                (cw - margin - ok_w - gap - copy_w, btn_y, copy_w, btn_h),
                IDC_MODAL_COPY,
            );
            let ok_btn = ctx.create_child(
                0,
                "BUTTON",
                "OK",
                WS_TABSTOP | BS_DEFPUSHBUTTON,
                (cw - margin - ok_w, btn_y, ok_w, btn_h),
                IDOK,
            );
            (edit, edit, copy_status, copy_btn, ok_btn)
        },
    );
}
