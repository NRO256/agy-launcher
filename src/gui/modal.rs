use std::ptr::null_mut;

use super::controls::is_combo_dropped;
use super::ffi::*;
use super::helpers::{
    calc_modal_pos, get_window_dpi, move_focus_next_tab_item, scale_dpi, to_wide,
};
use super::is_key_down;
use super::theme::{
    ThemePalette, apply_control_theme, apply_window_dwm_attributes, create_ui_font, is_dark_mode,
    is_high_contrast,
};
use super::wndproc::{APP_STATE, WM_APP_FLUSH_PENDING_DIALOGS, get_paint_snapshot};

pub(crate) fn is_main_window(hwnd: HWND) -> bool {
    hwnd != 0
        && APP_STATE.with(|cell| {
            cell.try_borrow()
                .ok()
                .and_then(|guard| guard.as_ref().map(|s| s.hwnd_main == hwnd))
                .unwrap_or(false)
        })
}

pub(crate) fn schedule_pending_dialog_flush(hwnd_main: HWND) {
    if hwnd_main == 0 || unsafe { IsWindow(hwnd_main) } == 0 {
        return;
    }
    let has_pending = APP_STATE.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|guard| guard.as_ref().map(|s| s.has_pending_dialogs()))
            .unwrap_or(false)
    });
    if has_pending {
        unsafe {
            PostMessageW(hwnd_main, WM_APP_FLUSH_PENDING_DIALOGS, 0, 0);
        }
    }
}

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

pub(crate) struct ModalCtx {
    pub parent: HWND,
    pub h_inst: HINSTANCE,
    pub font: HFONT,
    pub dpi: u32,
    pub high_contrast: bool,
    pub dark_mode: bool,
}

impl ModalCtx {
    pub fn s(&self, px_at_96: i32) -> i32 {
        scale_dpi(px_at_96, self.dpi)
    }

    pub fn create_child(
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
        if child != 0 {
            if self.font != 0 {
                unsafe {
                    SendMessageW(child, WM_SETFONT, self.font as WPARAM, 1);
                }
            }
            if !class_name.eq_ignore_ascii_case("STATIC") {
                apply_control_theme(child, self.high_contrast, self.dark_mode);
            }
        }
        child
    }
}

