//! A wall's `Axis`: the line Revit's IFC export writes beside the wall's body, from which programs
//! lay walls out again (#2367, RE-606).
//!
//! It's the wall's location line, straight or an arc, cut back or gone on with where the wall
//! joins others. How far it goes, the shape that Revit saved for the wall says: that has no layers
//! and ends flat at a corner, right where the line ends. In Revit's own exports that's so at both
//! ends of every wall whose shape is read whole, also where the wall is written layer by layer and
//! some of its layers go on past the line. The line lies as high as the foot of the body.
//!
//! A wall without such a shape has no `Axis`.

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

/// The location line of the wall that's entity `element`, from its decoded fields.
pub(super) fn line(element: usize, fields: &[(String, InstanceField)]) -> Option<WallLine> {
    let (line_feet, middle_feet) = if let Some(arc) = mvp::wall_arc_from_fields(fields) {
        let [start, end] = arc.angles;
        let at = |angle: f64| arc.point(angle, 0.0);
        ([at(start), at(end)], Some(at((start + end) / 2.0)))
    } else if let Some(joins) = mvp::wall_end_joins_from_fields(fields) {
        (joins.curve, None)
    } else {
        let centre = mvp::wall_axis_from_fields(fields)?;
        ([centre.start, centre.end], None)
    };
    Some(WallLine {
        element,
        line_feet,
        middle_feet,
        reach_feet: None,
    })
}

/// A wall's location line without its ends: distances run along it from its start.
#[derive(Debug, Clone, Copy)]
pub(super) enum Course {
    Straight {
        start: [f64; 2],
        along: [f64; 2],
    },
    Arc {
        centre: [f64; 2],
        /// Below zero where the arc turns clockwise.
        radius: f64,
        /// The direction of its middle from the centre, radians.
        middle: f64,
        /// How far the middle is from the start.
        half: f64,
    },
}

impl Course {
    fn of([start, end]: [[f64; 2]; 2], middle: Option<[f64; 2]>) -> Option<Course> {
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let Some(middle) = middle else {
            return (length.is_finite() && length > SAME_CORNER_FEET).then(|| Course::Straight {
                start,
                along: [dx / length, dy / length],
            });
        };
        let (mx, my) = (middle[0] - start[0], middle[1] - start[1]);
        let doubled = 2.0 * (mx * dy - my * dx);
        let (mm, ee) = (mx * mx + my * my, dx * dx + dy * dy);
        let (cx, cy) = ((dy * mm - my * ee) / doubled, (mx * ee - dx * mm) / doubled);
        let centre = [start[0] + cx, start[1] + cy];
        let radius = cx.hypot(cy).copysign(doubled);
        let middle = (middle[1] - centre[1]).atan2(middle[0] - centre[0]);
        let arc = |half: f64| Course::Arc {
            centre,
            radius,
            middle,
            half,
        };
        let half = -arc(0.0).along(start);
        (half.is_finite() && half > SAME_CORNER_FEET).then(|| arc(half))
    }

    /// How far from the start the point of the endless line lies that's nearest to `p`.
    fn along(&self, p: [f64; 2]) -> f64 {
        match *self {
            Course::Straight { start, along } => {
                (p[0] - start[0]) * along[0] + (p[1] - start[1]) * along[1]
            }
            Course::Arc {
                centre,
                radius,
                middle,
                half,
            } => {
                let (sin, cos) = ((p[1] - centre[1]).atan2(p[0] - centre[0]) - middle).sin_cos();
                half + radius * sin.atan2(cos)
            }
        }
    }

    fn at(&self, distance: f64) -> [f64; 2] {
        match *self {
            Course::Straight { start, along } => [0, 1].map(|k| start[k] + along[k] * distance),
            Course::Arc {
                centre,
                radius,
                middle,
                half,
            } => {
                let (sin, cos) = (middle + (distance - half) / radius).sin_cos();
                [
                    centre[0] + radius.abs() * cos,
                    centre[1] + radius.abs() * sin,
                ]
            }
        }
    }

    /// From where to where along the line `shape` goes, feet from its start.
    pub(super) fn reach(&self, shape: &[Primitive]) -> Option<[f64; 2]> {
        let [low, high] = shape
            .iter()
            .flat_map(|face| &face.vertices)
            .map(|p| self.along([p[0], p[1]]))
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
                [low.min(at), high.max(at)]
            });
        ((high - low).is_finite() && high - low > SAME_CORNER_FEET).then_some([low, high])
    }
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

/// The location line of each wall, by the wall's index.
pub(super) fn courses(model: &IfcModel) -> HashMap<usize, Course> {
    all(model)
        .filter_map(|line| Some((line.element, Course::of(line.line_feet, line.middle_feet)?)))
        .collect()
}

/// Give the walls' lines how far their saved shapes go along them ([`Course::reach`]), by the
/// wall's index.
pub(super) fn set_reaches(model: &mut IfcModel, reaches: &BTreeMap<usize, [f64; 2]>) {
    for entity in &mut model.entities {
        if let IfcEntity::WallAxes { lines } = entity {
            for line in lines {
                line.reach_feet = reaches.get(&line.element).copied();
            }
        }
    }
}

/// The points of each wall's `Axis` in the wall's own coordinates, feet, by the wall's index: its
/// two ends, and between them the middle of one that's an arc.
pub(super) fn local_points(model: &IfcModel) -> HashMap<usize, Vec<[f64; 3]>> {
    all(model)
        .filter_map(|line| Some((line.element, points(model, line)?)))
        .collect()
}

fn points(model: &IfcModel, line: &WallLine) -> Option<Vec<[f64; 3]>> {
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
    let local = |[x, y]: [f64; 2]| {
        let [x, y, _] = placement.local([x, y, 0.0]);
        [x, y]
    };
    let ends = line.line_feet.map(local);
    let course = Course::of(ends, line.middle_feet.map(local))?;
    let corners: Vec<f64> = body
        .vertices
        .iter()
        .map(|p| course.along([p[0], p[1]]))
        .chain([0.0, course.along(ends[1])])
        .collect();
    let foot = body
        .vertices
        .iter()
        .map(|p| p[2])
        .fold(f64::INFINITY, f64::min);
    let [from, to] = reach.map(|at| {
        corners
            .iter()
            .copied()
            .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
            .filter(|corner| (corner - at).abs() <= SAME_CORNER_FEET)
            .unwrap_or(at)
    });
    let middle = line.middle_feet.map(|_| (from + to) / 2.0);
    let points: Vec<[f64; 3]> = [Some(from), middle, Some(to)]
        .into_iter()
        .flatten()
        .map(|distance| {
            let [x, y] = course.at(distance);
            [x, y, foot]
        })
        .collect();
    points
        .iter()
        .flatten()
        .all(|v| v.is_finite())
        .then_some(points)
}
