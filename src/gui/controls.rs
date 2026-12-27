use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::{null, null_mut};

use crate::app::ActiveTab;

use super::ffi::*;
use super::helpers::{get_window_dpi, scale_dpi, set_window_text, to_wide};
use super::theme::{
    ThemePalette, apply_classic_on_dark_theme, apply_control_theme, apply_listview_theme,
};
use super::wndproc::get_paint_snapshot;

const TAB_DARK_SUBCLASS_ID: usize = 1;

pub(crate) const DEFAULT_CLIENT_W: i32 = 760;
pub(crate) const DEFAULT_CLIENT_H: i32 = 740;
pub(crate) const MIN_CLIENT_W: i32 = 660;
pub(crate) const MIN_CLIENT_H: i32 = 700;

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
pub(crate) const IDC_QUOTA_LABEL: usize = 1021;
pub(crate) const IDC_QUOTA_EDIT: usize = 1022;
pub(crate) const IDC_CONTINUE_CHK: usize = 1023;
pub(crate) const IDC_MAIN_TAB: usize = 1024;
pub(crate) const IDC_TARGET_LABEL: usize = 1025;
pub(crate) const IDC_TARGET_COMBO: usize = 1026;
pub(crate) const IDC_REMOTE_AGENT_CHK: usize = 1027;
pub(crate) const IDC_REMOTE_PROJ_LABEL: usize = 1028;
pub(crate) const IDC_REMOTE_PROJ_EDIT: usize = 1029;
pub(crate) const IDC_REMOTE_CTRL_CHK: usize = 1030;

pub(crate) const IDC_PLUGIN_LIST_LABEL: usize = 1101;
pub(crate) const IDC_PLUGIN_REFRESH: usize = 1102;
pub(crate) const IDC_PLUGIN_LISTVIEW: usize = 1103;
pub(crate) const IDC_PLUGIN_ENABLE: usize = 1104;
pub(crate) const IDC_PLUGIN_DISABLE: usize = 1105;
pub(crate) const IDC_PLUGIN_VALIDATE: usize = 1106;
pub(crate) const IDC_PLUGIN_OPEN_DIR: usize = 1107;
pub(crate) const IDC_PLUGIN_UNINSTALL: usize = 1108;
pub(crate) const IDC_PLUGIN_INSTALL: usize = 1109;
pub(crate) const IDC_PLUGIN_IMPORT: usize = 1110;
pub(crate) const IDC_PLUGIN_DETAIL_LABEL: usize = 1111;
pub(crate) const IDC_PLUGIN_DETAIL_EDIT: usize = 1112;

pub(crate) const IDC_MAINT_CLI_GROUP: usize = 1201;
pub(crate) const IDC_MAINT_UPDATE_DESC: usize = 1202;
pub(crate) const IDC_MAINT_UPDATE_BTN: usize = 1203;
pub(crate) const IDC_MAINT_CONV_GROUP: usize = 1204;
pub(crate) const IDC_MAINT_CLEAN_DESC: usize = 1205;
pub(crate) const IDC_MAINT_CLEAN_DRY_BTN: usize = 1206;
pub(crate) const IDC_MAINT_CLEAN_EXEC_BTN: usize = 1207;
pub(crate) const IDC_MAINT_COMPACT_DESC: usize = 1208;
pub(crate) const IDC_MAINT_COMPACT_DRY_BTN: usize = 1209;
pub(crate) const IDC_MAINT_COMPACT_EXEC_BTN: usize = 1210;
pub(crate) const IDC_MAINT_DEL_BACKUP_DESC: usize = 1211;
pub(crate) const IDC_MAINT_DEL_BACKUP_DRY_BTN: usize = 1212;
pub(crate) const IDC_MAINT_DEL_BACKUP_EXEC_BTN: usize = 1213;
pub(crate) const IDC_MAINT_OUTPUT_LABEL: usize = 1214;
pub(crate) const IDC_MAINT_OUTPUT_EDIT: usize = 1215;
pub(crate) const IDC_MAINT_OUTPUT_COPY_BTN: usize = 1216;
pub(crate) const IDC_MAINT_OUTPUT_CLEAR_BTN: usize = 1217;
pub(crate) const IDC_MAINT_SVC_GROUP: usize = 1218;
pub(crate) const IDC_MAINT_SRV_DESC: usize = 1219;
pub(crate) const IDC_MAINT_SRV_STATUS_BTN: usize = 1220;
pub(crate) const IDC_MAINT_SRV_START_BTN: usize = 1221;
pub(crate) const IDC_MAINT_SRV_STOP_BTN: usize = 1222;
pub(crate) const IDC_MAINT_RC_DESC: usize = 1223;
pub(crate) const IDC_MAINT_RC_STATUS_BTN: usize = 1224;
pub(crate) const IDC_MAINT_RC_START_BTN: usize = 1225;
pub(crate) const IDC_MAINT_RC_STOP_BTN: usize = 1226;

#[derive(Default, Clone, Copy)]
pub struct ControlHandles {
    pub tab_ctrl: HWND,
    pub ws_label: HWND,
    pub ws_combo: HWND,
    pub ws_browse: HWND,
    pub target_label: HWND,
    pub target_combo: HWND,
    pub remote_agent_chk: HWND,
    pub remote_proj_label: HWND,
    pub remote_proj_edit: HWND,
    pub model_label: HWND,
    pub model_combo: HWND,
    pub model_refresh: HWND,
    pub quota_label: HWND,
    pub quota_edit: HWND,
    pub effort_label: HWND,
    pub effort_combo: HWND,
    pub mode_label: HWND,
    pub mode_combo: HWND,
    pub continue_chk: HWND,
    pub remote_ctrl_chk: HWND,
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
    pub plugin_list_label: HWND,
    pub plugin_refresh_btn: HWND,
    pub plugin_listview: HWND,
    pub plugin_enable_btn: HWND,
    pub plugin_disable_btn: HWND,
    pub plugin_validate_btn: HWND,
    pub plugin_open_dir_btn: HWND,
    pub plugin_uninstall_btn: HWND,
    pub plugin_install_btn: HWND,
    pub plugin_import_btn: HWND,
    pub plugin_detail_label: HWND,
    pub plugin_detail_edit: HWND,
    pub maint_cli_group: HWND,
    pub maint_update_desc: HWND,
    pub maint_update_btn: HWND,
    pub maint_svc_group: HWND,
    pub maint_srv_desc: HWND,
    pub maint_srv_status_btn: HWND,
    pub maint_srv_start_btn: HWND,
    pub maint_srv_stop_btn: HWND,
    pub maint_rc_desc: HWND,
    pub maint_rc_status_btn: HWND,
    pub maint_rc_start_btn: HWND,
    pub maint_rc_stop_btn: HWND,
    pub maint_conv_group: HWND,
    pub maint_clean_desc: HWND,
    pub maint_clean_dry_btn: HWND,
    pub maint_clean_exec_btn: HWND,
    pub maint_compact_desc: HWND,
    pub maint_compact_dry_btn: HWND,
    pub maint_compact_exec_btn: HWND,
    pub maint_del_backup_desc: HWND,
    pub maint_del_backup_dry_btn: HWND,
    pub maint_del_backup_exec_btn: HWND,
    pub maint_output_label: HWND,
    pub maint_output_edit: HWND,
    pub maint_output_copy_btn: HWND,
    pub maint_output_clear_btn: HWND,
}

