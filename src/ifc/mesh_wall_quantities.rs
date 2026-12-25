//! A wall's quantities from the mesh Revit saved for it (#1046, RE-388).
//!
//! The mesh Revit saves for a wall is its solid as Revit last drew it, joined
//! to the walls beside it and cut by what it hosts, and revit-ifc's
//! `PropertyUtil.CreateWallBaseQuantities` (CLEANROOM.md source 5) writes the
//! wall's quantities from that solid: `NetVolume` its volume, `NetSideArea`
//! the area of its largest vertical face, less that face's holes,
//! `GrossSideArea` the area inside the outer loop of such a face, and
//! `GrossVolume` the wall type's width times the `GrossSideArea`.
//! [`wall_mesh_quantities`] reads them from the mesh where it can be trusted to
//! be the solid: every face a plane, the faces one closed surface wound one
//! way, all in one piece. Revit's export writes the volume of every such wall
//! and the other three only of some (on the BIM4LCA office as built, 26 of 581
//! walls with quantities have a `NetVolume` and nothing else), and nothing in
//! the mesh tells them apart but that none of those 26 is a plain prism: each
//! has five or more vertical faces. So the areas are given of a wall with no
//! more than four (its two sides and its two ends), or of one with more whose
//! mesh is a vertical prism less the openings rvt-rs cuts in it, at least one
//! of them and every vertical face beyond the four a jamb of one of them, and
//! whose base is not attached (#1046: among Revit's own bodies of the BIM4LCA
//! office as built and at building permit, 170 of 175 such walls have the full
//! set and the 5 that do not all have an attached base, where 26 prisms with
//! one keep it; a wall with no opening keeps the four-face gate, as the two
//! such walls of the BIM4LCA housing with more have a `NetVolume` alone), and a
//! gross area only where the two largest vertical faces, the sides, face
//! opposite ways and agree on it, the one case in which Revit's choice between
//! them cannot matter.

use crate::native_saved_mesh::Primitive;
use crate::vector_math::{cross, distance, dot, sub};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Points this close, feet, are one vertex.
const WELD_FEET: f64 = 1e-6;

/// How far apart, feet, two corners of a saved mesh may lie and be one: 0.03 mm. Revit saves
/// them in single precision, and at an angle to the model's axes two faces can each round the
/// corner they share its own way.
const SHARED_CORNER_FEET: f64 = 1e-4;

/// The cosine of the angle between the normals of two triangles of one face
/// must be at least this for the face to be a plane.
const FLAT_COSINE: f64 = 1.0 - 1e-9;

/// A face whose normal is this close to horizontal, in the component along
/// the vertical, is vertical.
const VERTICAL_TOLERANCE: f64 = 1e-6;

/// How far apart, relative, the outer-loop areas of a wall's two sides may be
/// and still be one area.
const SIDES_AGREE: f64 = 1e-5;

/// More vertical faces than this and the wall is given no area, unless its mesh
/// is a vertical prism less the openings cut in it, at least one of them and
/// every face beyond the four a jamb of one of them, and its base is not
/// attached: Revit's export writes the areas and the gross volume of a wall of a
/// plain prism's plan and of others, and the walls it writes only a volume of
/// all have five or more.
const MAX_VERTICAL_FACES: usize = 4;

/// How close to the vertical a face's normal must be for the face to be
/// horizontal, and so a wall's top, base or the head or sill of an opening,
/// rather than sloped.
const HORIZONTAL_TOLERANCE: f64 = 1e-6;

/// How far, feet, a face's height may lie from an opening's top or bottom and
/// still be the one that face makes, and how far an opening may fall short of
/// spanning it: the saved corners are single precision and the opening is
/// placed by its own record.
const OPENING_TOLERANCE_FEET: f64 = 0.01;

/// The direction of a wall's own axes in its plan: the turn of its x axis
/// about the vertical, radians.
#[derive(Debug, Clone, Copy)]
pub(super) struct WallFrame {
    pub turn: f64,
}

/// An opening cut in a wall, as the writer emits it: the plan corners of its
/// rectangle and the heights it spans, feet. The corners, not their world box,
/// so that its extent in a wall's frame is exact at any turn of the wall, as
/// long as the opening is turned with it (#1046).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct OpeningBox {
    pub corners: [[f64; 2]; 4],
    pub heights: [f64; 2],
}

impl OpeningBox {
    /// Its extent along the wall, to the wall's left and up, in `frame`.
    fn in_frame(&self, frame: &WallFrame) -> ([f64; 2], [f64; 2], [f64; 2]) {
        let (along, left) = plan_ranges(frame, self.corners.into_iter());
        (along, left, self.heights)
    }
}

