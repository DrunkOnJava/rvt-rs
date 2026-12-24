//! The ends of a curved wall of one layer, from the mesh Revit saved for it (RE-587).
//!
//! rvt-rs draws a curved wall as the ring sector of its location arc, so it ends on a radius
//! (RE-75). Where it meets another wall Revit cuts it along that one's face, and each of its
//! two faces ends at a place of its own. The saved mesh has all four: where it's a prism of
//! the same two arcs from the wall's base to its top ([`read`]), the ring sector gets its
//! ends ([`stand`]) and keeps its form, which Revit's export writes as well.
//!
//! On Snowdon Towers 17 of the 24 curved walls end up to 0.66 ft from the radius. Their
//! layers are one thin board or a slab's edge.

use super::IfcModel;
use super::body_geometry::{Placement, Point2, signed_area};
use super::entities::{IfcEntity, ProfileDef, Property, PropertyValue};
use super::export_content::{WALL_ARC_BODY_SOURCE, WALL_ARC_TOLERANCE_FEET};
use super::mesh_wall_quantities::{Triangle, oriented};
use super::saved_meshes::{BODY_ENDS_SOURCE_PROPERTY, SAVED_MESH_BODY_SOURCE};
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};

/// How far apart, feet, two points may lie and be one: the bar the scorers hold a body to.
const SAME_FEET: f64 = 1e-3;

/// The share by which the mesh's top and its base may each differ from the plan between the
/// new ends. On the walls measured they differ by 0.0054 at most: the mesh's arcs have chords
/// of their own.
const SAME_PLAN: f64 = 0.01;

/// The widest half of a wall's arc, radians, whose ends are still told apart by their side.
const WIDEST_HALF: f64 = 2.8;

/// The most chords one arc is drawn with, as for the wall's own.
const MOST_CHORDS: f64 = 8192.0;

/// The two arcs of a curved wall in its own axes.
struct Ring {
    centre: Point2,
    inner: f64,
    outer: f64,
    /// The direction of the middle of the arcs, radians.
    middle: f64,
}

/// Where one face of a curved wall starts and ends, radians from the middle of its arc.
type Ends = [f64; 2];

impl Ring {
    /// The ring whose sector `outline` is: a run of points on the outer arc and as many back
    /// along the inner one. With it, the ends of both, the inner first.
    fn of(outline: &[Point2]) -> Option<(Ring, [Ends; 2])> {
        let half = outline.len() / 2;
        if half < 3 || !outline.len().is_multiple_of(2) {
            return None;
        }
        let (outer, inner) = outline.split_at(half);
        let centre = circle_centre(outer[0], outer[half / 2], outer[half - 1])?;
        let radius = |p: &Point2| (p.0 - centre.0).hypot(p.1 - centre.1);
        let middle = outer[half / 2];
        let ring = Ring {
            centre,
            inner: radius(&inner[0]),
            outer: radius(&outer[0]),
            middle: (middle.1 - centre.1).atan2(middle.0 - centre.0),
        };
        let on = |points: &[Point2], held: f64| {
            points.iter().all(|p| (radius(p) - held).abs() <= SAME_FEET)
        };
        let ends = [inner, outer].map(|points| {
            points
                .iter()
                .map(|p| ring.turn(*p))
                .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], at| {
                    [low.min(at), high.max(at)]
                })
        });
        let narrow = ends.iter().flatten().all(|at| at.abs() <= WIDEST_HALF);
        (on(outer, ring.outer)
            && on(inner, ring.inner)
            && ring.outer - ring.inner > SAME_FEET
            && narrow)
            .then_some((ring, ends))
    }

    /// The direction of `p` from the centre, radians from the middle of the arcs.
    fn turn(&self, p: Point2) -> f64 {
        let at = (p.1 - self.centre.1).atan2(p.0 - self.centre.0) - self.middle;
        at.sin().atan2(at.cos())
    }

    /// The sector's plan between `ends`, the inner arc's and the outer's: the outer arc and
    /// back along the inner one, each in chords.
    fn outline(&self, [inner, outer]: [Ends; 2]) -> Option<Vec<Point2>> {
        let mut points = arc(self, self.outer, outer)?;
        points.extend(arc(self, self.inner, [inner[1], inner[0]])?);
        Some(points)
    }
}

