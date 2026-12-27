use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null_mut;
use std::sync::Once;

use super::ffi::*;
use super::helpers::to_wide;
use super::modal::{
    ModalLoopOptions, ModalWindowSpec, handle_modal_theme_message, run_modal_window,
};

const ABOUT_WINDOW_CLASS: &str = "AgyLauncherAboutDialogClass";
const ABOUT_TITLE: &str = "バージョン情報";

pub(crate) const APP_NAME: &str = "agy-launcher";
pub(crate) const APP_AUTHOR: &str = "NRO / Antigravity";
pub(crate) const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub(crate) const APP_LICENSE: &str = "MIT License";
pub(crate) const APP_PORTAL_URL: &str = "https://nro256.github.io/portal/";
pub(crate) const APP_DOWNLOAD_URL: &str = "https://github.com/NRO256/agy-launcher/releases";

const IDC_ABOUT_INFO_EDIT: usize = 3001;

const ABOUT_CLIENT_W: i32 = 420;
const ABOUT_CLIENT_H: i32 = 172;

static REGISTER_ABOUT_CLASS: Once = Once::new();

struct AboutDialogState {
    closed: Cell<bool>,
}

/// バージョン情報ダイアログに表示する 4 項目（ソフトウェア名・作成者・バージョン・ライセンス）を生成する。
pub(crate) fn format_about_summary_text() -> String {
    format!(
        "ソフトウェア名: {APP_NAME}\r\n作成者: {APP_AUTHOR}\r\nバージョン: {APP_VERSION}\r\nライセンス: {APP_LICENSE}"
    )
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

fn handle_about_message(hwnd: HWND, msg: UINT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if let Some(res) = handle_modal_theme_message(hwnd, msg, w_param, l_param) {
        return res;
    }
    match msg {
        DM_GETDEFID => (DC_HASDEFID << 16) | (IDOK as LRESULT),
        WM_COMMAND => {
            let ctrl_id = w_param & 0xFFFF;
            let notify = ((w_param >> 16) & 0xFFFF) as u16;
            if matches!(ctrl_id, IDOK | IDCANCEL) && notify == BN_CLICKED {
                mark_about_closed(hwnd);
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

fn ensure_about_class() -> Vec<u16> {
    let class_w = to_wide(ABOUT_WINDOW_CLASS);
    let h_inst = unsafe { GetModuleHandleW(null_mut()) };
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
    class_w
}

pub(crate) fn show_about_dialog(parent: HWND) {
    let class_w = ensure_about_class();
    let _ = run_modal_window(
        ModalWindowSpec {
            parent,
            class_w: &class_w,
            title: ABOUT_TITLE,
            client_size_96: (ABOUT_CLIENT_W, ABOUT_CLIENT_H),
            resizable: false,
        },
        |ctx, client_w, client_h| {
            let margin = ctx.s(14);
            let content_w = client_w - margin * 2;
            let btn_h = ctx.s(32);
            let ok_w = ctx.s(96);
            let btn_y = client_h - margin - btn_h;
            let info_h = (btn_y - margin - ctx.s(12)).max(ctx.s(84));

            let info_text = format_about_summary_text();
            let info_edit = ctx.create_child(
                0,
                "EDIT",
                &info_text,
                WS_TABSTOP | ES_MULTILINE | ES_READONLY | ES_AUTOHSCROLL | WS_BORDER,
                (margin, margin, content_w, info_h),
                IDC_ABOUT_INFO_EDIT,
            );
            let _ok_btn = ctx.create_child(
                0,
                "BUTTON",
                "OK",
                WS_TABSTOP | BS_DEFPUSHBUTTON,
                (client_w - margin - ok_w, btn_y, ok_w, btn_h),
                IDOK,
            );
            if info_edit != 0 {
                unsafe {
                    SendMessageW(info_edit, EM_SETSEL, 0, 0);
                }
            }
            (
                AboutDialogState {
                    closed: Cell::new(false),
                },
                ModalLoopOptions {
                    initial_focus: info_edit,
                    multiline_tab_escape_hwnd: info_edit,
                    ctrl_a_edit_hwnd: info_edit,
                    ctrl_a_combo_hwnd: 0,
                },
            )
        },
        |state| state.closed.get(),
        |_| (),
    );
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
    fn test_about_info_has_only_four_required_fields() {
        let summary = format_about_summary_text();
        let lines: Vec<&str> = summary.split("\r\n").collect();
        assert_eq!(lines.len(), 4, "About edit must contain exactly 4 lines");
        assert_eq!(lines[0], format!("ソフトウェア名: {APP_NAME}"));
        assert_eq!(lines[1], format!("作成者: {APP_AUTHOR}"));
        assert_eq!(
            lines[2],
            format!("バージョン: v{}", env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(lines[3], format!("ライセンス: {APP_LICENSE}"));
        assert!(!summary.contains("http://") && !summary.contains("https://"));
    }

    #[test]
    fn test_no_accelerator_conflicts_in_main_menus_and_dialogs() {
        let common_labels = ["ヘルプ(&H)", "状態(&T):", "閉じる(&C)"];

        let launch_labels = [
            "ワークスペース(&W):",
            "参照(&B)...",
            "起動方法(&K):",
            "リモートエージェントで起動(&G)（--remote-agent）",
            "リモートプロジェクト(&J):",
            "モデル(&M):",
            "更新(&R)",
            "残量(&Q):",
            "推論の深さ(&E):",
            "実行モード(&P):",
            "直近の会話を再開する(&U)（--continue）",
            "リモートコントロールを有効にする(&N)（--remote-control）",
            "サンドボックスを有効にする(&S)",
            "すべてのツール権限確認をスキップ(&D)（毎回初期化）",
            "実行コマンドプレビュー(&V):",
            "コピー(&Y)",
            "開く(&O)",
        ];

        let plugin_labels = [
            "プラグイン一覧(&L):",
            "更新(&R)",
            "有効化(&E)",
            "無効化(&D)",
            "検証(&V)",
            "フォルダを開く(&F)",
            "アンインストール(&U)...",
            "インストール(&I)...",
            "インポート(&M)...",
            "詳細(&P):",
        ];

        let maintenance_labels = [
            "アップデート(&U)...",
            "状態確認(&S)",
            "起動(&A)",
            "停止(&O)...",
            "状態確認(&R)",
            "常駐開始(&I)...",
            "常駐停止(&X)...",
            "削除プレビュー(&P)",
            "古い会話を削除(&D)...",
            "圧縮プレビュー(&V)",
            "データベースを圧縮(&M)...",
            "バックアップ確認(&K)",
            "バックアップを削除(&B)...",
            "実行結果(&L):",
            "コピー(&Y)",
            "クリア(&E)",
        ];

        for (tab_name, tab_labels) in [
            ("launch tab", launch_labels.as_slice()),
            ("plugin tab", plugin_labels.as_slice()),
            ("maintenance tab", maintenance_labels.as_slice()),
        ] {
            let mut seen = HashSet::new();
            for label in common_labels.iter().chain(tab_labels.iter()) {
                let key = extract_access_key(label)
                    .unwrap_or_else(|| panic!("missing access key in {tab_name}: {label}"));
                assert!(
                    seen.insert(key),
                    "duplicate accelerator '&{key}' in {tab_name}: {label}"
                );
            }
        }

        let help_menu_labels = [
            "公開ポータルサイトを開く(&P)...",
            "ダウンロード・リリースページを開く(&R)...",
            "バージョン情報(&A)...",
        ];
        let mut seen_help = HashSet::new();
        for label in help_menu_labels {
            let key = extract_access_key(label)
                .unwrap_or_else(|| panic!("missing access key in help menu: {label}"));
            assert!(
                seen_help.insert(key),
                "duplicate accelerator '&{key}' in help menu: {label}"
            );
        }

        let dialogs: [(&str, &[&str]); 3] = [
            (
                "install",
                &[
                    "対象（プラグイン名、plugin@marketplace、フォルダ、URL）(&T):",
                    "フォルダ参照(&B)...",
                    "インストール(&I)",
                    "キャンセル(&C)",
                ],
            ),
            (
                "import",
                &[
                    "取り込み元（gemini、claude、またはフォルダパス）(&S):",
                    "フォルダ参照(&B)...",
                    "インポート(&M)",
                    "キャンセル(&C)",
                ],
            ),
            ("validate", &["コピー(&Y)"]),
        ];

        for (dlg_name, labels) in dialogs {
            let mut seen = HashSet::new();
            for label in labels {
                let key = extract_access_key(label)
                    .unwrap_or_else(|| panic!("missing access key in {dlg_name}: {label}"));
                assert!(
                    seen.insert(key),
                    "duplicate {dlg_name} dialog accelerator '&{key}' in: {label}"
                );
            }
        }
    }
}