/// The quantities a wall's mesh gives, in feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct WallMeshQuantities {
    /// The volume of the mesh, cubic feet.
    pub net_volume: f64,
    /// The areas of its sides, where it has no more than four vertical faces,
    /// or where it is a vertical prism less the openings cut in it, at least
    /// one of them and every face beyond the four a jamb of one of them, and
    /// its base is not attached.
    pub sides: Option<WallSideAreas>,
    /// Whether it has a sloped face and a mitred end: Revit's export gives such a wall of one
    /// layer a volume and no areas (RE-569).
    pub sloped_and_mitred: bool,
    /// Whether it has a level face between its foot and its top, at neither the head nor the sill
    /// of an opening (RE-621).
    pub notched: bool,
    /// How long the mesh is along the wall's own axis and across it, feet.
    pub plan_feet: [f64; 2],
    /// The area of its level faces at its top or at its base, whichever is more, square feet.
    pub plan_area: f64,
    /// The vertical span of the mesh, from its lowest corner to its highest,
    /// feet. It is the `Height` Revit's export writes, to the single
    /// precision of the saved corners, which is too coarse to write (RE-388),
    /// so it only confirms a height read elsewhere (RE-405).
    pub height_feet: f64,
}

/// The areas of a wall's sides, square feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct WallSideAreas {
    /// The area of the largest vertical face, its holes taken out.
    pub net: f64,
    /// The same with its holes: where no vertical face has one it's the same area (RE-569), and
    /// else the area inside the outer loop of the wall's two sides, where both agree and the wall
    /// has no recess (RE-620).
    pub gross: Option<f64>,
}

pub(super) type Triangle = ([f64; 3], [f64; 3], [f64; 3]);

/// One flat vertical face: its area, the area inside its outer loop (nan where
/// its boundary does not close into loops one way each) and its horizontal
/// unit normal.
#[derive(Debug, Clone, Copy)]
struct Side {
    net: f64,
    gross: f64,
    normal: [f64; 2],
}

impl Side {
    /// The cosine of the angle between its normal and `other`'s.
    fn cosine(&self, other: &Side) -> f64 {
        self.normal[0] * other.normal[0] + self.normal[1] * other.normal[1]
    }
}

/// The triangles of `primitive` wound as its normals point, with none that has
/// no area; none where a corner is not there or not finite.
pub(super) fn oriented(primitive: &Primitive) -> Option<Vec<Triangle>> {
    let mut out = Vec::with_capacity(primitive.triangles.len());
    for triangle in &primitive.triangles {
        let corners = triangle.map(|i| primitive.vertices.get(i as usize).copied());
        let [Some(a), Some(mut b), Some(mut c)] = corners else {
            return None;
        };
        if !a.iter().chain(&b).chain(&c).all(|x| x.is_finite()) {
            return None;
        }
        let normal = cross(sub(b, a), sub(c, a));
        if dot(normal, normal).sqrt() < 1e-12 {
            continue;
        }
        if primitive.normals.len() == primitive.vertices.len() {
            let outward = triangle.iter().fold([0.0; 3], |sum, i| {
                let n = primitive
                    .normals
                    .get(*i as usize)
                    .copied()
                    .unwrap_or([0.0; 3]);
                [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]]
            });
            if dot(normal, outward) < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
        }
        out.push((a, b, c));
    }
    Some(out)
}

/// The unit normal of a face made of `triangles` where they all have it, or
/// none where the face is not a plane (or has no triangle).
fn flat_normal(triangles: &[Triangle]) -> Option<[f64; 3]> {
    let mut first: Option<[f64; 3]> = None;
    for (a, b, c) in triangles {
        let normal = cross(sub(*b, *a), sub(*c, *a));
        let length = dot(normal, normal).sqrt();
        let unit = [normal[0] / length, normal[1] / length, normal[2] / length];
        match first {
            None => first = Some(unit),
            Some(seen) if dot(seen, unit) < FLAT_COSINE => return None,
            Some(_) => {}
        }
    }
    first
}

fn area(triangle: &Triangle) -> f64 {
    let (a, b, c) = triangle;
    let n = cross(sub(*b, *a), sub(*c, *a));
    dot(n, n).sqrt() / 2.0
}

