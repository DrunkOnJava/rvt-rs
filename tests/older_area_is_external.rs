//! Revit 2015–2023 saves write `Pset_SpaceCommon.IsExternal` for areas too
//! (#1158).
//!
//! Autodesk's `rac_advanced` has 116 exported `IfcSpace`s: 91 rooms and 25
//! areas. The 91 rooms have `Pset_SpaceCommon.IsExternal` on the 2019 and 2022
//! saves, as on 2024. Before the older-schema attach steps included areas,
//! the 25 areas had no such property. On the 2024 save the same 25 areas all
//! have `IsExternal = false`; the two older exports must have the same map
//! from space GlobalId to value as 2024.
//!
//! Runs against `RVT_OLD_AREA_CORPUS_DIR`: the advanced sample projects named
//! below. Skips when unset or absent.

use rvt::RevitFile;
use rvt::ifc::{RvtDocExporter, write_step};
use std::collections::BTreeMap;
use std::path::PathBuf;

fn entities(step: &str) -> BTreeMap<u64, (String, String)> {
    let mut out = BTreeMap::new();
    for line in step.lines() {
        let Some(rest) = line.strip_prefix('#') else {
            continue;
        };
        let Some((id, body)) = rest.split_once('=') else {
            continue;
        };
        let Some((entity, args)) = body.split_once('(') else {
            continue;
        };
        let args = args.trim_end().trim_end_matches(';');
        let args = args.strip_suffix(')').unwrap_or(args);
        if let Ok(id) = id.trim().parse() {
            out.insert(id, (entity.trim().to_string(), args.to_string()));
        }
    }
    out
}

fn split_args(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let (mut quoted, mut depth) = (false, 0usize);
    for c in args.chars() {
        match c {
            '\'' => {
                quoted = !quoted;
                current.push(c);
            }
            '(' if !quoted => {
                depth += 1;
                current.push(c);
            }
            ')' if !quoted => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if !quoted && depth == 0 => out.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    out.push(current);
    out
}

fn reference(field: &str) -> Option<u64> {
    field.trim().strip_prefix('#')?.parse().ok()
}

fn list(field: &str) -> Vec<u64> {
    split_args(field.trim().trim_start_matches('(').trim_end_matches(')'))
        .iter()
        .filter_map(|field| reference(field))
        .collect()
}

fn unquote(raw: &str) -> String {
    raw.trim().trim_matches('\'').to_string()
}

/// `IfcSpace.GlobalId -> Pset_SpaceCommon.IsExternal` for every space that
/// has the property.
fn space_external(step: &str) -> BTreeMap<String, bool> {
    let ents = entities(step);
    let mut sets = BTreeMap::new();
    for (id, (entity, args)) in &ents {
        if entity != "IFCPROPERTYSET" {
            continue;
        }
        let set = split_args(args);
        if set.get(2).map(|name| unquote(name)) != Some("Pset_SpaceCommon".into()) {
            continue;
        }
        for property in list(set.get(4).map(String::as_str).unwrap_or("")) {
            let Some((entity, args)) = ents.get(&property) else {
                continue;
            };
            if entity != "IFCPROPERTYSINGLEVALUE" {
                continue;
            }
            let values = split_args(args);
            if values.first().map(|name| unquote(name)) != Some("IsExternal".into()) {
                continue;
            }
            let value = values.get(2).map(String::as_str).unwrap_or("");
            let value = if value.contains(".F.") {
                false
            } else if value.contains(".T.") {
                true
            } else {
                continue;
            };
            sets.insert(*id, value);
        }
    }
    let mut out = BTreeMap::new();
    for (entity, args) in ents.values() {
        if entity != "IFCRELDEFINESBYPROPERTIES" {
            continue;
        }
        let fields = split_args(args);
        let Some(value) = fields
            .get(5)
            .and_then(|field| reference(field))
            .and_then(|id| sets.get(&id))
        else {
            continue;
        };
        for object in list(fields.get(4).map(String::as_str).unwrap_or("")) {
            let Some((entity, args)) = ents.get(&object) else {
                continue;
            };
            if entity != "IFCSPACE" {
                continue;
            }
            let fields = split_args(args);
            if let Some(guid) = fields.first().map(|field| unquote(field)) {
                if !guid.is_empty() && guid != "$" {
                    out.insert(guid, *value);
                }
            }
        }
    }
    out
}

#[test]
fn older_saves_give_areas_space_common_is_external() {
    let Some(dir) = std::env::var_os("RVT_OLD_AREA_CORPUS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_OLD_AREA_CORPUS_DIR is not set");
        return;
    };
    let names = [
        ("2019", "2019-rac_advanced_sample_project.rvt"),
        ("2022", "2022-racadvancedsampleproject.rvt"),
        ("2024", "2024-racadvancedsampleproject.rvt"),
    ];
    let mut maps = BTreeMap::new();
    for (year, name) in names {
        let path = dir.join(name);
        if !path.exists() {
            eprintln!("skipping {year}: {} is absent", path.display());
            return;
        }
        let mut rf = RevitFile::open(&path).expect("open");
        let result = RvtDocExporter
            .export_with_diagnostics(&mut rf)
            .expect("export");
        let values = space_external(&write_step(&result.model));
        assert_eq!(
            values.len(),
            116,
            "{year}: all 116 rooms and areas have Pset_SpaceCommon.IsExternal"
        );
        assert!(
            values.values().all(|&value| !value),
            "{year}: the 91 rooms and 25 areas of rac_advanced are not external"
        );
        maps.insert(year, values);
    }
    assert_eq!(
        maps["2019"], maps["2024"],
        "2019 and 2024 IsExternal maps differ"
    );
    assert_eq!(
        maps["2022"], maps["2024"],
        "2022 and 2024 IsExternal maps differ"
    );
}
