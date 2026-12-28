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
//! A mesh that does not close is read the same way where it's a whole beam all the
//! same ([`WHOLE`], RE-581): what looks out of each of its ends covers the section,
//! however the end is cut, and its sides are there. The edges of a cut against a round
//! column are saved with other points on each side, which leaves slivers. On a
//! contributor's concrete frame 26 beams have such a mesh, and it has Revit's ends on
//! all 26 (#1839). On `rst_basic` 14 braces at 45 degrees hold an open one that runs on
//! past the end Revit cuts, where a face with no boundary stands: what's there covers an
//! eighth of the section.

use super::IfcModel;
use super::body_geometry::{Placement, body_mesh, element_body};
use super::entities::{Extrusion, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::export_content::{SAVED_MESH_BEAM_NOT_WHOLE, SAVED_MESH_BEAM_SLANTED};
use super::mesh_volume::all_faces_flat;
use super::mesh_wall_quantities::{Triangle, one_piece_volume, oriented};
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

/// The share of the beam's section, and of each of its sides, that the faces of an
/// open mesh must cover for it to be the whole beam. Of the beams measured whose mesh
/// closes and has the drawn section's width and height, 1,138, all but 23 cover that much,
/// a rolled section with chords for its rounded corners included. The 23 are steel
/// sections drawn as a rectangle.
/// The braces of `rst_basic` whose open mesh is wrong cover 13% (RE-581).
const WHOLE: f64 = 0.99;

/// The most of the beam's section that the faces at one end of an open mesh may cover for
/// it to be the drawn beam: more than the whole of it is another section. Of the 501 beams
/// measured that are drawn along their line and whose mesh closes with the drawn section,
/// none covers more than 1.002 of it (RE-583).
const NO_MORE_THAN_WHOLE: f64 = 1.01;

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

/// The area of `triangles`, wound outwards, seen along `axis`: that of the faces that
/// look its way, then that of the faces that look the other way.
fn seen_along(triangles: &[[[f64; 3]; 3]], axis: [f64; 3]) -> [f64; 2] {
    triangles
        .iter()
        .fold([0.0; 2], |[front, back], &[a, b, c]| {
            let area = dot(cross(sub(b, a), sub(c, a)), axis) / 2.0;
            [front + area.max(0.0), back + (-area).max(0.0)]
        })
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
    /// The beam as it's drawn already.
    Same,
    /// A mesh that the beam isn't drawn from, and why.
    Kept(&'static str),
}

/// A beam's saved mesh beside the beam as it's drawn along its line, both from where
/// that line starts.
struct Compared {
    direction: [f64; 3],
    /// Across the line level, and across it in the line's vertical plane.
    sides: [[f64; 3]; 2],
    length: f64,
    body: Vec<[[f64; 3]; 3]>,
    mesh: Vec<[[f64; 3]; 3]>,
    /// The mesh's triangles where they are in the model.
    triangles: Vec<Triangle>,
    /// Where the mesh starts and stops along the beam.
    first: f64,
    last: f64,
    /// Whether its width and height are the drawn beam's.
    same_section: bool,
}

impl Compared {
    fn of(entity: &IfcEntity, primitives: &[Primitive]) -> Option<Self> {
        let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            ..
        } = entity
        else {
            return None;
        };
        let (start, direction, length) = run(entity)?;
        let plan = direction[0].hypot(direction[1]);
        if plan <= 1e-6 {
            return None;
        }
        let sides = [
            [-direction[1] / plan, direction[0] / plan, 0.0],
            [
                -direction[2] * direction[0] / plan,
                -direction[2] * direction[1] / plan,
                plan,
            ],
        ];
        let placement = Placement::new(*location_feet, *rotation_radians);
        let drawn = body_mesh(element_body(entity, &[])?)?;
        let points: Vec<[f64; 3]> = drawn
            .vertices
            .iter()
            .map(|p| sub(placement.apply(*p), start))
            .collect();
        let body = drawn
            .triangles
            .iter()
            .map(|corners| corners.map(|corner| points[corner as usize]))
            .collect();
        let mut triangles = Vec::new();
        for primitive in primitives {
            triangles.extend(oriented(primitive)?);
        }
        let mesh: Vec<[[f64; 3]; 3]> = triangles
            .iter()
            .map(|&(a, b, c)| [a, b, c].map(|p| sub(p, start)))
            .collect();
        let corners = || mesh.iter().flatten().copied();
        let (first, last) = span(corners(), direction);
        if last - first <= SAME_FEET {
            return None;
        }
        // The section as the body draws it, a rolled one's from its type: the size
        // solved from the record box (`SectionWidth`, `SectionDepth`) can be a hair
        // off it.
        let same_section = sides.iter().all(|&axis| {
            let ((low, high), (from, to)) =
                (span(corners(), axis), span(points.iter().copied(), axis));
            same(low, from) && same(high, to)
        });
        Some(Self {
            direction,
            sides,
            length,
            body,
            mesh,
            triangles,
            first,
            last,
            same_section,
        })
    }

    fn closed(&self) -> bool {
        one_piece_volume(&self.triangles).is_some()
    }

    /// Whether every face is one of the two ends or runs along the beam. Its corners
    /// are not enough to say so: a curved face, a rolled section's fillet, is saved
    /// with corners along its length too.
    fn square(&self) -> bool {
        self.mesh.iter().all(|&[a, b, c]| {
            let along = [a, b, c].map(|p| dot(p, self.direction));
            along.iter().all(|&at| same(at, self.first))
                || along.iter().all(|&at| same(at, self.last))
                || self.runs_along([a, b, c])
        })
    }

    fn runs_along(&self, [a, b, c]: [[f64; 3]; 3]) -> bool {
        let normal = cross(sub(b, a), sub(c, a));
        dot(normal, self.direction).abs() <= ALONG_COSINE * dot(normal, normal).sqrt()
    }

    /// The share of the beam that the mesh covers: of its section at each end, by the
    /// faces that look out of that end, seen along the beam however they're turned; and
    /// of each of its sides, the least, over the length that no end is cut from.
    fn covered(&self) -> ([f64; 2], f64) {
        let share = |axis, length: f64| {
            let [mesh, body] = [&self.mesh, &self.body].map(|of| seen_along(of, axis));
            [0, 1].map(|way: usize| {
                if body[way] > 0.0 {
                    mesh[way] / (body[way] * length)
                } else {
                    0.0
                }
            })
        };
        let [out_last, out_first] = share(self.direction, 1.0);
        // The run between the innermost corners of the faces that look out of the ends.
        let (mut from, mut to) = (f64::NEG_INFINITY, f64::INFINITY);
        for &[a, b, c] in self.mesh.iter().filter(|face| !self.runs_along(**face)) {
            let out_of_last = dot(cross(sub(b, a), sub(c, a)), self.direction) > 0.0;
            for at in [a, b, c].map(|p| dot(p, self.direction)) {
                if out_of_last {
                    to = to.min(at);
                } else {
                    from = from.max(at);
                }
            }
        }
        let uncut = (to - from) / self.length;
        let sides = if uncut > 0.0 {
            self.sides
                .iter()
                .flat_map(|&axis| share(axis, uncut))
                .fold(f64::INFINITY, f64::min)
        } else {
            1.0
        };
        ([out_first, out_last], sides)
    }
}

/// Whether two places along an axis are one.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_FEET
}