/// The area inside the outer loop of the boundary of one face's `triangles`
/// (corners welded), seen along the horizontal unit normal `n`, or nan where
/// the boundary is not made of loops, each vertex left once.
fn outer_loop_area(triangles: &[Triangle], n: [f64; 2]) -> f64 {
    let mut ids: HashMap<[i64; 3], u32> = HashMap::new();
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut edges: HashSet<(u32, u32)> = HashSet::new();
    for (a, b, c) in triangles {
        let mut corner = |p: &[f64; 3]| {
            let key = (*p).map(|x| (x / WELD_FEET).round() as i64);
            *ids.entry(key).or_insert_with(|| {
                points.push(*p);
                (points.len() - 1) as u32
            })
        };
        let (ia, ib, ic) = (corner(a), corner(b), corner(c));
        for edge in [(ia, ib), (ib, ic), (ic, ia)] {
            edges.insert(edge);
        }
    }
    let mut next: HashMap<u32, u32> = HashMap::new();
    for &(from, to) in &edges {
        if !edges.contains(&(to, from)) && next.insert(from, to).is_some() {
            return f64::NAN;
        }
    }
    let along = [-n[1], n[0]];
    let plane = |i: u32| {
        let p = points[i as usize];
        (p[0] * along[0] + p[1] * along[1], p[2])
    };
    let mut seen: HashSet<u32> = HashSet::new();
    let mut outer = 0.0f64;
    // Each loop is summed from its lowest vertex. `next` yields its keys in
    // another order in every export, and a loop summed from another vertex
    // adds the same terms in another order: the area moved in its last bits
    // between two exports of one file (#1862).
    let mut starts: Vec<u32> = next.keys().copied().collect();
    starts.sort_unstable();
    for start in starts {
        if seen.contains(&start) {
            continue;
        }
        let mut sum = 0.0;
        let mut at = start;
        loop {
            seen.insert(at);
            let Some(&to) = next.get(&at) else {
                return f64::NAN;
            };
            let ((u0, v0), (u1, v1)) = (plane(at), plane(to));
            sum += u0 * v1 - u1 * v0;
            at = to;
            if at == start {
                break;
            }
            if seen.contains(&at) {
                return f64::NAN;
            }
        }
        outer = outer.max(sum.abs() / 2.0);
    }
    if outer == 0.0 { f64::NAN } else { outer }
}

/// A closed piece of a surface: the volume it holds, cubic feet, below 0 where it's wound
/// inwards, and the two ends of its box.
#[derive(Debug, Clone, Copy)]
pub(super) struct ClosedPiece {
    pub volume: f64,
    pub low: [f64; 3],
    pub high: [f64; 3],
}

/// The volume, cubic feet, of the closed surface `triangles` make, wound one
/// way with their corners welded and in one piece, or none: no [`closed_pieces`],
/// two or more pieces, or no volume at all.
pub(super) fn one_piece_volume(triangles: &[Triangle]) -> Option<f64> {
    let volume = match closed_pieces(triangles)?.as_slice() {
        [piece] => piece.volume.abs(),
        _ => return None,
    };
    (volume.is_finite() && volume > 0.0).then_some(volume)
}

/// `triangles` as they are where their surface is closed, and else with each corner that
/// lies within [`SHARED_CORNER_FEET`] of an earlier one moved onto it (RE-593).
pub(super) fn with_shared_corners(triangles: Vec<Triangle>) -> Vec<Triangle> {
    if closed_pieces(&triangles).is_some() {
        return triangles;
    }
    let mut held: HashMap<[i64; 3], Vec<[f64; 3]>> = HashMap::new();
    let mut shared = |p: [f64; 3]| {
        let [x, y, z] = p.map(|x| (x / SHARED_CORNER_FEET).floor() as i64);
        let near = (0..27).find_map(|i| {
            // A corner of a hostile file can be in the last cell there is.
            let beside = [(x, i % 3), (y, i / 3 % 3), (z, i / 9)]
                .map(|(cell, step)| cell.saturating_add(step - 1));
            let corners = held.get(&beside)?;
            corners
                .iter()
                .find(|q| distance(**q, p) <= SHARED_CORNER_FEET)
                .copied()
        });
        near.unwrap_or_else(|| {
            held.entry([x, y, z]).or_default().push(p);
            p
        })
    };
    triangles
        .into_iter()
        .map(|(a, b, c)| (shared(a), shared(b), shared(c)))
        .collect()
}

