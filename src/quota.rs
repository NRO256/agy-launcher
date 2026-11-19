use std::fmt::Write;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaBucket {
    pub group_name: String,
    pub window_label: String,
    pub remaining_pct: String,
    pub reset_utc: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QuotaReport {
    pub buckets: Vec<QuotaBucket>,
    pub fetched_at_unix: u64,
}

/// `agy -p "/usage" --output-format json` の出力からクォータ一覧を解析する。
pub fn parse_usage_json(raw_json: &str, fetched_at_unix: u64) -> Result<QuotaReport, String> {
    let status = extract_json_string_field(raw_json, "status");
    if let Some(st) = status.as_deref()
        && !st.eq_ignore_ascii_case("SUCCESS")
    {
        return Err(format!("usage 取得ステータスが異常です: {st}"));
    }

    let response = extract_json_string_field(raw_json, "response")
        .ok_or_else(|| "usage 出力に response フィールドが見つかりません。".to_string())?;

    let mut buckets = Vec::new();
    for line in response.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split('\t');
        let (Some(p0), Some(p1), Some(p2)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let group_name = p0.trim().to_string();
        let raw_window = p1.trim();
        let remaining_pct = p2.trim().to_string();
        let reset_utc = parts
            .next()
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        if group_name.is_empty() || remaining_pct.is_empty() {
            continue;
        }

        buckets.push(QuotaBucket {
            group_name,
            window_label: translate_window_label(raw_window),
            remaining_pct,
            reset_utc,
        });
    }

    if buckets.is_empty() {
        return Err("usage 出力から有効な残量データを抽出できませんでした。".to_string());
    }

    Ok(QuotaReport {
        buckets,
        fetched_at_unix,
    })
}

fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
    let n_bytes = needle.as_bytes();
    if n_bytes.is_empty() {
        return true;
    }
    haystack
        .as_bytes()
        .windows(n_bytes.len())
        .any(|w| w.eq_ignore_ascii_case(n_bytes))
}

fn translate_window_label(raw: &str) -> String {
    if contains_ascii_ignore_case(raw, "five hour")
        || contains_ascii_ignore_case(raw, "5-hour")
        || contains_ascii_ignore_case(raw, "5h")
    {
        "5時間".to_string()
    } else if contains_ascii_ignore_case(raw, "weekly") {
        "週間".to_string()
    } else {
        raw.to_string()
    }
}

/// JSON オブジェクト内から指定キーの文字列値を簡易抽出する（外部クレート非依存）。
fn extract_json_string_field(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(rel_idx) = json[search_from..].find(&needle) {
        let key_start = search_from + rel_idx;
        let after_key = &json[key_start + needle.len()..];
        let trimmed = after_key.trim_start();
        if let Some(after_colon) = trimmed.strip_prefix(':') {
            let val_part = after_colon.trim_start();
            if let Some(rest) = val_part.strip_prefix('"') {
                return decode_json_string(rest);
            }
        }
        search_from = key_start + needle.len();
    }
    None
}

fn decode_json_string(input: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => {
                let esc = chars.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'u' => {
                        let mut code: u32 = 0;
                        let mut valid = true;
                        for _ in 0..4 {
                            match chars.next().and_then(|d| d.to_digit(16)) {
                                Some(digit) => code = (code << 4) | digit,
                                None => {
                                    valid = false;
                                    break;
                                }
                            }
                        }
                        if valid && let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                    other => out.push(other),
                }
            }
            other => out.push(other),
        }
    }
    None
}

/// UTC ISO8601 形式（先頭16文字 `"YYYY-MM-DDTHH:MM"`）を日本標準時（UTC+9）の短い表記に変換する。
pub fn format_reset_jst_short(reset_utc: &str) -> Option<String> {
    let trimmed = reset_utc.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 16
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
    {
        return None;
    }

    let mut year: u32 = trimmed.get(0..4)?.parse().ok()?;
    let mut month: u32 = trimmed.get(5..7)?.parse().ok()?;
    let mut day: u32 = trimmed.get(8..10)?.parse().ok()?;
    let mut hour: u32 = trimmed.get(11..13)?.parse().ok()?;
    let minute: u32 = trimmed.get(14..16)?.parse().ok()?;

    let max_day = days_in_month(year, month);
    if max_day == 0 || day == 0 || day > max_day || hour >= 24 || minute >= 60 {
        return None;
    }

    hour += 9;
    if hour >= 24 {
        hour -= 24;
        day += 1;
        if day > max_day {
            day = 1;
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        }
    }
    let _ = year;

    Some(format!("{month:02}/{day:02} {hour:02}:{minute:02}リセット"))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if is_leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

/// 選択中のモデルID・表示名に対応するクォータグループ名を推定する。
pub fn infer_quota_group(base_id: &str, base_name: &str) -> &'static str {
    if contains_ascii_ignore_case(base_id, "argon")
        || contains_ascii_ignore_case(base_name, "argon")
    {
        "Gemini 4 Argon"
    } else if contains_ascii_ignore_case(base_id, "claude")
        || contains_ascii_ignore_case(base_id, "gpt")
        || contains_ascii_ignore_case(base_name, "claude")
        || contains_ascii_ignore_case(base_name, "gpt")
    {
        "Claude and GPT models"
    } else {
        "Gemini Models"
    }
}

