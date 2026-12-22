//! RE-534 (#2395): what the record of a stair, its runs, landings, supports and railings
//! names on Revit 2015 to 2023, where rvt-rs writes each on its own.
//!
//! FACT under test: a run's, landing's and railing's record names its stair
//! (`m_stairsId`), a support's the run or landing it stands on (`m_hostCompId`), and each
//! names its type, so that a stair can be put together and named as from Revit 2024 on.
//!
//! - `part <class> <id> <root class> <member>=<id>:<class named>[:<its name>] ...`: every
//!   member of the root object that names an element, in the record's order;
//! - `type <id> <class> <name> <members that are numbers or flags>`: each type so named.
//!
//! Prints ids and type names: for Autodesk's public samples, or a file that stays with
//! its reader.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re534_old_stairs -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_schema_mvp::recover_partition_schema_mvp;
use rvt::walker::WalkerLimits;

const CLASSES: [&str; 5] = [
    "Stair",
    "StairsRun",
    "StairsLanding",
    "StairsStringer",
    "Railing",
];

/// An ElementId in either release's shape; 0 and −1 name none.
fn id_of(value: &Fv) -> Option<u64> {
    let id = value.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))?
        .as_u64()
        .filter(|id| *id != 0 && *id != u64::from(u32::MAX) && *id != u64::MAX)
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let parts: BTreeMap<u64, String> = decoded
        .products
        .iter()
        .filter(|element| CLASSES.contains(&element.class.as_str()))
        .filter_map(|element| Some((u64::from(element.id?), element.class.clone())))
        .collect();
    println!("release {version} parts {}", parts.len());
    let options = |ids: BTreeSet<u64>| Options {
        selected_ids: ids,
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut held: BTreeMap<u64, (String, Vec<(String, u64)>)> = BTreeMap::new();
    extract_graphs(
        &mut rf,
        &options(parts.keys().copied().collect()),
        |record| {
            let class = record.class_name.clone().unwrap_or_else(|| "?".into());
            let mut named = Vec::new();
            for object in record.graph.iter().flat_map(|graph| &graph.objects) {
                // The root's class and its base classes' objects, not the graphics'.
                if !object.class_name.contains("Stair") && !object.class_name.contains("Railing") {
                    continue;
                }
                if let Fv::Object(fields) = &object.fields {
                    for (name, value) in fields.iter() {
                        if let Some(id) = id_of(value) {
                            named.push((format!("{}.{name}", object.class_name), id));
                        }
                    }
                }
            }
            held.insert(record.identity.element_id, (class, named));
            Ok(())
        },
    )?;
    let wanted: BTreeSet<u64> = held
        .values()
        .flat_map(|(_, named)| named.iter().map(|(_, id)| *id))
        .collect();
    let mut others: BTreeMap<u64, (String, Option<String>, String)> = BTreeMap::new();
    extract_graphs(&mut rf, &options(wanted), |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let name = graph
            .objects
            .iter()
            .find(|object| object.class_name == "SymbolInfo")
            .and_then(|object| object.fields.get("m_name")?.as_str().map(str::to_string));
        let numbers = match graph.objects.first().map(|root| &root.fields) {
            Some(Fv::Object(fields)) => fields
                .iter()
                .filter(|(_, value)| value.is_boolean() || value.as_i64().is_some())
                .map(|(name, value)| format!("{name}={}", value.to_json()))
                .collect::<Vec<_>>()
                .join(" "),
            _ => String::new(),
        };
        others.insert(
            record.identity.element_id,
            (record.class_name.clone().unwrap_or_default(), name, numbers),
        );
        Ok(())
    })?;
    for (id, class) in &parts {
        let Some((root, named)) = held.get(id) else {
            println!("part {class} {id} (no record)");
            continue;
        };
        let named: Vec<String> = named
            .iter()
            .filter(|(_, other)| other != id)
            .map(|(path, other)| match others.get(other) {
                Some((class, Some(name), _)) => format!("{path}={other}:{class}:{name:?}"),
                Some((class, None, _)) => format!("{path}={other}:{class}"),
                None => format!("{path}={other}:?"),
            })
            .collect();
        println!("part {class} {id} {root} {}", named.join(" "));
    }
    for (id, (class, name, numbers)) in &others {
        if class.ends_with("Type") {
            println!("type {id} {class} {name:?} {numbers}");
        }
    }
    Ok(())
}
