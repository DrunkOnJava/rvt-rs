//! RE-526: the type a conduit, cable tray or flexible duct names, and its name.
//!
//! FACT under test: every MEP curve's native record is a class below `RbsCurve`, whose
//! `m_idType` names its type, as a pipe's does (RE-240). `native_element_types` reads it
//! for pipes only. Revit's own IFC4 export of `rme_advanced` names its 19 conduits
//! `Conduit without Fittings:Rigid Nonmetallic Conduit (RNC Sch 80):<id>`, its 17 cable
//! trays `Cable Tray with Fittings:Ladder Cable Tray:<id>` and its 113 flexible ducts
//! `Flex Duct Round:Flex - Round:<id>`, where rvt-rs writes `Conduit-<id>` and leaves the
//! others out (#2400). For each class of curve this prints:
//!
//! - `curve <n> <record class> <type class>`: how many curves, with the class of the
//!   record their `m_idType` names;
//! - `type <id> <class> <name> curves=<n> <fields>`: each such type, with the members that
//!   could tell its system family (`m_bWithFitting`, a shape).
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re526_mep_curve_types -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

const CURVES: [&str; 6] = [
    "RbsDuctCurve",
    "RbsPipeCurve",
    "RbsConduitCurve",
    "CableTray",
    "RbsFlexDuctCurve",
    "RbsFlexPipeCurve",
];

/// An ElementId in either release's shape.
fn id_of(value: Option<&Fv>) -> Option<u64> {
    let id = value?.get("m_id")?;
    id.get("m_id64").or_else(|| id.get("m_id"))?.as_u64()
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re526_mep_curve_types MODEL.rvt");
    };
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let options = Options {
        selected_classes: CURVES.iter().map(|class| class.to_string()).collect(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut curves: BTreeMap<(String, u64), BTreeSet<u64>> = BTreeMap::new();
    let mut unread = 0;
    extract_graphs(&mut rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            unread += 1;
            return Ok(());
        };
        let named = graph
            .objects
            .iter()
            .filter(|object| object.class_name == class)
            .find_map(|object| id_of(object.fields.get("m_idType")));
        curves
            .entry((class.to_string(), named.unwrap_or_default()))
            .or_default()
            .insert(record.identity.element_id);
        Ok(())
    })?;
    println!("records without a graph {unread}");
    let options = Options {
        selected_ids: curves
            .keys()
            .map(|(_, id)| *id)
            .filter(|id| *id != 0)
            .collect(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut types: BTreeMap<u64, (String, String, String)> = BTreeMap::new();
    if !options.selected_ids.is_empty() {
        extract_graphs(&mut rf, &options, |record| {
            let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
            else {
                return Ok(());
            };
            let name = graph
                .objects
                .iter()
                .find(|object| object.class_name == "SymbolInfo")
                .and_then(|object| object.fields.get("m_name"))
                .and_then(Fv::as_str)
                .unwrap_or("-");
            let telling: Vec<String> = graph
                .objects
                .first()
                .into_iter()
                .flat_map(|root| {
                    ["m_bWithFitting", "m_eCableTrayType", "m_eShape", "m_shape"]
                        .iter()
                        .filter_map(|field| {
                            Some(format!("{field}={}", root.fields.get(*field)?.to_json()))
                        })
                })
                .collect();
            types.insert(
                record.identity.element_id,
                (class.to_string(), name.to_string(), telling.join(" ")),
            );
            Ok(())
        })?;
    }
    let mut by_class: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for ((class, id), elements) in &curves {
        let of = types.get(id).map_or("none", |found| found.0.as_str());
        *by_class.entry((class.as_str(), of)).or_default() += elements.len();
    }
    for ((class, of), n) in by_class {
        println!("curve {n} {class} {of}");
    }
    for ((class, id), elements) in &curves {
        if let Some((of, name, telling)) = types.get(id) {
            println!(
                "type {id} {of} {name:?} curves={} of {class} {telling}",
                elements.len()
            );
        }
    }
    Ok(())
}
