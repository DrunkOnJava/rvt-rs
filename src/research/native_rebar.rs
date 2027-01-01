//! Reinforcing bars, from their own native records (RE-543).
//!
//! A `Rebar`, one or more bars laid by hand or by a layout rule, holds a `RebarInstance`:
//! how many places the set has (`m_numberOfBarPositions`), which of them hold a bar
//! (`m_includedBars`), where each is (`m_barPositionsRelativeToFirstBarArr`, and a bar's own
//! move after it, `m_individualBarsTrf`), and the bars' type (`m_barTypeId`), shape
//! (`m_shapeId`) and length (`m_barLength`). From Revit 2023 on its `RebarInstCache` saves
//! the centre line of the first bar, as lines and arcs.
//!
//! A free-form `Rebar`, bent to follow its host's faces, holds a `RebarInstFreeForm`. Its
//! cache saves a line for each bar, where the bar is.
//!
//! A `RebarInSystem`, one set of an area reinforcement, names its `RebarSystem` and which
//! layer's which set it is (`m_key`). That record holds the `RebarInstance`, whose bar runs
//! straight from the origin of `m_shapeInstTrf` along its −X for `m_barLength`, or along a
//! saved centre line.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document;
use crate::native_json::{finite_triple, identifier_i64, identifier_u64};
use crate::native_parameters::ObjectGraph;
use crate::native_saved_mesh::pointer;
use crate::symbol_graphics;
use crate::vector_math::distance;
use std::collections::{BTreeMap, BTreeSet};

/// What the bars of one file may hold together, their points and [`A_BAR`] more for each
/// bar: far more than any project's.
const MOST_HELD: usize = 1 << 24;
const A_BAR: usize = 6;

/// Prefix of the derived rebar fields [`BarSet`] writes into a decoded
/// product in [`crate::partition_schema_mvp`]. These are not Revit fields:
/// the IFC writer turns them into the project-defined `RvtRebarParameters`
/// property set. Values come only from the native records read here.
pub const REBAR_DERIVED_FIELD_PREFIX: &str = "rvt_rebar:";
/// The file's `m_schedMark`, where set.
pub const REBAR_SCHEDULE_MARK_FIELD: &str = "rvt_rebar:schedule_mark";
/// Raw `m_layoutRule` of the `RebarInstance`.
pub const REBAR_LAYOUT_RULE_FIELD: &str = "rvt_rebar:layout_rule";
/// `m_maxSpacing` in feet. Written to `RvtRebarParameters.Spacing` only
/// for the spacing-driven layouts (`Maximum Spacing`, `Number With Spacing`,
/// `Minimum Clear Spacing`), where this value is the placing rule.
pub const REBAR_SPACING_FIELD: &str = "rvt_rebar:spacing";
/// `m_barLength` in feet.
pub const REBAR_BAR_LENGTH_FIELD: &str = "rvt_rebar:bar_length";
/// How many bars the set actually contains.
pub const REBAR_NUMBER_OF_BARS_FIELD: &str = "rvt_rebar:number_of_bars";
/// A `RebarShape` driving dimension by its file caption, in feet.
pub fn rebar_shape_parameter_field(caption: &str) -> String {
    format!("{REBAR_DERIVED_FIELD_PREFIX}shape:{caption}")
}

/// The shape captions measured on RebarShape parameter definitions in the
/// official samples: `A`..`H`, `J`, `K`, `O` and `R`. The shape parameter
/// table also names other captions, but only these are exposed so the
/// project-defined property set does not claim an unmeasured shape letter.
pub fn is_rebar_shape_parameter_caption(caption: &str) -> bool {
    matches!(
        caption,
        "A" | "B" | "C" | "D" | "E" | "F" | "G" | "H" | "J" | "K" | "O" | "R"
    )
}

/// Every field that's read here of a record's objects. The others are read past
/// ([`native_document::Options::graph_fields`]): a set's record is most of what it costs (#1829).
const FIELDS: &[&str] = &[
    "m_barLength",
    "m_barMaterial",
    "m_barModelDiameter",
    "m_barPositionsRelativeToFirstBarArr",
    "m_barTypeId",
    "m_caption",
    "m_center",
    "m_centerlineCurves",
    "m_dirVec",
    "m_distributionType",
    "m_endParams",
    "m_hookTypeId0",
    "m_hookTypeId1",
    "m_id",
    "m_includedBars",
    "m_individualBarsTrf",
    "m_key",
    "m_layers",
    "m_layoutRule",
    "m_maxSpacing",
    "m_name",
    "m_noSelfIntersectingCenterlineCurves",
    "m_numberOfBarPositions",
    "m_oCacheData",
    "m_origin",
    "m_pParamDef",
    "m_paramElemId",
    "m_params",
    "m_radius",
    "m_selfIntersectingCenterlineCurves",
    "m_schedMark",
    "m_shapeId",
    "m_shapeInstTrf",
    "m_symbolId",
    "m_systemId",
    "m_xVec",
    "m_yVec",
];

