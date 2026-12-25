//! RE-641: the structural type that a framing instance's record stores.
//!
//! FACT under test: a family of the Structural Framing category that Revit placed as an
//! ordinary object (`m_structType` 0, `m_structUsage` 0) is no beam in Revit's exports but an
//! `IfcBuildingElementProxy`. Autodesk's exporter (revit-ifc,
//! `ExporterUtil.OverrideExportTypeForStructuralFamilies`, CLEANROOM.md source 5) starts from
//! the category's class, a proxy, and makes a beam or a member of it by the instance's
//! structural type.
//!
//! Output, with ElementIds, so it isn't for a held-out model: `structType <t> structUsage <u>:
//! <count>`, and for type 0 the ids; `--counts` leaves them out.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re641_structural_type -- model.rvt [--counts]
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::ifc::entities::IfcEntity;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: probe_re641_structural_type FILE.rvt [--counts]");
    };
    let counts_only = args.any(|arg| arg == "--counts");
    let open = || rvt::RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, false));
    let run = rvt::ifc::run_export(&mut open()?, &rvt::ifc::ExportOptions::default())?;
    let written: BTreeSet<u64> = run
        .model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if matches!(ifc_type.as_str(), "IFCBEAM" | "IFCMEMBER") => tag.parse().ok(),
            _ => None,
        })
        .collect();
    // An empty selection selects every record, not none.
    if written.is_empty() {
        println!("no beams or members");
        return Ok(());
    }
    let options = Options {
        selected_ids: written.clone(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    type Kind = (Option<u64>, Option<u64>);
    let mut read: BTreeMap<u64, Kind> = BTreeMap::new();
    extract_graphs(&mut open()?, &options, |record| {
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first());
        let value = |field: &str| root.and_then(|root| root.fields.get(field)?.as_u64());
        let kind = (value("m_structType"), value("m_structUsage"));
        if kind != (None, None) {
            read.insert(record.identity.element_id, kind);
        }
        Ok(())
    })?;
    let mut by_kind: BTreeMap<Kind, Vec<u64>> = BTreeMap::new();
    for (id, kind) in &read {
        by_kind.entry(*kind).or_default().push(*id);
    }
    println!(
        "beams and members {}, family instances {}",
        written.len(),
        read.len()
    );
    let say = |value: &Option<u64>| value.map_or("none".to_string(), |v| v.to_string());
    for ((structural, usage), ids) in &by_kind {
        println!(
            "structType {} structUsage {}: {}",
            say(structural),
            say(usage),
            ids.len()
        );
        if *structural == Some(0) && !counts_only {
            let ids: Vec<_> = ids.iter().map(u64::to_string).collect();
            println!("  ids {}", ids.join(","));
        }
    }
    Ok(())
}
