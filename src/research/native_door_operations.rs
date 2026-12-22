//! Which way a door opens, as Revit's export says it (RE-542).
//!
//! An `IfcDoorType` says how its doors work: `SINGLE_SWING_LEFT`, `DOUBLE_DOOR_SLIDING`.
//! Revit's exporter takes it from text on the door's type where there is some, and else
//! from the swing the type draws in plan (revit-ifc's `DoorWindowInfo.cs` and
//! `GeometryUtil.Get2DArcOrLineFromSymbol`, CLEANROOM.md source 5, read and cited, not
//! copied). [`door_operations`] works out what that comes to from the file's own records:
//!
//! - **The drawing** is the type's saved graphics, not the door's. A door opened by hand
//!   to 15 degrees is drawn that way; its type still draws 90. What the parts nested in it
//!   draw doesn't count: the exporter reads the type's own curves and solids.
//! - **The plan** is the first floor or structural plan of a Level, and one plan serves a
//!   whole type: that of its first door on a Level with one. It decides which arcs are
//!   seen, since some are drawn at fine detail only, and some only where the plan's cut
//!   passes through the type as it stands at height zero.
//! - **A mirrored door** is one whose own drawing is the mirror image of its type's. In a
//!   plain wall that is a door flipped one way and not the other; in a curtain wall the
//!   flips don't tell.
//! - **Left or right** is where the hinge is: within half a foot of the door's left edge,
//!   or not.
//! - **One way or both** is whether the arc's ends lie on both sides of the wall's line. An
//!   arc that starts 2e-8 of its radius past the line does, for the exporter: 26 of the
//!   BIM4LCA office's doors are `DOUBLE_SWING_LEFT` or `DOUBLE_SWING_RIGHT` for that.
//!
//! Where a value is so near one of the exporter's limits that its own arithmetic decides,
//! where a condition's meaning isn't measured, or where a record isn't read, nothing is
//! said.

use crate::graph_value::Fv;
use crate::native_json::{identifier_i64, identifier_u64};
use crate::native_parameters::ObjectGraph;
use crate::symbol_graphics::{self, Arc, BOUNDED_CURVE, Condition, PrimitiveKind, SymbolGraphics};
use crate::vector_math::{cross, dot};
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// The built-in parameter a type's operation is typed into.
const DOOR_OPERATION_TYPE: i64 = -1_001_211;
/// The built-in parameter of a view's detail level: 1 coarse, 2 medium, 3 fine.
const VIEW_DETAIL_LEVEL: i64 = -1_011_002;
/// `DBViewType.m_systemFamilyIdx` of a floor plan and of a structural plan.
const PLAN_FAMILIES: [i64; 2] = [109, 120];
/// How far apart, in feet, two places may be for the exporter to take them as one: a
/// hinge and the door's edge, a hinge and the door's box, two hinges.
const REACH: f64 = 0.5;
/// A length in feet or an angle in degrees this near a limit is too close to call.
const TOO_CLOSE: f64 = 1e-6;
/// The bits of `m_GInfo.m_flags` a curve that isn't shown has one of.
const HIDDEN: u64 = 0x1e0;

/// IFC4's `IfcDoorTypeOperationEnum`, each with what the exporter makes of it on a door
/// flipped one way and not the other. It is not known for `SWING_FIXED_LEFT` and
/// `SWING_FIXED_RIGHT`. `USERDEFINED` and `NOTDEFINED` say nothing.
const OPERATIONS: [(&str, Option<&str>); 18] = [
    ("SINGLE_SWING_LEFT", Some("SINGLE_SWING_RIGHT")),
    ("SINGLE_SWING_RIGHT", Some("SINGLE_SWING_LEFT")),
    ("DOUBLE_SWING_LEFT", Some("DOUBLE_SWING_RIGHT")),
    ("DOUBLE_SWING_RIGHT", Some("DOUBLE_SWING_LEFT")),
    ("DOUBLE_DOOR_SINGLE_SWING", Some("DOUBLE_DOOR_SINGLE_SWING")),
    (
        "DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT",
        Some("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_RIGHT"),
    ),
    (
        "DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_RIGHT",
        Some("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT"),
    ),
    ("DOUBLE_DOOR_DOUBLE_SWING", Some("DOUBLE_DOOR_DOUBLE_SWING")),
    ("SLIDING_TO_LEFT", Some("SLIDING_TO_RIGHT")),
    ("SLIDING_TO_RIGHT", Some("SLIDING_TO_LEFT")),
    ("DOUBLE_DOOR_SLIDING", Some("DOUBLE_DOOR_SLIDING")),
    ("FOLDING_TO_LEFT", Some("FOLDING_TO_RIGHT")),
    ("FOLDING_TO_RIGHT", Some("FOLDING_TO_LEFT")),
    ("DOUBLE_DOOR_FOLDING", Some("DOUBLE_DOOR_FOLDING")),
    ("REVOLVING", Some("REVOLVING")),
    ("ROLLINGUP", Some("ROLLINGUP")),
    ("SWING_FIXED_LEFT", None),
    ("SWING_FIXED_RIGHT", None),
];

