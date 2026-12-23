//! Where a wall of one layer stands, from the mesh Revit saved for it (RE-520).
//!
//! rvt-rs draws a wall from its line, its type's thickness, its joins and its
//! record box, and some joins it gets wrong. The mesh Revit saves for the wall
//! is the wall as it last drew it, joins cut, and for a wall of one layer that
//! is the body Revit's export writes. For a wall of several layers it is not:
//! the export cuts each layer at its own place at a corner (RE-71), where the
//! mesh ends flat, so such a wall keeps the body it has, unless something cuts
//! it that rvt-rs doesn't know ([`cut_in_the_middle`]).
//!
//! So where the mesh of a one-layer wall is one closed piece, between the two
//! faces of the wall's own box ([`read`]):
//!
//! - **A mesh with upright sides and straight ends** stands the wall where the
//!   mesh does: each end on the mesh's end face, square or slanted, and its base
//!   and top at the mesh's. An end moves only where the mesh ends in one whole
//!   face, over the wall's full thickness and height. One that is cut away over a
//!   part of its height would be drawn too long. A wall drawn with a step in its
//!   top or its base loses it, unless an opening is written in it and the mesh's
//!   own top and base are not whole.
//! - **Any other mesh** that is not the body drawn (a sloped top, a stepped end,
//!   a hole nothing explains) is the wall's body, and the wall is drawn from it.
//!   So is a wall whose body is right but in several pieces, as one cut along a
//!   sloped roof is: Revit's export writes one mesh. Not, on Revit 2025 to 2027,
//!   where a floor runs into the wall through its whole thickness and out of its
//!   end ([`cut_through_end`]): Revit 2026's own export leaves that cut out.
//!
//! An opening written in the wall, for a door, a window or anything else, is a hole
//! the mesh has already. Revit's export writes such a wall as that mesh with the
//! opening beside it (RE-584), and so is it written here, where the mesh holds
//! nothing of the wall in any of its openings: cutting them again takes nothing.
//! Where it does hold something the wall keeps the body it has.
//!
//! On the eight large BIM4LCA models, Snowdon Towers and Autodesk's `rst_basic`
//! and `rme_basic` samples saved by Revit 2023, 2024 and 2026, against Revit's
//! own exports, the first moves 208 walls. 193 of them become Revit's within
//! 0.001 ft at five heights, and none ends further from Revit's than before. Of
//! the 77 other walls whose mesh is one closed piece, the mesh is Revit's body
//! in every cut and in volume on 71, and has its volume on five of the rest.

use super::IfcModel;
use super::body_geometry::{Placement, Point2, body_mesh, element_body};
use super::entities::{IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::export_content::{
    WALL_BASE_REFUSAL_PROPERTY, WALL_CENTRELINE_BODY_SOURCE, WALL_END_REFUSAL_PROPERTY,
    WALL_LAYER_JOIN_BODY_SOURCE,
};
use super::mesh_wall_quantities::{OpeningBox, Triangle, one_piece_volume, oriented};
use super::saved_meshes::{
    BODY_ENDS_SOURCE_PROPERTY, BUILT_WALL_PROPERTIES, SAVED_MESH_BODY_SOURCE,
};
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

/// How far apart, relative, the volumes of two bodies may be and be one.
const SAME_VOLUME: f64 = 1e-3;

/// The most level triangles, over all its cuts, a wall's mesh may have and its
/// cuts still be read ([`cut_through_end`] sets each against the rest).
const MOST_LEVEL_TRIANGLES: usize = 2048;

/// What the saved mesh of a one-layer wall says of a body that is not it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum WallMesh {
    /// The same wall, standing elsewhere.
    Stands(WallPrism),
    /// Another shape: the mesh itself is the wall's body.
    Other,
}

/// Where the saved mesh stands a wall between two straight ends, feet: along the
/// wall from the middle of its box, on its right face and on its left one, and
/// above its base. What is within [`SAME_FEET`] of the box is the box's.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct WallPrism {
    start: [f64; 2],
    end: [f64; 2],
    heights: [f64; 2],
    /// Whether the mesh's base and its top each cover the wall's whole plan, so
    /// that no part of it stands higher or lower.
    level: bool,
}

impl WallPrism {
    fn is_box(&self, wall: &WallBox) -> bool {
        self.plan_is_box(wall) && self.heights == [0.0, wall.height]
    }

