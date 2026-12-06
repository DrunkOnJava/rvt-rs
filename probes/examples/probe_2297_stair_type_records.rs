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
//! Output, per copy, then what the scan keeps:
//!   copy <stream> <type id> at <offset> tag <ok|bytes> slots <id|-,...> construction <u32> parameters <u32> read <ComponentType|None>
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
        }
    }
    for (id, kept) in scan_component_types(&mut rf, version, ComponentKind::Stair, &ids)? {
        println!("kept {id} {kept:?}");
    }
    Ok(())
}
