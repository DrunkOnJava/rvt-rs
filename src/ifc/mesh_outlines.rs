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
use crate::vector_math::{cross, dot, sub};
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
    /// Its areas, where its faces tell ([`areas`]).
    areas: Option<Areas>,
    /// How thick it is, feet, where it's level and its sides are upright.
    thickness: Option<f64>,
    /// Its extent along each of the element's axes, feet.
    extent: [[f64; 2]; 3],
    /// Whether all its faces are. A curved one is chords in the mesh, so an area or a volume
    /// that's measured on it isn't Revit's.
    flat: bool,
}

impl SavedShape {
    /// Its `GrossArea`, where none of its faces is chords.
    fn exact_area(&self) -> Option<f64> {
        let areas = self.areas.as_ref().filter(|_| self.flat)?;
        Some(areas.gross)
    }

    /// Its `GrossVolume`, that area through its thickness.
    fn gross_volume(&self) -> Option<f64> {
        Some(self.exact_area()? * self.thickness?)
    }

    /// Give the slab quantities `set` its volume, where they have none: the shape of a floor with
    /// a slit in it isn't closed, so its body gave none.
    fn add_volume(&self, set: &mut PropertySet) {
        if self.flat && set.properties.iter().all(|p| p.name != "NetVolume") {
            set.properties.push(Property {
                name: "NetVolume".into(),
                value: PropertyValue::VolumeCubicFeet(self.volume),
            });
        }
    }
}

const SLAB_QUANTITIES: &str = "Qto_SlabBaseQuantities";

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
    let areas = areas(&vertices, &triangles);
    let extent = [0, 1, 2].map(|axis: usize| span(vertices.iter().map(|v| v[axis])));
    let [bottom, top] = extent[2];
    let level = vertices
        .iter()
        .all(|v| (v[2] - bottom).abs() <= LEVEL_FEET || (v[2] - top).abs() <= LEVEL_FEET);
    let thickness = top - bottom;
    let upright = areas
        .as_ref()
        .is_some_and(|areas| (areas.net * thickness - volume).abs() <= UPRIGHT * volume);
    Some(SavedShape {
        volume,
        areas,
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

/// What a floor's faces say of its area, square feet.
struct Areas {
    /// Revit's `GrossArea`: its outline's, with every hole counted in (RE-611).
    gross: f64,
    /// The area of its top along its slopes, without the holes.
    net: f64,
}

/// The areas of a floor of these faces (RE-609 §3, RE-611).
///
/// Where its top and its bottom are one plane each and parallel, Revit writes the floor as one
/// extrusion, and its `GrossArea` is the outline of its profile: the top's as seen from above,
/// sloping or not. Where the bottom is level and the top isn't, as on a deck with tapered
/// insulation, there's no such extrusion, and it's the area of the top along its slopes. None for
/// any other body, as no export here shows what Revit gives one with a leaning side, a step or a
/// second solid under it.
fn areas(vertices: &[[f64; 3]], triangles: &[BrepTriangle]) -> Option<Areas> {
    /// The faces of a top or a bottom.
    #[derive(Default)]
    struct Side {
        from_above: f64,
        along: f64,
        /// Twice the area of the largest triangle, a corner of it and the way it looks.
        largest: Option<(f64, [f64; 3], [f64; 3])>,
        faces: Vec<[[f64; 3]; 3]>,
    }
    impl Side {
        fn is_one_plane(&self) -> bool {
            self.largest.is_some_and(|(_, on, looks)| {
                let off = |corner: &[f64; 3]| dot(looks, sub(*corner, on)).abs();
                let mut corners = self.faces.iter().flatten();
                corners.all(|corner| off(corner) <= ONE_PLANE_FEET)
            })
        }
    }
    let (mut top, mut bottom, mut leaning) = (Side::default(), Side::default(), 0.0);
    for BrepTriangle(a, b, c) in triangles {
        let at = |index: &u32| vertices.get(*index as usize).copied();
        let corners = [at(a)?, at(b)?, at(c)?];
        let normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let twice = dot(normal, normal).sqrt();
        let looks = normal.map(|component| component / twice);
        let side = match looks[2] {
            z if z >= 0.5 => &mut top,
            z if z <= -0.5 => &mut bottom,
            _ => {
                leaning += normal[2].abs() / 2.0;
                continue;
            }
        };
        side.from_above += normal[2] / 2.0;
        side.along += twice / 2.0;
        side.faces.push(corners);
        if side.largest.is_none_or(|(most, ..)| twice > most) {
            side.largest = Some((twice, corners[0], looks));
        }
    }
    let (_, _, up) = top.largest?;
    let (_, _, down) = bottom.largest?;
    if leaning > LEANING * top.from_above || !bottom.is_one_plane() {
        return None;
    }
    let [low, high] = span(bottom.faces.iter().flatten().map(|corner| corner[2]));
    let apart = sub(up, down.map(|component| -component));
    let gross = if top.is_one_plane() && dot(apart, apart).sqrt() <= PARALLEL {
        top.from_above + holes(&top.faces)?
    } else if high - low <= LEVEL_FEET {
        top.along
    } else {
        return None;
    };
    Some(Areas {
        gross,
        net: top.along,
    })
}

/// The area, square feet, that the holes of a flat face take from its outline, as seen from
/// above. `face` is its triangles, all wound the same way. None where the edges that only one of
/// them has don't close into loops, or where two of those loops meet at a corner.
pub(super) fn holes(face: &[[[f64; 3]; 3]]) -> Option<f64> {
    type Corner = [i64; 2];
    let key =
        |p: [f64; 3]| -> Corner { [p[0], p[1]].map(|c| (c / SAME_CORNER_FEET).round() as i64) };
    // Each open edge, with twice the area between it and the origin.
    let mut open: BTreeMap<(Corner, Corner), f64> = BTreeMap::new();
    for corners in face {
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            let (from, to) = (key(a), key(b));
            let swept = a[0] * b[1] - a[1] * b[0];
            if from != to
                && open.remove(&(to, from)).is_none()
                && open.insert((from, to), swept).is_some()
            {
                return None;
            }
        }
    }
    let mut next: BTreeMap<Corner, (Corner, f64)> = BTreeMap::new();
    for ((from, to), swept) in open {
        if next.insert(from, (to, swept)).is_some() {
            return None;
        }
    }
    let mut loops = Vec::new();
    while let Some(start) = next.keys().next().copied() {
        let (mut at, mut twice) = (start, 0.0);
        loop {
            let (to, swept) = next.remove(&at)?;
            twice += swept;
            at = to;
            if at == start {
                break;
            }
        }
        loops.push(twice / 2.0);
    }
    // An outline goes one way round and a hole the other.
    let whole: f64 = loops.iter().sum();
    let taken = loops.iter().filter(|area| *area * whole < 0.0);
    Some(taken.map(|area| area.abs()).sum())
}

/// Corners this close, feet, are one.
const SAME_CORNER_FEET: f64 = 1e-6;

/// How far, feet, the corners of one plane may lie off it.
const ONE_PLANE_FEET: f64 = 0.01;

/// How far apart the ways that two parallel planes look may be, as the length of the difference
/// of two unit vectors.
const PARALLEL: f64 = 1e-3;

/// How much of the top's area the sides may have as seen from above and be upright.
const LEANING: f64 = 1e-6;

/// Give each floor and ceiling of `found`, an index into the entities and its saved shape, the
/// quantities of that shape where it has those of its outline. One whose body stayed the outline
/// after all keeps them.
///
/// Revit's `NetVolume` is the shape's volume, and [`areas`] says what its `GrossArea` is. A level
/// one's `Depth` is its thickness and its `GrossVolume` the two multiplied. A sloping one has
/// neither from its outline here.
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
            SLAB_QUANTITIES | "Qto_CoveringBaseQuantities"
        ) {
            continue;
        }
        set.properties.retain_mut(|property| {
            let value = match property.name.as_str() {
                "GrossArea" => shape.exact_area().map(PropertyValue::AreaSquareFeet),
                "NetVolume" => shape
                    .flat
                    .then_some(PropertyValue::VolumeCubicFeet(shape.volume)),
                "Depth" => shape.thickness.map(PropertyValue::PositiveLengthFeet),
                "GrossVolume" => shape.gross_volume().map(PropertyValue::VolumeCubicFeet),
                "Perimeter" => None,
                _ => return true,
            };
            value.map(|value| property.value = value).is_some()
        });
        if set.name == SLAB_QUANTITIES {
            shape.add_volume(set);
        }
    }
}

