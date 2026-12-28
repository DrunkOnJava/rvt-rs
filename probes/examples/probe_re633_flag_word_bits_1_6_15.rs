//! #223, RE-633: bits 1 (`0x2`), 6 (`0x40`) and 15 (`0x8000`) of the flag
//! word against the element's own fields, on the classes where they are on
//! some records and not others.
//!
//! The word is read as RE-630 reads it: behind the record's
//! modification-history blocks, from each partition's leading record chain
//! ([`per::partition_record_chain`], RE-35), with the record's class from
//! its tag. Each record of the classes below is read with
//! [`native_document::extract_graphs`], a `FamilySymbol`'s family from its
//! `m_familyId`, and a family instance's owner's class from the chain. The
//! readings, per class and bit:
//!
//! - `CurveElem`: bits 6 and 15, owned by a view (`m_ownerDBViewId`), a
//!   member of a sketch (`SketchMembership`) or an area boundary
//!   (`m_isAreaMeasurementScheme`); bit 1, that or a 3D path curve
//!   (`Path3dMembership`);
//! - `FamilyInstance`: bits 1 and 6, owned by a view or by a `PartMaker`;
//!   bit 15, owned by a `PartMaker`;
//! - `ElementGroup`: bit 1, no member (`ElementIdIndexPairSet`) without the
//!   bit, and owned by a view or with no model extent (its reference planes'
//!   envelope the empty box); bits 6 and 15, a detail group
//!   (`m_isDetailPresentationType`);
//! - `RoomElem`: bits 1 and 6, no `ElectricalLoadAreaData`; bit 15, that and
//!   not an area (`m_areaSchemeId` -1);
//! - `ZoneElement`: bit 6, no `AreaBasedLoadData`; bit 15, never;
//! - `FamilySymbol`: bit 1, inactive (`m_active` false) or of a family that
//!   is not a model family (`Family.m_isModel` false);
//! - `SysMullionFamSym`, `SysPanelFamSym`: bit 1, inactive;
//! - `RvtLinkSymbol`: bit 1, not loaded (`m_shouldLoadSource` false);
//! - `FaceSplitter`: bits 1 and 6, owned by a view;
//! - `ReferencePoint`: bit 1, in a family (`m_famId` set);
//! - `ImportInstance`, from its header: all three bits, owned by a view;
//!   `MasterImportSymbol` and `SlaveImportSymbol`, bits 1 and 6 (and 15 on
//!   the master) when the import instance of their category is, or when
//!   the project holds none (an import inside a loaded family); bit 15 on
//!   a slave symbol, when the project holds none.
//!
//! Prints `claim bit<N> <class> <reading>: <true&set> <true&clear>
//! <false&set> <false&clear>` and the first ten records that break it, then
//! how many groups have a member in the chain at all, how a group's own box
//! compares with its members' (all of them, without those that have bit 1,
//! and without its sketches and the lines that have it), how the three bits nest over every record of the file, and per bit the
//! classes where it varies. Counts, ElementIds and words only.
//!
//! Revit 2024 to 2027 only, as RE-630.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re633_flag_word_bits_1_6_15 -- MODEL.rvt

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

fn i64_at(buf: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_le_bytes(buf.get(at..at + 8)?.try_into().ok()?))
}

/// Bytes from a record's start to its core with no history block.
const CORE: usize = 0x12;
/// Bytes per modification-history block.
const HISTORY_BLOCK: usize = 22;
/// The word and the class tag past the core's start.
const WORD: usize = 52;
const TAG: usize = 56;
/// The header's owner view past the core's start (RE-630).
const OWNER_VIEW: usize = 16;
/// The `Outline` marker and the six box doubles past the core's start.
const BOX_MARKER: usize = 62;
const BOX: usize = 70;
/// How close two box faces are to be the same, in feet.
const SAME_FT: f64 = 1e-3;
const BIT1: u32 = 0x2;
const BIT6: u32 = 0x40;
const BIT15: u32 = 0x8000;

/// The classes read, `Family` for its `m_isModel`.
const CLASSES: [&str; 12] = [
    "CurveElem",
    "FamilyInstance",
    "ElementGroup",
    "RoomElem",
    "ZoneElement",
    "FamilySymbol",
    "SysMullionFamSym",
    "SysPanelFamSym",
    "RvtLinkSymbol",
    "FaceSplitter",
    "ReferencePoint",
    "Family",
];

