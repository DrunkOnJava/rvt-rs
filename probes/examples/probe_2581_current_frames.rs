//! #2581: of an element framed in several partitions, is the newest frame the one the
//! file's own index calls current, and where are the two?
//!
//! FACT under test: rvt-rs keeps the frame of the highest-numbered partition (RE-107,
//! RE-444). The element index routes an element's stored revision to a partition
//! (`native_document::current_partitions`, RE-145, RE-216), and on a few elements that is
//! an older one. Where the two boxes differ, the routed frame is the one Revit's export
//! agrees with.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_2581_current_frames -- MODEL.rvt
//! cargo run --profile ci -p rvt-probes --example probe_2581_current_frames -- MODEL.rvt 1234567 1234568
//! ```
//!
//! Without ids, a line for each element whose newest frame isn't in the routed partition
//! and whose boxes differ by more than 0.3 mm, then totals:
//!
//!   apart <id> <category> newest <partition> <box> routed <partition> <box>
//!   summary release <n> partitions <n> elements <n> several_frames <n> boxes_differ <n> newest_not_routed <n> of_them_boxes_differ <n>
//!
//! With ids, everything the file says of where those elements are: each frame, the routed
//! partition, the box and origin of the saved drawing, and the levels, offsets, line,
//! owner, host, group, design option and phases of the element's own record
//! (`m_unplacedOwnerId` names a group's type on a member of the group's definition, which
//! lies in the group's own coordinates, RE-630). A box is its lowest and
//! highest corner in metres, in the project's internal frame. It prints numbers and
//! Revit's class names, and nothing that a person has named.

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{self, NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_element_records as per;
use rvt::research::partition_element_records_2023 as per32;
use std::collections::{BTreeMap, BTreeSet};

/// How far, feet, two boxes may differ and still be one.
const SAME_BOX_FEET: f64 = 1e-3;

/// The members of a record that say where its element is.
const PLACE_MEMBERS: [&str; 9] = [
    "level", "offset", "owner", "host", "super", "group", "option", "phase", "assembly",
];

type Frames = BTreeMap<u32, Vec<per::PartitionElementRecord>>;

fn metres(b: &[f64; 6]) -> String {
    let m: Vec<String> = b.iter().map(|x| format!("{:.3}", x * 0.3048)).collect();
    format!("({}) to ({})", m[..3].join(", "), m[3..].join(", "))
}

fn differ(a: &per::PartitionElementRecord, b: &per::PartitionElementRecord) -> bool {
    let mut pairs = a.bbox_feet.iter().zip(&b.bbox_feet);
    pairs.any(|(a, b)| (a - b).abs() > SAME_BOX_FEET)
}

/// Every frame of every category, by element.
fn frames(rf: &mut RevitFile, release: u32) -> rvt::Result<Frames> {
    let records = if per32::is_32bit_release(release) {
        per32::scan_records(rf, release)
    } else {
        let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(rf)?);
        let mut categories: Vec<i64> = per::PRODUCT_RECORD_CATEGORIES
            .iter()
            .map(|(id, _)| *id)
            .chain([
                per::OST_WALLS,
                per::OST_FLOORS,
                per::OST_DOORS,
                per::OST_WINDOWS,
                per::OST_COLUMNS,
                per::OST_STRUCTURAL_COLUMNS,
                per::OST_STRUCTURAL_FRAMING,
                per::OST_CURTAIN_WALL_MULLIONS,
                per::OST_CURTAIN_WALL_PANELS,
                per::OST_CEILINGS,
                per::OST_ROOFS,
                per::OST_RAMPS,
                per::OST_STAIRS,
                per::OST_GENERIC_MODEL,
            ])
            .collect();
        categories.sort_unstable();
        categories.dedup();
        per::scan_category_records_multi(rf, release, &categories, &declared)?
    };
    let mut out = Frames::new();
    for record in records {
        out.entry(record.element_id).or_default().push(record);
    }
    for held in out.values_mut() {
        held.sort_by(|a, b| a.frame_order().cmp(&b.frame_order()));
    }
    Ok(out)
}

