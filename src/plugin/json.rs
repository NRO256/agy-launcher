use crate::json_util::{
    parse_json_bool_at, parse_json_string_array_at, parse_json_string_at, parse_json_u32_at,
    skip_json_value, skip_ws, skip_ws_and_commas,
};

use super::{
    FindingSeverity, PluginComponentCounts, PluginFinding, PluginInfo, PluginValidateReport,
};

fn strip_bom_and_ws(raw: &str) -> &str {
    raw.trim_start_matches('\u{FEFF}').trim_start()
}

pub fn parse_plugin_list_json(raw: &str) -> Result<Vec<PluginInfo>, String> {
    let trimmed = strip_bom_and_ws(raw);
    let bytes = trimmed.as_bytes();
    if bytes.first() != Some(&b'[') {
        return Err("プラグイン一覧 JSON の配列開始 '[' が見つかりません。".to_string());
    }

    let mut plugins = Vec::new();
    let mut pos = 1usize;
    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("プラグイン一覧 JSON 配列が途中で終了しています。".to_string());
        }
        if bytes[pos] == b']' {
            return Ok(plugins);
        }
        if bytes[pos] != b'{' {
            return Err("プラグイン一覧 JSON の要素がオブジェクトではありません。".to_string());
        }
        let (info, next_pos) = parse_plugin_info_object(trimmed, pos)?;
        plugins.push(info);
        pos = next_pos;
    }
}

fn parse_plugin_info_object(json: &str, start: usize) -> Result<(PluginInfo, usize), String> {
    let bytes = json.as_bytes();
    if bytes.get(start) != Some(&b'{') {
        return Err("プラグイン情報オブジェクトの '{' が見つかりません。".to_string());
    }

    let mut name: Option<String> = None;
    let mut enabled = false;
    let mut version = String::new();
    let mut path = String::new();
    let mut description: Option<String> = None;
    let mut skills = Vec::new();
    let mut rules = Vec::new();
    let mut hooks = Vec::new();
    let mut mcp_servers = Vec::new();
    let mut agents = Vec::new();
    let mut sidecars = Vec::new();

    let mut pos = start + 1;
    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("プラグイン情報オブジェクトが閉じられていません。".to_string());
        }
        if bytes[pos] == b'}' {
            pos += 1;
            break;
        }
        if bytes[pos] != b'"' {
            return Err("プラグイン情報オブジェクトのキー文字列が不正です。".to_string());
        }

        let (key, after_key) = parse_json_string_at(json, pos)
            .ok_or_else(|| "プラグイン情報キーのデコードに失敗しました。".to_string())?;
        pos = skip_ws(bytes, after_key);
        if bytes.get(pos) != Some(&b':') {
            return Err("プラグイン情報キーの後に ':' がありません。".to_string());
        }
        pos = skip_ws(bytes, pos + 1);
        if pos >= bytes.len() {
            return Err("プラグイン情報値が途中で終了しています。".to_string());
        }

        match key.as_str() {
            "name" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "プラグイン名文字列の解析に失敗しました。".to_string())?;
                name = Some(v);
                pos = next;
            }
            "enabled" => {
                if let Some((b, next)) = parse_json_bool_at(bytes, pos) {
                    enabled = b;
                    pos = next;
                } else {
                    pos = skip_json_value(bytes, pos)
                        .ok_or_else(|| "enabled 値のスキップに失敗しました。".to_string())?;
                }
            }
            "version" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "version 文字列の解析に失敗しました。".to_string())?;
                version = v;
                pos = next;
            }
            "path" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "path 文字列の解析に失敗しました。".to_string())?;
                path = v;
                pos = next;
            }
            "description" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "description 文字列の解析に失敗しました。".to_string())?;
                description = Some(v);
                pos = next;
            }
            "skills" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "skills 配列の解析に失敗しました。".to_string())?;
                skills = arr;
                pos = next;
            }
            "rules" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "rules 配列の解析に失敗しました。".to_string())?;
                rules = arr;
                pos = next;
            }
            "hooks" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "hooks 配列の解析に失敗しました。".to_string())?;
                hooks = arr;
                pos = next;
            }
            "mcpServers" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "mcpServers 配列の解析に失敗しました。".to_string())?;
                mcp_servers = arr;
                pos = next;
            }
            "agents" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "agents 配列の解析に失敗しました。".to_string())?;
                agents = arr;
                pos = next;
            }
            "sidecars" if bytes[pos] == b'[' => {
                let (arr, next) = parse_json_string_array_at(json, pos)
                    .ok_or_else(|| "sidecars 配列の解析に失敗しました。".to_string())?;
                sidecars = arr;
                pos = next;
            }
            _ => {
                pos = skip_json_value(bytes, pos)
                    .ok_or_else(|| format!("キー '{key}' の値スキップに失敗しました。"))?;
            }
        }
    }

    let resolved_name = name
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| "プラグイン情報に必須フィールド name が含まれていません。".to_string())?;

    Ok((
        PluginInfo {
            name: resolved_name,
            enabled,
            version,
            path,
            description,
            skills,
            rules,
            hooks,
            mcp_servers,
            agents,
            sidecars,
        },
        pos,
    ))
}

