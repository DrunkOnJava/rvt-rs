//! The sloping top of a wall of several layers, from the mesh Revit saved for it (RE-585).
//!
//! rvt-rs makes such a wall of its layers, since Revit's export ends each of them at its own
//! place at a corner, where the saved mesh ends flat ([`super::mesh_wall_ends`]). A roof that
//! cuts the wall's top is drawn from its own saved mesh, long after the walls were cut at what
//! covers them (`export_content`'s wall tops), so the wall stood at its full height.
//!
//! The mesh shows the cut. Where it's a prism of the wall's plan under one plane ([`read`]),
//! that plane is the roof's underside, and every layer of Revit's body ends on it. So the body
//! made of the layers is cut along it ([`cut`]) and keeps its plan. On the BIM4LCA housing, whose
//! roofs slope 1 in 7, eight walls stood up to 27 ft too high.
//!
//! A mesh with another step, hole or slope anywhere says more than one plane does, and such a
//! wall keeps its body.

use super::IfcModel;
use super::body_geometry::{Placement, Ring, between_surfaces_mesh, extrusion_rings};
use super::entities::{BrepTriangle, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::export_content::WALL_LAYER_JOIN_BODY_SOURCE;
use super::mesh_wall_quantities::{Triangle, one_piece_volume, oriented};
use super::saved_meshes::SAVED_MESH_BODY_SOURCE;
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};

/// How far apart, feet, two points may lie and be one: the bar the scorers hold a body to.
const SAME_FEET: f64 = 1e-3;

/// How far below the drawn top the mesh's must lie for the wall to be cut, feet. On the walls
/// measured that are Revit's already the two are within 0.003 ft of each other.
const LOWER_FEET: f64 = 0.01;

/// A face looks up where its unit normal's vertical part is over this.
const LOOKS_UP: f64 = 1e-3;

/// The record property that says where a body's height comes from.
const HEIGHT_SOURCE: &str = "BodyHeightSource";

/// A plane over the plan, `z = a·x + b·y + c` in the model's frame, feet.
pub(super) type TopPlane = [f64; 3];

/// The wall's stretches, lowest first: the outline of each in the wall's own frame, and the
/// heights above its base that it runs between. `None` for a wall not made of its layers.
fn stretches(entity: &IfcEntity) -> Option<Vec<(Ring, f64, f64)>> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape,
        property_set: Some(own),
        ..
    } = entity
    else {
        return None;
    };
    let of_layers = own.properties.iter().any(|property| {
        property.name == "BodySource"
            && matches!(&property.value, PropertyValue::Text(source) if source == WALL_LAYER_JOIN_BODY_SOURCE)
    });
    if !of_layers {
        return None;
    }
    let plain = |(outer, holes): (Ring, Vec<Ring>)| holes.is_empty().then_some(outer);
    match solid_shape {
        None => Some(vec![(
            extrusion_rings(body).and_then(plain)?,
            0.0,
            body.height_feet,
        )]),
        Some(SolidShape::Compound(pieces)) => pieces
            .iter()
            .map(|piece| match piece {
                SolidShape::ExtrudedArea(part) => Some((
                    extrusion_rings(part).and_then(plain)?,
                    0.0,
                    part.height_feet,
                )),
                SolidShape::PlacedExtrusion {
                    profile: ProfileDef::ArbitraryClosed { points },
                    origin_feet: [x, y, from],
                    axis,
                    ref_direction,
                    depth_feet,
                } if *x == 0.0
                    && *y == 0.0
                    && *axis == [0.0, 0.0, 1.0]
                    && *ref_direction == [1.0, 0.0, 0.0] =>
                {
                    Some((points.clone(), *from, from + depth_feet))
                }
                _ => None,
            })
            .collect(),
        Some(_) => None,
    }
}

