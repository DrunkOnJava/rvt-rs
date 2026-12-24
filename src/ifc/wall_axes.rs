//! A wall's `Axis`: the line Revit's IFC export writes beside the wall's body, from which programs
//! lay walls out again (#2367, RE-606).
//!
//! It's the wall's location line, cut back or gone on with where the wall joins others. How far it
//! goes, the shape that Revit saved for the wall says: that has no layers and ends flat at a
//! corner, right where the line ends. In Revit's own exports that's so at both ends of every wall
//! whose shape is read whole, also where the wall is written layer by layer and some of its layers
//! go on past the line. The line lies as high as the foot of the body.
//!
//! A wall without such a shape has no `Axis`, and neither has a curved one.

use super::IfcModel;
use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{IfcEntity, WallLine};
use crate::native_saved_mesh::Primitive;
use crate::partition_schema_mvp as mvp;
use crate::walker::InstanceField;
use std::collections::{BTreeMap, HashMap};

/// How far apart, feet, a corner of the saved shape, which is in single precision, and one of the
/// drawn body may lie and be one.
const SAME_CORNER_FEET: f64 = 2e-4;

/// The location line of the straight wall that's entity `element`, from its decoded fields.
pub(super) fn line(element: usize, fields: &[(String, InstanceField)]) -> Option<WallLine> {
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
        reach_feet: None,
    })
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

/// The location line of each straight wall, by the wall's index.
pub(super) fn lines(model: &IfcModel) -> HashMap<usize, [[f64; 2]; 2]> {
    all(model)
        .map(|line| (line.element, line.line_feet))
        .collect()
}

/// From where to where along `line` the shape goes that Revit saved for its wall, feet from the
/// line's start.
pub(super) fn reach(line: [[f64; 2]; 2], shape: &[Primitive]) -> Option<[f64; 2]> {
    let along = along(line)?;
    let [low, high] = shape
        .iter()
        .flat_map(|face| &face.vertices)
        .map(|p| along([p[0], p[1]]))
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
            [low.min(at), high.max(at)]
        });
    ((high - low).is_finite() && high - low > SAME_CORNER_FEET).then_some([low, high])
}

/// Give the walls' lines the [`reach`] of their shapes, by the wall's index.
pub(super) fn set_reaches(model: &mut IfcModel, reaches: &BTreeMap<usize, [f64; 2]>) {
    for entity in &mut model.entities {
        if let IfcEntity::WallAxes { lines } = entity {
            for line in lines {
                line.reach_feet = reaches.get(&line.element).copied();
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
    let reach = line.reach_feet?;
    let body = body_mesh(element_body(entity, &model.representation_maps)?)?;
    let placement = Placement::new(*location_feet, *rotation_radians);
    let [start, end] = line.line_feet.map(|[x, y]| {
        let [x, y, _] = placement.local([x, y, 0.0]);
        [x, y]
    });
    let along = along([start, end])?;
    let length = along(end);
    let corners: Vec<f64> = body
        .vertices
        .iter()
        .map(|p| along([p[0], p[1]]))
        .chain([0.0, length])
        .collect();
    let foot = body
        .vertices
        .iter()
        .map(|p| p[2])
        .fold(f64::INFINITY, f64::min);
    let ends = reach.map(|at| {
        let nearest = corners
            .iter()
            .copied()
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()));
        let at = nearest
            .filter(|corner| (corner - at).abs() <= SAME_CORNER_FEET)
            .unwrap_or(at);
        let share = at / length;
        [
            start[0] + share * (end[0] - start[0]),
            start[1] + share * (end[1] - start[1]),
            foot,
        ]
    });
    ends.iter().flatten().all(|v| v.is_finite()).then_some(ends)
}

/// How far along the endless line through `start` and `end` a point lies, from `start`.
fn along([start, end]: [[f64; 2]; 2]) -> Option<impl Fn([f64; 2]) -> f64> {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = dx.hypot(dy);
    (length.is_finite() && length > SAME_CORNER_FEET)
        .then(|| move |p: [f64; 2]| ((p[0] - start[0]) * dx + (p[1] - start[1]) * dy) / length)
}