/// The closed pieces of the surface `triangles` make, wound one way with their corners
/// welded, or none: an edge no other triangle shares, one three share, or two triangles
/// that wind the same way along an edge.
pub(super) fn closed_pieces(triangles: &[Triangle]) -> Option<Vec<ClosedPiece>> {
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let mut centre = [0.0; 3];
    let mut count = 0.0;
    let mut corners: Vec<[usize; 3]> = Vec::with_capacity(triangles.len());
    for (a, b, c) in triangles {
        let mut id = [0usize; 3];
        for (slot, p) in id.iter_mut().zip([a, b, c]) {
            let key = (*p).map(|x| (x / WELD_FEET).round() as i64);
            let next = ids.len();
            *slot = *ids.entry(key).or_insert(next);
            for (total, x) in centre.iter_mut().zip(p) {
                *total += x;
            }
            count += 1.0;
        }
        corners.push(id);
    }
    if triangles.is_empty() {
        return None;
    }
    centre = centre.map(|sum| sum / count);
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let whole = |[ia, ib, ic]: [usize; 3]| ia != ib && ib != ic && ic != ia;
    let mut edges: HashMap<(usize, usize), u32> = HashMap::new();
    for &[ia, ib, ic] in corners.iter().filter(|id| whole(**id)) {
        for edge in [(ia, ib), (ib, ic), (ic, ia)] {
            *edges.entry(edge).or_insert(0) += 1;
            let (ra, rb) = (find(&mut parent, edge.0), find(&mut parent, edge.1));
            if ra != rb {
                parent[ra] = rb;
            }
        }
    }
    if edges.is_empty()
        || edges
            .iter()
            .any(|(&(from, to), &seen)| seen != 1 || edges.get(&(to, from)) != Some(&1))
    {
        return None;
    }
    let mut pieces: BTreeMap<usize, ClosedPiece> = BTreeMap::new();
    for ((a, b, c), id) in triangles.iter().zip(&corners) {
        if !whole(*id) {
            continue;
        }
        let piece = pieces
            .entry(find(&mut parent, id[0]))
            .or_insert(ClosedPiece {
                volume: 0.0,
                low: *a,
                high: *a,
            });
        piece.volume += dot(sub(*a, centre), cross(sub(*b, centre), sub(*c, centre)));
        for p in [a, b, c] {
            for (axis, &x) in p.iter().enumerate() {
                piece.low[axis] = piece.low[axis].min(x);
                piece.high[axis] = piece.high[axis].max(x);
            }
        }
    }
    let mut pieces: Vec<ClosedPiece> = pieces.into_values().collect();
    for piece in &mut pieces {
        piece.volume /= 6.0;
    }
    Some(pieces)
}

/// The gross side area of the wall whose two largest vertical faces are
/// `first` and `second`: the area inside their outer loops where they face
/// opposite ways and agree on it.
fn agreeing_gross(first: &Side, second: &Side) -> Option<f64> {
    let opposite = first.normal[0] * second.normal[0] + first.normal[1] * second.normal[1] < -0.999;
    let (a, b) = (first.gross, second.gross);
    (opposite && a.is_finite() && b.is_finite() && (a - b).abs() <= SIDES_AGREE * a.max(b))
        .then_some(a.max(b))
}

/// How far a horizontal face may lie from a wall's top or base and be at it, feet.
const SAME_PLANE_FEET: f64 = 1e-3;

/// How far the cosine between two faces may be from 0 or 1 for them to stand square or parallel.
const SQUARE_COSINE: f64 = 1e-3;

/// Whether a vertical face stands neither along the wall nor square to it, as a mitred end does.
fn mitred(sides: &[Side]) -> bool {
    let largest = sides.iter().max_by(|x, y| x.net.total_cmp(&y.net));
    largest.is_some_and(|largest| {
        sides
            .iter()
            .map(|side| side.cosine(largest).abs())
            .any(|cosine| cosine > SQUARE_COSINE && cosine < 1.0 - SQUARE_COSINE)
    })
}

/// The areas of the wall whose vertical faces are `sides`, or none where it has
/// more than [`MAX_VERTICAL_FACES`] or none.
fn side_areas(sides: &mut [Side]) -> Option<WallSideAreas> {
    if sides.len() > MAX_VERTICAL_FACES {
        return None;
    }
    largest_side_areas(sides)
}

/// Whether a vertical face has a hole, or loops that aren't read.
fn holes(sides: &[Side]) -> bool {
    !sides
        .iter()
        .all(|side| (side.gross - side.net).abs() <= SIDES_AGREE * side.net)
}

/// Whether a third vertical face stands parallel to the largest, as the back of a recess does.
/// Some of Revit's exporters, 24.0 to 24.2.0 among them, take the gross area of one face. Others,
/// before and after them, add up those of all the faces that look the same way, so they count a
/// recess twice (RE-620).
fn recessed(sides: &[Side]) -> bool {
    let parallel = |largest: &Side| {
        let along = |side: &&Side| side.cosine(largest).abs() > 1.0 - SQUARE_COSINE;
        sides.iter().filter(along).count()
    };
    sides.first().is_some_and(|largest| parallel(largest) > 2)
}

/// The areas of the wall whose vertical faces are `sides`: its largest face
/// less its holes, and with them ([`WallSideAreas::gross`]).
fn largest_side_areas(sides: &mut [Side]) -> Option<WallSideAreas> {
    sides.sort_by(|x, y| y.net.total_cmp(&x.net));
    let largest = sides.first()?;
    let gross = if !holes(sides) {
        Some(largest.net)
    } else if recessed(sides) {
        None
    } else {
        sides
            .get(1)
            .and_then(|second| agreeing_gross(largest, second))
    };
    Some(WallSideAreas {
        net: largest.net,
        gross,
    })
}

