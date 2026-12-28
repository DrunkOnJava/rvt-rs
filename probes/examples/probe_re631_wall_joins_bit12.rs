//! #223, RE-631: bit 12 (`0x1000`) of a wall's flag word against the wall's
//! own joins.
//!
//! The word is read as RE-630 reads it: behind the record's
//! modification-history blocks, from each partition's leading record chain
//! ([`per::partition_record_chain`], RE-35). Each `SWall` record's graph is
//! read with [`native_document::extract_graphs`], and the probe takes from it:
//!
//! - the wall's end joins: `VWallDriver.m_controlJoinsSet`, one entry per
//!   joined end (`m_index`), listing the elements at that join and the end of
//!   each that meets it (`m_joinedEnd`);
//! - whether the graph holds a `WallEmbedWallGStep` (another wall is embedded
//!   in this one, and `m_instId` names it, RE-335), a `StructVWallUserData` (a
//!   structural wall), a `HostPanelInfo` (a wall that is a curtain wall's
//!   panel), and its `m_designOptionId`.
//!
//! It also lists, from every wall's join set, the walls another wall names
//! with an end code other than 0 or 1, the walls that only meet another
//! wall's end along their length.
//!
//! Prints, for each reading, `claim <reading>: <true&set> <true&clear>
//! <false&set> <false&clear>` and the first ten walls that break it, then
//! the set walls by what makes the reading true and the clear walls by kind.
//! Counts, ElementIds and words only.
//!
//! Revit 2024 to 2027 only, as RE-630.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re631_wall_joins_bit12 -- MODEL.rvt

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

/// An ElementId value, as `{"m_id": {"m_id64": n}}` (2024 on) or
/// `{"m_id": {"m_id": n}}`.
fn element_id(value: &Value) -> Option<i64> {
    let inner = value.get("m_id")?;
    inner.get("m_id64").or_else(|| inner.get("m_id"))?.as_i64()
}

/// One wall as the probe reads it.
struct Wall {
    id: u64,
    word: u32,
    joined: bool,
    /// Another wall is embedded in it.
    holds_wall: bool,
    structural: bool,
    panel: bool,
    in_option: bool,
}

/// Each wall's word, by ElementId, from the record chain.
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
        selected_classes: BTreeSet::from(["SWall".to_string()]),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut walls: Vec<Wall> = Vec::new();
    // Walls another wall's join names with an end code other than 0 or 1.
    let mut met_along: BTreeSet<i64> = BTreeSet::new();
    // Walls whose word or graph isn't read: no reading below says anything of them.
    let mut unread = 0usize;
    native_document::extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let (Some(&word), Some(graph)) = (words.get(&id), record.graph.as_ref()) else {
            unread += 1;
            return Ok(());
        };
        let has = |class: &str| graph.objects.iter().any(|o| o.class_name == class);
        let mut joined = false;
        for object in graph
            .objects
            .iter()
            .filter(|o| o.class_name == "VWallDriver")
        {
            let fields = serde_json::to_value(&object.fields).unwrap_or(Value::Null);
            let Some(ends) = fields.get("m_controlJoinsSet").and_then(Value::as_array) else {
                continue;
            };
            joined |= !ends.is_empty();
            for end in ends {
                let infos = end
                    .pointer("/m_JoinInfo/m_info")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                for info in infos {
                    let other = info.get("m_elemId").and_then(element_id);
                    let code = info.get("m_joinedEnd").and_then(Value::as_i64);
                    if let (Some(other), Some(code)) = (other, code) {
                        if other != id as i64 && code > 1 {
                            met_along.insert(other);
                        }
                    }
                }
            }
        }
        let first = graph
            .objects
            .first()
            .map(|o| serde_json::to_value(&o.fields).unwrap_or(Value::Null))
            .unwrap_or(Value::Null);
        let in_option = first
            .get("m_designOptionId")
            .and_then(element_id)
            .is_some_and(|option| option != -1);
        walls.push(Wall {
            id,
            word,
            joined,
            holds_wall: has("WallEmbedWallGStep"),
            structural: has("StructVWallUserData"),
            panel: has("HostPanelInfo"),
            in_option,
        });
        Ok(())
    })?;
    println!("walls {} unread {unread}", walls.len());

    type Reading = fn(&Wall) -> bool;
    let readings: [(&str, Reading); 3] = [
        ("an end joined", |w| w.joined),
        ("an end joined or holds a wall", |w| {
            w.joined || w.holds_wall
        }),
        ("an end joined, holds a wall or structural", |w| {
            w.joined || w.holds_wall || w.structural
        }),
    ];
    for (name, reading) in readings {
        let mut tally = [0usize; 4];
        let mut breaks = Vec::new();
        for wall in &walls {
            let (truth, set) = (reading(wall), wall.word & BIT != 0);
            tally[match (truth, set) {
                (true, true) => 0,
                (true, false) => 1,
                (false, true) => 2,
                (false, false) => 3,
            }] += 1;
            if truth != set && breaks.len() < 10 {
                breaks.push(format!(
                    "{} {:#x} joined {} holds a wall {} structural {}",
                    wall.id,
                    wall.word,
                    wall.joined as u8,
                    wall.holds_wall as u8,
                    wall.structural as u8
                ));
            }
        }
        let [a, b, c, d] = tally;
        println!("claim bit12 SWall {name}: {a} {b} {c} {d}");
        for line in breaks {
            println!("break {name}: {line}");
        }
    }

    let set: Vec<&Wall> = walls.iter().filter(|w| w.word & BIT != 0).collect();
    let clear: Vec<&Wall> = walls.iter().filter(|w| w.word & BIT == 0).collect();
    let count = |list: &[&Wall], test: fn(&Wall) -> bool| list.iter().filter(|w| test(w)).count();
    println!(
        "set {} joined {} holds-a-wall-only {} structural-only {} none {}",
        set.len(),
        count(&set, |w| w.joined),
        count(&set, |w| !w.joined && w.holds_wall),
        count(&set, |w| !w.joined && !w.holds_wall && w.structural),
        count(&set, |w| !w.joined && !w.holds_wall && !w.structural),
    );
    println!(
        "clear {} panel {} design-option {} other {}",
        clear.len(),
        count(&clear, |w| w.panel),
        count(&clear, |w| !w.panel && w.in_option),
        count(&clear, |w| !w.panel && !w.in_option),
    );
    let along: Vec<&Wall> = walls
        .iter()
        .filter(|w| {
            !w.joined && !w.holds_wall && !w.structural && met_along.contains(&(w.id as i64))
        })
        .collect();
    println!(
        "met along their length only {} set {} clear {}",
        along.len(),
        along.iter().filter(|w| w.word & BIT != 0).count(),
        along.iter().filter(|w| w.word & BIT == 0).count(),
    );
    Ok(())
}
