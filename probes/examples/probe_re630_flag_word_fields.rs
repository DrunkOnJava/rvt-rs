//! #223, RE-630: bits of the element record's flag word against the
//! element's own decoded fields, on every project record of a Revit 2024 to
//! 2027 file.
//!
//! The word is read from each record of a partition's leading chain
//! ([`per::partition_record_chain`], RE-35), behind the record's
//! modification-history blocks: the `u16` count at `+0x0e` puts the core
//! 22 bytes later per block, so the word is at `+0x46 + 22 * count`, the
//! class tag 4 bytes after it and the header's ids (category, family, owner
//! view, design option, owner, misc) at `+0x12 + 22 * count`. RE-128 and
//! RE-261 read `+0x46` behind the bbox marker, which finds only the records
//! without history blocks.
//!
//! FACTS under test, puzzbobb's rows on #223 (2026-10-26) and their
//! exceptions:
//! - bit 0 (`0x1`) on a `FamilyInstance`: it has a curve driver
//!   (`m_pCurveDriver` set).
//! - bit 5 (`0x20`) on a `FamilySymbol`: `m_active`.
//! - bit 7 (`0x80`): a `WallSweep` whose `m_typeId` is -1; on a
//!   `FamilySymbol`, set only with a geometry table (`m_pGeomTable`); never
//!   on a system type.
//! - bit 14 (`0x4000`) on an `ElementGroup`: not nested in another group
//!   (`m_unplacedOwnerId` -1).
//! - bit 20 (`0x100000`) on a `FamilyInstance`: `m_structType` 1 (beam).
//! - bit 21 (`0x200000`) on a `FamilySymbol`: `m_partitionSurrogateId` -1.
//! - bit 12 (`0x1000`) on a `RoomElem`: placed (`m_bIsLocationless` false)
//!   and not a member of a group type (`m_unplacedOwnerId` -1).
//! - bit 11 (`0x800`) on a `RoomElem`: `m_dCalculatedSupplyAirflow` 0.
//! - bit 1 (`0x2`) on an `ElementGroup`: the header names an owner view.
//! - bit 4 (`0x10`): carried from an older release's header. The probe
//!   prints the records that carry it and a hash of their ids, so two saves
//!   of one project can be compared.
//!
//! Output:
//!   records <n> (<n> with a history block)
//!   claim <name>: <reading true, bit set> <true, clear> <false, set> <false, clear>
//!   break <name> <id> <class> <word>        (first 10 per claim)
//!   symbol active=<b> geometry-table=<b> bit5=<b> bit7=<b> <records>
//!   bit7 <class> <set> of <records>         (classes with any set)
//!   bit4 <records> ids-fnv1a <hash>
//!
//! It prints counts, ElementIds and words only, no coordinate.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re630_flag_word_fields -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::partition_element_records as per;
use serde_json::Value;

/// A record's header as the probe reads it.
struct Header {
    class: String,
    word: u32,
    owner_view: i64,
    unplaced_owner: i64,
}

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

fn i64_at(buf: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_le_bytes(buf.get(at..at + 8)?.try_into().ok()?))
}

/// Bytes from a record's start to its header's ids with no history block:
/// the 16-byte record header and a `u16`.
const CORE: usize = 0x12;
/// Bytes per modification-history block.
const HISTORY_BLOCK: usize = 22;
/// The word, and the class tag, past the core's start.
const WORD: usize = 52;
const CLASS: usize = 56;
/// The owner view's and the owner's ElementIds past the core's start.
const OWNER_VIEW: usize = 16;
const UNPLACED_OWNER: usize = 32;

/// An ElementId field's value, as `{"m_id": {"m_id64": n}}` (2024 on) or
/// `{"m_id": {"m_id": n}}`.
fn id(fields: &Value, name: &str) -> Option<i64> {
    let inner = fields.get(name)?.get("m_id")?;
    inner.get("m_id64").or_else(|| inner.get("m_id"))?.as_i64()
}

/// Whether a pointer field points at an object.
fn pointer_set(fields: &Value, name: &str) -> Option<bool> {
    let pointer = fields.get(name)?;
    pointer.get("pointer_token")?;
    Some(pointer.get("class_tag").is_some_and(|tag| !tag.is_null()))
}

/// One reading of one bit on one class.
struct Claim {
    name: &'static str,
    class: &'static str,
    bit: u32,
    reading: fn(&Value, &Header, &BTreeMap<u64, Header>) -> Option<bool>,
}

