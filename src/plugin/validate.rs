use std::path::Path;

use crate::command::{is_valid_url, strip_trailing_sep};

use super::PluginOpKind;

fn strip_outer_quotes(raw: &str) -> &str {
    let mut trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        trimmed = inner.trim();
    }
    trimmed
}

fn ensure_no_control_or_leading_dash(value: &str, label: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label}が入力されていません。"));
    }
    if value.chars().any(char::is_control) {
        return Err(format!("{label}に不正な制御文字が含まれています。"));
    }
    if value.starts_with('-') {
        return Err(format!(
            "{label}の先頭に '-' は指定できません（CLIオプション誤認防止）。"
        ));
    }
    Ok(())
}

pub fn validate_plugin_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    ensure_no_control_or_leading_dash(trimmed, "プラグイン名")?;
    if trimmed.contains('"') {
        return Err("プラグイン名に不正な引用符が含まれています。".to_string());
    }
    if trimmed.contains(['/', '\\']) || trimmed.contains("..") {
        return Err("プラグイン名にパス区切り文字や '..' は含められません。".to_string());
    }
    Ok(trimmed.to_string())
}

fn has_http_or_https_scheme(s: &str) -> bool {
    (s.len() >= 8 && s.as_bytes()[..8].eq_ignore_ascii_case(b"https://"))
        || (s.len() >= 7 && s.as_bytes()[..7].eq_ignore_ascii_case(b"http://"))
}

pub fn validate_install_target(target: &str) -> Result<String, String> {
    let cleaned = strip_outer_quotes(target);
    ensure_no_control_or_leading_dash(cleaned, "インストール対象")?;
    if cleaned.contains('"') {
        return Err("インストール対象に不正な引用符が含まれています。".to_string());
    }
    if has_http_or_https_scheme(cleaned) {
        if !is_valid_url(cleaned, true) {
            return Err("インストール対象の URL が不正です。".to_string());
        }
        return Ok(cleaned.to_string());
    }
    Ok(strip_trailing_sep(cleaned).to_string())
}

pub fn validate_import_source(source: &str) -> Result<String, String> {
    let cleaned = strip_outer_quotes(source);
    ensure_no_control_or_leading_dash(cleaned, "インポート元")?;
    if cleaned.contains('"') {
        return Err("インポート元に不正な引用符が含まれています。".to_string());
    }
    if cleaned.eq_ignore_ascii_case("gemini") {
        return Ok("gemini".to_string());
    }
    if cleaned.eq_ignore_ascii_case("claude") {
        return Ok("claude".to_string());
    }
    Ok(strip_trailing_sep(cleaned).to_string())
}

pub fn detect_dropped_plugin_dir(raw_path: &str) -> Option<String> {
    let cleaned = strip_outer_quotes(raw_path);
    if cleaned.is_empty()
        || cleaned.contains('"')
        || cleaned.chars().any(char::is_control)
        || cleaned.starts_with('-')
    {
        return None;
    }
    let path = Path::new(cleaned);
    let candidate_dir = if path.is_dir() {
        path
    } else if path.is_file()
        && path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("plugin.json"))
    {
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty())?;
        let is_meta_subdir = parent
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| {
                n.eq_ignore_ascii_case(".antigravity-plugin")
                    || n.eq_ignore_ascii_case(".gemini-plugin")
            });
        if is_meta_subdir {
            parent.parent().filter(|p| !p.as_os_str().is_empty())?
        } else {
            parent
        }
    } else {
        return None;
    };

    let has_manifest = candidate_dir.join("plugin.json").is_file()
        || candidate_dir
            .join(".antigravity-plugin")
            .join("plugin.json")
            .is_file()
        || candidate_dir
            .join(".gemini-plugin")
            .join("plugin.json")
            .is_file();

    if has_manifest {
        let s = candidate_dir.to_string_lossy();
        Some(strip_trailing_sep(&s).to_string())
    } else {
        None
    }
}