/// What a type's record says of its operation in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Typed {
    Nothing,
    /// An entry of [`OPERATIONS`].
    Says(usize),
    /// It says something the exporter may or may not take.
    Unsure,
}

/// A door's own record.
struct Door {
    type_id: u64,
    /// The symbol that draws it: its type, or one made for its own parameters.
    drawn_by: u64,
    level: Option<u64>,
    host: Option<u64>,
    flips: Option<[bool; 2]>,
}

/// What a floor plan shows of a type's drawing.
#[derive(Debug, Clone, Copy)]
struct Plan {
    cut: Option<f64>,
    detail: Option<i64>,
}

struct DrawnArc {
    arc: Arc,
    whole: bool,
    hidden: bool,
    conditions: Vec<Condition>,
}

/// A type's saved graphics, as far as the exporter reads them.
struct Drawing {
    /// Along each axis, half the largest extent any of its solids has.
    half: [f64; 3],
    /// Whether every face of those solids was read. One that wasn't may stand out of the
    /// others.
    whole_box: bool,
    arcs: Vec<DrawnArc>,
}

/// The ways the leaf hung on one side turns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Leaf {
    one_way: bool,
    other_way: bool,
    both_ways: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    None,
    One,
    Other,
    Both,
    Unclear,
}

impl Leaf {
    fn way(self) -> Way {
        match (self.one_way, self.other_way, self.both_ways) {
            (false, false, false) => Way::None,
            (true, false, false) => Way::One,
            (false, true, false) => Way::Other,
            (true, true, false) | (false, false, true) => Way::Both,
            _ => Way::Unclear,
        }
    }
}

/// `value < limit`, or `None` where the two are too close to call.
fn under(value: f64, limit: f64) -> Option<bool> {
    ((value - limit).abs() > TOO_CLOSE).then_some(value < limit)
}

/// Whether a plan shows what has `condition`, or `None` where that isn't known.
fn shown(condition: &Condition, plan: &Plan) -> Option<bool> {
    if condition.negate {
        return None;
    }
    // Up, down or level: how one that slopes is seen isn't measured.
    let up = condition.direction.and_then(|direction| {
        [1.0, 0.0, -1.0]
            .into_iter()
            .find(|way| (direction[2] - way).abs() < TOO_CLOSE)
    });
    match (condition.class.as_str(), condition.comparison?) {
        // Seen from the side its direction points to: a plan looks down.
        ("GConditionDir", 6) => Some(up? > 0.5),
        ("GConditionDir", 7) => Some(up? < -0.5),
        ("GConditionInt", 3) if condition.parameter == Some(3) => {
            Some(plan.detail? == condition.value?)
        }
        ("GConditionCut", 6) if up? > 0.5 => {
            let ([low, high], cut) = (condition.range?, plan.cut?);
            Some(!under(cut, low)? && under(cut, high)?)
        }
        ("GConditionCut", 7) if up? > 0.5 => Some(false),
        _ => None,
    }
}

/// Whether two values are within [`REACH`] of each other, or `None` where that is too
/// close to call.
fn near(a: f64, b: f64) -> Option<bool> {
    under((a - b).abs(), REACH)
}

