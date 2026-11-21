use std::path::Path;

use crate::catalog::is_valid_token_value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    pub workspace: String,
    pub model_id: String,
    pub effort: Option<String>,
    pub mode: Option<String>,
    pub continue_session: bool,
    pub sandbox: bool,
    pub dangerously_skip_permissions: bool,
}

pub(crate) fn strip_trailing_sep(s: &str) -> &str {
    if !s.ends_with(['\\', '/']) {
        return s;
    }
    let bytes = s.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let rest = &s[2..];
        if rest.bytes().all(|b| b == b'\\' || b == b'/') {
            return &s[..3];
        }
    }
    if let Some(after_prefix) = s.strip_prefix(r"\\?\").or_else(|| s.strip_prefix(r"\\.\")) {
        let ab = after_prefix.as_bytes();
        if ab.len() >= 3
            && ab[0].is_ascii_alphabetic()
            && ab[1] == b':'
            && after_prefix[2..].bytes().all(|b| b == b'\\' || b == b'/')
        {
            return &s[..7];
        }
    }
    if let Some(unc_body) = s.strip_prefix(r"\\").or_else(|| s.strip_prefix("//"))
        && !unc_body.starts_with(['?', '.'])
    {
        let trimmed_end = unc_body.trim_end_matches(['\\', '/']);
        let mut comps = trimmed_end.split(['\\', '/']).filter(|c| !c.is_empty());
        let c1 = comps.next();
        let c2 = comps.next();
        let c3 = comps.next();
        if c1.is_some() && c2.is_some() && c3.is_none() {
            let base_len = 2 + trimmed_end.len();
            return &s[..base_len + 1];
        }
        if c1.is_some() && c2.is_none() {
            return s;
        }
    }
    let trimmed = s.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return &s[..1];
    }
    trimmed
}

pub fn resolve_workspace_path_input(raw: &str) -> Option<String> {
    let trimmed = validate_workspace_str(raw).ok()?;
    let path = Path::new(trimmed);
    if path.is_dir() {
        return Some(trimmed.to_string());
    }
    if path.is_file() {
        return path
            .parent()
            .filter(|p| !p.as_os_str().is_empty() && p.is_dir())
            .map(|p| {
                let s = p.to_string_lossy();
                strip_trailing_sep(&s).to_string()
            });
    }
    None
}

pub fn validate_workspace_str(workspace: &str) -> Result<&str, String> {
    let mut trimmed = workspace.trim();
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        trimmed = inner.trim();
    }
    if trimmed.is_empty() {
        return Err("ワークスペースのパスが入力されていません。".to_string());
    }
    if trimmed.chars().any(|c| c == '\0' || c == '\r' || c == '\n') {
        return Err("ワークスペースのパスに不正な制御文字が含まれています。".to_string());
    }
    Ok(strip_trailing_sep(trimmed))
}

pub fn build_agy_args(spec: &LaunchSpec) -> Result<Vec<String>, String> {
    if !is_valid_token_value(&spec.model_id) {
        return Err("選択されたモデルIDが不正です。".to_string());
    }
    let mut args = Vec::with_capacity(8);
    args.push("--model".to_string());
    args.push(spec.model_id.clone());

    if let Some(ref effort) = spec.effort {
        if !is_valid_token_value(effort) {
            return Err("選択された推論の深さが不正です。".to_string());
        }
        args.push("--effort".to_string());
        args.push(effort.clone());
    }

    if let Some(ref mode) = spec.mode {
        if !is_valid_token_value(mode) {
            return Err("選択された実行モードが不正です。".to_string());
        }
        args.push("--mode".to_string());
        args.push(mode.clone());
    }

    if spec.continue_session {
        args.push("--continue".to_string());
    }

    if spec.sandbox {
        args.push("--sandbox".to_string());
    }

    if spec.dangerously_skip_permissions {
        args.push("--dangerously-skip-permissions".to_string());
    }

    Ok(args)
}

pub fn build_preview_command(spec: &LaunchSpec) -> Result<String, String> {
    let args = build_agy_args(spec)?;
    let cap = 3 + args.iter().map(|a| a.len() + 1).sum::<usize>();
    let mut out = String::with_capacity(cap);
    out.push_str("agy");
    for a in &args {
        out.push(' ');
        out.push_str(a);
    }
    Ok(out)
}

