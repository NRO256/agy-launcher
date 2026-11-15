use crate::catalog::{Catalog, CatalogSource, EffortOption, ModelGroup};
use crate::command::{LaunchSpec, build_preview_command, validate_workspace_str};
use crate::config::{AppConfig, DataPaths, atomic_write_file};
use crate::gui::controls::ControlHandles;
use crate::gui::ffi::HFONT;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeItem {
    pub label: String,
    pub flag_value: Option<String>,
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
    pub sandbox: bool,
    pub dangerously_skip_permissions: bool,
    pub is_refreshing: bool,
    pub pending_catalog_reload: bool,
    pub status_text: String,
    pub handles: ControlHandles,
    pub h_font: HFONT,
}

impl AppState {
    pub fn new(config: AppConfig, catalog: Catalog, data_paths: DataPaths) -> Self {
        let modes = build_mode_items(&catalog.help_modes);
        let status_text = format!(
            "モデル一覧: {} ({}モデル)",
            catalog.source.label_ja(),
            catalog.models.len()
        );
        let mut state = Self {
            hwnd_main: 0,
            sandbox: config.sandbox,
            config,
            catalog,
            data_paths,
            selected_model_idx: 0,
            selected_effort_idx: 0,
            modes,
            selected_mode_idx: 0,
            dangerously_skip_permissions: false,
            is_refreshing: false,
            pending_catalog_reload: false,
            status_text,
            handles: ControlHandles::default(),
            h_font: 0,
        };
        state.apply_initial_selection();
        state
    }

    pub fn apply_initial_selection(&mut self) {
        if let Some(m_idx) = self.catalog.models.iter().position(|m| {
            m.base_name.eq_ignore_ascii_case(&self.config.last_model)
                || m.base_id.eq_ignore_ascii_case(&self.config.last_model)
        }) {
            self.selected_model_idx = m_idx;
        } else {
            self.selected_model_idx = 0;
        }

        self.selected_effort_idx = self
            .current_model()
            .and_then(|m| {
                m.efforts
                    .iter()
                    .position(|e| e.label.eq_ignore_ascii_case(&self.config.last_effort))
            })
            .unwrap_or(0);

        self.selected_mode_idx = self
            .modes
            .iter()
            .position(|m| {
                m.flag_value
                    .as_deref()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(&self.config.last_mode)
            })
            .unwrap_or(0);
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
        self.selected_effort_idx = self
            .current_model()
            .and_then(|m| {
                m.efforts
                    .iter()
                    .position(|e| e.label.eq_ignore_ascii_case(&prev_effort_label))
            })
            .unwrap_or(0);
    }

    pub fn reload_catalog(&mut self, new_catalog: Catalog) {
        let prev_model_name = self
            .current_model()
            .map(|m| m.base_name.clone())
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

        self.selected_model_idx = self
            .catalog
            .models
            .iter()
            .position(|m| m.base_name.eq_ignore_ascii_case(&prev_model_name))
            .unwrap_or(0);

        self.selected_effort_idx = self
            .current_model()
            .and_then(|m| {
                m.efforts
                    .iter()
                    .position(|e| e.label.eq_ignore_ascii_case(&prev_effort_label))
            })
            .unwrap_or(0);

        self.selected_mode_idx = self
            .modes
            .iter()
            .position(|m| {
                m.flag_value
                    .as_deref()
                    .unwrap_or("")
                    .eq_ignore_ascii_case(&prev_mode_val)
            })
            .unwrap_or(0);

        let suffix = if self.data_paths.using_fallback_dir {
            " / 設定先: AppData"
        } else {
            ""
        };
        self.status_text = format!(
            "モデル一覧: {} ({}モデル){suffix}",
            self.catalog.source.label_ja(),
            self.catalog.models.len()
        );
    }

    pub fn build_launch_spec(&self, workspace_input: &str) -> Result<LaunchSpec, String> {
        let ws = validate_workspace_str(workspace_input)?;
        let model = self
            .current_model()
            .ok_or_else(|| "モデルが選択されていません。".to_string())?;
        let effort_opt = self
            .current_effort()
            .ok_or_else(|| "推論の深さが選択されていません。".to_string())?;

        let (model_id, effort) = match &effort_opt.variant_model_id {
            Some(vid) => (vid.clone(), None),
            None => (model.base_id.clone(), effort_opt.effort_flag.clone()),
        };

        let mode = self.current_mode().and_then(|m| m.flag_value.clone());

        Ok(LaunchSpec {
            workspace: ws.to_string(),
            model_id,
            effort,
            mode,
            sandbox: self.sandbox,
            dangerously_skip_permissions: self.dangerously_skip_permissions,
        })
    }

    pub fn build_preview_text(&self, workspace_input: &str) -> String {
        let ws = if workspace_input.trim().is_empty() {
            "C:\\"
        } else {
            workspace_input.trim()
        };
        match self.build_launch_spec(ws) {
            Ok(spec) => build_preview_command(&spec).unwrap_or_else(|e| format!("エラー: {e}")),
            Err(e) => format!("エラー: {e}"),
        }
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
        self.config.sandbox = self.sandbox;

        let text = crate::config::serialize_ini(&self.config);
        atomic_write_file(&self.data_paths.config_path, &text)
    }

    pub fn set_live_status_prefix(&mut self, prefix: &str) {
        let suffix = if self.data_paths.using_fallback_dir {
            " / 設定先: AppData"
        } else {
            ""
        };
        self.status_text = format!("{prefix}{suffix}");
    }

    pub fn initial_status_label(&self) -> String {
        let mut s = format!(
            "モデル一覧: {} ({}モデル)",
            if self.catalog.source == CatalogSource::Cache {
                "キャッシュ使用中"
            } else {
                self.catalog.source.label_ja()
            },
            self.catalog.models.len()
        );
        if self.data_paths.using_fallback_dir {
            s.push_str(" / 設定先: AppData");
        }
        s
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

        state.selected_effort_idx = 2; // Medium
        let spec_medium = state
            .build_launch_spec("C:\\Antigravity")
            .expect("valid spec");
        assert_eq!(spec_medium.effort.as_deref(), Some("medium"));
    }
}
