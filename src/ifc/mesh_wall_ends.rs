//! Where a wall of one layer stands, from the mesh Revit saved for it (RE-520).
//!
//! rvt-rs draws a wall from its line, its type's thickness, its joins and its
//! record box, and some joins it gets wrong. The mesh Revit saves for the wall
//! is the wall as it last drew it, joins cut, and for a wall of one layer that
//! is the body Revit's export writes. For a wall of several layers it is not:
//! the export cuts each layer at its own place at a corner (RE-71), where the
//! mesh ends flat, so such a wall keeps the body it has.
//!
//! So where the mesh of a one-layer wall drawn as a plain box is one closed
//! piece with upright sides, between the box's own two faces, the wall stands
//! where the mesh does ([`read`]): each end on the mesh's end face, square or
//! slanted, and its base and top at the mesh's. An end moves only where the
//! mesh ends in one whole face, over the wall's full thickness and height. One
//! that is cut away over a part of its height would be drawn too long.
//!
//! On the eight large BIM4LCA models, Snowdon Towers and Autodesk's `rst_basic`
//! and `rme_basic` samples saved by Revit 2023, 2024 and 2026, against Revit's
//! own exports, that moves 208 walls. 193 of them become Revit's within
//! 0.001 ft at five heights, and none ends further from Revit's than before.

use super::IfcModel;
use super::body_geometry::{Placement, Point2};
use super::entities::{IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::export_content::WALL_CENTRELINE_BODY_SOURCE;
use super::mesh_wall_quantities::{Triangle, one_piece_volume, oriented};
use super::saved_meshes::{BODY_ENDS_SOURCE_PROPERTY, SAVED_MESH_BODY_SOURCE};
use crate::element_record_wall_joins::WALL_BODY_JOIN_TRIMMED;
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};

/// How far apart, feet, two points may lie and be one: the bar the scorers hold
/// a body to.
const SAME_FEET: f64 = 1e-3;

/// A face is upright where its normal is this close to level, and level where
/// its normal is within [`LEVEL_COSINE`] of the vertical.
const UPRIGHT_COSINE: f64 = 1e-3;
const LEVEL_COSINE: f64 = 1.0 - 1e-6;

/// The share of an end's area that the mesh's faces on it must cover for the
/// wall to end there over its whole thickness and height.
const WHOLE_FACE: f64 = 1.0 - 1e-3;

/// Where the saved mesh stands a wall, feet, in the wall's own axes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallPrism {
    /// The corners of its plan, anticlockwise, where an end of it is not the
    /// box's.
    plan: Option<Vec<Point2>>,
    /// Its base and its top above the wall's placement.
    heights: [f64; 2],
}

/// A wall drawn as a plain box, and the run of it: along its longer side, from
/// its middle.
struct WallBox {
    placement: Placement,
    along_x: bool,
    half_length: f64,
    half_width: f64,
    height: f64,
}

impl WallBox {
    /// The box of the wall at `index`, or none for one that is not drawn as a
    /// plain box from its line or its record, or whose type is not one layer.
    fn of(model: &IfcModel, index: usize) -> Option<WallBox> {
        let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            extrusion: Some(body),
            solid_shape: None,
            material_layer_set_index: Some(set),
            property_set: Some(own),
            ..
        } = model.entities.get(index)?
        else {
            return None;
        };
        let plain = body.profile_override.is_none()
            && model.material_layer_sets.get(*set)?.layers.len() == 1
            && own.properties.iter().any(|property| {
                property.name == "BodySource"
                    && matches!(&property.value, PropertyValue::Text(source)
                        if source == WALL_BODY_JOIN_TRIMMED
                            || source == WALL_CENTRELINE_BODY_SOURCE)
            });
        let along_x = body.width_feet >= body.depth_feet;
        let (length, width) = if along_x {
            (body.width_feet, body.depth_feet)
        } else {
            (body.depth_feet, body.width_feet)
        };
        let sized = [length, width, body.height_feet]
            .iter()
            .all(|size| size.is_finite() && *size > SAME_FEET);
        (plain && sized).then(|| WallBox {
            placement: Placement::new(*location_feet, *rotation_radians),
            along_x,
            half_length: length / 2.0,
            half_width: width / 2.0,
            height: body.height_feet,
        })
    }

    /// A point of the model along the wall, to its left and above its base.
    fn local(&self, p: [f64; 3]) -> [f64; 3] {
        let [x, y, up] = sub(p, self.placement.origin);
        let (sin, cos) = (self.placement.sin, self.placement.cos);
        let (x, y) = (cos * x + sin * y, cos * y - sin * x);
        if self.along_x {
            [x, y, up]
        } else {
            [y, -x, up]
        }
    }

    /// A plan point, along the wall and to its left, in the element's axes.
    fn plan_point(&self, along: f64, left: f64) -> Point2 {
        if self.along_x {
            (along, left)
        } else {
            (-left, along)
        }
    }
}

