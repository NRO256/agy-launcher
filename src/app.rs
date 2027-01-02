use std::collections::VecDeque;
use std::path::Path;

use crate::catalog::{Catalog, EffortOption, ModelGroup};
use crate::command::{
    LaunchSpec, LaunchTarget, build_preview_command, validate_remote_project,
    validate_workspace_str,
};
use crate::config::{AppConfig, DataPaths, atomic_write_file};
use crate::gui::controls::ControlHandles;
use crate::gui::theme::{QuotaTone, StatusTone, classify_quota_tone};
use crate::maintenance::{MaintenanceOpKind, MaintenanceOpResult};
use crate::plugin::{PluginInfo, PluginListState, PluginValidateReport};
use crate::quota::{QuotaReport, format_quota_for_model, min_remaining_pct_for_model};

pub const DEFAULT_MAINTENANCE_OUTPUT_TEXT: &str =
    "実行したい管理操作のボタンを押すと、ここに実行結果が表示されます。";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveTab {
    #[default]
    Launch,
    Plugins,
    Maintenance,
}

impl ActiveTab {
    pub const fn tab_index(self) -> usize {
        match self {
            Self::Launch => 0,
            Self::Plugins => 1,
            Self::Maintenance => 2,
        }
    }

    pub const fn from_tab_index(idx: usize) -> Self {
        match idx {
            1 => Self::Plugins,
            2 => Self::Maintenance,
            _ => Self::Launch,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Launch => Self::Plugins,
            Self::Plugins => Self::Maintenance,
            Self::Maintenance => Self::Launch,
        }
    }

    pub const fn prev(self) -> Self {
        match self {
            Self::Launch => Self::Maintenance,
            Self::Plugins => Self::Launch,
            Self::Maintenance => Self::Plugins,
        }
    }

