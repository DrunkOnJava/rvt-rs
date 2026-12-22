//! Which way a door opens, as Revit's export says it (RE-542).
//!
//! An `IfcDoorType` says how its doors work: `SINGLE_SWING_LEFT`, `DOUBLE_DOOR_SLIDING`.
//! Revit's exporter takes it from text on the door's type where there is some, and else
//! from the swing the type draws in plan (revit-ifc's `DoorWindowInfo.cs` and
//! `GeometryUtil.Get2DArcOrLineFromSymbol`, CLEANROOM.md source 5, read and cited, not
//! copied). [`door_operations`] works out what that comes to from the file's own records:
//!
//! - **The drawing** is the type's saved graphics, not the door's. A door opened by hand
//!   to 15 degrees is drawn that way; its type still draws 90.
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
use crate::symbol_graphics::{self, Arc, BOUNDED_CURVE, Condition, PrimitiveKind};
use crate::vector_math::cross;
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
    /// Half the largest extent of its solids along each axis.
    half: [f64; 3],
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
    let up = condition.direction.map(|direction| direction[2]);
    match (condition.class.as_str(), condition.comparison?) {
        // Seen from the side its direction points to: a plan looks down.
        ("GConditionDir", 6) => Some(up? > 0.999_999),
        ("GConditionDir", 7) => Some(up? < -0.999_999),
        ("GConditionInt", 3) if condition.parameter == Some(3) => {
            Some(plan.detail? == condition.value?)
        }
        ("GConditionCut", 6) if up? > 0.999_999 => {
            let ([low, high], cut) = (condition.range?, plan.cut?);
            Some(!under(cut, low)? && under(cut, high)?)
        }
        ("GConditionCut", 7) if up? > 0.999_999 => Some(false),
        _ => None,
    }
}

