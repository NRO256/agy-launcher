use std::fmt::Write;

use super::{QuotaBucket, QuotaReport, contains_ascii_ignore_case, format_reset_local_short};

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