/// `value`, or `held` where the two are one.
fn settled(value: f64, held: f64) -> f64 {
    if (value - held).abs() <= SAME_FEET {
        held
    } else {
        value
    }
}

/// Where the saved mesh `primitives` stands the wall at `index` (see the
/// module's documentation), or none where the mesh cannot say, or says what the
/// wall's box has already.
pub(super) fn read(model: &IfcModel, index: usize, primitives: &[Primitive]) -> Option<WallPrism> {
    let wall = WallBox::of(model, index)?;
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        for (a, b, c) in oriented(primitive)? {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let corners = || triangles.iter().flat_map(|&(a, b, c)| [a, b, c]);
    let span = |points: &mut dyn Iterator<Item = f64>| {
        points.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
            (low.min(v), high.max(v))
        })
    };
    let same = |a: f64, b: f64| (a - b).abs() <= SAME_FEET;
    let half = wall.half_width;
    let (right, left) = span(&mut corners().map(|p| p[1]));
    if !same(right, -half) || !same(left, half) {
        return None;
    }
    // Where the two faces start and end along the wall: the ends run straight
    // between them.
    let on_right = span(&mut corners().filter(|p| same(p[1], -half)).map(|p| p[0]));
    let on_left = span(&mut corners().filter(|p| same(p[1], half)).map(|p| p[0]));
    let (low, high) = span(&mut corners().map(|p| p[2]));
    let start = [on_right.0, on_left.0].map(|at| settled(at, -wall.half_length));
    let end = [on_right.1, on_left.1].map(|at| settled(at, wall.half_length));
    let heights = [settled(low, 0.0), settled(high, wall.height)];
    let start_moves = start != [-wall.half_length; 2];
    let end_moves = end != [wall.half_length; 2];
    if !(start_moves || end_moves || heights != [0.0, wall.height]) {
        return None;
    }
    let at =
        |line: [f64; 2], p: [f64; 3]| line[0] + (p[1] + half) / (2.0 * half) * (line[1] - line[0]);
    if corners().any(|p| p[0] < at(start, p) - SAME_FEET || p[0] > at(end, p) + SAME_FEET) {
        return None;
    }
    let mut on_start = 0.0;
    let mut on_end = 0.0;
    for &(a, b, c) in &triangles {
        let normal = cross(sub(b, a), sub(c, a));
        let doubled = dot(normal, normal).sqrt();
        let rise = normal[2].abs();
        if rise > UPRIGHT_COSINE * doubled {
            if rise < LEVEL_COSINE * doubled {
                return None;
            }
            continue;
        }
        let lies = |line: [f64; 2]| [a, b, c].iter().all(|&p| same(p[0], at(line, p)));
        if lies(start) {
            on_start += doubled / 2.0;
        } else if lies(end) {
            on_end += doubled / 2.0;
        }
    }
    let whole = |line: [f64; 2], held: f64| {
        held >= WHOLE_FACE * (line[1] - line[0]).hypot(2.0 * half) * (high - low)
    };
    if (start_moves && !whole(start, on_start)) || (end_moves && !whole(end, on_end)) {
        return None;
    }
    // The closed piece is asked last: it is the test that costs the most.
    one_piece_volume(&triangles)?;
    Some(WallPrism {
        plan: (start_moves || end_moves).then(|| {
            vec![
                wall.plan_point(start[0], -half),
                wall.plan_point(end[0], -half),
                wall.plan_point(end[1], half),
                wall.plan_point(start[1], half),
            ]
        }),
        heights,
    })
}

/// Stand each wall of `found`, an index into the entities and what [`read`]
/// gave for it, where its mesh does, and say so in its record's properties. The
/// wall keeps its placement, which its openings are placed by, and its
/// quantities, which the mesh gives already (RE-388).
pub(super) fn stand(model: &mut IfcModel, found: Vec<(usize, WallPrism)>) {
    for (index, WallPrism { plan, heights }) in found {
        let Some(IfcEntity::BuildingElement {
            extrusion: Some(body),
            solid_shape: solid @ None,
            property_set: Some(own),
            ..
        }) = model.entities.get_mut(index)
        else {
            continue;
        };
        let [base, top] = heights;
        let outline = plan.map(|points| ProfileDef::ArbitraryClosed { points });
        if base == 0.0 {
            body.height_feet = top;
            body.profile_override = outline;
        } else {
            *solid = Some(SolidShape::PlacedExtrusion {
                profile: outline.unwrap_or(ProfileDef::Rectangle {
                    width_feet: body.width_feet,
                    depth_feet: body.depth_feet,
                }),
                origin_feet: [0.0, 0.0, base],
                axis: [0.0, 0.0, 1.0],
                ref_direction: [1.0, 0.0, 0.0],
                depth_feet: top - base,
            });
        }
        own.properties.push(Property {
            name: BODY_ENDS_SOURCE_PROPERTY.into(),
            value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
        });
    }
}
