#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintenanceOpKind {
    CliUpdate,
    ServerStatus,
    ServerStart,
    ServerStop,
    RemoteControlStatus,
    RemoteControlStart,
    RemoteControlStop,
    ConversationsCleanDryRun,
    ConversationsCleanExecute,
    ConversationsCompactDryRun,
    ConversationsCompactExecute,
    ConversationsDeleteBackupsDryRun,
    ConversationsDeleteBackupsExecute,
}

pub const DEFAULT_CLEAN_OLDER_THAN: &str = "30d";
pub const DEFAULT_CLEAN_KEEP_RECENT: &str = "10";

impl MaintenanceOpKind {
    pub fn label_ja(self) -> &'static str {
        match self {
            Self::CliUpdate => "Antigravity CLI のアップデート",
            Self::ServerStatus => "共有サーバーの状態確認",
            Self::ServerStart => "共有サーバーの起動",
            Self::ServerStop => "共有サーバーの停止",
            Self::RemoteControlStatus => "リモートコントロールの状態確認",
            Self::RemoteControlStart => "リモートコントロールの常駐開始",
            Self::RemoteControlStop => "リモートコントロールの常駐停止",
            Self::ConversationsCleanDryRun => "古い会話の削除（プレビュー）",
            Self::ConversationsCleanExecute => "古い会話の削除",
            Self::ConversationsCompactDryRun => "会話データベースの圧縮（プレビュー）",
            Self::ConversationsCompactExecute => "会話データベースの圧縮",
            Self::ConversationsDeleteBackupsDryRun => "圧縮前バックアップの確認（プレビュー）",
            Self::ConversationsDeleteBackupsExecute => "圧縮前のバックアップ削除",
        }
    }

    pub fn cli_args(self) -> &'static [&'static str] {
        match self {
            Self::CliUpdate => &["update"],
            Self::ServerStatus => &["server", "status"],
            Self::ServerStart => &["server", "start"],
            Self::ServerStop => &["server", "stop"],
            Self::RemoteControlStatus => &["remote-control", "status"],
            Self::RemoteControlStart => &["remote-control", "start"],
            Self::RemoteControlStop => &["remote-control", "stop"],
            Self::ConversationsCleanDryRun => &[
                "conversations",
                "clean",
                "--older-than",
                DEFAULT_CLEAN_OLDER_THAN,
                "--keep-recent",
                DEFAULT_CLEAN_KEEP_RECENT,
                "--dry-run",
            ],
            Self::ConversationsCleanExecute => &[
                "conversations",
                "clean",
                "--older-than",
                DEFAULT_CLEAN_OLDER_THAN,
                "--keep-recent",
                DEFAULT_CLEAN_KEEP_RECENT,
                "--yes",
            ],
            Self::ConversationsCompactDryRun => &["conversations", "compact", "--dry-run"],
            Self::ConversationsCompactExecute => &["conversations", "compact", "--yes"],
            Self::ConversationsDeleteBackupsDryRun => {
                &["conversations", "compact", "--delete-backups", "--dry-run"]
            }
            Self::ConversationsDeleteBackupsExecute => {
                &["conversations", "compact", "--delete-backups", "--yes"]
            }
        }
    }

    pub fn command_preview(self) -> String {
        format!("agy {}", self.cli_args().join(" "))
    }

    pub fn spawns_background_daemon(self) -> bool {
        matches!(self, Self::ServerStart | Self::RemoteControlStart)
    }

    pub fn timeout_ms(self) -> u64 {
        match self {
            Self::CliUpdate => 180_000,
            Self::ServerStatus
            | Self::ServerStart
            | Self::ServerStop
            | Self::RemoteControlStatus
            | Self::RemoteControlStart
            | Self::RemoteControlStop => 30_000,
            Self::ConversationsCleanDryRun
            | Self::ConversationsCompactDryRun
            | Self::ConversationsDeleteBackupsDryRun => 60_000,
            Self::ConversationsCleanExecute
            | Self::ConversationsCompactExecute
            | Self::ConversationsDeleteBackupsExecute => 120_000,
        }
    }

    pub fn requires_confirmation(self) -> bool {
        matches!(
            self,
            Self::CliUpdate
                | Self::ServerStop
                | Self::RemoteControlStart
                | Self::RemoteControlStop
                | Self::ConversationsCleanExecute
                | Self::ConversationsCompactExecute
                | Self::ConversationsDeleteBackupsExecute
        )
    }

    pub fn confirm_prompt(self) -> Option<(&'static str, String)> {
        let cmd = self.command_preview();
        match self {
            Self::CliUpdate => Some((
                "CLI アップデートの確認",
                format!(
                    "Antigravity CLI を最新バージョンへアップデートしますか？\n\n実行コマンド:\n{cmd}\n\n実行中は操作を完了するまでお待ちください。"
                ),
            )),
            Self::ServerStop => Some((
                "共有サーバー停止の確認",
                format!(
                    "実行中の共有ローカル CLI サーバーを停止しますか？\n他のターミナルで進行中のセッションに影響する場合があります。\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::RemoteControlStart => Some((
                "リモートコントロール常駐開始の確認",
                format!(
                    "この PC にリモートコントロールのバックグラウンド常駐を登録して開始しますか？\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::RemoteControlStop => Some((
                "リモートコントロール常駐停止の確認",
                format!(
                    "リモートコントロールのバックグラウンド常駐を停止して登録を解除しますか？\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::ConversationsCleanExecute => Some((
                "古い会話の削除確認",
                format!(
                    "直近{DEFAULT_CLEAN_KEEP_RECENT}件を残して、30日以上前の古い会話を削除します。\nこの操作は取り消せません。続行してもよろしいですか？\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::ConversationsCompactExecute => Some((
                "会話データベース圧縮の確認",
                format!(
                    "会話データベースを圧縮しますか？\n元のデータはバックアップ（conversations_precompact/）として保持されます。\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::ConversationsDeleteBackupsExecute => Some((
                "圧縮前バックアップの削除確認",
                format!(
                    "compact 実行時に作成された conversations_precompact/ を削除して空き容量を確保します。\n削除後は圧縮前の状態へ戻せなくなります。続行してもよろしいですか？\n\n実行コマンド:\n{cmd}"
                ),
            )),
            Self::ServerStatus
            | Self::ServerStart
            | Self::RemoteControlStatus
            | Self::ConversationsCleanDryRun
            | Self::ConversationsCompactDryRun
            | Self::ConversationsDeleteBackupsDryRun => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintenanceOpResult {
    pub op: MaintenanceOpKind,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub summary: String,
    pub raw_output: String,
}

impl MaintenanceOpResult {
    pub fn format_output_text(&self) -> String {
        let badge = if self.success { "[成功]" } else { "[失敗]" };
        let code_text = self
            .exit_code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "不明".to_string());
        let cleaned = strip_ansi_and_normalize_newlines(&self.raw_output);
        let body = if cleaned.trim().is_empty() {
            "（出力はありませんでした）".to_string()
        } else {
            cleaned
        };
        let mut out = format!(
            "{badge} {}\r\nコマンド: {}\r\n終了コード: {code_text}\r\n----------------------------------------\r\n{body}",
            self.op.label_ja(),
            self.op.command_preview(),
        );
        if self.success && self.op == MaintenanceOpKind::CliUpdate {
            out.push_str(
                "\r\n----------------------------------------\r\nモデル一覧を最新化するには、「起動」タブの「更新」を実行してください。",
            );
        }
        out
    }
}

/// CLI 出力に含まれる ANSI エスケープシーケンスを除去し、Win32 EDIT 向けに改行を CRLF へ正規化する。
pub fn strip_ansi_and_normalize_newlines(raw: &str) -> String {
    let mut stripped = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // CSI シーケンス: 終端バイト 0x40..=0x7E まで読み飛ばす
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC シーケンス: BEL (\x07) または ST (\x1b\\) まで読み飛ばす
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
            continue;
        }
        stripped.push(ch);
    }

    let mut out = String::with_capacity(stripped.len());
    let mut s_chars = stripped.chars().peekable();
    while let Some(ch) = s_chars.next() {
        match ch {
            '\r' => {
                if s_chars.peek() == Some(&'\n') {
                    s_chars.next();
                }
                out.push_str("\r\n");
            }
            '\n' => out.push_str("\r\n"),
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out.trim_end_matches("\r\n").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_maintenance_op_cli_args_and_previews() {
        assert_eq!(MaintenanceOpKind::CliUpdate.cli_args(), &["update"]);
        assert_eq!(MaintenanceOpKind::CliUpdate.command_preview(), "agy update");
        assert_eq!(
            MaintenanceOpKind::ServerStatus.command_preview(),
            "agy server status"
        );
        assert_eq!(
            MaintenanceOpKind::ServerStart.command_preview(),
            "agy server start"
        );
        assert_eq!(
            MaintenanceOpKind::ServerStop.command_preview(),
            "agy server stop"
        );
        assert_eq!(
            MaintenanceOpKind::RemoteControlStatus.command_preview(),
            "agy remote-control status"
        );
        assert_eq!(
            MaintenanceOpKind::RemoteControlStart.command_preview(),
            "agy remote-control start"
        );
        assert_eq!(
            MaintenanceOpKind::RemoteControlStop.command_preview(),
            "agy remote-control stop"
        );

        assert_eq!(
            MaintenanceOpKind::ConversationsCleanDryRun.cli_args(),
            &[
                "conversations",
                "clean",
                "--older-than",
                "30d",
                "--keep-recent",
                "10",
                "--dry-run"
            ]
        );
        assert_eq!(
            MaintenanceOpKind::ConversationsCleanExecute.cli_args(),
            &[
                "conversations",
                "clean",
                "--older-than",
                "30d",
                "--keep-recent",
                "10",
                "--yes"
            ]
        );
        assert_eq!(
            MaintenanceOpKind::ConversationsCompactDryRun.cli_args(),
            &["conversations", "compact", "--dry-run"]
        );
        assert_eq!(
            MaintenanceOpKind::ConversationsCompactExecute.cli_args(),
            &["conversations", "compact", "--yes"]
        );
        assert_eq!(
            MaintenanceOpKind::ConversationsDeleteBackupsDryRun.cli_args(),
            &["conversations", "compact", "--delete-backups", "--dry-run"]
        );
        assert_eq!(
            MaintenanceOpKind::ConversationsDeleteBackupsExecute.cli_args(),
            &["conversations", "compact", "--delete-backups", "--yes"]
        );
    }

    #[test]
    fn test_maintenance_op_confirmation_and_timeouts() {
        assert!(!MaintenanceOpKind::ServerStatus.requires_confirmation());
        assert!(!MaintenanceOpKind::ServerStart.requires_confirmation());
        assert!(!MaintenanceOpKind::RemoteControlStatus.requires_confirmation());
        assert!(!MaintenanceOpKind::ConversationsCleanDryRun.requires_confirmation());
        assert!(!MaintenanceOpKind::ConversationsCompactDryRun.requires_confirmation());
        assert!(!MaintenanceOpKind::ConversationsDeleteBackupsDryRun.requires_confirmation());
        assert!(
            MaintenanceOpKind::ConversationsCleanDryRun
                .confirm_prompt()
                .is_none()
        );

        for op in [
            MaintenanceOpKind::CliUpdate,
            MaintenanceOpKind::ServerStop,
            MaintenanceOpKind::RemoteControlStart,
            MaintenanceOpKind::RemoteControlStop,
            MaintenanceOpKind::ConversationsCleanExecute,
            MaintenanceOpKind::ConversationsCompactExecute,
            MaintenanceOpKind::ConversationsDeleteBackupsExecute,
        ] {
            assert!(op.requires_confirmation());
            let (title, body) = op.confirm_prompt().expect("confirm prompt required");
            assert!(!title.is_empty());
            assert!(body.contains(&op.command_preview()));
        }

        assert!(
            MaintenanceOpKind::CliUpdate.timeout_ms()
                >= MaintenanceOpKind::ConversationsCompactExecute.timeout_ms()
        );
        assert!(
            MaintenanceOpKind::ConversationsCompactExecute.timeout_ms()
                > MaintenanceOpKind::ConversationsCleanDryRun.timeout_ms()
        );
    }

    #[test]
    fn test_strip_ansi_and_normalize_newlines() {
        let raw = "\x1b[32mUpdated\x1b[0m\nLine2\r\n\x1b]0;title\x07Line3\rLine4\x00\n";
        let normalized = strip_ansi_and_normalize_newlines(raw);
        assert_eq!(normalized, "Updated\r\nLine2\r\nLine3\r\nLine4");
    }

    #[test]
    fn test_strip_ansi_edge_cases_and_multibyte_preservation() {
        assert_eq!(strip_ansi_and_normalize_newlines(""), "");
        assert_eq!(strip_ansi_and_normalize_newlines("\r\n\n\r"), "");
        // OSC ST (\x1b\\) 終端・未終端 CSI・タブ・日本語マルチバイトの保持
        let raw = "対象\t件数: 3件\x1b]8;;https://example.com\x1b\\リンク\x1b[31";
        assert_eq!(
            strip_ansi_and_normalize_newlines(raw),
            "対象\t件数: 3件リンク"
        );
        // 単独 ESC 末尾でも安全に終了すること
        assert_eq!(strip_ansi_and_normalize_newlines("完了\x1b"), "完了");
    }

    #[test]
    fn test_format_output_text_success_and_failure() {
        let ok = MaintenanceOpResult {
            op: MaintenanceOpKind::CliUpdate,
            success: true,
            exit_code: Some(0),
            summary: "ok".to_string(),
            raw_output: "\x1b[32mAlready up to date.\x1b[0m\n".to_string(),
        };
        let text = ok.format_output_text();
        assert!(text.starts_with("[成功] Antigravity CLI のアップデート\r\n"));
        assert!(text.contains("コマンド: agy update\r\n"));
        assert!(text.contains("終了コード: 0\r\n"));
        assert!(text.contains("Already up to date."));
        assert!(text.contains("「起動」タブの「更新」"));

        let fail = MaintenanceOpResult {
            op: MaintenanceOpKind::ConversationsDeleteBackupsExecute,
            success: false,
            exit_code: None,
            summary: "failed".to_string(),
            raw_output: String::new(),
        };
        let fail_text = fail.format_output_text();
        assert!(fail_text.starts_with("[失敗] 圧縮前のバックアップ削除\r\n"));
        assert!(fail_text.contains("終了コード: 不明\r\n"));
        assert!(fail_text.contains("（出力はありませんでした）"));
    }

    #[test]
    fn test_spawns_background_daemon_classification() {
        assert!(MaintenanceOpKind::ServerStart.spawns_background_daemon());
        assert!(MaintenanceOpKind::RemoteControlStart.spawns_background_daemon());
        for op in [
            MaintenanceOpKind::CliUpdate,
            MaintenanceOpKind::ServerStatus,
            MaintenanceOpKind::ServerStop,
            MaintenanceOpKind::RemoteControlStatus,
            MaintenanceOpKind::RemoteControlStop,
            MaintenanceOpKind::ConversationsCleanDryRun,
            MaintenanceOpKind::ConversationsCleanExecute,
            MaintenanceOpKind::ConversationsCompactDryRun,
            MaintenanceOpKind::ConversationsCompactExecute,
            MaintenanceOpKind::ConversationsDeleteBackupsDryRun,
            MaintenanceOpKind::ConversationsDeleteBackupsExecute,
        ] {
            assert!(
                !op.spawns_background_daemon(),
                "{op:?} should not spawn daemon"
            );
        }
    }
}