pub(crate) fn handle_modal_theme_message(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    _l_param: LPARAM,
) -> Option<LRESULT> {
    let snap = get_paint_snapshot();
    if snap.high_contrast {
        return None;
    }
    let palette = ThemePalette::for_mode(snap.dark_mode);
    match msg {
        WM_ERASEBKGND => {
            if snap.bg != 0 {
                let hdc = w_param as HDC;
                let mut rc = RECT::default();
                unsafe {
                    if GetClientRect(hwnd, &raw mut rc) != 0 {
                        FillRect(hdc, &raw const rc, snap.bg);
                        return Some(1);
                    }
                }
            }
            None
        }
        WM_CTLCOLORSTATIC => {
            let hdc = w_param as HDC;
            let ctrl = _l_param as HWND;
            let mut is_edit = false;
            if ctrl != 0 {
                // EDIT (ES_READONLY) は WM_CTLCOLORSTATIC で来るため、クラス名とスタイルで判定する
                let style = unsafe { GetWindowLongPtrW(ctrl, -16) } as DWORD;
                if (style & ES_READONLY) != 0 {
                    let mut cls = [0u16; 16];
                    let len = unsafe { GetClassNameW(ctrl, cls.as_mut_ptr(), cls.len() as i32) };
                    if len > 0 {
                        let name = String::from_utf16_lossy(&cls[..(len as usize).min(cls.len())]);
                        if name.eq_ignore_ascii_case("Edit") {
                            is_edit = true;
                        }
                    }
                }
            }
            if is_edit && snap.readonly_bg != 0 {
                unsafe {
                    SetTextColor(hdc, palette.text_color);
                    SetBkColor(hdc, palette.readonly_bg_color);
                }
                return Some(snap.readonly_bg);
            }
            if snap.bg != 0 {
                unsafe {
                    SetTextColor(hdc, palette.text_color);
                    SetBkColor(hdc, palette.bg_color);
                }
                return Some(snap.bg);
            }
            None
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if snap.surface != 0 {
                let hdc = w_param as HDC;
                unsafe {
                    SetTextColor(hdc, palette.text_color);
                    SetBkColor(hdc, palette.surface_color);
                }
                return Some(snap.surface);
            }
            None
        }
        WM_CTLCOLORBTN => {
            if snap.bg != 0 {
                let hdc = w_param as HDC;
                unsafe {
                    SetTextColor(hdc, palette.text_color);
                    SetBkColor(hdc, palette.bg_color);
                }
                return Some(snap.bg);
            }
            None
        }
        _ => None,
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct ModalLoopOptions {
    pub initial_focus: HWND,
    pub multiline_tab_escape_hwnd: HWND,
    pub ctrl_a_edit_hwnd: HWND,
    pub ctrl_a_combo_hwnd: HWND,
}

fn is_ctrl_a_target(opts: &ModalLoopOptions, hwnd: HWND) -> bool {
    if hwnd == 0 {
        return false;
    }
    if opts.ctrl_a_edit_hwnd != 0 && hwnd == opts.ctrl_a_edit_hwnd {
        return true;
    }
    if opts.ctrl_a_combo_hwnd != 0 {
        let mut info = COMBOBOXINFO::default();
        if unsafe { GetComboBoxInfo(opts.ctrl_a_combo_hwnd, &raw mut info) } != 0
            && info.hwndItem == hwnd
        {
            return true;
        }
    }
    false
}

pub(crate) struct ModalWindowSpec<'a> {
    pub parent: HWND,
    pub class_w: &'a [u16],
    pub title: &'a str,
    pub client_size_96: (i32, i32),
    pub resizable: bool,
}

pub(crate) fn run_modal_window<S, B, C, E, R>(
    spec: ModalWindowSpec<'_>,
    build: B,
    is_closed: C,
    extract_result: E,
) -> Option<R>
where
    B: FnOnce(&ModalCtx, i32, i32) -> (S, ModalLoopOptions),
    C: Fn(&S) -> bool,
    E: FnOnce(S) -> R,
{
    let ModalWindowSpec {
        parent,
        class_w,
        title,
        client_size_96,
        resizable,
    } = spec;
    let modal_guard = ModalOpenGuard::acquire()?;
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
    let prev_focus = unsafe { GetFocus() };
    let dpi = get_window_dpi(parent);
    let style = if resizable {
        WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_CLIPCHILDREN
    } else {
        WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN
    };
    let ex_style = if resizable { 0 } else { WS_EX_DLGMODALFRAME };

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

    let high_contrast = is_high_contrast();
    let dark_mode = is_dark_mode(high_contrast);
    apply_window_dwm_attributes(dlg, dark_mode);

    let h_font = create_ui_font(dpi);
    let ctx = ModalCtx {
        parent: dlg,
        h_inst,
        font: h_font,
        dpi,
        high_contrast,
        dark_mode,
    };
    let (state, opts) = build(&ctx, client_w, client_h);

    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&raw const state) as isize);
        if parent != 0 {
            EnableWindow(parent, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        UpdateWindow(dlg);
        if opts.initial_focus != 0 {
            SetFocus(opts.initial_focus);
        }
    }

    let mut msg = MSG::default();
    let mut quit_code: Option<i32> = None;
    while !is_closed(&state) {
        let ret = unsafe { GetMessageW(&raw mut msg, 0, 0, 0) };
        if ret == 0 {
            quit_code = Some(msg.wParam as i32);
            break;
        }
        if ret < 0 {
            break;
        }
        if opts.ctrl_a_combo_hwnd != 0
            && msg.message == WM_KEYDOWN
            && matches!(msg.wParam, VK_RETURN | VK_ESCAPE)
            && is_combo_dropped(opts.ctrl_a_combo_hwnd)
        {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
                if is_combo_dropped(opts.ctrl_a_combo_hwnd) {
                    SendMessageW(opts.ctrl_a_combo_hwnd, CB_SHOWDROPDOWN, 0, 0);
                }
            }
            continue;
        }
        if msg.message == WM_KEYDOWN
            && msg.wParam == VK_ESCAPE
            && !is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && !is_key_down(VK_SHIFT)
        {
            break;
        }
        if opts.multiline_tab_escape_hwnd != 0
            && msg.message == WM_KEYDOWN
            && msg.wParam == VK_TAB
            && !is_key_down(VK_CONTROL)
            && !is_key_down(VK_MENU)
            && unsafe { GetFocus() } == opts.multiline_tab_escape_hwnd
        {
            move_focus_next_tab_item(dlg, opts.multiline_tab_escape_hwnd, is_key_down(VK_SHIFT));
            continue;
        }
        if opts.multiline_tab_escape_hwnd != 0
            && msg.message == WM_CHAR
            && msg.wParam == 0x09
            && msg.hwnd == opts.multiline_tab_escape_hwnd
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
            if is_ctrl_a_target(&opts, focus) {
                unsafe {
                    SendMessageW(focus, EM_SETSEL, 0, -1);
                }
                continue;
            }
        }
        if msg.message == WM_CHAR && msg.wParam == 0x01 && is_ctrl_a_target(&opts, msg.hwnd) {
            continue;
        }
        if unsafe { IsDialogMessageW(dlg, &raw mut msg) } == 0 {
            unsafe {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
    }

    // モーダル終了手順: 親を再有効化 -> GWLP_USERDATA=0 -> DestroyWindow -> フォント破棄 -> 前面化・フォーカス復元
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
    }

    let result = extract_result(state);
    drop(modal_guard);

    if let Some(code) = quit_code {
        unsafe {
            PostQuitMessage(code);
        }
    } else if parent != 0 {
        schedule_pending_dialog_flush(parent);
    }

    Some(result)
}
