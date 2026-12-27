//! #223, RE-635: bits 2, 5, 8 to 14, 19 to 22, 24 and 26 of the element
//! record's flag word against the record's own cells and fields.
//!
//! The word is read as RE-630 reads it: behind the record's
//! modification-history blocks, from each partition's leading record chain
//! ([`per::partition_record_chain`], RE-35). Every record's graph is read
//! with [`native_document::extract_graphs`], and the header's category and
//! family come from the record's core.
//!
//! Bit 11 is tested on every class: whether the graph holds an object whose
//! class name ends in `PatternHelper`. The other bits are tested on the
//! classes where they vary (see [`readings`]).
//!
//! Prints `decoded N`, then for each reading `claim <reading>: <true&set>
//! <true&clear> <false&set> <false&clear>`, and the first ten records that
//! break it. Before those, over every record of the chain, decoded or not:
//! `chain records N ids M` (some ElementIds have more than one record), how
//! many records have bits 3, 16 and 25 and of which classes, how many have
//! bits 16 and 21 together, and how many lines have only one of bits 19 and
//! 24. Two readings relate a record to another one, a group to its members
//! and a style to its category, and are printed as `relation`. Counts,
//! ElementIds, class names and words only.
//!
//! Revit 2024 to 2027 only, as RE-630.
//!
//!   cargo run --profile ci -p rvt-probes --example probe_re635_flag_word_cells_and_kinds -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::partition_element_records as per;
use serde_json::Value;

/// Bytes from a record's start to its core with no history block.
const CORE: usize = 0x12;
/// Bytes per modification-history block.
const HISTORY_BLOCK: usize = 22;
/// The word past the core's start; the class tag is 4 bytes after it.
const WORD: usize = 52;

/// Line categories whose lines carry bit 24: `OST_SketchLines` and the
/// boundary, riser, run and path lines of sketched elements.
const SKETCH_CATEGORIES: [i64; 9] = [
    -2_000_045, -2_000_067, -2_000_068, -2_000_069, -2_000_070, -2_000_945, -2_000_954, -2_009_603,
    -2_009_604,
];
/// The parent category of the imports inside loaded families (RE-633).
const FAMILY_IMPORTS: i64 = -2_000_196;
/// Areas, which are `RoomElem` records too.
const AREAS: i64 = -2_003_200;
/// The connection type that names a connector's system (RE-632).
const SYSTEM: i64 = 4;
/// Objects of a structural, railing-support or point-placed instance.
const MEMBER_CLASSES: [&str; 5] = [
    "StructFramUserData",
    "StructColumnUserData",
    "StructFootingUserData",
    "RailingSupportInstCell",
    "FlexGeomInstFamRef",
];
const AIR_TERMINALS: i64 = -2_008_013;
const PLUMBING_FIXTURES: i64 = -2_001_160;
/// Categories that carry bit 22 without an electrical connector: lighting
/// fixtures, electrical equipment, mechanical equipment and plumbing equipment.
const SPACE_CATEGORIES: [i64; 4] = [-2_001_120, -2_001_040, -2_001_140, -2_008_234];
/// The readings that test a bit against the same bit of another record.
const RELATIONS: [&str; 2] = [
    "bit8 ElementGroup: a member has it",
    "bit26 GStyleElem: built-in category, or its category has it and it is in no family",
];
/// Style classes on which bit 13 is "no pattern cell".
const STYLES: [&str; 9] = [
    "CategoryElem",
    "ParamElemFamily",
    "ParamElemExternal",
    "FontElem",
    "FillPatternElem",
    "LinePatternElem",
    "HVACLoadSpaceTypeElem",
    "DBDrawing",
    "ParamBinding",
];

fn u16_at(buf: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(buf.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(buf: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(buf.get(at..at + 4)?.try_into().ok()?))
}

fn i64_at(buf: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_le_bytes(buf.get(at..at + 8)?.try_into().ok()?))
}

