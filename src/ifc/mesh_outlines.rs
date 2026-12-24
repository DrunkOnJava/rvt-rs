//! Whether the shape that Revit saved for a floor or a ceiling is what its sketch gives (RE-609).
//!
//! rvt-rs draws a floor or a ceiling as the outline of its sketch, pushed through the height of
//! its record's box. That's its body while it is level, ends at its sketch and has no cut that
//! the sketch doesn't show. A floor that slopes fills its whole box that way, eight times its own
//! volume on one deck, and a structural floor can go on past its sketch. Revit saves a shape for
//! each of them, for its 3D views, which has the slope, the edges and every cut. Where that
//! shape is closed and isn't what the sketch gives, it's the body, and the quantities are its own.
//!
//! A floor whose sketch isn't read, as on files from before Revit 2024, is drawn as that shape
//! anyway, and has its area from it.

use super::IfcModel;
use super::body_geometry::{Ring, extrusion_rings, signed_area};
use super::entities::{
    BrepTriangle, CurveSegment, IfcEntity, IndexedCurve, ProfileDef, Property, PropertySet,
    PropertyValue,
};
use super::mesh_volume::{all_faces_flat, bounded_open_mesh_volume, solids_volume};
use super::saved_meshes::local_mesh;
use crate::native_saved_mesh::Primitive;
use std::collections::BTreeMap;

/// How far apart, feet, a side of the saved shape and one of the drawn body may lie and be the
/// same, and how much of its volume a body may differ by: the bars the scorers hold a body to.
const SAME: Tolerance = Tolerance {
    plan_feet: 1e-3,
    volume: 1e-3,
};

/// The same for an outline with an arc in it, which Revit's mesh and [`extrusion_rings`] cut
/// into chords of their own. A full circle in 24 chords lacks 1.1% of its area, and one in 16
/// 2.6%.
const SAME_WITH_ARCS: Tolerance = Tolerance {
    plan_feet: 0.1,
    volume: 0.03,
};

struct Tolerance {
    plan_feet: f64,
    volume: f64,
}

/// The shape that Revit saved for a floor or a ceiling, measured.
pub(super) struct SavedShape {
    /// Cubic feet.
    volume: f64,
    /// The area of its top as seen from above, square feet.
    plan_area: f64,
    /// How thick it is, feet, where it's level and its sides are upright.
    thickness: Option<f64>,
    /// Its extent along each of the element's axes, feet.
    extent: [[f64; 2]; 3],
    /// Whether all its faces are. A curved one is chords in the mesh, so an area or a volume
    /// that's measured on it isn't Revit's.
    flat: bool,
}

/// The saved mesh `primitives` of the floor or ceiling `entity`, measured. None where the mesh
/// isn't closed, or open by more than slits without an area.
pub(super) fn saved_shape(entity: &IfcEntity, primitives: &[Primitive]) -> Option<SavedShape> {
    let IfcEntity::BuildingElement {
        location_feet: Some(origin),
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let (vertices, triangles) = local_mesh(primitives, *origin, *rotation_radians);
    let volume = solids_volume(&vertices, &triangles)
        .or_else(|| bounded_open_mesh_volume(&vertices, &triangles))?;
    let plan_area = area_from_above(&vertices, &triangles)?;
    let extent = [0, 1, 2].map(|axis: usize| span(vertices.iter().map(|v| v[axis])));
    let [bottom, top] = extent[2];
    let level = vertices
        .iter()
        .all(|v| (v[2] - bottom).abs() <= LEVEL_FEET || (v[2] - top).abs() <= LEVEL_FEET);
    let thickness = top - bottom;
    let upright = (plan_area * thickness - volume).abs() <= UPRIGHT * volume;
    Some(SavedShape {
        volume,
        plan_area,
        thickness: (level && upright).then_some(thickness),
        extent,
        flat: all_faces_flat(primitives),
    })
}

/// The shape of [`saved_shape`] where it's another body than the outline that `entity` is drawn
/// as.
pub(super) fn another_shape(entity: &IfcEntity, primitives: &[Primitive]) -> Option<SavedShape> {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape: None,
        ..
    } = entity
    else {
        return None;
    };
    let (outer, voids) = extrusion_rings(body)?;
    let shape = saved_shape(entity, primitives)?;
    let volume = shape.volume;
    let same = if body.profile_override.as_ref().is_some_and(has_arc) {
        SAME_WITH_ARCS
    } else {
        SAME
    };
    let area = |ring: &Ring| signed_area(ring).abs();
    let drawn = (area(&outer) - voids.iter().map(area).sum::<f64>()) * body.height_feet;
    let [x, y, z] = shape.extent;
    let other = !drawn.is_finite()
        || (volume - drawn).abs() > same.volume * drawn
        || apart(x, span(outer.iter().map(|p| p.0)), same.plan_feet)
        || apart(y, span(outer.iter().map(|p| p.1)), same.plan_feet)
        || apart(z, [0.0, body.height_feet], SAME.plan_feet);
    other.then_some(shape)
}