/// An ElementId value, as `{"m_id": {"m_id64": n}}` (2024 on) or
/// `{"m_id": {"m_id": n}}`.
fn element_id(value: &Value) -> Option<i64> {
    let inner = value.get("m_id")?;
    inner.get("m_id64").or_else(|| inner.get("m_id"))?.as_i64()
}

/// A record's box: minimum corner, then maximum corner.
type Box6 = [f64; 6];

/// By ElementId, from the record chain: each record's word and class name,
/// its header's category and owner view, and its box where it has one.
struct Chain {
    words: BTreeMap<u64, (u32, String)>,
    headers: BTreeMap<u64, (i64, i64)>,
    boxes: BTreeMap<u64, Box6>,
}

/// The box behind the word, or `None` where the record has none.
fn box_at(buf: &[u8], core: usize, end: usize, marker: &[u8; 8]) -> Option<Box6> {
    if core + BOX + 48 > end || buf.get(core + BOX_MARKER..core + BOX)? != marker {
        return None;
    }
    let mut out = [0.0; 6];
    for (index, slot) in out.iter_mut().enumerate() {
        let at = core + BOX + 8 * index;
        *slot = f64::from_le_bytes(buf.get(at..at + 8)?.try_into().ok()?);
    }
    let ordered = (0..3).all(|axis| out[axis] <= out[axis + 3]);
    (ordered && out.iter().all(|v| v.is_finite()) && out != [0.0; 6]).then_some(out)
}

/// The smallest box around `boxes`, or `None` for none.
fn union<'a>(boxes: impl Iterator<Item = &'a Box6>) -> Option<Box6> {
    boxes.copied().reduce(|mut a, b| {
        for axis in 0..3 {
            a[axis] = a[axis].min(b[axis]);
            a[axis + 3] = a[axis + 3].max(b[axis + 3]);
        }
        a
    })
}

fn same_box(a: &Box6, b: &Box6) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < SAME_FT)
}

/// Whether `inner` reaches past `outer` on any side.
fn sticks_out(inner: &Box6, outer: &Box6) -> bool {
    (0..3).any(|axis| {
        inner[axis] < outer[axis] - SAME_FT || inner[axis + 3] > outer[axis + 3] + SAME_FT
    })
}

fn records(rf: &mut RevitFile, marker: &[u8; 8]) -> anyhow::Result<Chain> {
    let schema = rf.schema_classes()?;
    let mut out = BTreeMap::new();
    let mut headers = BTreeMap::new();
    let mut boxes = BTreeMap::new();
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        for span in per::partition_record_chain(buf, marker) {
            let Some(count) = u16_at(buf, span.start + 0x0e) else {
                continue;
            };
            let core = span.start + CORE + HISTORY_BLOCK * usize::from(count);
            if core + TAG + 2 > span.end {
                continue;
            }
            let (Some(word), Some(tag)) = (u32_at(buf, core + WORD), u16_at(buf, core + TAG))
            else {
                continue;
            };
            let class = schema
                .by_tag(tag)
                .map_or_else(|| format!("tag{tag}"), |c| c.name.clone());
            out.insert(span.element_id, (word, class));
            if let (Some(category), Some(view)) =
                (i64_at(buf, core), i64_at(buf, core + OWNER_VIEW))
            {
                headers.insert(span.element_id, (category, view));
            }
            if let Some(found) = box_at(buf, core, span.end, marker) {
                boxes.insert(span.element_id, found);
            }
        }
    }
    Ok(Chain {
        words: out,
        headers,
        boxes,
    })
}

/// One record as the probe reads it: per bit, the reading's name and value.
struct Record {
    id: u64,
    class: String,
    word: u32,
    readings: Vec<(u32, &'static str, bool)>,
    note: String,
}

/// A reading's four counts and the first records that break it.
type Tally = ([usize; 4], Vec<String>);

/// A `FamilySymbol` read before its family: id, word, active, family.
type Symbol = (u64, u32, bool, i64);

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
    let Chain {
        words: chain,
        headers,
        boxes,
    } = records(&mut rf, &marker)?;