/// The quantities the saved mesh of a wall gives, or none where its faces are
/// not all planes or they are not one closed piece wound one way. `frame` is
/// the direction of the wall's own axes, `openings` the boxes of the openings
/// cut in it, at least one of which the areas of a prism less its
/// openings need, and `base_attached` whether its base is joined to a roof,
/// floor or footing, which is what those areas need (#1046).
pub(super) fn wall_mesh_quantities(
    primitives: &[Primitive],
    frame: &WallFrame,
    openings: &[OpeningBox],
    base_attached: bool,
) -> Option<WallMeshQuantities> {
    let mut every: Vec<Triangle> = Vec::new();
    let mut sides: Vec<Side> = Vec::new();
    // #1046: each horizontal face, its height and its extent along the wall and
    // to its left, each vertical face's extent the same way and its height, and
    // whether any face is sloped.
    let mut horizontal: Vec<(f64, [f64; 2], [f64; 2])> = Vec::new();
    let mut vertical: Vec<([f64; 2], [f64; 2], [f64; 2])> = Vec::new();
    // RE-569: the height and the area of each horizontal face.
    let mut level: Vec<(f64, f64)> = Vec::new();
    let mut sloped = false;
    for primitive in primitives {
        let triangles = oriented(primitive)?;
        if triangles.is_empty() {
            continue;
        }
        let unit = flat_normal(&triangles)?;
        if unit[2].abs() <= VERTICAL_TOLERANCE {
            let length = unit[0].hypot(unit[1]);
            let normal = [unit[0] / length, unit[1] / length];
            sides.push(Side {
                net: triangles.iter().map(area).sum(),
                gross: outer_loop_area(&triangles, normal),
                normal,
            });
            let (along, left) = plan_ranges(
                frame,
                triangles
                    .iter()
                    .flat_map(|&(a, b, c)| [a, b, c])
                    .map(|point| [point[0], point[1]]),
            );
            vertical.push((along, left, z_range(&triangles)));
        } else if unit[2].abs() >= 1.0 - HORIZONTAL_TOLERANCE {
            let height = triangles.first()?.0[2];
            let (along, left) = plan_ranges(
                frame,
                triangles
                    .iter()
                    .flat_map(|&(a, b, c)| [a, b, c])
                    .map(|point| [point[0], point[1]]),
            );
            horizontal.push((height, along, left));
            level.push((height, triangles.iter().map(area).sum()));
        } else {
            sloped = true;
        }
        every.extend(triangles);
    }
    let net_volume = one_piece_volume(&every)?;
    let (low, high) = every
        .iter()
        .flat_map(|(a, b, c)| [a[2], b[2], c[2]])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), z| {
            (low.min(z), high.max(z))
        });
    let mut found = side_areas(&mut sides);
    if found.is_none()
        && !base_attached
        && !openings.is_empty()
        && jambs_explain(&vertical, frame, openings)
        && prism_less_openings(&horizontal, sloped, frame, openings, low, high)
    {
        found = largest_side_areas(&mut sides);
    }
    let corners = every.iter().flat_map(|&(a, b, c)| [a, b, c]);
    let (along, left) = plan_ranges(frame, corners.map(|point| [point[0], point[1]]));
    let end_area = |end: f64| -> f64 {
        level
            .iter()
            .filter(|(height, _)| (height - end).abs() <= SAME_PLANE_FEET)
            .map(|(_, area)| area)
            .sum()
    };
    Some(WallMeshQuantities {
        net_volume,
        sides: found,
        sloped_and_mitred: sloped && mitred(&sides),
        notched: notched(horizontal.iter().map(|face| face.0), openings, low, high),
        plan_feet: [along[1] - along[0], left[1] - left[0]],
        plan_area: end_area(low).max(end_area(high)),
        height_feet: high - low,
    })
}

/// The extent, feet, of the plan points `points` along the wall's axis and to
/// its left, in `frame`'s frame.
fn plan_ranges(frame: &WallFrame, points: impl Iterator<Item = [f64; 2]>) -> ([f64; 2], [f64; 2]) {
    let (sin, cos) = frame.turn.sin_cos();
    let (axis, left) = ([cos, sin], [-sin, cos]);
    let mut along = [f64::INFINITY, f64::NEG_INFINITY];
    let mut offset = [f64::INFINITY, f64::NEG_INFINITY];
    for [x, y] in points {
        let along_it = x * axis[0] + y * axis[1];
        let left_it = x * left[0] + y * left[1];
        along = [along[0].min(along_it), along[1].max(along_it)];
        offset = [offset[0].min(left_it), offset[1].max(left_it)];
    }
    (along, offset)
}