/// The plane that cuts the top of the layered wall at `index`, where its saved mesh
/// `primitives` is a prism of the wall's plan from its drawn base up to one plane, and stands
/// lower than the drawn body.
pub(super) fn read(model: &IfcModel, index: usize, primitives: &[Primitive]) -> Option<TopPlane> {
    let entity = model.entities.get(index)?;
    let IfcEntity::BuildingElement {
        location_feet: Some([_, _, base]),
        ..
    } = entity
    else {
        return None;
    };
    let height = stretches(entity)?
        .iter()
        .fold(0.0, |top, (_, _, to)| f64::max(top, *to));
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        triangles.extend(oriented(primitive)?);
    }
    let corners = || triangles.iter().flat_map(|&(a, b, c)| [a, b, c]);
    let (low, high) = corners().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), p| {
        (low.min(p[2]), high.max(p[2]))
    });
    if (low - base).abs() > SAME_FEET || high > base + height - LOWER_FEET {
        return None;
    }
    let (_, normal, on) = triangles
        .iter()
        .filter_map(|&(a, b, c)| {
            let normal = cross(sub(b, a), sub(c, a));
            let doubled = dot(normal, normal).sqrt();
            (normal[2] > LOOKS_UP * doubled).then(|| (doubled, normal.map(|v| v / doubled), a))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    let on_plane = |p: [f64; 3]| dot(normal, sub(p, on)).abs() <= SAME_FEET;
    if !corners().all(|p| (p[2] - low).abs() <= SAME_FEET || on_plane(p)) {
        return None;
    }
    // Asked last: it costs the most.
    one_piece_volume(&triangles)?;
    Some([
        -normal[0] / normal[2],
        -normal[1] / normal[2],
        dot(normal, on) / normal[2],
    ])
}

/// `entity`, a wall made of its layers, below `plane`: one solid for each stretch of its height
/// that stands under it. `None` where the plane runs at or below a stretch's base over a part of
/// it, or leaves a part of its top level.
fn below(entity: &IfcEntity, plane: TopPlane) -> Option<SolidShape> {
    let IfcEntity::BuildingElement {
        location_feet: Some(location),
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let placement = Placement::new(Some(*location), *rotation_radians);
    let rises_to = |(x, y): (f64, f64)| {
        let [x, y, _] = placement.apply([x, y, 0.0]);
        plane[0] * x + plane[1] * y + plane[2] - location[2]
    };
    let mut solids = Vec::new();
    for (outline, from, to) in stretches(entity)? {
        let (least, most) = outline
            .iter()
            .map(|&point| rises_to(point))
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), at| {
                (least.min(at), most.max(at))
            });
        if from > 0.0 && most <= from + SAME_FEET {
            continue;
        }
        let whole = least >= to - SAME_FEET;
        if least <= from + SAME_FEET || !(whole || most <= to + SAME_FEET) {
            return None;
        }
        let top = |point| if whole { to } else { rises_to(point) };
        let mesh = between_surfaces_mesh(&outline, &[], |_| from, top)?;
        solids.push(SolidShape::FacetedBrep {
            vertices_feet: mesh.vertices,
            triangles: mesh
                .triangles
                .into_iter()
                .map(|[a, b, c]| BrepTriangle(a, b, c))
                .collect(),
        });
    }
    match solids.len() {
        0 => None,
        1 => solids.pop(),
        _ => Some(SolidShape::Compound(solids)),
    }
}

/// Cut each wall of `found`, an index into the entities and what [`read`] gave for it, along its
/// plane, and say so in its record's properties.
pub(super) fn cut(model: &mut IfcModel, found: &[(usize, TopPlane)]) {
    for &(index, plane) in found {
        let Some(entity) = model.entities.get_mut(index) else {
            continue;
        };
        let Some(solid) = below(entity, plane) else {
            continue;
        };
        if let IfcEntity::BuildingElement {
            solid_shape,
            property_set: Some(own),
            ..
        } = entity
        {
            *solid_shape = Some(solid);
            own.properties
                .retain(|property| property.name != HEIGHT_SOURCE);
            own.properties.push(Property {
                name: HEIGHT_SOURCE.into(),
                value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
            });
        }
    }
}