/// How far apart, in feet, two pieces of one centre line may meet.
const MEETING: f64 = 1e-4;

/// A bar's centre line in model feet. Its first point starts it, and each piece adds its
/// end, an arc its middle before that.
#[derive(Debug, Clone, PartialEq)]
pub struct CentreLine {
    pub points: Vec<[f64; 3]>,
    /// For each piece, whether it is an arc.
    pub arcs: Vec<bool>,
}

/// One bar of a set.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    /// Its place in the set, from 1. A place without a bar keeps its number.
    pub place: u32,
    pub line: CentreLine,
    /// Its length as Revit schedules it, or a free-form bar's own along its line.
    pub length_feet: f64,
}

/// The bars of one `Rebar` or `RebarInSystem` element.
#[derive(Debug, Clone, PartialEq)]
pub struct BarSet {
    pub type_id: u64,
    pub type_name: String,
    /// The name of the bar type's material, where it has one.
    pub material: Option<String>,
    pub radius_feet: f64,
    /// The name of its `RebarShape`, where it has one.
    pub shape: Option<String>,
    /// How many places the set has.
    pub places: u32,
    pub bars: Vec<Bar>,
    /// The `RebarShape`'s driving dimensions by caption, in feet: the
    /// measured captions `A`..`H`, `J`, `K`, `O` and `R` only. Only
    /// parameters whose caption is stored in this file's `ParamElemExternal`
    /// records are kept.
    pub shape_parameters: BTreeMap<String, f64>,
    /// The raw `RebarInstance.m_layoutRule` value, where saved. The export
    /// maps `0` Single, `1` Fixed Number, `2` Maximum Spacing, `3` Number
    /// With Spacing and `4` Minimum Clear Spacing; any other value is
    /// omitted and counted in `exported.rebar_sets_without_layout_rule`.
    pub layout_rule: Option<i64>,
    /// `m_maxSpacing` in feet, where saved and non-negative.
    pub spacing_feet: Option<f64>,
    /// `m_barLength` in feet, where saved.
    pub bar_length_feet: Option<f64>,
    /// The record's `m_schedMark`, where non-empty.
    pub schedule_mark: Option<String>,
    /// The area reinforcement it is part of.
    pub system: Option<BarSystem>,
}

/// An area reinforcement, a `RebarSystem`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct BarSystem {
    pub id: u64,
    pub type_name: String,
}

/// What a `RebarInstance` says, before its type and shape are looked up.
struct Instance {
    type_id: u64,
    shape_id: Option<u64>,
    places: u32,
    bars: Vec<Bar>,
    shape_parameters: BTreeMap<u64, f64>,
    layout_rule: Option<i64>,
    spacing_feet: Option<f64>,
    bar_length_feet: Option<f64>,
}

struct BarType {
    name: String,
    radius_feet: f64,
    material: Option<u64>,
}

/// A `RebarSystem`: its type, and its sets by their layer and their number in it.
struct System {
    type_id: u64,
    sets: BTreeMap<(u64, u64), Instance>,
}

/// Takes `bars` bars of `points` points each off `left`, what the file's may still hold.
/// Where they don't fit, nothing is left for the bars after them either, so that a file made
/// to hold too many is soon read.
fn take(left: &mut usize, bars: usize, points: usize) -> Option<()> {
    let held = points
        .checked_add(A_BAR)
        .and_then(|bar| bar.checked_mul(bars));
    *left = held
        .and_then(|held| left.checked_sub(held))
        .unwrap_or_default();
    (*left > 0).then_some(())
}

fn follow(graph: &ObjectGraph, at: usize, value: &Fv) -> Option<usize> {
    pointer(graph, at, value).ok().flatten()
}

/// The objects a list of pointers in `field` of object `at` names, or `None` where one of
/// them doesn't resolve.
fn followed(graph: &ObjectGraph, at: usize, field: &str) -> Option<Vec<usize>> {
    let list = graph.objects.get(at)?.fields.get(field)?.as_array()?;
    list.iter().map(|value| follow(graph, at, value)).collect()
}