/// An ElementId field's value.
fn id_field(fields: &Value, name: &str) -> Option<i64> {
    let inner = fields.get(name)?.get("m_id")?;
    inner.get("m_id64").or_else(|| inner.get("m_id"))?.as_i64()
}

fn bool_field(fields: &Value, name: &str) -> Option<bool> {
    fields.get(name)?.as_bool()
}

fn pointer_set(fields: &Value, name: &str) -> bool {
    fields
        .get(name)
        .and_then(|p| p.get("pointer_token"))
        .and_then(Value::as_u64)
        .is_some_and(|token| token != 0)
}

/// What the header gives of a record.
#[derive(Clone, Copy)]
struct Header {
    word: u32,
    category: i64,
    family: i64,
    owner_view: i64,
    design_option: i64,
}

/// One decoded record: its class, header and objects.
struct Record<'a> {
    id: u64,
    class: &'a str,
    header: Header,
    version: u32,
    /// Class name and fields of each object, the element's own first.
    objects: &'a [(String, Value)],
}

impl Record<'_> {
    fn has(&self, class: &str) -> bool {
        self.objects.iter().any(|(c, _)| c == class)
    }

    fn has_pattern_cell(&self) -> bool {
        self.objects
            .iter()
            .any(|(c, _)| c.ends_with("PatternHelper"))
    }

    fn first(&self, suffix: &str) -> Option<&Value> {
        let found = self.objects.iter().find(|(c, _)| c.ends_with(suffix));
        found.map(|(_, f)| f)
    }

    /// Whether an array field of any object of `class` has an entry.
    fn has_entries(&self, class: &str, field: &str) -> bool {
        let mut of_class = self.objects.iter().filter(|(c, _)| c == class);
        of_class.any(|(_, f)| {
            let entries = f.get(field).and_then(Value::as_array);
            entries.is_some_and(|e| !e.is_empty())
        })
    }

    /// A `Connector` names another element that is not its system (RE-632).
    fn is_connected(&self) -> bool {
        let connectors = self.objects.iter().filter(|(c, _)| c == "Connector");
        let mut refs = connectors
            .filter_map(|(_, f)| f.get("m_arrRefs").and_then(Value::as_array))
            .flatten();
        refs.any(|r| {
            let kind = r.get("m_connType").and_then(Value::as_i64);
            let other = id_field(r, "m_id");
            kind != Some(SYSTEM) && other.is_some_and(|o| o != self.id as i64)
        })
    }

    fn is_in_space(&self) -> bool {
        let manager = self.first("FamInstDesignPropertyManager");
        manager
            .and_then(|m| id_field(m, "m_idSpace"))
            .is_some_and(|s| s >= 0)
    }

    /// An MEP instance of a kind Revit places in a space, in no space.
    fn lacks_space(&self) -> bool {
        let Some(manager) = self.first("FamInstDesignPropertyManager") else {
            return false;
        };
        let category = self.header.category;
        let kind = self.has("MEPFamilyConnectorDataElectrical")
            || SPACE_CATEGORIES.contains(&category)
            || (category == AIR_TERMINALS && self.has("MEPFamilyConnectorDataHvac"))
            || (category == PLUMBING_FIXTURES && self.version >= 2027);
        kind && id_field(manager, "m_idSpace") == Some(-1)
    }
}

