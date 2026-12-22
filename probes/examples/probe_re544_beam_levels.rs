//! RE-544 (#2395, #1980): where a file says which Level a beam or brace belongs to.
//!
//! FACT under test: on Revit 2015 to 2023, as on 2024 to 2027 (RE-454), the second counted
//! id list of a beam's element record names its Reference Level. The first list, which
//! rvt-rs read there, names the Levels of what the beam is joined to, or none.
//!
//! Two other places in the file name a beam's Level, each for some beams only, and the
//! probe holds the second list to both:
//!
//! - its own native record (`FamInstCurveDriver.m_refLevelId`);
//! - the sketch plane it lies on (`FamilyInstance.m_assocSketchPlaneId`), where that plane
//!   lies on a Level (`OnDatumPlaneRef.m_datumPlaneId`).
//!
//! Counts only, no id, name or value of the file:
//!
//! - `beams <n> levels <n>`;
//! - `lists first=<Levels named> second=<Levels named> beams=<n>`;
//! - `second list held to <place> same=<n> other=<n> none=<n>`: `none` where the place
//!   names a Level and the second list none. Of several the highest counts (RE-175);
//! - `first list held to <place> ...`, the same of the first;
//! - `beams on a sketch plane that lies on no Level <n>, with a Level in the second list <n>`.
//!
//! `--large-model` raises the limits as `rvt-ifc`'s does.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re544_beam_levels -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::element_record_level_refs::named_levels;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::partition_element_records as per;
use rvt::research::partition_element_records_2023 as old;
use rvt::research::partition_level_records::recover_partition_levels;

/// An ElementId in either release's shape; 0 and −1 name none.
fn id_of(value: &Fv) -> Option<u32> {
    let id = value.get("m_id")?;
    id.get("m_id64")
        .or_else(|| id.get("m_id"))?
        .as_i64()
        .and_then(|id| u32::try_from(id).ok())
        .filter(|id| *id != 0)
}

/// The id at `name` in the first object of `class`.
fn named(graph: &ObjectGraph, class: &str, name: &str) -> Option<u32> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .and_then(|object| id_of(object.fields.get(name)?))
}

/// `same`, `other` and `none`, of a list held to another place.
#[derive(Default)]
struct Held([usize; 3]);

impl Held {
    fn count(&mut self, list: Option<u32>, place: u32) {
        self.0[match list {
            Some(level) if level == place => 0,
            Some(_) => 1,
            None => 2,
        }] += 1;
    }
}

fn main() -> anyhow::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let large = arguments.iter().any(|argument| argument == "--large-model");
    let path = arguments
        .iter()
        .find(|argument| !argument.starts_with("--"))
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re544_beam_levels MODEL.rvt"))?;
    let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, large))?;
    let version = rf.basic_file_info()?.version;
    let elevations: BTreeMap<u32, f64> = recover_partition_levels(&mut rf, version)?
        .iter()
        .map(|level| (level.element_id, level.elevation_feet))
        .collect();
    let levels: BTreeSet<u32> = elevations.keys().copied().collect();
    let records = if old::is_32bit_release(version) {
        old::scan_records(&mut rf, version)
    } else {
        let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
        per::scan_category_records_multi(
            &mut rf,
            version,
            &[per::OST_STRUCTURAL_FRAMING],
            &declared,
        )?
    };
    let highest = |ids: &[u32]| {
        ids.iter()
            .copied()
            .max_by(|a, b| elevations[a].total_cmp(&elevations[b]))
    };
    // Each beam's Levels by list, the highest of each.
    let mut beams: BTreeMap<u64, [Option<u32>; 2]> = BTreeMap::new();
    let mut lists: BTreeMap<[usize; 2], usize> = BTreeMap::new();
    for record in &records {
        if record.builtin_category != per::OST_STRUCTURAL_FRAMING
            || !record.is_exported_instance()
            || beams.contains_key(&u64::from(record.element_id))
        {
            continue;
        }
        let of =
            [&record.references, &record.second_references].map(|list| named_levels(list, &levels));
        *lists.entry([of[0].len(), of[1].len()]).or_default() += 1;
        beams.insert(
            u64::from(record.element_id),
            [highest(&of[0]), highest(&of[1])],
        );
    }
    println!("release {version}");
    println!("beams {} levels {}", beams.len(), levels.len());
    for ([first, second], count) in &lists {
        println!("lists first={first} second={second} beams={count}");
    }
    // Each beam's own Level and sketch plane, and the Level each plane lies on.
    let mut own: BTreeMap<u64, (Option<u32>, Option<u32>)> = BTreeMap::new();
    let mut planes: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    let options = Options {
        selected_ids: beams.keys().copied().collect(),
        selected_classes: ["SketchPlane".to_string()].into(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("SketchPlane") {
            let on = named(graph, "OnDatumPlaneRef", "m_datumPlaneId");
            if let Ok(id) = u32::try_from(id) {
                planes.insert(id, on.filter(|on| levels.contains(on)));
            }
        } else if beams.contains_key(&id) {
            own.insert(
                id,
                (
                    named(graph, "FamInstCurveDriver", "m_refLevelId"),
                    named(graph, "FamilyInstance", "m_assocSketchPlaneId"),
                ),
            );
        }
        Ok(())
    })?;
    let mut by_record = [Held::default(), Held::default()];
    let mut by_plane = [Held::default(), Held::default()];
    let mut detached = [0usize; 2];
    for (id, (driver, plane)) in &own {
        let of = beams[id];
        if let Some(level) = driver.filter(|level| levels.contains(level)) {
            for (held, list) in by_record.iter_mut().zip(of) {
                held.count(list, level);
            }
        } else if let Some(plane) = plane {
            match planes.get(plane).copied().flatten() {
                Some(level) => {
                    for (held, list) in by_plane.iter_mut().zip(of) {
                        held.count(list, level);
                    }
                }
                None => {
                    detached[0] += 1;
                    detached[1] += usize::from(of[1].is_some());
                }
            }
        }
    }
    for (place, held) in [
        ("the beam's own record", &by_record),
        ("its sketch plane", &by_plane),
    ] {
        for (list, Held([same, other, none])) in ["first", "second"].iter().zip(held) {
            println!("{list} list held to {place} same={same} other={other} none={none}");
        }
    }
    println!(
        "beams on a sketch plane that lies on no Level {}, with a Level in the second list {}",
        detached[0], detached[1]
    );
    Ok(())
}