/// Give each floor of `found`, an index into the entities and its saved shape, that shape's
/// area and volume, and its `GrossVolume` where it has a `Depth`: it's level and of one layer
/// then. They're floors whose sketch isn't read, which have no area yet.
pub(super) fn add_areas(model: &mut IfcModel, found: &[(usize, SavedShape)]) {
    let mut found: BTreeMap<usize, &SavedShape> = found
        .iter()
        .filter(|(_, shape)| shape.flat)
        .map(|(index, shape)| (*index, shape))
        .collect();
    for entity in &mut model.entities {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if set.name == SLAB_QUANTITIES {
                if let Some(shape) = found.remove(element) {
                    add_area(set, shape);
                }
            }
        }
    }
    for (element, shape) in found {
        let mut set = PropertySet {
            name: SLAB_QUANTITIES.into(),
            properties: Vec::new(),
        };
        add_area(&mut set, shape);
        model
            .entities
            .push(IfcEntity::ElementPropertySet { element, set });
    }
}

fn add_area(set: &mut PropertySet, shape: &SavedShape) {
    if let Some(area) = shape.exact_area() {
        let gross = Property {
            name: "GrossArea".into(),
            value: PropertyValue::AreaSquareFeet(area),
        };
        set.properties.insert(0, gross);
        let depth = set.properties.iter().position(|p| p.name == "Depth");
        if let Some((depth, volume)) = depth.zip(shape.gross_volume()) {
            let gross = Property {
                name: "GrossVolume".into(),
                value: PropertyValue::VolumeCubicFeet(volume),
            };
            set.properties.insert(depth + 1, gross);
        }
    }
    shape.add_volume(set);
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