pub fn parse_plugin_validate_json(raw: &str) -> Result<PluginValidateReport, String> {
    let trimmed = strip_bom_and_ws(raw);
    let obj_start = trimmed
        .find('{')
        .ok_or_else(|| "検証結果 JSON のオブジェクト開始 '{' が見つかりません。".to_string())?;
    let slice = &trimmed[obj_start..];
    let bytes = slice.as_bytes();

    let mut dir = String::new();
    let mut manifest: Option<String> = None;
    let mut name: Option<String> = None;
    let mut agent_plugins_spec = false;
    let mut components = PluginComponentCounts::default();
    let mut findings = Vec::new();
    let mut saw_any_known_field = false;

    let mut pos = 1usize;
    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("検証結果 JSON オブジェクトが閉じられていません。".to_string());
        }
        if bytes[pos] == b'}' {
            break;
        }
        if bytes[pos] != b'"' {
            return Err("検証結果 JSON のキーが不正です。".to_string());
        }

        let (key, after_key) = parse_json_string_at(slice, pos)
            .ok_or_else(|| "検証結果 JSON キーのデコードに失敗しました。".to_string())?;
        pos = skip_ws(bytes, after_key);
        if bytes.get(pos) != Some(&b':') {
            return Err("検証結果 JSON キーの後に ':' がありません。".to_string());
        }
        pos = skip_ws(bytes, pos + 1);
        if pos >= bytes.len() {
            return Err("検証結果 JSON 値が途中で終了しています。".to_string());
        }

        match key.as_str() {
            "dir" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(slice, pos)
                    .ok_or_else(|| "dir フィールドの解析に失敗しました。".to_string())?;
                dir = v;
                saw_any_known_field = true;
                pos = next;
            }
            "manifest" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(slice, pos)
                    .ok_or_else(|| "manifest フィールドの解析に失敗しました。".to_string())?;
                manifest = Some(v);
                saw_any_known_field = true;
                pos = next;
            }
            "name" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(slice, pos)
                    .ok_or_else(|| "name フィールドの解析に失敗しました。".to_string())?;
                name = Some(v);
                saw_any_known_field = true;
                pos = next;
            }
            "agentPluginsSpec" => {
                if let Some((b, next)) = parse_json_bool_at(bytes, pos) {
                    agent_plugins_spec = b;
                    saw_any_known_field = true;
                    pos = next;
                } else {
                    pos = skip_json_value(bytes, pos)
                        .ok_or_else(|| "agentPluginsSpec のスキップに失敗しました。".to_string())?;
                }
            }
            "components" if bytes[pos] == b'{' => {
                let (c, next) = parse_component_counts_object(slice, pos)?;
                components = c;
                saw_any_known_field = true;
                pos = next;
            }
            "findings" if bytes[pos] == b'[' => {
                let (list, next) = parse_findings_array(slice, pos)?;
                findings = list;
                saw_any_known_field = true;
                pos = next;
            }
            _ => {
                pos = skip_json_value(bytes, pos)
                    .ok_or_else(|| format!("検証結果キー '{key}' のスキップに失敗しました。"))?;
            }
        }
    }

    if !saw_any_known_field {
        return Err("検証結果 JSON に有効なフィールドが含まれていません。".to_string());
    }

    Ok(PluginValidateReport {
        dir,
        manifest,
        name,
        agent_plugins_spec,
        components,
        findings,
    })
}

