//! Print the saved parameter tables of Rebar types, shapes and bars.
//!
//! Usage: probe_rebar_type_parameters FILE.rvt [--id N]... [--class NAME]... [--limit N]
use std::collections::BTreeSet;

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!(
            "usage: probe_rebar_type_parameters FILE.rvt [--id N] [--class NAME] [--limit N]"
        );
    };
    let mut ids = BTreeSet::new();
    let mut classes = BTreeSet::new();
    let mut limit = usize::MAX;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--id" => {
                ids.insert(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("--id needs a value"))?
                        .parse()?,
                );
            }
            "--class" => {
                classes.insert(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("--class needs a value"))?,
                );
            }
            "--limit" => {
                limit = args.next().and_then(|v| v.parse().ok()).unwrap_or(limit);
            }
            other => anyhow::bail!("unexpected argument {other}"),
        }
    }
    if classes.is_empty() && ids.is_empty() {
        classes.extend(
            [
                "RebarBarType",
                "RebarShape",
                "Rebar",
                "RebarInSystem",
                "RebarSystem",
                "AreaReinforcementType",
            ]
            .into_iter()
            .map(str::to_string),
        );
    }
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_ids: ids,
        selected_classes: classes,
        releases: NATIVE_RELEASES,
        graph_fields: None,
        ..Options::default()
    };
    let mut shown = 0usize;
    extract(&mut rf, &options, |record| {
        if shown >= limit {
            return Ok(());
        }
        let (Some(graph), Some(metadata)) = (&record.graph, &record.saved_metadata) else {
            println!(
                "record {} {:?} status {}",
                record.identity.element_id, record.class_name, record.status
            );
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            println!(
                "record {} {:?} has empty graph objects (parameter_sets={} raw_fields={})",
                record.identity.element_id,
                record.class_name,
                metadata.parameter_sets.len(),
                metadata.raw_field_parameters.len()
            );
            shown += 1;
            return Ok(());
        };
        println!(
            "record {} {} objects={} parameter_sets={} raw_fields={} resolved_family={} slots={}",
            record.identity.element_id,
            root.class_name,
            graph.objects.len(),
            metadata.parameter_sets.len(),
            metadata.raw_field_parameters.len(),
            metadata.resolved_family_parameters.len(),
            metadata.family_parameter_slots.len()
        );
        for set in &metadata.parameter_sets {
            println!(
                "  set {} params={}",
                set.root_pointer_field,
                set.parameters.len()
            );
            for p in &set.parameters {
                println!(
                    "    {} {} {}",
                    p.serialized_parameter_id,
                    p.storage_type,
                    p.raw_value.to_json()
                );
            }
        }
        for v in &metadata.resolved_family_parameters {
            println!(
                "  family {} {} {}",
                v.parameter_id,
                v.storage_type,
                v.raw_value.to_json()
            );
        }
        for v in &metadata.raw_field_parameters {
            println!(
                "  raw {} {} {} {}",
                v.parameter_id,
                v.source_field,
                v.storage_type,
                v.raw_value.to_json()
            );
        }
        for object in &graph.objects {
            if object.class_name == "FamilyTypeTable" {
                if let Some(pairs) = object.fields.get("m_pairs").and_then(Fv::as_array) {
                    for pair in pairs {
                        let name = pair.get("name").and_then(Fv::as_str).unwrap_or("");
                        let some = pair
                            .get("params")
                            .and_then(|p| p.get("m_params"))
                            .and_then(Fv::as_array);
                        println!(
                            "  family_type_table name={name:?} params={}",
                            some.map_or(0, |a| a.len())
                        );
                        for p in some.into_iter().flatten() {
                            let pid = p
                                .get("m_paramId")
                                .and_then(|x| x.get("m_id"))
                                .and_then(|x| x.get("m_id"))
                                .and_then(Fv::as_i64)
                                .unwrap_or(0);
                            println!(
                                "    {} instance={} value={} int={} str={:?}",
                                pid,
                                p.get("m_instance").and_then(Fv::as_bool).unwrap_or(false),
                                p.get("m_value").map(Fv::to_json).unwrap_or_default(),
                                p.get("m_int").and_then(Fv::as_i64).unwrap_or(0),
                                p.get("m_str").and_then(Fv::as_str).unwrap_or("")
                            );
                        }
                    }
                }
            }
        }
        if matches!(
            root.class_name.as_str(),
            "RebarShape" | "Rebar" | "RebarBarType" | "ParamElemExternal" | "ParamDefValue"
        ) {
            for name in [
                "m_instanceParams",
                "m_caption",
                "m_paramElemId",
                "m_id",
                "m_barModelDiameter",
                "m_barNominalDiameter",
                "m_standardBendDiam",
                "m_standardHookBendDiam",
                "m_stirrupTieBendDiam",
                "m_maximumBendRadius",
                "m_barTypeId",
                "m_shapeId",
                "m_numberOfBarPositions",
                "m_layoutRule",
                "m_spacing",
                "m_barLength",
                "m_dirVec",
                "m_endParams",
                "m_distributionType",
            ] {
                if let Some(v) = root.fields.get(name) {
                    println!("  {}={}", name, v.to_json());
                }
            }
        }
        shown += 1;
        Ok(())
    })?;
    Ok(())
}