    fn plan_is_box(&self, wall: &WallBox) -> bool {
        self.start == [-wall.half_length; 2] && self.end == [wall.half_length; 2]
    }

    fn volume(&self, wall: &WallBox) -> f64 {
        let along = (self.end[0] - self.start[0] + self.end[1] - self.start[1]) / 2.0;
        along * 2.0 * wall.half_width * (self.heights[1] - self.heights[0])
    }
}

/// The box a wall is drawn from, and the run of it: along its longer side, from
/// its middle.
struct WallBox {
    placement: Placement,
    along_x: bool,
    half_length: f64,
    half_width: f64,
    height: f64,
    /// Whether the wall is drawn as this box, not in another plan inside it.
    boxed: bool,
    /// Whether the box is the body, with nothing cut from it.
    plain: bool,
}

impl WallBox {
    /// The box of the wall at `index`, one drawn from its line or its record, or none.
    fn of(model: &IfcModel, index: usize) -> Option<WallBox> {
        let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            extrusion: Some(body),
            solid_shape,
            property_set: Some(own),
            ..
        } = model.entities.get(index)?
        else {
            return None;
        };
        let source = own.properties.iter().find_map(|property| {
            let PropertyValue::Text(source) = &property.value else {
                return None;
            };
            (property.name == "BodySource").then_some(source.as_str())
        })?;
        let ends_by_layer = source == WALL_LAYER_JOIN_BODY_SOURCE;
        if !ends_by_layer
            && ![WALL_BODY_JOIN_TRIMMED, WALL_CENTRELINE_BODY_SOURCE].contains(&source)
        {
            return None;
        }
        let boxed = !ends_by_layer && body.profile_override.is_none();
        let along_x = body.width_feet >= body.depth_feet;
        let (length, width) = if along_x {
            (body.width_feet, body.depth_feet)
        } else {
            (body.depth_feet, body.width_feet)
        };
        let sized = [length, width, body.height_feet]
            .iter()
            .all(|size| size.is_finite() && *size > SAME_FEET);
        sized.then(|| WallBox {
            placement: Placement::new(*location_feet, *rotation_radians),
            along_x,
            half_length: length / 2.0,
            half_width: width / 2.0,
            height: body.height_feet,
            boxed,
            plain: boxed && solid_shape.is_none(),
        })
    }

    /// How far `opening` reaches along the wall and above its base.
    fn reach(&self, opening: &OpeningBox) -> ([f64; 2], [f64; 2]) {
        let [low, high] = opening.heights;
        let corners = opening.corners.map(|[x, y]| self.local([x, y, low]));
        let (from, to) = span(corners.iter().map(|p| p[0]));
        let base = corners[0][2];
        ([from, to], [base, base + high - low])
    }

    /// The volume `opening` takes from the box, through its whole thickness.
    fn taken(&self, opening: &OpeningBox) -> f64 {
        self.taken_within(opening, [f64::NEG_INFINITY, f64::INFINITY])
    }

    /// The volume `opening` takes from the box between two places along the wall.
    fn taken_within(&self, opening: &OpeningBox, [start, end]: [f64; 2]) -> f64 {
        let ([from, to], [low, high]) = self.reach(opening);
        let along = to.min(self.half_length).min(end) - from.max(-self.half_length).max(start);
        let up = high.min(self.height) - low.max(0.0);
        along.max(0.0) * up.max(0.0) * 2.0 * self.half_width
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

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_FEET
}

/// The least and the greatest of `values`.
fn span(values: impl Iterator<Item = f64>) -> (f64, f64) {
    values.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
        (low.min(v), high.max(v))
    })
}

/// The openings written in a wall.
#[derive(Debug, Clone, Copy)]
pub(super) enum Written<'a> {
    None,
    /// Every one of them is one of these boxes.
    Boxes(&'a [OpeningBox]),
    /// One of them is of another form.
    Unknown,
}

