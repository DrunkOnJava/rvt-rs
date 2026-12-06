//! #2297: each copy of each stair type record, and which of
//! `partition_stairs::component_type_at`'s checks it passes.
//!
//! FACT under test: on the BIM4LCA housing the half-turn stairs join to
//! type 462868 (`probe_2297_stair_types`), yet rvt-rs gives them no type, so
//! `scan_component_types` leaves 462868 out. Either a copy of its record
//! fails a check (the object tag, a component slot that is not an
//! ElementId, a construction value other than 0, 1 or 2, a parameter count
//! over 16, no name), or two copies disagree.
//!
//! For a copy whose object tag matches, its parameter entries are walked
//! as `stair_type_name` walks them (`i64` BuiltInParameter, `u32` length,
//! UTF-16), and where the walk stops is printed, then the name it reads.
//!
//! Output, per copy, then what the scan keeps:
//!   copy <stream> <type id> at <offset> tag <ok|bytes> slots <id|-,...> construction <u32> parameters <u32> read <ComponentType|None>
//!   entry <type id> <index> parameter <i64> length <u32> text <string|unreadable>
//!   note <type id> <index> parameter <id> is not negative   (walked past)
//!   name <type id> length <u32> text <string|unreadable> | stop <type id> <why>
//!   kept <type id> <ComponentType>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2297_stair_type_records -- MODEL.rvt

use rvt::RevitFile;
use rvt::research::partition_element_records::OST_STAIRS;
use rvt::research::partition_id_objects::find_id_objects;
use rvt::research::partition_stairs::{
    ComponentKind, RUN_TYPE_OBJECT_TAG, RUN_TYPE_TAG_OFFSET, STAIR_TYPE_COMPONENT_SLOTS,
    STAIR_TYPE_COMPONENTS_OFFSET, STAIR_TYPE_CONSTRUCTION_OFFSET, STAIR_TYPE_PARAMETERS_OFFSET,
    component_type_at, scan_component_types,
};
use rvt::research::partition_type_records::{scan_type_records, type_definition_ids};

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        buf.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn u64_at(buf: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(
        buf.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn i64_at(buf: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_le_bytes(
        buf.get(at..at.checked_add(8)?)?.try_into().ok()?,
    ))
}

fn utf16(buf: &[u8], at: usize, length: usize) -> String {
    let units: Option<Vec<u16>> = (0..length)
        .map(|i| {
            let start = at.checked_add(2 * i)?;
            Some(u16::from_le_bytes(
                buf.get(start..start + 2)?.try_into().ok()?,
            ))
        })
        .collect();
    units
        .and_then(|units| String::from_utf16(&units).ok())
        .unwrap_or_else(|| "unreadable".to_string())
}

/// Walks the parameter entries at `at` as `stair_type_name` does and prints
/// each entry, then the name or where the walk stops.
fn walk_parameters(buf: &[u8], id: u32, at: usize) {
    let Some(count) = u32_at(buf, at) else {
        println!("stop {id} no count");
        return;
    };
    let mut at = at + 4;
    for index in 0..count.min(32) {
        let (Some(parameter), Some(length)) = (i64_at(buf, at), u32_at(buf, at + 8)) else {
            println!("stop {id} entry {index} short");
            return;
        };
        let shown = usize::try_from(length).unwrap_or(0).min(256);
        println!(
            "entry {id} {index} parameter {parameter} length {length} text {}",
            utf16(buf, at + 12, shown)
        );
        // `stair_type_name` stops at a parameter that is not negative (not a
        // BuiltInParameter); one that fits an ElementId (a project or shared
        // parameter's) is walked past here, to see the name after it.
        if parameter >= 0 && u32::try_from(parameter).is_err() {
            println!("stop {id} entry {index} parameter not negative and not an ElementId");
            return;
        }
        if parameter >= 0 {
            println!("note {id} entry {index} parameter {parameter} is not negative");
        }
        if length > 256 {
            println!("stop {id} entry {index} length over 256");
            return;
        }
        at += 12 + 2 * usize::try_from(length).unwrap_or(0);
    }
    match u32_at(buf, at) {
        Some(length) => println!(
            "name {id} length {length} text {}",
            utf16(buf, at + 4, usize::try_from(length).unwrap_or(0).min(256))
        ),
        None => println!("stop {id} no name length"),
    }
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let ids = type_definition_ids(&scan_type_records(&mut rf, version, OST_STAIRS, &declared)?);
    println!("stair-type-definitions {ids:?}");
    for stream in rf.partition_stream_names() {
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for (id, at) in find_id_objects(buf, &ids) {
            let tag = at
                .checked_add(RUN_TYPE_TAG_OFFSET)
                .and_then(|start| buf.get(start..start + RUN_TYPE_OBJECT_TAG.len()));
            let tag = match tag {
                Some(bytes) if bytes == RUN_TYPE_OBJECT_TAG => "ok".to_string(),
                Some(bytes) => format!("{bytes:02x?}"),
                None => "short".to_string(),
            };
            let slots: Vec<String> = (0..STAIR_TYPE_COMPONENT_SLOTS)
                .map(
                    |slot| match u64_at(buf, at + STAIR_TYPE_COMPONENTS_OFFSET + 8 * slot) {
                        Some(u64::MAX) => "-".to_string(),
                        Some(value) => value.to_string(),
                        None => "short".to_string(),
                    },
                )
                .collect();
            let construction = u32_at(buf, at + STAIR_TYPE_CONSTRUCTION_OFFSET);
            let parameters = u32_at(buf, at + STAIR_TYPE_PARAMETERS_OFFSET);
            let read = component_type_at(buf, at, ComponentKind::Stair);
            println!(
                "copy {stream} {id} at {at} tag {tag} slots {} construction {construction:?} parameters {parameters:?} read {read:?}",
                slots.join(",")
            );
            if tag == "ok" {
                walk_parameters(buf, id, at + STAIR_TYPE_PARAMETERS_OFFSET);
            }
        }
    }
    for (id, kept) in scan_component_types(&mut rf, version, ComponentKind::Stair, &ids)? {
        println!("kept {id} {kept:?}");
    }
    Ok(())
}
