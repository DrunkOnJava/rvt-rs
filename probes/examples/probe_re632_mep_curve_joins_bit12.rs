//! #223, RE-632: bit 12 (`0x1000`) of a pipe's, duct's, conduit's, cable
//! tray's or wire's flag word against its own connectors.
//!
//! The word is read as RE-630 reads it: behind the record's
//! modification-history blocks, from each partition's leading record chain
//! ([`per::partition_record_chain`], RE-35). Each MEP curve's graph is read
//! with [`native_document::extract_graphs`]. Its `Connector` objects, one per
//! end, list in `m_arrRefs` the elements at that end, each with a connection
//! type (`m_connType`): 1 a join (RE-171), 4 the curve's system, 16 seen on
//! conduits run to an electrical panel. A curve can name itself there.
//!
//! The probe reads two things of each curve: whether a connector names
//! another element at all, and whether it names one that is not a system
//! (`m_connType` other than 4).
//!
//! Prints `curves N` and per class the set and clear counts, then, for each
//! reading, `claim <reading>: <true&set> <true&clear> <false&set>
//! <false&clear>` and the first ten curves that break it, then the set
//! curves by the connection types they name, and the references to other
//! elements by connection type. Counts, ElementIds and words
//! only.
//!
//! Revit 2024 to 2027 only, as RE-630.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re632_mep_curve_joins_bit12 -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::partition_element_records as per;
use serde_json::Value;

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

/// Bytes from a record's start to its core with no history block.
const CORE: usize = 0x12;
/// Bytes per modification-history block.
const HISTORY_BLOCK: usize = 22;
/// The word past the core's start.
const WORD: usize = 52;
/// Bit 12.
const BIT: u32 = 0x1000;
/// The connection type that names the curve's system.
const SYSTEM: i64 = 4;

/// The MEP curve classes read.
const CLASSES: [&str; 7] = [
    "RbsPipeCurve",
    "RbsFlexPipeCurve",
    "RbsDuctCurve",
    "RbsFlexDuctCurve",
    "RbsConduitCurve",
    "CableTray",
    "RbsWireCurve",
];

/// An ElementId value, as `{"m_id": {"m_id64": n}}` (2024 on) or
/// `{"m_id": {"m_id": n}}`.
fn element_id(value: &Value) -> Option<i64> {
    let inner = value.get("m_id")?;
    inner.get("m_id64").or_else(|| inner.get("m_id"))?.as_i64()
}

/// One curve as the probe reads it.
struct Curve {
    id: u64,
    class: String,
    word: u32,
    /// The connection types of the references to other elements.
    types: BTreeSet<i64>,
    /// How many references to other elements it has, by connection type.
    references: BTreeMap<i64, usize>,
}

impl Curve {
    fn names_another(&self) -> bool {
        !self.types.is_empty()
    }

    fn names_another_not_system(&self) -> bool {
        self.types.iter().any(|&t| t != SYSTEM)
    }
}

/// Each record's word, by ElementId, from the record chain.
fn words(rf: &mut RevitFile, marker: &[u8; 8]) -> anyhow::Result<BTreeMap<u64, u32>> {
    let mut out = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        for span in per::partition_record_chain(buf, marker) {
            let Some(count) = u16_at(buf, span.start + 0x0e) else {
                continue;
            };
            let core = span.start + CORE + HISTORY_BLOCK * usize::from(count);
            if core + WORD + 4 > span.end {
                continue;
            }
            if let Some(word) = u32_at(buf, core + WORD) {
                out.insert(span.element_id, word);
            }
        }
    }
    Ok(out)
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    if !(2024..=2027).contains(&version) {
        println!("not read: Revit {version} (2024 to 2027 only)");
        return Ok(());
    }
    let Some(marker) = per::file_bbox_marker(&mut rf, version) else {
        println!("not read: no bbox marker for Revit {version}");
        return Ok(());
    };
    let words = words(&mut rf, &marker)?;

    let options = Options {
        selected_classes: CLASSES.iter().map(|c| c.to_string()).collect(),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut curves: Vec<Curve> = Vec::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let (Some(&word), Some(graph)) = (words.get(&id), record.graph.as_ref()) else {
            return Ok(());
        };
        let Some(class) = graph.objects.first().map(|o| o.class_name.clone()) else {
            return Ok(());
        };
        let mut references: BTreeMap<i64, usize> = BTreeMap::new();
        for object in graph.objects.iter().filter(|o| o.class_name == "Connector") {
            let fields = serde_json::to_value(&object.fields).unwrap_or(Value::Null);
            let refs = fields
                .get("m_arrRefs")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for reference in refs {
                let other = reference.get("m_id").and_then(element_id);
                let kind = reference.get("m_connType").and_then(Value::as_i64);
                if let (Some(other), Some(kind)) = (other, kind) {
                    if other != id as i64 {
                        *references.entry(kind).or_default() += 1;
                    }
                }
            }
        }
        curves.push(Curve {
            id,
            class,
            word,
            types: references.keys().copied().collect(),
            references,
        });
        Ok(())
    })?;
    println!("curves {}", curves.len());
    let mut by_class: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
    for curve in &curves {
        let entry = by_class.entry(curve.class.as_str()).or_default();
        entry[usize::from(curve.word & BIT == 0)] += 1;
    }
    for (class, [set, clear]) in &by_class {
        println!("class {class} set {set} clear {clear}");
    }

    type Reading = fn(&Curve) -> bool;
    let readings: [(&str, Reading); 2] = [
        ("names another element", Curve::names_another),
        (
            "names another element, not its system",
            Curve::names_another_not_system,
        ),
    ];
    for (name, reading) in readings {
        let mut tally = [0usize; 4];
        let mut breaks = Vec::new();
        for curve in &curves {
            let (truth, set) = (reading(curve), curve.word & BIT != 0);
            tally[match (truth, set) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }] += 1;
            if truth != set && breaks.len() < 10 {
                breaks.push(format!(
                    "{} {} {:#x} types {:?}",
                    curve.id, curve.class, curve.word, curve.types
                ));
            }
        }
        let [a, b, c, d] = tally;
        println!("claim bit12 MEP curve {name}: {a} {b} {c} {d}");
        for line in breaks {
            println!("break {name}: {line}");
        }
    }

    let mut set_by_types: BTreeMap<String, usize> = BTreeMap::new();
    for curve in curves.iter().filter(|c| c.word & BIT != 0) {
        let key = curve
            .types
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(",");
        *set_by_types.entry(key).or_default() += 1;
    }
    for (types, count) in &set_by_types {
        println!("set naming types [{types}] {count}");
    }
    let mut references: BTreeMap<i64, usize> = BTreeMap::new();
    for (kind, count) in curves.iter().flat_map(|c| &c.references) {
        *references.entry(*kind).or_default() += count;
    }
    for (kind, count) in &references {
        println!("references of type {kind} {count}");
    }
    let system_only = curves
        .iter()
        .filter(|c| c.names_another() && !c.names_another_not_system())
        .count();
    println!("system only {system_only}");
    Ok(())
}