/// What the saved mesh `primitives` of the one-layer wall at `index` says of the
/// body it is drawn as (see the module's documentation): none where the mesh cannot
/// say, or is that body. `openings` are those written in the wall, and
/// `through_left_out` says that Revit's export of the file's release leaves out a
/// cut that [`cut_through_end`] finds.
pub(super) fn read(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: Written<'_>,
    through_left_out: bool,
) -> Option<WallMesh> {
    let wall = WallBox::of(model, index)?;
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        for (a, b, c) in oriented(primitive)? {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let (right, left) = span(corners(&triangles).map(|p| p[1]));
    if !same(right, -wall.half_width) || !same(left, wall.half_width) {
        return None;
    }
    // The mesh of a wall an opening is written in is less what that takes, so its
    // volume can't show a step in the wall's top or base: where the wall is drawn
    // with one, the mesh's own must be level.
    let opened = !matches!(openings, Written::None);
    let stands = prism(&wall, &triangles)
        .filter(|found| wall.boxed && (wall.plain || !opened || found.level));
    let drawn = |found: &WallPrism| wall.plain && found.is_box(&wall);
    if opened && stands.as_ref().is_none_or(drawn) {
        let Written::Boxes(boxes) = openings else {
            return None;
        };
        let volume = one_piece_volume(&triangles)?;
        if let Some(found) = &stands {
            let taken: f64 = boxes.iter().map(|opening| wall.taken(opening)).sum();
            if same_volume(found.volume(&wall) - taken, volume)
                || (through_left_out && cut_through_end(&wall, found, &triangles))
            {
                return None;
            }
        }
        return boxes
            .iter()
            .all(|opening| is_open(&wall, &triangles, opening))
            .then_some(WallMesh::Other);
    }
    // Asked once the rest leaves something to say: it costs the most.
    let volume = one_piece_volume(&triangles)?;
    match stands {
        // The mesh is less what its openings take, so its volume says nothing.
        Some(found) if opened => Some(WallMesh::Stands(found)),
        Some(found) if same_volume(found.volume(&wall), volume) => {
            (!drawn(&found)).then_some(WallMesh::Stands(found))
        }
        Some(found) if through_left_out && cut_through_end(&wall, &found, &triangles) => None,
        _ => (!drawn_as(model, index, &wall, &triangles, volume)).then_some(WallMesh::Other),
    }
}

/// Whether `triangles`, the mesh of `wall`, hold nothing of it where `opening` is
/// written: neither of its faces has any area there, but for a rim as wide as two
/// points may lie apart and be one.
fn is_open(wall: &WallBox, triangles: &[Triangle], opening: &OpeningBox) -> bool {
    let (along, up) = wall.reach(opening);
    let half = wall.half_width;
    let held: f64 = triangles
        .iter()
        .filter(|(a, b, c)| {
            [-half, half]
                .iter()
                .any(|&side| [a, b, c].iter().all(|p| same(p[1], side)))
        })
        .map(|triangle| area_within(triangle, along, up))
        .sum();
    held <= SAME_FEET * 2.0 * (along[1] - along[0] + up[1] - up[0])
}

/// The area of `triangle`, one on a face of the wall, within a rectangle of that face.
fn area_within(triangle: &Triangle, along: [f64; 2], up: [f64; 2]) -> f64 {
    let mut ring: Vec<[f64; 2]> = [triangle.0, triangle.1, triangle.2]
        .iter()
        .map(|p| [p[0], p[2]])
        .collect();
    for (axis, [low, high]) in [(0, along), (1, up)] {
        for (at, way) in [(low, 1.0), (high, -1.0)] {
            let within = |p: &[f64; 2]| (p[axis] - at) * way >= 0.0;
            let mut cut = Vec::with_capacity(ring.len() + 1);
            for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if within(p) {
                    cut.push(*p);
                }
                if within(p) != within(q) {
                    let share = (at - p[axis]) / (q[axis] - p[axis]);
                    cut.push([0, 1].map(|i| p[i] + share * (q[i] - p[i])));
                }
            }
            ring = cut;
        }
    }
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(p, q)| p[0] * q[1] - q[0] * p[1])
        .sum::<f64>()
        .abs()
        / 2.0
}

/// How far from each end of a wall of several layers its mesh may end another way than
/// Revit's body, in thicknesses of the wall, and at least how far, feet: a corner's
/// layers go no further than the wall they meet is thick.
const END_THICKNESSES: f64 = 1.5;
const LEAST_END_FEET: f64 = 1.0;

/// The shortest middle a wall is judged by, feet.
const LEAST_MIDDLE_FEET: f64 = 0.5;