/// The lowest and highest point, feet, of the corners of `triangles`.
fn z_range(triangles: &[Triangle]) -> [f64; 2] {
    let (low, high) = triangles
        .iter()
        .flat_map(|&(a, b, c)| [a[2], b[2], c[2]])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), z| {
            (low.min(z), high.max(z))
        });
    [low, high]
}

/// Whether `inner` lies within `outer`, to [`OPENING_TOLERANCE_FEET`].
fn covers(outer: [f64; 2], inner: [f64; 2]) -> bool {
    inner[0] >= outer[0] - OPENING_TOLERANCE_FEET && inner[1] <= outer[1] + OPENING_TOLERANCE_FEET
}

/// Whether the wall whose mesh has the horizontal faces `horizontal`, each its
/// height and its extent along the wall and to its left, and no sloped face is a
/// vertical prism less `openings`, each an opening cut in it: every such face strictly
/// between `low` and `high` (the mesh's lowest and highest point) is the top or the
/// bottom of an opening that spans it along the wall and across it.
fn prism_less_openings(
    horizontal: &[(f64, [f64; 2], [f64; 2])],
    sloped: bool,
    frame: &WallFrame,
    openings: &[OpeningBox],
    low: f64,
    high: f64,
) -> bool {
    if sloped {
        return false;
    }
    let boxes: Vec<([f64; 2], [f64; 2], [f64; 2])> = openings
        .iter()
        .map(|opening| opening.in_frame(frame))
        .collect();
    horizontal.iter().all(|(height, along, left)| {
        *height <= low + OPENING_TOLERANCE_FEET
            || *height >= high - OPENING_TOLERANCE_FEET
            || boxes.iter().any(|(opening_along, opening_left, up)| {
                covers(*opening_along, *along)
                    && covers(*opening_left, *left)
                    && ((up[0] - height).abs() <= OPENING_TOLERANCE_FEET
                        || (up[1] - height).abs() <= OPENING_TOLERANCE_FEET)
            })
    })
}

/// Whether one of the level faces at `heights` lies between `low` and `high`, the foot and the top
/// of the wall, at neither the head nor the sill of one of `openings`. A face can go on past the
/// opening: Revit takes away the stub of wall between one and a joined wall.
fn notched(
    mut heights: impl Iterator<Item = f64>,
    openings: &[OpeningBox],
    low: f64,
    high: f64,
) -> bool {
    let at = |height: f64, end: f64| (height - end).abs() <= OPENING_TOLERANCE_FEET;
    heights.any(|height| {
        let mut ends = openings.iter().flat_map(|opening| opening.heights);
        !at(height, low) && !at(height, high) && !ends.any(|end| at(height, end))
    })
}

