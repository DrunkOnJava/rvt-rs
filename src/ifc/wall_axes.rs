//! A wall's `Axis`: the line Revit's IFC export writes beside the wall's body, from which programs
//! lay walls out again (#2367, RE-606).
//!
//! It's the wall's location line, cut back at the walls it joins. How far it goes is read in one of
//! two ways, and a wall that neither way settles has no `Axis`:
//!
//! - **A wall of one layer** is as long as its body. That's so on 643 of the 645 walls that Revit's
//!   exports of five projects draw in one piece. The body rvt-rs draws has to be as long as the
//!   shape Revit saved for the wall, or end where the joins say.
//! - **A wall of several layers** ends where its joins say, as some of its layers go on past the
//!   line. Two readings of the joins have to agree ([`crate::native_walls::trimmed_ends`], RE-252).
//!
//! The ends are worked out when the file is written, from the body the wall has then.

use super::IfcModel;
use super::body_geometry::extrusion_rings;
use super::entities::{IfcEntity, SolidShape, WallLine};
use crate::partition_schema_mvp as mvp;
use crate::walker::InstanceField;
use std::collections::{BTreeSet, HashMap};

/// How near two readings of a line's end must be, feet.
const SAME_END_FEET: f64 = 1e-4;

/// The location line of the wall that's entity `element`, from its decoded fields. A curved wall
/// has none here.
pub(super) fn line(
    element: usize,
    fields: &[(String, InstanceField)],
    layered: bool,
) -> Option<WallLine> {
    if mvp::wall_arc_from_fields(fields).is_some() {
        return None;
    }
    let line_feet = match mvp::wall_end_joins_from_fields(fields) {
        Some(joins) => joins.curve,
        None => {
            let centre = mvp::wall_axis_from_fields(fields)?;
            [centre.start, centre.end]
        }
    };
    Some(WallLine {
        element,
        line_feet,
        cut_back_feet: mvp::wall_cut_back_line_from_fields(fields),
        layered,
        body_confirmed: false,
    })
}

/// Note that the bodies of the walls `confirmed` are as long as the shapes Revit saved for them.
pub(super) fn confirm(model: &mut IfcModel, confirmed: &BTreeSet<usize>) {
    for entity in &mut model.entities {
        if let IfcEntity::WallAxes { lines } = entity {
            for line in lines {
                line.body_confirmed |= confirmed.contains(&line.element);
            }
        }
    }
}

/// The two ends of each wall's `Axis` in the wall's own coordinates, feet, by the wall's index.
pub(super) fn local_ends(model: &IfcModel) -> HashMap<usize, [[f64; 3]; 2]> {
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::WallAxes { lines } => Some(lines),
            _ => None,
        })
        .flatten()
        .filter_map(|line| Some((line.element, ends(model, line)?)))
        .collect()
}

fn ends(model: &IfcModel, line: &WallLine) -> Option<[[f64; 3]; 2]> {
    let IfcEntity::BuildingElement {
        ifc_type,
        location_feet,
        rotation_radians,
        extrusion,
        solid_shape,
        ..
    } = model.entities.get(line.element)?
    else {
        return None;
    };
    if !ifc_type.eq_ignore_ascii_case("IFCWALL") {
        return None;
    }
    let [x, y, _] = location_feet.unwrap_or([0.0; 3]);
    let (sin, cos) = rotation_radians.unwrap_or(0.0).sin_cos();
    let local = |point: [f64; 2]| {
        let (dx, dy) = (point[0] - x, point[1] - y);
        [dx * cos + dy * sin, dy * cos - dx * sin]
    };
    let cut_back = line.cut_back_feet.map(|ends| ends.map(local));
    let (plan, saved): (Vec<[f64; 2]>, bool) = match (solid_shape, extrusion) {
        (Some(SolidShape::TriangulatedFaceSet { vertices_feet, .. }), _) => {
            (vertices_feet.iter().map(|p| [p[0], p[1]]).collect(), true)
        }
        (Some(SolidShape::FacetedBrep { vertices_feet, .. }), _) => {
            (vertices_feet.iter().map(|p| [p[0], p[1]]).collect(), false)
        }
        (None, Some(body)) => {
            let (ring, _) = extrusion_rings(body)?;
            (ring.into_iter().map(|(x, y)| [x, y]).collect(), false)
        }
        _ => return None,
    };
    let ends = if line.layered {
        cut_back?
    } else {
        let body = extent_along(&plan, line.line_feet.map(local))?;
        let as_joined = cut_back.is_some_and(|ends| same_ends(body, ends));
        if !(saved || line.body_confirmed || as_joined) {
            return None;
        }
        body
    };
    Some(ends.map(|[x, y]| [x, y, 0.0]))
}

/// The part of the endless line through `start` and `end` that `plan` lies along.
fn extent_along(plan: &[[f64; 2]], [start, end]: [[f64; 2]; 2]) -> Option<[[f64; 2]; 2]> {
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let along = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let (low, high) = plan
        .iter()
        .map(|p| (p[0] - start[0]) * along[0] + (p[1] - start[1]) * along[1])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        });
    (length > 0.0 && (high - low).is_finite() && high - low > SAME_END_FEET)
        .then(|| [low, high].map(|at| [start[0] + along[0] * at, start[1] + along[1] * at]))
}

fn same_ends(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> bool {
    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).hypot(p[1] - q[1]) <= SAME_END_FEET;
    near(a[0], b[0]) && near(a[1], b[1]) || near(a[0], b[1]) && near(a[1], b[0])
}
