use std::ptr::{null, null_mut};

use crate::app::ActiveTab;

use super::super::ffi::*;
use super::super::helpers::to_wide;
use super::dark_draw::{
    DISABLED_CHECKBOX_DARK_SUBCLASS_ID, DISABLED_STATIC_DARK_SUBCLASS_ID,
    LISTVIEW_HEADER_DARK_SUBCLASS_ID, disabled_checkbox_dark_subclass_proc,
    disabled_static_dark_subclass_proc, listview_header_dark_subclass_proc,
};
use super::dark_tab::{TAB_DARK_SUBCLASS_ID, tab_dark_subclass_proc};
use super::*;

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
        if handles.plugin_listview != 0 {
            SetWindowSubclass(
                handles.plugin_listview,
                listview_header_dark_subclass_proc,
                LISTVIEW_HEADER_DARK_SUBCLASS_ID,
                0,
            );
        }
        for label_hwnd in [
            handles.remote_proj_label,
            handles.model_label,
            handles.effort_label,
            handles.mode_label,
        ] {
            if label_hwnd != 0 {
                SetWindowSubclass(
                    label_hwnd,
                    disabled_static_dark_subclass_proc,
                    DISABLED_STATIC_DARK_SUBCLASS_ID,
                    0,
                );
            }
        }
        for chk_hwnd in [
            handles.remote_agent_chk,
            handles.continue_chk,
            handles.remote_ctrl_chk,
            handles.sandbox_chk,
            handles.skip_perm_chk,
        ] {
            if chk_hwnd != 0 {
                SetWindowSubclass(
                    chk_hwnd,
                    disabled_checkbox_dark_subclass_proc,
                    DISABLED_CHECKBOX_DARK_SUBCLASS_ID,
                    0,
                );
            }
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
