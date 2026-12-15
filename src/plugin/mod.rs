pub mod json;
pub mod validate;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginComponentCounts {
    pub skills: u32,
    pub rules: u32,
    pub hooks: u32,
    pub mcp_servers: u32,
    pub agents: u32,
    pub sidecars: u32,
}

impl PluginComponentCounts {
    pub fn format_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.skills > 0 {
            parts.push(format!("スキル {}", self.skills));
        }
        if self.rules > 0 {
            parts.push(format!("ルール {}", self.rules));
        }
        if self.hooks > 0 {
            parts.push(format!("フック {}", self.hooks));
        }
        if self.mcp_servers > 0 {
            parts.push(format!("MCPサーバー {}", self.mcp_servers));
        }
        if self.agents > 0 {
            parts.push(format!("エージェント {}", self.agents));
        }
        if self.sidecars > 0 {
            parts.push(format!("サイドカー {}", self.sidecars));
        }
        if parts.is_empty() {
            "なし".to_string()
        } else {
            parts.join(", ")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginInfo {
    pub name: String,
    pub enabled: bool,
    pub version: String,
    pub path: String,
    pub description: Option<String>,
    pub skills: Vec<String>,
    pub rules: Vec<String>,
    pub hooks: Vec<String>,
    pub mcp_servers: Vec<String>,
    pub agents: Vec<String>,
    pub sidecars: Vec<String>,
}

impl PluginInfo {
    pub fn status_label(&self) -> &'static str {
        if self.enabled { "[有効]" } else { "[無効]" }
    }

    pub fn component_counts(&self) -> PluginComponentCounts {
        PluginComponentCounts {
            skills: self.skills.len() as u32,
            rules: self.rules.len() as u32,
            hooks: self.hooks.len() as u32,
            mcp_servers: self.mcp_servers.len() as u32,
            agents: self.agents.len() as u32,
            sidecars: self.sidecars.len() as u32,
        }
    }

    pub fn components_summary(&self) -> String {
        self.component_counts().format_summary()
    }

    pub fn format_detail_text(&self, last_validate: Option<&PluginValidateReport>) -> String {
        let mut lines = Vec::new();
        lines.push(format!("プラグイン名: {}", self.name));
        lines.push(format!("状態: {}", self.status_label()));
        let ver = if self.version.trim().is_empty() {
            "-"
        } else {
            self.version.as_str()
        };
        lines.push(format!("バージョン: {ver}"));
        let path = if self.path.trim().is_empty() {
            "-"
        } else {
            self.path.as_str()
        };
        lines.push(format!("インストールパス: {path}"));
        if let Some(desc) = self
            .description
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
        {
            lines.push(format!("説明: {desc}"));
        }

        lines.push(String::new());
        lines.push(format!("コンポーネント構成: {}", self.components_summary()));
        push_component_detail(&mut lines, "スキル", &self.skills);
        push_component_detail(&mut lines, "ルール", &self.rules);
        push_component_detail(&mut lines, "フック", &self.hooks);
        push_component_detail(&mut lines, "MCPサーバー", &self.mcp_servers);
        push_component_detail(&mut lines, "エージェント", &self.agents);
        push_component_detail(&mut lines, "サイドカー", &self.sidecars);

        if let Some(report) = last_validate
            && report.matches_plugin(self)
        {
            lines.push(String::new());
            lines.push(format!("直近の検証結果: {}", report.format_summary_line()));
            for f in &report.findings {
                let target = if f.file.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", f.file)
                };
                lines.push(format!(
                    "  - {}{} {}",
                    f.severity.label_ja(),
                    target,
                    f.message
                ));
            }
        }

        lines.join("\r\n")
    }
}

