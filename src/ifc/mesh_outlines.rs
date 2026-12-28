//! Whether the shape that Revit saved for a floor or a ceiling is what its sketch gives (RE-609).
//!
//! rvt-rs draws a floor or a ceiling as the outline of its sketch, pushed through the height of
//! its record's box. That's its body while it is level, ends at its sketch and has no cut that
//! the sketch doesn't show. A floor that slopes fills its whole box that way, eight times its own
//! volume on one deck, and a structural floor can go on past its sketch. Revit saves a shape for
//! each of them, for its 3D views, which has the slope, the edges and every cut. Where that
//! shape is closed and isn't what the sketch gives, it's the body, and the quantities are its own.
//! One that's a level slab with upright sides is drawn from its outline, with its layers, and any
//! other as the mesh that Revit saved.
//!
//! A floor whose sketch isn't read, as on files from before Revit 2024, is drawn as that shape
//! anyway, and has its area from it.
//!
//! A shape can have gaps too wide to measure it, as that of a ramp which winds up. Where it isn't
//! level it still says that the outline's area and volume aren't the floor's, and where its top
//! slopes it's the body.

use super::IfcModel;
use super::body_geometry::{Ring, extrusion_rings, signed_area};
use super::entities::{
    BrepTriangle, CurveSegment, IfcEntity, IndexedCurve, ProfileDef, Property, PropertySet,
    PropertyValue,
};
use super::mesh_volume::{all_faces_flat, bounded_open_mesh_volume, solids_volume};
use super::saved_meshes::{SAVED_MESH_BODY_SOURCE, local_mesh};
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};
use std::collections::{BTreeMap, BTreeSet};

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
    /// The outline of such a one, where it's in one piece.
    profile: Option<ProfileDef>,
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
    let slab = level && upright;
    Some(SavedShape {
        volume,
        thickness: slab.then_some(thickness),
        profile: areas
            .as_ref()
            .filter(|_| slab)
            .and_then(|areas| profile(&areas.loops)),
        areas,
        extent,
        flat: all_faces_flat(primitives),
    })
}

/// What the saved shape of a floor or a ceiling says of the outline that it's drawn as.
pub(super) enum Compared {
    /// That it's the same body, or nothing.
    Same,
    /// That it's another body, this one.
    Another(SavedShape),
    /// That it's another body, but gaps keep it from being measured. Whether most of its top
    /// `slopes`.
    Open { slopes: bool },
}

/// Hold the outline that the floor or ceiling `entity` is drawn as against its saved mesh
/// `primitives`.
pub(super) fn compare(entity: &IfcEntity, primitives: &[Primitive]) -> Compared {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape: None,
        location_feet: Some(_),
        ..
    } = entity
    else {
        return Compared::Same;
    };
    let Some((outer, voids)) = extrusion_rings(body) else {
        return Compared::Same;
    };
    let Some(shape) = saved_shape(entity, primitives) else {
        return open_shape(primitives);
    };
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
    if other {
        Compared::Another(shape)
    } else {
        Compared::Same
    }
}

/// What the saved mesh `primitives` says where it isn't closed: another body where it has corners
/// at more than two heights.
fn open_shape(primitives: &[Primitive]) -> Compared {
    let heights = || {
        primitives
            .iter()
            .flat_map(|face| &face.vertices)
            .map(|v| v[2])
    };
    let [bottom, top] = span(heights());
    if heights().all(|z| (z - bottom).abs() <= LEVEL_FEET || (z - top).abs() <= LEVEL_FEET) {
        return Compared::Same;
    }
    let (mut whole, mut sloping) = (0.0, 0.0);
    for face in primitives {
        for triangle in &face.triangles {
            let [Some(a), Some(b), Some(c)] = triangle.map(|v| face.vertices.get(v as usize))
            else {
                continue;
            };
            let normal = cross(sub(*b, *a), sub(*c, *a));
            let up = normal[2] / dot(normal, normal).sqrt();
            if up >= 0.5 {
                whole += normal[2];
                sloping += if up < LEVEL_FACE { normal[2] } else { 0.0 };
            }
        }
    }
    Compared::Open {
        slopes: sloping > whole / 2.0,
    }
}

/// How far up, of 1, a face looks that's level.
const LEVEL_FACE: f64 = 1.0 - 1e-6;

/// How far, feet, a corner of a level face may lie from its height: a mesh's corners are saved
/// in single precision.
const LEVEL_FEET: f64 = 1e-4;