pub fn escape_pwsh_single_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        if ch == '\'' {
            out.push_str("''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

pub fn build_pwsh_script(
    agy_exe: &str,
    args: &[String],
    include_cd_in_script: Option<&str>,
) -> String {
    let mut script = String::with_capacity(256);
    if let Some(ws) = include_cd_in_script {
        script.push_str("Set-Location -LiteralPath ");
        script.push_str(&escape_pwsh_single_quoted(ws));
        script.push_str(" -ErrorAction Stop; ");
    }
    script.push_str("& ");
    script.push_str(&escape_pwsh_single_quoted(agy_exe));
    for a in args {
        script.push(' ');
        script.push_str(&escape_pwsh_single_quoted(a));
    }
    script.push_str(
        "; if ($LASTEXITCODE -ne 0) { Write-Host ''; Read-Host \"agy exited with code $LASTEXITCODE. Press Enter to close\" }",
    );
    script
}

pub fn encode_utf16le_base64(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len() * 2);
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    encode_base64(&bytes)
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = if chunk.len() > 1 {
            chunk[1] as usize
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            chunk[2] as usize
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;

        out.push(TABLE[(n >> 18) & 0x3F] as char);
        out.push(TABLE[(n >> 12) & 0x3F] as char);
        if chunk.len() > 1 {
            out.push(TABLE[(n >> 6) & 0x3F] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[n & 0x3F] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn build_wt_args(
    workspace: &str,
    shell_exe: &str,
    encoded_cmd: &str,
    use_wt_dir_flag: bool,
) -> Vec<String> {
    let mut args = Vec::with_capacity(if use_wt_dir_flag { 8 } else { 6 });
    if use_wt_dir_flag {
        args.push("-d".to_string());
        args.push(workspace.to_string());
    }
    args.push("--".to_string());
    args.push(shell_exe.to_string());
    args.push("-NoLogo".to_string());
    args.push("-NoProfile".to_string());
    args.push("-EncodedCommand".to_string());
    args.push(encoded_cmd.to_string());
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_agy_args_integrated_vs_non_integrated() {
        let integrated = LaunchSpec {
            workspace: "C:\\Antigravity".to_string(),
            model_id: "gemini-4-hydrogen-high".to_string(),
            effort: None,
            mode: Some("plan".to_string()),
            continue_session: true,
            sandbox: true,
            dangerously_skip_permissions: false,
        };
        assert_eq!(
            build_agy_args(&integrated).expect("valid"),
            vec![
                "--model",
                "gemini-4-hydrogen-high",
                "--mode",
                "plan",
                "--continue",
                "--sandbox"
            ]
        );

        let non_integrated = LaunchSpec {
            workspace: "C:\\Antigravity".to_string(),
            model_id: "gemini-pro-orchestrator-g1-pro".to_string(),
            effort: Some("high".to_string()),
            mode: None,
            continue_session: false,
            sandbox: false,
            dangerously_skip_permissions: true,
        };
        assert_eq!(
            build_preview_command(&non_integrated).expect("valid"),
            "agy --model gemini-pro-orchestrator-g1-pro --effort high --dangerously-skip-permissions"
        );
    }

    #[test]
    fn test_rejects_malicious_model_id() {
        let bad = LaunchSpec {
            workspace: "C:\\Antigravity".to_string(),
            model_id: "--evil".to_string(),
            effort: None,
            mode: None,
            continue_session: false,
            sandbox: false,
            dangerously_skip_permissions: false,
        };
        assert!(build_agy_args(&bad).is_err());
    }

    #[test]
    fn test_resolve_workspace_path_input() {
        let tmp = std::env::temp_dir().join(format!("agy_launcher_cmd_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let file = tmp.join("sample.txt");
        std::fs::write(&file, "hi").expect("write");

        let dir_str = tmp.to_string_lossy().into_owned();
        let quoted_dir = format!("  \"{dir_str}\"  ");
        assert_eq!(
            resolve_workspace_path_input(&quoted_dir).as_deref(),
            Some(dir_str.as_str())
        );

        let file_str = file.to_string_lossy().into_owned();
        assert_eq!(
            resolve_workspace_path_input(&file_str).as_deref(),
            Some(dir_str.as_str())
        );

        assert_eq!(
            resolve_workspace_path_input("C:\\__nonexistent_agy_dir__"),
            None
        );
        assert_eq!(resolve_workspace_path_input("   "), None);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_pwsh_script_and_utf16le_base64() {
        let script = build_pwsh_script(
            "C:\\Users\\O'Brien\\agy.exe",
            &["--model".to_string(), "gemini-4-hydrogen-high".to_string()],
            Some("C:\\Work\\semi;colon"),
        );
        assert!(
            script.contains("Set-Location -LiteralPath 'C:\\Work\\semi;colon' -ErrorAction Stop")
        );
        assert!(script.contains("'C:\\Users\\O''Brien\\agy.exe'"));
        let b64 = encode_utf16le_base64("abc");
        assert_eq!(b64, "YQBiAGMA");
    }

    #[test]
    fn test_validate_workspace_quotes_and_trailing_separators() {
        assert_eq!(
            validate_workspace_str(r#"  "C:\Work\proj\"  "#).expect("valid"),
            r"C:\Work\proj"
        );
        assert_eq!(validate_workspace_str(r"C:\").expect("drive root"), r"C:\");
        assert_eq!(validate_workspace_str("C:/").expect("drive slash"), "C:/");
        assert_eq!(
            validate_workspace_str(r"C:\\").expect("drive multi"),
            r"C:\"
        );
        assert_eq!(
            validate_workspace_str(r"\\server\share\").expect("unc root"),
            r"\\server\share\"
        );
        assert_eq!(
            validate_workspace_str(r"\\server\share").expect("unc root no slash"),
            r"\\server\share"
        );
        assert_eq!(
            validate_workspace_str(r"\\server\share\sub\").expect("unc subdir"),
            r"\\server\share\sub"
        );
        assert!(validate_workspace_str(r#"  ""  "#).is_err());
    }
}