/// The readings that apply to a record: name, bit, and whether it is true.
fn readings(r: &Record) -> Vec<(&'static str, u32, bool)> {
    let own = &r.objects[0].1;
    let mut out = vec![("bit11 any class: a pattern cell", 11, r.has_pattern_cell())];
    if STYLES.contains(&r.class) {
        out.push(("bit13 style: no pattern cell", 13, !r.has_pattern_cell()));
    }
    match r.class {
        "GStyleElem" => {
            let built_in = id_field(own, "m_categoryId").is_some_and(|c| c < 0);
            out.push(("bit2 GStyleElem: built-in m_categoryId", 2, built_in));
            let material = r.objects.iter().find(|(c, _)| c == "GStyle");
            let material = material.and_then(|(_, f)| id_field(f, "m_materialElemId"));
            out.push((
                "bit13 GStyleElem: no pattern cell, no m_materialElemId",
                13,
                !r.has_pattern_cell() && material.is_some_and(|m| m < 0),
            ));
        }
        "CategoryElem" => {
            let free = id_field(own, "m_ownerId") == Some(-1);
            let category = r.objects.iter().find(|(c, _)| c == "Category");
            let parent = category.and_then(|(_, f)| id_field(f, "m_parentCategoryId"));
            out.push(("bit26 CategoryElem: no m_ownerId", 26, free));
            out.push((
                "bit2 CategoryElem: no m_ownerId, not under family imports",
                2,
                free && parent != Some(FAMILY_IMPORTS),
            ));
        }
        "SunAndShadowSettings" => out.push((
            "bit2 SunAndShadowSettings: no owner view",
            2,
            id_field(own, "m_ownerDBViewId") == Some(-1),
        )),
        "BrowserOrganization" => out.push((
            "bit2 BrowserOrganization: m_bDefault false",
            2,
            bool_field(own, "m_bDefault") == Some(false),
        )),
        "ImageHolder" => out.push((
            "bit26 ImageHolder: m_idImageSymbol set",
            26,
            id_field(own, "m_idImageSymbol").is_some_and(|i| i >= 0),
        )),
        "CurveElem" => {
            let sketch = SKETCH_CATEGORIES.contains(&r.header.category);
            out.push(("bit24 CurveElem: a sketch category", 24, sketch));
            out.push(("bit8 CurveElem: not a sketch category", 8, !sketch));
            let member = r.has("SketchMembership");
            out.push(("bit19 CurveElem: SketchMembership", 19, member));
            let mut objects = r.objects.iter();
            let drives = objects.any(|(_, f)| pointer_set(f, "m_oLastAssocProp"));
            out.push(("bit20 CurveElem: m_oLastAssocProp set", 20, drives));
            let joined = r.has_entries("CurveElemDriver", "m_controlJoinsSet");
            out.push(("bit12 CurveElem: an end joined", 12, joined));
        }
        "VarSketch" => out.push((
            "bit24 VarSketch: m_userId set",
            24,
            id_field(own, "m_userId").is_some_and(|i| i >= 0),
        )),
        "ExtrusionElem" => {
            let solid = bool_field(own, "m_cutting") == Some(false);
            out.push(("bit9 ExtrusionElem: m_cutting false", 9, solid));
            out.push(("bit10 ExtrusionElem: m_cutting false", 10, solid));
            let joined = r.has("FamilyGeomCombinationMembership");
            out.push(("bit14 ExtrusionElem: in a geometry combination", 14, joined));
        }
        "FilledRegion" => out.push(("bit9 FilledRegion: in a family", 9, r.header.family >= 0)),
        "FamilyInstance" => {
            let name = "bit22 FamilyInstance: belongs in a space, has none";
            out.push((name, 22, r.lacks_space()));
            let member = MEMBER_CLASSES.iter().any(|c| r.has(c));
            let joined = r.is_connected() || r.is_in_space() || member;
            let name = "bit12 FamilyInstance: connected, in a space, structural, railing support or placed on points";
            out.push((name, 12, joined));
            let free = r.header.owner_view < 0;
            out.push(("bit5 FamilyInstance: no owner view", 5, free));
            out.push(("bit8 FamilyInstance: no owner view", 8, free));
        }
        "Floor" => out.push((
            "bit12 Floor: m_oUserData set",
            12,
            pointer_set(own, "m_oUserData"),
        )),
        "AllPlanTopologies" => out.push((
            "bit12 AllPlanTopologies: a PlanTopologies.m_set entry",
            12,
            r.has_entries("PlanTopologies", "m_set"),
        )),
        "RoomElem" => {
            let room = r.header.category != AREAS;
            out.push(("bit5 RoomElem: not an area", 5, room));
            out.push(("bit8 RoomElem: not an area", 8, room));
        }
        "ReferencePoint" => {
            let free = r.header.family < 0;
            out.push(("bit5 ReferencePoint: in no family", 5, free));
            out.push(("bit8 ReferencePoint: in no family", 8, free));
        }
        "SysMullionFamSym" | "SysPanelFamSym" => {
            let refs = own.get("m_refs").and_then(Value::as_array);
            let any = refs.is_some_and(|e| !e.is_empty());
            out.push(("bit21 mullion and panel types: m_refs not empty", 21, any));
            let active = bool_field(own, "m_active") == Some(true);
            out.push(("bit5 mullion and panel types: m_active", 5, active));
        }
        "SketchPlane" => out.push((
            "bit13 SketchPlane: DummyPlaneRef, not on a 3D path, no design option",
            13,
            r.has("DummyPlaneRef") && !r.has("Path3dMembership") && r.header.design_option < 0,
        )),
        _ => {}
    }
    out
}

