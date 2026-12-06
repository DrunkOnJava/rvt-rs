//! #1635: the saved meshes of each railing and of the continuous rails it
//! names, to tell whether Revit's railing body is its own mesh with its
//! rails'.
//!
//! FACT under test: a `BaseRailing` names its top rail and handrails, which
//! are elements of their own (`TopRail`, `HandRail`), in
//! `m_continuousRailIds`; Revit's IFC export writes one `IfcRailing` per
//! `BaseRailing` and none for a rail (BIM4LCA office as built: 41 of 41).
//! RE-303 found a railing's own saved mesh about half of Revit's body.
//!
//! Prints one JSON line per railing and per rail: its id, class, the
//! railing it belongs to, the saved mesh's status and diagnostic kinds, and
//! its triangles in document feet, for `tools/re/railing_meshes_vs_ifc.py`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_1635_railing_meshes -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::native_saved_scene::extract;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

fn id_of(value: &serde_json::Value) -> Option<i64> {
    value["m_id"]["m_id64"]
        .as_i64()
        .or_else(|| value["m_id"]["m_id"].as_i64())
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_1635_railing_meshes MODEL.rvt"))?;
    let mut file = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: BTreeSet::from(["BaseRailing".to_string()]),
        ..Default::default()
    };
    let mut rails: BTreeMap<u64, u64> = BTreeMap::new();
    let mut railings = BTreeSet::new();
    native_document::extract(&mut file, &options, |record| {
        let Some(graph) = &record.graph else {
            return Ok(());
        };
        let root = &graph.objects[0];
        if root.class_name != "BaseRailing" {
            return Ok(());
        }
        let id = record.identity.element_id;
        railings.insert(id);
        let fields = serde_json::to_value(&root.fields)?;
        for pair in fields["m_continuousRailIds"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(rail) = id_of(&pair["second"]).and_then(|r| u64::try_from(r).ok()) {
                rails.insert(rail, id);
            }
        }
        Ok(())
    })?;
    let ids: BTreeSet<u64> = railings.iter().chain(rails.keys()).copied().collect();
    let scene = extract(
        &mut file,
        &Options {
            selected_ids: ids,
            ..Default::default()
        },
    )?;
    for element in &scene.elements {
        let railing = rails.get(&element.id).copied();
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for message in &element.meshes.diagnostics {
            let kind: String = message
                .split_once(": ")
                .map_or(message.as_str(), |(_, rest)| rest)
                .chars()
                .map(|c| if c.is_ascii_digit() { '#' } else { c })
                .collect();
            *kinds.entry(kind).or_default() += 1;
        }
        let triangles: Vec<[[f64; 3]; 3]> = element
            .meshes
            .primitives
            .iter()
            .flat_map(|p| {
                p.triangles.iter().map(|t| {
                    [
                        p.vertices[t[0] as usize],
                        p.vertices[t[1] as usize],
                        p.vertices[t[2] as usize],
                    ]
                })
            })
            .collect();
        println!(
            "{}",
            json!({
                "id": element.id,
                "role": if railing.is_some() { "rail" } else { "railing" },
                "railing": railing.unwrap_or(element.id),
                "status": element.status,
                "unbounded_faces": element.meshes.unbounded_faces,
                "diagnostics": kinds,
                "triangles": triangles,
            })
        );
    }
    Ok(())
}
