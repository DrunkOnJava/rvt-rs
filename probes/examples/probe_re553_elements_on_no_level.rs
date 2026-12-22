//! RE-553 FACT: an element whose own record is on no Level (`m_assocLevelId` is -1) is in
//! Revit's exports on the highest building storey at or below the bottom of its record box,
//! one up to 0.33 ft above it included, or on the lowest where there's none below. A ramp is
//! one of these, whatever its Base Level is.
//!
//! By class, it counts the elements with a record box, those on a Level by their own record,
//! and of the others where their bottom puts them:
//!
//! - `<class> <n> on a Level=<n> on none=<n> storey below=<n> storey just above=<n> under every storey=<n>`;
//! - `storeys <n>`, the building storeys of the file.
//!
//! Counts only: no names or ElementIds. `tools/re/storeys_vs_ifc.py` holds an export's storeys
//! to those of Revit's own export.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re553_elements_on_no_level -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::{STOREY_REACH_FEET, storey_at_base};
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_level_records::recover_partition_levels;
use rvt::research::partition_schema_mvp::{element_record_bbox, recover_partition_schema_mvp};
use rvt::walker::WalkerLimits;

/// The id a saved identifier holds, on every release.
fn id_of(value: &Fv) -> Option<i64> {
    ["m_id", "m_id64"]
        .into_iter()
        .find_map(|key| value.get(key))
        .map_or(value.as_i64(), id_of)
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re553_elements_on_no_level MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, release, WalkerLimits::default())?;
    let storeys: BTreeMap<u32, f64> = recover_partition_levels(&mut rf, release)?
        .iter()
        .filter(|level| level.building_story != Some(false))
        .map(|level| (level.element_id, level.elevation_feet))
        .collect();
    let elements = [
        &decoded.walls,
        &decoded.columns,
        &decoded.doors,
        &decoded.windows,
        &decoded.slabs,
        &decoded.products,
    ];
    let boxed: BTreeMap<u32, (&str, f64)> = elements
        .into_iter()
        .flatten()
        .filter_map(|element| {
            let bottom = element_record_bbox(element)?[2];
            Some((element.id?, (element.class.as_str(), bottom)))
        })
        .collect();
    let options = Options {
        selected_ids: boxed.keys().copied().map(u64::from).collect(),
        graph_fields: Some(|_| Some(&["m_id", "m_assocLevelId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let (mut on_level, mut on_none) = (BTreeSet::new(), BTreeSet::new());
    extract_graphs(&mut rf, &options, |record| {
        let own = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first());
        let level = own.and_then(|own| id_of(own.fields.get("m_assocLevelId")?));
        if let (Some(level), Ok(id)) = (level, u32::try_from(record.identity.element_id)) {
            let on = if level > 0 {
                &mut on_level
            } else {
                &mut on_none
            };
            on.insert(id);
        }
        Ok(())
    })?;
    let mut classes: BTreeMap<&str, [usize; 6]> = BTreeMap::new();
    for (id, (class, bottom)) in &boxed {
        let counts = classes.entry(class).or_default();
        counts[0] += 1;
        counts[1] += usize::from(on_level.contains(id));
        if on_level.contains(id) || !on_none.contains(id) {
            continue;
        }
        counts[2] += 1;
        let Some(at) = storey_at_base(&storeys, *bottom).map(|storey| storeys[&storey]) else {
            continue;
        };
        let lowest = storeys.values().all(|storey| *storey >= at);
        let how = match at - bottom {
            above if above <= 1e-3 => 3,
            above if above <= STOREY_REACH_FEET => 4,
            _ if lowest => 5,
            _ => continue,
        };
        counts[how] += 1;
    }
    println!("storeys {}", storeys.len());
    for (class, [all, on, none, below, above, under]) in classes {
        println!(
            "{class} {all} on a Level={on} on none={none} storey below={below} storey just above={above} under every storey={under}"
        );
    }
    Ok(())
}
