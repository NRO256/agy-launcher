use std::path::{Path, PathBuf};

use crate::gui::ffi::MoveFileExW;

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
const MAX_WORKSPACE_HISTORY: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppConfig {
    pub workspaces: Vec<String>,
    pub last_model: String,
    pub last_effort: String,
    pub last_mode: String,
    pub sandbox: bool,
}

impl AppConfig {
    pub fn push_workspace(&mut self, path: &str) {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            return;
        }
        self.workspaces
            .retain(|existing| !existing.eq_ignore_ascii_case(trimmed));
        self.workspaces.insert(0, trimmed.to_string());
        if self.workspaces.len() > MAX_WORKSPACE_HISTORY {
            self.workspaces.truncate(MAX_WORKSPACE_HISTORY);
        }
    }

    pub fn current_workspace(&self) -> &str {
        self.workspaces.first().map(String::as_str).unwrap_or("")
    }
}

pub struct DataPaths {
    pub config_path: PathBuf,
    pub cache_path: PathBuf,
    pub using_fallback_dir: bool,
}

pub fn resolve_data_paths() -> DataPaths {
    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
        && is_dir_writable(exe_dir)
    {
        return DataPaths {
            config_path: exe_dir.join("agy-launcher.ini"),
            cache_path: exe_dir.join("agy-models.cache"),
            using_fallback_dir: false,
        };
    }

    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let fallback_dir = local_app_data.join("agy-launcher");
    let _ = std::fs::create_dir_all(&fallback_dir);

    DataPaths {
        config_path: fallback_dir.join("agy-launcher.ini"),
        cache_path: fallback_dir.join("agy-models.cache"),
        using_fallback_dir: true,
    }
}

fn is_dir_writable(dir: &Path) -> bool {
    let pid = std::process::id();
    let probe = dir.join(format!(".agy_launcher_probe_{pid}.tmp"));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn escape_ini_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => {}
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_ini_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn serialize_ini(cfg: &AppConfig) -> String {
    let mut out = String::new();
    out.push_str("# agy-launcher configuration\n");
    out.push_str(&format!(
        "last_model={}\n",
        escape_ini_value(&cfg.last_model)
    ));
    out.push_str(&format!(
        "last_effort={}\n",
        escape_ini_value(&cfg.last_effort)
    ));
    out.push_str(&format!("last_mode={}\n", escape_ini_value(&cfg.last_mode)));
    out.push_str(&format!("sandbox={}\n", cfg.sandbox));
    for (idx, ws) in cfg
        .workspaces
        .iter()
        .take(MAX_WORKSPACE_HISTORY)
        .enumerate()
    {
        out.push_str(&format!("workspace_{idx}={}\n", escape_ini_value(ws)));
    }
    out
}

pub fn deserialize_ini(content: &str) -> AppConfig {
    let mut cfg = AppConfig::default();
    let mut indexed_ws: Vec<(usize, String)> = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = unescape_ini_value(val);
        match key {
            "last_model" => cfg.last_model = val,
            "last_effort" => cfg.last_effort = val,
            "last_mode" => cfg.last_mode = val,
            "sandbox" => cfg.sandbox = val.trim().eq_ignore_ascii_case("true"),
            _ => {
                if let Some(num_str) = key.strip_prefix("workspace_")
                    && let Ok(idx) = num_str.parse::<usize>()
                    && !val.trim().is_empty()
                {
                    indexed_ws.push((idx, val));
                }
            }
        }
    }

    indexed_ws.sort_by_key(|(idx, _)| *idx);
    for (_, ws) in indexed_ws {
        if !cfg
            .workspaces
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&ws))
            && cfg.workspaces.len() < MAX_WORKSPACE_HISTORY
        {
            cfg.workspaces.push(ws);
        }
    }
    cfg
}

pub fn load_config(path: &Path) -> AppConfig {
    match std::fs::read_to_string(path) {
        Ok(content) => deserialize_ini(&content),
        Err(_) => AppConfig::default(),
    }
}

pub fn atomic_write_file(target: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("ディレクトリ作成失敗 ({}): {e}", parent.display()))?;
    }

    let pid = std::process::id();
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let tmp_path = target.with_file_name(format!(".{file_name}.{pid}.tmp"));

    std::fs::write(&tmp_path, content.as_bytes())
        .map_err(|e| format!("一時ファイル書込失敗 ({}): {e}", tmp_path.display()))?;

    let src_w = to_wide_null(tmp_path.as_os_str());
    let dst_w = to_wide_null(target.as_os_str());
    let ok = unsafe {
        MoveFileExW(
            src_w.as_ptr(),
            dst_w.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        let err = std::io::Error::last_os_error();
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("ファイル置換失敗 ({}): {err}", target.display()));
    }
    Ok(())
}

fn to_wide_null(s: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut v: Vec<u16> = s.encode_wide().collect();
    v.push(0);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_workspace_history_dedup_and_limit() {
        let mut cfg = AppConfig::default();
        for i in 0..15 {
            cfg.push_workspace(&format!("C:\\Work\\proj_{i}"));
        }
        assert_eq!(cfg.workspaces.len(), 10);
        assert_eq!(cfg.workspaces[0], "C:\\Work\\proj_14");

        cfg.push_workspace("c:\\work\\proj_10");
        assert_eq!(cfg.workspaces.len(), 10);
        assert_eq!(cfg.workspaces[0], "c:\\work\\proj_10");
    }

    #[test]
    fn test_ini_roundtrip_with_special_chars() {
        let mut cfg = AppConfig {
            workspaces: vec![
                "C:\\Work\\semi;colon#hash=eq".to_string(),
                "D:\\日本語 フォルダ\\proj".to_string(),
            ],
            last_model: "Gemini 4 Hydrogen".to_string(),
            last_effort: "XHigh".to_string(),
            last_mode: "accept-edits".to_string(),
            sandbox: true,
        };
        cfg.push_workspace("C:\\Antigravity");

        let text = serialize_ini(&cfg);
        let loaded = deserialize_ini(&text);
        assert_eq!(loaded, cfg);
    }
}
