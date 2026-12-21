//! #2297: each copy of each stair type record, and which of
//! `partition_stairs::component_type_at`'s checks it passes.
//!
//! FACT under test (RE-65 §8): on the BIM4LCA housing the half-turn stairs
//! join to stair type 462868 (`probe_2297_stair_types`). Its one record copy
//! with the object tag holds construction 2, which Revit's export names
//! Precast Stair, and two parameter entries: -1140422 (a BuiltInParameter)
//! and 403070, a positive id that fits an ElementId. The name read stopped
//! there before #2297; walked past it, the name is Revit's type Name for Tag
//! 462868 ("POR-1" on the concrete files, "POR-4.kellari" on the timber
//! ones). Copies without the tag are never read. Type 460352's record is
//! rejected at its component slots, and its first entry is neither negative
//! nor an ElementId.
//!
//! For a copy whose object tag matches, its parameter entries are walked
//! as `stair_type_name` walks them (`i64` BuiltInParameter, `u32` length,
//! UTF-16), and where the walk stops is printed, then the name it reads.
//!
//! Output, per copy, then what the scan keeps:
//!   copy <stream> <type id> at <offset> tag <ok|bytes> slots <id|-,...> construction <u32> parameters <u32> read <ComponentType|None>
//!   entry <type id> <index> parameter <i64> length <u32> text <string|unreadable>
//!   note <type id> <index> parameter <id> is not negative   (an ElementId, walked past)
//!   name <type id> length <u32> text <string|unreadable> | stop <type id> <why>
//!   as-string <type id> length <u32> text <string>   (where entry 0 is not a parameter, #2309)
//!   after-string <type id> <48 bytes in hex>
//!   between <type id> <the bytes from the construction word to the parameter area>
//!   after-name <type id> <48 bytes in hex>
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

/// `len` bytes from `at` in hex, as many as there are.
fn hex(buf: &[u8], at: usize, len: usize) -> String {
    buf.get(at.min(buf.len())..(at + len).min(buf.len()))
        .unwrap_or(&[])
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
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
    let start = at;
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
        // Walked as `stair_type_name` walks it since #2297: a positive id
        // that fits an ElementId is walked past and noted.
        if parameter == 0 || (parameter > 0 && u32::try_from(parameter).is_err()) {
            println!("stop {id} entry {index} parameter is zero or too large for an ElementId");
            // #2309: the area read instead as one length-prefixed UTF-16
            // string, and the 48 bytes after that string.
            let chars = usize::try_from(count).unwrap_or(0).min(256);
            println!(
                "as-string {id} length {count} text {}",
                utf16(buf, start + 4, chars)
            );
            let after = start + 4 + 2 * chars;
            println!("after-string {id} {}", hex(buf, after, 48));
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
        Some(length) => {
            let chars = usize::try_from(length).unwrap_or(0).min(256);
            println!(
                "name {id} length {length} text {}",
                utf16(buf, at + 4, chars)
            );
            // #2309: the bytes after a name that reads, to set beside those
            // after 141749's string.
            println!("after-name {id} {}", hex(buf, at + 4 + 2 * chars, 48));
        }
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
                // #2309: from the construction word to the parameter area.
                println!(
                    "between {id} {}",
                    hex(
                        buf,
                        at + STAIR_TYPE_CONSTRUCTION_OFFSET,
                        STAIR_TYPE_PARAMETERS_OFFSET - STAIR_TYPE_CONSTRUCTION_OFFSET
                    )
                );
                walk_parameters(buf, id, at + STAIR_TYPE_PARAMETERS_OFFSET);
            }
        }
    }
    for (id, kept) in scan_component_types(&mut rf, version, ComponentKind::Stair, &ids)? {
        println!("kept {id} {kept:?}");
    }
    Ok(())
}
