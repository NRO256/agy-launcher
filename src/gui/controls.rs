use std::ptr::null_mut;

use super::ffi::*;
use super::helpers::{scale_dpi, set_window_text, to_wide};

pub(crate) const IDC_WS_LABEL: usize = 1001;
pub(crate) const IDC_WS_COMBO: usize = 1002;
pub(crate) const IDC_WS_BROWSE: usize = 1003;
pub(crate) const IDC_MODEL_LABEL: usize = 1004;
pub(crate) const IDC_MODEL_COMBO: usize = 1005;
pub(crate) const IDC_MODEL_REFRESH: usize = 1006;
pub(crate) const IDC_EFFORT_LABEL: usize = 1007;
pub(crate) const IDC_EFFORT_COMBO: usize = 1008;
pub(crate) const IDC_MODE_LABEL: usize = 1009;
pub(crate) const IDC_MODE_COMBO: usize = 1010;
pub(crate) const IDC_SANDBOX_CHK: usize = 1011;
pub(crate) const IDC_SKIP_PERM_CHK: usize = 1012;
pub(crate) const IDC_PERM_GROUP: usize = 1013;
pub(crate) const IDC_PREVIEW_LABEL: usize = 1014;
pub(crate) const IDC_PREVIEW_EDIT: usize = 1015;
pub(crate) const IDC_COPY_BTN: usize = 1016;
pub(crate) const IDC_STATUS_LABEL: usize = 1017;
pub(crate) const IDC_STATUS_EDIT: usize = 1018;
pub(crate) const IDC_OPEN_BTN: usize = 1019;
pub(crate) const IDC_CLOSE_BTN: usize = 1020;

#[derive(Default, Clone, Copy)]
pub struct ControlHandles {
    pub ws_label: HWND,
    pub ws_combo: HWND,
    pub ws_browse: HWND,
    pub model_label: HWND,
    pub model_combo: HWND,
    pub model_refresh: HWND,
    pub effort_label: HWND,
    pub effort_combo: HWND,
    pub mode_label: HWND,
    pub mode_combo: HWND,
    pub sandbox_chk: HWND,
    pub skip_perm_chk: HWND,
    pub perm_group: HWND,
    pub preview_label: HWND,
    pub preview_edit: HWND,
    pub copy_btn: HWND,
    pub status_label: HWND,
    pub status_edit: HWND,
    pub open_btn: HWND,
    pub close_btn: HWND,
}

impl ControlHandles {
    pub fn all_hwnds(&self) -> [HWND; 20] {
        [
            self.ws_label,
            self.ws_combo,
            self.ws_browse,
            self.model_label,
            self.model_combo,
            self.model_refresh,
            self.effort_label,
            self.effort_combo,
            self.mode_label,
            self.mode_combo,
            self.sandbox_chk,
            self.skip_perm_chk,
            self.perm_group,
            self.preview_label,
            self.preview_edit,
            self.copy_btn,
            self.status_label,
            self.status_edit,
            self.open_btn,
            self.close_btn,
        ]
    }
}

fn create_child(
    parent: HWND,
    h_inst: HINSTANCE,
    class_name: &str,
    text: &str,
    style: DWORD,
    ex_style: DWORD,
    id: usize,
) -> HWND {
    let cls = to_wide(class_name);
    let txt = to_wide(text);
    unsafe {
        CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            100,
            24,
            parent,
            id as HMENU,
            h_inst,
            null_mut(),
        )
    }
}