    let options = Options {
        selected_classes: CLASSES.iter().map(|c| c.to_string()).collect(),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut read: Vec<Record> = Vec::new();
    let mut symbols: Vec<Symbol> = Vec::new();
    let mut groups: Vec<(u64, u32, Vec<u64>)> = Vec::new();
    let mut model_families: BTreeMap<i64, bool> = BTreeMap::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let (Some((word, _)), Some(graph)) = (chain.get(&id), record.graph.as_ref()) else {
            return Ok(());
        };
        let Some(first) = graph.objects.first() else {
            return Ok(());
        };
        let class = first.class_name.clone();
        let fields = serde_json::to_value(&first.fields).unwrap_or(Value::Null);
        let has = |name: &str| graph.objects.iter().any(|o| o.class_name == name);
        let set_id = |name: &str| fields.get(name).and_then(element_id).filter(|&v| v != -1);
        let flag = |name: &str| fields.get(name).and_then(Value::as_bool) == Some(true);
        let view = set_id("m_ownerDBViewId").is_some();
        let mut note = String::new();
        let readings: Vec<(u32, &'static str, bool)> = match class.as_str() {
            "Family" => {
                model_families.insert(id as i64, flag("m_isModel"));
                return Ok(());
            }
            "FamilySymbol" => {
                let family = set_id("m_familyId").unwrap_or(-1);
                symbols.push((id, *word, flag("m_active"), family));
                return Ok(());
            }
            "CurveElem" => {
                let visibility = fields
                    .pointer("/m_famElemVisibility/m_flags")
                    .and_then(Value::as_i64)
                    .unwrap_or(-1);
                note = format!("famElemVisibility {visibility}");
                let owned = view || has("SketchMembership") || flag("m_isAreaMeasurementScheme");
                let path3d = has("Path3dMembership");
                vec![
                    (
                        BIT1,
                        "owned by a view, in a sketch, an area boundary or a 3D path",
                        owned || path3d,
                    ),
                    (
                        BIT6,
                        "owned by a view, in a sketch or an area boundary",
                        owned,
                    ),
                    (
                        BIT15,
                        "owned by a view, in a sketch or an area boundary",
                        owned,
                    ),
                ]
            }
            "FamilyInstance" => {
                let owner_class = set_id("m_ownerElemId")
                    .and_then(|o| u64::try_from(o).ok())
                    .and_then(|o| chain.get(&o))
                    .map_or("-", |(_, c)| c.as_str())
                    .to_string();
                let part = owner_class == "PartMaker";
                note = format!("owner {owner_class}");
                vec![
                    (BIT1, "owned by a view or by a PartMaker", view || part),
                    (BIT6, "owned by a view or by a PartMaker", view || part),
                    (BIT15, "owned by a PartMaker", part),
                ]
            }
            "ElementGroup" => {
                let detail = flag("m_isDetailPresentationType");
                // A group with no model extent: its reference planes' envelope
                // is the empty box, corners (1, 1) and (0, 0).
                let empty = graph.objects.iter().any(|o| {
                    o.class_name == "Plane"
                        && serde_json::to_value(&o.fields)
                            .ok()
                            .and_then(|f| f.pointer("/m_Envelope/m_corners").cloned())
                            == Some(serde_json::json!([[1.0, 1.0], [0.0, 0.0]]))
                });
                let members: Vec<u64> = graph
                    .objects
                    .iter()
                    .filter(|o| o.class_name == "ElementIdIndexPairSet")
                    .filter_map(|o| serde_json::to_value(&o.fields).ok())
                    .filter_map(|f| f.get("m_data").and_then(Value::as_array).cloned())
                    .flatten()
                    .filter_map(|pair| pair.get("m_elementId").and_then(element_id))
                    .filter_map(|member| u64::try_from(member).ok())
                    .collect();
                let all_have = |mask: u32| {
                    members
                        .iter()
                        .filter_map(|m| chain.get(m))
                        .all(|(w, _)| w & mask != 0)
                };
                let all = [all_have(BIT1), all_have(BIT6), all_have(BIT15)];
                groups.push((id, *word, members));
                note = format!("empty extent {empty}");
                vec![
                    (BIT1, "no member without the bit", all[0]),
                    (BIT6, "no member without the bit", all[1]),
                    (BIT15, "no member without the bit", all[2]),
                    (BIT1, "owned by a view, or no model extent", view || empty),
                    (BIT6, "a detail group", detail),
                    (BIT15, "a detail group", detail),
                ]
            }
            "RoomElem" => {
                let not_load = !has("ElectricalLoadAreaData");
                let room = not_load && set_id("m_areaSchemeId").is_none();
                vec![
                    (BIT1, "not an electrical load area", not_load),
                    (BIT6, "not an electrical load area", not_load),
                    (BIT15, "a room or space", room),
                ]
            }
            "ZoneElement" => vec![
                (BIT6, "not an area-based load", !has("AreaBasedLoadData")),
                (BIT15, "never", false),
            ],
            "SysMullionFamSym" | "SysPanelFamSym" => {
                vec![(BIT1, "inactive", !flag("m_active"))]
            }
            "RvtLinkSymbol" => vec![(BIT1, "not loaded", !flag("m_shouldLoadSource"))],
            "FaceSplitter" => vec![
                (BIT1, "owned by a view", view),
                (BIT6, "owned by a view", view),
            ],
            "ReferencePoint" => vec![(BIT1, "in a family", set_id("m_famId").is_some())],
            _ => return Ok(()),
        };
        read.push(Record {
            id,
            class,
            word: *word,
            readings,
            note,
        });
        Ok(())
    })?;
    // Imports, from the chain's headers alone: an import instance owned by a
    // view, and the import symbols of its category.
    let mut view_imports: BTreeMap<i64, bool> = BTreeMap::new();
    for (id, (_, class)) in &chain {
        if class == "ImportInstance" {
            if let Some(&(category, view)) = headers.get(id) {
                *view_imports.entry(category).or_default() |= view != -1;
            }
        }
    }
    for (id, (word, class)) in &chain {
        let names: &[(u32, &'static str)] = match class.as_str() {
            "ImportInstance" => &[
                (BIT1, "owned by a view"),
                (BIT6, "owned by a view"),
                (BIT15, "owned by a view"),
            ],
            "MasterImportSymbol" => &[
                (BIT1, "its import is owned by a view, or not in the project"),
                (BIT6, "its import is owned by a view, or not in the project"),
                (
                    BIT15,
                    "its import is owned by a view, or not in the project",
                ),
            ],
            "SlaveImportSymbol" => &[
                (BIT1, "its import is owned by a view, or not in the project"),
                (BIT6, "its import is owned by a view, or not in the project"),
                (BIT15, "its import is not in the project"),
            ],
            _ => continue,
        };
        let Some(&(category, view)) = headers.get(id) else {
            continue;
        };
        let import = view_imports.get(&category).copied();
        let truth = |name: &str| match class.as_str() {
            "ImportInstance" => view != -1,
            _ if name == "its import is not in the project" => import.is_none(),
            _ => import.unwrap_or(true),
        };
        read.push(Record {
            id: *id,
            class: class.clone(),
            word: *word,
            readings: names
                .iter()
                .map(|&(bit, name)| (bit, name, truth(name)))
                .collect(),
            note: format!("category {category}"),
        });
    }
    for (id, word, active, family) in symbols {
        let model = model_families.get(&family).copied();
        read.push(Record {
            id,
            class: "FamilySymbol".to_string(),
            word,
            readings: vec![(
                BIT1,
                "inactive or of a family that is not a model family",
                !active || model == Some(false),
            )],
            note: format!("active {active} family model {model:?}"),
        });
    }

    for mask in [BIT1, BIT6, BIT15] {
        let bit = mask.trailing_zeros();
        let mut tallies: BTreeMap<(&str, &str), Tally> = BTreeMap::new();
        for record in &read {
            for &(_, name, truth) in record.readings.iter().filter(|r| r.0 == mask) {
                let set = record.word & mask != 0;
                let (tally, breaks) = tallies.entry((record.class.as_str(), name)).or_default();
                tally[match (truth, set) {
                    (true, true) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                }] += 1;
                if truth != set && breaks.len() < 10 {
                    breaks.push(format!("{} {:#x} {}", record.id, record.word, record.note));
                }
            }
        }
        for ((class, name), ([a, b, c, d], breaks)) in tallies {
            println!("claim bit{bit} {class} {name}: {a} {b} {c} {d}");
            for line in breaks {
                println!("break bit{bit} {class}: {line}");
            }
        }
    }

    let read_any = |set: bool| {
        groups
            .iter()
            .filter(|(_, word, _)| (word & BIT1 != 0) == set)
            .filter(|(_, _, members)| members.iter().any(|m| chain.contains_key(m)))
            .count()
    };
    println!(
        "groups with a member in the chain: bit1 set {} clear {}",
        read_any(true),
        read_any(false)
    );
    // A group's own box against the union of its members' boxes, over the
    // groups without bit 1.
    type Keep = fn(u32, &str) -> bool;
    let rules: [(&str, Keep); 3] = [
        ("every member", |_, _| true),
        ("members without bit1", |w, _| w & BIT1 == 0),
        ("members but sketches and lines with bit1", |w, c| {
            c != "VarSketch" && !(c == "CurveElem" && w & BIT1 != 0)
        }),
    ];
    for (name, keep) in rules {
        let (mut same, mut other, mut misses) = (0, 0, Vec::new());
        for (id, word, members) in &groups {
            let Some(own) = boxes.get(id).filter(|_| word & BIT1 == 0) else {
                continue;
            };
            let kept = members
                .iter()
                .filter(|&m| chain.get(m).is_some_and(|(w, c)| keep(*w, c)));
            if union(kept.filter_map(|m| boxes.get(m))).is_some_and(|u| same_box(&u, own)) {
                same += 1;
            } else {
                other += 1;
                misses.push(*id);
            }
        }
        misses.truncate(5);
        println!("group box without bit1, union of {name}: same {same} other {other} {misses:?}");
    }
    let (mut same, mut other) = (0, 0);
    let mut out: BTreeMap<(bool, &str), usize> = BTreeMap::new();
    let mut inside = [0usize; 2];
    for (id, word, members) in &groups {
        let Some(own) = boxes.get(id) else {
            continue;
        };
        if word & BIT1 != 0 {
            let all = union(members.iter().filter_map(|m| boxes.get(m)));
            if all.is_some_and(|u| same_box(&u, own)) {
                same += 1;
            } else {
                other += 1;
            }
            continue;
        }
        for member in members {
            let (Some((w, class)), Some(found)) = (chain.get(member), boxes.get(member)) else {
                continue;
            };
            let set = w & BIT1 != 0;
            if sticks_out(found, own) {
                *out.entry((set, class.as_str())).or_default() += 1;
            } else {
                inside[usize::from(set)] += 1;
            }
        }
    }
    println!("group box with bit1, union of every member: same {same} other {other}");
    println!(
        "group members inside the box: clear {} set {}; past it (set, class): {out:?}",
        inside[0], inside[1]
    );

    // How bits 1, 6 and 15 nest, over every record of the chain.
    let words: Vec<u32> = chain.values().map(|(w, _)| *w).collect();
    let count = |test: &dyn Fn(u32) -> bool| words.iter().filter(|&&w| test(w)).count();
    let boxed = |set: bool| {
        boxes
            .keys()
            .filter_map(|id| chain.get(id))
            .filter(|(w, _)| (w & BIT1 != 0) == set)
            .count()
    };
    println!(
        "records with a box: bit1 set {} clear {}",
        boxed(true),
        boxed(false)
    );
    println!(
        "records {} bit1 {} bit6 {} bit15 {} bit15-without-bit6 {} bit6-without-bit1 {}",
        words.len(),
        count(&|w| w & BIT1 != 0),
        count(&|w| w & BIT6 != 0),
        count(&|w| w & BIT15 != 0),
        count(&|w| w & BIT15 != 0 && w & BIT6 == 0),
        count(&|w| w & BIT6 != 0 && w & BIT1 == 0),
    );
    for mask in [BIT1, BIT6, BIT15] {
        let mut by_class: BTreeMap<&str, [usize; 2]> = BTreeMap::new();
        for (word, class) in chain.values() {
            let entry = by_class.entry(class.as_str()).or_default();
            entry[0] += usize::from(word & mask != 0);
            entry[1] += 1;
        }
        let partial: BTreeSet<String> = by_class
            .iter()
            .filter(|(_, [with, all])| *with > 0 && with < all)
            .map(|(class, [with, all])| format!("{class} {with}/{all}"))
            .collect();
        let always = by_class
            .values()
            .filter(|[with, all]| with == all && *all > 0)
            .count();
        println!(
            "bit{} classes always {always} partial {partial:?}",
            mask.trailing_zeros()
        );
    }
    Ok(())
}