const CLAIMS: &[Claim] = &[
    Claim {
        name: "bit0 FamilyInstance has m_pCurveDriver",
        class: "FamilyInstance",
        bit: 0,
        reading: |f, _, _| pointer_set(f, "m_pCurveDriver"),
    },
    Claim {
        name: "bit5 FamilySymbol m_active",
        class: "FamilySymbol",
        bit: 5,
        reading: |f, _, _| f.get("m_active")?.as_bool(),
    },
    Claim {
        name: "bit7 FamilySymbol has m_pGeomTable",
        class: "FamilySymbol",
        bit: 7,
        reading: |f, _, _| pointer_set(f, "m_pGeomTable"),
    },
    Claim {
        name: "bit7 WallSweep m_typeId -1",
        class: "WallSweep",
        bit: 7,
        reading: |f, _, _| Some(id(f, "m_typeId")? == -1),
    },
    Claim {
        name: "bit14 ElementGroup m_unplacedOwnerId -1",
        class: "ElementGroup",
        bit: 14,
        reading: |f, _, _| Some(id(f, "m_unplacedOwnerId")? == -1),
    },
    Claim {
        name: "bit20 FamilyInstance m_structType 1",
        class: "FamilyInstance",
        bit: 20,
        reading: |f, _, _| Some(f.get("m_structType")?.as_i64()? == 1),
    },
    Claim {
        name: "bit21 FamilySymbol m_partitionSurrogateId -1",
        class: "FamilySymbol",
        bit: 21,
        reading: |f, _, _| Some(id(f, "m_partitionSurrogateId")? == -1),
    },
    Claim {
        name: "bit12 RoomElem placed",
        class: "RoomElem",
        bit: 12,
        reading: |f, _, _| Some(!f.get("m_bIsLocationless")?.as_bool()?),
    },
    Claim {
        name: "bit12 RoomElem placed, not in a group type",
        class: "RoomElem",
        bit: 12,
        reading: |f, _, headers| {
            let placed = !f.get("m_bIsLocationless")?.as_bool()?;
            let owner = id(f, "m_unplacedOwnerId")?;
            let in_group_type = owner != -1
                && headers
                    .get(&(owner as u64))
                    .is_some_and(|h| h.class == "ElementGroupType");
            Some(placed && !in_group_type)
        },
    },
    Claim {
        name: "bit11 RoomElem m_dCalculatedSupplyAirflow 0",
        class: "RoomElem",
        bit: 11,
        reading: |f, _, _| Some(f.get("m_dCalculatedSupplyAirflow")?.as_f64()? == 0.0),
    },
    Claim {
        name: "bit1 ElementGroup header names an owner view",
        class: "ElementGroup",
        bit: 1,
        reading: |_, h, _| Some(h.owner_view != -1),
    },
];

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
    let schema = rf.schema_classes()?;
    let mut headers: BTreeMap<u64, Header> = BTreeMap::new();
    let mut with_history = 0usize;
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        for span in per::partition_record_chain(buf, &marker) {
            let Some(count) = u16_at(buf, span.start + 0x0e) else {
                continue;
            };
            let core = span.start + CORE + HISTORY_BLOCK * usize::from(count);
            if core + CLASS + 2 > span.end {
                continue;
            }
            let (Some(word), Some(tag), Some(owner_view), Some(unplaced_owner)) = (
                u32_at(buf, core + WORD),
                u16_at(buf, core + CLASS),
                i64_at(buf, core + OWNER_VIEW),
                i64_at(buf, core + UNPLACED_OWNER),
            ) else {
                continue;
            };
            if count > 0 {
                with_history += 1;
            }
            let class = schema
                .by_tag(tag)
                .map_or_else(|| format!("tag{tag}"), |c| c.name.clone());
            headers.insert(
                span.element_id,
                Header {
                    class,
                    word,
                    owner_view,
                    unplaced_owner,
                },
            );
        }
    }
    println!(
        "records {} ({with_history} with a history block)",
        headers.len()
    );

    let classes: BTreeSet<String> = CLAIMS.iter().map(|c| c.class.to_string()).collect();
    let options = Options {
        selected_classes: classes,
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut fields: Vec<(u64, String, Value)> = Vec::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        if let Some(first) = record.graph.as_ref().and_then(|g| g.objects.first()) {
            let value = serde_json::to_value(&first.fields).unwrap_or(Value::Null);
            fields.push((record.identity.element_id, first.class_name.clone(), value));
        }
        Ok(())
    })?;

    let mut tallies = vec![[0usize; 4]; CLAIMS.len()];
    let mut breaks: Vec<Vec<String>> = vec![Vec::new(); CLAIMS.len()];
    let mut symbols: BTreeMap<(bool, bool, bool, bool), usize> = BTreeMap::new();
    for (element_id, class, value) in &fields {
        let Some(header) = headers.get(element_id) else {
            continue;
        };
        if class == "FamilySymbol" {
            if let (Some(active), Some(table)) = (
                value.get("m_active").and_then(Value::as_bool),
                pointer_set(value, "m_pGeomTable"),
            ) {
                let key = (
                    active,
                    table,
                    header.word & 0x20 != 0,
                    header.word & 0x80 != 0,
                );
                *symbols.entry(key).or_default() += 1;
            }
        }
        for (index, claim) in CLAIMS.iter().enumerate() {
            if claim.class != class {
                continue;
            }
            let Some(reading) = (claim.reading)(value, header, &headers) else {
                continue;
            };
            let set = header.word >> claim.bit & 1 == 1;
            tallies[index][match (reading, set) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }] += 1;
            if reading != set && breaks[index].len() < 10 {
                breaks[index].push(format!(
                    "{element_id} {class} {:#x} owner {}",
                    header.word, header.unplaced_owner
                ));
            }
        }
    }
    for (index, claim) in CLAIMS.iter().enumerate() {
        let [a, b, c, d] = tallies[index];
        println!("claim {}: {a} {b} {c} {d}", claim.name);
        for line in &breaks[index] {
            println!("break {} {line}", claim.name);
        }
    }
    for ((active, table, five, seven), n) in &symbols {
        println!(
            "symbol active={active} geometry-table={table} bit5={} bit7={} {n}",
            u8::from(*five),
            u8::from(*seven)
        );
    }

    let mut bit7: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for header in headers.values() {
        let entry = bit7.entry(&header.class).or_default();
        entry.1 += 1;
        if header.word & 0x80 != 0 {
            entry.0 += 1;
        }
    }
    // A class with no bit 7 in this file is printed too, so that totals over
    // several files count all of its records.
    for (class, (set, total)) in &bit7 {
        println!("bit7 {class} {set} of {total}");
    }

    // FNV-1a over the ascending ids with bit 4, to compare two saves.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut carried = 0usize;
    for (element_id, header) in &headers {
        if header.word & 0x10 == 0 {
            continue;
        }
        carried += 1;
        for byte in element_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    println!("bit4 {carried} ids-fnv1a {hash:016x}");
    Ok(())
}