impl ControlHandles {
    pub fn launch_tab_hwnds(&self) -> [HWND; 26] {
        [
            self.ws_label,
            self.ws_combo,
            self.ws_browse,
            self.target_label,
            self.target_combo,
            self.remote_agent_chk,
            self.remote_proj_label,
            self.remote_proj_edit,
            self.model_label,
            self.model_combo,
            self.model_refresh,
            self.quota_label,
            self.quota_edit,
            self.effort_label,
            self.effort_combo,
            self.mode_label,
            self.mode_combo,
            self.continue_chk,
            self.remote_ctrl_chk,
            self.sandbox_chk,
            self.skip_perm_chk,
            self.perm_group,
            self.preview_label,
            self.preview_edit,
            self.copy_btn,
            self.open_btn,
        ]
    }

    pub fn plugin_tab_hwnds(&self) -> [HWND; 12] {
        [
            self.plugin_list_label,
            self.plugin_refresh_btn,
            self.plugin_listview,
            self.plugin_enable_btn,
            self.plugin_disable_btn,
            self.plugin_validate_btn,
            self.plugin_open_dir_btn,
            self.plugin_uninstall_btn,
            self.plugin_install_btn,
            self.plugin_import_btn,
            self.plugin_detail_label,
            self.plugin_detail_edit,
        ]
    }

    pub fn maintenance_tab_hwnds(&self) -> [HWND; 26] {
        [
            self.maint_cli_group,
            self.maint_update_desc,
            self.maint_update_btn,
            self.maint_svc_group,
            self.maint_srv_desc,
            self.maint_srv_status_btn,
            self.maint_srv_start_btn,
            self.maint_srv_stop_btn,
            self.maint_rc_desc,
            self.maint_rc_status_btn,
            self.maint_rc_start_btn,
            self.maint_rc_stop_btn,
            self.maint_conv_group,
            self.maint_clean_desc,
            self.maint_clean_dry_btn,
            self.maint_clean_exec_btn,
            self.maint_compact_desc,
            self.maint_compact_dry_btn,
            self.maint_compact_exec_btn,
            self.maint_del_backup_desc,
            self.maint_del_backup_dry_btn,
            self.maint_del_backup_exec_btn,
            self.maint_output_label,
            self.maint_output_edit,
            self.maint_output_copy_btn,
            self.maint_output_clear_btn,
        ]
    }

    pub fn maintenance_action_buttons(&self) -> [HWND; 13] {
        [
            self.maint_update_btn,
            self.maint_srv_status_btn,
            self.maint_srv_start_btn,
            self.maint_srv_stop_btn,
            self.maint_rc_status_btn,
            self.maint_rc_start_btn,
            self.maint_rc_stop_btn,
            self.maint_clean_dry_btn,
            self.maint_clean_exec_btn,
            self.maint_compact_dry_btn,
            self.maint_compact_exec_btn,
            self.maint_del_backup_dry_btn,
            self.maint_del_backup_exec_btn,
        ]
    }

    pub fn all_hwnds(&self) -> [HWND; 68] {
        [
            self.tab_ctrl,
            self.ws_label,
            self.ws_combo,
            self.ws_browse,
            self.target_label,
            self.target_combo,
            self.remote_agent_chk,
            self.remote_proj_label,
            self.remote_proj_edit,
            self.model_label,
            self.model_combo,
            self.model_refresh,
            self.quota_label,
            self.quota_edit,
            self.effort_label,
            self.effort_combo,
            self.mode_label,
            self.mode_combo,
            self.continue_chk,
            self.remote_ctrl_chk,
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
            self.plugin_list_label,
            self.plugin_refresh_btn,
            self.plugin_listview,
            self.plugin_enable_btn,
            self.plugin_disable_btn,
            self.plugin_validate_btn,
            self.plugin_open_dir_btn,
            self.plugin_uninstall_btn,
            self.plugin_install_btn,
            self.plugin_import_btn,
            self.plugin_detail_label,
            self.plugin_detail_edit,
            self.maint_cli_group,
            self.maint_update_desc,
            self.maint_update_btn,
            self.maint_svc_group,
            self.maint_srv_desc,
            self.maint_srv_status_btn,
            self.maint_srv_start_btn,
            self.maint_srv_stop_btn,
            self.maint_rc_desc,
            self.maint_rc_status_btn,
            self.maint_rc_start_btn,
            self.maint_rc_stop_btn,
            self.maint_conv_group,
            self.maint_clean_desc,
            self.maint_clean_dry_btn,
            self.maint_clean_exec_btn,
            self.maint_compact_desc,
            self.maint_compact_dry_btn,
            self.maint_compact_exec_btn,
            self.maint_del_backup_desc,
            self.maint_del_backup_dry_btn,
            self.maint_del_backup_exec_btn,
            self.maint_output_label,
            self.maint_output_edit,
            self.maint_output_copy_btn,
            self.maint_output_clear_btn,
        ]
    }

    pub fn label_hwnds(&self) -> [HWND; 16] {
        [
            self.ws_label,
            self.target_label,
            self.remote_proj_label,
            self.model_label,
            self.quota_label,
            self.effort_label,
            self.mode_label,
            self.perm_group,
            self.preview_label,
            self.plugin_list_label,
            self.plugin_detail_label,
            self.maint_cli_group,
            self.maint_svc_group,
            self.maint_conv_group,
            self.maint_output_label,
            self.status_label,
        ]
    }

    pub fn is_tab_page_static_or_check(&self, ctrl: HWND) -> bool {
        if ctrl == 0 {
            return false;
        }
        [
            self.ws_label,
            self.target_label,
            self.remote_agent_chk,
            self.remote_proj_label,
            self.model_label,
            self.quota_label,
            self.effort_label,
            self.mode_label,
            self.continue_chk,
            self.remote_ctrl_chk,
            self.sandbox_chk,
            self.skip_perm_chk,
            self.perm_group,
            self.preview_label,
            self.plugin_list_label,
            self.plugin_detail_label,
            self.maint_cli_group,
            self.maint_update_desc,
            self.maint_svc_group,
            self.maint_srv_desc,
            self.maint_rc_desc,
            self.maint_conv_group,
            self.maint_clean_desc,
            self.maint_compact_desc,
            self.maint_del_backup_desc,
            self.maint_output_label,
        ]
        .contains(&ctrl)
    }

    pub fn is_readonly_edit(&self, ctrl: HWND) -> bool {
        ctrl != 0
            && (ctrl == self.quota_edit
                || ctrl == self.preview_edit
                || ctrl == self.status_edit
                || ctrl == self.plugin_detail_edit
                || ctrl == self.maint_output_edit)
    }
}

fn create_child_ex(
    parent: HWND,
    h_inst: HINSTANCE,
    ex_style: DWORD,
    class_name: &str,
    text: &str,
    style: DWORD,
    id: usize,
) -> HWND {
    let cls = to_wide(class_name);
    let txt = to_wide(text);
    unsafe {
        CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | style,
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

fn create_child(
    parent: HWND,
    h_inst: HINSTANCE,
    class_name: &str,
    text: &str,
    style: DWORD,
    id: usize,
) -> HWND {
    create_child_ex(parent, h_inst, 0, class_name, text, style, id)
}

unsafe extern "system" fn tab_dark_subclass_proc(
    hwnd: HWND,
    msg: UINT,
    w_param: WPARAM,
    l_param: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, tab_dark_subclass_proc, u_id_subclass);
            return DefSubclassProc(hwnd, msg, w_param, l_param);
        }
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let snap = get_paint_snapshot();
        if snap.high_contrast || !snap.dark_mode {
            return None;
        }
        match msg {
            WM_ERASEBKGND => Some(1),
            WM_PAINT => {
                paint_dark_tab_control(hwnd, snap);
                Some(0)
            }
            _ => None,
        }
    }));
    match result {
        Ok(Some(res)) => res,
        _ => unsafe { DefSubclassProc(hwnd, msg, w_param, l_param) },
    }
}