/// Read the saved mesh `primitives` of `entity`, a beam drawn along its line
/// (see the module's documentation). `None` for a body of another form, or an
/// upright one, which it can't be compared with.
pub(super) fn read(entity: &IfcEntity, primitives: &[Primitive]) -> Option<BeamMesh> {
    let pair = Compared::of(entity, primitives)?;
    let shifts = [pair.first, pair.last - pair.length]
        .map(|shift| if same(shift, 0.0) { 0.0 } else { shift });
    if pair.same_section && shifts == [0.0; 2] {
        return Some(BeamMesh::Same);
    }
    // The closed piece is asked last: it is the test that costs the most.
    if !pair.closed() {
        let (ends, sides) = pair.covered();
        if !pair.same_section
            || ends[0].min(ends[1]).min(sides) < WHOLE
            || ends[0].max(ends[1]) > NO_MORE_THAN_WHOLE
        {
            return Some(BeamMesh::Kept(SAVED_MESH_BEAM_NOT_WHOLE));
        }
    }
    let square = pair.square();
    if pair.same_section && square {
        return Some(BeamMesh::Ends(shifts));
    }
    // A cut at a slant across a curved face is drawn by the release that saved
    // the file (see `saved_meshes::box_holds_hollow_mesh`), so a sloped beam is
    // drawn from its mesh only where that cannot be.
    Some(
        if pair.direction[2].abs() <= 1e-6 || square || all_faces_flat(primitives) {
            BeamMesh::Other
        } else {
            BeamMesh::Kept(SAVED_MESH_BEAM_SLANTED)
        },
    )
}

/// Whether the saved mesh `primitives` of `entity`, a beam drawn along its line, is cut
/// flat and square to that line at both ends. Every release then saves the same corners
/// for it, whatever its faces are.
pub(super) fn cut_square(entity: &IfcEntity, primitives: &[Primitive]) -> bool {
    Compared::of(entity, primitives).is_some_and(|pair| pair.square())
}

/// What a beam's saved mesh shows beside the beam drawn along its line: what decides
/// whether the beam is drawn from it (RE-517, RE-581). For a probe.
#[cfg(feature = "unstable-research")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamMeshReading {
    /// Whether the mesh is one closed piece.
    pub closed: bool,
    /// Whether its width and height are the drawn beam's.
    pub same_section: bool,
    /// The share of the section that it covers at the start and at the end of the line.
    pub ends: [f64; 2],
    /// The least share of a side that it covers.
    pub sides: f64,
    /// Whether both ends are flat and square to the line.
    pub square: bool,
}

/// [`BeamMeshReading`] of the saved mesh `primitives` of `entity`, a beam as it's drawn
/// along its line. `None` for a body of another form, or an upright one.
#[cfg(feature = "unstable-research")]
pub fn beam_mesh_reading(entity: &IfcEntity, primitives: &[Primitive]) -> Option<BeamMeshReading> {
    let pair = Compared::of(entity, primitives)?;
    let (ends, sides) = pair.covered();
    Some(BeamMeshReading {
        closed: pair.closed(),
        same_section: pair.same_section,
        ends,
        sides,
        square: pair.square(),
    })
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
