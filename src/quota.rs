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
        let first_line = response
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("");
        let mut snippet: String = first_line.chars().take(80).collect();
        if first_line.chars().count() > 80 {
            snippet.push_str("...");
        }
        if snippet.is_empty() {
            return Err("usage 出力から有効な残量データを抽出できませんでした。".to_string());
        }
        return Err(format!(
            "usage 出力から有効な残量データを抽出できませんでした（応答先頭: {snippet}）。"
        ));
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

/// JSON オブジェクト内からトップレベル指定キーの文字列値を抽出する（外部クレート非依存）。
fn extract_json_string_field(json: &str, key: &str) -> Option<String> {
    let obj_start = json.find('{')?;
    let bytes = json.as_bytes();
    let mut pos = obj_start + 1;

    while pos < bytes.len() {
        pos = skip_ws_and_commas(bytes, pos);
        if pos >= bytes.len() || bytes[pos] == b'}' {
            break;
        }
        if bytes[pos] != b'"' {
            // 不正または予期しないトークン時は安全に抜ける
            break;
        }

        let (parsed_key, after_key) = decode_json_string_with_len(&json[pos + 1..])?;
        pos = pos + 1 + after_key;
        pos = skip_ws(bytes, pos);
        if pos >= bytes.len() || bytes[pos] != b':' {
            break;
        }
        pos += 1;
        pos = skip_ws(bytes, pos);
        if pos >= bytes.len() {
            break;
        }

        if parsed_key == key {
            if bytes[pos] == b'"' {
                let (val, _) = decode_json_string_with_len(&json[pos + 1..])?;
                return Some(val);
            }
            return None;
        }

        pos = skip_json_value(bytes, pos)?;
    }
    None
}

