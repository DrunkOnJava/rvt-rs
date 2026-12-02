//! #2186: where a ramp's material is held, which Revit's export associates
//! with the ramp's flight.
//!
//! FACT under test: on Snowdon Towers Architectural, Revit's export associates
//! `Oak Flooring` with the flight of the ramp 1501264 (`Ramp (Wood)`) and
//! `<Unnamed>` with that of 832422 (`Ramp 1`), and nothing with either ramp.
//! Neither ramp's record holds an ElementId parameter (its
//! `m_pParamValueSetElementId` is null), so the material is a parameter of the
//! ramp's type, the record its `m_rampAttrId` names (9955 and 1565036 there).
//!
//! Output:
//!   ramp <id> type <m_rampAttrId>
//!   type <id> record <class> objects <class=count ...>
//!   type <id> field <object class> <name> <value as JSON, cut at 400 characters>
//!   type <id> elemid <paramId> <value>        one per ParamValueSetElementId entry
//!   target <id> record <class> name=<SymbolInfo m_name, or the first string field named m_name>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2186_ramp_type_material -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};

fn id_of(value: &Fv) -> Option<i64> {
    value.get("m_id")?.get("m_id64")?.as_i64()
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;

    let mut types: BTreeSet<u64> = BTreeSet::new();
    extract_graphs(
        &mut rf,
        &Options {
            selected_classes: BTreeSet::from(["Ramp".to_string()]),
            ..Options::default()
        },
        |record| {
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            for object in graph.objects.iter().filter(|o| o.class_name == "Ramp") {
                if let Some(attr) = object.fields.get("m_rampAttrId").and_then(id_of) {
                    println!("ramp {} type {attr}", record.identity.element_id);
                    if let Ok(attr) = u64::try_from(attr) {
                        types.insert(attr);
                    }
                }
            }
            Ok(())
        },
    )?;

    let mut targets: BTreeSet<u64> = BTreeSet::new();
    extract_graphs(
        &mut rf,
        &Options {
            selected_ids: types.clone(),
            ..Options::default()
        },
        |record| {
            let id = record.identity.element_id;
            if !types.contains(&id) {
                return Ok(());
            }
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
            for object in &graph.objects {
                *classes.entry(object.class_name.as_str()).or_default() += 1;
            }
            let census: Vec<String> = classes.iter().map(|(n, c)| format!("{n}={c}")).collect();
            let class = record.class_name.clone().unwrap_or_default();
            println!("type {id} record {class} objects {}", census.join(" "));
            for object in &graph.objects {
                let Some(fields) = object.fields.as_object() else {
                    continue;
                };
                for (name, value) in fields {
                    let cut: String = value.to_string().chars().take(400).collect();
                    println!("type {id} field {} {name} {cut}", object.class_name);
                }
                if object.class_name != "ParamValueSetElementId" {
                    continue;
                }
                let Some(entries) = fields.get("m_paramSet").and_then(|v| v.as_array()) else {
                    continue;
                };
                for entry in entries {
                    let (Some(param), Some(value)) = (
                        entry.get("m_paramId").and_then(id_of),
                        entry.get("m_value").and_then(id_of),
                    ) else {
                        continue;
                    };
                    println!("type {id} elemid {param} {value}");
                    if let Ok(value) = u64::try_from(value) {
                        targets.insert(value);
                    }
                }
            }
            Ok(())
        },
    )?;

    extract_graphs(
        &mut rf,
        &Options {
            selected_ids: targets.clone(),
            ..Options::default()
        },
        |record| {
            let id = record.identity.element_id;
            if !targets.contains(&id) {
                return Ok(());
            }
            let class = record.class_name.clone().unwrap_or_default();
            let name = record
                .graph
                .as_ref()
                .and_then(|graph| {
                    graph
                        .objects
                        .iter()
                        .find_map(|o| o.fields.get("m_name").and_then(|v| v.as_str()))
                })
                .unwrap_or("-");
            println!("target {id} record {class} name={name}");
            Ok(())
        },
    )?;
    Ok(())
}