/// Whether an arc lies level on axes of one length and square to each other, as every arc
/// of a drawing does.
fn is_level(arc: &Arc) -> bool {
    let length = |v: [f64; 3]| dot(v, v).sqrt();
    let square = (length(arc.x) - 1.0).abs() < 1e-9
        && (length(arc.y) - 1.0).abs() < 1e-9
        && dot(arc.x, arc.y).abs() < 1e-9;
    square && (cross(arc.x, arc.y)[2].abs() - 1.0).abs() <= 1e-9
}

/// What `arcs` come to in a door whose box is `half` about its middle, with its left edge
/// `shift` to the left of its type's origin; `None` where that is too close to call, or
/// where it isn't known whether the plan shows an arc that counts. Each comes with whether
/// it does. The exporter's `REVOLVING` and `DOUBLE_DOOR_DOUBLE_SWING` are left out: no
/// export at hand holds one it took from arcs.
fn swing(
    arcs: &[(&DrawnArc, Option<bool>)],
    half: [f64; 3],
    shift: f64,
    mirrored: bool,
) -> Option<Option<&'static str>> {
    let turn = if mirrored { -1.0 } else { 1.0 };
    let mut leaves = [Leaf::default(); 2];
    let mut hinges: Vec<[f64; 2]> = Vec::new();
    let mut widest = 0.0_f64;
    for (DrawnArc { arc, whole, .. }, seen) in arcs {
        if *seen == Some(false) || !is_level(arc) {
            continue;
        }
        let across = turn * arc.center[0];
        if !under(across.abs(), half[0] + REACH)? || !under(arc.center[1].abs(), half[1] + REACH)? {
            continue;
        }
        if *whole {
            return (*seen).map(|_| None);
        }
        // Where the arc ends, seen from its hinge: along the wall and out of it. The
        // exporter takes 1e-9 for nothing.
        let end = |t: f64| -> Option<[f64; 2]> {
            let (sin, cos) = t.sin_cos();
            let out = cos * arc.x[1] + sin * arc.y[1];
            let out = match out.abs() {
                off if off < 1e-10 => 0.0,
                off if off < 1e-8 => return None,
                _ => out,
            };
            Some([turn * (cos * arc.x[0] + sin * arc.y[0]), out])
        };
        let (a, b) = (end(arc.range[0])?, end(arc.range[1])?);
        // The angle between its two ends, which is what the exporter takes too.
        let sweep = (a[0] * b[0] + a[1] * b[1])
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        let along_wall = |end: [f64; 2]| -> Option<bool> {
            let off = (end[0].abs() - 1.0).abs();
            ((off - 1e-4).abs() > TOO_CLOSE).then_some(off < 1e-4)
        };
        let hinge = [across + shift, arc.center[1]];
        let side = usize::from(!near(hinge[0], 0.0)?);
        let mut leaf = leaves[side];
        if a[1] * b[1] < 0.0 && !under(sweep, 60.0)? {
            leaf.both_ways = true;
        } else if !under(sweep, 30.0)? && under(sweep, 170.0)? && (along_wall(a)? || along_wall(b)?)
        {
            // The exporter holds the leaf's free end against the arc's own Y axis, so the
            // way the family's author drew the arc counts beside the way it turns.
            let free = if a[1].abs() > b[1].abs() { a } else { b };
            let way = free[1] * arc.y[1] * cross(arc.x, arc.y)[2];
            if way.abs() < TOO_CLOSE {
                return None;
            }
            if way > 0.0 {
                leaf.one_way = true;
            } else {
                leaf.other_way = true;
            }
        } else {
            continue;
        }
        // It counts, so whether the plan shows it has to be known.
        (*seen)?;
        leaves[side] = leaf;
        widest = widest.max(arc.radius);
        let mut met = false;
        for known in &hinges {
            met |= near(known[0], hinge[0])? && near(known[1], hinge[1])?;
        }
        if !met {
            hinges.push(hinge);
        }
    }
    if hinges.len() > 2 {
        return Some(None);
    }
    // A leaf narrower than half the door has a fixed one beside it.
    let single = |whole: &'static str, beside_fixed: &'static str| {
        Some(if under(widest, half[0] + REACH)? {
            beside_fixed
        } else {
            whole
        })
    };
    Some(match leaves.map(Leaf::way) {
        [Way::One, Way::None] => Some(single("SINGLE_SWING_LEFT", "SWING_FIXED_LEFT")?),
        [Way::None, Way::One] => Some(single("SINGLE_SWING_RIGHT", "SWING_FIXED_RIGHT")?),
        [Way::Both, Way::None] => Some("DOUBLE_SWING_LEFT"),
        [Way::None, Way::Both] => Some("DOUBLE_SWING_RIGHT"),
        [Way::One, Way::One] => Some("DOUBLE_DOOR_SINGLE_SWING"),
        [Way::One, Way::Other] => Some("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_RIGHT"),
        [Way::Other, Way::One] => Some("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT"),
        _ => None,
    })
}