#[derive(Default)]
struct Tally {
    counts: [usize; 4],
    breaks: Vec<String>,
}

impl Tally {
    fn add(&mut self, truth: bool, set: bool, id: u64, class: &str, word: u32) {
        self.counts[match (truth, set) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        }] += 1;
        if truth != set && self.breaks.len() < 10 {
            self.breaks.push(format!("{id} {class} {word:#x}"));
        }
    }
}

/// What the whole chain says of bits 3, 16, 19, 24 and 25, by record.
#[derive(Default)]
struct Chain {
    records: usize,
    /// For bits 3, 16 and 25, the records with the bit and all of them, by class.
    by_class: BTreeMap<(u32, String), [usize; 2]>,
    /// The records with bits 16 and 21.
    both_16_and_21: usize,
    /// The lines with bit 24 and not 19, and with bit 19 and not 24.
    lines: [usize; 2],
}

impl Chain {
    fn add(&mut self, class: &str, word: u32) {
        let has = |bit: u32| word >> bit & 1 == 1;
        self.records += 1;
        for bit in [3, 16, 25] {
            let entry = self.by_class.entry((bit, class.to_string())).or_default();
            entry[0] += usize::from(has(bit));
            entry[1] += 1;
        }
        self.both_16_and_21 += usize::from(has(16) && has(21));
        if class == "CurveElem" {
            self.lines[0] += usize::from(has(24) && !has(19));
            self.lines[1] += usize::from(has(19) && !has(24));
        }
    }

    fn print(&self, ids: usize) {
        println!("chain records {} ids {ids}", self.records);
        for bit in [3, 16, 25] {
            let of_bit = || self.by_class.iter().filter(move |((b, _), _)| *b == bit);
            let set: usize = of_bit().map(|(_, [set, _])| set).sum();
            println!("chain bit{bit} set {set} of {}", self.records);
            if bit != 3 {
                for ((_, class), [set, all]) in of_bit().filter(|(_, [set, _])| *set > 0) {
                    println!("chain bit{bit} {class} {set} of {all}");
                }
            }
        }
        println!("chain bits 16 and 21 {}", self.both_16_and_21);
        let [only_24, only_19] = self.lines;
        println!("chain CurveElem bit24 without bit19 {only_24}, bit19 without bit24 {only_19}");
    }
}