fn parse_component_counts_object(
    json: &str,
    start: usize,
) -> Result<(PluginComponentCounts, usize), String> {
    let bytes = json.as_bytes();
    let mut counts = PluginComponentCounts::default();
    let mut pos = start + 1;
    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("components オブジェクトが閉じられていません。".to_string());
        }
        if bytes[pos] == b'}' {
            return Ok((counts, pos + 1));
        }
        if bytes[pos] != b'"' {
            return Err("components のキーが不正です。".to_string());
        }
        let (key, after_key) = parse_json_string_at(json, pos)
            .ok_or_else(|| "components キーのデコードに失敗しました。".to_string())?;
        pos = skip_ws(bytes, after_key);
        if bytes.get(pos) != Some(&b':') {
            return Err("components キーの後に ':' がありません。".to_string());
        }
        pos = skip_ws(bytes, pos + 1);
        if let Some((num, next)) = parse_json_u32_at(bytes, pos) {
            match key.as_str() {
                "skills" => counts.skills = num,
                "rules" => counts.rules = num,
                "hooks" => counts.hooks = num,
                "mcpServers" => counts.mcp_servers = num,
                "agents" => counts.agents = num,
                "sidecars" => counts.sidecars = num,
                _ => {}
            }
            pos = next;
        } else {
            pos = skip_json_value(bytes, pos)
                .ok_or_else(|| "components 値のスキップに失敗しました。".to_string())?;
        }
    }
}

fn parse_findings_array(json: &str, start: usize) -> Result<(Vec<PluginFinding>, usize), String> {
    let bytes = json.as_bytes();
    let mut list = Vec::new();
    let mut pos = start + 1;
    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("findings 配列が閉じられていません。".to_string());
        }
        if bytes[pos] == b']' {
            return Ok((list, pos + 1));
        }
        if bytes[pos] == b'{' {
            let (finding, next) = parse_finding_object(json, pos)?;
            list.push(finding);
            pos = next;
        } else {
            pos = skip_json_value(bytes, pos)
                .ok_or_else(|| "findings 要素のスキップに失敗しました。".to_string())?;
        }
    }
}

