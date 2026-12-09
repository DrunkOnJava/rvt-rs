//! #2283: each framing element's stored structural usage, by its `Tag`.
//!
//! FACT under test: two Revit IFC4 exports of `rst_basic`'s 2024 save, made by
//! different routes (Revit 2024 with app bundle v1.0.0, Revit 2026 with v1.2.0),
//! disagree on 102 framing elements, and RE-457 counts 102 framing instances of
//! that file with `m_structUsage` 5. If the two sets are the same by `Tag`, the
//! Revit 2026 route classes usage 5 as `IfcMember`. The exports are not
//! redistributable, so this probe prints each element's `Tag` and usage, and
//! the join with the exports' classes is made where they are kept.
//!
//! `probe_1841_framing_usage` prints counts only, for models that cannot leave
//! their machine; this one prints ElementIds, so run it only on files anyone can
//! download and read them from (Autodesk's sample projects and the reference
//! models Measure fetches), never on a held-out model, and never on Snowdon
//! Towers, whose files Measure keeps probes off (#2232). Its scorer is
//! `tools/re/framing_usage_vs_ifc.py`.
//!
//! Output:
//!   framing written=<n> read=<n> without_usage=<n>
//!   element tag=<ElementId> usage=<value|none> rvt-rs=<IFCBEAM|IFCMEMBER>
//!   usage=<value|none> count=<n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2283_framing_usage_by_tag -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

fn open(path: &str) -> anyhow::Result<RevitFile> {
    Ok(RevitFile::open_with_limits(
        path,
        rvt::cli::open_limits(None, None, false),
    )?)
}

fn main() -> anyhow::Result<()> {
    // Measure passes a single sample `--records` too.
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|arg| !arg.starts_with("--"))
        .collect();
    let Some(model) = args.first() else {
        anyhow::bail!("usage: probe_2283_framing_usage_by_tag MODEL.rvt");
    };

    let run = rvt::ifc::run_export(&mut open(model)?, &rvt::ifc::ExportOptions::default())?;
    let written: BTreeMap<u64, String> = run
        .model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if matches!(ifc_type.as_str(), "IFCBEAM" | "IFCMEMBER") => {
                tag.parse::<u64>().ok().map(|id| (id, ifc_type.clone()))
            }
            _ => None,
        })
        .collect();

    let options = Options {
        selected_ids: written.keys().copied().collect::<BTreeSet<u64>>(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut usage: BTreeMap<u64, Option<u64>> = BTreeMap::new();
    // An empty selection selects every record, not none.
    if !written.is_empty() {
        extract_graphs(&mut open(model)?, &options, |record| {
            let value = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first())
                .and_then(|root| root.fields.get("m_structUsage"))
                .and_then(|value| value.as_u64());
            usage.insert(record.identity.element_id, value);
            Ok(())
        })?;
    }

    let without = written
        .keys()
        .filter(|id| usage.get(id).copied().flatten().is_none())
        .count();
    println!(
        "framing written={} read={} without_usage={}",
        written.len(),
        written.keys().filter(|id| usage.contains_key(id)).count(),
        without
    );
    let mut counts: BTreeMap<Option<u64>, usize> = BTreeMap::new();
    for (id, class) in &written {
        let value = usage.get(id).copied().flatten();
        *counts.entry(value).or_default() += 1;
        let value = value.map_or_else(|| "none".to_string(), |v| v.to_string());
        println!("element tag={id} usage={value} rvt-rs={class}");
    }
    for (value, count) in &counts {
        let value = value.map_or_else(|| "none".to_string(), |v| v.to_string());
        println!("usage={value} count={count}");
    }
    Ok(())
}
