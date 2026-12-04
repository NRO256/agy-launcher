use std::borrow::Cow;

use super::{DEFAULT_HELP_EFFORTS, DEFAULT_HELP_MODES, RawModelEntry, strings_from_slice};

pub fn strip_ansi_and_cr(input: &str) -> String {
    strip_ansi_and_cr_cow(input).into_owned()
}

pub(super) fn strip_ansi_and_cr_cow(input: &str) -> Cow<'_, str> {
    if !input.contains(['\x1b', '\r']) {
        return Cow::Borrowed(input);
    }
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for nc in chars.by_ref() {
                    if nc.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

pub fn is_valid_token_value(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('-')
        && !value.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub fn parse_models_tsv(raw_output: &str) -> Vec<RawModelEntry> {
    let cleaned = strip_ansi_and_cr_cow(raw_output);
    let mut entries = Vec::new();
    for line in cleaned.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((id_part, display_part)) = trimmed.split_once('\t') else {
            continue;
        };
        let id = id_part.trim();
        let display = display_part.trim();
        if !is_valid_token_value(id) || display.is_empty() {
            continue;
        }
        entries.push(RawModelEntry {
            id: id.to_string(),
            display_name: display.to_string(),
        });
    }
    entries
}

fn collect_unique_choices(line: &str, out: &mut Vec<String>) {
    let Some(inner) = extract_choices_parens(line) else {
        return;
    };
    for item in inner.split(['|', ',']) {
        let token = item.trim();
        if is_valid_token_value(token) && !out.iter().any(|existing| existing == token) {
            out.push(token.to_string());
        }
    }
}

pub fn parse_help_choices(help_output: &str) -> (Vec<String>, Vec<String>) {
    let cleaned = strip_ansi_and_cr_cow(help_output);
    let mut efforts = Vec::new();
    let mut modes = Vec::new();

    for line in cleaned.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("--effort") {
            collect_unique_choices(trimmed, &mut efforts);
        } else if trimmed.starts_with("--mode") {
            collect_unique_choices(trimmed, &mut modes);
        }
    }

    if efforts.is_empty() {
        efforts = strings_from_slice(DEFAULT_HELP_EFFORTS);
    }
    if modes.is_empty() {
        modes = strings_from_slice(DEFAULT_HELP_MODES);
    }
    (efforts, modes)
}

fn is_default_annotation(inner: &str) -> bool {
    let t = inner.trim();
    t.eq_ignore_ascii_case("default")
        || t.get(..8).is_some_and(|p| {
            p.eq_ignore_ascii_case("default ") || p.eq_ignore_ascii_case("default:")
        })
}

fn extract_choices_parens(s: &str) -> Option<&str> {
    let mut end = s.len();
    let mut fallback: Option<&str> = None;
    while let Some(close) = s[..end].rfind(')') {
        let Some(open) = s[..close].rfind('(') else {
            break;
        };
        let inner = &s[open + 1..close];
        if !is_default_annotation(inner) {
            if inner.contains('|') || inner.contains(',') {
                return Some(inner);
            }
            if fallback.is_none() {
                fallback = Some(inner);
            }
        }
        end = open;
    }
    fallback
}

fn normalized_chars(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
}

pub(super) fn normalize_token(s: &str) -> String {
    normalized_chars(s).collect()
}

/// 表示名末尾の `[Preview]` 等を残しつつ直前の `(<Effort>)` 候補を抽出する。
pub(super) fn split_display_candidate(display: &str) -> Option<(String, String)> {
    let mut work = display.trim();
    let mut suffix_tags: Vec<&str> = Vec::new();
    while work.ends_with(']') {
        if let Some(open_sq) = work.rfind('[') {
            suffix_tags.push(work[open_sq..].trim());
            work = work[..open_sq].trim_end();
        } else {
            break;
        }
    }

    let close_paren = work.rfind(')')?;
    if close_paren + 1 != work.len() {
        return None;
    }
    let open_paren = work[..close_paren].rfind('(')?;
    let effort_label = work[open_paren + 1..close_paren].trim();
    let base_prefix = work[..open_paren].trim_end();
    if effort_label.is_empty() || base_prefix.is_empty() {
        return None;
    }

    let base_name = if suffix_tags.is_empty() {
        base_prefix.to_string()
    } else {
        let extra_len: usize = suffix_tags.iter().map(|t| t.len() + 1).sum();
        let mut out = String::with_capacity(base_prefix.len() + extra_len);
        out.push_str(base_prefix);
        for tag in suffix_tags.iter().rev() {
            out.push(' ');
            out.push_str(tag);
        }
        out
    };
    Some((base_name, effort_label.to_string()))
}

fn slice_matches_normalized(slice: &str, norm_target: &str) -> bool {
    normalized_chars(slice).eq(norm_target.chars())
}

pub(super) fn id_matches_bracket_token(id: &str, norm_bracket: &str) -> bool {
    if norm_bracket.is_empty() {
        return false;
    }
    id.rmatch_indices('-')
        .take(3)
        .any(|(dash_idx, _)| slice_matches_normalized(&id[dash_idx + 1..], norm_bracket))
}