/// How much of its volume a level body may differ by from its area times its thickness and
/// have upright sides.
const UPRIGHT: f64 = 1e-5;

/// What a floor's faces say of its area, square feet.
struct Areas {
    /// Revit's `GrossArea`: its outline's, with every hole counted in (RE-620).
    gross: f64,
    /// The area of its top along its slopes, without the holes.
    net: f64,
    /// Where its top ends, as seen from above, where that's one plane.
    loops: Vec<Ring>,
}

/// The areas of a floor of these faces (RE-609 §3, RE-620).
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
    let (gross, loops) = if top.is_one_plane() && dot(apart, apart).sqrt() <= PARALLEL {
        let ends = loops(&top.faces)?;
        (top.from_above + area_of_holes(&ends), ends)
    } else if high - low <= LEVEL_FEET {
        (top.along, Vec::new())
    } else {
        return None;
    };
    Some(Areas {
        gross,
        net: top.along,
        loops,
    })
}

/// The area, square feet, that the holes of a flat face take from its outline, as seen from
/// above. `face` is its triangles, all wound the same way. None where its [`loops`] aren't told.
pub(super) fn holes(face: &[[[f64; 3]; 3]]) -> Option<f64> {
    Some(area_of_holes(&loops(face)?))
}

fn area_of_holes(loops: &[Ring]) -> f64 {
    let (_, holes) = outlines_and_holes(loops);
    holes.iter().map(|hole| signed_area(hole).abs()).sum()
}

/// The outlines of a face among its `loops`, and its holes: these go the other way round.
fn outlines_and_holes(loops: &[Ring]) -> (Vec<&Ring>, Vec<&Ring>) {
    let whole: f64 = loops.iter().map(|ring| signed_area(ring)).sum();
    loops
        .iter()
        .partition(|ring| signed_area(ring) * whole > 0.0)
}

/// The loops that a flat face ends at, as seen from above. `face` is its triangles, all wound the
/// same way. None where the edges that only one of them has don't close into loops, or where a
/// hole meets another loop at a corner. Where a corner of one triangle lies on another's side, the
/// edges between them make a loop of their own, without an area. Those are left out.
fn loops(face: &[[[f64; 3]; 3]]) -> Option<Vec<Ring>> {
    type Corner = [i64; 2];
    // Where an edge goes, and the point it starts at.
    type Way = (Corner, (f64, f64));
    let key =
        |p: [f64; 3]| -> Corner { [p[0], p[1]].map(|c| (c / SAME_CORNER_FEET).round() as i64) };
    // Each open edge, with the point it starts at.
    let mut open: BTreeMap<(Corner, Corner), (f64, f64)> = BTreeMap::new();
    for corners in face {
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            let (from, to) = (key(a), key(b));
            if from != to
                && open.remove(&(to, from)).is_none()
                && open.insert((from, to), (a[0], a[1])).is_some()
            {
                return None;
            }
        }
    }
    let mut next: BTreeMap<Corner, Vec<Way>> = BTreeMap::new();
    for ((from, to), point) in open {
        next.entry(from).or_default().push((to, point));
    }
    let mut found: Vec<(Vec<Corner>, Ring)> = Vec::new();
    while let Some(start) = next.keys().next().copied() {
        // A walk along the edges. Back at a corner it has passed, it cuts off the loop from there.
        let (mut at, mut corners, mut ring) = (start, Vec::new(), Ring::new());
        let mut passed: BTreeMap<Corner, usize> = BTreeMap::new();
        loop {
            if let Some(&first) = passed.get(&at) {
                let cut = corners.split_off(first);
                for corner in &cut {
                    passed.remove(corner);
                }
                found.push((cut, ring.split_off(first)));
                if corners.is_empty() {
                    break;
                }
            }
            let ways = next.get_mut(&at)?;
            let (to, point) = ways.pop()?;
            if ways.is_empty() {
                next.remove(&at);
            }
            passed.insert(at, corners.len());
            corners.push(at);
            ring.push(point);
            at = to;
        }
    }
    found.retain(|(_, ring)| {
        let ends = ring.iter().zip(ring.iter().cycle().skip(1));
        let around: f64 = ends.map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1)).sum();
        signed_area(ring).abs() > STRAIGHT_FEET * around
    });
    let whole: f64 = found.iter().map(|(_, ring)| signed_area(ring)).sum();
    let mut loops_at: BTreeMap<Corner, usize> = BTreeMap::new();
    for corner in found.iter().flat_map(|(corners, _)| corners) {
        *loops_at.entry(*corner).or_default() += 1;
    }
    let meets_another =
        |corners: &[Corner]| corners.iter().any(|corner| loops_at.get(corner) > Some(&1));
    if found
        .iter()
        .any(|(corners, ring)| signed_area(ring) * whole < 0.0 && meets_another(corners))
    {
        return None;
    }
    Some(found.into_iter().map(|(_, ring)| ring).collect())
}