impl Drawing {
    /// `None` where any part that counts doesn't read.
    fn read(graph: &ObjectGraph) -> Option<Self> {
        let graphics = symbol_graphics::decode(graph);
        // A face that doesn't mesh is noted too, and is `whole_box`'s to say.
        if graphics
            .diagnostics
            .iter()
            .any(|note| !note.contains(": face: "))
        {
            return None;
        }
        let mut drawing = Self {
            half: [0.0; 3],
            whole_box: true,
            arcs: Vec::new(),
        };
        for primitive in graphics.primitives.iter().filter(|p| !p.embedded) {
            match primitive.kind {
                PrimitiveKind::Solid => {
                    drawing.whole_box &= primitive.faces_unread == 0;
                    let size = extent(&graphics, primitive.faces)?;
                    // A flat one has no volume, and the exporter passes it over.
                    if size.iter().all(|extent| *extent > TOO_CLOSE) {
                        for (half, size) in drawing.half.iter_mut().zip(size) {
                            *half = half.max(size / 2.0);
                        }
                    }
                }
                PrimitiveKind::Arc => {
                    let chain = graphics.chains.get(primitive.chain as usize)?;
                    drawing.arcs.push(DrawnArc {
                        arc: primitive.arc?,
                        whole: primitive.flags & BOUNDED_CURVE == 0,
                        hidden: primitive.flags & HIDDEN != 0 || primitive.not_printed_branch,
                        conditions: chain
                            .iter()
                            .map(|index| graphics.conditions.get(*index as usize).cloned())
                            .collect::<Option<_>>()?,
                    });
                }
                _ => {}
            }
        }
        (drawing.half[0] > 0.0).then_some(drawing)
    }

    /// What the exporter makes of a door of this type, `width` wide where a plain wall
    /// hosts it and `None` where a curtain wall does; `None` where that isn't known.
    fn operation(&self, plan: &Plan, width: Option<f64>, mirrored: bool) -> Option<&'static str> {
        if width.is_some_and(|width| !(width.is_finite() && width > 0.0)) {
            return None;
        }
        let arcs: Vec<(&DrawnArc, Option<bool>)> = self
            .arcs
            .iter()
            .map(|arc| {
                let shown: Vec<_> = arc.conditions.iter().map(|c| shown(c, plan)).collect();
                let seen = if shown.contains(&Some(false)) {
                    Some(false)
                } else {
                    (!shown.contains(&None)).then_some(true)
                };
                (arc, seen)
            })
            .collect();
        let plain: Vec<_> = arcs
            .iter()
            .filter(|(arc, _)| !arc.hidden)
            .copied()
            .collect();
        // Arcs that aren't drawn mustn't change the answer, nor may a box a little larger
        // where a face of a solid didn't read.
        let boxes = [0.0, if self.whole_box { 0.0 } else { REACH }];
        let mut answers = BTreeSet::new();
        for arcs in [&arcs, &plain] {
            for more in boxes {
                let half = self.half.map(|half| half + more);
                let shift = width.map_or(half[0], |width| width / 2.0);
                answers.insert(swing(arcs, half, shift, mirrored)?);
            }
        }
        if answers.len() == 1 {
            answers.pop_first()?
        } else {
            None
        }
    }
}