/// Each record's header by ElementId, the class names on the chain, and what
/// the chain says by itself.
fn headers(
    rf: &mut RevitFile,
    marker: &[u8; 8],
) -> anyhow::Result<(BTreeMap<u64, Header>, BTreeSet<String>, Chain)> {
    let schema = rf.schema_classes()?;
    let mut out = BTreeMap::new();
    let mut classes = BTreeSet::new();
    let mut chain = Chain::default();
    for stream in rf.partition_stream_names() {
        let inflated = rf.inflated_partition(&stream)?;
        let buf = inflated.bytes();
        for span in per::partition_record_chain(buf, marker) {
            let Some(count) = u16_at(buf, span.start + 0x0e) else {
                continue;
            };
            let core = span.start + CORE + HISTORY_BLOCK * usize::from(count);
            if core + WORD + 6 > span.end {
                continue;
            }
            let (Some(word), Some(tag)) = (u32_at(buf, core + WORD), u16_at(buf, core + WORD + 4))
            else {
                continue;
            };
            let class = schema.by_tag(tag).map(|class| class.name.clone());
            chain.add(class.as_deref().unwrap_or("unnamed"), word);
            classes.extend(class);
            let header = Header {
                word,
                category: i64_at(buf, core).unwrap_or(-1),
                family: i64_at(buf, core + 8).unwrap_or(-1),
                owner_view: i64_at(buf, core + 16).unwrap_or(-1),
                design_option: i64_at(buf, core + 24).unwrap_or(-1),
            };
            out.insert(span.element_id, header);
        }
    }
    Ok((out, classes, chain))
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
    let (headers, classes, chain) = headers(&mut rf, &marker)?;
    chain.print(headers.len());

    let options = Options {
        selected_classes: classes,
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut tallies: BTreeMap<&'static str, Tally> = BTreeMap::new();
    let mut decoded = 0usize;
    // Bit 26 of a style follows its category's record, so it waits for both.
    let mut category_bit: BTreeMap<i64, bool> = BTreeMap::new();
    let mut styles: Vec<(u64, Header, i64)> = Vec::new();
    native_document::extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let (Some(&header), Some(graph)) = (headers.get(&id), record.graph.as_ref()) else {
            return Ok(());
        };
        let objects: Vec<(String, Value)> = graph
            .objects
            .iter()
            .map(|o| {
                let fields = serde_json::to_value(&o.fields).unwrap_or(Value::Null);
                (o.class_name.to_string(), fields)
            })
            .collect();
        let Some((class, own)) = objects.first() else {
            return Ok(());
        };
        decoded += 1;
        let element = Record {
            id,
            class,
            header,
            version,
            objects: &objects,
        };
        for (name, bit, truth) in readings(&element) {
            let set = header.word >> bit & 1 == 1;
            let tally = tallies.entry(name).or_default();
            tally.add(truth, set, id, class, header.word);
        }
        if class == "ElementGroup" {
            let sets = objects.iter().filter(|(c, _)| c == "ElementIdIndexPairSet");
            let members = sets
                .filter_map(|(_, f)| f.get("m_data").and_then(Value::as_array))
                .flatten()
                .filter_map(|m| id_field(m, "m_elementId"));
            let mut members = members.filter_map(|m| headers.get(&u64::try_from(m).ok()?));
            let any = members.any(|h| h.word >> 8 & 1 == 1);
            let tally = tallies
                .entry("bit8 ElementGroup: a member has it")
                .or_default();
            tally.add(any, header.word >> 8 & 1 == 1, id, class, header.word);
        }
        if class == "CategoryElem" {
            category_bit.insert(id as i64, header.word >> 26 & 1 == 1);
        }
        if class == "GStyleElem" {
            if let Some(category) = id_field(own, "m_categoryId") {
                styles.push((id, header, category));
            }
        }
        Ok(())
    })?;
    let mut unpaired = 0usize;
    for (id, header, category) in styles {
        let truth = if category < 0 {
            true
        } else if let Some(&bit) = category_bit.get(&category) {
            bit && header.family < 0
        } else {
            unpaired += 1;
            continue;
        };
        let set = header.word >> 26 & 1 == 1;
        let name =
            "bit26 GStyleElem: built-in category, or its category has it and it is in no family";
        let tally = tallies.entry(name).or_default();
        tally.add(truth, set, id, "GStyleElem", header.word);
    }

    println!("decoded {decoded}");
    println!("styles with no category record {unpaired}");
    for (name, tally) in &tallies {
        let [a, b, c, d] = tally.counts;
        let kind = if RELATIONS.contains(name) {
            "relation"
        } else {
            "claim"
        };
        println!("{kind} {name}: {a} {b} {c} {d}");
        for line in &tally.breaks {
            println!("break {name}: {line}");
        }
    }
    Ok(())
}
