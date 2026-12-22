//! What the saved graphics of a tree or a shrub hold (Revit's rendered content).
//!
//! FACT under test: an element of a family whose content is rendered (an RPC
//! tree, shrub or person) has no surface where the saved-mesh reader looks for
//! one, so the export draws its record's box, a solid block of the plant's full
//! size. Revit's own export writes a flat silhouette: an open face set of a few
//! upright polygons. Autodesk's `rac_advanced` 2026, `134088` (a tree 12.5 m
//! high) and `135406` (a shrub), are two of 24 such; the BIM4LCA terrain models
//! have `1365521` and `1393550`.
//!
//! Prints, for each of them that the file holds and for each symbol and family it
//! names, every record's channel, class and count of objects by class, then every
//! object that is no plain topology, with its fields cut to a length.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_plant_graphics -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::native_document::{Options, extract_graphs};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PLANTS: [u64; 4] = [134_088, 135_406, 1_365_521, 1_393_550];
const TOPOLOGY: [&str; 6] = ["Loop", "Edge", "Vertex", "CoEdge", "Topology", "GLine"];

fn cap(text: &str, limit: usize) -> String {
    let mut out: String = text.chars().take(limit).collect();
    if text.chars().count() > limit {
        out.push_str("...");
    }
    out
}

/// The ElementId a JSON field holds, bare or as an `Identifier`.
fn element_id(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_object()?.values().find_map(element_id))
        .filter(|id| *id > 0)
}

/// Print the records of `ids` and return the symbols and families they name.
fn print(rf: &mut RevitFile, ids: &BTreeSet<u64>) -> anyhow::Result<BTreeSet<u64>> {
    let mut named = BTreeSet::new();
    let options = Options {
        selected_ids: ids.clone(),
        channels: BTreeSet::from([101, 102, 103]),
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let class = record.class_name.as_deref().unwrap_or("-");
        let Some(graph) = record.graph.as_ref() else {
            println!("record {id} channel {} {class} no graph", record.channel);
            return Ok(());
        };
        let mut census: BTreeMap<&str, usize> = BTreeMap::new();
        for object in &graph.objects {
            *census.entry(object.class_name.as_str()).or_default() += 1;
            let fields = object.fields.to_json();
            for field in ["m_symbolId", "m_masterSymbolId", "m_familyId"] {
                named.extend(fields.get(field).and_then(element_id));
            }
        }
        println!("record {id} channel {} {class} {census:?}", record.channel);
        for (index, object) in graph.objects.iter().enumerate() {
            let class = object.class_name.as_str();
            if TOPOLOGY.iter().any(|name| class.contains(name)) {
                continue;
            }
            println!(
                "  {id}/{} {index} {class} {}",
                record.channel,
                cap(&object.fields.to_string(), 1500)
            );
        }
        Ok(())
    })?;
    named.retain(|id| !ids.contains(id));
    Ok(named)
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    let mut ids: BTreeSet<u64> = PLANTS.into_iter().collect();
    // The plant, its symbols, then the family they name.
    for _ in 0..3 {
        if ids.is_empty() {
            break;
        }
        seen.extend(&ids);
        ids = print(&mut rf, &ids)?;
        ids.retain(|id| !seen.contains(id));
    }
    Ok(())
}
