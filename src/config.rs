use std::fmt::Write;
use std::io::{Read, Write as IoWrite};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::command::validate_workspace_str;
use crate::gui::ffi::{
    FILE_ATTRIBUTE_REPARSE_POINT, FindClose, FindFirstFileW, INVALID_HANDLE_VALUE, MoveFileExW,
    WIN32_FIND_DATAW,
};
use crate::gui::helpers::to_wide;

const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
const IO_REPARSE_TAG_NAME_SURROGATE_BIT: u32 = 0x2000_0000;
const MAX_WORKSPACE_HISTORY: usize = 10;
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AppConfig {
    pub workspaces: Vec<String>,
    pub last_model: String,
    pub last_effort: String,
    pub last_mode: String,
    pub launch_target: String,
    pub remote_agent: bool,
    pub remote_project: String,
    pub remote_control: bool,
    pub continue_session: bool,
    pub sandbox: bool,
    pub win_x: Option<i32>,
    pub win_y: Option<i32>,
    pub win_w: Option<i32>,
    pub win_h: Option<i32>,
    pub win_maximized: bool,
}

impl AppConfig {
    pub fn push_workspace(&mut self, path: &str) {
        let Ok(normalized) = validate_workspace_str(path) else {
            return;
        };
        self.workspaces
            .retain(|existing| !existing.eq_ignore_ascii_case(normalized));
        self.workspaces.insert(0, normalized.to_string());
        if self.workspaces.len() > MAX_WORKSPACE_HISTORY {
            self.workspaces.truncate(MAX_WORKSPACE_HISTORY);
        }
    }
}

pub struct DataPaths {
    pub config_path: PathBuf,
    pub cache_path: PathBuf,
    pub using_fallback_dir: bool,
}

pub fn resolve_data_paths() -> DataPaths {
    let exe_path = std::env::current_exe().ok();
    let exe_dir = exe_path.as_deref().and_then(Path::parent);
    resolve_data_paths_for_dir(exe_dir)
}

pub(crate) fn resolve_data_paths_for_dir(exe_dir: Option<&Path>) -> DataPaths {
    if let Some(dir) = exe_dir
        && !has_reparse_point_in_ancestors(dir)
    {
        let has_portable_marker =
            dir.join("agy-launcher.ini").is_file() || dir.join("portable.txt").is_file();
        if has_portable_marker || is_dir_writable(dir) {
            return DataPaths {
                config_path: dir.join("agy-launcher.ini"),
                cache_path: dir.join("agy-models.cache"),
                using_fallback_dir: false,
            };
        }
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

fn is_name_surrogate_reparse_tag(tag: u32) -> bool {
    (tag & IO_REPARSE_TAG_NAME_SURROGATE_BIT) != 0
}

fn to_find_first_wide(path: &Path) -> Vec<u16> {
    let mut wide = to_wide(path.as_os_str());
    // 末尾 NUL を除いた部分から末尾区切りを除去する（C:\ や \\?\C:\ は保護）
    wide.pop();
    while wide
        .last()
        .is_some_and(|&c| c == b'\\' as u16 || c == b'/' as u16)
    {
        let len = wide.len();
        let is_drive_root = len == 3
            && wide[1] == b':' as u16
            && u8::try_from(wide[0]).is_ok_and(|b| b.is_ascii_alphabetic());
        let is_verbatim_drive_root = len == 7
            && wide[0] == b'\\' as u16
            && wide[1] == b'\\' as u16
            && (wide[2] == b'?' as u16 || wide[2] == b'.' as u16)
            && wide[3] == b'\\' as u16
            && u8::try_from(wide[4]).is_ok_and(|b| b.is_ascii_alphabetic())
            && wide[5] == b':' as u16;
        if is_drive_root || is_verbatim_drive_root {
            break;
        }
        wide.pop();
    }
    wide.push(0);
    wide
}

pub fn is_reparse_point(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return true;
    }
    if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) == 0 {
        return false;
    }
    if path.parent().is_none() {
        return false;
    }

    let wide = to_find_first_wide(path);
    let mut find_data = WIN32_FIND_DATAW::default();
    let handle = unsafe { FindFirstFileW(wide.as_ptr(), &raw mut find_data) };
    if handle == INVALID_HANDLE_VALUE {
        return true;
    }
    unsafe {
        FindClose(handle);
    }
    is_name_surrogate_reparse_tag(find_data.dwReserved0)
}

