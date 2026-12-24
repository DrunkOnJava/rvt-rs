//! A wall's `Axis`: the line Revit's IFC export writes beside the wall's body, from which programs
//! lay walls out again (#2367, RE-606).
//!
//! It's the wall's location line, straight or an arc, cut back or gone on with where the wall
//! joins others. How far it goes, the shape that Revit saved for the wall says: that has no layers
//! and ends flat at a corner, right where the line ends. In Revit's own exports that's so also
//! where the wall is written layer by layer and some of its layers go on past the line. The line
//! lies as high as the shape's foot.
//!
//! A wall has no `Axis` where there's no such shape, or where [`Course::reach`] can't tell.

use super::IfcModel;
use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{IfcEntity, WallLine, WallReach};
use crate::native_saved_mesh::Primitive;
use crate::partition_schema_mvp as mvp;
use crate::walker::InstanceField;
use std::collections::{BTreeMap, HashMap};

/// How far apart, feet, two corners may lie and be one. Those of the saved shape are in single
/// precision.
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
        reach: None,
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

    /// How far `p` lies to one side of the line.
    fn across(&self, p: [f64; 2]) -> f64 {
        match *self {
            Course::Straight { start, along } => {
                (p[1] - start[1]) * along[0] - (p[0] - start[0]) * along[1]
            }
            Course::Arc { centre, radius, .. } => {
                (p[0] - centre[0]).hypot(p[1] - centre[1]) - radius.abs()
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

    /// What the `shape` that Revit saved for the wall says of its `Axis`. None where that isn't
    /// clear:
    ///
    /// - More of the line is gap than wall. Of one such wall Revit's export has one part alone, and
    ///   an `Axis` along that.
    /// - An end of it is a point between its two sides, at a corner with a wall that stands at an
    ///   angle. The `Axis` stops short of that point.
    pub(super) fn reach(&self, shape: &[Primitive]) -> Option<WallReach> {
        let corners: Vec<[f64; 3]> = shape
            .iter()
            .flat_map(|face| &face.vertices)
            .map(|p| [self.along([p[0], p[1]]), self.across([p[0], p[1]]), p[2]])
            .collect();
        let along_feet = range(corners.iter().map(|corner| corner[0]))?;
        let sides = range(corners.iter().map(|corner| corner[1]))?;
        let [foot_feet, _] = range(corners.iter().map(|corner| corner[2]))?;
        let pointed = along_feet.iter().any(|end| {
            let last = corners
                .iter()
                .filter(|corner| (corner[0] - end).abs() <= SAME_CORNER_FEET)
                .map(|corner| corner[1]);
            range(last).is_some_and(|[left, right]| {
                right - left <= SAME_CORNER_FEET
                    && left - sides[0] > SAME_CORNER_FEET
                    && sides[1] - right > SAME_CORNER_FEET
            })
        });
        let mut spans: Vec<[f64; 2]> = shape
            .iter()
            .flat_map(|face| {
                face.triangles.iter().filter_map(|triangle| {
                    let corners = triangle
                        .iter()
                        .filter_map(|&corner| face.vertices.get(corner as usize));
                    range(corners.map(|p| self.along([p[0], p[1]])))
                })
            })
            .collect();
        spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (mut reached, mut gaps) = (along_feet[0], 0.0);
        for [from, to] in spans {
            gaps += (from - reached).max(0.0);
            reached = reached.max(to);
        }
        let length = along_feet[1] - along_feet[0];
        let clear = length > SAME_CORNER_FEET && !pointed && gaps <= length / 2.0;
        clear.then_some(WallReach {
            along_feet,
            foot_feet,
        })
    }
}

/// The least and the greatest of `values`.
fn range(values: impl Iterator<Item = f64>) -> Option<[f64; 2]> {
    let [low, high] = values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], value| {
        [low.min(value), high.max(value)]
    });
    (high - low).is_finite().then_some([low, high])
}

/// The one of `corners` that `at`, read in single precision, stands for, or `at` itself.
fn exact(at: f64, corners: impl Iterator<Item = f64>) -> f64 {
    corners
        .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
        .filter(|nearest| (nearest - at).abs() <= SAME_CORNER_FEET)
        .unwrap_or(at)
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

/// Give the walls' lines what their saved shapes say of them ([`Course::reach`]), by the wall's
/// index.
pub(super) fn set_reaches(model: &mut IfcModel, reaches: &BTreeMap<usize, WallReach>) {
    for entity in &mut model.entities {
        if let IfcEntity::WallAxes { lines } = entity {
            for line in lines {
                line.reach = reaches.get(&line.element).copied();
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
    let reach = line.reach?;
    let body = body_mesh(element_body(entity, &model.representation_maps)?)?;
    let placement = Placement::new(*location_feet, *rotation_radians);
    let local = |[x, y]: [f64; 2]| {
        let [x, y, _] = placement.local([x, y, 0.0]);
        [x, y]
    };
    let ends = line.line_feet.map(local);
    let course = Course::of(ends, line.middle_feet.map(local))?;
    let [from, to] = reach.along_feet.map(|at| {
        let drawn = body.vertices.iter().map(|p| course.along([p[0], p[1]]));
        exact(at, drawn.chain([0.0, course.along(ends[1])]))
    });
    let foot = exact(
        reach.foot_feet - placement.origin[2],
        body.vertices.iter().map(|p| p[2]),
    );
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