/// The points of a `GLine`, its two ends, or of a `GArc`, its middle between them.
fn curve_points(graph: &ObjectGraph, at: usize) -> Option<Vec<[f64; 3]>> {
    let object = graph.objects.get(at)?;
    let triple = |name: &str| object.fields.get(name).and_then(finite_triple);
    let ends = object.fields.get("m_endParams")?.as_array()?;
    let [from, to] = [ends.first()?.as_f64()?, ends.get(1)?.as_f64()?];
    let points = match object.class_name.as_str() {
        "GLine" => {
            let (origin, along) = (triple("m_origin")?, triple("m_dirVec")?);
            [from, to]
                .map(|t| [0, 1, 2].map(|i| origin[i] + t * along[i]))
                .to_vec()
        }
        "GArc" => {
            let (centre, x, y) = (triple("m_center")?, triple("m_xVec")?, triple("m_yVec")?);
            let radius = object.fields.get("m_radius")?.as_f64()?;
            [from, (from + to) / 2.0, to]
                .map(|t| {
                    let (sin, cos) = t.sin_cos();
                    [0, 1, 2].map(|i| centre[i] + radius * (cos * x[i] + sin * y[i]))
                })
                .to_vec()
        }
        _ => return None,
    };
    points
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        .then_some(points)
}

/// The centre lines the `RebarInstCache` at `cache` saves, by their `OneBarCenterlineCurves`:
/// one for a set of like bars, one for each bar of any other.
fn saved_lines(graph: &ObjectGraph, cache: usize) -> Option<Vec<usize>> {
    // A bar that would run into itself has an adjusted line, which is the one drawn.
    let lines = followed(graph, cache, "m_noSelfIntersectingCenterlineCurves")?;
    if lines.is_empty() {
        return followed(graph, cache, "m_selfIntersectingCenterlineCurves");
    }
    Some(lines)
}

/// The centre line of the `OneBarCenterlineCurves` at `line`.
fn centre_line(graph: &ObjectGraph, line: usize, left: &mut usize) -> Option<CentreLine> {
    let curves = graph.objects.get(line)?.fields.get("m_centerlineCurves")?;
    // A piece adds its end, and an arc its middle.
    take(left, 1, curves.as_array()?.len().checked_mul(2)?)?;
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut arcs = Vec::new();
    for curve in followed(graph, line, "m_centerlineCurves")? {
        let piece = curve_points(graph, curve)?;
        arcs.push(piece.len() == 3);
        match points.last() {
            Some(end) if distance(*end, piece[0]) > MEETING => return None,
            Some(_) => points.extend(&piece[1..]),
            None => points = piece,
        }
    }
    (!arcs.is_empty()).then_some(CentreLine { points, arcs })
}

/// How long the arc from `a` through `b` to `c` is.
fn arc_length(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    // Three points of a circle make a triangle whose sides give its radius, and the angle
    // at the middle one how far the arc turns.
    let (ab, bc, ac) = (distance(a, b), distance(b, c), distance(a, c));
    let half = (ab + bc + ac) / 2.0;
    let area = (half * (half - ab) * (half - bc) * (half - ac))
        .max(0.0)
        .sqrt();
    if area <= f64::EPSILON * ab * bc {
        return ab + bc;
    }
    let radius = ab * bc * ac / (4.0 * area);
    let half_turn = |chord: f64| (chord / (2.0 * radius)).min(1.0).asin();
    2.0 * radius * (half_turn(ab) + half_turn(bc))
}

impl CentreLine {
    fn length(&self) -> f64 {
        let mut at = 0;
        let mut length = 0.0;
        for arc in &self.arcs {
            if *arc {
                let [a, b, c] = [0, 1, 2].map(|next| self.points[at + next]);
                length += arc_length(a, b, c);
                at += 2;
            } else {
                length += distance(self.points[at], self.points[at + 1]);
                at += 1;
            }
        }
        length
    }
}