pub fn has_reparse_point_in_ancestors(path: &Path) -> bool {
    let mut cur = Some(path);
    while let Some(p) = cur {
        if p.as_os_str().is_empty() {
            break;
        }
        if is_reparse_point(p) {
            return true;
        }
        cur = p.parent();
    }
    false
}

fn is_dir_writable(dir: &Path) -> bool {
    if has_reparse_point_in_ancestors(dir) {
        return false;
    }
    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(".agy_launcher_probe_{pid}.{seq}.tmp"));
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
    let mut out = String::with_capacity(256);
    out.push_str("# agy-launcher configuration\n");
    let _ = writeln!(out, "last_model={}", escape_ini_value(&cfg.last_model));
    let _ = writeln!(out, "last_effort={}", escape_ini_value(&cfg.last_effort));
    let _ = writeln!(out, "last_mode={}", escape_ini_value(&cfg.last_mode));
    if !cfg.launch_target.is_empty() {
        let _ = writeln!(
            out,
            "launch_target={}",
            escape_ini_value(&cfg.launch_target)
        );
    }
    let _ = writeln!(out, "remote_agent={}", cfg.remote_agent);
    if !cfg.remote_project.is_empty() {
        let _ = writeln!(
            out,
            "remote_project={}",
            escape_ini_value(&cfg.remote_project)
        );
    }
    let _ = writeln!(out, "remote_control={}", cfg.remote_control);
    let _ = writeln!(out, "continue_session={}", cfg.continue_session);
    let _ = writeln!(out, "sandbox={}", cfg.sandbox);
    if let (Some(x), Some(y), Some(w), Some(h)) = (cfg.win_x, cfg.win_y, cfg.win_w, cfg.win_h) {
        let _ = writeln!(out, "win_x={x}");
        let _ = writeln!(out, "win_y={y}");
        let _ = writeln!(out, "win_w={w}");
        let _ = writeln!(out, "win_h={h}");
    }
    if cfg.win_maximized {
        let _ = writeln!(out, "win_maximized=true");
    }
    for (idx, ws) in cfg
        .workspaces
        .iter()
        .take(MAX_WORKSPACE_HISTORY)
        .enumerate()
    {
        let _ = writeln!(out, "workspace_{idx}={}", escape_ini_value(ws));
    }
    out
}

pub fn deserialize_ini(content: &str) -> AppConfig {
    let mut cfg = AppConfig::default();
    let mut indexed_ws: Vec<(usize, String)> = Vec::new();

    for line in content.trim_start_matches('\u{FEFF}').lines() {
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
            "launch_target" => cfg.launch_target = val,
            "remote_agent" => cfg.remote_agent = val.trim().eq_ignore_ascii_case("true"),
            "remote_project" => cfg.remote_project = val,
            "remote_control" => cfg.remote_control = val.trim().eq_ignore_ascii_case("true"),
            "continue_session" => cfg.continue_session = val.trim().eq_ignore_ascii_case("true"),
            "sandbox" => cfg.sandbox = val.trim().eq_ignore_ascii_case("true"),
            "win_x" => cfg.win_x = val.trim().parse::<i32>().ok(),
            "win_y" => cfg.win_y = val.trim().parse::<i32>().ok(),
            "win_w" => cfg.win_w = val.trim().parse::<i32>().ok(),
            "win_h" => cfg.win_h = val.trim().parse::<i32>().ok(),
            "win_maximized" => cfg.win_maximized = val.trim().eq_ignore_ascii_case("true"),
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
        let Ok(normalized) = validate_workspace_str(&ws) else {
            continue;
        };
        if !cfg
            .workspaces
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(normalized))
            && cfg.workspaces.len() < MAX_WORKSPACE_HISTORY
        {
            cfg.workspaces.push(normalized.to_string());
        }
    }
    cfg
}

