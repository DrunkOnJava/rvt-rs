//! RE-522: where a column stands in a wall, which of the two Revit cuts.
//!
//! FACT: a wall's native record names a column it is joined to in a step of its
//! own (`CutPairGStep` or `CleanPairGStep`, `m_otherId`), and the column's record
//! names the wall in one of its. Revit's export takes the volume the two share
//! from one of them.
//!
//! Prints, one JSON object per wall and per column that names one of the other
//! kind, its `id`, its `kind` (`wall`, `column` or `structural_column`) and those
//! `steps`, whole: the class and every field.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re522_wall_columns -- \
//!     MODEL.rvt > pairs.jsonl

use rvt::RevitFile;
use rvt::research::native_document;
use rvt::research::partition_element_records as records;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let mut kinds: BTreeMap<u64, &str> = BTreeMap::new();
    for (category, kind) in [
        (records::OST_WALLS, "wall"),
        (records::OST_COLUMNS, "column"),
        (records::OST_STRUCTURAL_COLUMNS, "structural_column"),
    ] {
        for record in records::scan_category_records(&mut rf, version, category, &declared)? {
            kinds.insert(u64::from(record.element_id), kind);
        }
    }
    let selected_ids: BTreeSet<u64> = kinds.keys().copied().collect();
    let mut steps: BTreeMap<u64, Vec<Value>> = BTreeMap::new();
    let options = native_document::Options {
        selected_ids,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        let own = kinds.get(&id).copied().unwrap_or_default();
        let mut found = Vec::new();
        for object in &graph.objects {
            if !matches!(
                object.class_name.as_str(),
                "CutPairGStep" | "CleanPairGStep"
            ) {
                continue;
            }
            let fields = object.fields.to_json();
            let other = other_id(fields.get("m_otherId"));
            let Some(kind) = other.and_then(|other| kinds.get(&other)) else {
                continue;
            };
            if (own == "wall") != (*kind == "wall") {
                found.push(json!({
                    "class": object.class_name,
                    "other": other,
                    "other_kind": kind,
                    "fields": fields,
                }));
            }
        }
        if !found.is_empty() {
            steps.insert(id, found);
        }
        Ok(())
    })?;
    for (id, steps) in &steps {
        println!("{}", json!({ "id": id, "kind": kinds[id], "steps": steps }));
    }
    eprintln!(
        "Revit {version}: {} walls and columns, {} name one of the other kind",
        kinds.len(),
        steps.len()
    );
    Ok(())
}

/// The ElementId of a reference: `{"m_id":{"m_id64":n}}`, or `{"m_id":{"m_id":n}}`
/// on Revit 2015 to 2023 (RE-280).
fn other_id(value: Option<&Value>) -> Option<u64> {
    let identifier = value?.get("m_id")?;
    identifier
        .get("m_id64")
        .or_else(|| identifier.get("m_id"))?
        .as_u64()
}
