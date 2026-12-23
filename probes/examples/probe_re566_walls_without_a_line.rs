//! RE-566: why has an ordinary straight wall no centreline in rvt-rs?
//!
//! `attach_wall_layers` (`partition_schema_mvp/walls.rs`) gives a wall its axis where its type,
//! the type's layers, its orientation and its line are all read and it stands upright. A wall
//! without one is drawn from its record box, and a joint that lists it is not read at all.
//!
//! For each wall of the export without an axis this prints what each of those reads gives:
//!   wall <id> type=<id | -> layers=<n | -> orientation=<word>/<flip | -> line=<partition|native|arc|->
//!     native=<section>/<flip>/<joins read> | - fields=<how many it carries>
//! and then, over all of them, how many lack each. Then it holds the orientation of every plain
//! wall to the one its own current record gives (`m_wallCrossSection`, `m_isFlipped`), and
//! prints how many agree and each that doesn't:
//!   differs <id> partition=<word>/<flip> native=<section>/<flip> axis=<bool>
//!
//! Counts and ElementIds only.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re566_walls_without_a_line -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::partition_compound_structure as pcs;
use rvt::research::partition_schema_mvp as mvp;
use rvt::walker::InstanceField;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let type_of = |fields: &[(String, InstanceField)]| {
        fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == mvp::TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let plain = || {
        recovered.walls.iter().filter(|wall| {
            wall.class != mvp::CURTAIN_WALL_CLASS
                && mvp::wall_axis_from_fields(&wall.fields).is_none()
        })
    };
    let ids: BTreeSet<u32> = plain().filter_map(|wall| wall.id).collect();
    let wide: BTreeSet<u64> = ids.iter().map(|&id| u64::from(id)).collect();
    let native = rvt::research::native_walls::native_walls(&mut rf, &wide)?;
    let types: BTreeSet<u32> = plain().filter_map(|wall| type_of(&wall.fields)).collect();
    let layers = pcs::scan_type_layers(&mut rf, version, &types, &declared, &declared)?;
    let orientations = pcs::scan_wall_orientations(&mut rf, version, &ids)?;
    let lines = pcs::scan_wall_lines(&mut rf, version, &ids)?;
    let arcs = pcs::scan_wall_arcs(&mut rf, version, &ids)?;
    let mut lacking: BTreeMap<&str, usize> = BTreeMap::new();
    for wall in plain() {
        let Some(id) = wall.id else {
            continue;
        };
        let kind = type_of(&wall.fields);
        let own_layers = kind.and_then(|kind| layers.get(&kind));
        let orientation = orientations.get(&id);
        let record = native.get(&u64::from(id));
        let line = if lines.contains_key(&id) {
            "partition"
        } else if arcs.contains_key(&id) {
            "arc"
        } else if record.is_some() {
            "native"
        } else {
            "-"
        };
        for (what, lacks) in [
            ("type", kind.is_none()),
            ("layers", own_layers.is_none()),
            ("orientation", orientation.is_none()),
            ("line", line == "-"),
            ("native", record.is_none()),
        ] {
            *lacking.entry(what).or_default() += usize::from(lacks);
        }
        let show = |value: Option<String>| value.unwrap_or("-".into());
        println!(
            "wall {id} type={} layers={} orientation={} line={line} native={} fields={}",
            show(kind.map(|kind| kind.to_string())),
            show(own_layers.map(|own| own.len().to_string())),
            show(orientation.map(|own| format!("{}/{}", own.word, own.flip))),
            show(record.map(|own| format!(
                "{:?}/{:?}/{}",
                own.cross_section, own.flipped, own.joins_read
            ))),
            wall.fields.len(),
        );
    }
    println!(
        "Revit {version}: {} plain walls of {} without an axis, lacking {lacking:?}",
        ids.len(),
        recovered.walls.len()
    );
    let all: BTreeSet<u32> = recovered
        .walls
        .iter()
        .filter(|wall| wall.class != mvp::CURTAIN_WALL_CLASS)
        .filter_map(|wall| wall.id)
        .collect();
    let wide: BTreeSet<u64> = all.iter().map(|&id| u64::from(id)).collect();
    let native = rvt::research::native_walls::native_walls(&mut rf, &wide)?;
    let orientations = pcs::scan_wall_orientations(&mut rf, version, &all)?;
    let mut held: BTreeMap<&str, usize> = BTreeMap::new();
    for &id in &all {
        let own = native
            .get(&u64::from(id))
            .and_then(|own| Some((own.cross_section?, own.flipped?)));
        let what = match (orientations.get(&id), own) {
            (None, None) => "neither",
            (Some(_), None) => "partition only",
            (None, Some(_)) => "native only",
            (Some(a), Some((section, flipped))) => {
                if i64::from(a.word) == section && a.flip == flipped {
                    "agree"
                } else {
                    println!(
                        "differs {id} partition={}/{} native={section}/{flipped} axis={}",
                        a.word,
                        a.flip,
                        !ids.contains(&id)
                    );
                    "differ"
                }
            }
        };
        *held.entry(what).or_default() += 1;
    }
    println!("orientation of {} plain walls: {held:?}", all.len());
    Ok(())
}