pub(crate) fn read_file_no_reparse_capped(path: &Path, max_bytes: usize) -> Option<String> {
    if has_reparse_point_in_ancestors(path) {
        return None;
    }
    let sym_meta = std::fs::symlink_metadata(path).ok()?;
    if !sym_meta.is_file() {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut buf = Vec::new();
    let mut limited = file.take((max_bytes + 1) as u64);
    limited.read_to_end(&mut buf).ok()?;
    if buf.len() > max_bytes {
        return None;
    }
    String::from_utf8(buf).ok()
}

pub fn load_config(path: &Path) -> AppConfig {
    match read_file_no_reparse_capped(path, 512 * 1024) {
        Some(content) => deserialize_ini(&content),
        None => AppConfig::default(),
    }
}

pub fn atomic_write_file(target: &Path, content: &str) -> Result<(), String> {
    if has_reparse_point_in_ancestors(target) {
        return Err(format!(
            "保存先または親ディレクトリにリパースポイントが含まれているため拒否しました ({})",
            target.display()
        ));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("ディレクトリ作成失敗 ({}): {e}", parent.display()))?;
        if has_reparse_point_in_ancestors(parent) {
            return Err(format!(
                "保存先親ディレクトリがリパースポイントのため拒否しました ({})",
                parent.display()
            ));
        }
    }

    let pid = std::process::id();
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let tmp_path = target.with_file_name(format!(".{file_name}.{pid}.{seq}.tmp"));

    let write_res: std::io::Result<()> = (|| {
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!(
            "一時ファイル書込失敗 ({}): {e}",
            tmp_path.display()
        ));
    }

    let src_w = to_wide(tmp_path.as_os_str());
    let dst_w = to_wide(target.as_os_str());
    let mut last_err = None;
    for retry_delay_ms in [Some(25u64), Some(50), Some(100), None] {
        let ok = unsafe {
            MoveFileExW(
                src_w.as_ptr(),
                dst_w.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        let retryable = matches!(err.raw_os_error(), Some(5 | 32 | 33));
        last_err = Some(err);
        if retryable && let Some(delay_ms) = retry_delay_ms {
            std::thread::sleep(Duration::from_millis(delay_ms));
            continue;
        }
        break;
    }

    let _ = std::fs::remove_file(&tmp_path);
    let err = last_err.unwrap_or_else(|| std::io::Error::other("unknown error"));
    Err(format!("ファイル置換失敗 ({}): {err}", target.display()))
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
            launch_target: "hub".to_string(),
            remote_agent: true,
            remote_project: "proj-alpha".to_string(),
            remote_control: true,
            continue_session: true,
            sandbox: true,
            win_x: Some(120),
            win_y: Some(80),
            win_w: Some(820),
            win_h: Some(700),
            win_maximized: true,
        };
        cfg.push_workspace("C:\\Antigravity");

        let text = serialize_ini(&cfg);
        let loaded = deserialize_ini(&text);
        assert_eq!(loaded, cfg);
    }

    #[test]
    fn test_workspace_trailing_slash_dedup() {
        let mut cfg = AppConfig::default();
        cfg.push_workspace(r"C:\Work\proj\");
        cfg.push_workspace(r#""C:\Work\proj""#);
        assert_eq!(cfg.workspaces, vec![r"C:\Work\proj"]);

        let ini = "workspace_0=C:\\Work\\alpha\\\nworkspace_1=C:\\Work\\alpha\n";
        let loaded = deserialize_ini(ini);
        assert_eq!(loaded.workspaces, vec![r"C:\Work\alpha"]);

        // UTF-8 BOM 付き INI でも先頭キーが欠落せず読み込まれること
        let bom_ini = "\u{FEFF}last_model=Gemini 4 Hydrogen\nsandbox=true\n";
        let bom_loaded = deserialize_ini(bom_ini);
        assert_eq!(bom_loaded.last_model, "Gemini 4 Hydrogen");
        assert!(bom_loaded.sandbox);
    }

    #[test]
    fn test_resolve_data_paths_prefers_portable_marker() {
        let dir =
            std::env::temp_dir().join(format!("agy_launcher_portable_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        std::fs::write(dir.join("portable.txt"), "").expect("create portable marker");

        let paths = resolve_data_paths_for_dir(Some(&dir));
        assert!(!paths.using_fallback_dir);
        assert_eq!(paths.config_path, dir.join("agy-launcher.ini"));
        assert_eq!(paths.cache_path, dir.join("agy-models.cache"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_atomic_write_file_replaces_and_leaves_no_tmp() {
        let dir =
            std::env::temp_dir().join(format!("agy_launcher_atomic_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        let target = dir.join("config.ini");

        atomic_write_file(&target, "first=1\n").expect("first write");
        assert_eq!(
            std::fs::read_to_string(&target).expect("read1"),
            "first=1\n"
        );

        atomic_write_file(&target, "second=2\n").expect("second write");
        assert_eq!(
            std::fs::read_to_string(&target).expect("read2"),
            "second=2\n"
        );

        let leftover_tmp: Vec<_> = std::fs::read_dir(&dir)
            .expect("readdir")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftover_tmp.is_empty(), "no .tmp should remain");

        // 置換先がディレクトリの場合は失敗し、一時ファイルも残らないこと
        let dir_as_target = dir.join("existing_dir");
        std::fs::create_dir_all(&dir_as_target).expect("create dir target");
        assert!(atomic_write_file(&dir_as_target, "fail").is_err());
        let leftover_after_err: Vec<_> = std::fs::read_dir(&dir)
            .expect("readdir after err")
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftover_after_err.is_empty(),
            "no .tmp should remain after failure"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_reparse_tag_classification_and_nonexistent_or_root_paths() {
        // シンボリックリンク / NTFS ジャンクションは名前代理ビットが立つため拒否対象
        assert!(is_name_surrogate_reparse_tag(0xA000_000C));
        assert!(is_name_surrogate_reparse_tag(0xA000_0003));
        // OneDrive ファイルオンデマンド等のクラウドタグは名前代理ビットが立たないため許可
        assert!(!is_name_surrogate_reparse_tag(0x9000_001A));
        assert!(!is_name_surrogate_reparse_tag(0x9000_301A));

        // 不在パスやドライブルートは誤拒否しないこと
        let missing = std::env::temp_dir().join(format!(
            "agy_launcher_missing_reparse_{}.ini",
            std::process::id()
        ));
        assert!(!is_reparse_point(&missing));
        assert!(!is_reparse_point(Path::new(r"C:\")));
    }

    #[test]
    fn test_real_ntfs_junction_is_rejected() {
        let root =
            std::env::temp_dir().join(format!("agy_launcher_junction_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let real_dir = root.join("real_target");
        let junction_dir = root.join("junction_link");
        std::fs::create_dir_all(&real_dir).expect("create target dir");
        std::fs::write(real_dir.join("agy-launcher.ini"), "last_model=test\n")
            .expect("write target file");

        let status = std::process::Command::new("cmd")
            .args([
                "/C",
                "mklink",
                "/J",
                &junction_dir.to_string_lossy(),
                &real_dir.to_string_lossy(),
            ])
            .status()
            .expect("run mklink /J");
        assert!(status.success(), "mklink /J must succeed");

        assert!(is_reparse_point(&junction_dir));
        let via_junction = junction_dir.join("agy-launcher.ini");
        assert!(has_reparse_point_in_ancestors(&via_junction));
        assert_eq!(read_file_no_reparse_capped(&via_junction, 4096), None);
        assert!(atomic_write_file(&via_junction, "blocked=1\n").is_err());

        // ジャンクション自体を先に削除してからルートを清掃
        let _ = std::fs::remove_dir(&junction_dir);
        let _ = std::fs::remove_dir_all(&root);
    }
}
