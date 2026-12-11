//! #2357: compare the Saved graphics references with the reciprocal links in
//! native FamilyInstance records. Prints counts for the ElementIds supplied.
//!
//! cargo run --profile ci -p rvt-probes --example probe_2357_framing_components -- MODEL.rvt OWNER_ID [OWNER_ID ...]

use anyhow::ensure;
use rvt::RevitFile;
use rvt::research::{
    graph_value::Fv,
    native_document::{Options, extract_graphs},
    native_saved_mesh::pointer,
    native_saved_scene::SAVED_GRAPHICS_FIELDS,
};
use std::collections::{BTreeMap, BTreeSet};

fn element_id(value: &Fv) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.get("m_id").and_then(element_id))
        .or_else(|| value.get("m_id64").and_then(element_id))
}

fn is_identity(transform: &Fv) -> bool {
    let rows = &transform["m_3x3"];
    let origin = &transform["m_or"];
    (0..3).all(|i| {
        origin[i].as_f64() == Some(0.0)
            && (0..3).all(|j| rows[i][j].as_f64() == Some(if i == j { 1.0 } else { 0.0 }))
    })
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let path = args
        .next()
        .ok_or_else(|| anyhow::anyhow!("expected RVT path"))?;
    let owners: BTreeSet<u64> = args
        .map(|arg| {
            Ok(arg
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("invalid ElementId"))?
                .parse()?)
        })
        .collect::<anyhow::Result<_>>()?;
    ensure!(!owners.is_empty(), "expected at least one owner ElementId");

    let mut file = RevitFile::open(path)?;
    let mut targets = owners.clone();
    let mut saved = BTreeMap::new();
    let options = Options {
        selected_ids: owners.clone(),
        channels: BTreeSet::from([103]),
        graph_fields: Some(|_| Some(SAVED_GRAPHICS_FIELDS)),
        ..Default::default()
    };
    extract_graphs(&mut file, &options, |record| {
        let Some(graph) = record.graph else {
            return Ok(());
        };
        let mut refs = Vec::new();
        for (index, object) in graph.objects.iter().enumerate() {
            if object.class_name != "GComponentRef" {
                continue;
            }
            let Some(info) = pointer(&graph, index, &object.fields["m_instanceInfo"])? else {
                return Ok(());
            };
            let fields = &graph.objects[info].fields;
            let Some(id) = element_id(&fields["m_symbolId"]) else {
                return Ok(());
            };
            if !is_identity(&fields["m_Trf"]) {
                return Ok(());
            }
            refs.push(id);
        }
        if !refs.is_empty() {
            refs.sort_unstable();
            targets.extend(&refs);
            saved.insert(record.identity.element_id, refs);
        }
        Ok(())
    })?;

    let options = Options {
        selected_ids: targets,
        graph_fields: Some(|_| Some(&["m_id", "m_subInstTable", "m_superInstanceId"])),
        ..Default::default()
    };
    let mut native = BTreeMap::new();
    extract_graphs(&mut file, &options, |record| {
        if let Some(root) = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
        {
            if root.class_name == "FamilyInstance" {
                if let Some(entries) = root.fields["m_subInstTable"].as_array() {
                    if let Some(mut children) = entries
                        .iter()
                        .map(|entry| element_id(&entry["first"]))
                        .collect::<Option<Vec<_>>>()
                    {
                        children.sort_unstable();
                        native.insert(
                            record.identity.element_id,
                            (children, element_id(&root.fields["m_superInstanceId"])),
                        );
                    }
                }
            }
        }
        Ok(())
    })?;
    let mut matching = 0;
    let mut reciprocal = 0;
    for (id, refs) in &saved {
        if native.get(id).is_some_and(|(children, _)| children == refs)
            && refs.iter().all(|child| {
                native
                    .get(child)
                    .is_some_and(|(_, owner)| *owner == Some(*id))
            })
        {
            matching += 1;
            reciprocal += refs.len();
        }
    }
    println!("owners requested: {}", owners.len());
    println!("owners with identity Saved references: {}", saved.len());
    println!("owners with matching child lists and reciprocal links: {matching}");
    println!("reciprocal child links: {reciprocal}");
    Ok(())
}
