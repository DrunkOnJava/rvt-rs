//! Partition UTF-16LE display-name candidates (RE-15, #86).
//!
//! Adapted from the RE-15 geometry-probes branch (`cursor/re15-geometry-probes-44c9`,
//! PR #117). Pure string heuristics over
//! [`crate::object_graph::string_records_from_partitions`] — no ElementId
//! binding yet. Callers that need storey names should further filter with
//! [`is_building_storey_name`] before attaching labels to elevations.

use std::collections::{BTreeSet, HashSet};

/// Coarse buckets for partition display-name candidates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NameBucket {
    MaterialLike,
    LevelLike,
    SpaceLike,
}

/// True when `s` looks like a human-facing display name rather than a
/// Forge URI, Uniformat/OmniClass code, or asset path.
pub fn is_display_name(s: &str) -> bool {
    let t = s.trim();
    if t.len() < 2 || t.len() > 80 {
        return false;
    }
    if t.starts_with("autodesk.")
        || t.starts_with("http://")
        || t.starts_with("https://")
        || t.contains("://")
        || t.starts_with("Uniformat")
        || t.starts_with("OmniClass")
    {
        return false;
    }
    if t.bytes().filter(u8::is_ascii_hexdigit).count() >= 32 {
        return false;
    }
    if !t.chars().any(|c| c.is_alphabetic()) {
        return false;
    }
    if t.chars()
        .all(|c| c.is_ascii_digit() || " .-_/\\'\"".contains(c))
    {
        return false;
    }
    true
}

/// Classify a single string into a name bucket, or `None` when it is
/// not a usable display-name candidate.
pub fn classify_name(s: &str) -> Option<NameBucket> {
    if !is_display_name(s) {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if lower.contains("concrete")
        || lower.contains("gypsum")
        || lower.contains("glass")
        || lower.contains("steel")
        || lower.contains("aluminum")
        || lower.contains("aluminium")
        || lower.contains("brick")
        || lower.contains("insulation")
        || lower.contains("hardwood")
        || lower.contains("masonry")
        || (lower.contains("wood") && !lower.contains("hardwoodschema"))
    {
        if lower.contains("mats/") || lower.contains("mats\\") || lower.ends_with(".xml") {
            return None;
        }
        return Some(NameBucket::MaterialLike);
    }
    if lower.starts_with("level ")
        || lower == "level 1"
        || lower == "ground floor"
        || lower == "roof"
        || lower.contains("first floor")
        || lower.contains("second floor")
    {
        return Some(NameBucket::LevelLike);
    }
    if (lower.contains("conference")
        || lower.contains("corridor")
        || lower.contains("lobby")
        || lower.contains("office")
        || lower.contains("classroom")
        || lower.starts_with("space "))
        && s.len() <= 48
    {
        return Some(NameBucket::SpaceLike);
    }
    None
}

/// Collect unique `(bucket, name)` pairs from an iterator of strings.
pub fn collect_name_candidates<'a, I>(strings: I) -> BTreeSet<(NameBucket, String)>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut out = BTreeSet::new();
    // A model holds the same strings many times over, and each is looked at once.
    let mut seen = HashSet::new();
    for s in strings {
        if !seen.insert(s) {
            continue;
        }
        if let Some(bucket) = classify_name(s) {
            out.insert((bucket, s.trim().to_string()));
        }
    }
    out
}

/// Stricter filter for names that can label an `IfcBuildingStorey`.
///
/// Drops view/family noise that the broad [`NameBucket::LevelLike`]
/// bucket still admits (e.g. `"Level Head - Upgrade"`, layout views).
pub fn is_building_storey_name(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    if lower.contains("head")
        || lower.contains("layout")
        || lower.contains("upgrade")
        || lower.contains("view")
        || lower.contains("plan")
    {
        return false;
    }
    if matches!(
        lower.as_str(),
        "ground floor" | "groundfloor" | "roof" | "mezzanine" | "basement" | "podium"
    ) {
        return true;
    }
    if lower == "first floor" || lower == "second floor" || lower == "third floor" {
        return true;
    }
    if let Some(rest) = lower.strip_prefix("level ") {
        // Accept pure "Level N" only — not "Level 3 - Wall Layouts 1".
        return !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_digit() || c.is_whitespace());
    }
    false
}

/// Level-like partition strings filtered to building-storey labels.
pub fn building_storey_name_candidates<'a, I>(strings: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut names: Vec<String> = collect_name_candidates(strings)
        .into_iter()
        .filter(|(bucket, name)| *bucket == NameBucket::LevelLike && is_building_storey_name(name))
        .map(|(_, name)| name)
        .collect();
    names.sort();
    names.dedup();
    names
}
