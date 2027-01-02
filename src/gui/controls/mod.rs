mod create;
mod dark_draw;
mod dark_tab;
mod layout;

use super::ffi::*;
use super::helpers::{set_window_text, to_wide};
use super::theme::{
    apply_classic_on_dark_theme, apply_combobox_theme, apply_control_theme, apply_listview_theme,
};

pub(crate) use create::{create_controls, show_tab_controls};
pub(crate) use layout::layout_controls;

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
        handles.target_combo,
        handles.model_combo,
        handles.effort_combo,
        handles.mode_combo,
    ] {
        apply_combobox_theme(hwnd, high_contrast, dark_mode);
    }

    for hwnd in [
        handles.ws_browse,
        handles.remote_proj_edit,
        handles.model_refresh,
        handles.quota_edit,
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