pub(crate) fn create_controls(parent: HWND, h_inst: HINSTANCE) -> ControlHandles {
    let handles = ControlHandles {
        ws_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "ワークスペース(&W):",
            SS_LEFT,
            0,
            IDC_WS_LABEL,
        ),
        ws_combo: create_child(
            parent,
            h_inst,
            "COMBOBOX",
            "",
            CBS_DROPDOWN | CBS_AUTOHSCROLL | WS_VSCROLL | WS_TABSTOP | WS_GROUP,
            0,
            IDC_WS_COMBO,
        ),
        ws_browse: create_child(
            parent,
            h_inst,
            "BUTTON",
            "参照(&B)...",
            BS_PUSHBUTTON | WS_TABSTOP,
            0,
            IDC_WS_BROWSE,
        ),
        model_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "モデル(&M):",
            SS_LEFT,
            0,
            IDC_MODEL_LABEL,
        ),
        model_combo: create_child(
            parent,
            h_inst,
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
            0,
            IDC_MODEL_COMBO,
        ),
        model_refresh: create_child(
            parent,
            h_inst,
            "BUTTON",
            "更新(&R)",
            BS_PUSHBUTTON | WS_TABSTOP,
            0,
            IDC_MODEL_REFRESH,
        ),
        effort_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "推論の深さ(&E):",
            SS_LEFT,
            0,
            IDC_EFFORT_LABEL,
        ),
        effort_combo: create_child(
            parent,
            h_inst,
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
            0,
            IDC_EFFORT_COMBO,
        ),
        mode_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "実行モード(&P):",
            SS_LEFT,
            0,
            IDC_MODE_LABEL,
        ),
        mode_combo: create_child(
            parent,
            h_inst,
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST | WS_VSCROLL | WS_TABSTOP,
            0,
            IDC_MODE_COMBO,
        ),
        sandbox_chk: create_child(
            parent,
            h_inst,
            "BUTTON",
            "サンドボックスを有効にする(&S)",
            BS_AUTOCHECKBOX | WS_TABSTOP,
            0,
            IDC_SANDBOX_CHK,
        ),
        skip_perm_chk: create_child(
            parent,
            h_inst,
            "BUTTON",
            "すべてのツール権限確認をスキップ(&D)（毎回初期化）",
            BS_AUTOCHECKBOX | WS_TABSTOP,
            0,
            IDC_SKIP_PERM_CHK,
        ),
        perm_group: create_child(
            parent,
            h_inst,
            "BUTTON",
            "権限設定",
            BS_GROUPBOX,
            0,
            IDC_PERM_GROUP,
        ),
        preview_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "実行コマンドプレビュー(&V):",
            SS_LEFT,
            0,
            IDC_PREVIEW_LABEL,
        ),
        preview_edit: create_child(
            parent,
            h_inst,
            "EDIT",
            "",
            ES_READONLY | ES_AUTOHSCROLL | WS_TABSTOP | WS_BORDER,
            0,
            IDC_PREVIEW_EDIT,
        ),
        copy_btn: create_child(
            parent,
            h_inst,
            "BUTTON",
            "コピー(&Y)",
            BS_PUSHBUTTON | WS_TABSTOP,
            0,
            IDC_COPY_BTN,
        ),
        status_label: create_child(
            parent,
            h_inst,
            "STATIC",
            "状態(&T):",
            SS_LEFT,
            0,
            IDC_STATUS_LABEL,
        ),
        status_edit: create_child(
            parent,
            h_inst,
            "EDIT",
            "",
            ES_READONLY | ES_AUTOHSCROLL | WS_TABSTOP | WS_BORDER,
            0,
            IDC_STATUS_EDIT,
        ),
        open_btn: create_child(
            parent,
            h_inst,
            "BUTTON",
            "開く(&O)",
            BS_DEFPUSHBUTTON | WS_TABSTOP,
            0,
            IDC_OPEN_BTN,
        ),
        close_btn: create_child(
            parent,
            h_inst,
            "BUTTON",
            "閉じる(&C)",
            BS_PUSHBUTTON | WS_TABSTOP,
            0,
            IDC_CLOSE_BTN,
        ),
    };

    unsafe {
        SendMessageW(handles.preview_edit, EM_SETLIMITTEXT, 0, 0);
        SendMessageW(handles.status_edit, EM_SETLIMITTEXT, 0, 0);
    }

    handles
}

pub(crate) fn apply_font(handles: &ControlHandles, h_font: HFONT) {
    if h_font == 0 {
        return;
    }
    for hwnd in handles.all_hwnds() {
        if hwnd != 0 {
            unsafe {
                SendMessageW(hwnd, WM_SETFONT, h_font as WPARAM, 1);
            }
        }
    }
}

