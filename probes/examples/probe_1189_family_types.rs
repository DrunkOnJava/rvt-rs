//! #1189: a family file's types and their parameters, read from its own
//! `FamilySymbol` records, beside the type table Revit wrote in its
//! `PartAtom` stream at save.
//!
//! Prints one JSON line per type record (`record`) and one per PartAtom type
//! (`partatom`), for `tools/re/family_types_vs_partatom.py`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_1189_family_types -- FAMILY.rfa

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{self, Options};
use rvt::research::native_element_parameters::read;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_1189_family_types FAMILY.rfa"))?;
    let mut file = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: BTreeSet::from(["FamilySymbol".to_string(), "Family".to_string()]),
        releases: native_document::NATIVE_RELEASES,
        ..Default::default()
    };
    let mut symbols: BTreeMap<u64, (Option<String>, Option<String>, String)> = BTreeMap::new();
    let mut families: Vec<(u64, Option<String>, String)> = Vec::new();
    native_document::extract(&mut file, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let root = &graph.objects[0];
        let field = |class: &str, name: &str| {
            graph
                .objects
                .iter()
                .find(|object| object.class_name == class)
                .and_then(|object| object.fields.get(name))
                .and_then(Fv::as_str)
                .map(str::to_string)
        };
        let id = record.identity.element_id;
        match root.class_name.as_str() {
            "FamilySymbol" => {
                let family = root
                    .fields
                    .get("m_familyId")
                    .map(|value| serde_json::to_string(value).unwrap_or_default());
                symbols.insert(
                    id,
                    (
                        field("SymbolInfo", "m_name"),
                        family,
                        root.class_name.clone(),
                    ),
                );
            }
            "Family" => families.push((id, field("Family", "m_name"), root.class_name.clone())),
            _ => {}
        }
        Ok(())
    })?;
    for (id, name, class) in &families {
        println!(
            "{}",
            json!({"kind": "family", "id": id, "name": name, "class": class})
        );
    }
    let ids: BTreeSet<u64> = symbols.keys().copied().collect();
    let parameters = read(&mut file, &ids)?;
    for (id, (name, family, _)) in &symbols {
        println!(
            "{}",
            json!({
                "kind": "record",
                "id": id,
                "name": name,
                "family": family,
                "parameters": parameters.elements.get(id),
            })
        );
    }
    if let Some(table) = rvt::research::native_family_types::read(&mut file)? {
        println!("{}", json!({"kind": "table", "family_id": table.family_id}));
        for family_type in &table.types {
            println!("{}", json!({"kind": "table_type", "type": family_type}));
        }
    }
    if let Ok(atom) = file.part_atom() {
        for family_type in atom.family_types()? {
            println!("{}", json!({"kind": "partatom", "type": family_type}));
        }
    }
    Ok(())
}
