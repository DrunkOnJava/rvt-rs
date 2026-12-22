//! Where a beam ends, from the mesh Revit saved for it (#1839, RE-517).
//!
//! rvt-rs draws a beam along its location line (RE-49), which runs to the
//! centre of the column, or the beam, it frames into. Revit cuts the beam back
//! where it joins that element, and sometimes runs it a little past its line;
//! no record read so far says by how much. The mesh Revit saves for a beam is
//! the beam as it last drew it, joins cut. On Autodesk's `rst_basic` and
//! Snowdon Towers structural samples (Revit 2024), against Revit's own exports
//! of them, that mesh closes on 1,285 beams and ends where Revit's body does on
//! 1,284. The body along the line ends elsewhere on 511 of them, and the mesh's
//! ends are Revit's on 510 of those and nearer to Revit's on the last.
//!
//! So where that mesh is one closed piece and not the body ([`read`]):
//!
//! - a prism cut square at both ends, of the body's own section, is the same
//!   beam between other ends (501 of the 511). It keeps its line, its section
//!   and its extrusion, and only its ends move to the mesh's ([`move_ends`]);
//! - any other mesh is another body, which the beam is drawn from as a box is:
//!   the other 10, sloped beams whose record box is over twice their width.
//!
//! A mesh that does not close still says where the beam ends where both of its
//! end faces are there whole, and then only its ends are taken. On a contributor's
//! concrete frame 26 beams have a mesh that is open, or closes within 0.001 ft
//! only, and it has Revit's ends on all 26 (#1839). On `rst_basic` 14 braces at
//! 45 degrees hold an open one that runs on past the end Revit cuts, where a face
//! with no boundary stands: neither of their ends is there.

use super::IfcModel;
use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{Extrusion, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::mesh_volume::all_faces_flat;
use super::mesh_wall_quantities::{one_piece_volume, oriented};
use super::saved_meshes::{BODY_ENDS_SOURCE_PROPERTY, SAVED_MESH_BODY_SOURCE};
use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, dot, sub};

/// How far apart, feet, two ends or two faces may lie and be one: the bar the
/// scorers hold a body to, ten times what the single precision of a saved
/// corner can move it 1,000 ft from the origin.
const SAME_FEET: f64 = 1e-3;

/// A face runs along the beam where its normal's cosine with the beam's
/// direction is under this (0.06 degrees). The largest on the 511 beams is
/// 4.4e-6.
const ALONG_COSINE: f64 = 1e-3;

/// The share of the beam's section that the faces of an open mesh must cover at
/// each end for the beam to end there. The rounded corners of a rolled section
/// are chords in the mesh, which leaves out up to 0.2% of it on Snowdon Towers,
/// and the ends that are missing on `rst_basic`'s braces cover 6% at most.
const WHOLE_END: f64 = 0.99;

/// The run of a beam's body, feet: the centre of its section where it starts,
/// in the model's frame, the direction it runs in, a unit vector, and its
/// length. `None` for an element with a body of another form than those a beam
/// is drawn in along its line: a level rectangle turned to it, a section
/// extruded along it or a section swept along it.
fn run(entity: &IfcEntity) -> Option<([f64; 3], [f64; 3], f64)> {
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        extrusion,
        solid_shape,
        ..
    } = entity
    else {
        return None;
    };
    let placement = Placement::new(*location_feet, *rotation_radians);
    let (start, end) = match solid_shape {
        None => {
            let body = extrusion.as_ref().filter(|e| plain_rectangle(e))?;
            let half = body.width_feet / 2.0;
            let up = body.height_feet / 2.0;
            ([-half, 0.0, up], [half, 0.0, up])
        }
        Some(SolidShape::PlacedExtrusion {
            origin_feet,
            axis,
            depth_feet,
            ..
        }) => {
            let axis = unit(*axis)?;
            (*origin_feet, moved(*origin_feet, axis, *depth_feet))
        }
        Some(SolidShape::SweptPath {
            directrix_points_feet,
            ..
        }) => match directrix_points_feet.as_slice() {
            [a, b] => (*a, *b),
            _ => return None,
        },
        Some(_) => return None,
    };
    let (start, end) = (placement.apply(start), placement.apply(end));
    let along = sub(end, start);
    let length = dot(along, along).sqrt();
    Some((start, unit(along)?, length))
}

