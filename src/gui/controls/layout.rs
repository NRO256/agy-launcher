use super::super::ffi::*;
use super::super::helpers::scale_dpi;
use super::ControlHandles;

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

fn update_plugin_list_columns(listview: HWND, list_w: i32, dpi: u32) {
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