/// The numbers and ElementIds under `value` whose member's name says something of a place.
fn places(value: &Fv, path: &str, said: bool, out: &mut Vec<String>) {
    match value {
        Fv::Object(fields) => {
            for (name, value) in fields.iter() {
                let lower = name.to_lowercase();
                let said = said || PLACE_MEMBERS.iter().any(|word| lower.contains(word));
                places(value, &format!("{path}.{name}"), said, out);
            }
        }
        Fv::Array(items) => {
            for (at, value) in items.iter().enumerate().take(12) {
                places(value, &format!("{path}[{at}]"), said, out);
            }
        }
        _ if said => {
            if let Some(number) = value.as_f64().filter(|n| *n != -1. && *n != 0.) {
                out.push(format!("{path} {number}"));
            }
        }
        _ => {}
    }
}

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: probe_2581_current_frames MODEL.rvt [ID ...]");
    };
    let ids: BTreeSet<u32> = args.map(|id| id.parse()).collect::<Result<_, _>>()?;
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let release = rf.basic_file_info()?.version;
    let all = frames(&mut rf, release)?;
    let placed =
        |frame: &per::PartitionElementRecord| frame.is_exported_instance() && frame.has_volume();
    let holders: BTreeMap<u32, BTreeSet<u32>> = all
        .iter()
        .map(|(id, held)| {
            let held = held
                .iter()
                .filter(|frame| ids.contains(id) || placed(frame));
            (*id, held.map(|frame| frame.frame_order().0).collect())
        })
        .filter(|(id, held): &(u32, BTreeSet<u32>)| held.len() > 1 || ids.contains(id))
        .collect();
    let routed = native_document::current_partitions(&mut rf, &holders);

    if ids.is_empty() {
        let partitions = rf.stream_names();
        let partitions = partitions.iter().filter(|s| s.starts_with("Partitions/"));
        let (mut several, mut boxes, mut not_routed, mut apart) = (0, 0, 0, 0);
        for (id, held) in &all {
            let held: Vec<_> = held.iter().filter(|frame| placed(frame)).collect();
            let Some(newest) = held.last().filter(|_| held.len() > 1) else {
                continue;
            };
            several += 1;
            boxes += usize::from(held.iter().any(|frame| differ(frame, newest)));
            let Some(partition) = routed.get(id).filter(|p| **p != newest.frame_order().0) else {
                continue;
            };
            not_routed += 1;
            let Some(other) = held.iter().rev().find(|f| f.frame_order().0 == *partition) else {
                continue;
            };
            if differ(other, newest) {
                apart += 1;
                println!(
                    "apart {id} {} newest {} {} routed {partition} {}",
                    newest.builtin_category,
                    newest.frame_order().0,
                    metres(&newest.bbox_feet),
                    metres(&other.bbox_feet)
                );
            }
        }
        println!(
            "summary release {release} partitions {} elements {} several_frames {several} boxes_differ {boxes} newest_not_routed {not_routed} of_them_boxes_differ {apart}",
            partitions.count(),
            all.len()
        );
        return Ok(());
    }

    let mut said: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for channel in [102, 103] {
        let options = Options {
            selected_ids: ids.iter().map(|id| u64::from(*id)).collect(),
            releases: NATIVE_RELEASES,
            channels: [channel].into(),
            ..Options::default()
        };
        extract_graphs(&mut rf, &options, |record| {
            let Ok(id) = u32::try_from(record.identity.element_id) else {
                return Ok(());
            };
            let lines = said.entry(id).or_default();
            let what = if channel == 102 { "record" } else { "drawing" };
            let class = record.class_name.as_deref().unwrap_or("?");
            lines.push(format!("{what} {class} in {}", record.source.stream));
            for object in record.graph.iter().flat_map(|graph| &graph.objects) {
                let class = &object.class_name;
                match class.as_str() {
                    "GLine" => lines.push(format!("  {class} {}", object.fields.to_json())),
                    "GElement" => {
                        lines.push(format!(
                            "  {class} box {}",
                            object.fields["m_bBox"].to_json()
                        ));
                    }
                    "InstanceInfo" | "GInstance" => {
                        lines.push(format!("  {class} at {}", object.fields["m_Trf"].to_json()));
                    }
                    _ if channel == 102 => {
                        places(&object.fields, &format!("  {class}"), false, lines);
                    }
                    _ => {}
                }
            }
            Ok(())
        })?;
    }
    println!("release {release}; boxes in metres, everything after them in feet as saved");
    for id in &ids {
        println!("element {id}");
        for frame in all.get(id).into_iter().flatten() {
            println!(
                "  frame in {} at {} category {} container {} placed {} box {}",
                frame.stream,
                frame.offset,
                frame.builtin_category,
                frame.container_element_id().unwrap_or(0),
                u8::from(placed(frame)),
                metres(&frame.bbox_feet)
            );
        }
        match routed.get(id) {
            Some(partition) => println!("  the index routes it to Partitions/{partition}"),
            None => println!("  the index doesn't route it"),
        }
        for line in said.get(id).into_iter().flatten() {
            println!("  {line}");
        }
    }
    Ok(())
}