fn plain_rectangle(body: &Extrusion) -> bool {
    body.profile_override
        .as_ref()
        .is_none_or(|profile| matches!(profile, ProfileDef::Rectangle { .. }))
}

fn unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let length = dot(v, v).sqrt();
    (length.is_finite() && length > 0.0).then(|| v.map(|component| component / length))
}

fn moved(p: [f64; 3], direction: [f64; 3], by: f64) -> [f64; 3] {
    [
        p[0] + direction[0] * by,
        p[1] + direction[1] * by,
        p[2] + direction[2] * by,
    ]
}

/// The first and the last of `points` along `axis`.
fn span(points: impl Iterator<Item = [f64; 3]>, axis: [f64; 3]) -> (f64, f64) {
    points
        .map(|p| dot(p, axis))
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
            (low.min(v), high.max(v))
        })
}

/// The area of the faces among `triangles` that lie across the beam, `at` along
/// its `direction`.
fn end_area(triangles: impl Iterator<Item = [[f64; 3]; 3]>, direction: [f64; 3], at: f64) -> f64 {
    triangles
        .filter(|corners| {
            corners
                .iter()
                .all(|&p| (dot(p, direction) - at).abs() <= SAME_FEET)
        })
        .map(|[a, b, c]| {
            let normal = cross(sub(b, a), sub(c, a));
            dot(normal, normal).sqrt() / 2.0
        })
        .sum()
}

/// What the saved mesh of a beam drawn along its line says of its body, where
/// the body is not that mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum BeamMesh {
    /// The same beam between other ends: how far each end of the body has to
    /// move along the beam's own direction to be the mesh's, feet, 0 for one
    /// that is there already.
    Ends([f64; 2]),
    /// Another body: another section, or ends that are not square to the line.
    Other,
}

/// Read the saved mesh `primitives` of `entity`, a beam drawn along its line
/// (see the module's documentation). `None` where the mesh fills the body's own
/// box, or is not one closed piece and does not hold both ends whole.
pub(super) fn read(entity: &IfcEntity, primitives: &[Primitive]) -> Option<BeamMesh> {
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        ..
    } = entity
    else {
        return None;
    };
    let (start, direction, length) = run(entity)?;
    let placement = Placement::new(*location_feet, *rotation_radians);
    let drawn = body_mesh(element_body(entity, &[])?)?;
    let body: Vec<[f64; 3]> = drawn
        .vertices
        .iter()
        .map(|p| sub(placement.apply(*p), start))
        .collect();
    let plan = direction[0].hypot(direction[1]);
    if plan <= 1e-6 {
        return None;
    }
    // Across the line level, and across it in the line's vertical plane.
    let across = [-direction[1] / plan, direction[0] / plan, 0.0];
    let up = [
        -direction[2] * direction[0] / plan,
        -direction[2] * direction[1] / plan,
        plan,
    ];
    let mut triangles = Vec::new();
    for primitive in primitives {
        triangles.extend(oriented(primitive)?);
    }
    let corners = || {
        triangles
            .iter()
            .flat_map(|&(a, b, c)| [a, b, c])
            .map(move |p| sub(p, start))
    };
    let same = |a: f64, b: f64| (a - b).abs() <= SAME_FEET;
    let (first, last) = span(corners(), direction);
    if last - first <= SAME_FEET {
        return None;
    }
    // The section as the body draws it, a rolled one's from its type: the size
    // solved from the record box (`SectionWidth`, `SectionDepth`) can be a hair
    // off it.
    let same_section = [across, up].iter().all(|&axis| {
        let ((low, high), (from, to)) = (span(corners(), axis), span(body.iter().copied(), axis));
        same(low, from) && same(high, to)
    });
    let shifts = [first, last - length].map(|shift| if same(shift, 0.0) { 0.0 } else { shift });
    if same_section && shifts == [0.0; 2] {
        return None;
    }
    // The closed piece is asked last: it is the test that costs the most.
    // Throwaway: every mesh is read as an open one, unless RVT_DEBUG_CLOSED is set.
    let closed = std::env::var_os("RVT_DEBUG_CLOSED").is_some()
        && one_piece_volume(&triangles).is_some();
    if !closed {
        let faces = || {
            triangles
                .iter()
                .map(|&(a, b, c)| [a, b, c].map(|p| sub(p, start)))
        };
        let section = end_area(
            drawn
                .triangles
                .iter()
                .map(|corners| corners.map(|corner| body[corner as usize])),
            direction,
            0.0,
        );
        let whole = |at: f64| end_area(faces(), direction, at) >= WHOLE_END * section;
        if section <= 0.0 || !same_section || !whole(first) || !whole(last) {
            return None;
        }
    }
    // Every face is one of the two ends or runs along the beam. Its corners
    // are not enough to say so: a curved face, a rolled section's fillet, is
    // saved with corners along its length too.
    let square = triangles.iter().all(|&(a, b, c)| {
        let along = [a, b, c].map(|p| dot(sub(p, start), direction));
        let normal = cross(sub(b, a), sub(c, a));
        along.iter().all(|&at| same(at, first))
            || along.iter().all(|&at| same(at, last))
            || dot(normal, direction).abs() <= ALONG_COSINE * dot(normal, normal).sqrt()
    });
    if same_section && square {
        return Some(BeamMesh::Ends(shifts));
    }
    if !closed {
        return None;
    }
    // A cut at a slant across a curved face is drawn by the release that saved
    // the file (see `saved_meshes::box_holds_hollow_mesh`), so a sloped beam is
    // drawn from its mesh only where that cannot be.
    (direction[2].abs() <= 1e-6 || square || all_faces_flat(primitives)).then_some(BeamMesh::Other)
}