/// The free-form set at `at`: a line for each of its bars, where the bar is.
fn free_form(graph: &ObjectGraph, at: usize, left: &mut usize) -> Option<Instance> {
    let fields = &graph.objects.get(at)?.fields;
    let included = fields.get("m_includedBars")?.as_array()?;
    let cache = follow(graph, at, fields.get("m_oCacheData")?)?;
    let lines = saved_lines(graph, cache)?;
    if lines.len() != included.len()
        || fields.get("m_numberOfBarPositions")?.as_u64()? != lines.len() as u64
    {
        return None;
    }
    let mut bars = Vec::new();
    for (place, (included, line)) in (1..).zip(included.iter().zip(lines)) {
        if included.as_bool()? {
            let line = centre_line(graph, line, left)?;
            let length_feet = line.length();
            bars.push(Bar {
                place,
                line,
                length_feet,
            });
        }
    }
    Some(Instance {
        type_id: identifier_u64(fields.get("m_barTypeId")?).filter(|id| *id != 0)?,
        shape_id: identifier_u64(fields.get("m_shapeId")?).filter(|id| *id != 0),
        places: u32::try_from(included.len()).ok()?,
        bars,
        shape_parameters: BTreeMap::new(),
        layout_rule: None,
        spacing_feet: None,
        bar_length_feet: None,
    })
}

/// The `RebarInstance.m_params` map: each `ParamElemExternal` id to its saved
/// double value in feet, as stored by `m_map`/`m_values.m_doubles`.
fn shape_parameters(fields: &Fv) -> BTreeMap<u64, f64> {
    let Some(params) = fields.get("m_params") else {
        return BTreeMap::new();
    };
    let pairs = params
        .get("m_map")
        .and_then(|map| map.get("m_map"))
        .or_else(|| params.get("m_map"))
        .and_then(Fv::as_array);
    let doubles = params
        .get("m_values")
        .and_then(|values| values.get("m_doubles"))
        .or_else(|| params.get("m_values"))
        .and_then(Fv::as_array);
    let (Some(pairs), Some(doubles)) = (pairs, doubles) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for pair in pairs {
        let id = pair.get("first").and_then(identifier_u64);
        let index = pair
            .get("second")
            .and_then(|value| value.get("m_index"))
            .and_then(Fv::as_u64);
        let (Some(id), Some(index)) = (id, index) else {
            continue;
        };
        let Some(value) = usize::try_from(index)
            .ok()
            .and_then(|index| doubles.get(index))
            .and_then(Fv::as_f64)
            .filter(|value| value.is_finite())
        else {
            continue;
        };
        out.insert(id, value);
    }
    out
}

/// The `RebarInstance` at `at`; `in_system` for one of a `RebarSystem`, which may save no
/// line where its bars are straight.
fn instance(graph: &ObjectGraph, at: usize, in_system: bool, left: &mut usize) -> Option<Instance> {
    let fields = &graph.objects.get(at)?.fields;
    // The bars of a set are alike only where this is 0. No other value was seen.
    if *left == 0 || fields.get("m_distributionType")?.as_i64()? != 0 {
        return None;
    }
    let number = |name: &str| fields.get(name)?.as_f64().filter(|value| value.is_finite());
    let id = |name: &str| {
        fields
            .get(name)
            .and_then(identifier_u64)
            .filter(|id| *id != 0)
    };
    let length_feet = number("m_barLength").filter(|length| *length > 0.0)?;
    let line = match pointer(graph, at, fields.get("m_oCacheData")?).ok()? {
        // One line for each bar isn't read: which of them is which isn't known.
        Some(cache) => match saved_lines(graph, cache)?[..] {
            [line] => centre_line(graph, line, left)?,
            _ => return None,
        },
        None if in_system => {
            for hook in ["m_hookTypeId0", "m_hookTypeId1"] {
                if identifier_i64(fields.get(hook)?)? > 0 {
                    return None;
                }
            }
            let placed = symbol_graphics::transform(fields.get("m_shapeInstTrf")?)?;
            CentreLine {
                points: vec![
                    symbol_graphics::apply(&placed, [0.0; 3]),
                    symbol_graphics::apply(&placed, [-length_feet, 0.0, 0.0]),
                ],
                arcs: vec![false],
            }
        }
        None => return None,
    };
    let list = |name: &str| fields.get(name).and_then(Fv::as_array);
    let included = list("m_includedBars")?;
    let places = list("m_barPositionsRelativeToFirstBarArr")?;
    let moves = list("m_individualBarsTrf")?;
    let count = fields.get("m_numberOfBarPositions")?.as_u64()?;
    if [included.len(), places.len(), moves.len()]
        .iter()
        .any(|len| *len as u64 != count)
    {
        return None;
    }
    take(left, places.len(), line.points.len())?;
    let mut bars = Vec::new();
    for (index, ((included, place), moved)) in included.iter().zip(places).zip(moves).enumerate() {
        if !included.as_bool()? {
            continue;
        }
        let place = symbol_graphics::transform(place)?;
        let moved = symbol_graphics::transform(moved)?;
        let points: Vec<[f64; 3]> = line
            .points
            .iter()
            .map(|point| symbol_graphics::apply(&moved, symbol_graphics::apply(&place, *point)))
            .collect();
        if !points.iter().flatten().all(|value| value.is_finite()) {
            return None;
        }
        bars.push(Bar {
            place: u32::try_from(index + 1).ok()?,
            line: CentreLine {
                points,
                arcs: line.arcs.clone(),
            },
            length_feet,
        });
    }
    Some(Instance {
        type_id: id("m_barTypeId")?,
        shape_id: id("m_shapeId"),
        places: u32::try_from(count).ok()?,
        bars,
        shape_parameters: shape_parameters(fields),
        layout_rule: fields.get("m_layoutRule").and_then(Fv::as_i64),
        spacing_feet: fields
            .get("m_maxSpacing")
            .and_then(Fv::as_f64)
            .filter(|value| value.is_finite() && *value >= 0.0),
        bar_length_feet: Some(length_feet),
    })
}

