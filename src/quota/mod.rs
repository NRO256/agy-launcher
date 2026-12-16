mod matching;
mod time;

use crate::json_util::extract_json_string_field;
pub use matching::{format_quota_for_model, infer_quota_group, min_remaining_pct_for_model};
pub use time::{format_reset_jst_short, format_reset_local_short};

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

/// `agy usage --output-format json`（および旧 `agy -p "/usage" --output-format json`）の出力からクォータ一覧を解析する。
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

pub(super) fn contains_ascii_ignore_case(haystack: &str, needle: &str) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json_util::decode_json_string_with_len;

    const SAMPLE_JSON: &str = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t37%\t2026-11-20T22:52:50Z\nGemini Models\tFive Hour Limit Remaining\t83%\t2026-11-16T07:57:43Z\nClaude and GPT models\tWeekly Limit Remaining\t100%\t2026-11-23T07:45:35Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t2026-11-16T12:45:35Z\nGemini 4 Argon\tGemini 4 Argon Weekly Limit\t91%\t2026-11-22T03:24:51Z\n","duration_seconds":0,"num_turns":0}"#;

    #[test]
    fn parses_real_usage_json_and_formats_groups() {
        let report = parse_usage_json(SAMPLE_JSON, 1_700_000_000).expect("should parse");
        assert_eq!(report.buckets.len(), 5);

        let r_g5 = format_reset_local_short("2026-11-16T07:57:43Z").expect("valid reset");
        let r_gw = format_reset_local_short("2026-11-20T22:52:50Z").expect("valid reset");
        let gemini_txt = format_quota_for_model(&report, "gemini-4-hydrogen", "Gemini 4 Hydrogen");
        assert_eq!(
            gemini_txt,
            format!("5時間残り: 83% ({r_g5}) / 週間残り: 37% ({r_gw})（Gemini Models）")
        );

        let r_c5 = format_reset_local_short("2026-11-16T12:45:35Z").expect("valid reset");
        let r_cw = format_reset_local_short("2026-11-23T07:45:35Z").expect("valid reset");
        let claude_txt = format_quota_for_model(&report, "claude-opus-5-5", "Claude Opus 5.5");
        assert_eq!(
            claude_txt,
            format!("5時間残り: 100% ({r_c5}) / 週間残り: 100% ({r_cw})（Claude and GPT models）")
        );

        let r_aw = format_reset_local_short("2026-11-22T03:24:51Z").expect("valid reset");
        let argon_txt = format_quota_for_model(
            &report,
            "gemini-pro-orchestrator-g1-pro",
            "Orchestrator (Argon)",
        );
        assert_eq!(
            argon_txt,
            format!("週間残り: 91% ({r_aw})（Gemini 4 Argon）")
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
        let lone_low = r#"{"status":"SUCCESS","response":"G\uDC00\t5h\t80%"}"#;
        let r_low = parse_usage_json(lone_low, 1).expect("lone low surrogate should not panic");
        assert!(r_low.buckets[0].group_name.contains('\u{FFFD}'));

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

    #[test]
    fn parses_agy_usage_subcommand_json_and_omits_epoch_sentinel_reset() {
        let usage_subcmd_json = r#"{"conversation_id":"","status":"SUCCESS","response":"Gemini Models\tWeekly Limit Remaining\t44%\t2026-12-08T06:00:20Z\nGemini Models\tFive Hour Limit Remaining\t98%\t2026-12-05T03:39:32Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-12-07T22:26:48Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t1970-01-01T00:00:00Z\n","duration_seconds":0,"num_turns":0,"usage":{"input_tokens":0},"command":{"name":"usage","data":{"groups":[]}}}"#;
        let report =
            parse_usage_json(usage_subcmd_json, 1_765_000_000).expect("usage subcommand json");
        assert_eq!(report.buckets.len(), 4);
        assert_eq!(format_reset_local_short("1970-01-01T00:00:00Z"), None);
        assert_eq!(format_reset_jst_short("1970-01-01T00:00:00Z"), None);
        assert_eq!(format_reset_local_short("0001-01-01T00:00:00Z"), None);

        let claude_txt = format_quota_for_model(&report, "claude-opus-5-5", "Claude Opus 5.5");
        assert!(
            claude_txt.starts_with("5時間残り: 100% / 週間残り: 50% ("),
            "unexpected epoch formatting: {claude_txt}"
        );
        assert!(
            !claude_txt.contains("01/01 09:00"),
            "epoch sentinel should not be displayed: {claude_txt}"
        );
    }
}
