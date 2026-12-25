//! A project's grid lines, from their own native records (RE-539).
//!
//! A grid line is a `Grid` record. It holds its name (`m_text`) and the upright plane it
//! stands in: a `Plane` with an origin, two axes and the corners of its extent along them
//! (`m_Envelope`). The level one of the two axes is the line, and the upright one how far
//! down and up it reaches, which says which storeys it crosses. Either axis may be the
//! level one: on Snowdon Towers Structural 8 of the 15 are drawn with the second.
//!
//! A curved grid line stands in an upright `CylSurf` instead: a centre, a radius, two level
//! axes from which its angle is counted, and the corners of its extent, an angle and a height
//! each. Revit's API gives it as an arc that runs the way the angle grows, on Revit 2024 to
//! 2027 alike. The height either kind is drawn at doesn't count: the API has them all at 0.

use crate::graph_value::Fv;
use crate::native_json::{agree, finite_triple};
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document};
use std::collections::BTreeMap;

/// How far from upright or level an axis may be, and how far its length from one.
const AXIS_TOLERANCE: f64 = 1e-9;

/// The shortest a grid line is, in feet: no Revit line is as short.
const SHORTEST_FEET: f64 = 1e-3;

/// A straight, upright grid line.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeGrid {
    pub element_id: u64,
    pub name: String,
    /// The direction in plan Revit 2024 runs it in: the upright axis crossed with its
    /// plane's normal. Revit 2026 runs it the other way.
    pub direction: [f64; 2],
    /// Its two ends in plan, model feet, in that direction.
    pub ends: [[f64; 2]; 2],
    /// The lowest and highest it reaches, model feet.
    pub reach: [f64; 2],
}

/// An upright grid line along an arc.
#[derive(Debug, Clone, PartialEq)]
pub struct NativeGridArc {
    pub element_id: u64,
    pub name: String,
    /// The arc's centre in plan, model feet.
    pub center: [f64; 2],
    /// Its start, middle and end in plan, model feet, the way it is drawn.
    pub points: [[f64; 2]; 3],
    /// Whether it is drawn anticlockwise, seen from above.
    pub anticlockwise: bool,
    /// The lowest and highest it reaches, model feet.
    pub reach: [f64; 2],
}

/// The grid lines of a file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NativeGrids {
    /// The straight ones, by ElementId.
    pub lines: Vec<NativeGrid>,
    /// The ones along an arc, by ElementId.
    pub arcs: Vec<NativeGridArc>,
    /// The ElementIds of the rest: not upright, or saved in several copies that don't say
    /// the same.
    pub others: Vec<u64>,
}

/// A grid line as its record holds it.
#[derive(Debug, Clone, PartialEq)]
enum Shape {
    Line(NativeGrid),
    Arc(NativeGridArc),
}

/// The two numbers at `value`.
fn pair(value: &Fv) -> Option<[f64; 2]> {
    let values = value.as_array()?;
    let [a, b] = values else {
        return None;
    };
    let pair = [a.as_f64()?, b.as_f64()?];
    pair.iter().all(|v| v.is_finite()).then_some(pair)
}

/// The fields of the first `class` object of `graph`.
fn fields<'a>(graph: &'a ObjectGraph, class: &str) -> Option<&'a Fv> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// The grid line of a `Grid` record, along a line or an arc.
fn shape(element_id: u64, graph: &ObjectGraph) -> Option<Shape> {
    line(element_id, graph)
        .map(Shape::Line)
        .or_else(|| arc(element_id, graph).map(Shape::Arc))
}