/// How far, feet, a corner of a level face may lie from its height: a mesh's corners are saved
/// in single precision.
const LEVEL_FEET: f64 = 1e-4;

/// How much of its volume a level body may differ by from its area times its thickness and
/// have upright sides.
const UPRIGHT: f64 = 1e-5;

/// The area, square feet, of those of `triangles` that look up, as seen from above.
fn area_from_above(vertices: &[[f64; 3]], triangles: &[BrepTriangle]) -> Option<f64> {
    let mut twice = 0.0;
    for BrepTriangle(a, b, c) in triangles {
        let at = |index: &u32| vertices.get(*index as usize);
        let (a, b, c) = (at(a)?, at(b)?, at(c)?);
        let up = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        twice += up.max(0.0);
    }
    Some(twice / 2.0)
}

/// Give each floor and ceiling of `found`, an index into the entities and its saved shape, the
/// quantities of that shape where it has those of its outline. One whose body stayed the outline
/// after all keeps them.
///
/// Revit's `NetVolume` is the shape's volume and its `GrossArea` the area of its top as seen from
/// above, sloping or level. A level one's `Depth` is its thickness and its `GrossVolume` the two
/// multiplied. A sloping one has neither from its outline here.
pub(super) fn take_quantities(model: &mut IfcModel, found: &BTreeMap<usize, SavedShape>) {
    let mut found: BTreeMap<usize, &SavedShape> =
        found.iter().map(|(&index, shape)| (index, shape)).collect();
    found.retain(|&index, _| {
        matches!(
            model.entities.get(index),
            Some(IfcEntity::BuildingElement {
                solid_shape: Some(_),
                ..
            })
        )
    });
    if found.is_empty() {
        return;
    }
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        let Some(shape) = found.get(element) else {
            continue;
        };
        if !matches!(
            set.name.as_str(),
            "Qto_SlabBaseQuantities" | "Qto_CoveringBaseQuantities"
        ) {
            continue;
        }
        set.properties.retain_mut(|property| {
            let volume = shape
                .flat
                .then_some(PropertyValue::VolumeCubicFeet(shape.volume));
            let value = match property.name.as_str() {
                "GrossArea" => shape
                    .flat
                    .then_some(PropertyValue::AreaSquareFeet(shape.plan_area)),
                "NetVolume" => volume,
                "Depth" => shape.thickness.map(PropertyValue::PositiveLengthFeet),
                "GrossVolume" => volume.filter(|_| shape.thickness.is_some()),
                "Perimeter" => None,
                _ => return true,
            };
            value.map(|value| property.value = value).is_some()
        });
    }
}

/// Give each floor of `found`, an index into the entities and its saved shape, that shape's
/// area, and its volume as the `GrossVolume` where it has a `Depth`: the floor is level and of
/// one layer then. They're floors whose sketch isn't read, which have neither yet.
pub(super) fn add_areas(model: &mut IfcModel, found: &[(usize, SavedShape)]) {
    const SET: &str = "Qto_SlabBaseQuantities";
    let mut found: BTreeMap<usize, &SavedShape> = found
        .iter()
        .filter(|(_, shape)| shape.flat)
        .map(|(index, shape)| (*index, shape))
        .collect();
    let area = |shape: &SavedShape| Property {
        name: "GrossArea".into(),
        value: PropertyValue::AreaSquareFeet(shape.plan_area),
    };
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if set.name != SET {
            continue;
        }
        let Some(shape) = found.remove(element) else {
            continue;
        };
        set.properties.insert(0, area(shape));
        let depth = set.properties.iter().position(|p| p.name == "Depth");
        if let Some(depth) = depth.filter(|_| shape.thickness.is_some()) {
            set.properties.insert(
                depth + 1,
                Property {
                    name: "GrossVolume".into(),
                    value: PropertyValue::VolumeCubicFeet(shape.volume),
                },
            );
        }
    }
    let new = found
        .into_iter()
        .map(|(element, shape)| IfcEntity::ElementPropertySet {
            element,
            set: PropertySet {
                name: SET.into(),
                properties: vec![area(shape)],
            },
        });
    model.entities.extend(new);
}

/// The least and the greatest of `values`.
fn span(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], v| {
        [low.min(v), high.max(v)]
    })
}

fn apart(a: [f64; 2], b: [f64; 2], feet: f64) -> bool {
    (a[0] - b[0]).abs() > feet || (a[1] - b[1]).abs() > feet
}

fn has_arc(profile: &ProfileDef) -> bool {
    let arcs = |segments: &[CurveSegment]| {
        segments
            .iter()
            .any(|segment| matches!(segment, CurveSegment::Arc(_)))
    };
    match profile {
        ProfileDef::Circle { .. } => true,
        ProfileDef::IndexedPolyCurve { segments, .. } => arcs(segments),
        ProfileDef::IndexedPolyCurveWithVoids { outer, voids } => {
            let any = |curve: &IndexedCurve| arcs(&curve.segments);
            any(outer) || voids.iter().any(any)
        }
        _ => false,
    }
}