/// 選択中モデルに対応するクォータ表示文字列を組み立てる。
pub fn format_quota_for_model(report: &QuotaReport, base_id: &str, base_name: &str) -> String {
    let target_group = infer_quota_group(base_id, base_name);
    let mut matched: Vec<&QuotaBucket> = report
        .buckets
        .iter()
        .filter(|b| b.group_name.eq_ignore_ascii_case(target_group))
        .collect();

    // 5時間枠を先に、週間枠を後に並べる
    matched.sort_by_key(|b| match b.window_label.as_str() {
        "5時間" => 0,
        "週間" => 1,
        _ => 2,
    });

    if matched.is_empty() {
        return format!("対象グループ（{target_group}）の残量情報が見つかりません");
    }

    let mut summary = String::new();
    for (idx, bucket) in matched.iter().enumerate() {
        if idx > 0 {
            summary.push_str(" / ");
        }
        if let Some(reset_label) = format_reset_jst_short(&bucket.reset_utc) {
            let _ = write!(
                summary,
                "{}残り: {} ({})",
                bucket.window_label, bucket.remaining_pct, reset_label
            );
        } else {
            let _ = write!(
                summary,
                "{}残り: {}",
                bucket.window_label, bucket.remaining_pct
            );
        }
    }
    let _ = write!(summary, "（{target_group}）");
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_JSON: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t37%\t2026-11-20T22:52:50Z\nGemini Models\tFive Hour Limit Remaining\t83%\t2026-11-16T07:57:43Z\nClaude and GPT models\tWeekly Limit Remaining\t100%\t2026-11-23T07:45:35Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t2026-11-16T12:45:35Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t91%\t2026-11-22T03:24:51Z\n","duration_seconds":0,"num_turns":0}"#;

    #[test]
    fn parses_real_usage_json_and_formats_groups() {
        let report = parse_usage_json(SAMPLE_JSON, 1_700_000_000).expect("should parse");
        assert_eq!(report.buckets.len(), 5);

        let gemini_txt = format_quota_for_model(&report, "gemini-4-hydrogen", "Gemini 4 Hydrogen");
        assert_eq!(
            gemini_txt,
            "5時間残り: 83% (11/16 16:57リセット) / 週間残り: 37% (11/21 07:52リセット)（Gemini Models）"
        );

        let claude_txt = format_quota_for_model(&report, "claude-opus-5-5", "Claude Opus 5.5");
        assert_eq!(
            claude_txt,
            "5時間残り: 100% (11/16 21:45リセット) / 週間残り: 100% (11/23 16:45リセット)（Claude and GPT models）"
        );

        let argon_txt = format_quota_for_model(
            &report,
            "gemini-pro-orchestrator-g1-pro",
            "Orchestrator (Argon)",
        );
        assert_eq!(
            argon_txt,
            "週間残り: 91% (11/22 12:24リセット)（Gemini 4 Argon）"
        );
    }

    #[test]
    fn formats_jst_rollover_and_handles_invalid_reset_utc() {
        // 年末ロールオーバー (2025-12-31 20:00 UTC -> 2026-01-01 05:00 JST)
        assert_eq!(
            format_reset_jst_short("2025-12-31T20:00:00Z").as_deref(),
            Some("01/01 05:00リセット")
        );
        // うるう年 2/28 20:00 UTC -> 2/29 05:00 JST
        assert_eq!(
            format_reset_jst_short("2024-02-28T20:00:00Z").as_deref(),
            Some("02/29 05:00リセット")
        );
        // 平年 2/28 20:00 UTC -> 3/01 05:00 JST
        assert_eq!(
            format_reset_jst_short("2026-02-28T20:00:00Z").as_deref(),
            Some("03/01 05:00リセット")
        );
        // 無効値・空文字列
        assert_eq!(format_reset_jst_short(""), None);
        assert_eq!(format_reset_jst_short("invalid"), None);
        assert_eq!(format_reset_jst_short("2026-02-30T10:00:00Z"), None);

        let fallback_report = QuotaReport {
            buckets: vec![QuotaBucket {
                group_name: "Gemini Models".to_string(),
                window_label: "5時間".to_string(),
                remaining_pct: "50%".to_string(),
                reset_utc: "".to_string(),
            }],
            fetched_at_unix: 0,
        };
        assert_eq!(
            format_quota_for_model(&fallback_report, "gemini-4-hydrogen", "Gemini 4 Hydrogen"),
            "5時間残り: 50%（Gemini Models）"
        );
    }

    #[test]
    fn rejects_failed_status() {
        let err_json = r#"{"status":"ERROR","response":""}"#;
        assert!(parse_usage_json(err_json, 0).is_err());
    }
}
