mod cache;
mod parse;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

pub use cache::{
    deserialize_cache, load_catalog_from_cache, load_catalog_from_cache_as_live, serialize_cache,
};
use parse::{id_matches_bracket_token, normalize_token, split_display_candidate};
pub use parse::{is_valid_token_value, parse_help_choices, parse_models_tsv, strip_ansi_and_cr};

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
pub(super) const DEFAULT_HELP_EFFORTS: &[&str] = &["none", "low", "medium", "high", "xhigh", "max"];
pub(super) const DEFAULT_HELP_MODES: &[&str] = &["accept-edits", "auto", "plan"];

pub(super) fn strings_from_slice(slice: &[&str]) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::parse::strip_ansi_and_cr_cow;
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