    pub const fn label_ja(self) -> &'static str {
        match self {
            Self::Launch => "起動タブ",
            Self::Plugins => "プラグイン管理タブ",
            Self::Maintenance => "管理タブ",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaState {
    Loading,
    Loaded(QuotaReport),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeItem {
    pub label: String,
    pub flag_value: Option<String>,
}

pub const MAX_PENDING_DIALOGS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingDialog {
    ValidateResult { label: String, report_text: String },
    Error { title: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchSpecError {
    Workspace(String),
    RemoteProject(String),
    Other(String),
}

impl LaunchSpecError {
    pub fn message(&self) -> &str {
        match self {
            Self::Workspace(m) | Self::RemoteProject(m) | Self::Other(m) => m,
        }
    }

    pub fn into_message(self) -> String {
        match self {
            Self::Workspace(m) | Self::RemoteProject(m) | Self::Other(m) => m,
        }
    }
}

pub struct AppState {
    pub hwnd_main: isize,
    pub config: AppConfig,
    pub catalog: Catalog,
    pub data_paths: DataPaths,
    pub selected_model_idx: usize,
    pub selected_effort_idx: usize,
    pub modes: Vec<ModeItem>,
    pub selected_mode_idx: usize,
    pub launch_target: LaunchTarget,
    pub remote_agent: bool,
    pub remote_project: String,
    pub remote_control: bool,
    pub continue_session: bool,
    pub sandbox: bool,
    pub dangerously_skip_permissions: bool,
    pub user_changed_model: bool,
    pub initial_model_matched: bool,
    pub is_refreshing: bool,
    pub pending_catalog_reload: bool,
    pub preview_tone: QuotaTone,
    pub status_text: String,
    pub status_tone: StatusTone,
    pub quota_state: QuotaState,
    pub quota_announce_on_complete: bool,
    pub handles: ControlHandles,
    pub active_tab: ActiveTab,
    pub plugin_list_state: PluginListState,
    pub selected_plugin_name: Option<String>,
    pub plugin_list_loading: bool,
    pub plugin_op_busy: bool,
    pub plugin_detail_text: String,
    pub plugin_loaded_once: bool,
    pub last_validate_report: Option<PluginValidateReport>,
    pub modal_open: bool,
    pub pending_dialogs: VecDeque<PendingDialog>,
    pub maintenance_busy: bool,
    pub maintenance_running_op: Option<MaintenanceOpKind>,
    pub maintenance_output_text: String,
    pub last_maintenance_result: Option<MaintenanceOpResult>,
}

impl AppState {
    pub fn new(config: AppConfig, catalog: Catalog, data_paths: DataPaths) -> Self {
        let modes = build_mode_items(&catalog.help_modes);
        let launch_target = LaunchTarget::from_config_str(&config.launch_target);
        let mut state = Self {
            hwnd_main: 0,
            launch_target,
            remote_agent: config.remote_agent,
            remote_project: config.remote_project.clone(),
            remote_control: config.remote_control,
            continue_session: config.continue_session,
            sandbox: config.sandbox,
            config,
            catalog,
            data_paths,
            selected_model_idx: 0,
            selected_effort_idx: 0,
            modes,
            selected_mode_idx: 0,
            dangerously_skip_permissions: false,
            user_changed_model: false,
            initial_model_matched: false,
            is_refreshing: false,
            pending_catalog_reload: false,
            preview_tone: QuotaTone::Normal,
            status_text: String::new(),
            status_tone: StatusTone::Normal,
            quota_state: QuotaState::Loading,
            quota_announce_on_complete: false,
            handles: ControlHandles::default(),
            active_tab: ActiveTab::Launch,
            plugin_list_state: PluginListState::Idle,
            selected_plugin_name: None,
            plugin_list_loading: false,
            plugin_op_busy: false,
            plugin_detail_text: "プラグインを選択すると詳細が表示されます。".to_string(),
            plugin_loaded_once: false,
            last_validate_report: None,
            modal_open: false,
            pending_dialogs: VecDeque::new(),
            maintenance_busy: false,
            maintenance_running_op: None,
            maintenance_output_text: DEFAULT_MAINTENANCE_OUTPUT_TEXT.to_string(),
            last_maintenance_result: None,
        };
        state.apply_initial_selection();
        state.status_text = state.format_catalog_status();
        state
    }

    fn find_model_index(&self, model_key: &str) -> Option<usize> {
        if model_key.is_empty() {
            return None;
        }
        self.catalog.models.iter().position(|m| {
            m.base_name.eq_ignore_ascii_case(model_key)
                || m.base_id.eq_ignore_ascii_case(model_key)
                || m.efforts.iter().any(|e| {
                    e.variant_model_id
                        .as_deref()
                        .is_some_and(|vid| vid.eq_ignore_ascii_case(model_key))
                })
        })
    }

    fn find_effort_index(&self, effort_label: &str) -> usize {
        self.current_model()
            .and_then(|m| {
                m.efforts
                    .iter()
                    .position(|e| e.label.eq_ignore_ascii_case(effort_label))
            })
            .unwrap_or(0)
    }

    fn find_mode_index(&self, mode_flag: &str) -> usize {
        self.modes
            .iter()
            .position(|m| {
                m.flag_value
                    .as_deref()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(mode_flag)
            })
            .unwrap_or(0)
    }

    pub fn apply_initial_selection(&mut self) {
        if let Some(idx) = self.find_model_index(&self.config.last_model) {
            self.selected_model_idx = idx;
            self.initial_model_matched = true;
        } else {
            self.selected_model_idx = 0;
            self.initial_model_matched = false;
        }

        self.selected_effort_idx = self.find_effort_index(&self.config.last_effort);
        self.selected_mode_idx = self.find_mode_index(&self.config.last_mode);
    }

    pub fn current_model(&self) -> Option<&ModelGroup> {
        self.catalog.models.get(self.selected_model_idx)
    }

    pub fn current_effort(&self) -> Option<&EffortOption> {
        self.current_model()
            .and_then(|m| m.efforts.get(self.selected_effort_idx))
    }

    pub fn current_mode(&self) -> Option<&ModeItem> {
        self.modes.get(self.selected_mode_idx)
    }

    pub fn select_model(&mut self, new_idx: usize) {
        if new_idx >= self.catalog.models.len() {
            return;
        }
        self.user_changed_model = true;
        let prev_integrated = self.current_model().is_some_and(|m| m.is_integrated_effort);
        let prev_effort_label = self
            .current_effort()
            .map(|e| e.label.clone())
            .unwrap_or_default();
        self.selected_model_idx = new_idx;
        let next_integrated = self.current_model().is_some_and(|m| m.is_integrated_effort);
        if prev_integrated && !next_integrated {
            // 統合型から非統合型へ切り替えた場合は安全のため「既定（指定なし）」を初期選択にする
            self.selected_effort_idx = 0;
            return;
        }
        self.selected_effort_idx = self.find_effort_index(&prev_effort_label);
    }

    pub fn reload_catalog(&mut self, new_catalog: Catalog) {
        let prev_model_name = self
            .current_model()
            .map(|m| m.base_name.clone())
            .unwrap_or_default();
        let prev_model_id = self
            .current_model()
            .map(|m| m.base_id.clone())
            .unwrap_or_default();
        let prev_effort_label = self
            .current_effort()
            .map(|e| e.label.clone())
            .unwrap_or_default();
        let prev_mode_val = self
            .current_mode()
            .and_then(|m| m.flag_value.clone())
            .unwrap_or_default();

        self.modes = build_mode_items(&new_catalog.help_modes);
        self.catalog = new_catalog;

        if !self.user_changed_model
            && !self.initial_model_matched
            && !self.config.last_model.is_empty()
            && let Some(idx) = self.find_model_index(&self.config.last_model)
        {
            self.selected_model_idx = idx;
            self.initial_model_matched = true;
            self.selected_effort_idx = self.find_effort_index(&self.config.last_effort);
        } else {
            self.selected_model_idx = self
                .find_model_index(&prev_model_name)
                .or_else(|| self.find_model_index(&prev_model_id))
                .unwrap_or(0);
            self.selected_effort_idx = self.find_effort_index(&prev_effort_label);
        }

        self.selected_mode_idx = self.find_mode_index(&prev_mode_val);
        self.status_text = self.format_catalog_status();
        self.status_tone = StatusTone::Normal;
    }

    pub fn requires_local_workspace(&self) -> bool {
        !self.remote_agent && self.launch_target != LaunchTarget::AgentView
    }

    pub fn build_launch_spec(&self, workspace_input: &str) -> Result<LaunchSpec, String> {
        self.build_launch_spec_detailed(workspace_input)
            .map_err(LaunchSpecError::into_message)
    }

    pub fn build_launch_spec_detailed(
        &self,
        workspace_input: &str,
    ) -> Result<LaunchSpec, LaunchSpecError> {
        let ws = if self.requires_local_workspace() {
            validate_workspace_str(workspace_input)
                .map_err(LaunchSpecError::Workspace)?
                .to_string()
        } else if workspace_input.trim().is_empty() {
            String::new()
        } else {
            validate_workspace_str(workspace_input)
                .map_err(LaunchSpecError::Workspace)?
                .to_string()
        };

        let remote_project = if self.remote_agent && self.launch_target.uses_model_options() {
            validate_remote_project(&self.remote_project).map_err(LaunchSpecError::RemoteProject)?
        } else {
            None
        };

        if self.launch_target == LaunchTarget::AgentView {
            return Ok(LaunchSpec {
                workspace: ws,
                target: self.launch_target,
                remote_agent: self.remote_agent,
                remote_project: None,
                remote_control: false,
                model_id: String::new(),
                effort: None,
                mode: None,
                continue_session: false,
                sandbox: false,
                dangerously_skip_permissions: false,
            });
        }

        let model = self
            .current_model()
            .ok_or_else(|| LaunchSpecError::Other("モデルが選択されていません。".to_string()))?;
        let effort_opt = self.current_effort().ok_or_else(|| {
            LaunchSpecError::Other("推論の深さが選択されていません。".to_string())
        })?;

        let (model_id, effort) = match &effort_opt.variant_model_id {
            Some(vid) => (vid.clone(), None),
            None => (model.base_id.clone(), effort_opt.effort_flag.clone()),
        };

        let mode = self.current_mode().and_then(|m| m.flag_value.clone());

        Ok(LaunchSpec {
            workspace: ws,
            target: self.launch_target,
            remote_agent: self.remote_agent,
            remote_project,
            remote_control: !self.remote_agent
                && self.launch_target == LaunchTarget::Chat
                && self.remote_control,
            model_id,
            effort,
            mode,
            continue_session: self.continue_session,
            sandbox: !self.remote_agent && self.sandbox,
            dangerously_skip_permissions: !self.remote_agent && self.dangerously_skip_permissions,
        })
    }

    pub fn build_copy_command(&self, workspace_input: &str) -> Result<String, String> {
        let ws = if workspace_input.trim().is_empty() && self.requires_local_workspace() {
            "C:\\"
        } else {
            workspace_input
        };
        let spec = self.build_launch_spec(ws)?;
        build_preview_command(&spec)
    }

    pub fn build_preview_text_and_tone(&self, workspace_input: &str) -> (String, QuotaTone) {
        let trimmed = workspace_input.trim();
        if self.requires_local_workspace() && trimmed.is_empty() {
            return (
                "[入力待ち] ワークスペースフォルダを指定してください".to_string(),
                QuotaTone::Warning,
            );
        }
        match self.build_copy_command(trimmed) {
            Ok(cmd) => {
                if self.requires_local_workspace() && !Path::new(trimmed).is_dir() {
                    (
                        format!("[警告] 指定フォルダが見つかりません — {cmd}"),
                        QuotaTone::Warning,
                    )
                } else {
                    (cmd, QuotaTone::Normal)
                }
            }
            Err(e) => (format!("エラー: {e}"), QuotaTone::Danger),
        }
    }

    pub fn build_preview_text(&self, workspace_input: &str) -> String {
        self.build_preview_text_and_tone(workspace_input).0
    }

    pub fn has_preview_error(&self, workspace_input: &str) -> bool {
        self.build_preview_text_and_tone(workspace_input).1 == QuotaTone::Danger
    }

    pub fn save_config(&mut self, current_workspace: &str) -> Result<(), String> {
        let trimmed_ws = current_workspace.trim();
        if !trimmed_ws.is_empty() {
            self.config.push_workspace(trimmed_ws);
        }
        self.config.last_model = self
            .current_model()
            .map(|m| m.base_name.clone())
            .unwrap_or_default();
        self.config.last_effort = self
            .current_effort()
            .map(|e| e.label.clone())
            .unwrap_or_default();
        self.config.last_mode = self
            .current_mode()
            .and_then(|m| m.flag_value.clone())
            .unwrap_or_default();
        self.config.launch_target = self.launch_target.as_config_str().to_string();
        self.config.remote_agent = self.remote_agent;
        self.config.remote_project = self.remote_project.clone();
        self.config.remote_control = self.remote_control;
        self.config.continue_session = self.continue_session;
        self.config.sandbox = self.sandbox;

        let text = crate::config::serialize_ini(&self.config);
        atomic_write_file(&self.data_paths.config_path, &text)
    }

    pub fn set_live_status_prefix(&mut self, prefix: &str) {
        self.set_live_status_with_tone(prefix, StatusTone::Normal);
    }

    pub fn set_live_status_with_tone(&mut self, prefix: &str, tone: StatusTone) {
        self.status_text = self.format_status(prefix);
        self.status_tone = tone;
    }

    pub fn format_persistent_status(&self) -> String {
        match self.active_tab {
            ActiveTab::Launch => self.format_catalog_status(),
            ActiveTab::Plugins => match &self.plugin_list_state {
                PluginListState::Loaded(list) => {
                    self.format_status(&format!("プラグイン一覧: {}件", list.len()))
                }
                PluginListState::Failed(_) => self.format_status("プラグイン一覧: 取得失敗"),
                PluginListState::Loading => self.format_status("プラグイン一覧を取得中..."),
                PluginListState::Idle => self.format_catalog_status(),
            },
            ActiveTab::Maintenance => {
                if let Some(op) = self.maintenance_running_op {
                    self.format_status(&format!("管理: {}を実行中...", op.label_ja()))
                } else {
                    self.format_status("管理: 準備完了")
                }
            }
        }
    }

    pub fn restore_persistent_status(&mut self) {
        self.status_text = self.format_persistent_status();
        self.status_tone = StatusTone::Normal;
    }

    pub fn initial_status_label(&self) -> String {
        self.format_catalog_status()
    }

    fn format_status(&self, prefix: &str) -> String {
        if self.data_paths.using_fallback_dir {
            format!("{prefix} / 設定先: AppData")
        } else {
            prefix.to_string()
        }
    }

    fn format_catalog_status(&self) -> String {
        let prefix = format!(
            "モデル一覧: {} ({}モデル)",
            self.catalog.source.label_ja(),
            self.catalog.models.len()
        );
        self.format_status(&prefix)
    }

    pub fn current_quota_min_pct(&self) -> Option<u32> {
        let QuotaState::Loaded(report) = &self.quota_state else {
            return None;
        };
        let m = self.current_model()?;
        min_remaining_pct_for_model(report, &m.base_id, &m.base_name)
    }

    pub fn format_current_quota_text(&self) -> String {
        match &self.quota_state {
            QuotaState::Loading => "残量を取得中...".to_string(),
            QuotaState::Failed(reason) => {
                if reason.trim().is_empty() {
                    "[エラー] 残量を取得できませんでした（「更新」で再取得できます）".to_string()
                } else {
                    format!(
                        "[エラー] 残量を取得できませんでした（{reason}）—「更新」で再取得できます"
                    )
                }
            }
            QuotaState::Loaded(report) => match self.current_model() {
                Some(m) => {
                    let body = format_quota_for_model(report, &m.base_id, &m.base_name);
                    let min_pct = min_remaining_pct_for_model(report, &m.base_id, &m.base_name);
                    match classify_quota_tone(min_pct, false) {
                        QuotaTone::Danger => format!("[残量低下] {body}"),
                        QuotaTone::Warning => format!("[残量注意] {body}"),
                        QuotaTone::Normal => body,
                    }
                }
                None => "モデルが選択されていません".to_string(),
            },
        }
    }

    pub fn plugins(&self) -> &[PluginInfo] {
        match &self.plugin_list_state {
            PluginListState::Loaded(list) => list.as_slice(),
            _ => &[],
        }
    }

    pub fn plugin_empty_banner_text(&self) -> Option<&'static str> {
        match &self.plugin_list_state {
            PluginListState::Loading => Some("プラグイン一覧を読み込んでいます..."),
            PluginListState::Failed(_) => {
                Some("プラグイン一覧の取得に失敗しました（「更新」で再試行できます）")
            }
            PluginListState::Loaded(list) if list.is_empty() => Some(
                "インストール済みのプラグインはありません。\n「インストール...」または「インポート...」から追加できます。",
            ),
            _ => None,
        }
    }

    pub fn selected_plugin_index(&self) -> Option<usize> {
        let name = self.selected_plugin_name.as_deref()?;
        self.plugins()
            .iter()
            .position(|p| p.name.eq_ignore_ascii_case(name))
    }

    pub fn selected_plugin(&self) -> Option<&PluginInfo> {
        let idx = self.selected_plugin_index()?;
        self.plugins().get(idx)
    }

    pub fn select_plugin_by_index(&mut self, idx: Option<usize>) {
        self.selected_plugin_name = idx
            .and_then(|i| self.plugins().get(i))
            .map(|p| p.name.clone());
        self.refresh_plugin_detail_text();
    }

    pub fn refresh_plugin_detail_text(&mut self) {
        if let Some(plugin) = self.selected_plugin() {
            self.plugin_detail_text = plugin.format_detail_text(self.last_validate_report.as_ref());
            return;
        }
        self.plugin_detail_text = match &self.plugin_list_state {
            PluginListState::Idle => {
                "「プラグイン管理」タブを開くと一覧を読み込みます。".to_string()
            }
            PluginListState::Loading => "プラグイン一覧を読み込んでいます...".to_string(),
            PluginListState::Failed(err) => {
                format!("[エラー] プラグイン一覧の取得に失敗しました。\r\n{err}")
            }
            PluginListState::Loaded(list) if list.is_empty() => {
                "インストール済みのプラグインはありません。\r\n「インストール...」または「インポート...」から追加できます。"
                    .to_string()
            }
            PluginListState::Loaded(_) => "プラグインを選択すると詳細が表示されます。".to_string(),
        };
    }

    pub fn apply_plugin_list_result(&mut self, res: Result<Vec<PluginInfo>, String>) {
        self.plugin_loaded_once = true;
        match res {
            Ok(list) => {
                let prev_name = self.selected_plugin_name.clone();
                self.plugin_list_state = PluginListState::Loaded(list);
                let restored_idx = prev_name
                    .as_deref()
                    .and_then(|n| {
                        self.plugins()
                            .iter()
                            .position(|p| p.name.eq_ignore_ascii_case(n))
                    })
                    .or_else(|| (!self.plugins().is_empty()).then_some(0));
                self.select_plugin_by_index(restored_idx);
            }
            Err(err) => {
                self.plugin_list_state = PluginListState::Failed(err);
                self.selected_plugin_name = None;
                self.refresh_plugin_detail_text();
            }
        }
    }

    pub fn apply_maintenance_result(&mut self, res: MaintenanceOpResult) {
        self.maintenance_busy = false;
        self.maintenance_running_op = None;
        self.maintenance_output_text = res.format_output_text();
        self.last_maintenance_result = Some(res);
    }

    pub fn clear_maintenance_output(&mut self) {
        self.maintenance_output_text = DEFAULT_MAINTENANCE_OUTPUT_TEXT.to_string();
        self.last_maintenance_result = None;
    }

    pub fn is_plugin_busy(&self) -> bool {
        self.plugin_list_loading || self.plugin_op_busy
    }

    pub fn is_any_operation_busy(&self) -> bool {
        self.plugin_op_busy || self.maintenance_busy
    }

    pub fn clear_validate_report(&mut self) {
        if self.last_validate_report.take().is_some() {
            self.refresh_plugin_detail_text();
        }
    }

    pub fn push_pending_dialog(&mut self, dialog: PendingDialog) {
        if self.pending_dialogs.len() >= MAX_PENDING_DIALOGS {
            self.pending_dialogs.pop_front();
        }
        self.pending_dialogs.push_back(dialog);
    }

    pub fn pop_pending_dialog(&mut self) -> Option<PendingDialog> {
        self.pending_dialogs.pop_front()
    }

    pub fn has_pending_dialogs(&self) -> bool {
        !self.pending_dialogs.is_empty()
    }
}

pub fn build_mode_items(help_modes: &[String]) -> Vec<ModeItem> {
    let mut items = vec![ModeItem {
        label: "標準（毎回確認）".to_string(),
        flag_value: None,
    }];
    for m in help_modes {
        let label = match m.as_str() {
            "plan" => "plan（計画のみ）".to_string(),
            "accept-edits" => "accept-edits（編集のみ自動承認）".to_string(),
            "auto" => "auto（自律実行）".to_string(),
            other => other.to_string(),
        };
        items.push(ModeItem {
            label,
            flag_value: Some(m.clone()),
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_paths() -> DataPaths {
        DataPaths {
            config_path: PathBuf::from("test.ini"),
            cache_path: PathBuf::from("test.cache"),
            using_fallback_dir: false,
        }
    }

    #[test]
    fn test_integrated_vs_non_integrated_launch_spec() {
        let catalog = Catalog::fallback();
        let cfg = AppConfig::default();
        let mut state = AppState::new(cfg, catalog, test_paths());

        // 先頭は Gemini 4 Hydrogen (統合型)
        let spec = state
            .build_launch_spec("C:\\Antigravity")
            .expect("valid spec");
        assert_eq!(spec.model_id, "gemini-4-hydrogen-low");
        assert_eq!(spec.effort, None);

        // Orchestrator (Argon) を探す (非統合型)
        let orch_idx = state
            .catalog
            .models
            .iter()
            .position(|m| !m.is_integrated_effort)
            .expect("non-integrated model exists");
        state.select_model(orch_idx);
        let spec_default = state
            .build_launch_spec("C:\\Antigravity")
            .expect("valid spec");
        assert_eq!(spec_default.effort, None);

        let medium_idx = state
            .current_model()
            .and_then(|m| m.efforts.iter().position(|e| e.label == "Medium"))
            .expect("Medium effort exists");
        state.selected_effort_idx = medium_idx;
        let spec_medium = state
            .build_launch_spec("C:\\Antigravity")
            .expect("valid spec");
        assert_eq!(spec_medium.effort.as_deref(), Some("medium"));
    }

    #[test]
    fn test_status_label_reflects_fallback_dir_consistently() {
        let mut paths = test_paths();
        paths.using_fallback_dir = true;
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), paths);
        assert!(state.status_text.ends_with(" / 設定先: AppData"));
        assert_eq!(state.status_text, state.initial_status_label());

        state.reload_catalog(Catalog::fallback());
        assert!(state.status_text.ends_with(" / 設定先: AppData"));
    }

    #[test]
    fn test_live_status_auto_restore_and_copy_error_guard() {
        use crate::catalog::{CatalogSource, RawModelEntry, build_catalog};

        let mut cfg = AppConfig {
            last_model: "gemini-5-next-high".to_string(),
            last_effort: "High".to_string(),
            ..AppConfig::default()
        };
        cfg.push_workspace("C:\\Antigravity");

        // 初期カタログに未収録 -> フォールバック選択
        let mut state = AppState::new(cfg, Catalog::fallback(), test_paths());
        assert!(!state.initial_model_matched);
        assert_eq!(state.selected_model_idx, 0);

        // Live カタログにリロードされたら未変更時に自動復元される
        let live_cat = build_catalog(
            &[
                RawModelEntry {
                    id: "gemini-4-hydrogen-low".to_string(),
                    display_name: "Gemini 4 Hydrogen (Low)".to_string(),
                },
                RawModelEntry {
                    id: "gemini-5-next-low".to_string(),
                    display_name: "Gemini 5 Next (Low)".to_string(),
                },
                RawModelEntry {
                    id: "gemini-5-next-high".to_string(),
                    display_name: "Gemini 5 Next (High)".to_string(),
                },
            ],
            vec!["low".to_string(), "high".to_string()],
            vec!["plan".to_string()],
            1_800_000_000,
            CatalogSource::Live,
        );
        state.reload_catalog(live_cat);
        assert!(state.initial_model_matched);
        assert_eq!(state.selected_model_idx, 1);
        assert_eq!(
            state.current_effort().map(|e| e.label.as_str()),
            Some("High")
        );
        assert!(state.status_text.contains("最新取得済み"));

        // 改行等の不正パスではコピー用コマンドがエラーを返すこと
        assert!(state.build_copy_command("C:\\bad\npath").is_err());
        assert!(state.has_preview_error("C:\\bad\npath"));
        assert!(state.build_copy_command("").is_ok());
    }

    #[test]
    fn test_quota_text_includes_accessible_status_labels() {
        use crate::quota::{QuotaBucket, QuotaReport};

        let mut state = AppState::new(
            AppConfig::default(),
            Catalog::fallback(),
            DataPaths {
                config_path: std::path::PathBuf::from("a"),
                cache_path: std::path::PathBuf::from("b"),
                using_fallback_dir: true,
            },
        );
        state.quota_state = QuotaState::Failed("timeout".to_string());
        assert!(state.format_current_quota_text().starts_with("[エラー] "));

        state.quota_state = QuotaState::Loaded(QuotaReport {
            buckets: vec![QuotaBucket {
                group_name: "Gemini Models".to_string(),
                window_label: "5時間".to_string(),
                remaining_pct: "15%".to_string(),
                reset_utc: String::new(),
            }],
            fetched_at_unix: 0,
        });
        assert!(state.format_current_quota_text().starts_with("[残量低下] "));

        state.quota_state = QuotaState::Loaded(QuotaReport {
            buckets: vec![QuotaBucket {
                group_name: "Gemini Models".to_string(),
                window_label: "5時間".to_string(),
                remaining_pct: "35%".to_string(),
                reset_utc: String::new(),
            }],
            fetched_at_unix: 0,
        });
        assert!(state.format_current_quota_text().starts_with("[残量注意] "));

        state.quota_state = QuotaState::Loaded(QuotaReport {
            buckets: vec![QuotaBucket {
                group_name: "Gemini Models".to_string(),
                window_label: "5時間".to_string(),
                remaining_pct: "85%".to_string(),
                reset_utc: String::new(),
            }],
            fetched_at_unix: 0,
        });
        assert!(!state.format_current_quota_text().starts_with('['));
    }

    #[test]
    fn test_status_tone_and_pending_plugin_dialog_state() {
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        assert_eq!(state.status_tone, StatusTone::Normal);
        assert!(!state.has_pending_dialogs());

        state.set_live_status_with_tone(
            "ドロップされた項目に plugin.json が見つかりませんでした",
            StatusTone::Warning,
        );
        assert_eq!(state.status_tone, StatusTone::Warning);

        state.set_live_status_prefix("プラグイン一覧: 2件");
        assert_eq!(state.status_tone, StatusTone::Normal);

        state.push_pending_dialog(PendingDialog::Error {
            title: "検証エラー".to_string(),
            message: "詳細エラー".to_string(),
        });
        assert!(state.has_pending_dialogs());
        assert!(matches!(
            state.pop_pending_dialog(),
            Some(PendingDialog::Error { .. })
        ));
        assert!(!state.has_pending_dialogs());
    }

    #[test]
    fn test_pending_dialog_queue_fifo_and_capacity_limit() {
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        for i in 0..12 {
            state.push_pending_dialog(PendingDialog::Error {
                title: format!("t{i}"),
                message: format!("m{i}"),
            });
        }
        assert_eq!(state.pending_dialogs.len(), MAX_PENDING_DIALOGS);
        // 古い 0..4 が押し出され、4..12 が FIFO 順で残ること
        for expected in 4..12 {
            let dlg = state.pop_pending_dialog().expect("dialog should exist");
            assert_eq!(
                dlg,
                PendingDialog::Error {
                    title: format!("t{expected}"),
                    message: format!("m{expected}"),
                }
            );
        }
        assert!(!state.has_pending_dialogs());
    }

    #[test]
    fn test_launch_spec_error_classification() {
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        assert!(matches!(
            state.build_launch_spec_detailed(""),
            Err(LaunchSpecError::Workspace(_))
        ));
        state.remote_agent = true;
        state.remote_project = "--invalid".to_string();
        assert!(matches!(
            state.build_launch_spec_detailed(""),
            Err(LaunchSpecError::RemoteProject(_))
        ));
    }

    #[test]
    fn test_active_tab_navigation_and_maintenance_state() {
        assert_eq!(ActiveTab::Launch.next(), ActiveTab::Plugins);
        assert_eq!(ActiveTab::Plugins.next(), ActiveTab::Maintenance);
        assert_eq!(ActiveTab::Maintenance.next(), ActiveTab::Launch);
        assert_eq!(ActiveTab::Launch.prev(), ActiveTab::Maintenance);
        assert_eq!(ActiveTab::Maintenance.prev(), ActiveTab::Plugins);
        assert_eq!(ActiveTab::Plugins.prev(), ActiveTab::Launch);
        assert_eq!(ActiveTab::from_tab_index(0), ActiveTab::Launch);
        assert_eq!(ActiveTab::from_tab_index(1), ActiveTab::Plugins);
        assert_eq!(ActiveTab::from_tab_index(2), ActiveTab::Maintenance);
        assert_eq!(ActiveTab::from_tab_index(99), ActiveTab::Launch);

        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        state.active_tab = ActiveTab::Maintenance;
        assert_eq!(state.format_persistent_status(), "管理: 準備完了");

        state.maintenance_busy = true;
        state.maintenance_running_op = Some(MaintenanceOpKind::CliUpdate);
        assert!(state.is_any_operation_busy());
        assert_eq!(
            state.format_persistent_status(),
            "管理: Antigravity CLI のアップデートを実行中..."
        );

        state.apply_maintenance_result(MaintenanceOpResult {
            op: MaintenanceOpKind::CliUpdate,
            success: true,
            exit_code: Some(0),
            summary: "ok".to_string(),
            raw_output: "updated".to_string(),
        });
        assert!(!state.maintenance_busy);
        assert!(state.maintenance_running_op.is_none());
        assert!(state.maintenance_output_text.contains("[成功]"));

        state.clear_maintenance_output();
        assert_eq!(
            state.maintenance_output_text,
            DEFAULT_MAINTENANCE_OUTPUT_TEXT
        );
        assert!(state.last_maintenance_result.is_none());
    }

    #[test]
    fn test_remote_agent_and_launch_targets_preview_and_spec() {
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        assert!(state.requires_local_workspace());
        assert_eq!(state.build_preview_text_and_tone("").1, QuotaTone::Warning);

        // リモートエージェント時はワークスペース未入力でも通常トーンでプレビュー生成
        state.remote_agent = true;
        state.remote_project = "cloud-proj".to_string();
        state.sandbox = true;
        state.dangerously_skip_permissions = true;
        state.remote_control = true;
        assert!(!state.requires_local_workspace());
        let (preview, tone) = state.build_preview_text_and_tone("");
        assert_eq!(tone, QuotaTone::Normal);
        assert!(preview.contains("--remote-agent --project cloud-proj"));
        assert!(!preview.contains("--sandbox"));
        assert!(!preview.contains("--dangerously-skip-permissions"));
        assert!(!preview.contains("--remote-control"));

        // Agent View + リモートエージェント
        state.launch_target = LaunchTarget::AgentView;
        assert_eq!(state.build_preview_text(""), "agy agentview --remote-agent");

        // Agent View（ローカル）
        state.remote_agent = false;
        assert!(!state.requires_local_workspace());
        assert_eq!(state.build_preview_text(""), "agy agentview");

        // Web UI (--hub) ローカル
        state.launch_target = LaunchTarget::WebHub;
        assert!(state.requires_local_workspace());
        let hub_cmd = state
            .build_copy_command("C:\\Antigravity")
            .expect("hub cmd");
        assert!(hub_cmd.starts_with("agy --hub --model "));
    }

    #[test]
    fn test_plugin_list_loading_separated_from_op_busy_and_clears_validate_report() {
        let mut state = AppState::new(AppConfig::default(), Catalog::fallback(), test_paths());
        assert!(!state.is_plugin_busy());
        assert!(!state.is_any_operation_busy());

        // 一覧取得中は UI ボタン排他は有効だが終了確認対象（is_any_operation_busy）にはならない
        state.plugin_list_loading = true;
        assert!(state.is_plugin_busy());
        assert!(!state.is_any_operation_busy());

        // 破壊的操作中は双方 true
        state.plugin_list_loading = false;
        state.plugin_op_busy = true;
        assert!(state.is_plugin_busy());
        assert!(state.is_any_operation_busy());

        // 古い検証結果のクリア
        state.last_validate_report = Some(PluginValidateReport {
            dir: r"C:\plugins\sample".to_string(),
            manifest: Some("plugin.json".to_string()),
            name: Some("sample".to_string()),
            agent_plugins_spec: true,
            components: crate::plugin::PluginComponentCounts::default(),
            findings: Vec::new(),
        });
        assert!(state.last_validate_report.is_some());
        state.clear_validate_report();
        assert!(state.last_validate_report.is_none());
    }
}
