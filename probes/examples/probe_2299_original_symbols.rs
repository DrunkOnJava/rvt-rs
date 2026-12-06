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
//!   slot <element> partitions <n:value[,value],...> highest <value,...> highest-length <bytes> highest-subs <classes> takes <symbol|instance-geometry|none> because <reason>
//!     (highest-subs: the classes of the counted list of sub-objects after the
//!     object's ids, `-` where bytes 34-35 are not 04 80; #2299)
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

/// The BIM4LCA concrete housing's elements #2299 reads: 21 beams, 4 columns
/// and a furniture element Revit writes as their own type, then a beam
/// (2123311) and three columns whose type GlobalId agrees.
const BIM4LCA_HOUSING_ELEMENTS: [u32; 30] = [
    1610652, 1613757, 1625289, 1626919, 1626938, 1628279, 1628387, 1628408, 1628427, 1628446,
    1628465, 1634162, 1637999, 1638068, 1638107, 1638146, 1638185, 1638224, 1638263, 1638306,
    1913851, 1521545, 1573131, 1635009, 1650929, 2050635, 2123311, 1406153, 1799080, 2123310,
];

/// One `GElement` copy: element, partition, length, slot value, last 64
/// bytes, class word, first 64 bytes.
type CopyRead = (u32, u32, usize, u32, String, u32, String);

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
    let mut named: BTreeSet<u32> = std::env::args()
        .skip(2)
        .filter_map(|a| a.parse().ok())
        .collect();
    if named.is_empty() {
        // Measure passes no arguments: the BIM4LCA concrete housing's elements
        // #2299 reads (the 26 Revit writes as their own type, and the beam and
        // columns of their types whose type GlobalId agrees).
        named.extend(BIM4LCA_HOUSING_ELEMENTS);
    }
    // Each GElement copy: element, partition, length, slot value, last 64 bytes.
    let mut copies: Vec<CopyRead> = Vec::new();
    let mut held: BTreeMap<u32, BTreeMap<u32, BTreeSet<u32>>> = BTreeMap::new();
    // Each copy's sub-object classes, by element and partition (longest copy).
    let mut subs_of: BTreeMap<(u32, u32), (usize, String)> = BTreeMap::new();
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
                let head: Vec<String> = buf
                    .get(p..(p + 64).min(object.end))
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
                    object.class,
                    head.join(" "),
                ));
                // #2299: after its ids a GElement object holds a u32 count at
                // +38 (after `04 80 08 00` at +34) and that many (u32 index, u16
                // class tag) entries: one in a 320-byte object, three to seven
                // in a long one.
                let subs = (|| {
                    if buf.get(p + 34..p + 36)? != [0x04, 0x80] {
                        return None;
                    }
                    let count = u32::from_le_bytes(buf.get(p + 38..p + 42)?.try_into().ok()?);
                    if count == 0 || count > 32 {
                        return None;
                    }
                    let mut names = Vec::new();
                    for i in 0..count as usize {
                        let at = p + 42 + 6 * i;
                        if at + 6 > object.end {
                            return None;
                        }
                        let tag = u16::from_le_bytes(buf.get(at + 4..at + 6)?.try_into().ok()?);
                        names.push(
                            classes
                                .by_tag(tag)
                                .map_or_else(|| format!("{tag:#06x}"), |c| c.name.clone()),
                        );
                    }
                    Some(names.join(","))
                })()
                .unwrap_or_else(|| "-".into());
                let entry = subs_of
                    .entry((object.element_id, partition))
                    .or_insert((0, String::new()));
                if object.end - p >= entry.0 {
                    *entry = (object.end - p, subs);
                }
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
        let length = copies
            .iter()
            .filter(|(e, partition, ..)| {
                e == element && Some(partition) == by_partition.keys().next_back()
            })
            .map(|(_, _, length, ..)| *length)
            .max()
            .unwrap_or(0);
        println!(
            "slot {element} partitions {} highest {} highest-length {length} highest-subs {} takes {takes} because {because}",
            partitions.join(" "),
            listed.join(","),
            by_partition
                .keys()
                .next_back()
                .and_then(|partition| subs_of.get(&(*element, *partition)))
                .map_or("-", |(_, subs)| subs.as_str())
        );
    }
    println!("symbols {}", symbols.len());
    // What the schema declares for `GElement`: a member that can be long
    // would say what makes some objects tens of times longer (#2299).
    if let Ok(schema) = rf.schema() {
        for class in schema.classes.iter().filter(|c| c.name == "GElement") {
            let fields: Vec<String> = class
                .fields
                .iter()
                .map(|field| format!("{}:{:?}", field.name, field.field_type))
                .collect();
            println!("gelement-fields {}", fields.join(" "));
            println!(
                "gelement-schema declared {:?} parent-only {} fields-read {}",
                class.declared_field_count,
                class.was_parent_only,
                class.fields.len()
            );
        }
    }
    // The grammar's own count of GElement's members (#2299: the field table
    // above is best effort, and an entry made from a parent reference carries
    // none).
    for class in classes.classes.iter().filter(|c| c.name == "GElement") {
        println!(
            "gelement-grammar tag {} version {} field_count {}",
            class.tag, class.version, class.field_count
        );
    }
    let mut own = 0;
    let mut symbol = 0;
    for (element, partition, length, value, tail, class_word, head) in &copies {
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
                "object {element} partition {partition} length {length} slot {} class-word {class_word:#010x} head {head} tail {tail}",
                shown(*value)
            );
        }
    }
    Ok(())
}