/// How far a solid's read faces reach along each axis; nothing where none was read.
/// `None` where a corner isn't a number.
fn extent(graphics: &SymbolGraphics, faces: [u32; 2]) -> Option<[f64; 3]> {
    let [first, last] = faces.map(|n| n as usize);
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for face in graphics.faces.get(first..last)? {
        let [first, last] = face.triangles.map(|n| n as usize);
        for corner in graphics.triangles.get(first..last)?.iter().flatten() {
            let point = graphics.vertices.get(*corner as usize)?;
            if !point.iter().all(|v| v.is_finite()) {
                return None;
            }
            for axis in 0..3 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
    }
    if low[0] > high[0] {
        return Some([0.0; 3]);
    }
    let size = [0, 1, 2].map(|axis| high[axis] - low[axis]);
    size.iter().all(|extent| extent.is_finite()).then_some(size)
}

/// Which way round each level arc of a drawing runs, in the order it holds them: the same
/// in a type's drawing and in that of a door of it, and the other way round in a mirrored
/// one's.
fn hands(graph: &ObjectGraph) -> Vec<bool> {
    graph
        .objects
        .iter()
        .filter(|object| object.class_name == "GArc")
        .filter_map(|object| {
            let axis = |name: &str| {
                object
                    .fields
                    .get(name)
                    .and_then(crate::native_json::finite_triple)
            };
            let normal = cross(axis("m_xVec")?, axis("m_yVec")?)[2];
            let radius = object.fields.get("m_radius")?.as_f64()?;
            let drawn = radius.is_finite() && radius > 0.1;
            (drawn && (normal.abs() - 1.0).abs() < 1e-6).then_some(normal > 0.0)
        })
        .collect()
}

/// Whether one drawing is the other's mirror image; `None` where the two don't pair.
fn mirror_image(of_type: &[bool], of_door: &[bool]) -> Option<bool> {
    if of_type.is_empty() || of_type.len() != of_door.len() {
        return None;
    }
    let turned = of_type.iter().zip(of_door).filter(|(a, b)| a != b).count();
    match turned {
        0 => Some(false),
        n if n == of_type.len() => Some(true),
        _ => None,
    }
}

/// A text as the exporter compares it with the names of operations: with no regard to
/// case, spaces and underscores.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .flat_map(char::to_uppercase)
        .collect()
}

/// What a type's record says of its operation in words. The exporter also takes a
/// parameter named "Operation". Which of a family's own parameters that is isn't read
/// here, so any of them that names an operation leaves it unsure. Text that names none
/// counts for nothing, and the arcs decide.
fn typed(graph: &ObjectGraph) -> Typed {
    let mut found = Typed::Nothing;
    for object in &graph.objects {
        let (list, text) = match object.class_name.as_str() {
            "ParamValueSetAString" => ("m_paramSet", "m_value"),
            "FamilyParams" => ("m_params", "m_str"),
            _ => continue,
        };
        let entries = object.fields.get(list).and_then(Fv::as_array);
        for entry in entries.into_iter().flatten() {
            let (Some(id), Some(text)) = (
                entry.get("m_paramId").and_then(identifier_i64),
                entry.get(text).and_then(Fv::as_str),
            ) else {
                continue;
            };
            let text = plain(text);
            let named = OPERATIONS
                .iter()
                .position(|(name, _)| plain(name) == text)
                .map(Typed::Says)
                .or_else(|| (text == "USERDEFINED").then_some(Typed::Unsure));
            match named {
                Some(said) if id == DOOR_OPERATION_TYPE => {
                    if said == Typed::Unsure || (found != Typed::Nothing && found != said) {
                        return Typed::Unsure;
                    }
                    found = said;
                }
                Some(_) if id > 0 => return Typed::Unsure,
                _ => {}
            }
        }
    }
    found
}

fn id_field(graph: &ObjectGraph, name: &str) -> Option<u64> {
    graph
        .objects
        .first()?
        .fields
        .get(name)
        .and_then(identifier_u64)
}

fn door(graph: &ObjectGraph) -> Option<Door> {
    let root = &graph.objects.first()?.fields;
    let flag = |name: &str| root.get(name).and_then(Fv::as_bool);
    // A door's record holds one. Were there several, which is its own wouldn't be known.
    let mut symbols = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "InstanceInfo")
        .map(|info| info.fields.get("m_symbolId").and_then(identifier_u64));
    let drawn_by = symbols.next()??;
    if symbols.any(|other| other != Some(drawn_by)) {
        return None;
    }
    Some(Door {
        type_id: id_field(graph, "m_masterSymbolId")?,
        drawn_by,
        level: id_field(graph, "m_assocLevelId"),
        host: id_field(graph, "m_hostId"),
        flips: flag("m_flippedX")
            .zip(flag("m_flippedY"))
            .map(|(x, y)| [x, y]),
    })
}