/// The share of a wall's middle that must be missing from its mesh for the wall to be cut
/// there. Of the 196 walls of several layers measured, 177 have the two long faces of their
/// middle within 0.005 of the drawn body's, and the other 19 lack 0.088 or more of one.
const MISSING_SHARE: f64 = 0.01;

/// Whether the saved mesh `primitives` of the wall of several layers at `index` shows it cut
/// away from its ends, by more than its ends can differ (RE-586): by a roof that slopes, or
/// a wall, floor or beam that runs into it. The mesh is wrong at a corner only, where each
/// layer of Revit's body ends at its own place, and the drawn body is wrong in its middle, so
/// the mesh is the nearer one where that is the larger difference. `openings` are those
/// written in the wall: the mesh must have every one of them already.
pub(super) fn cut_in_the_middle(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: Written<'_>,
) -> bool {
    let boxes: &[OpeningBox] = match openings {
        Written::None => &[],
        Written::Boxes(boxes) => boxes,
        Written::Unknown => return false,
    };
    let Some(wall) = WallBox::of(model, index) else {
        return false;
    };
    let end = f64::max(END_THICKNESSES * 2.0 * wall.half_width, LEAST_END_FEET);
    let middle = [end - wall.half_length, wall.half_length - end];
    if middle[1] - middle[0] < LEAST_MIDDLE_FEET {
        return false;
    }
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        let Some(oriented) = oriented(primitive) else {
            return false;
        };
        triangles.extend(
            oriented
                .into_iter()
                .map(|(a, b, c)| (wall.local(a), wall.local(b), wall.local(c))),
        );
    }
    let Some(drawn) = drawn_triangles(model, index, &wall) else {
        return false;
    };
    let whole = [f64::NEG_INFINITY, f64::INFINITY];
    let taken = |along: [f64; 2]| -> f64 {
        boxes
            .iter()
            .map(|opening| wall.taken_within(opening, along))
            .sum()
    };
    let [body, body_middle] =
        [whole, middle].map(|along| volume_within(&drawn, along) - taken(along));
    let [mesh, mesh_middle] = [whole, middle].map(|along| volume_within(&triangles, along));
    let missing = body_middle - mesh_middle;
    let at_ends = ((body - body_middle) - (mesh - mesh_middle)).abs();
    missing > MISSING_SHARE * body_middle
        && missing > at_ends
        && one_piece_volume(&triangles).is_some()
        && boxes
            .iter()
            .all(|opening| is_open(&wall, &triangles, opening))
}

/// The volume, cubic feet, of what the closed surface `triangles` holds between two places
/// along the wall. Each triangle counts with its area as the wall is seen from the side and
/// how far it lies from the wall's middle plane; the two cuts, seen edge on, count for
/// nothing, so the surface needn't be closed there.
fn volume_within(triangles: &[Triangle], along: [f64; 2]) -> f64 {
    let mut volume = 0.0;
    for &(a, b, c) in triangles {
        let mut ring = vec![a, b, c];
        for (at, way) in [(along[0], 1.0), (along[1], -1.0)] {
            if !f64::is_finite(at) {
                continue;
            }
            let within = |p: &[f64; 3]| (p[0] - at) * way >= 0.0;
            let mut cut = Vec::with_capacity(ring.len() + 1);
            for (p, q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if within(p) {
                    cut.push(*p);
                }
                if within(p) != within(q) {
                    let share = (at - p[0]) / (q[0] - p[0]);
                    cut.push([0, 1, 2].map(|i| p[i] + share * (q[i] - p[i])));
                }
            }
            ring = cut;
        }
        let Some((&first, rest)) = ring.split_first() else {
            continue;
        };
        for (q, r) in rest.iter().zip(rest.iter().skip(1)) {
            let seen = cross(sub(*q, first), sub(*r, first))[1] / 2.0;
            volume += seen * (first[1] + q[1] + r[1]) / 3.0;
        }
    }
    volume.abs()
}

