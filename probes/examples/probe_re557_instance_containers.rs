//! RE-557 (#2357, #2358): a family instance that draws nothing is no element of Revit's export.
//!
//! FACT: a family can be made of nested shared families, and Revit then has an element for the
//! outer instance and one for each nested one (`FamilyInstance.m_subInstTable` names them,
//! their `m_superInstanceId` names it). Where the outer one has no surface of its own, its
//! saved graphics hold none, and so do those of a family of void forms. Revit's export leaves
//! both out. A rendered plant or person has no surface there either, and is written.
//!
//! One JSON object per line for each element that rvt-rs leaves out for drawing nothing
//! (`left_out`), and for each element of its export that holds nested instances, is one, or
//! whose saved graphics hold no surface: `id`, `class`, `name`, `body` (its `BodySource`),
//! `refusal` (why its saved mesh isn't its body), `subs` and `super`.
//! `tools/re/instance_containers_vs_ifc.py` looks each up in Revit's export.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re557_instance_containers -- \
//!     MODEL.rvt > containers.jsonl

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The ElementId a value of either shape holds, but for -1.
fn id_of(value: &Fv) -> Option<u64> {
    value
        .pointer("/m_id/m_id64")
        .or_else(|| value.pointer("/m_id/m_id"))
        .and_then(Fv::as_u64)
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let mut elements: BTreeMap<u64, (String, String, Option<String>, Option<String>)> =
        BTreeMap::new();
    let mut left_out: BTreeSet<u64> = BTreeSet::new();
    for entity in &model.entities {
        if let IfcEntity::LeftOut { tag: Some(tag), .. } = entity {
            left_out.extend(tag.parse::<u64>().ok());
        }
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid: Some(tag),
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        let text = |wanted: &str| {
            property_set.as_ref().and_then(|set| {
                set.properties.iter().find_map(|p| match &p.value {
                    PropertyValue::Text(text) if p.name == wanted => Some(text.clone()),
                    _ => None,
                })
            })
        };
        if let Ok(id) = tag.parse() {
            elements.insert(
                id,
                (
                    ifc_type.clone(),
                    name.clone(),
                    text("BodySource"),
                    text("SavedMeshRefusal"),
                ),
            );
        }
    }
    let options = Options {
        selected_ids: elements.keys().chain(&left_out).copied().collect(),
        ..Options::default()
    };
    let mut nested: BTreeMap<u64, (Vec<u64>, Option<u64>)> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        let Some(root) = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
        else {
            return Ok(());
        };
        if root.class_name == "FamilyInstance" {
            let subs = root.fields.get("m_subInstTable").and_then(Fv::as_array);
            nested.insert(
                record.identity.element_id,
                (
                    subs.into_iter()
                        .flatten()
                        .filter_map(|entry| id_of(entry.get("first")?))
                        .collect(),
                    root.fields.get("m_superInstanceId").and_then(id_of),
                ),
            );
        }
        Ok(())
    })?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for id in &left_out {
        let (subs, outer) = nested.get(id).cloned().unwrap_or_default();
        let kind = if subs.is_empty() {
            "left out, holds none"
        } else {
            "left out, holds others"
        };
        *counts.entry(kind).or_default() += 1;
        println!(
            "{}",
            json!({ "id": id, "left_out": true, "subs": subs, "super": outer })
        );
    }
    let written: BTreeSet<u64> = elements.keys().copied().collect();
    for (id, (class, name, body, refusal)) in &elements {
        let (subs, outer) = nested.get(id).cloned().unwrap_or_default();
        let bare = refusal.as_deref() == Some("no_saved_mesh");
        if subs.is_empty() && outer.is_none() && !bare {
            continue;
        }
        let kind = match (subs.is_empty(), bare) {
            (false, true) => "holds others, no surface",
            (false, false) => "holds others, with a surface",
            (true, true) => "holds none, no surface",
            (true, false) => "nested",
        };
        *counts.entry(kind).or_default() += 1;
        println!(
            "{}",
            json!({
                "id": id,
                "class": class,
                "name": name,
                "body": body,
                "refusal": refusal,
                "subs": subs,
                "subs_written": subs.iter().filter(|sub| written.contains(sub)).count(),
                "super": outer,
                "instance": nested.contains_key(id),
            })
        );
    }
    eprintln!(
        "{} elements, {} family instances; {counts:?}",
        elements.len(),
        nested.len()
    );
    Ok(())
}