fn push_component_detail(lines: &mut Vec<String>, label: &str, items: &[String]) {
    if !items.is_empty() {
        lines.push(format!(
            "  - {label} ({}): {}",
            items.len(),
            items.join(", ")
        ));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PluginListState {
    #[default]
    Idle,
    Loading,
    Loaded(Vec<PluginInfo>),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FindingSeverity {
    Error,
    Warning,
    Note,
    Other(String),
}

impl FindingSeverity {
    pub fn from_raw(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "error" => Self::Error,
            "warning" | "warn" => Self::Warning,
            "note" | "info" => Self::Note,
            _ => Self::Other(s.trim().to_string()),
        }
    }

    pub fn label_ja(&self) -> &str {
        match self {
            Self::Error => "[エラー]",
            Self::Warning => "[警告]",
            Self::Note => "[注記]",
            Self::Other(s) if !s.is_empty() => s.as_str(),
            Self::Other(_) => "[情報]",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFinding {
    pub severity: FindingSeverity,
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginValidateReport {
    pub dir: String,
    pub manifest: Option<String>,
    pub name: Option<String>,
    pub agent_plugins_spec: bool,
    pub components: PluginComponentCounts,
    pub findings: Vec<PluginFinding>,
}

impl PluginValidateReport {
    pub fn matches_plugin(&self, plugin: &PluginInfo) -> bool {
        let norm_self = normalize_path_cmp(&self.dir);
        let norm_plugin = normalize_path_cmp(&plugin.path);
        if !norm_self.is_empty() && norm_self == norm_plugin {
            return true;
        }
        self.name
            .as_deref()
            .is_some_and(|n| !n.is_empty() && n.eq_ignore_ascii_case(&plugin.name))
    }

    pub fn error_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Warning)
            .count()
    }

    pub fn note_count(&self) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == FindingSeverity::Note)
            .count()
    }

    pub fn format_summary_line(&self) -> String {
        let err = self.error_count();
        let warn = self.warning_count();
        let note = self.note_count();
        let status = if err > 0 {
            "[エラー]"
        } else if warn > 0 {
            "[警告あり]"
        } else {
            "[正常]"
        };
        format!(
            "{status} エラー {err}件 / 警告 {warn}件 / 注記 {note}件（構成: {}）",
            self.components.format_summary()
        )
    }

    pub fn format_full_report(&self) -> String {
        let mut lines = Vec::new();
        let name_str = self.name.as_deref().unwrap_or("-");
        let manifest_str = self.manifest.as_deref().unwrap_or("なし");
        lines.push(format!("検証サマリー: {}", self.format_summary_line()));
        lines.push(format!("プラグイン名: {name_str}"));
        lines.push(format!("対象ディレクトリ: {}", self.dir));
        lines.push(format!("マニフェスト: {manifest_str}"));
        lines.push(format!(
            "agentPluginsSpec: {}",
            if self.agent_plugins_spec {
                "はい"
            } else {
                "いいえ"
            }
        ));
        lines.push(format!(
            "コンポーネント: {}",
            self.components.format_summary()
        ));
        lines.push(String::new());

        if self.findings.is_empty() {
            lines.push("指摘事項（findings）はありません。".to_string());
        } else {
            lines.push(format!("指摘事項（{}件）:", self.findings.len()));
            for f in &self.findings {
                let file_part = if f.file.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", f.file)
                };
                lines.push(format!(
                    "- {}{} {}",
                    f.severity.label_ja(),
                    file_part,
                    f.message
                ));
            }
        }
        lines.join("\r\n")
    }
}

fn normalize_path_cmp(raw: &str) -> String {
    let trimmed = crate::command::strip_trailing_sep(raw.trim());
    trimmed.replace('/', "\\").to_ascii_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginOpKind {
    Enable,
    Disable,
    Install,
    Uninstall,
    Import,
    Validate,
}

impl PluginOpKind {
    pub fn label_ja(&self) -> &'static str {
        match self {
            Self::Enable => "有効化",
            Self::Disable => "無効化",
            Self::Install => "インストール",
            Self::Uninstall => "アンインストール",
            Self::Import => "インポート",
            Self::Validate => "検証",
        }
    }

    pub fn requires_list_refresh(&self) -> bool {
        !matches!(self, Self::Validate)
    }

    pub fn timeout_ms(&self) -> u64 {
        match self {
            Self::Enable | Self::Disable => 15_000,
            Self::Uninstall | Self::Validate => 30_000,
            Self::Install | Self::Import => 60_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginOpResult {
    pub op: PluginOpKind,
    pub target: String,
    pub success: bool,
    pub summary: String,
    pub validate_report: Option<PluginValidateReport>,
    pub raw_output: String,
}