fn parse_finding_object(json: &str, start: usize) -> Result<(PluginFinding, usize), String> {
    let bytes = json.as_bytes();
    let mut severity = FindingSeverity::Note;
    let mut file = String::new();
    let mut message = String::new();
    let mut pos = start + 1;

    loop {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() {
            return Err("finding オブジェクトが閉じられていません。".to_string());
        }
        if bytes[pos] == b'}' {
            return Ok((
                PluginFinding {
                    severity,
                    file,
                    message,
                },
                pos + 1,
            ));
        }
        if bytes[pos] != b'"' {
            return Err("finding のキーが不正です。".to_string());
        }
        let (key, after_key) = parse_json_string_at(json, pos)
            .ok_or_else(|| "finding キーのデコードに失敗しました。".to_string())?;
        pos = skip_ws(bytes, after_key);
        if bytes.get(pos) != Some(&b':') {
            return Err("finding キーの後に ':' がありません。".to_string());
        }
        pos = skip_ws(bytes, pos + 1);
        if pos >= bytes.len() {
            return Err("finding 値が途中で終了しています。".to_string());
        }
        match key.as_str() {
            "severity" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "severity の解析に失敗しました。".to_string())?;
                severity = FindingSeverity::from_raw(&v);
                pos = next;
            }
            "file" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "file の解析に失敗しました。".to_string())?;
                file = v;
                pos = next;
            }
            "message" if bytes[pos] == b'"' => {
                let (v, next) = parse_json_string_at(json, pos)
                    .ok_or_else(|| "message の解析に失敗しました。".to_string())?;
                message = v;
                pos = next;
            }
            _ => {
                pos = skip_json_value(bytes, pos)
                    .ok_or_else(|| "finding 値のスキップに失敗しました。".to_string())?;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_plugin_list_json_and_empty_array() {
        let sample = r#"[
  {
    "name": "gdocs",
    "enabled": true,
    "version": "0.0.10",
    "path": "C:\\Users\\example\\.gemini\\config\\plugins\\gdocs",
    "skills": [
      "gdocs"
    ]
  },
  {
    "name": "gdrive",
    "enabled": false,
    "version": "0.0.12",
    "path": "C:\\Users\\example\\.gemini\\config\\plugins\\gdrive",
    "skills": [
      "gdrive"
    ]
  }
]"#;
        let items = parse_plugin_list_json(sample).expect("list json should parse");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "gdocs");
        assert!(items[0].enabled);
        assert_eq!(items[0].status_label(), "[有効]");
        assert_eq!(items[0].version, "0.0.10");
        assert_eq!(
            items[0].path,
            r"C:\Users\example\.gemini\config\plugins\gdocs"
        );
        assert_eq!(items[0].skills, vec!["gdocs"]);
        assert_eq!(items[0].components_summary(), "スキル 1");

        assert_eq!(items[1].name, "gdrive");
        assert!(!items[1].enabled);
        assert_eq!(items[1].status_label(), "[無効]");

        let empty = parse_plugin_list_json("\u{FEFF}  [] ").expect("empty array");
        assert!(empty.is_empty());
    }

    #[test]
    fn parses_optional_components_unknown_keys_and_surrogates() {
        let sample = r#"[{
            "name": "multi-\uD83D\uDE80",
            "enabled": true,
            "version": "1.2.3",
            "path": "C:\\plugins\\multi",
            "description": "テスト説明",
            "skills": ["s1", "s2"],
            "rules": ["r1"],
            "hooks": {"unexpected_obj": [1, 2]},
            "mcpServers": ["m1"],
            "agents": ["a1"],
            "sidecars": ["c1"],
            "unknownMeta": {"nested": [true, null, 42]}
        }]"#;
        let items = parse_plugin_list_json(sample).expect("extended plugin json");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "multi-🚀");
        assert_eq!(items[0].description.as_deref(), Some("テスト説明"));
        assert_eq!(
            items[0].components_summary(),
            "スキル 2, ルール 1, MCPサーバー 1, エージェント 1, サイドカー 1"
        );
    }

    #[test]
    fn rejects_malformed_plugin_list_json() {
        assert!(parse_plugin_list_json("{}").is_err());
        assert!(parse_plugin_list_json("[{\"enabled\":true}]").is_err());
        assert!(parse_plugin_list_json("[{\"name\":\"a\"").is_err());
    }

    #[test]
    fn parses_real_validate_json_with_warning_and_with_missing_manifest_error() {
        let warn_json = r#"{
  "dir": "C:\\Users\\example\\.gemini\\config\\plugins\\gdocs",
  "manifest": "plugin.json",
  "name": "gdocs",
  "agentPluginsSpec": false,
  "components": {
    "agents": 0,
    "hooks": 0,
    "mcpServers": 0,
    "rules": 0,
    "sidecars": 0,
    "skills": 1
  },
  "findings": [
    {
      "severity": "warning",
      "file": "skills/gdocs/SKILL.md",
      "message": "the body is 27311 bytes; only the first 24000 are loaded"
    },
    {
      "severity": "note",
      "file": "",
      "message": "loaded normally"
    }
  ]
}"#;
        let r1 = parse_plugin_validate_json(warn_json).expect("validate warning json");
        assert_eq!(r1.manifest.as_deref(), Some("plugin.json"));
        assert_eq!(r1.name.as_deref(), Some("gdocs"));
        assert_eq!(r1.components.skills, 1);
        assert_eq!(r1.error_count(), 0);
        assert_eq!(r1.warning_count(), 1);
        assert_eq!(r1.note_count(), 1);
        assert!(r1.format_summary_line().starts_with("[警告あり]"));

        // エラー時は manifest / name が省略される実機出力
        let err_json = r#"{
  "dir": "C:\\Windows\\System32\\drivers\\etc",
  "agentPluginsSpec": false,
  "components": {
    "agents": 0,
    "hooks": 0,
    "mcpServers": 0,
    "rules": 0,
    "sidecars": 0,
    "skills": 0
  },
  "findings": [
    {
      "severity": "error",
      "file": "plugin.json",
      "message": "no plugin.json found"
    }
  ]
}"#;
        let r2 = parse_plugin_validate_json(err_json).expect("validate error json");
        assert_eq!(r2.manifest, None);
        assert_eq!(r2.name, None);
        assert_eq!(r2.error_count(), 1);
        assert!(r2.format_summary_line().starts_with("[エラー]"));
        assert!(r2.format_full_report().contains("[エラー] [plugin.json]"));
    }
}
