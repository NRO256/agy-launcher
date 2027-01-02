use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use super::controls::is_combo_dropped;
use super::ffi::*;
use super::helpers::{
    calc_modal_pos, get_window_dpi, move_focus_next_tab_item, scale_dpi, to_wide,
};
use super::is_key_down;
use super::theme::{
    ThemePalette, apply_combobox_theme, apply_control_theme, apply_window_dwm_attributes,
    create_ui_font, is_dark_mode, is_high_contrast,
};
use super::wndproc::{
    APP_STATE, WM_APP_FLUSH_PENDING_DIALOGS, get_paint_snapshot, refresh_theme,
    should_refresh_theme_on_setting_change,
};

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

pub(crate) type ModalChildDip = (HWND, (i32, i32, i32, i32));

pub(crate) struct ModalRuntime<S> {
    pub user_state: S,
    pub parent: HWND,
    pub font: Cell<HFONT>,
    pub resizable: bool,
    pub children_dip: RefCell<Vec<ModalChildDip>>,
}

/// # Safety
/// `hwnd` must be a modal window created by `run_modal_window::<S, ...>` while `ModalRuntime<S>` is alive.
pub(crate) unsafe fn modal_runtime<'a, S>(hwnd: HWND) -> Option<&'a ModalRuntime<S>> {
    let ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const ModalRuntime<S>;
    if ptr.is_null() {
        None
    } else {
        Some(unsafe { &*ptr })
    }
}

pub(crate) struct ModalCtx<'a> {
    pub parent: HWND,
    pub h_inst: HINSTANCE,
    pub font: HFONT,
    pub dpi: u32,
    pub high_contrast: bool,
    pub dark_mode: bool,
    children_dip: &'a RefCell<Vec<ModalChildDip>>,
}

impl ModalCtx<'_> {
    /// 96-DPI 論理座標（DIP）で子コントロールを生成し、DPI 変更時の再配置用に記録する。
    pub fn create_child(
        &self,
        ex_style: DWORD,
        class_name: &str,
        text: &str,
        style: DWORD,
        rect_96: (i32, i32, i32, i32),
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
                scale_dpi(rect_96.0, self.dpi),
                scale_dpi(rect_96.1, self.dpi),
                scale_dpi(rect_96.2, self.dpi),
                scale_dpi(rect_96.3, self.dpi),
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
            if class_name.eq_ignore_ascii_case("COMBOBOX") {
                apply_combobox_theme(child, self.high_contrast, self.dark_mode);
            } else if !class_name.eq_ignore_ascii_case("STATIC") {
                apply_control_theme(child, self.high_contrast, self.dark_mode);
            }
            self.children_dip.borrow_mut().push((child, rect_96));
        }
        child
    }
}

fn apply_modal_child_theme(child: HWND, high_contrast: bool, dark_mode: bool) {
    if child == 0 {
        return;
    }
    let mut cls = [0u16; 32];
    let len = unsafe { GetClassNameW(child, cls.as_mut_ptr(), cls.len() as i32) };
    if len <= 0 {
        return;
    }
    let name = String::from_utf16_lossy(&cls[..(len as usize).min(cls.len())]);
    if name.eq_ignore_ascii_case("ComboBox") {
        apply_combobox_theme(child, high_contrast, dark_mode);
    } else if !name.eq_ignore_ascii_case("Static") {
        apply_control_theme(child, high_contrast, dark_mode);
    }
}

