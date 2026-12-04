use std::fmt::Write;
use std::path::Path;

use super::{
    Catalog, CatalogSource, DEFAULT_HELP_EFFORTS, DEFAULT_HELP_MODES, RawModelEntry, build_catalog,
    is_valid_token_value, strings_from_slice,
};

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