/// The profile of a body whose top ends at these `loops`. None where it's in more than one piece.
fn profile(loops: &[Ring]) -> Option<ProfileDef> {
    let (outlines, holes) = outlines_and_holes(loops);
    let [outline] = outlines.as_slice() else {
        return None;
    };
    let points = corners(outline)?;
    let voids: Vec<Ring> = holes
        .iter()
        .map(|hole| corners(hole))
        .collect::<Option<_>>()?;
    Some(if voids.is_empty() {
        ProfileDef::ArbitraryClosed { points }
    } else {
        ProfileDef::ArbitraryWithVoids { points, voids }
    })
}

/// The corners of `ring`, without the points that lie on a straight side: a mesh has one wherever
/// the face beside it ends. None where fewer than three are left.
fn corners(ring: &[(f64, f64)]) -> Option<Ring> {
    let count = ring.len();
    let corners: Ring = (0..count)
        .filter(|&i| {
            let (a, b, c) = (
                ring[(i + count - 1) % count],
                ring[i],
                ring[(i + 1) % count],
            );
            let (along, to) = ((c.0 - a.0, c.1 - a.1), (b.0 - a.0, b.1 - a.1));
            let length = along.0.hypot(along.1);
            let off = (along.0 * to.1 - along.1 * to.0).abs();
            length <= SAME_CORNER_FEET || off > STRAIGHT_FEET * length
        })
        .map(|i| ring[i])
        .collect();
    (corners.len() >= 3).then_some(corners)
}

/// How far, feet, a point may lie off the line between its neighbours and be no corner.
const STRAIGHT_FEET: f64 = 1e-5;

/// Draw the floor or ceiling `entity`, whose sketch gives another body, as its saved `shape`,
/// where that's one level slab with upright sides. As a slab it keeps its layers, which a mesh
/// can't. False where it's another shape, which only the mesh has.
pub(super) fn redraw(entity: &mut IfcEntity, shape: &SavedShape) -> bool {
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        property_set: Some(set),
        ..
    } = entity
    else {
        return false;
    };
    let (Some(profile), Some(thickness)) = (&shape.profile, shape.thickness) else {
        return false;
    };
    let [x, y, [bottom, _]] = shape.extent;
    if bottom.abs() > LEVEL_FEET {
        return false;
    }
    let (corners, holes) = match profile {
        ProfileDef::ArbitraryWithVoids { points, voids } => (points.len(), voids.len()),
        ProfileDef::ArbitraryClosed { points } => (points.len(), 0),
        _ => return false,
    };
    body.width_feet = x[1] - x[0];
    body.depth_feet = y[1] - y[0];
    body.height_feet = thickness;
    body.profile_override = Some(profile.clone());
    for property in &mut set.properties {
        property.value = match property.name.as_str() {
            PROFILE_SOURCE => PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
            "ProfileVertexCount" => PropertyValue::Integer(corners as i64),
            "ProfileVoidCount" => PropertyValue::Integer(holes as i64),
            _ => continue,
        };
    }
    true
}

const PROFILE_SOURCE: &str = "ProfileSource";