/// The grid line of a `Grid` record that stands in an upright cylinder.
fn arc(element_id: u64, graph: &ObjectGraph) -> Option<NativeGridArc> {
    let surface = fields(graph, "CylSurf")?;
    let center = finite_triple(surface.get("m_center")?)?;
    let radius = surface.get("m_radius")?.as_f64()?;
    let [x, y, up] = [
        finite_triple(surface.get("m_xVec")?)?,
        finite_triple(surface.get("m_yVec")?)?,
        finite_triple(surface.get("m_zVec")?)?,
    ];
    let corners = surface.get("m_Envelope")?.get("m_corners")?.as_array()?;
    let [low, high] = corners else {
        return None;
    };
    let (low, high) = (pair(low)?, pair(high)?);
    let one = |length: f64| (length - 1.0).abs() <= AXIS_TOLERANCE;
    let level = |axis: [f64; 3]| axis[2].abs() <= AXIS_TOLERANCE && one(axis[0].hypot(axis[1]));
    let turn = high[0] - low[0];
    // Every one seen has its third axis up.
    let upright = up[0].hypot(up[1]) <= AXIS_TOLERANCE && one(up[2]);
    let square = (x[0] * y[0] + x[1] * y[1]).abs() <= AXIS_TOLERANCE;
    if !(level(x) && level(y) && square && upright)
        || !(turn > 0.0 && turn < std::f64::consts::TAU)
        || !(radius.is_finite() && radius * turn >= SHORTEST_FEET)
    {
        return None;
    }
    let points = [low[0], (low[0] + high[0]) / 2.0, high[0]].map(|angle| {
        let (sine, cosine) = angle.sin_cos();
        [0, 1].map(|i| center[i] + radius * (cosine * x[i] + sine * y[i]))
    });
    let mut reach = [low[1], high[1]].map(|at| center[2] + at);
    reach.sort_by(f64::total_cmp);
    Some(NativeGridArc {
        element_id,
        name: fields(graph, "Grid")?.get("m_text")?.as_str()?.to_string(),
        center: [center[0], center[1]],
        points,
        anticlockwise: x[0] * y[1] > x[1] * y[0],
        reach,
    })
}

/// The grid line of a `Grid` record that stands in an upright plane.
fn line(element_id: u64, graph: &ObjectGraph) -> Option<NativeGrid> {
    let plane = fields(graph, "Plane")?;
    let origin = finite_triple(plane.get("m_origin")?)?;
    let axes = [
        finite_triple(plane.get("m_xVec")?)?,
        finite_triple(plane.get("m_yVec")?)?,
    ];
    let corners = plane.get("m_Envelope")?.get("m_corners")?.as_array()?;
    let [low, high] = corners else {
        return None;
    };
    let (low, high) = (pair(low)?, pair(high)?);
    let one = |length: f64| (length - 1.0).abs() <= AXIS_TOLERANCE;
    let level = axes
        .iter()
        .position(|axis| axis[2].abs() <= AXIS_TOLERANCE && one(axis[0].hypot(axis[1])))?;
    let up = 1 - level;
    let upright = axes[up][0].hypot(axes[up][1]) <= AXIS_TOLERANCE && one(axes[up][2].abs());
    if !upright || (high[level] - low[level]).abs() < SHORTEST_FEET {
        return None;
    }
    // The upright axis crossed with the plane's normal, x cross y.
    let [x, y] = axes;
    let direction = [x[0] * y[2] - x[2] * y[0], x[1] * y[2] - x[2] * y[1]];
    let length = direction[0].hypot(direction[1]);
    let direction = direction.map(|v| v / length);
    let along = |at: f64| [0, 1].map(|i| origin[i] + at * axes[level][i]);
    let mut ends = [along(low[level]), along(high[level])];
    let runs = (ends[1][0] - ends[0][0]) * direction[0] + (ends[1][1] - ends[0][1]) * direction[1];
    if runs < 0.0 {
        ends.reverse();
    }
    let mut reach = [low[up], high[up]].map(|at| origin[2] + at * axes[up][2]);
    reach.sort_by(f64::total_cmp);
    Some(NativeGrid {
        element_id,
        name: fields(graph, "Grid")?.get("m_text")?.as_str()?.to_string(),
        direction,
        ends,
        reach,
    })
}

/// The file's grid lines, on every release the native record path reads.
pub fn grids(rf: &mut RevitFile) -> anyhow::Result<NativeGrids> {
    let options = native_document::Options {
        selected_classes: ["Grid".to_string()].into(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    let mut read: BTreeMap<u64, Option<Shape>> = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some("Grid") {
            let id = record.identity.element_id;
            let grid = record.graph.as_ref().and_then(|graph| shape(id, graph));
            agree(&mut read, id, grid);
        }
        Ok(())
    })?;
    let mut out = NativeGrids::default();
    for (id, grid) in read {
        match grid {
            Some(Shape::Line(line)) => out.lines.push(line),
            Some(Shape::Arc(arc)) => out.arcs.push(arc),
            None => out.others.push(id),
        }
    }
    Ok(out)
}
