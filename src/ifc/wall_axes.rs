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
use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{IfcEntity, WallLine};
use crate::native_saved_mesh::Primitive;
use crate::partition_schema_mvp as mvp;
use crate::walker::InstanceField;
use std::collections::{BTreeMap, HashMap};

/// How near two readings of a line's end must be, feet.
const SAME_END_FEET: f64 = 2e-4;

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
        saved_feet: None,
    })
}

/// The location line of each straight wall, by the wall's index.
pub(super) fn lines(model: &IfcModel) -> HashMap<usize, [[f64; 2]; 2]> {
    all(model)
        .map(|line| (line.element, line.line_feet))
        .collect()
}

fn all(model: &IfcModel) -> impl Iterator<Item = &WallLine> {
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::WallAxes { lines } => Some(lines),
            _ => None,
        })
        .flatten()
}

/// How far along `line` the shape goes that Revit saved for its wall.
pub(super) fn saved_ends(line: [[f64; 2]; 2], shape: &[Primitive]) -> Option<[[f64; 2]; 2]> {
    let plan = shape
        .iter()
        .flat_map(|face| &face.vertices)
        .map(|p| [p[0], p[1]]);
    extent_along(plan, line)
}

/// Give the walls' lines how far their saved shapes go, by the wall's index.
pub(super) fn set_saved_ends(model: &mut IfcModel, ends: &BTreeMap<usize, [[f64; 2]; 2]>) {
    for entity in &mut model.entities {
        if let IfcEntity::WallAxes { lines } = entity {
            for line in lines {
                line.saved_feet = ends.get(&line.element).copied();
            }
        }
    }
}

/// The two ends of each wall's `Axis` in the wall's own coordinates, feet, by the wall's index.
pub(super) fn local_ends(model: &IfcModel) -> HashMap<usize, [[f64; 3]; 2]> {
    all(model)
        .filter_map(|line| Some((line.element, ends(model, line)?)))
        .collect()
}

fn ends(model: &IfcModel, line: &WallLine) -> Option<[[f64; 3]; 2]> {
    let entity = model.entities.get(line.element)?;
    let IfcEntity::BuildingElement {
        ifc_type,
        location_feet,
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    if !ifc_type.eq_ignore_ascii_case("IFCWALL") {
        return None;
    }
    let body = body_mesh(element_body(entity, &model.representation_maps)?)?;
    let placement = Placement::new(*location_feet, *rotation_radians);
    let local = |ends: [[f64; 2]; 2]| {
        ends.map(|[x, y]| {
            let [x, y, _] = placement.local([x, y, 0.0]);
            [x, y]
        })
    };
    let own = local(line.line_feet);
    let cut_back = line.cut_back_feet.map(local);
    let drawn = (!line.layered)
        .then(|| extent_along(body.vertices.iter().map(|p| [p[0], p[1]]), own))
        .flatten();
    let ends = match line.saved_feet.map(local) {
        // The saved shape's corners are in single precision: where a line read elsewhere ends
        // at one, it's that line's end.
        Some(saved) => [0, 1].map(|end| {
            [cut_back, drawn, Some(own)]
                .into_iter()
                .flatten()
                .map(|ends| ends[end])
                .find(|point| near(*point, saved[end]))
                .unwrap_or(saved[end])
        }),
        None if line.layered => cut_back?,
        None => {
            let (drawn, cut_back) = (drawn?, cut_back?);
            (near(drawn[0], cut_back[0]) && near(drawn[1], cut_back[1])).then_some(drawn)?
        }
    };
    Some(ends.map(|[x, y]| [x, y, 0.0]))
}

/// The part of the endless line through `start` and `end` that `plan` lies along, from the end
/// nearer to `start`.
fn extent_along(
    plan: impl Iterator<Item = [f64; 2]>,
    [start, end]: [[f64; 2]; 2],
) -> Option<[[f64; 2]; 2]> {
    let length = (end[0] - start[0]).hypot(end[1] - start[1]);
    let along = [(end[0] - start[0]) / length, (end[1] - start[1]) / length];
    let (low, high) = plan
        .map(|p| (p[0] - start[0]) * along[0] + (p[1] - start[1]) * along[1])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
            (low.min(at), high.max(at))
        });
    (length > 0.0 && (high - low).is_finite() && high - low > SAME_END_FEET)
        .then(|| [low, high].map(|at| [start[0] + along[0] * at, start[1] + along[1] * at]))
}

fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= SAME_END_FEET
}
