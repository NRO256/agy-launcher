use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fmt::Write;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogSource {
    Live,
    Cache,
    Fallback,
}

impl CatalogSource {
    pub fn label_ja(self) -> &'static str {
        match self {
            Self::Live => "最新取得済み",
            Self::Cache => "キャッシュ使用中",
            Self::Fallback => "既定一覧を使用中",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawModelEntry {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffortOption {
    pub label: String,
    pub variant_model_id: Option<String>,
    pub effort_flag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelGroup {
    pub base_name: String,
    pub base_id: String,
    pub is_integrated_effort: bool,
    pub efforts: Vec<EffortOption>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub models: Vec<ModelGroup>,
    pub help_efforts: Vec<String>,
    pub help_modes: Vec<String>,
    pub updated_at_unix: u64,
    pub source: CatalogSource,
}

pub const CACHE_TTL_SECS: u64 = 12 * 60 * 60;

const KNOWN_EFFORT_ORDER: &[&str] = &["none", "minimal", "low", "medium", "high", "xhigh", "max"];
const DEFAULT_HELP_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const DEFAULT_HELP_MODES: &[&str] = &["accept-edits", "auto", "plan"];

fn strings_from_slice(slice: &[&str]) -> Vec<String> {
    slice.iter().map(|s| (*s).to_string()).collect()
}

impl Catalog {
    pub fn fallback() -> Self {
        let fallback_entries = [
            ("gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)"),
            ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
            ("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)"),
            ("gemini-4-hydrogen-xhigh", "Gemini 4 Hydrogen (XHigh)"),
            ("gemini-4-argon-low", "Gemini 4 Argon (Low)"),
            ("gemini-4-argon-medium", "Gemini 4 Argon (Medium)"),
            ("gemini-4-argon-high", "Gemini 4 Argon (High)"),
            ("gemini-pro-orchestrator-g1-pro", "Orchestrator (Argon)"),
            ("gemini-3.8-flash-low", "Gemini 3.8 Flash (Low)"),
            ("gemini-3.8-flash-medium", "Gemini 3.8 Flash (Medium)"),
            ("gemini-3.8-flash-high", "Gemini 3.8 Flash (High)"),
            ("claude-opus-5-5-low", "Claude Opus 5.5 (Low)"),
            ("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)"),
            ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
            ("claude-sonnet-5-5-low", "Claude Sonnet 5.5 (Low)"),
            ("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)"),
            ("claude-sonnet-5-5-high", "Claude Sonnet 5.5 (High)"),
            ("gpt-oss-120b-medium", "GPT-OSS 120B (Medium)"),
        ];
        let raw: Vec<RawModelEntry> = fallback_entries
            .iter()
            .map(|(id, name)| RawModelEntry {
                id: (*id).to_string(),
                display_name: (*name).to_string(),
            })
            .collect();
        build_catalog(
            &raw,
            strings_from_slice(DEFAULT_HELP_EFFORTS),
            strings_from_slice(DEFAULT_HELP_MODES),
            0,
            CatalogSource::Fallback,
        )
    }

    pub fn is_expired(&self, now_unix: u64) -> bool {
        if self.updated_at_unix == 0 {
            return true;
        }
        now_unix.saturating_sub(self.updated_at_unix) >= CACHE_TTL_SECS
    }
}

pub fn strip_ansi_and_cr(input: &str) -> String {
    strip_ansi_and_cr_cow(input).into_owned()
}

fn strip_ansi_and_cr_cow(input: &str) -> Cow<'_, str> {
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

fn normalize_token(s: &str) -> String {
    normalized_chars(s).collect()
}

/// 表示名末尾の `[Preview]` 等を残しつつ直前の `(<Effort>)` 候補を抽出する。
fn split_display_candidate(display: &str) -> Option<(String, String)> {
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

fn id_matches_bracket_token(id: &str, norm_bracket: &str) -> bool {
    if norm_bracket.is_empty() {
        return false;
    }
    id.rmatch_indices('-')
        .take(3)
        .any(|(dash_idx, _)| slice_matches_normalized(&id[dash_idx + 1..], norm_bracket))
}

fn effort_sort_rank(norm_label: &str) -> usize {
    KNOWN_EFFORT_ORDER
        .iter()
        .position(|k| *k == norm_label)
        .unwrap_or(KNOWN_EFFORT_ORDER.len())
}

fn build_non_integrated_efforts(help_efforts: &[String]) -> Vec<EffortOption> {
    let mut efforts = Vec::with_capacity(help_efforts.len() + 1);
    efforts.push(EffortOption {
        label: "既定（指定なし）".to_string(),
        variant_model_id: None,
        effort_flag: None,
    });
    for he in help_efforts {
        efforts.push(EffortOption {
            label: format_effort_label(he),
            variant_model_id: None,
            effort_flag: Some(he.clone()),
        });
    }
    efforts
}

pub fn build_catalog(
    entries: &[RawModelEntry],
    help_efforts: Vec<String>,
    help_modes: Vec<String>,
    updated_at_unix: u64,
    source: CatalogSource,
) -> Catalog {
    let mut known_effort_norms: Vec<String> = KNOWN_EFFORT_ORDER
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    for e in &help_efforts {
        let n = normalize_token(e);
        if !n.is_empty() && !known_effort_norms.contains(&n) {
            known_effort_norms.push(n);
        }
    }

    struct Candidate<'a> {
        entry: &'a RawModelEntry,
        parsed: Option<(String, String, String)>, // (base_name, effort_label, norm_effort)
    }

    let mut candidates = Vec::with_capacity(entries.len());
    let mut base_counts: HashMap<String, usize> = HashMap::new();

    for entry in entries {
        let parsed = split_display_candidate(&entry.display_name).and_then(|(base_name, label)| {
            let norm = normalize_token(&label);
            if id_matches_bracket_token(&entry.id, &norm) {
                *base_counts.entry(base_name.clone()).or_insert(0) += 1;
                Some((base_name, label, norm))
            } else {
                None
            }
        });
        candidates.push(Candidate { entry, parsed });
    }

    let mut models: Vec<ModelGroup> = Vec::new();
    let mut group_indices: HashMap<String, usize> = HashMap::new();

    for cand in candidates {
        let split_as_variant = cand.parsed.as_ref().is_some_and(|(base_name, _, norm)| {
            base_counts.get(base_name).copied().unwrap_or(0) >= 2
                || known_effort_norms.contains(norm)
        });

        if split_as_variant && let Some((base_name, label, _)) = cand.parsed {
            let grp_idx = match group_indices.entry(base_name) {
                Entry::Occupied(o) => *o.get(),
                Entry::Vacant(v) => {
                    let idx = models.len();
                    models.push(ModelGroup {
                        base_name: v.key().clone(),
                        base_id: cand.entry.id.clone(),
                        is_integrated_effort: true,
                        efforts: Vec::new(),
                    });
                    v.insert(idx);
                    idx
                }
            };
            let grp = &mut models[grp_idx];
            if !grp.efforts.iter().any(|e| e.label == label) {
                grp.efforts.push(EffortOption {
                    label,
                    variant_model_id: Some(cand.entry.id.clone()),
                    effort_flag: None,
                });
            }
        } else if let Entry::Vacant(v) = group_indices.entry(cand.entry.display_name.clone()) {
            let idx = models.len();
            models.push(ModelGroup {
                base_name: cand.entry.display_name.clone(),
                base_id: cand.entry.id.clone(),
                is_integrated_effort: false,
                efforts: build_non_integrated_efforts(&help_efforts),
            });
            v.insert(idx);
        }
    }

    for grp in &mut models {
        if grp.is_integrated_effort {
            grp.efforts
                .sort_by_key(|e| effort_sort_rank(&normalize_token(&e.label)));
        }
    }

    if models.is_empty() && source != CatalogSource::Fallback {
        return Catalog::fallback();
    }

    Catalog {
        models,
        help_efforts,
        help_modes,
        updated_at_unix,
        source,
    }
}

fn format_effort_label(token: &str) -> String {
    match token.to_ascii_lowercase().as_str() {
        "low" => "Low".to_string(),
        "medium" => "Medium".to_string(),
        "high" => "High".to_string(),
        "xhigh" => "XHigh".to_string(),
        "max" => "Max".to_string(),
        "minimal" => "Minimal".to_string(),
        "none" => "None".to_string(),
        _ => token.to_string(),
    }
}

fn escape_cache_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_cache_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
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

pub fn serialize_cache(
    entries: &[RawModelEntry],
    help_efforts: &[String],
    help_modes: &[String],
    updated_at_unix: u64,
) -> String {
    let mut out = String::with_capacity(128 + entries.len() * 64);
    let _ = writeln!(out, "updated_at={updated_at_unix}");
    let _ = writeln!(out, "efforts={}", help_efforts.join(","));
    let _ = writeln!(out, "modes={}", help_modes.join(","));
    for e in entries {
        out.push_str("model\t");
        out.push_str(&escape_cache_field(&e.id));
        out.push('\t');
        out.push_str(&escape_cache_field(&e.display_name));
        out.push('\n');
    }
    out
}

pub fn deserialize_cache(content: &str) -> Option<Catalog> {
    let mut updated_at_unix = 0u64;
    let mut help_efforts: Vec<String> = Vec::new();
    let mut help_modes: Vec<String> = Vec::new();
    let mut entries: Vec<RawModelEntry> = Vec::new();

    for line in content.lines() {
        let trimmed = line.trim_end_matches('\r');
        if let Some(val) = trimmed.strip_prefix("updated_at=") {
            updated_at_unix = val.trim().parse::<u64>().unwrap_or(0);
        } else if let Some(val) = trimmed.strip_prefix("efforts=") {
            help_efforts = val
                .split(',')
                .map(str::trim)
                .filter(|s| is_valid_token_value(s))
                .map(str::to_string)
                .collect();
        } else if let Some(val) = trimmed.strip_prefix("modes=") {
            help_modes = val
                .split(',')
                .map(str::trim)
                .filter(|s| is_valid_token_value(s))
                .map(str::to_string)
                .collect();
        } else if let Some(rest) = trimmed.strip_prefix("model\t")
            && let Some((id_raw, disp_raw)) = rest.split_once('\t')
        {
            let id = unescape_cache_field(id_raw);
            let display_name = unescape_cache_field(disp_raw);
            if is_valid_token_value(&id) && !display_name.is_empty() {
                entries.push(RawModelEntry { id, display_name });
            }
        }
    }

    if entries.is_empty() {
        return None;
    }

    if help_efforts.is_empty() {
        help_efforts = strings_from_slice(DEFAULT_HELP_EFFORTS);
    }
    if help_modes.is_empty() {
        help_modes = strings_from_slice(DEFAULT_HELP_MODES);
    }

    Some(build_catalog(
        &entries,
        help_efforts,
        help_modes,
        updated_at_unix,
        CatalogSource::Cache,
    ))
}

pub fn load_catalog_from_cache(cache_path: &Path) -> Catalog {
    match crate::config::read_file_no_reparse_capped(cache_path, 2 * 1024 * 1024) {
        Some(content) => deserialize_cache(&content).unwrap_or_else(Catalog::fallback),
        None => Catalog::fallback(),
    }
}

pub fn load_catalog_from_cache_as_live(cache_path: &Path) -> Catalog {
    let mut catalog = load_catalog_from_cache(cache_path);
    if catalog.source == CatalogSource::Cache {
        catalog.source = CatalogSource::Live;
    }
    catalog
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_models_tsv_and_ansi_strip() {
        let sample = "\x1b[36mFetching available models...\x1b[0m\r\n\
                      gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)\r\n\
                      gemini-4-hydrogen-xhigh\tGemini 4 Hydrogen (XHigh)\r\n\
                      gemini-pro-orchestrator-g1-pro\tOrchestrator (Argon)\r\n\
                      --bad-id\tShould Skip\r\n\
                      invalid line without tab\r\n";

        let entries = parse_models_tsv(sample);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].id, "gemini-4-hydrogen-high");
        assert_eq!(entries[1].id, "gemini-4-hydrogen-xhigh");
        assert_eq!(entries[2].display_name, "Orchestrator (Argon)");
    }

    #[test]
    fn test_parse_help_choices() {
        let help = "  --effort   Reasoning effort (low|medium|high|xhigh|max|ultra) (default medium)\n\
                    --mode     Execution mode (accept-edits, auto, plan) (default auto)\n";
        let (efforts, modes) = parse_help_choices(help);
        assert_eq!(
            efforts,
            vec!["low", "medium", "high", "xhigh", "max", "ultra"]
        );
        assert_eq!(modes, vec!["accept-edits", "auto", "plan"]);

        let help_single = "  --mode     Execution mode (plan) (default plan)\n";
        let (_, single_modes) = parse_help_choices(help_single);
        assert_eq!(single_modes, vec!["plan"]);
    }

    #[test]
    fn test_build_catalog_groups_and_no_false_split() {
        let raw = vec![
            RawModelEntry {
                id: "gemini-4-hydrogen-high".to_string(),
                display_name: "Gemini 4 Hydrogen (High)".to_string(),
            },
            RawModelEntry {
                id: "gemini-4-hydrogen-low".to_string(),
                display_name: "Gemini 4 Hydrogen (Low)".to_string(),
            },
            RawModelEntry {
                id: "gemini-4-hydrogen-extra-high".to_string(),
                display_name: "Gemini 4 Hydrogen (Extra High)".to_string(),
            },
            RawModelEntry {
                id: "gemini-pro-orchestrator-g1-pro".to_string(),
                display_name: "Orchestrator (Argon)".to_string(),
            },
            RawModelEntry {
                id: "model-pro".to_string(),
                display_name: "Model (Pro)".to_string(),
            },
            RawModelEntry {
                id: "gemini-5-nova-ultra".to_string(),
                display_name: "Gemini 5 Nova (Ultra) [Preview]".to_string(),
            },
        ];

        let catalog = build_catalog(
            &raw,
            vec!["low".to_string(), "high".to_string(), "ultra".to_string()],
            vec!["plan".to_string()],
            1_700_000_000,
            CatalogSource::Live,
        );

        assert_eq!(catalog.models.len(), 4);

        let hydro = &catalog.models[0];
        assert_eq!(hydro.base_name, "Gemini 4 Hydrogen");
        assert!(hydro.is_integrated_effort);
        assert_eq!(hydro.efforts[0].label, "Low");
        assert_eq!(hydro.efforts[1].label, "High");
        assert_eq!(hydro.efforts[2].label, "Extra High");
        assert_eq!(
            hydro.efforts[2].variant_model_id.as_deref(),
            Some("gemini-4-hydrogen-extra-high")
        );
        assert_eq!(hydro.efforts[2].effort_flag, None);

        let orch = &catalog.models[1];
        assert_eq!(orch.base_name, "Orchestrator (Argon)");
        assert!(!orch.is_integrated_effort);
        assert_eq!(orch.efforts[0].label, "既定（指定なし）");
        assert_eq!(orch.efforts[0].effort_flag, None);

        let model_pro = &catalog.models[2];
        assert_eq!(model_pro.base_name, "Model (Pro)");
        assert!(!model_pro.is_integrated_effort);

        let nova = &catalog.models[3];
        assert_eq!(nova.base_name, "Gemini 5 Nova [Preview]");
        assert!(nova.is_integrated_effort);
        assert_eq!(nova.efforts[0].label, "Ultra");
    }

    #[test]
    fn test_cache_roundtrip() {
        let entries = vec![
            RawModelEntry {
                id: "gemini-4-hydrogen-high".to_string(),
                display_name: "Gemini 4 Hydrogen (High)".to_string(),
            },
            RawModelEntry {
                id: "special\\model".to_string(),
                display_name: "Special\tModel".to_string(),
            },
        ];
        let text = serialize_cache(
            &entries,
            &["low".to_string(), "high".to_string()],
            &["plan".to_string()],
            123456,
        );
        let loaded = deserialize_cache(&text).expect("valid cache");
        assert_eq!(loaded.updated_at_unix, 123456);
        assert_eq!(loaded.source, CatalogSource::Cache);
        assert_eq!(loaded.models.len(), 2);
        assert_eq!(loaded.models[1].base_name, "Special\tModel");
    }

    #[test]
    fn test_strip_ansi_zero_copy_and_id_bracket_boundaries() {
        assert!(matches!(
            strip_ansi_and_cr_cow("plain-text\nline2"),
            Cow::Borrowed("plain-text\nline2")
        ));
        assert!(matches!(
            strip_ansi_and_cr_cow("line1\r\n\x1b[31mred\x1b[0m"),
            Cow::Owned(ref s) if s == "line1\nred"
        ));

        assert!(id_matches_bracket_token("model-pro", "pro"));
        assert!(id_matches_bracket_token("-pro", "pro"));
        assert!(id_matches_bracket_token("a--b", "b"));
        assert!(id_matches_bracket_token("g-4-extra-high", "extrahigh"));
        assert!(!id_matches_bracket_token("pro", "pro"));
        assert!(!id_matches_bracket_token("a-b-c-d", "abcd"));
        assert!(!id_matches_bracket_token("model-pro", ""));
    }
}