/// A `DBViewPlan`: the Level it is of, its view type and what it shows. A template, and a
/// plan of no Level, is `Some(None)`; one that doesn't read is `None`.
fn plan(graph: &ObjectGraph) -> Option<Option<(u64, u64, Plan)>> {
    let root = &graph.objects.first()?.fields;
    if root.get("m_isTemplate")?.as_bool()? {
        return Some(None);
    }
    let detail = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ParamValueSetInt")
        .filter_map(|object| object.fields.get("m_paramSet")?.as_array())
        .flatten()
        .find(|entry| entry.get("m_paramId").and_then(identifier_i64) == Some(VIEW_DETAIL_LEVEL))
        .and_then(|entry| entry.get("m_value")?.as_i64());
    let named = |name: &str| root.get(name).and_then(identifier_i64);
    let (level, view_type) = (named("m_genElemId")?, named("m_dbViewTypeId")?);
    let (Ok(level), Ok(view_type)) = (u64::try_from(level), u64::try_from(view_type)) else {
        return Some(None);
    };
    Some(Some((
        level,
        view_type,
        Plan {
            cut: root
                .get("m_cutPlaneElev")
                .and_then(Fv::as_f64)
                .filter(|cut| cut.is_finite()),
            detail,
        },
    )))
}

/// The IFC4 `OperationType` Revit's export gives the type of each of `doors`, on every
/// release the native record path reads: the doors the export writes, by ElementId, each
/// with its `OverallWidth` in feet where it has one. A door it isn't known for is left out,
/// whether Revit's export says `NOTDEFINED` there or not.
pub fn door_operations(
    rf: &mut RevitFile,
    doors: &BTreeMap<u64, Option<f64>>,
) -> anyhow::Result<BTreeMap<u64, &'static str>> {
    let mut out = BTreeMap::new();
    if doors.is_empty() {
        return Ok(out);
    }
    let mut read: BTreeMap<u64, Door> = BTreeMap::new();
    let mut plans: BTreeMap<u64, (u64, u64, Plan)> = BTreeMap::new();
    let mut plan_types: BTreeSet<u64> = BTreeSet::new();
    let mut curtain_types: BTreeSet<u64> = BTreeSet::new();
    let mut every_plan_read = true;
    let options = native_document::Options {
        selected_ids: doors.keys().copied().collect(),
        selected_classes: ["DBViewPlan", "DBViewType", "NewCurtainWallType"]
            .map(str::to_string)
            .into(),
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let (id, graph) = (record.identity.element_id, record.graph.as_ref());
        match record.class_name.as_deref() {
            Some("NewCurtainWallType") => {
                curtain_types.insert(id);
            }
            Some("DBViewType") => {
                let family = graph
                    .and_then(|graph| graph.objects.first()?.fields.get("m_systemFamilyIdx"))
                    .and_then(Fv::as_i64);
                match family {
                    Some(family) if PLAN_FAMILIES.contains(&family) => {
                        plan_types.insert(id);
                    }
                    Some(_) => {}
                    None => every_plan_read = false,
                }
            }
            Some("DBViewPlan") => match graph.and_then(plan) {
                Some(Some(found)) => {
                    plans.insert(id, found);
                }
                Some(None) => {}
                None => every_plan_read = false,
            },
            _ => {
                if let Some(found) = graph.filter(|_| doors.contains_key(&id)).and_then(door) {
                    read.insert(id, found);
                }
            }
        }
        Ok(())
    })?;

    let types: BTreeSet<u64> = read.values().map(|door| door.type_id).collect();
    let drawn: BTreeSet<u64> = read.values().map(|door| door.drawn_by).collect();
    let hosts: BTreeSet<u64> = read.values().filter_map(|door| door.host).collect();
    let mut words: BTreeMap<u64, Typed> = BTreeMap::new();
    let mut drawings: BTreeMap<u64, Drawing> = BTreeMap::new();
    let mut runs: BTreeMap<u64, Vec<bool>> = BTreeMap::new();
    let mut wall_types: BTreeMap<u64, u64> = BTreeMap::new();
    let options = native_document::Options {
        selected_ids: types.iter().chain(&drawn).chain(&hosts).copied().collect(),
        channels: BTreeSet::from([102, 103]),
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        if record.channel == 103 {
            if types.contains(&id) || drawn.contains(&id) {
                runs.insert(id, hands(graph));
            }
            if types.contains(&id) {
                if let Some(drawing) = Drawing::read(graph) {
                    drawings.insert(id, drawing);
                }
            }
            return Ok(());
        }
        if types.contains(&id) {
            words.insert(id, typed(graph));
        }
        if hosts.contains(&id) && record.class_name.as_deref() == Some("SWall") {
            if let Some(wall_type) = id_field(graph, "m_WallAttributesId") {
                wall_types.insert(id, wall_type);
            }
        }
        Ok(())
    })?;

    // The first plan of each Level, by ElementId.
    let mut level_plans: BTreeMap<u64, Plan> = BTreeMap::new();
    for (level, view_type, plan) in plans.into_values() {
        if plan_types.contains(&view_type) {
            level_plans.entry(level).or_insert(plan);
        }
    }
    // The plan each type is seen in, unless an unread door could come before its first.
    let mut type_plans: BTreeMap<u64, Plan> = BTreeMap::new();
    let first_unread = doors.keys().find(|id| !read.contains_key(id));
    for (id, door) in &read {
        if !every_plan_read || first_unread.is_some_and(|unread| unread < id) {
            break;
        }
        if let Some(plan) = door.level.and_then(|level| level_plans.get(&level)) {
            type_plans.entry(door.type_id).or_insert(*plan);
        }
    }
    for (id, drawing) in &drawings {
        let plan = type_plans.get(id);
        eprintln!("DBG type {id} half {:?} whole_box {} plan {:?}", drawing.half, drawing.whole_box, plan);
        for drawn in &drawing.arcs {
            eprintln!("DBG   arc centre {:?} x {:?} y {:?} r {} range {:?} whole {} hidden {} conditions {:?} seen {:?}", drawn.arc.center, drawn.arc.x, drawn.arc.y, drawn.arc.radius, drawn.arc.range, drawn.whole, drawn.hidden, drawn.conditions.iter().map(|c| (c.class.clone(), c.comparison, c.negate, c.direction, c.parameter, c.value, c.range)).collect::<Vec<_>>(), plan.map(|plan| drawn.conditions.iter().map(|c| shown(c, plan)).collect::<Vec<_>>()));
        }
    }
    for (id, door) in &read {
        let wall_type = door.host.and_then(|host| wall_types.get(&host));
        let curtain = wall_type.map(|wall_type| curtain_types.contains(wall_type));
        let operation = match words.get(&door.type_id) {
            Some(Typed::Says(index)) => {
                let (name, flipped) = OPERATIONS[*index];
                match door.flips {
                    _ if flipped == Some(name) => Some(name),
                    Some([x, y]) if curtain == Some(false) => {
                        if x == y {
                            Some(name)
                        } else {
                            flipped
                        }
                    }
                    _ => None,
                }
            }
            Some(Typed::Nothing) => {
                let mirrored = if door.drawn_by == door.type_id {
                    Some(false)
                } else {
                    runs.get(&door.type_id)
                        .zip(runs.get(&door.drawn_by))
                        .and_then(|(of_type, of_door)| mirror_image(of_type, of_door))
                };
                // A curtain wall's door is placed by its box, any other by its width.
                let width = match curtain {
                    Some(true) => Some(None),
                    Some(false) => doors[id].map(Some),
                    None => None,
                };
                drawings
                    .get(&door.type_id)
                    .zip(type_plans.get(&door.type_id))
                    .zip(width.zip(mirrored))
                    .and_then(|((drawing, plan), (width, mirrored))| {
                        drawing.operation(plan, width, mirrored)
                    })
            }
            Some(Typed::Unsure) | None => None,
        };
        if let Some(operation) = operation {
            out.insert(*id, operation);
        }
    }
    Ok(out)
}