/// Whether every vertical face of the wall beyond the four a prism has is a
/// jamb of one of `openings`, each an opening cut in it:
/// a face whose extent along the wall, extent to its left and height all lie
/// within one opening's box. A wall with no opening has no such face, so it
/// keeps the four-face gate (#1046).
fn jambs_explain(
    vertical: &[([f64; 2], [f64; 2], [f64; 2])],
    frame: &WallFrame,
    openings: &[OpeningBox],
) -> bool {
    let boxes: Vec<([f64; 2], [f64; 2], [f64; 2])> = openings
        .iter()
        .map(|opening| opening.in_frame(frame))
        .collect();
    let beyond = vertical
        .iter()
        .filter(|(along, left, up)| {
            !boxes
                .iter()
                .any(|(opening_along, opening_left, opening_up)| {
                    covers(*opening_along, *along)
                        && covers(*opening_left, *left)
                        && up[0] >= opening_up[0] - OPENING_TOLERANCE_FEET
                        && up[1] <= opening_up[1] + OPENING_TOLERANCE_FEET
                })
        })
        .count();
    beyond <= MAX_VERTICAL_FACES
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat face of four corners, its normal on every vertex.
    fn quad(corners: [[f64; 3]; 4], normal: [f64; 3]) -> Primitive {
        Primitive {
            source_owner_id: None,
            object_index: 0,
            face_tag: 0,
            render_style_id: 0,
            material_id: None,
            vertices: corners.to_vec(),
            normals: vec![normal; 4],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
            hidden: false,
            filtered: false,
            regions: Vec::new(),
        }
    }

    /// The six faces of a wall `length` long on x, `thickness` on y and `height`
    /// on z with a corner at `origin`, each with its outward normal.
    fn wall(origin: [f64; 3], length: f64, thickness: f64, height: f64) -> Vec<Primitive> {
        let [x0, y0, z0] = origin;
        let (x1, y1, z1) = (x0 + length, y0 + thickness, z0 + height);
        vec![
            quad(
                [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]],
                [0.0, 0.0, -1.0],
            ),
            quad(
                [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
                [0.0, 0.0, 1.0],
            ),
            quad(
                [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]],
                [0.0, -1.0, 0.0],
            ),
            quad(
                [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
                [0.0, 1.0, 0.0],
            ),
            quad(
                [[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]],
                [-1.0, 0.0, 0.0],
            ),
            quad(
                [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
                [1.0, 0.0, 0.0],
            ),
        ]
    }

    /// The frame of a wall lying on the model's axes: the frame every wall the
    /// tests build is in.
    fn on_the_axes() -> WallFrame {
        WallFrame { turn: 0.0 }
    }

    /// The opening of the world box `[min_x, min_y, min_z, max_x, max_y,
    /// max_z]`, a rectangle on the model's axes.
    fn on_axes(world: [f64; 6]) -> OpeningBox {
        OpeningBox {
            corners: [
                [world[0], world[1]],
                [world[3], world[1]],
                [world[3], world[4]],
                [world[0], world[4]],
            ],
            heights: [world[2], world[5]],
        }
    }

    #[test]
    fn a_plain_wall_gives_its_volume_and_its_sides() {
        let found = wall_mesh_quantities(
            &wall([100.0, 200.0, 190.0], 10.0, 1.0, 8.0),
            &on_the_axes(),
            &[],
            false,
        )
        .unwrap();
        assert!((found.net_volume - 80.0).abs() < 1e-9);
        assert!((found.height_feet - 8.0).abs() < 1e-9);
        let sides = found.sides.unwrap();
        assert!((sides.net - 80.0).abs() < 1e-9);
        assert!((sides.gross.unwrap() - 80.0).abs() < 1e-9);
    }

    #[test]
    fn a_wall_missing_a_face_gives_nothing() {
        let mut faces = wall([0.0, 0.0, 0.0], 10.0, 1.0, 8.0);
        faces.remove(1);
        assert_eq!(
            wall_mesh_quantities(&faces, &on_the_axes(), &[], false),
            None
        );
    }

    #[test]
    fn two_walls_in_one_mesh_give_nothing() {
        let mut faces = wall([0.0, 0.0, 0.0], 10.0, 1.0, 8.0);
        faces.extend(wall([50.0, 0.0, 0.0], 10.0, 1.0, 8.0));
        assert_eq!(
            wall_mesh_quantities(&faces, &on_the_axes(), &[], false),
            None
        );
    }

    #[test]
    fn a_face_that_is_not_a_plane_gives_nothing() {
        let mut faces = wall([0.0, 0.0, 0.0], 10.0, 1.0, 8.0);
        // One corner of the front face lifted out of its plane.
        faces[2].vertices[2] = [10.0, -0.3, 8.0];
        assert_eq!(
            wall_mesh_quantities(&faces, &on_the_axes(), &[], false),
            None
        );
    }

    #[test]
    fn nothing_at_all_gives_nothing() {
        assert_eq!(wall_mesh_quantities(&[], &on_the_axes(), &[], false), None);
    }

    #[test]
    fn a_face_with_a_hole_has_a_gross_area_beyond_its_net() {
        // 10 by 8 with a 2 by 2 hole, in the plane y = 0, wound as one face.
        let at = |u: f64, v: f64| [u, 0.0, v];
        let vertices = vec![
            at(0.0, 0.0),
            at(10.0, 0.0),
            at(10.0, 8.0),
            at(0.0, 8.0),
            at(4.0, 3.0),
            at(6.0, 3.0),
            at(6.0, 5.0),
            at(4.0, 5.0),
        ];
        let triangles = vec![
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ];
        let face = Primitive {
            source_owner_id: None,
            object_index: 0,
            face_tag: 0,
            render_style_id: 0,
            material_id: None,
            normals: vec![[0.0, -1.0, 0.0]; vertices.len()],
            vertices,
            triangles,
            hidden: false,
            filtered: false,
            regions: Vec::new(),
        };
        let triangles = oriented(&face).unwrap();
        let net: f64 = triangles.iter().map(area).sum();
        assert!((net - 76.0).abs() < 1e-9);
        assert!((outer_loop_area(&triangles, [0.0, -1.0]) - 80.0).abs() < 1e-9);
    }

    #[test]
    fn a_wall_with_more_than_four_vertical_faces_gives_no_areas() {
        let side = |normal: [f64; 2]| Side {
            net: 80.0,
            gross: 80.0,
            normal,
        };
        let mut four = vec![
            side([0.0, -1.0]),
            side([0.0, 1.0]),
            side([-1.0, 0.0]),
            side([1.0, 0.0]),
        ];
        assert!(side_areas(&mut four).is_some());
        let mut five = four.clone();
        five.push(side([1.0, 0.0]));
        assert_eq!(side_areas(&mut five), None);
        assert_eq!(side_areas(&mut []), None);
    }

    #[test]
    fn sides_agree_only_where_they_face_apart_and_are_equal() {
        let side = |gross: f64, normal: [f64; 2]| Side {
            net: gross,
            gross,
            normal,
        };
        let front = side(80.0, [0.0, -1.0]);
        assert_eq!(agreeing_gross(&front, &side(80.0, [0.0, 1.0])), Some(80.0));
        assert_eq!(agreeing_gross(&front, &side(80.0, [0.0, -1.0])), None);
        assert_eq!(agreeing_gross(&front, &side(70.0, [0.0, 1.0])), None);
        assert_eq!(agreeing_gross(&front, &side(f64::NAN, [0.0, 1.0])), None);
    }

    #[test]
    fn a_sloped_face_is_no_prism_less_its_openings() {
        // The face the opening ends at, and the one face of the mesh that is
        // neither vertical nor horizontal.
        assert!(!prism_less_openings(
            &[(3.0, [0.0, 4.0], [0.0, 1.0])],
            true,
            &on_the_axes(),
            &[on_axes([0.0, 0.0, 0.0, 4.0, 1.0, 3.0])],
            0.0,
            8.0
        ));
    }

    #[test]
    fn a_face_no_opening_reaches_is_no_prism_less_its_openings() {
        // A step in the wall's plan: a horizontal face inside it that no
        // opening makes.
        assert!(!prism_less_openings(
            &[(3.0, [0.0, 4.0], [0.0, 1.0])],
            false,
            &on_the_axes(),
            &[],
            0.0,
            8.0
        ));
    }

    #[test]
    fn an_opening_must_span_the_face_and_end_at_its_height() {
        let face = (3.0, [0.0, 4.0], [0.0, 1.0]);
        // An opening that stops half way along the face explains none of it.
        assert!(!prism_less_openings(
            &[face],
            false,
            &on_the_axes(),
            &[on_axes([0.0, 0.0, 0.0, 2.0, 1.0, 3.0])],
            0.0,
            8.0
        ));
        // One that spans the face but stops short of its height explains none of it.
        assert!(!prism_less_openings(
            &[face],
            false,
            &on_the_axes(),
            &[on_axes([0.0, 0.0, 0.0, 4.0, 1.0, 2.5])],
            0.0,
            8.0
        ));
        // One that spans the face and ends at its height is the face's.
        assert!(prism_less_openings(
            &[face],
            false,
            &on_the_axes(),
            &[on_axes([0.0, 0.0, 0.0, 4.0, 1.0, 3.0])],
            0.0,
            8.0
        ));
    }

    #[test]
    fn a_wall_with_no_opening_has_no_jamb() {
        // Five vertical faces and nothing cut in the wall: the fifth is no
        // opening's.
        let face = ([0.0, 10.0], [0.0, 1.0], [0.0, 8.0]);
        assert!(!jambs_explain(&[face; 5], &on_the_axes(), &[]));
    }

    #[test]
    fn a_face_outside_every_opening_is_no_jamb() {
        let opening = [on_axes([0.0, 0.0, 0.0, 4.0, 1.0, 3.0])];
        // A face at the opening's edge, as tall as it and as deep as the wall.
        let jamb = ([4.0, 4.0], [0.0, 1.0], [0.0, 3.0]);
        assert!(jambs_explain(&[jamb; 5], &on_the_axes(), &opening));
        // One past the opening's edge, and one taller than the opening.
        let past = ([6.0, 6.0], [0.0, 1.0], [0.0, 3.0]);
        assert!(!jambs_explain(&[past; 5], &on_the_axes(), &opening));
        let tall = ([4.0, 4.0], [0.0, 1.0], [0.0, 8.0]);
        assert!(!jambs_explain(&[tall; 5], &on_the_axes(), &opening));
    }

    #[test]
    fn a_turned_opening_bounds_its_jambs_by_its_own_extent() {
        // A wall turned 30 degrees, and an opening 4 ft along it and 1 ft deep
        // turned with it: its world box, seen in the wall's frame, runs to
        // 4.43 ft along it, so a face 0.3 ft past the opening's end lies inside
        // the box but outside the opening.
        let frame = WallFrame {
            turn: 30f64.to_radians(),
        };
        let (sin, cos) = frame.turn.sin_cos();
        let at = |a: f64, l: f64| [a * cos - l * sin, a * sin + l * cos];
        let opening = [OpeningBox {
            corners: [at(0.0, 0.0), at(4.0, 0.0), at(4.0, 1.0), at(0.0, 1.0)],
            heights: [0.0, 3.0],
        }];
        let jamb = ([4.0, 4.0], [0.0, 1.0], [0.0, 3.0]);
        assert!(jambs_explain(&[jamb; 5], &frame, &opening));
        let past = ([4.3, 4.3], [0.0, 1.0], [0.0, 3.0]);
        assert!(!jambs_explain(&[past; 5], &frame, &opening));
    }
}
