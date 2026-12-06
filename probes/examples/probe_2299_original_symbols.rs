//! #2299: each `GElement` data object's original-symbol slot (RE-167), copy
//! by copy, and what `attach_original_symbols` would take from it.
//!
//! FACT under test: on the BIM4LCA housing, Revit's export writes a type
//! object per element for some types (type 480955's 20 beams), where rvt-rs
//! writes one, and several where rvt-rs reads one (type 875977's coverings,
//! the other way round). RE-167 gives an instance whose slot holds
//! `0xffffffff` (it uses its own geometry) a type GlobalId of its own, and an
//! instance whose slot holds a symbol that symbol's GlobalId; rvt-rs takes the
//! slot only where the copies in the highest-numbered partition holding the
//! object agree and the value is a symbol's or `0xffffffff`. This prints the
//! slot of every copy, so a run can be set beside the elements whose type
//! GlobalId differs from Revit's.
//!
//! Output, one line per element with a `GElement` object:
//!   slot <element> partitions <n:value[,value],...> highest <value,...> takes <symbol|instance-geometry|none> because <reason>
//!   symbols <count>
//!   object <element> partition <n> length <bytes> slot <value> tail <the object's last 64 bytes in hex>
//!     for each element named after the model, and for the first five whose
//!     slot holds `0xffffffff` and the first five whose slot holds a symbol,
//!     as references (#2299: is a 0 the value, or has the slot moved?)
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2299_original_symbols -- MODEL.rvt [ELEMENT ...]

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::partition_schema_mvp::{
    INSTANCE_GEOMETRY, ORIGINAL_SYMBOL_CLASSES, ORIGINAL_SYMBOL_FROM_END,
};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let classes = rf.schema_classes()?;
    let tag_of = |name: &str| {
        classes
            .classes
            .iter()
            .find(|class| class.name == name)
            .map(|class| u32::from(class.tag))
    };
    let element_tag = tag_of("GElement").ok_or_else(|| anyhow::anyhow!("no GElement class"))?;
    let symbol_tags: BTreeSet<u32> = ORIGINAL_SYMBOL_CLASSES
        .iter()
        .filter_map(|name| tag_of(name))
        .collect();
    let named: BTreeSet<u32> = std::env::args()
        .skip(2)
        .filter_map(|a| a.parse().ok())
        .collect();
    // Each GElement copy: element, partition, length, slot value, last 64 bytes.
    let mut copies: Vec<(u32, u32, usize, u32, String)> = Vec::new();
    let mut held: BTreeMap<u32, BTreeMap<u32, BTreeSet<u32>>> = BTreeMap::new();
    let mut symbols: BTreeSet<u32> = BTreeSet::new();
    for stream in rf.partition_stream_names() {
        let partition = stream
            .rsplit('/')
            .next()
            .and_then(|number| number.parse::<u32>().ok())
            .unwrap_or(0);
        let Ok(inflated) = rf.inflated_partition(&stream) else {
            continue;
        };
        let Ok(objects) = rf.partition_data_objects(&stream) else {
            continue;
        };
        let buf = inflated.bytes();
        for &(p, object) in objects.iter() {
            let class = object.class & 0xffff;
            if symbol_tags.contains(&class) {
                symbols.insert(object.element_id);
            } else if class == element_tag {
                let Some(at) = object.end.checked_sub(ORIGINAL_SYMBOL_FROM_END) else {
                    continue;
                };
                if at < p {
                    continue;
                }
                let Some(bytes) = buf.get(at..at + 4) else {
                    continue;
                };
                let value = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                let tail: Vec<String> = buf
                    .get(object.end.saturating_sub(64)..object.end)
                    .unwrap_or(&[])
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                copies.push((
                    object.element_id,
                    partition,
                    object.end - p,
                    value,
                    tail.join(" "),
                ));
                held.entry(object.element_id)
                    .or_default()
                    .entry(partition)
                    .or_default()
                    .insert(value);
            }
        }
    }
    let shown = |value: u32| {
        if value == INSTANCE_GEOMETRY {
            "ffffffff".to_string()
        } else {
            value.to_string()
        }
    };
    for (element, by_partition) in &held {
        let partitions: Vec<String> = by_partition
            .iter()
            .map(|(partition, values)| {
                let listed: Vec<String> = values.iter().map(|v| shown(*v)).collect();
                format!("{partition}:{}", listed.join(","))
            })
            .collect();
        let highest = by_partition
            .values()
            .next_back()
            .cloned()
            .unwrap_or_default();
        let listed: Vec<String> = highest.iter().map(|v| shown(*v)).collect();
        let mut values = highest.iter();
        let (takes, because) = match (values.next(), values.next()) {
            (Some(&value), None) if value == INSTANCE_GEOMETRY => {
                ("instance-geometry", "one value")
            }
            (Some(&value), None) if symbols.contains(&value) => ("symbol", "one value"),
            (Some(_), None) => ("none", "not a symbol's id"),
            (Some(_), Some(_)) => ("none", "copies disagree"),
            _ => ("none", "no value"),
        };
        println!(
            "slot {element} partitions {} highest {} takes {takes} because {because}",
            partitions.join(" "),
            listed.join(",")
        );
    }
    println!("symbols {}", symbols.len());
    let mut own = 0;
    let mut symbol = 0;
    for (element, partition, length, value, tail) in &copies {
        let reference = if *value == INSTANCE_GEOMETRY && own < 5 {
            own += 1;
            true
        } else if symbols.contains(value) && symbol < 5 {
            symbol += 1;
            true
        } else {
            false
        };
        if named.contains(element) || reference {
            println!(
                "object {element} partition {partition} length {length} slot {} tail {tail}",
                shown(*value)
            );
        }
    }
    Ok(())
}