pub fn build_plugin_cli_args(op: PluginOpKind, target: &str) -> Result<Vec<String>, String> {
    match op {
        PluginOpKind::Enable => {
            let name = validate_plugin_name(target)?;
            Ok(vec!["plugin".to_string(), "enable".to_string(), name])
        }
        PluginOpKind::Disable => {
            let name = validate_plugin_name(target)?;
            Ok(vec!["plugin".to_string(), "disable".to_string(), name])
        }
        PluginOpKind::Uninstall => {
            let name = validate_plugin_name(target)?;
            Ok(vec!["plugin".to_string(), "uninstall".to_string(), name])
        }
        PluginOpKind::Install => {
            let t = validate_install_target(target)?;
            Ok(vec!["plugin".to_string(), "install".to_string(), t])
        }
        PluginOpKind::Import => {
            let s = validate_import_source(target)?;
            Ok(vec!["plugin".to_string(), "import".to_string(), s])
        }
        PluginOpKind::Validate => {
            let t = validate_install_target(target)?;
            Ok(vec![
                "plugin".to_string(),
                "validate".to_string(),
                t,
                "--json".to_string(),
            ])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn make_temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("agy_plugin_val_test_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn validates_plugin_name_and_rejects_dangerous_inputs() {
        assert_eq!(validate_plugin_name("  gdocs ").unwrap(), "gdocs");
        assert!(validate_plugin_name("").is_err());
        assert!(validate_plugin_name("   ").is_err());
        assert!(validate_plugin_name("-help").is_err());
        assert!(validate_plugin_name("bad\nname").is_err());
        assert!(validate_plugin_name("bad\0name").is_err());
        assert!(validate_plugin_name("a/b").is_err());
        assert!(validate_plugin_name("a\\b").is_err());
        assert!(validate_plugin_name("..").is_err());
    }

    #[test]
    fn validates_install_target_and_import_source() {
        assert_eq!(
            validate_install_target(r#" "C:\plugins\my-plugin\" "#).unwrap(),
            r"C:\plugins\my-plugin"
        );
        assert_eq!(
            validate_install_target("my-plugin@official").unwrap(),
            "my-plugin@official"
        );
        // 正当な URL（大文字スキーム含む）は末尾スラッシュを保持する
        assert_eq!(
            validate_install_target("https://example.com/plugin/").unwrap(),
            "https://example.com/plugin/"
        );
        assert_eq!(
            validate_install_target("HTTPS://Example.com/plugin/").unwrap(),
            "HTTPS://Example.com/plugin/"
        );
        assert_eq!(
            validate_install_target("HTTP://example.com/plugin/").unwrap(),
            "HTTP://example.com/plugin/"
        );
        // 内部引用符や空ホスト URL は拒否する
        assert!(validate_install_target(r#"C:\plugins\"evil"#).is_err());
        assert!(validate_install_target("https:///").is_err());
        assert!(validate_install_target("https://:443/plugin").is_err());
        assert!(validate_install_target("https://example.com/a b").is_err());
        assert!(validate_install_target("--help").is_err());
        assert!(validate_install_target("").is_err());

        assert_eq!(validate_import_source("Gemini").unwrap(), "gemini");
        assert_eq!(validate_import_source(" CLAUDE ").unwrap(), "claude");
        assert!(validate_import_source(r#"C:\import\"evil"#).is_err());
        assert!(validate_import_source("-flag").is_err());
    }

    #[test]
    fn builds_cli_args_without_shell() {
        assert_eq!(
            build_plugin_cli_args(PluginOpKind::Enable, "gdocs").unwrap(),
            vec!["plugin", "enable", "gdocs"]
        );
        assert_eq!(
            build_plugin_cli_args(PluginOpKind::Validate, r"C:\plugins\gdocs\").unwrap(),
            vec!["plugin", "validate", r"C:\plugins\gdocs", "--json"]
        );
        assert!(build_plugin_cli_args(PluginOpKind::Install, "--strict").is_err());
    }

    #[test]
    fn detects_dropped_plugin_directory_and_manifest_file() {
        let root = make_temp_dir("drop");
        assert_eq!(detect_dropped_plugin_dir(&root.to_string_lossy()), None);

        let manifest = root.join("plugin.json");
        std::fs::write(&manifest, "{}").unwrap();
        let expected = root.to_string_lossy().to_string();
        assert_eq!(
            detect_dropped_plugin_dir(&format!(r#""{}\""#, expected)).as_deref(),
            Some(expected.as_str())
        );
        assert_eq!(
            detect_dropped_plugin_dir(&manifest.to_string_lossy()).as_deref(),
            Some(expected.as_str())
        );

        let nested = make_temp_dir("drop_nested");
        let antigravity_dir = nested.join(".antigravity-plugin");
        std::fs::create_dir_all(&antigravity_dir).unwrap();
        let nested_manifest = antigravity_dir.join("plugin.json");
        std::fs::write(&nested_manifest, "{}").unwrap();
        assert_eq!(
            detect_dropped_plugin_dir(&nested.to_string_lossy()).as_deref(),
            Some(nested.to_string_lossy().as_ref())
        );
        // .antigravity-plugin/plugin.json 自体のドロップでもプラグインルートを返すこと
        assert_eq!(
            detect_dropped_plugin_dir(&nested_manifest.to_string_lossy()).as_deref(),
            Some(nested.to_string_lossy().as_ref())
        );

        let gemini_nested = make_temp_dir("drop_gemini");
        let gemini_dir = gemini_nested.join(".gemini-plugin");
        std::fs::create_dir_all(&gemini_dir).unwrap();
        let gemini_manifest = gemini_dir.join("plugin.json");
        std::fs::write(&gemini_manifest, "{}").unwrap();
        assert_eq!(
            detect_dropped_plugin_dir(&gemini_manifest.to_string_lossy()).as_deref(),
            Some(gemini_nested.to_string_lossy().as_ref())
        );

        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&nested);
        let _ = std::fs::remove_dir_all(&gemini_nested);
    }
}