/// Whether one of the cuts in `triangles`, the mesh of a wall that stands as
/// `stands` says, is a plain box through its whole thickness and out of one of its
/// ends, with the wall whole above and below: a floor that runs into the wall.
///
/// Revit 2026's export of such a wall leaves that cut out, though Revit draws it
/// and Revit 2024's export writes it. On `rme_basic`'s 2026 save 573592 and 573593
/// are written uncut and 573663 without one of its two cuts, the one of this kind.
/// A cut that takes the whole thickness over a part of its length and half of it
/// over the rest is written (573317, 573318 and 573378), and so is a wall whose top
/// or base is stepped, whatever its cuts (573324; `rac_advanced`'s 144344).
fn cut_through_end(wall: &WallBox, stands: &WallPrism, triangles: &[Triangle]) -> bool {
    if !stands.level {
        return false;
    }
    let (low, high) = span(corners(triangles).map(|p| p[2]));
    let normal = |&(a, b, c): &Triangle| cross(sub(b, a), sub(c, a));
    let area = |triangle: &Triangle| {
        let normal = normal(triangle);
        dot(normal, normal).sqrt() / 2.0
    };
    // The faces of the cuts that look up or down: triangles that share a corner.
    let level: Vec<Triangle> = triangles
        .iter()
        .filter(|triangle| {
            normal(triangle)[2].abs() >= LEVEL_COSINE * 2.0 * area(triangle)
                && !same(triangle.0[2], low)
                && !same(triangle.0[2], high)
        })
        .copied()
        .collect();
    if level.len() > MOST_LEVEL_TRIANGLES {
        return false;
    }
    let mut faces: Vec<Vec<Triangle>> = Vec::new();
    for triangle in level {
        let mut face = vec![triangle];
        faces.retain_mut(|other| {
            let touches = corners(&[triangle])
                .any(|p| corners(other).any(|q| (0..3).all(|axis| same(p[axis], q[axis]))));
            if touches {
                face.append(other);
            }
            !touches
        });
        faces.push(face);
    }
    let half = wall.half_width;
    faces.iter().any(|face| {
        // Where the cut runs along the wall, on its right face and on its left.
        let [right, left] = [-half, half]
            .map(|side| span(corners(face).filter(|p| same(p[1], side)).map(|p| p[0])));
        let out_of_start = same(right.0, stands.start[0])
            && same(left.0, stands.start[1])
            && same(right.1, left.1);
        let out_of_end =
            same(right.1, stands.end[0]) && same(left.1, stands.end[1]) && same(right.0, left.0);
        let covered: f64 = face.iter().map(area).sum();
        let whole = (right.1 - right.0 + left.1 - left.0) * half;
        (out_of_start || out_of_end) && whole.is_finite() && covered >= WHOLE_FACE * whole
    })
}

fn same_volume(held: f64, volume: f64) -> bool {
    (held - volume).abs() <= SAME_VOLUME * volume
}

fn corners(triangles: &[Triangle]) -> impl Iterator<Item = [f64; 3]> + '_ {
    triangles.iter().flat_map(|&(a, b, c)| [a, b, c])
}

/// Whether the body the wall is drawn as is one piece with the mesh's volume and
/// its extents.
fn drawn_as(
    model: &IfcModel,
    index: usize,
    wall: &WallBox,
    triangles: &[Triangle],
    volume: f64,
) -> bool {
    let Some(entity) = model.entities.get(index) else {
        return false;
    };
    if let IfcEntity::BuildingElement {
        solid_shape: Some(SolidShape::Compound(pieces)),
        ..
    } = entity
    {
        if pieces.len() > 1 {
            return false;
        }
    }
    let Some(drawn) = drawn_triangles(model, index, wall) else {
        return false;
    };
    let held: f64 = drawn
        .iter()
        .map(|&(a, b, c)| dot(a, cross(b, c)))
        .sum::<f64>()
        / 6.0;
    same_volume(held.abs(), volume)
        && (0..3).all(|axis| {
            let (low, high) = span(corners(triangles).map(|p| p[axis]));
            let (from, to) = span(corners(&drawn).map(|p| p[axis]));
            same(low, from) && same(high, to)
        })
}

/// The body the wall at `index` is drawn as, in the wall's own axes.
fn drawn_triangles(model: &IfcModel, index: usize, wall: &WallBox) -> Option<Vec<Triangle>> {
    let entity = model.entities.get(index)?;
    let body = element_body(entity, &model.representation_maps).and_then(body_mesh)?;
    let at = |i: u32| {
        body.vertices
            .get(i as usize)
            .map(|p| wall.local(wall.placement.apply(*p)))
    };
    body.triangles
        .iter()
        .map(|&[a, b, c]| Some((at(a)?, at(b)?, at(c)?)))
        .collect()
}