pub(crate) fn layout_controls(handles: &ControlHandles, client_w: i32, dpi: u32) {
    let s = |v: i32| scale_dpi(v, dpi);
    let margin = s(16);
    let gap = s(8);
    let row_gap = s(10);
    let label_h = s(22);
    let ctrl_h = s(28);
    let combo_drop_h = s(260);
    let btn_w = s(96);
    let content_w = (client_w - margin * 2).max(s(300));
    let field_w = (content_w - btn_w - gap).max(s(180));

    let mut y = margin;

    // 1. ワークスペース
    move_ctrl(handles.ws_label, margin, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.ws_combo, margin, y, field_w, combo_drop_h);
    move_ctrl(handles.ws_browse, margin + field_w + gap, y, btn_w, ctrl_h);
    y += ctrl_h + row_gap;

    // 2. モデル
    move_ctrl(handles.model_label, margin, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.model_combo, margin, y, field_w, combo_drop_h);
    move_ctrl(
        handles.model_refresh,
        margin + field_w + gap,
        y,
        btn_w,
        ctrl_h,
    );
    y += ctrl_h + row_gap;

    // 3. 推論の深さ
    move_ctrl(handles.effort_label, margin, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.effort_combo, margin, y, content_w, combo_drop_h);
    y += ctrl_h + row_gap;

    // 4. 権限設定グループ
    let group_top = y;
    let inner_x = margin + s(12);
    let inner_w = content_w - s(24);
    y += s(22);
    move_ctrl(handles.mode_label, inner_x, y, s(120), label_h);
    move_ctrl(
        handles.mode_combo,
        inner_x + s(126),
        y - s(2),
        inner_w - s(126),
        combo_drop_h,
    );
    y += ctrl_h + s(6);
    move_ctrl(handles.sandbox_chk, inner_x, y, inner_w, s(24));
    y += s(26);
    move_ctrl(handles.skip_perm_chk, inner_x, y, inner_w, s(24));
    y += s(30);
    let group_h = y - group_top;
    move_ctrl(handles.perm_group, margin, group_top, content_w, group_h);
    y += row_gap;

    // 5. プレビュー
    move_ctrl(handles.preview_label, margin, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.preview_edit, margin, y, field_w, ctrl_h);
    move_ctrl(handles.copy_btn, margin + field_w + gap, y, btn_w, ctrl_h);
    y += ctrl_h + row_gap;

    // 6. 状態
    move_ctrl(handles.status_label, margin, y, s(72), label_h);
    move_ctrl(
        handles.status_edit,
        margin + s(76),
        y - s(2),
        content_w - s(76),
        ctrl_h,
    );
    y += ctrl_h + s(14);

    // 7. フッターボタン
    let action_btn_w = s(112);
    let action_btn_h = s(34);
    let right_x = margin + content_w;
    move_ctrl(
        handles.close_btn,
        right_x - action_btn_w,
        y,
        action_btn_w,
        action_btn_h,
    );
    move_ctrl(
        handles.open_btn,
        right_x - action_btn_w * 2 - gap,
        y,
        action_btn_w,
        action_btn_h,
    );
}

fn move_ctrl(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    if hwnd != 0 {
        unsafe {
            MoveWindow(hwnd, x, y, w, h, 1);
        }
    }
}

pub(crate) fn set_combo_items(hwnd_combo: HWND, items: &[&str], selected_idx: usize) {
    if hwnd_combo == 0 {
        return;
    }
    unsafe {
        SendMessageW(hwnd_combo, CB_RESETCONTENT, 0, 0);
        for item in items {
            let wide = to_wide(item);
            SendMessageW(hwnd_combo, CB_ADDSTRING, 0, wide.as_ptr() as LPARAM);
        }
        if !items.is_empty() {
            let idx = selected_idx.min(items.len() - 1);
            SendMessageW(hwnd_combo, CB_SETCURSEL, idx, 0);
        }
    }
}

pub(crate) fn get_combo_sel(hwnd_combo: HWND) -> Option<usize> {
    if hwnd_combo == 0 {
        return None;
    }
    let idx = unsafe { SendMessageW(hwnd_combo, CB_GETCURSEL, 0, 0) };
    if idx == CB_ERR || idx < 0 {
        None
    } else {
        Some(idx as usize)
    }
}

pub(crate) fn set_checkbox(hwnd_chk: HWND, checked: bool) {
    if hwnd_chk != 0 {
        unsafe {
            SendMessageW(
                hwnd_chk,
                BM_SETCHECK,
                if checked { BST_CHECKED } else { BST_UNCHECKED },
                0,
            );
        }
    }
}

pub(crate) fn is_checkbox_checked(hwnd_chk: HWND) -> bool {
    if hwnd_chk == 0 {
        return false;
    }
    unsafe { SendMessageW(hwnd_chk, BM_GETCHECK, 0, 0) as usize == BST_CHECKED }
}

pub(crate) fn is_combo_dropped(hwnd_combo: HWND) -> bool {
    if hwnd_combo == 0 {
        return false;
    }
    unsafe { SendMessageW(hwnd_combo, CB_GETDROPPEDSTATE, 0, 0) != 0 }
}

pub(crate) fn is_any_catalog_combo_dropped(handles: &ControlHandles) -> bool {
    is_combo_dropped(handles.model_combo) || is_combo_dropped(handles.effort_combo)
}

pub(crate) fn find_dropped_combo_for_focus(
    handles: &ControlHandles,
    hwnd_focus: HWND,
) -> Option<HWND> {
    if hwnd_focus == 0 {
        return None;
    }
    for combo in [
        handles.ws_combo,
        handles.model_combo,
        handles.effort_combo,
        handles.mode_combo,
    ] {
        if combo == 0 {
            continue;
        }
        let mut info = COMBOBOXINFO::default();
        let ok = unsafe { GetComboBoxInfo(combo, &raw mut info) };
        let matches = hwnd_focus == combo
            || (ok != 0 && (hwnd_focus == info.hwndItem || hwnd_focus == info.hwndList));
        if matches && is_combo_dropped(combo) {
            return Some(combo);
        }
    }
    None
}

pub(crate) fn set_status_text(handles: &ControlHandles, text: &str) {
    set_window_text(handles.status_edit, text);
}