fn skip_ws(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

fn skip_ws_and_commas(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && (bytes[pos].is_ascii_whitespace() || bytes[pos] == b',') {
        pos += 1;
    }
    pos
}

fn skip_json_string(bytes: &[u8], mut pos: usize) -> Option<usize> {
    if bytes.get(pos) != Some(&b'"') {
        return None;
    }
    pos += 1;
    while pos < bytes.len() {
        match bytes[pos] {
            b'"' => return Some(pos + 1),
            b'\\' => {
                pos += 1;
                if pos >= bytes.len() {
                    return None;
                }
                pos += 1;
            }
            _ => pos += 1,
        }
    }
    None
}

fn skip_json_value(bytes: &[u8], pos: usize) -> Option<usize> {
    let first = *bytes.get(pos)?;
    if first == b'"' {
        return skip_json_string(bytes, pos);
    }
    if first == b'{' || first == b'[' {
        let mut depth = 0usize;
        let mut i = pos;
        while i < bytes.len() {
            match bytes[i] {
                b'"' => {
                    i = skip_json_string(bytes, i)?;
                }
                b'{' | b'[' => {
                    depth += 1;
                    i += 1;
                }
                b'}' | b']' => {
                    depth = depth.saturating_sub(1);
                    i += 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                _ => i += 1,
            }
        }
        return None;
    }
    let mut i = pos;
    while i < bytes.len()
        && !matches!(bytes[i], b',' | b'}' | b']')
        && !bytes[i].is_ascii_whitespace()
    {
        i += 1;
    }
    Some(i)
}

fn parse_hex4(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    let mut code: u32 = 0;
    for _ in 0..4 {
        let digit = chars.next()?.to_digit(16)?;
        code = (code << 4) | digit;
    }
    Some(code)
}

fn decode_json_string_with_len(input: &str) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut iter = input.char_indices().peekable();
    while let Some((idx, c)) = iter.next() {
        match c {
            '"' => return Some((out, idx + 1)),
            '\\' => {
                let (_, esc) = iter.next()?;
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
                        let start_rest = idx + 2;
                        let mut hex_chars = input[start_rest..].chars();
                        if let Some(code) = parse_hex4(&mut hex_chars) {
                            // 4文字分のイテレータを進める
                            for _ in 0..4 {
                                iter.next();
                            }
                            if (0xD800..=0xDBFF).contains(&code) {
                                let after_hi = start_rest + 4;
                                if let Some(rest_after_u) = input[after_hi..].strip_prefix("\\u") {
                                    let mut low_chars = rest_after_u.chars();
                                    if let Some(low) = parse_hex4(&mut low_chars)
                                        && (0xDC00..=0xDFFF).contains(&low)
                                    {
                                        for _ in 0..6 {
                                            iter.next();
                                        }
                                        let combined =
                                            0x10000 + (((code - 0xD800) << 10) | (low - 0xDC00));
                                        if let Some(ch) = char::from_u32(combined) {
                                            out.push(ch);
                                        }
                                        continue;
                                    }
                                }
                                out.push('\u{FFFD}');
                            } else if let Some(ch) = char::from_u32(code) {
                                out.push(ch);
                            }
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

fn parse_tz_offset_minutes(tz: &str) -> Option<i32> {
    if tz.eq_ignore_ascii_case("Z") {
        return Some(0);
    }
    let bytes = tz.as_bytes();
    let sign = match *bytes.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = &tz[1..];
    let (hh_str, mm_str) = if rest.len() == 5 && rest.as_bytes()[2] == b':' {
        (&rest[0..2], &rest[3..5])
    } else if rest.len() == 4 {
        (&rest[0..2], &rest[2..4])
    } else {
        return None;
    };
    let hh: i32 = hh_str.parse().ok()?;
    let mm: i32 = mm_str.parse().ok()?;
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
        return None;
    }
    Some(sign * (hh * 60 + mm))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UtcDateTime {
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

fn shift_minutes(mut dt: UtcDateTime, delta_mins: i32) -> UtcDateTime {
    let total_mins = (dt.hour as i32) * 60 + (dt.minute as i32) + delta_mins;
    let mut day_shift = total_mins.div_euclid(1440);
    let new_total = total_mins.rem_euclid(1440);
    dt.hour = (new_total / 60) as u32;
    dt.minute = (new_total % 60) as u32;

    while day_shift > 0 {
        dt.day += 1;
        if dt.day > days_in_month(dt.year, dt.month) {
            dt.day = 1;
            dt.month += 1;
            if dt.month > 12 {
                dt.month = 1;
                dt.year += 1;
            }
        }
        day_shift -= 1;
    }
    while day_shift < 0 {
        if dt.day > 1 {
            dt.day -= 1;
        } else {
            if dt.month == 1 {
                dt.month = 12;
                dt.year = dt.year.saturating_sub(1);
            } else {
                dt.month -= 1;
            }
            dt.day = days_in_month(dt.year, dt.month);
        }
        day_shift += 1;
    }
    dt
}

fn parse_iso_to_utc(reset_iso: &str) -> Option<UtcDateTime> {
    let trimmed = reset_iso.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() < 17
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
    {
        return None;
    }

    let year: u32 = trimmed.get(0..4)?.parse().ok()?;
    let month: u32 = trimmed.get(5..7)?.parse().ok()?;
    let day: u32 = trimmed.get(8..10)?.parse().ok()?;
    let hour: u32 = trimmed.get(11..13)?.parse().ok()?;
    let minute: u32 = trimmed.get(14..16)?.parse().ok()?;

    let max_day = days_in_month(year, month);
    if max_day == 0 || day == 0 || day > max_day || hour >= 24 || minute >= 60 {
        return None;
    }

    let mut second: u32 = 0;
    let mut rest = &trimmed[16..];
    if let Some(after_colon) = rest.strip_prefix(':') {
        let sec_str = after_colon.get(0..2)?;
        let sec: u32 = sec_str.parse().ok()?;
        if sec > 60 {
            return None;
        }
        second = sec.min(59);
        rest = &after_colon[2..];
        if let Some(after_dot) = rest.strip_prefix('.') {
            let frac_len = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
            if frac_len == 0 {
                return None;
            }
            rest = &after_dot[frac_len..];
        }
    }

    let offset_mins = parse_tz_offset_minutes(rest)?;
    Some(shift_minutes(
        UtcDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
        },
        -offset_mins,
    ))
}

/// ISO8601 日時文字列（UTC や `+HH:MM` / `-HH:MM` 等）を OS のローカルタイムゾーンの短い表記に変換する。
pub fn format_reset_local_short(reset_iso: &str) -> Option<String> {
    let utc = parse_iso_to_utc(reset_iso)?;
    let utc_st = crate::gui::ffi::SYSTEMTIME {
        wYear: u16::try_from(utc.year).ok()?,
        wMonth: utc.month as u16,
        wDayOfWeek: 0,
        wDay: utc.day as u16,
        wHour: utc.hour as u16,
        wMinute: utc.minute as u16,
        wSecond: utc.second as u16,
        wMilliseconds: 0,
    };
    let mut local_st = crate::gui::ffi::SYSTEMTIME::default();
    let ok = unsafe {
        crate::gui::ffi::SystemTimeToTzSpecificLocalTime(
            std::ptr::null(),
            &raw const utc_st,
            &raw mut local_st,
        )
    };
    if ok == 0 {
        return None;
    }
    Some(format!(
        "{:02}/{:02} {:02}:{:02}リセット",
        local_st.wMonth, local_st.wDay, local_st.wHour, local_st.wMinute
    ))
}

/// ISO8601 日時文字列（UTC や `+HH:MM` / `-HH:MM` 等）を日本標準時（UTC+9）の短い表記に変換する。
pub fn format_reset_jst_short(reset_iso: &str) -> Option<String> {
    let utc = parse_iso_to_utc(reset_iso)?;
    let jst = shift_minutes(utc, 9 * 60);
    Some(format!(
        "{:02}/{:02} {:02}:{:02}リセット",
        jst.month, jst.day, jst.hour, jst.minute
    ))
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

fn extract_group_identifiers(group_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in group_name.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .filter(|t| {
            !matches!(
                t.as_str(),
                "gemini" | "models" | "model" | "and" | "the" | "for"
            ) && !t.chars().all(|c| c.is_ascii_digit())
        })
        .collect()
}

fn resolve_quota_group<'a>(report: &'a QuotaReport, base_id: &str, base_name: &str) -> &'a str {
    let mut unique_groups: Vec<&'a str> = Vec::new();
    for b in &report.buckets {
        if !unique_groups
            .iter()
            .any(|g| g.eq_ignore_ascii_case(&b.group_name))
        {
            unique_groups.push(&b.group_name);
        }
    }

    // 1. 固有グループ優先照合（claude/gpt 以外の識別子トークンがすべてモデル名/IDに含まれるか）
    let mut best_specific: Option<(&'a str, usize)> = None;
    for &grp in &unique_groups {
        let ids = extract_group_identifiers(grp);
        if ids.is_empty() || ids.iter().any(|t| t == "claude" || t == "gpt") {
            continue;
        }
        if ids.iter().all(|t| {
            contains_ascii_ignore_case(base_name, t) || contains_ascii_ignore_case(base_id, t)
        }) && best_specific.is_none_or(|(_, best_len)| ids.len() > best_len)
        {
            best_specific = Some((grp, ids.len()));
        }
    }
    if let Some((grp, _)) = best_specific {
        return grp;
    }

    // 2. Claude / GPT 系モデル照合
    let is_claude_or_gpt = contains_ascii_ignore_case(base_id, "claude")
        || contains_ascii_ignore_case(base_id, "gpt")
        || contains_ascii_ignore_case(base_name, "claude")
        || contains_ascii_ignore_case(base_name, "gpt");
    if is_claude_or_gpt
        && let Some(&grp) = unique_groups.iter().find(|&&g| {
            contains_ascii_ignore_case(g, "claude") || contains_ascii_ignore_case(g, "gpt")
        })
    {
        return grp;
    }

    // 3. 汎用グループ照合
    let fallback_name = infer_quota_group(base_id, base_name);
    if let Some(&grp) = unique_groups
        .iter()
        .find(|&&g| g.eq_ignore_ascii_case(fallback_name))
    {
        return grp;
    }
    if !is_claude_or_gpt
        && let Some(&grp) = unique_groups.iter().find(|&&g| {
            contains_ascii_ignore_case(g, "gemini") && extract_group_identifiers(g).is_empty()
        })
    {
        return grp;
    }

    fallback_name
}

fn matched_buckets_for_model<'a>(
    report: &'a QuotaReport,
    base_id: &str,
    base_name: &str,
) -> (&'a str, Vec<&'a QuotaBucket>) {
    let target_group = resolve_quota_group(report, base_id, base_name);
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
    (target_group, matched)
}

/// 選択中モデルに対応するバケットのうち最小の残量（%）を返す。
pub fn min_remaining_pct_for_model(
    report: &QuotaReport,
    base_id: &str,
    base_name: &str,
) -> Option<u32> {
    let (_, matched) = matched_buckets_for_model(report, base_id, base_name);
    matched
        .into_iter()
        .filter_map(|b| {
            let s = b.remaining_pct.trim().trim_end_matches('%').trim();
            let v: f64 = s.parse().ok()?;
            if v.is_finite() && v >= 0.0 {
                Some(v.round() as u32)
            } else {
                None
            }
        })
        .min()
}

/// 選択中モデルに対応するクォータ表示文字列を組み立てる。
pub fn format_quota_for_model(report: &QuotaReport, base_id: &str, base_name: &str) -> String {
    let (target_group, matched) = matched_buckets_for_model(report, base_id, base_name);

    if matched.is_empty() {
        return format!("対象グループ（{target_group}）の残量情報が見つかりません");
    }

    let mut summary = String::new();
    for (idx, bucket) in matched.iter().enumerate() {
        if idx > 0 {
            summary.push_str(" / ");
        }
        if let Some(reset_label) = format_reset_local_short(&bucket.reset_utc) {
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

    #[test]
    fn extracts_top_level_json_ignoring_nested_noise_and_surrogate_pairs() {
        let noisy = r#"{
            "meta": {
                "status": "ERROR",
                "response": "fake\tFive Hour\t0%\t2026-01-01T00:00:00Z"
            },
            "note": "\"status\":\"ERROR\"",
            "status": "SUCCESS",
            "response": "Gemini Models\tFive Hour\t75%\t2026-11-21T00:00:00Z\t\uD83D\uDE80"
        }"#;
        let report = parse_usage_json(noisy, 0).expect("should parse top-level");
        assert_eq!(report.buckets.len(), 1);
        assert_eq!(report.buckets[0].remaining_pct, "75%");

        let (decoded, _) = decode_json_string_with_len(r#"\uD83D\uDE80""#).expect("surrogate");
        assert_eq!(decoded, "🚀");
    }

    #[test]
    fn converts_various_timezone_offsets_to_jst() {
        assert_eq!(
            format_reset_jst_short("2026-11-21T10:30:00+00:00").as_deref(),
            Some("11/21 19:30リセット")
        );
        assert_eq!(
            format_reset_jst_short("2026-11-21T10:30:00+09:00").as_deref(),
            Some("11/21 10:30リセット")
        );
        // -05:00 -> JST は +14時間 (11/21 20:00 -> 11/22 10:00)
        assert_eq!(
            format_reset_jst_short("2026-11-21T20:00:00.123-05:00").as_deref(),
            Some("11/22 10:00リセット")
        );
        // +14:00 -> JST は -5時間 (2026-01-01 02:00 -> 2025-12-31 21:00)
        assert_eq!(
            format_reset_jst_short("2026-01-01T02:00:00+1400").as_deref(),
            Some("12/31 21:00リセット")
        );
        assert_eq!(format_reset_jst_short("2026-11-21T10:30:00"), None);
        assert_eq!(format_reset_jst_short("2026-11-21T10:30:00Zextra"), None);
    }

    #[test]
    fn dynamically_matches_unknown_specific_group_and_min_pct() {
        let report = QuotaReport {
            buckets: vec![
                QuotaBucket {
                    group_name: "Gemini Models".to_string(),
                    window_label: "5時間".to_string(),
                    remaining_pct: "80%".to_string(),
                    reset_utc: String::new(),
                },
                QuotaBucket {
                    group_name: "Gemini 4 Neon".to_string(),
                    window_label: "週間".to_string(),
                    remaining_pct: "18%".to_string(),
                    reset_utc: String::new(),
                },
            ],
            fetched_at_unix: 0,
        };

        let txt = format_quota_for_model(&report, "gemini-4-neon-high", "Orchestrator (Neon)");
        assert_eq!(txt, "週間残り: 18%（Gemini 4 Neon）");
        assert_eq!(
            min_remaining_pct_for_model(&report, "gemini-4-neon-high", "Orchestrator (Neon)"),
            Some(18)
        );
        assert_eq!(
            min_remaining_pct_for_model(&report, "gemini-4-hydrogen-low", "Gemini 4 Hydrogen"),
            Some(80)
        );
    }

    #[test]
    fn test_format_reset_local_short_valid_and_invalid() {
        let formatted = format_reset_local_short("2026-11-24T06:00:00Z")
            .expect("valid UTC timestamp should format in OS local timezone");
        assert!(formatted.ends_with("リセット"), "unexpected: {formatted}");
        assert_eq!(formatted.len(), "11/24 15:00リセット".len());
        assert_eq!(format_reset_local_short("invalid"), None);
    }

    #[test]
    fn test_json_parser_edge_and_malformed_cases() {
        // ネスト・巨大数値・真偽値・null をスキップしてトップレベルの response を抽出
        let complex = r#"{"meta":{"deep":{"arr":[1,2,{"k":"v"}]}},"big":-999999999999999999,"flag":true,"empty":null,"status":"SUCCESS","response":"Gemini Models\t5h\t90%\t2026-11-24T06:00:00Z"}"#;
        let report = parse_usage_json(complex, 1).expect("should skip complex leading fields");
        assert_eq!(report.buckets.len(), 1);

        // 不正サロゲートペア（単独上位・単独下位）は置換文字 U+FFFD に安全デコードされパニックしない
        let bad_surrogate =
            r#"{"status":"SUCCESS","response":"Gemini Models\t5h\t80%\uD800\uDC00"}"#;
        assert!(parse_usage_json(bad_surrogate, 1).is_ok());
        let lone_high = r#"{"status":"SUCCESS","response":"G\uD800\t5h\t80%"}"#;
        let r_high = parse_usage_json(lone_high, 1).expect("lone high surrogate should not panic");
        assert!(r_high.buckets[0].group_name.contains('\u{FFFD}'));

        // response 欠損
        assert!(parse_usage_json(r#"{"status":"SUCCESS"}"#, 1).is_err());

        // 未閉鎖エスケープ・途切れ JSON
        assert!(parse_usage_json(r#"{"status":"SUCCESS","response":"abc\"#, 1).is_err());

        // 有効な行がない場合は応答先頭を含む診断エラーを返す
        let err = parse_usage_json(
            r#"{"status":"SUCCESS","response":"unexpected format line"}"#,
            1,
        )
        .expect_err("unparseable response should fail with snippet");
        assert!(err.contains("unexpected format line"), "err: {err}");
    }
}