/// Whether the body of `entity` is its saved shape, as a mesh or as [`redraw`] drew it.
fn is_saved_shape(entity: &IfcEntity) -> bool {
    let IfcEntity::BuildingElement {
        solid_shape,
        property_set,
        ..
    } = entity
    else {
        return false;
    };
    let redrawn = |property: &Property| {
        property.name == PROFILE_SOURCE
            && matches!(&property.value, PropertyValue::Text(source) if source == SAVED_MESH_BODY_SOURCE)
    };
    solid_shape.is_some()
        || property_set
            .as_ref()
            .is_some_and(|set| set.properties.iter().any(redrawn))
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

/// The quantities that a floor or a ceiling has from the outline it's drawn as.
const OF_ITS_OUTLINE: [&str; 5] = [
    "GrossArea",
    "NetVolume",
    "Depth",
    "GrossVolume",
    "Perimeter",
];

/// Give each floor and ceiling of `found`, an index into the entities and its saved shape, the
/// quantities of that shape where it has those of its outline. One whose body stayed the outline
/// after all keeps them.
///
/// Revit's `NetVolume` is the shape's volume, and [`areas`] says what its `GrossArea` is. A level
/// one's `Depth` is its thickness and its `GrossVolume` the two multiplied. A sloping one has
/// neither from its outline here.
///
/// One of `open` has none of them: its shape isn't its outline's, and can't be measured
/// ([`Compared::Open`]).
pub(super) fn take_quantities(
    model: &mut IfcModel,
    found: &BTreeMap<usize, SavedShape>,
    open: &BTreeSet<usize>,
) {
    let mut found: BTreeMap<usize, &SavedShape> =
        found.iter().map(|(&index, shape)| (index, shape)).collect();
    found.retain(|&index, _| model.entities.get(index).is_some_and(is_saved_shape));
    if found.is_empty() && open.is_empty() {
        return;
    }
    for entity in &mut model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if !matches!(
            set.name.as_str(),
            SLAB_QUANTITIES | "Qto_CoveringBaseQuantities"
        ) {
            continue;
        }
        if open.contains(element) {
            set.properties
                .retain(|property| !OF_ITS_OUTLINE.contains(&property.name.as_str()));
        }
        let Some(shape) = found.get(element) else {
            continue;
        };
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

/// Give each foundation of `found`, an index into the entities and its saved shape, the base
/// quantities of the solid that Revit extrudes upwards from its outline (RE-657). A slab's are its
/// `Depth`, `GrossArea` and `GrossVolume`, and a wall foundation's the ones that Revit gives a
/// beam: `CrossSectionArea` is its outline's area, `OuterSurfaceArea` that of its sides and
/// `GrossSurfaceArea` that of all its faces. Both have a `NetVolume`. None for a shape that isn't
/// level with upright sides, has a curved face or a hole, or is in more than one piece.
pub(super) fn add_foundation_quantities(model: &mut IfcModel, found: &[(usize, SavedShape)]) {
    let mut found: BTreeMap<usize, (&str, Vec<Property>)> = found
        .iter()
        .filter_map(|(index, shape)| {
            let IfcEntity::BuildingElement { ifc_type, .. } = model.entities.get(*index)? else {
                return None;
            };
            let footing = ifc_type.eq_ignore_ascii_case("IFCFOOTING");
            let name = if footing {
                "Qto_FootingBaseQuantities"
            } else {
                SLAB_QUANTITIES
            };
            Some((*index, (name, foundation_quantities(shape, footing)?)))
        })
        .collect();
    let add = |set: &mut PropertySet, quantities: Vec<Property>| {
        for quantity in quantities {
            if set.properties.iter().all(|p| p.name != quantity.name) {
                set.properties.push(quantity);
            }
        }
    };
    for entity in &mut model.entities {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            if found
                .get(element)
                .is_some_and(|(name, _)| *name == set.name)
            {
                if let Some((_, quantities)) = found.remove(element) {
                    add(set, quantities);
                }
            }
        }
    }
    for (element, (name, properties)) in found {
        let set = PropertySet {
            name: name.into(),
            properties,
        };
        model
            .entities
            .push(IfcEntity::ElementPropertySet { element, set });
    }
}

fn foundation_quantities(shape: &SavedShape, footing: bool) -> Option<Vec<Property>> {
    let (depth, volume) = (shape.thickness?, shape.gross_volume()?);
    let [outline] = shape.areas.as_ref()?.loops.as_slice() else {
        return None;
    };
    let area = shape.exact_area()?;
    let next = outline.iter().cycle().skip(1);
    let around: f64 = outline
        .iter()
        .zip(next)
        .map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1))
        .sum();
    let sides = around * depth;
    let quantity = |name: &str, value| Property {
        name: name.into(),
        value,
    };
    let area_of = PropertyValue::AreaSquareFeet;
    let volume_of = PropertyValue::VolumeCubicFeet;
    let mut quantities = if footing {
        vec![
            quantity("CrossSectionArea", area_of(area)),
            quantity("OuterSurfaceArea", area_of(sides)),
            quantity("GrossSurfaceArea", area_of(2.0 * area + sides)),
        ]
    } else {
        vec![
            quantity("GrossArea", area_of(area)),
            quantity("Depth", PropertyValue::PositiveLengthFeet(depth)),
        ]
    };
    quantities.push(quantity("GrossVolume", volume_of(volume)));
    quantities.push(quantity("NetVolume", volume_of(shape.volume)));
    Some(quantities)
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