/// The points of an arc of `ring` from one of `ends` to the other, in chords that stray no
/// further than a curved wall's do.
fn arc(ring: &Ring, radius: f64, [from, to]: Ends) -> Option<Vec<Point2>> {
    let step = 2.0
        * (1.0 - WALL_ARC_TOLERANCE_FEET / radius)
            .clamp(-1.0, 1.0)
            .acos();
    let chords = ((to - from).abs() / step).ceil();
    if !(chords.is_finite() && chords <= MOST_CHORDS) {
        return None;
    }
    let chords = chords.max(2.0);
    Some(
        (0..=chords as usize)
            .map(|i| {
                let at = ring.middle + from + (to - from) * i as f64 / chords;
                let (sin, cos) = at.sin_cos();
                (ring.centre.0 + radius * cos, ring.centre.1 + radius * sin)
            })
            .collect(),
    )
}

/// The centre of the circle through three points, or none where they lie on a line.
fn circle_centre(a: Point2, b: Point2, c: Point2) -> Option<Point2> {
    let (bx, by) = (b.0 - a.0, b.1 - a.1);
    let (cx, cy) = (c.0 - a.0, c.1 - a.1);
    let doubled = 2.0 * (bx * cy - by * cx);
    let (bb, cc) = (bx * bx + by * by, cx * cx + cy * cy);
    let centre = (
        a.0 + (cy * bb - by * cc) / doubled,
        a.1 + (bx * cc - cx * bb) / doubled,
    );
    (centre.0.is_finite() && centre.1.is_finite()).then_some(centre)
}

/// The plan of the curved wall at `index` between the ends its saved mesh `primitives` gives
/// it. None where the mesh ends where the wall is drawn, and where it isn't a prism of the
/// wall's two arcs from its base to its top: another wall has cut it, or it has an opening.
pub(super) fn read(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
) -> Option<Vec<Point2>> {
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        extrusion: Some(body),
        solid_shape: None,
        property_set: Some(own),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    let curved = own.properties.iter().any(|property| {
        property.name == "BodySource"
            && matches!(&property.value, PropertyValue::Text(source) if source == WALL_ARC_BODY_SOURCE)
    });
    let (true, Some(ProfileDef::ArbitraryClosed { points })) = (curved, &body.profile_override)
    else {
        return None;
    };
    let (ring, drawn) = Ring::of(points)?;
    let placement = Placement::new(*location_feet, *rotation_radians);
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        triangles.extend(oriented(primitive)?);
    }
    let mut ends = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for p in triangles.iter().flat_map(|&(a, b, c)| [a, b, c]) {
        let [x, y, up] = placement.local(p);
        let radius = (x - ring.centre.0).hypot(y - ring.centre.1);
        let side = [ring.inner, ring.outer]
            .iter()
            .position(|held| (radius - held).abs() <= SAME_FEET)?;
        if up < -SAME_FEET || up > body.height_feet + SAME_FEET {
            return None;
        }
        let at = ring.turn((x, y));
        ends[side] = [ends[side][0].min(at), ends[side][1].max(at)];
    }
    if ends
        .iter()
        .flatten()
        .any(|at| !at.is_finite() || at.abs() > WIDEST_HALF)
    {
        return None;
    }
    let radii = [ring.inner, ring.outer];
    let moved = (0..2).any(|side| {
        (0..2).any(|end| (ends[side][end] - drawn[side][end]).abs() * radii[side] > SAME_FEET)
    });
    if !moved {
        return None;
    }
    let outline = ring.outline(ends)?;
    let plan = signed_area(&outline).abs();
    let level = |height: f64| -> f64 {
        triangles
            .iter()
            .filter(|(a, b, c)| {
                [a, b, c]
                    .iter()
                    .all(|p| (placement.local(**p)[2] - height).abs() <= SAME_FEET)
            })
            .map(|&(a, b, c)| {
                let normal = cross(sub(b, a), sub(c, a));
                dot(normal, normal).sqrt() / 2.0
            })
            .sum()
    };
    [0.0, body.height_feet]
        .iter()
        .all(|&height| (level(height) - plan).abs() <= SAME_PLAN * plan)
        .then_some(outline)
}

/// Give each wall of `found`, an index into the entities and what [`read`] gave for it, that
/// plan, and say so in its record's properties.
pub(super) fn stand(model: &mut IfcModel, found: Vec<(usize, Vec<Point2>)>) {
    for (index, points) in found {
        if let Some(IfcEntity::BuildingElement {
            extrusion: Some(body),
            property_set: Some(own),
            ..
        }) = model.entities.get_mut(index)
        {
            body.profile_override = Some(ProfileDef::ArbitraryClosed { points });
            own.properties.push(Property {
                name: BODY_ENDS_SOURCE_PROPERTY.into(),
                value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
            });
        }
    }
}