/// Move the ends of each beam of `found`, an index into the entities and the
/// shifts [`read`] gave for it, and say so in its record's properties. The
/// element keeps its placement: a level rectangle becomes its section extruded
/// along the line, as Revit writes a beam, from where the beam now starts.
pub(super) fn move_ends(model: &mut IfcModel, found: &[(usize, [f64; 2])]) {
    for &(index, [first, last]) in found {
        let Some(IfcEntity::BuildingElement {
            extrusion,
            solid_shape,
            property_set: Some(set),
            ..
        }) = model.entities.get_mut(index)
        else {
            continue;
        };
        match solid_shape {
            Some(SolidShape::PlacedExtrusion {
                origin_feet,
                axis,
                depth_feet,
                ..
            }) => {
                let Some(axis) = unit(*axis) else {
                    continue;
                };
                *origin_feet = moved(*origin_feet, axis, first);
                *depth_feet += last - first;
            }
            Some(SolidShape::SweptPath {
                directrix_points_feet,
                ..
            }) => {
                let [a, b] = directrix_points_feet.as_mut_slice() else {
                    continue;
                };
                let Some(direction) = unit(sub(*b, *a)) else {
                    continue;
                };
                *a = moved(*a, direction, first);
                *b = moved(*b, direction, last);
            }
            Some(_) => continue,
            None => {
                let Some(body) = extrusion.as_ref() else {
                    continue;
                };
                *solid_shape = Some(SolidShape::PlacedExtrusion {
                    // The profile's X axis runs across the line and its Y axis up.
                    profile: ProfileDef::Rectangle {
                        width_feet: body.depth_feet,
                        depth_feet: body.height_feet,
                    },
                    origin_feet: [first - body.width_feet / 2.0, 0.0, body.height_feet / 2.0],
                    axis: [1.0, 0.0, 0.0],
                    ref_direction: [0.0, 1.0, 0.0],
                    depth_feet: body.width_feet + last - first,
                });
            }
        }
        set.properties.push(Property {
            name: BODY_ENDS_SOURCE_PROPERTY.into(),
            value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
        });
    }
}