fn on_modal_dpi_changed<S>(hwnd: HWND, w_param: WPARAM, l_param: LPARAM) {
    if l_param == 0 {
        return;
    }
    let Some(rt) = (unsafe { modal_runtime::<S>(hwnd) }) else {
        return;
    };
    let raw_dpi = (w_param & 0xFFFF) as u32;
    let new_dpi = if raw_dpi == 0 { 96 } else { raw_dpi };
    let new_font = create_ui_font(new_dpi);
    let old_font = if new_font != 0 {
        rt.font.replace(new_font)
    } else {
        0
    };
    let active_font = rt.font.get();

    // 先に全子コントロールへ新フォントを適用してから再配置する（CBS_DROPDOWN 高さ追従のため）
    if active_font != 0 {
        for &(child, _) in rt.children_dip.borrow().iter() {
            if child != 0 {
                unsafe {
                    SendMessageW(child, WM_SETFONT, active_font as WPARAM, 0);
                }
            }
        }
    }

    let suggested = unsafe { *(l_param as *const RECT) };
    unsafe {
        MoveWindow(
            hwnd,
            suggested.left,
            suggested.top,
            suggested.right - suggested.left,
            suggested.bottom - suggested.top,
            1,
        );
    }

    if !rt.resizable {
        for &(child, (x, y, w, h)) in rt.children_dip.borrow().iter() {
            if child != 0 {
                unsafe {
                    MoveWindow(
                        child,
                        scale_dpi(x, new_dpi),
                        scale_dpi(y, new_dpi),
                        scale_dpi(w, new_dpi),
                        scale_dpi(h, new_dpi),
                        1,
                    );
                }
            }
        }
    }

    unsafe {
        RedrawWindow(
            hwnd,
            null(),
            0,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
        if old_font != 0 {
            DeleteObject(old_font);
        }
    }
}

fn on_modal_theme_changed<S>(hwnd: HWND) {
    let Some(rt) = (unsafe { modal_runtime::<S>(hwnd) }) else {
        return;
    };
    // まず親ウィンドウのテーマと PAINT_SNAPSHOT ブラシを最新化してからモーダル側を更新する
    if rt.parent != 0 && unsafe { IsWindow(rt.parent) } != 0 {
        refresh_theme(rt.parent);
    }
    let high_contrast = is_high_contrast();
    let dark_mode = is_dark_mode(high_contrast);
    apply_window_dwm_attributes(hwnd, dark_mode);
    for &(child, _) in rt.children_dip.borrow().iter() {
        apply_modal_child_theme(child, high_contrast, dark_mode);
    }
    unsafe {
        SetWindowPos(
            hwnd,
            0,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        RedrawWindow(
            hwnd,
            null(),
            0,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
        );
    }
}

pub(crate) fn handle_modal_common_message<S>(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
) -> Option<LRESULT> {
    match msg {
        WM_DPICHANGED => {
            on_modal_dpi_changed::<S>(hwnd, w_param, l_param);
            return Some(0);
        }
        WM_SYSCOLORCHANGE => {
            on_modal_theme_changed::<S>(hwnd);
            return Some(0);
        }
        WM_SETTINGCHANGE => {
            if should_refresh_theme_on_setting_change(w_param, l_param) {
                on_modal_theme_changed::<S>(hwnd);
            }
            return Some(0);
        }
        _ => {}
    }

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
            let ctrl = l_param as HWND;
            let mut is_edit = false;
            if ctrl != 0 {
                // EDIT (ES_READONLY) は WM_CTLCOLORSTATIC で来るため、クラス名とスタイルで判定する
                let style = unsafe { GetWindowLongPtrW(ctrl, GWL_STYLE) } as DWORD;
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
    B: FnOnce(&ModalCtx<'_>, i32, i32) -> (S, ModalLoopOptions),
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
    let children_dip = RefCell::new(Vec::new());
    let (user_state, opts) = {
        let ctx = ModalCtx {
            parent: dlg,
            h_inst,
            font: h_font,
            dpi,
            high_contrast,
            dark_mode,
            children_dip: &children_dip,
        };
        build(&ctx, client_size_96.0, client_size_96.1)
    };

    let runtime = ModalRuntime {
        user_state,
        parent,
        font: Cell::new(h_font),
        resizable,
        children_dip,
    };

    unsafe {
        SetWindowLongPtrW(dlg, GWLP_USERDATA, (&raw const runtime) as isize);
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
    while !is_closed(&runtime.user_state) {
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
        let active_font = runtime.font.replace(0);
        if active_font != 0 {
            DeleteObject(active_font);
        }
        if parent != 0 && IsWindow(parent) != 0 {
            SetForegroundWindow(parent);
            if prev_focus != 0
                && IsWindow(prev_focus) != 0
                && IsChild(parent, prev_focus) != 0
                && IsWindowVisible(prev_focus) != 0
                && IsWindowEnabled(prev_focus) != 0
            {
                SetFocus(prev_focus);
            } else {
                let fallback = GetNextDlgTabItem(parent, 0, 0);
                if fallback != 0 {
                    SetFocus(fallback);
                }
            }
        }
    }

    let result = extract_result(runtime.user_state);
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