/// Where `triangles`, the mesh of `wall` in the wall's own axes, stand it: none
/// where a side is not upright, an end is not straight, or one that is not the
/// box's is not one whole face.
fn prism(wall: &WallBox, triangles: &[Triangle]) -> Option<WallPrism> {
    let corners = || corners(triangles);
    let half = wall.half_width;
    // Where the two faces start and end along the wall: the ends run straight
    // between them.
    let on_right = span(corners().filter(|p| same(p[1], -half)).map(|p| p[0]));
    let on_left = span(corners().filter(|p| same(p[1], half)).map(|p| p[0]));
    let (low, high) = span(corners().map(|p| p[2]));
    let start = [on_right.0, on_left.0].map(|at| settled(at, -wall.half_length));
    let end = [on_right.1, on_left.1].map(|at| settled(at, wall.half_length));
    let heights = [settled(low, 0.0), settled(high, wall.height)];
    let at =
        |line: [f64; 2], p: [f64; 3]| line[0] + (p[1] + half) / (2.0 * half) * (line[1] - line[0]);
    if corners().any(|p| p[0] < at(start, p) - SAME_FEET || p[0] > at(end, p) + SAME_FEET) {
        return None;
    }
    let mut on_start = 0.0;
    let mut on_end = 0.0;
    let (mut on_base, mut on_top) = (0.0, 0.0);
    for &(a, b, c) in triangles {
        let normal = cross(sub(b, a), sub(c, a));
        let doubled = dot(normal, normal).sqrt();
        let rise = normal[2].abs();
        if rise > UPRIGHT_COSINE * doubled {
            if rise < LEVEL_COSINE * doubled {
                return None;
            }
            if same(a[2], low) {
                on_base += doubled / 2.0;
            } else if same(a[2], high) {
                on_top += doubled / 2.0;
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
    let whole = |line: [f64; 2], boxed: f64, held: f64| {
        line == [boxed; 2]
            || held >= WHOLE_FACE * (line[1] - line[0]).hypot(2.0 * half) * (high - low)
    };
    let along = (end[0] - start[0] + end[1] - start[1]) / 2.0;
    let plan = WHOLE_FACE * along * 2.0 * half;
    (whole(start, -wall.half_length, on_start) && whole(end, wall.half_length, on_end)).then_some(
        WallPrism {
            start,
            end,
            heights,
            level: on_base >= plan && on_top >= plan,
        },
    )
}

/// Stand each wall of `found`, an index into the entities and what [`read`]
/// gave for it, where its mesh does, and say so in its record's properties. The
/// wall keeps its placement, which its openings are placed by, and its
/// quantities, which the mesh gives already (RE-388).
pub(super) fn stand(model: &mut IfcModel, found: &[(usize, WallPrism)]) {
    for (index, stands) in found {
        let Some(wall) = WallBox::of(model, *index).filter(|wall| wall.boxed) else {
            continue;
        };
        let Some(IfcEntity::BuildingElement {
            extrusion: Some(body),
            solid_shape,
            property_set: Some(own),
            ..
        }) = model.entities.get_mut(*index)
        else {
            continue;
        };
        let half = wall.half_width;
        let outline = (!stands.plan_is_box(&wall)).then(|| ProfileDef::ArbitraryClosed {
            points: vec![
                wall.plan_point(stands.start[0], -half),
                wall.plan_point(stands.end[0], -half),
                wall.plan_point(stands.end[1], half),
                wall.plan_point(stands.start[1], half),
            ],
        });
        let [base, top] = stands.heights;
        if base == 0.0 {
            body.height_feet = top;
            body.profile_override = outline;
            *solid_shape = None;
        } else {
            *solid_shape = Some(SolidShape::PlacedExtrusion {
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
        // Why the box kept its ends or its base no longer holds: the mesh gives
        // both. Nor does what a body that was no plain box was cut at.
        own.properties.retain(|property| {
            property.name != WALL_END_REFUSAL_PROPERTY
                && property.name != WALL_BASE_REFUSAL_PROPERTY
                && (wall.plain || !BUILT_WALL_PROPERTIES.contains(&property.name.as_str()))
        });
        own.properties.push(Property {
            name: BODY_ENDS_SOURCE_PROPERTY.into(),
            value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
        });
    }
}