/// What `arcs` come to in a door whose box is `half` about its middle, with its left edge
/// `shift` to the left of its type's origin; `None` where that is too close to call. The
/// exporter's `REVOLVING` and `DOUBLE_DOOR_DOUBLE_SWING` are left out: no export at hand
/// holds one it took from arcs.
fn swing(
    arcs: &[&DrawnArc],
    half: [f64; 3],
    shift: f64,
    mirrored: bool,
) -> Option<Option<&'static str>> {
    let turn = if mirrored { -1.0 } else { 1.0 };
    let mut leaves = [Leaf::default(); 2];
    let mut hinges: Vec<[f64; 2]> = Vec::new();
    let mut widest = 0.0_f64;
    for DrawnArc { arc, whole, .. } in arcs {
        let normal = cross(arc.x, arc.y)[2];
        if (normal.abs() - 1.0).abs() > 1e-9 {
            continue;
        }
        let across = turn * arc.center[0];
        if !under(across.abs(), half[0] + REACH)? || !under(arc.center[1].abs(), half[1] + REACH)? {
            continue;
        }
        if *whole {
            return Some(None);
        }
        // Where the arc ends, seen from its hinge: along the wall and out of it.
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
        let sweep = (a[0] * b[0] + a[1] * b[1])
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees();
        let hinge = [across + shift, arc.center[1]];
        let leaf = &mut leaves[usize::from(!under(hinge[0].abs(), REACH)?)];
        if a[1] * b[1] < 0.0 && !under(sweep, 60.0)? {
            leaf.both_ways = true;
        } else if !under(sweep, 30.0)?
            && under(sweep, 170.0)?
            && [a, b].iter().any(|end| (end[0].abs() - 1.0).abs() <= 1e-4)
        {
            // The exporter holds the leaf's free end against the arc's own Y axis, so the
            // way the family's author drew the arc counts beside the way it turns.
            let free = if a[1].abs() > b[1].abs() { a } else { b };
            if free[1] * arc.y[1] * normal > 0.0 {
                leaf.one_way = true;
            } else {
                leaf.other_way = true;
            }
        } else {
            continue;
        }
        widest = widest.max(arc.radius);
        if !hinges
            .iter()
            .any(|h| (h[0] - hinge[0]).abs() <= REACH && (h[1] - hinge[1]).abs() <= REACH)
        {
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
    fn read(graph: &ObjectGraph) -> Option<Self> {
        let graphics = symbol_graphics::decode(graph);
        let mut half = [0.0_f64; 3];
        let mut arcs = Vec::new();
        for primitive in graphics.primitives.iter().filter(|p| !p.embedded) {
            match primitive.kind {
                PrimitiveKind::Solid => {
                    let [first, last] = primitive.faces.map(|n| n as usize);
                    let mut low = [f64::INFINITY; 3];
                    let mut high = [f64::NEG_INFINITY; 3];
                    for face in graphics.faces.get(first..last)? {
                        let [first, last] = face.triangles.map(|n| n as usize);
                        for corner in graphics.triangles.get(first..last)?.iter().flatten() {
                            let point = graphics.vertices.get(*corner as usize)?;
                            for axis in 0..3 {
                                low[axis] = low[axis].min(point[axis]);
                                high[axis] = high[axis].max(point[axis]);
                            }
                        }
                    }
                    let size = [0, 1, 2].map(|axis| high[axis] - low[axis]);
                    // A flat one has no volume, and the exporter passes it over.
                    if size.iter().all(|extent| *extent > TOO_CLOSE) {
                        for axis in 0..3 {
                            half[axis] = half[axis].max(size[axis] / 2.0);
                        }
                    }
                }
                PrimitiveKind::Arc => {
                    let chain = graphics.chains.get(primitive.chain as usize)?;
                    arcs.push(DrawnArc {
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
        (half[0] > 0.0).then_some(Self { half, arcs })
    }

    /// What the exporter makes of a door of this type, `width` wide where a plain wall
    /// hosts it and `None` where a curtain wall does; `None` where that isn't known.
    fn operation(&self, plan: &Plan, width: Option<f64>, mirrored: bool) -> Option<&'static str> {
        let shift = width.map_or(self.half[0], |width| width / 2.0);
        // Whether an arc is seen isn't always known. The answer has to be the same
        // either way, and the same with the arcs that aren't shown as without them.
        let mut answers = BTreeSet::new();
        for (unknown, hidden) in [(false, false), (false, true), (true, false), (true, true)] {
            let seen: Vec<&DrawnArc> = self
                .arcs
                .iter()
                .filter(|arc| hidden || !arc.hidden)
                .filter(|arc| {
                    let shown: Vec<_> = arc.conditions.iter().map(|c| shown(c, plan)).collect();
                    !shown.contains(&Some(false)) && (unknown || !shown.contains(&None))
                })
                .collect();
            answers.insert(swing(&seen, self.half, shift, mirrored)?);
        }
        if answers.len() == 1 {
            answers.pop_first()?
        } else {
            None
        }
    }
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
            (radius > 0.1 && (normal.abs() - 1.0).abs() < 1e-6).then_some(normal > 0.0)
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

/// The entry of [`OPERATIONS`] a text names, as the exporter compares them: with no regard
/// to case, spaces and underscores.
fn named(text: &str) -> Option<usize> {
    let plain = |text: &str| -> String {
        text.chars()
            .filter(|c| !c.is_whitespace() && *c != '_')
            .flat_map(char::to_uppercase)
            .collect()
    };
    let wanted = plain(text);
    OPERATIONS
        .iter()
        .position(|(name, _)| plain(name) == wanted)
}

/// What a type's record says of its operation in words. The exporter also takes a
/// parameter named "Operation". Which of a family's own parameters that is isn't read
/// here, so any of them that names an operation leaves it unsure.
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
            let user_defined = text
                .trim()
                .replace([' ', '_'], "")
                .eq_ignore_ascii_case("USERDEFINED");
            match (id == DOOR_OPERATION_TYPE, named(text)) {
                (true, Some(operation)) => found = Typed::Says(operation),
                (true, None) if user_defined => return Typed::Unsure,
                (false, Some(_)) if id > 0 => return Typed::Unsure,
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
    let drawn_by = graph
        .objects
        .iter()
        .find(|object| object.class_name == "InstanceInfo")
        .and_then(|info| info.fields.get("m_symbolId"))
        .and_then(identifier_u64)?;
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

/// A `DBViewPlan`: the Level it is of, its view type and what it shows. A template is
/// `Some(None)`.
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
    let (Some(level), Some(view_type)) = (
        id_field(graph, "m_genElemId"),
        id_field(graph, "m_dbViewTypeId"),
    ) else {
        // Of no Level.
        return Some(None);
    };
    Some(Some((
        level,
        view_type,
        Plan {
            cut: root.get("m_cutPlaneElev").and_then(Fv::as_f64),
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
                if family.is_some_and(|family| PLAN_FAMILIES.contains(&family)) {
                    plan_types.insert(id);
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