fn paint_dark_tab_control(hwnd: HWND, snap: super::wndproc::PaintThemeSnapshot) {
    let palette = ThemePalette::for_mode(true);
    let dpi = get_window_dpi(hwnd);
    let mut ps = PAINTSTRUCT::default();
    let hdc = unsafe { BeginPaint(hwnd, &raw mut ps) };
    if hdc == 0 {
        return;
    }

    let mut client_rc = RECT::default();
    unsafe {
        if GetClientRect(hwnd, &raw mut client_rc) == 0 {
            EndPaint(hwnd, &raw const ps);
            return;
        }
        if snap.bg != 0 {
            FillRect(hdc, &raw const client_rc, snap.bg);
        }

        let mut page_rc = client_rc;
        SendMessageW(hwnd, TCM_ADJUSTRECT, 0, (&raw mut page_rc) as LPARAM);
        page_rc.left = (page_rc.left - 2).max(client_rc.left);
        page_rc.top = (page_rc.top - 2).max(client_rc.top);
        page_rc.right = (page_rc.right + 2).min(client_rc.right);
        page_rc.bottom = (page_rc.bottom + 2).min(client_rc.bottom);

        let border_pen = CreatePen(PS_SOLID, 1, palette.border_color);
        let accent_pen = CreatePen(PS_SOLID, scale_dpi(2, dpi).max(2), palette.accent_color);
        let old_pen = if border_pen != 0 {
            SelectObject(hdc, border_pen)
        } else {
            0
        };
        let old_brush = if snap.tab_bg != 0 {
            SelectObject(hdc, snap.tab_bg)
        } else {
            0
        };
        let old_font = if snap.h_ui_font != 0 {
            SelectObject(hdc, snap.h_ui_font)
        } else {
            0
        };

        if snap.tab_bg != 0 {
            Rectangle(
                hdc,
                page_rc.left,
                page_rc.top,
                page_rc.right,
                page_rc.bottom,
            );
        }

        let count = SendMessageW(hwnd, TCM_GETITEMCOUNT, 0, 0).max(0) as usize;
        let cur_sel = SendMessageW(hwnd, TCM_GETCURSEL, 0, 0);
        SetBkMode(hdc, TRANSPARENT);

        for i in 0..count {
            let mut item_rc = RECT::default();
            if SendMessageW(hwnd, TCM_GETITEMRECT, i, (&raw mut item_rc) as LPARAM) == 0 {
                continue;
            }
            let is_sel = cur_sel == i as LRESULT;
            let mut draw_rc = item_rc;
            if is_sel {
                draw_rc.bottom = page_rc.top + 1;
                if snap.tab_bg != 0 {
                    FillRect(hdc, &raw const draw_rc, snap.tab_bg);
                }
                if border_pen != 0 {
                    SelectObject(hdc, border_pen);
                    MoveToEx(hdc, draw_rc.left, draw_rc.bottom, null_mut());
                    LineTo(hdc, draw_rc.left, draw_rc.top);
                    MoveToEx(hdc, draw_rc.right - 1, draw_rc.top, null_mut());
                    LineTo(hdc, draw_rc.right - 1, draw_rc.bottom);
                }
                if accent_pen != 0 {
                    SelectObject(hdc, accent_pen);
                    let accent_y = draw_rc.top + 1;
                    MoveToEx(hdc, draw_rc.left + 1, accent_y, null_mut());
                    LineTo(hdc, draw_rc.right - 1, accent_y);
                }
                SetTextColor(hdc, palette.text_color);
            } else {
                draw_rc.bottom = draw_rc.bottom.min(page_rc.top);
                if snap.bg != 0 {
                    FillRect(hdc, &raw const draw_rc, snap.bg);
                }
                if border_pen != 0 {
                    SelectObject(hdc, border_pen);
                    MoveToEx(hdc, draw_rc.left, draw_rc.bottom, null_mut());
                    LineTo(hdc, draw_rc.left, draw_rc.top);
                    LineTo(hdc, draw_rc.right - 1, draw_rc.top);
                    LineTo(hdc, draw_rc.right - 1, draw_rc.bottom);
                }
                SetTextColor(hdc, palette.muted_text_color);
            }

            let mut text_buf = [0u16; 64];
            let mut tci = TCITEMW {
                mask: TCIF_TEXT,
                pszText: text_buf.as_mut_ptr(),
                cchTextMax: text_buf.len() as i32,
                ..Default::default()
            };
            if SendMessageW(hwnd, TCM_GETITEMW, i, (&raw mut tci) as LPARAM) != 0 {
                let mut text_rc = item_rc;
                DrawTextW(
                    hdc,
                    text_buf.as_ptr(),
                    -1,
                    &raw mut text_rc,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
        }

        if old_font != 0 {
            SelectObject(hdc, old_font);
        }
        if old_brush != 0 {
            SelectObject(hdc, old_brush);
        }
        if old_pen != 0 {
            SelectObject(hdc, old_pen);
        }
        if border_pen != 0 {
            DeleteObject(border_pen);
        }
        if accent_pen != 0 {
            DeleteObject(accent_pen);
        }
        EndPaint(hwnd, &raw const ps);
    }
}

fn insert_tab_item(tab_ctrl: HWND, index: i32, text: &str) {
    let mut wide = to_wide(text);
    let mut item = TCITEMW {
        mask: TCIF_TEXT,
        pszText: wide.as_mut_ptr(),
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            tab_ctrl,
            TCM_INSERTITEMW,
            index as WPARAM,
            (&raw mut item) as LPARAM,
        );
    }
}

fn insert_listview_column(listview: HWND, col: i32, text: &str, width: i32) {
    let mut wide = to_wide(text);
    let mut lvc = LVCOLUMNW {
        mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT | LVCF_SUBITEM,
        fmt: LVCFMT_LEFT,
        cx: width,
        pszText: wide.as_mut_ptr(),
        iSubItem: col,
        ..Default::default()
    };
    unsafe {
        SendMessageW(
            listview,
            LVM_INSERTCOLUMNW,
            col as WPARAM,
            (&raw mut lvc) as LPARAM,
        );
    }
}

pub(crate) fn create_controls(parent: HWND, h_inst: HINSTANCE) -> ControlHandles {
    let label = |text: &str, id: usize| create_child(parent, h_inst, "STATIC", text, SS_LEFT, id);
    let label_center = |text: &str, id: usize| {
        create_child(parent, h_inst, "STATIC", text, SS_LEFT | SS_CENTERIMAGE, id)
    };
    let button = |text: &str, style: DWORD, id: usize| {
        create_child(parent, h_inst, "BUTTON", text, style | WS_TABSTOP, id)
    };
    let combo = |style: DWORD, id: usize| {
        create_child(
            parent,
            h_inst,
            "COMBOBOX",
            "",
            style | WS_VSCROLL | WS_TABSTOP,
            id,
        )
    };
    let readonly_edit = |id: usize| {
        create_child(
            parent,
            h_inst,
            "EDIT",
            "",
            ES_READONLY | ES_AUTOHSCROLL | WS_TABSTOP | WS_BORDER,
            id,
        )
    };

    // 1. 起動タブのコントロール群
    let ws_label = label("ワークスペース(&W):", IDC_WS_LABEL);
    let ws_combo = combo(CBS_DROPDOWN | CBS_AUTOHSCROLL | WS_GROUP, IDC_WS_COMBO);
    let ws_browse = button("参照(&B)...", BS_PUSHBUTTON, IDC_WS_BROWSE);
    let target_label = label_center("起動方法(&K):", IDC_TARGET_LABEL);
    let target_combo = combo(CBS_DROPDOWNLIST, IDC_TARGET_COMBO);
    let remote_agent_chk = button(
        "リモートエージェントで起動(&G)（--remote-agent）",
        BS_AUTOCHECKBOX,
        IDC_REMOTE_AGENT_CHK,
    );
    let remote_proj_label = label_center("リモートプロジェクト(&J):", IDC_REMOTE_PROJ_LABEL);
    let remote_proj_edit = create_child(
        parent,
        h_inst,
        "EDIT",
        "",
        ES_AUTOHSCROLL | WS_TABSTOP | WS_BORDER,
        IDC_REMOTE_PROJ_EDIT,
    );
    let model_label = label("モデル(&M):", IDC_MODEL_LABEL);
    let model_combo = combo(CBS_DROPDOWNLIST, IDC_MODEL_COMBO);
    let model_refresh = button("更新(&R)", BS_PUSHBUTTON, IDC_MODEL_REFRESH);
    let quota_label = label("残量(&Q):", IDC_QUOTA_LABEL);
    let quota_edit = readonly_edit(IDC_QUOTA_EDIT);
    let effort_label = label("推論の深さ(&E):", IDC_EFFORT_LABEL);
    let effort_combo = combo(CBS_DROPDOWNLIST, IDC_EFFORT_COMBO);
    let continue_chk = button(
        "直近の会話を再開する(&U)（--continue）",
        BS_AUTOCHECKBOX,
        IDC_CONTINUE_CHK,
    );
    let remote_ctrl_chk = button(
        "リモートコントロールを有効にする(&N)（--remote-control）",
        BS_AUTOCHECKBOX,
        IDC_REMOTE_CTRL_CHK,
    );
    let mode_label = label_center("実行モード(&P):", IDC_MODE_LABEL);
    let mode_combo = combo(CBS_DROPDOWNLIST, IDC_MODE_COMBO);
    let sandbox_chk = button(
        "サンドボックスを有効にする(&S)",
        BS_AUTOCHECKBOX,
        IDC_SANDBOX_CHK,
    );
    let skip_perm_chk = button(
        "すべてのツール権限確認をスキップ(&D)（毎回初期化）",
        BS_AUTOCHECKBOX,
        IDC_SKIP_PERM_CHK,
    );
    let perm_group = create_child_ex(
        parent,
        h_inst,
        WS_EX_TRANSPARENT,
        "BUTTON",
        "権限設定",
        BS_GROUPBOX,
        IDC_PERM_GROUP,
    );
    let preview_label = label("実行コマンドプレビュー(&V):", IDC_PREVIEW_LABEL);
    let preview_edit = create_child(
        parent,
        h_inst,
        "EDIT",
        "",
        ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL | WS_TABSTOP | WS_BORDER,
        IDC_PREVIEW_EDIT,
    );
    let copy_btn = button("コピー(&Y)", BS_PUSHBUTTON, IDC_COPY_BTN);

    // 2. プラグイン管理タブのコントロール群（ラベルの直後に紐付く操作コントロールを配置）
    let plugin_list_label = label_center("プラグイン一覧(&L):", IDC_PLUGIN_LIST_LABEL);
    let plugin_listview = create_child(
        parent,
        h_inst,
        "SysListView32",
        "",
        LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | WS_BORDER | WS_TABSTOP,
        IDC_PLUGIN_LISTVIEW,
    );
    unsafe {
        let ex_style = (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as LPARAM;
        SendMessageW(
            plugin_listview,
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            ex_style as WPARAM,
            ex_style,
        );
    }
    insert_listview_column(plugin_listview, 0, "プラグイン名", 210);
    insert_listview_column(plugin_listview, 1, "状態", 90);
    insert_listview_column(plugin_listview, 2, "バージョン", 100);
    insert_listview_column(plugin_listview, 3, "構成", 220);

    let plugin_refresh_btn = button("更新(&R)", BS_PUSHBUTTON, IDC_PLUGIN_REFRESH);
    let plugin_enable_btn = button("有効化(&E)", BS_PUSHBUTTON, IDC_PLUGIN_ENABLE);
    let plugin_disable_btn = button("無効化(&D)", BS_PUSHBUTTON, IDC_PLUGIN_DISABLE);
    let plugin_validate_btn = button("検証(&V)", BS_PUSHBUTTON, IDC_PLUGIN_VALIDATE);
    let plugin_open_dir_btn = button("フォルダを開く(&F)", BS_PUSHBUTTON, IDC_PLUGIN_OPEN_DIR);
    let plugin_uninstall_btn = button(
        "アンインストール(&U)...",
        BS_PUSHBUTTON,
        IDC_PLUGIN_UNINSTALL,
    );
    let plugin_install_btn = button("インストール(&I)...", BS_PUSHBUTTON, IDC_PLUGIN_INSTALL);
    let plugin_import_btn = button("インポート(&M)...", BS_PUSHBUTTON, IDC_PLUGIN_IMPORT);
    let plugin_detail_label = label("詳細(&P):", IDC_PLUGIN_DETAIL_LABEL);
    let plugin_detail_edit = create_child(
        parent,
        h_inst,
        "EDIT",
        "",
        ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL | WS_TABSTOP | WS_BORDER,
        IDC_PLUGIN_DETAIL_EDIT,
    );

    // 3. 管理タブのコントロール群（ラベル直後に紐付く操作コントロールを Z オーダー配置）
    let maint_update_desc = label_center(
        "Antigravity CLI を最新へ更新します（agy update）",
        IDC_MAINT_UPDATE_DESC,
    );
    let maint_update_btn = button("アップデート(&U)...", BS_PUSHBUTTON, IDC_MAINT_UPDATE_BTN);
    let maint_cli_group = create_child_ex(
        parent,
        h_inst,
        WS_EX_TRANSPARENT,
        "BUTTON",
        "Antigravity CLI",
        BS_GROUPBOX,
        IDC_MAINT_CLI_GROUP,
    );
    let maint_srv_desc = label("共有ローカルサーバー（agy server）", IDC_MAINT_SRV_DESC);
    let maint_srv_status_btn = button("状態確認(&S)", BS_PUSHBUTTON, IDC_MAINT_SRV_STATUS_BTN);
    let maint_srv_start_btn = button("起動(&A)", BS_PUSHBUTTON, IDC_MAINT_SRV_START_BTN);
    let maint_srv_stop_btn = button("停止(&O)...", BS_PUSHBUTTON, IDC_MAINT_SRV_STOP_BTN);
    let maint_rc_desc = label(
        "リモートコントロール常駐（agy remote-control）",
        IDC_MAINT_RC_DESC,
    );
    let maint_rc_status_btn = button("状態確認(&R)", BS_PUSHBUTTON, IDC_MAINT_RC_STATUS_BTN);
    let maint_rc_start_btn = button("常駐開始(&I)...", BS_PUSHBUTTON, IDC_MAINT_RC_START_BTN);
    let maint_rc_stop_btn = button("常駐停止(&X)...", BS_PUSHBUTTON, IDC_MAINT_RC_STOP_BTN);
    let maint_svc_group = create_child_ex(
        parent,
        h_inst,
        WS_EX_TRANSPARENT,
        "BUTTON",
        "バックグラウンドサービス",
        BS_GROUPBOX,
        IDC_MAINT_SVC_GROUP,
    );
    let maint_clean_desc = label(
        "古い会話の削除: 直近10件を残して30日以上前を削除",
        IDC_MAINT_CLEAN_DESC,
    );
    let maint_clean_dry_btn = button("削除プレビュー(&P)", BS_PUSHBUTTON, IDC_MAINT_CLEAN_DRY_BTN);
    let maint_clean_exec_btn = button(
        "古い会話を削除(&D)...",
        BS_PUSHBUTTON,
        IDC_MAINT_CLEAN_EXEC_BTN,
    );
    let maint_compact_desc = label(
        "会話データベースの圧縮: 会話を圧縮し、元のデータをバックアップ保持",
        IDC_MAINT_COMPACT_DESC,
    );
    let maint_compact_dry_btn = button(
        "圧縮プレビュー(&V)",
        BS_PUSHBUTTON,
        IDC_MAINT_COMPACT_DRY_BTN,
    );
    let maint_compact_exec_btn = button(
        "データベースを圧縮(&M)...",
        BS_PUSHBUTTON,
        IDC_MAINT_COMPACT_EXEC_BTN,
    );
    let maint_del_backup_desc = label(
        "圧縮前のバックアップ削除: conversations_precompact/ を消して容量を空けます",
        IDC_MAINT_DEL_BACKUP_DESC,
    );
    let maint_del_backup_dry_btn = button(
        "バックアップ確認(&K)",
        BS_PUSHBUTTON,
        IDC_MAINT_DEL_BACKUP_DRY_BTN,
    );
    let maint_del_backup_exec_btn = button(
        "バックアップを削除(&B)...",
        BS_PUSHBUTTON,
        IDC_MAINT_DEL_BACKUP_EXEC_BTN,
    );
    let maint_conv_group = create_child_ex(
        parent,
        h_inst,
        WS_EX_TRANSPARENT,
        "BUTTON",
        "会話データの管理",
        BS_GROUPBOX,
        IDC_MAINT_CONV_GROUP,
    );
    let maint_output_label = label_center("実行結果(&L):", IDC_MAINT_OUTPUT_LABEL);
    let maint_output_edit = create_child(
        parent,
        h_inst,
        "EDIT",
        "",
        ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL | WS_VSCROLL | WS_TABSTOP | WS_BORDER,
        IDC_MAINT_OUTPUT_EDIT,
    );
    let maint_output_copy_btn = button("コピー(&Y)", BS_PUSHBUTTON, IDC_MAINT_OUTPUT_COPY_BTN);
    let maint_output_clear_btn = button("クリア(&E)", BS_PUSHBUTTON, IDC_MAINT_OUTPUT_CLEAR_BTN);

    // 4. 共通フッター
    let status_label = label_center("状態(&T):", IDC_STATUS_LABEL);
    let status_edit = readonly_edit(IDC_STATUS_EDIT);
    let open_btn = button("開く(&O)", BS_DEFPUSHBUTTON, IDC_OPEN_BTN);
    let close_btn = button("閉じる(&C)", BS_PUSHBUTTON, IDC_CLOSE_BTN);

    // 5. タブコントロール（最後に生成したうえで Z オーダー背面へ配置）
    let tab_ctrl = create_child(
        parent,
        h_inst,
        "SysTabControl32",
        "",
        TCS_TABS | WS_TABSTOP,
        IDC_MAIN_TAB,
    );
    insert_tab_item(tab_ctrl, 0, "起動");
    insert_tab_item(tab_ctrl, 1, "プラグイン管理");
    insert_tab_item(tab_ctrl, 2, "管理");

    let handles = ControlHandles {
        tab_ctrl,
        ws_label,
        ws_combo,
        ws_browse,
        target_label,
        target_combo,
        remote_agent_chk,
        remote_proj_label,
        remote_proj_edit,
        model_label,
        model_combo,
        model_refresh,
        quota_label,
        quota_edit,
        effort_label,
        effort_combo,
        mode_label,
        mode_combo,
        continue_chk,
        remote_ctrl_chk,
        sandbox_chk,
        skip_perm_chk,
        perm_group,
        preview_label,
        preview_edit,
        copy_btn,
        status_label,
        status_edit,
        open_btn,
        close_btn,
        plugin_list_label,
        plugin_refresh_btn,
        plugin_listview,
        plugin_enable_btn,
        plugin_disable_btn,
        plugin_validate_btn,
        plugin_open_dir_btn,
        plugin_uninstall_btn,
        plugin_install_btn,
        plugin_import_btn,
        plugin_detail_label,
        plugin_detail_edit,
        maint_cli_group,
        maint_update_desc,
        maint_update_btn,
        maint_svc_group,
        maint_srv_desc,
        maint_srv_status_btn,
        maint_srv_start_btn,
        maint_srv_stop_btn,
        maint_rc_desc,
        maint_rc_status_btn,
        maint_rc_start_btn,
        maint_rc_stop_btn,
        maint_conv_group,
        maint_clean_desc,
        maint_clean_dry_btn,
        maint_clean_exec_btn,
        maint_compact_desc,
        maint_compact_dry_btn,
        maint_compact_exec_btn,
        maint_del_backup_desc,
        maint_del_backup_dry_btn,
        maint_del_backup_exec_btn,
        maint_output_label,
        maint_output_edit,
        maint_output_copy_btn,
        maint_output_clear_btn,
    };

    unsafe {
        if tab_ctrl != 0 {
            SetWindowSubclass(tab_ctrl, tab_dark_subclass_proc, TAB_DARK_SUBCLASS_ID, 0);
            SetWindowPos(
                tab_ctrl,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        SendMessageW(handles.quota_edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        SendMessageW(handles.preview_edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        SendMessageW(handles.status_edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        SendMessageW(handles.plugin_detail_edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);
        SendMessageW(handles.maint_output_edit, EM_SETLIMITTEXT, 0x7FFF_FFFE, 0);

        let mut info = COMBOBOXINFO::default();
        if GetComboBoxInfo(handles.ws_combo, &raw mut info) != 0 && info.hwndItem != 0 {
            let cue = to_wide("フォルダパスを入力、またはここにドラッグ＆ドロップ");
            SendMessageW(info.hwndItem, EM_SETCUEBANNER, 0, cue.as_ptr() as LPARAM);
        }
        if handles.remote_proj_edit != 0 {
            let proj_cue = to_wide("省略時は既定のリモートプロジェクト");
            SendMessageW(
                handles.remote_proj_edit,
                EM_SETCUEBANNER,
                0,
                proj_cue.as_ptr() as LPARAM,
            );
        }
    }

    show_tab_controls(&handles, ActiveTab::Launch);
    handles
}

pub(crate) fn show_tab_controls(handles: &ControlHandles, active_tab: ActiveTab) {
    let show_launch = active_tab == ActiveTab::Launch;
    let show_plugins = active_tab == ActiveTab::Plugins;
    let show_maint = active_tab == ActiveTab::Maintenance;
    for hwnd in handles.launch_tab_hwnds() {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, if show_launch { SW_SHOW } else { SW_HIDE });
            }
        }
    }
    for hwnd in handles.plugin_tab_hwnds() {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, if show_plugins { SW_SHOW } else { SW_HIDE });
            }
        }
    }
    for hwnd in handles.maintenance_tab_hwnds() {
        if hwnd != 0 {
            unsafe {
                ShowWindow(hwnd, if show_maint { SW_SHOW } else { SW_HIDE });
            }
        }
    }
    if handles.tab_ctrl != 0 {
        unsafe {
            InvalidateRect(handles.tab_ctrl, null(), 1);
        }
    }
}

pub(crate) fn apply_fonts(
    handles: &ControlHandles,
    ui_font: HFONT,
    label_font: HFONT,
    mono_font: HFONT,
) {
    let labels = handles.label_hwnds();
    if ui_font != 0 {
        for hwnd in handles.all_hwnds() {
            if hwnd != 0
                && hwnd != handles.preview_edit
                && hwnd != handles.maint_output_edit
                && !labels.contains(&hwnd)
            {
                unsafe {
                    SendMessageW(hwnd, WM_SETFONT, ui_font as WPARAM, 1);
                }
            }
        }
    }
    let resolved_label_font = if label_font != 0 { label_font } else { ui_font };
    if resolved_label_font != 0 {
        for hwnd in labels {
            if hwnd != 0 {
                unsafe {
                    SendMessageW(hwnd, WM_SETFONT, resolved_label_font as WPARAM, 1);
                }
            }
        }
    }
    let resolved_mono_font = if mono_font != 0 { mono_font } else { ui_font };
    if resolved_mono_font != 0 {
        for hwnd in [handles.preview_edit, handles.maint_output_edit] {
            if hwnd != 0 {
                unsafe {
                    SendMessageW(hwnd, WM_SETFONT, resolved_mono_font as WPARAM, 1);
                }
            }
        }
    }
}

pub(crate) fn apply_theme_to_controls(
    handles: &ControlHandles,
    high_contrast: bool,
    dark_mode: bool,
) {
    for hwnd in [
        handles.ws_combo,
        handles.ws_browse,
        handles.target_combo,
        handles.remote_proj_edit,
        handles.model_combo,
        handles.model_refresh,
        handles.quota_edit,
        handles.effort_combo,
        handles.mode_combo,
        handles.preview_edit,
        handles.copy_btn,
        handles.status_edit,
        handles.open_btn,
        handles.close_btn,
        handles.plugin_refresh_btn,
        handles.plugin_enable_btn,
        handles.plugin_disable_btn,
        handles.plugin_validate_btn,
        handles.plugin_open_dir_btn,
        handles.plugin_uninstall_btn,
        handles.plugin_install_btn,
        handles.plugin_import_btn,
        handles.plugin_detail_edit,
        handles.maint_update_btn,
        handles.maint_srv_status_btn,
        handles.maint_srv_start_btn,
        handles.maint_srv_stop_btn,
        handles.maint_rc_status_btn,
        handles.maint_rc_start_btn,
        handles.maint_rc_stop_btn,
        handles.maint_clean_dry_btn,
        handles.maint_clean_exec_btn,
        handles.maint_compact_dry_btn,
        handles.maint_compact_exec_btn,
        handles.maint_del_backup_dry_btn,
        handles.maint_del_backup_exec_btn,
        handles.maint_output_edit,
        handles.maint_output_copy_btn,
        handles.maint_output_clear_btn,
    ] {
        apply_control_theme(hwnd, high_contrast, dark_mode);
    }

    for hwnd in [
        handles.tab_ctrl,
        handles.remote_agent_chk,
        handles.continue_chk,
        handles.remote_ctrl_chk,
        handles.sandbox_chk,
        handles.skip_perm_chk,
        handles.perm_group,
        handles.maint_cli_group,
        handles.maint_svc_group,
        handles.maint_conv_group,
    ] {
        apply_classic_on_dark_theme(hwnd, high_contrast, dark_mode);
    }

    apply_listview_theme(handles.plugin_listview, high_contrast, dark_mode);
}

pub(crate) fn layout_controls(handles: &ControlHandles, client_w: i32, client_h: i32, dpi: u32) {
    let s = |v: i32| scale_dpi(v, dpi);
    let outer_margin = s(12);
    let gap = s(8);
    let ctrl_h = s(28);
    let label_h = s(20);
    let action_btn_w = s(112);
    let action_btn_h = s(32);

    let full_w = (client_w - outer_margin * 2).max(s(320));
    let safe_h = client_h.max(s(400));

    // 1. 共通フッター（下端固定）
    let btn_y = safe_h - outer_margin - action_btn_h;
    let status_y = btn_y - s(10) - ctrl_h;
    let right_x = outer_margin + full_w;

    move_ctrl(
        handles.status_label,
        outer_margin,
        status_y + s(2),
        s(68),
        label_h,
    );
    move_ctrl(
        handles.status_edit,
        outer_margin + s(72),
        status_y,
        (full_w - s(72)).max(s(120)),
        ctrl_h,
    );
    move_ctrl(
        handles.close_btn,
        right_x - action_btn_w,
        btn_y,
        action_btn_w,
        action_btn_h,
    );
    move_ctrl(
        handles.open_btn,
        right_x - action_btn_w * 2 - gap,
        btn_y,
        action_btn_w,
        action_btn_h,
    );

    // 2. タブコントロールおよびタブ内部領域
    let tab_top = s(10);
    let tab_bottom = (status_y - s(8)).max(tab_top + s(120));
    move_ctrl(
        handles.tab_ctrl,
        outer_margin,
        tab_top,
        full_w,
        tab_bottom - tab_top,
    );

    let mut page_rc = RECT {
        left: outer_margin,
        top: tab_top,
        right: outer_margin + full_w,
        bottom: tab_bottom,
    };
    if handles.tab_ctrl != 0 {
        unsafe {
            SendMessageW(
                handles.tab_ctrl,
                TCM_ADJUSTRECT,
                0,
                (&raw mut page_rc) as LPARAM,
            );
        }
    }

    layout_launch_tab(handles, &page_rc, dpi);
    layout_plugin_tab(handles, &page_rc, dpi);
    layout_maintenance_tab(handles, &page_rc, dpi);
}

fn layout_launch_tab(handles: &ControlHandles, page_rc: &RECT, dpi: u32) {
    let s = |v: i32| scale_dpi(v, dpi);
    let inner_x = page_rc.left + s(12);
    let content_w = (page_rc.right - page_rc.left - s(24)).max(s(280));
    let inner_bottom = (page_rc.bottom - s(8)).max(page_rc.top + s(200));
    let gap = s(8);
    let row_gap = s(6);
    let label_h = s(18);
    let ctrl_h = s(26);
    let chk_h = s(22);
    let combo_drop_h = s(260);
    let btn_w = s(96);
    let field_w = (content_w - btn_w - gap).max(s(160));

    let mut y = page_rc.top + s(6);

    // ワークスペース
    move_ctrl(handles.ws_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.ws_combo, inner_x, y, field_w, combo_drop_h);
    move_ctrl(handles.ws_browse, inner_x + field_w + gap, y, btn_w, ctrl_h);
    y += ctrl_h + row_gap;

    // 起動方法
    let target_label_w = s(104);
    let target_combo_w = s(240).min((content_w - target_label_w - s(4)).max(s(160)));
    move_ctrl(handles.target_label, inner_x, y, target_label_w, ctrl_h);
    move_ctrl(
        handles.target_combo,
        inner_x + target_label_w + s(4),
        y,
        target_combo_w,
        combo_drop_h,
    );
    y += ctrl_h + s(4);

    // リモートエージェント（最小幅660pxでも見切れないよう独立行）
    move_ctrl(handles.remote_agent_chk, inner_x, y, content_w, chk_h);
    y += chk_h + s(4);

    // リモートプロジェクト（任意）
    let proj_label_w = s(188);
    move_ctrl(handles.remote_proj_label, inner_x, y, proj_label_w, ctrl_h);
    move_ctrl(
        handles.remote_proj_edit,
        inner_x + proj_label_w + s(4),
        y,
        (content_w - proj_label_w - s(4)).max(s(160)),
        ctrl_h,
    );
    y += ctrl_h + row_gap;

    // モデル
    move_ctrl(handles.model_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.model_combo, inner_x, y, field_w, combo_drop_h);
    move_ctrl(
        handles.model_refresh,
        inner_x + field_w + gap,
        y,
        btn_w,
        ctrl_h,
    );
    y += ctrl_h + row_gap;

    // 残量
    move_ctrl(handles.quota_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.quota_edit, inner_x, y, content_w, ctrl_h);
    y += ctrl_h + row_gap;

    // 推論の深さ
    move_ctrl(handles.effort_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.effort_combo, inner_x, y, content_w, combo_drop_h);
    y += ctrl_h + s(5);

    // 会話再開 / リモートコントロール（最小幅660pxでも見切れないよう縦2行配置）
    move_ctrl(handles.continue_chk, inner_x, y, content_w, chk_h);
    y += chk_h + s(3);
    move_ctrl(handles.remote_ctrl_chk, inner_x, y, content_w, chk_h);
    y += chk_h + s(5);

    // 権限設定グループ（実行モード・サンドボックス・権限確認スキップ）
    let group_top = y;
    let grp_x = inner_x + s(12);
    let grp_w = (content_w - s(24)).max(s(200));
    y += s(20);
    move_ctrl(handles.mode_label, grp_x, y, s(120), ctrl_h);
    move_ctrl(
        handles.mode_combo,
        grp_x + s(124),
        y,
        (grp_w - s(124)).max(s(100)),
        combo_drop_h,
    );
    y += ctrl_h + s(4);
    move_ctrl(handles.sandbox_chk, grp_x, y, grp_w, chk_h);
    y += chk_h + s(3);
    move_ctrl(handles.skip_perm_chk, grp_x, y, grp_w, chk_h);
    y += chk_h + s(6);
    move_ctrl(
        handles.perm_group,
        inner_x,
        group_top,
        content_w,
        y - group_top,
    );
    y += row_gap;

    // プレビュー（縦リサイズ時に残り領域へ追従拡張）
    move_ctrl(handles.preview_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    let preview_h = (inner_bottom - y).max(s(56));
    move_ctrl(handles.preview_edit, inner_x, y, field_w, preview_h);
    move_ctrl(handles.copy_btn, inner_x + field_w + gap, y, btn_w, ctrl_h);
}

fn layout_plugin_tab(handles: &ControlHandles, page_rc: &RECT, dpi: u32) {
    let s = |v: i32| scale_dpi(v, dpi);
    let inner_x = page_rc.left + s(12);
    let inner_top = page_rc.top + s(10);
    let inner_bottom = (page_rc.bottom - s(10)).max(inner_top + s(200));
    let content_w = (page_rc.right - page_rc.left - s(24)).max(s(320));
    let total_h = inner_bottom - inner_top;

    let ctrl_h = s(28);
    let btn_h = s(28);
    let label_h = s(20);
    let refresh_w = s(96);
    let btn_gap = s(8);

    // 固定行の高さ合計
    let fixed_h = ctrl_h + s(6) + btn_h + s(6) + btn_h + s(8) + label_h + s(2) + s(6);
    let flex_h = (total_h - fixed_h).max(s(180));
    let list_h = ((flex_h * 52) / 100).max(s(100));
    let detail_h = (flex_h - list_h).max(s(80));

    let mut y = inner_top;

    // 1. 上部操作行
    move_ctrl(
        handles.plugin_list_label,
        inner_x,
        y,
        (content_w - refresh_w - s(8)).max(s(140)),
        ctrl_h,
    );
    move_ctrl(
        handles.plugin_refresh_btn,
        inner_x + content_w - refresh_w,
        y,
        refresh_w,
        ctrl_h,
    );
    y += ctrl_h + s(6);

    // 2. プラグイン一覧 ListView
    move_ctrl(handles.plugin_listview, inner_x, y, content_w, list_h);
    update_plugin_list_columns(handles.plugin_listview, content_w, dpi);
    y += list_h + s(6);

    // 3. 操作ボタン行 1（選択プラグインに対する通常操作 4 ボタン）
    let avail_row1 = (content_w - btn_gap * 3).max(s(320));
    let w_enable = (avail_row1 * 22) / 100;
    let w_disable = (avail_row1 * 22) / 100;
    let w_validate = (avail_row1 * 22) / 100;
    let w_open_dir = (avail_row1 - w_enable - w_disable - w_validate).max(s(132));

    let mut bx = inner_x;
    move_ctrl(handles.plugin_enable_btn, bx, y, w_enable, btn_h);
    bx += w_enable + btn_gap;
    move_ctrl(handles.plugin_disable_btn, bx, y, w_disable, btn_h);
    bx += w_disable + btn_gap;
    move_ctrl(handles.plugin_validate_btn, bx, y, w_validate, btn_h);
    bx += w_validate + btn_gap;
    move_ctrl(handles.plugin_open_dir_btn, bx, y, w_open_dir, btn_h);
    y += btn_h + s(6);

    // 4. 操作ボタン行 2（左: 追加操作、右端: 破壊的操作を視覚分離）
    let w_install = s(156);
    let w_import = s(148);
    let w_uninstall = s(172);
    move_ctrl(handles.plugin_install_btn, inner_x, y, w_install, btn_h);
    move_ctrl(
        handles.plugin_import_btn,
        inner_x + w_install + btn_gap,
        y,
        w_import,
        btn_h,
    );
    move_ctrl(
        handles.plugin_uninstall_btn,
        inner_x + content_w - w_uninstall,
        y,
        w_uninstall,
        btn_h,
    );
    y += btn_h + s(8);

    // 5. 詳細・検証結果欄
    move_ctrl(handles.plugin_detail_label, inner_x, y, content_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.plugin_detail_edit, inner_x, y, content_w, detail_h);
}

fn layout_maintenance_tab(handles: &ControlHandles, page_rc: &RECT, dpi: u32) {
    let s = |v: i32| scale_dpi(v, dpi);
    let inner_x = page_rc.left + s(12);
    let inner_top = page_rc.top + s(6);
    let inner_bottom = (page_rc.bottom - s(8)).max(inner_top + s(200));
    let content_w = (page_rc.right - page_rc.left - s(24)).max(s(320));

    let grp_x = inner_x + s(12);
    let grp_w = (content_w - s(24)).max(s(280));
    let label_h = s(18);
    let btn_h = s(26);
    let btn_gap = s(8);
    let row_gap = s(6);
    let mut y = inner_top;

    // 1. Antigravity CLI グループ
    let cli_group_top = y;
    let update_btn_w = s(164);
    y += s(20);
    move_ctrl(
        handles.maint_update_desc,
        grp_x,
        y,
        (grp_w - update_btn_w - btn_gap).max(s(140)),
        btn_h,
    );
    move_ctrl(
        handles.maint_update_btn,
        grp_x + grp_w - update_btn_w,
        y,
        update_btn_w,
        btn_h,
    );
    y += btn_h + s(8);
    move_ctrl(
        handles.maint_cli_group,
        inner_x,
        cli_group_top,
        content_w,
        y - cli_group_top,
    );
    y += row_gap;

    // 2. バックグラウンドサービスグループ（共有サーバー / リモートコントロール: 説明行＋ボタン行の2段配置）
    let svc_group_top = y;
    let svc_btn1_w = s(116);
    let svc_btn2_w = s(124);
    let svc_btn3_w = s(124);
    let svc_btn2_x = grp_x + svc_btn1_w + btn_gap;
    let svc_btn3_x = svc_btn2_x + svc_btn2_w + btn_gap;
    y += s(20);
    move_ctrl(handles.maint_srv_desc, grp_x, y, grp_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.maint_srv_status_btn, grp_x, y, svc_btn1_w, btn_h);
    move_ctrl(
        handles.maint_srv_start_btn,
        svc_btn2_x,
        y,
        svc_btn2_w,
        btn_h,
    );
    move_ctrl(handles.maint_srv_stop_btn, svc_btn3_x, y, svc_btn3_w, btn_h);
    y += btn_h + s(5);
    move_ctrl(handles.maint_rc_desc, grp_x, y, grp_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.maint_rc_status_btn, grp_x, y, svc_btn1_w, btn_h);
    move_ctrl(handles.maint_rc_start_btn, svc_btn2_x, y, svc_btn2_w, btn_h);
    move_ctrl(handles.maint_rc_stop_btn, svc_btn3_x, y, svc_btn3_w, btn_h);
    y += btn_h + s(8);
    move_ctrl(
        handles.maint_svc_group,
        inner_x,
        svc_group_top,
        content_w,
        y - svc_group_top,
    );
    y += row_gap;

    // 3. 会話データの管理グループ
    let conv_group_top = y;
    let dry_btn_w = s(160);
    let exec_btn_w = s(188);
    y += s(20);

    // 3-1. 古い会話の削除
    move_ctrl(handles.maint_clean_desc, grp_x, y, grp_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.maint_clean_dry_btn, grp_x, y, dry_btn_w, btn_h);
    move_ctrl(
        handles.maint_clean_exec_btn,
        grp_x + dry_btn_w + btn_gap,
        y,
        exec_btn_w,
        btn_h,
    );
    y += btn_h + s(5);

    // 3-2. 会話データベースの圧縮
    move_ctrl(handles.maint_compact_desc, grp_x, y, grp_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.maint_compact_dry_btn, grp_x, y, dry_btn_w, btn_h);
    move_ctrl(
        handles.maint_compact_exec_btn,
        grp_x + dry_btn_w + btn_gap,
        y,
        exec_btn_w,
        btn_h,
    );
    y += btn_h + s(5);

    // 3-3. 圧縮前のバックアップ削除
    move_ctrl(handles.maint_del_backup_desc, grp_x, y, grp_w, label_h);
    y += label_h + s(2);
    move_ctrl(handles.maint_del_backup_dry_btn, grp_x, y, dry_btn_w, btn_h);
    move_ctrl(
        handles.maint_del_backup_exec_btn,
        grp_x + dry_btn_w + btn_gap,
        y,
        exec_btn_w,
        btn_h,
    );
    y += btn_h + s(8);
    move_ctrl(
        handles.maint_conv_group,
        inner_x,
        conv_group_top,
        content_w,
        y - conv_group_top,
    );
    y += row_gap;

    // 4. 実行結果出力欄
    let copy_w = s(96);
    let clear_w = s(84);
    let clear_x = inner_x + content_w - clear_w;
    let copy_x = clear_x - btn_gap - copy_w;
    move_ctrl(
        handles.maint_output_label,
        inner_x,
        y,
        (copy_x - inner_x - btn_gap).max(s(100)),
        btn_h,
    );
    move_ctrl(handles.maint_output_copy_btn, copy_x, y, copy_w, btn_h);
    move_ctrl(handles.maint_output_clear_btn, clear_x, y, clear_w, btn_h);
    y += btn_h + s(4);

    let output_h = (inner_bottom - y).max(s(80));
    move_ctrl(handles.maint_output_edit, inner_x, y, content_w, output_h);
}

pub(crate) fn update_plugin_list_columns(listview: HWND, list_w: i32, dpi: u32) {
    if listview == 0 {
        return;
    }
    let avail = (list_w - scale_dpi(24, dpi)).max(scale_dpi(320, dpi));
    let w0 = (avail * 32) / 100;
    let w1 = (avail * 14) / 100;
    let w2 = (avail * 16) / 100;
    let w3 = (avail - w0 - w1 - w2).max(scale_dpi(90, dpi));
    unsafe {
        SendMessageW(listview, LVM_SETCOLUMNWIDTH, 0, w0 as LPARAM);
        SendMessageW(listview, LVM_SETCOLUMNWIDTH, 1, w1 as LPARAM);
        SendMessageW(listview, LVM_SETCOLUMNWIDTH, 2, w2 as LPARAM);
        SendMessageW(listview, LVM_SETCOLUMNWIDTH, 3, w3 as LPARAM);
    }
}

fn move_ctrl(hwnd: HWND, x: i32, y: i32, w: i32, h: i32) {
    if hwnd != 0 {
        unsafe {
            MoveWindow(hwnd, x, y, w, h, 1);
        }
    }
}

pub(crate) fn set_combo_items<S: AsRef<str>>(hwnd_combo: HWND, items: &[S], selected_idx: usize) {
    if hwnd_combo == 0 {
        return;
    }
    unsafe {
        SendMessageW(hwnd_combo, CB_RESETCONTENT, 0, 0);
        for item in items {
            let wide = to_wide(item.as_ref());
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
    is_combo_dropped(handles.model_combo)
        || is_combo_dropped(handles.effort_combo)
        || is_combo_dropped(handles.mode_combo)
}

pub(crate) fn is_ctrl_a_target(handles: &ControlHandles, hwnd_focus: HWND) -> bool {
    if hwnd_focus == 0 {
        return false;
    }
    if hwnd_focus == handles.quota_edit
        || hwnd_focus == handles.preview_edit
        || hwnd_focus == handles.status_edit
        || hwnd_focus == handles.remote_proj_edit
        || hwnd_focus == handles.plugin_detail_edit
        || hwnd_focus == handles.maint_output_edit
    {
        return true;
    }
    if handles.ws_combo != 0 {
        let mut info = COMBOBOXINFO::default();
        if unsafe { GetComboBoxInfo(handles.ws_combo, &raw mut info) } != 0
            && info.hwndItem == hwnd_focus
        {
            return true;
        }
    }
    false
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
        handles.target_combo,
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

pub(crate) fn set_quota_text(handles: &ControlHandles, text: &str) {
    set_window_text(handles.quota_edit, text);
}