/// The name in a record's `SymbolInfo`.
fn symbol_name(graph: &ObjectGraph) -> Option<String> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == "SymbolInfo")
        .and_then(|object| object.fields.get("m_name"))
        .and_then(Fv::as_str)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

fn bar_type(graph: &ObjectGraph) -> Option<BarType> {
    let root = &graph.objects.first()?.fields;
    let diameter = root.get("m_barModelDiameter")?.as_f64()?;
    Some(BarType {
        name: symbol_name(graph)?,
        radius_feet: Some(diameter / 2.0).filter(|radius| radius.is_finite() && *radius > 0.0)?,
        material: root
            .get("m_barMaterial")
            .and_then(identifier_i64)
            .and_then(|id| u64::try_from(id).ok())
            .filter(|id| *id != 0),
    })
}

fn bar_system(graph: &ObjectGraph, left: &mut usize) -> Option<System> {
    let root = &graph.objects.first()?.fields;
    let type_id = identifier_u64(root.get("m_symbolId")?)?;
    let mut sets = BTreeMap::new();
    let layers = root.get("m_layers")?.as_array()?;
    for (layer, value) in (0..).zip(layers) {
        let instances = value.get("m_uncutRebarInstances")?.as_array()?;
        for (index, value) in (0..).zip(instances) {
            if let Some(read) =
                follow(graph, 0, value).and_then(|at| instance(graph, at, true, left))
            {
                sets.insert((layer, index), read);
            }
        }
    }
    Some(System { type_id, sets })
}

