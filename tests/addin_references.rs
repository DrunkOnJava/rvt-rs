//! RE-594: every ElementId that an add-in stored on an element (extensible storage) is read as
//! Revit's API gives it.
//!
//! @WallanceLee ran this project's oracle in Revit 2019 and 2020 (#2498,
//! `research/es-remap/golden`). Beside a file is a `truth-*.json` with what the API reads back
//! from it: an id in a field, in a list, as the key and as the value of a map, and in an entity
//! within the entity. After a change some of them name another element, or none.

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// What an element's entities hold, by its place in them as the truth spells it.
type Stored = BTreeMap<String, Value>;

fn runs() -> Vec<PathBuf> {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("research/es-remap/golden");
    let mut runs: Vec<PathBuf> = std::fs::read_dir(golden)
        .expect("the runs")
        .map(|entry| entry.expect("a run").path())
        .filter(|path| path.is_dir())
        .collect();
    runs.sort();
    runs
}

/// The text of `value` where it's one, else the ElementId in it, or null where that's none (-1).
fn value_of(value: &Value) -> Value {
    let mut at = value;
    while let Some(inner) = at.get("m_id64").or_else(|| at.get("m_id")) {
        at = inner;
    }
    if at.as_i64() == Some(-1) {
        Value::Null
    } else {
        at.clone()
    }
}

/// What the API read back, by element: the references of each that has any.
fn truth(path: &Path) -> BTreeMap<u64, Stored> {
    let text = std::fs::read_to_string(path).expect("read the truth");
    let truth: Value = serde_json::from_str(&text).expect("the truth is JSON");
    let mut out: BTreeMap<u64, Stored> = BTreeMap::new();
    for element in truth["elements"].as_array().expect("elements") {
        let id = element["element_id"].as_u64().expect("an ElementId");
        for reference in element["references"].as_array().expect("references") {
            let mut place = String::new();
            for part in reference["path"].as_array().expect("a path") {
                match part["kind"].as_str() {
                    Some("field") => {
                        if !place.is_empty() {
                            place.push('.');
                        }
                        place.push_str(part["name"].as_str().expect("a field's name"));
                    }
                    Some("index") => place.push_str(&format!("[{}]", part["index"])),
                    _ => place.push_str(&format!("[{}]", part["key"].as_str().expect("a key"))),
                }
            }
            // The one field that holds no id is a text, kept beside them as a control.
            let value = reference.get("note").unwrap_or(&reference["value"]);
            out.entry(id).or_default().insert(place, value.clone());
        }
    }
    out
}

/// What rvt-rs reads of the same elements.
fn read(path: &Path, ids: BTreeSet<u64>) -> BTreeMap<u64, Stored> {
    let mut rf = RevitFile::open(path).expect("open");
    let options = Options {
        selected_ids: ids,
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut out: BTreeMap<u64, Stored> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        let stored = out.entry(record.identity.element_id).or_default();
        for object in record.graph.iter().flat_map(|graph| &graph.objects) {
            if object.class_name != "ExtensibleStorageEntity" {
                continue;
            }
            let entity = object.fields.to_json();
            let within = match entity["schema_name"].as_str() {
                Some("RvtOracleSAll") => "",
                Some("RvtOracleSChild") => "F_child.",
                _ => continue,
            };
            for field in entity["fields"].as_array().expect("fields") {
                let name = field["name"].as_str().expect("a field's name");
                let value = &field["raw_value"];
                if name == "F_child" {
                    continue;
                }
                let Some(items) = value.as_array() else {
                    stored.insert(format!("{within}{name}"), value_of(value));
                    continue;
                };
                for (index, item) in items.iter().enumerate() {
                    let (key, value) = match (item.get("first"), item.get("second")) {
                        // Where the ids are a map's keys, the number each has says which is which.
                        (Some(id), Some(marker)) if id.is_object() => {
                            (format!("marker:{marker}"), id)
                        }
                        (Some(key), Some(id)) => (key.as_str().expect("a key").to_string(), id),
                        _ => (index.to_string(), item),
                    };
                    stored.insert(format!("{within}{name}[{key}]"), value_of(value));
                }
            }
        }
        Ok(())
    })
    .expect("read the records");
    out
}

#[test]
fn every_id_an_add_in_stored_is_the_one_revits_api_reads() {
    let (mut files, mut references) = (0, 0);
    for run in runs() {
        for entry in std::fs::read_dir(&run).expect("the run's files") {
            let path = entry.expect("a file").path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            let Some(label) = name
                .strip_prefix("truth-")
                .and_then(|name| name.strip_suffix(".json"))
            else {
                continue;
            };
            let file = if label == "seed" {
                "seed-ES-remap-00.rvt".to_string()
            } else {
                format!("{label}.rvt")
            };
            let revit = truth(&path);
            let ours = read(&run.join(&file), revit.keys().copied().collect());
            assert_eq!(ours, revit, "{} {file}", run.display());
            files += 1;
            references += revit.values().map(BTreeMap::len).sum::<usize>();
        }
    }
    assert_eq!((files, references), (22, 384));
}