/// The bars of each of `elements`, the ElementIds of `Rebar` and `RebarInSystem` elements.
/// One whose centre line isn't saved, as in every file from before Revit 2023, or whose
/// bars have several, is left out, and so is one whose type isn't read, and any past what
/// the bars of one file may hold (2^24 points, a bar counting for six of them and its own).
pub fn bar_sets(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, BarSet>> {
    if elements.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut own: BTreeMap<u64, Instance> = BTreeMap::new();
    let mut parts: BTreeMap<u64, (u64, (u64, u64))> = BTreeMap::new();
    let mut systems: BTreeMap<u64, System> = BTreeMap::new();
    let mut system_types: BTreeMap<u64, String> = BTreeMap::new();
    let mut types: BTreeMap<u64, BarType> = BTreeMap::new();
    let mut shapes: BTreeMap<u64, String> = BTreeMap::new();
    let mut marks: BTreeMap<u64, String> = BTreeMap::new();
    let mut captions: BTreeMap<u64, String> = BTreeMap::new();
    let mut left = MOST_HELD;
    let options = native_document::Options {
        selected_ids: elements.clone(),
        selected_classes: [
            "RebarSystem",
            "AreaReinforcementType",
            "RebarBarType",
            "RebarShape",
            "ParamElemExternal",
        ]
        .map(str::to_string)
        .into(),
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        graph_fields: Some(|_| Some(FIELDS)),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let (id, Some(graph)) = (record.identity.element_id, record.graph.as_ref()) else {
            return Ok(());
        };
        if matches!(
            record.class_name.as_deref(),
            Some("Rebar" | "RebarInSystem")
        ) {
            let mark = graph
                .objects
                .first()
                .and_then(|root| root.fields.get("m_schedMark"))
                .and_then(Fv::as_str)
                .filter(|mark| !mark.is_empty())
                .map(str::to_string);
            if let Some(mark) = mark {
                marks.insert(id, mark);
            }
        }
        match record.class_name.as_deref() {
            Some("Rebar") => {
                let mut held = graph.objects.iter().enumerate().filter(|(_, object)| {
                    matches!(
                        object.class_name.as_str(),
                        "RebarInstance" | "RebarInstFreeForm"
                    )
                });
                if let (Some((at, object)), None) = (held.next(), held.next()) {
                    let read = if object.class_name == "RebarInstance" {
                        instance(graph, at, false, &mut left)
                    } else {
                        free_form(graph, at, &mut left)
                    };
                    own.extend(read.map(|read| (id, read)));
                }
            }
            Some("RebarInSystem") => {
                let part = graph.objects.first().and_then(|root| {
                    let key = root.fields.get("m_key")?;
                    let number = |name: &str| key.get(name).and_then(Fv::as_u64);
                    let system = identifier_u64(root.fields.get("m_systemId")?)?;
                    Some((system, (number("m_layer")?, number("m_index")?)))
                });
                parts.extend(part.map(|part| (id, part)));
            }
            Some("RebarSystem") => {
                systems.extend(bar_system(graph, &mut left).map(|system| (id, system)));
            }
            Some("AreaReinforcementType") => {
                system_types.extend(symbol_name(graph).map(|name| (id, name)));
            }
            Some("RebarBarType") => {
                types.extend(bar_type(graph).map(|read| (id, read)));
            }
            Some("RebarShape") => {
                shapes.extend(symbol_name(graph).map(|name| (id, name)));
            }
            Some("ParamElemExternal") => {
                let read = graph.objects.first().and_then(|root| {
                    let parameter = identifier_u64(root.fields.get("m_id")?)?;
                    let pointer = root.fields.get("m_pParamDef")?;
                    let offset = usize::try_from(pointer.get("offset")?.as_u64()?).ok()?;
                    let definition = graph.edges.iter().find(|edge| {
                        edge.source_object_index == 0 && edge.pointer_offset == offset
                    })?;
                    let object = graph.objects.get(definition.target_object_index)?;
                    if identifier_u64(object.fields.get("m_paramElemId")?)? != parameter {
                        return None;
                    }
                    let caption = object.fields.get("m_caption")?.as_str()?;
                    (!caption.is_empty()).then(|| (parameter, caption.to_string()))
                });
                captions.extend(read);
            }
            _ => {}
        }
        Ok(())
    })?;
    let materials = crate::partition_materials::material_records(rf);
    let placed =
        own.into_iter()
            .map(|(id, read)| (id, None, read))
            .chain(parts.into_iter().filter_map(|(id, (system, key))| {
                let held = systems.get_mut(&system)?;
                let system = BarSystem {
                    id: system,
                    type_name: system_types.get(&held.type_id)?.clone(),
                };
                Some((id, Some(system), held.sets.remove(&key)?))
            }));
    let mut sets = BTreeMap::new();
    for (id, system, read) in placed {
        let Some(bar_type) = types.get(&read.type_id) else {
            continue;
        };
        let shape = match read.shape_id {
            Some(shape) => match shapes.get(&shape) {
                Some(name) => Some(name.clone()),
                None => continue,
            },
            None => None,
        };
        let mut shape_parameters = BTreeMap::new();
        for (parameter, feet) in read.shape_parameters {
            if let Some(caption) = captions.get(&parameter) {
                if is_rebar_shape_parameter_caption(caption) {
                    shape_parameters.insert(caption.clone(), feet);
                }
            }
        }
        sets.insert(
            id,
            BarSet {
                type_id: read.type_id,
                type_name: bar_type.name.clone(),
                material: bar_type
                    .material
                    .and_then(|id| materials.get(&u32::try_from(id).ok()?))
                    .map(|material| material.name.clone()),
                radius_feet: bar_type.radius_feet,
                shape,
                places: read.places,
                bars: read.bars,
                shape_parameters,
                layout_rule: read.layout_rule,
                spacing_feet: read.spacing_feet,
                bar_length_feet: read.bar_length_feet,
                schedule_mark: marks.get(&id).cloned(),
                system,
            },
        );
    }
    Ok(sets)
}
