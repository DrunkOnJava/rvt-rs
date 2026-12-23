//! The cuts of a wall of several layers, from the mesh Revit saved for it (RE-588).
//!
//! rvt-rs makes such a wall of its layers, and ends each where Revit's export ends it. It
//! doesn't know every cut: a roof, a beam or another wall can run into the wall. The saved
//! mesh has all of them, but it ends flat at a corner, where the layers end one by one. So
//! the wall is made of both ([`read`]). At each depth in the wall and each height the mesh
//! gives the runs of wall there are, and the drawn body says where the first of them starts
//! and the last one ends.
//!
//! What comes out is an extrusion across the wall for each depth over which the runs are the
//! same. Revit's export writes such a wall as an item for each layer, too.
//!
//! On the walls of five projects whose body is Revit's already the runs give that same body
//! back, on all 1,084 that are read. Of those that aren't, 104 become Revit's.

use super::IfcModel;
use super::body_geometry::{Body, Point2, body_mesh, exact_section, prism, signed_area};
use super::entities::{BrepTriangle, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::mesh_wall_ends::{
    WallBox, cut_left_out, drawn_triangles, same_volume, volume_of, wall_volume,
};
use super::mesh_wall_quantities::{Triangle, oriented};
use super::opening_voids::OpeningCutter;
use super::saved_meshes::SAVED_MESH_BODY_SOURCE;
use super::wall_columns::{WALL_CUT_SOURCE_PROPERTY, wall_prisms};
use crate::native_saved_mesh::Primitive;
use std::collections::{BTreeMap, HashMap};

/// How far apart, feet, two points may lie and be one: the bar the scorers hold a body to.
const SAME_FEET: f64 = 1e-3;

/// How far apart, feet, two heights or two lines are one while the runs are followed.
const SNAP_FEET: f64 = 1e-6;

/// How far a corner of a section may lie from the line between its neighbours and be none.
const STRAIGHT_FEET: f64 = SAME_FEET / 4.0;

/// How far apart, feet, two corners of the mesh are to be told apart: as the export's own
/// quantities weld them.
const WELD_FEET: f64 = 1e-6;

/// How far a layer may go on past the end of the mesh, in thicknesses of the wall, and at
/// least how far, feet. A corner's layers go no further than the wall they meet is thick, so
/// a mesh that ends further in than that is cut there.
const PAST_THICKNESSES: f64 = 1.5;
const LEAST_PAST_FEET: f64 = 1.0;

/// The most depths a wall is read at, and the most edges its section may have at one of them.
/// The most of a wall measured are 14 and 176.
const MOST_DEPTHS: usize = 64;
const MOST_EDGES: usize = 2048;

/// A point of a section: along the wall and up.
type Point = [f64; 2];

/// A line in a section, `along = slope · up + offset`.
#[derive(Debug, Clone, Copy)]
struct Line {
    slope: f64,
    offset: f64,
}

impl Line {
    fn upright(at: f64) -> Line {
        Line {
            slope: 0.0,
            offset: at,
        }
    }

    fn at(self, up: f64) -> f64 {
        self.slope * up + self.offset
    }
}

/// A side of a run of wall: its line in the middle of the layer, and how far that moves along
/// the wall over a foot of depth. It moves only where the layer ends on a mitre.
#[derive(Debug, Clone, Copy)]
struct Side {
    line: Line,
    lean: f64,
}

/// An edge of a section that isn't level.
struct Edge {
    low: f64,
    high: f64,
    line: Line,
    upright: bool,
}

/// A sloping edge that reaches an upright one at the end of the mesh, carried on past it: over
/// the heights of the upright one. `start` where that's the wall's start.
struct Past {
    low: f64,
    high: f64,
    line: Line,
    start: bool,
}

/// The drawn wall at one depth over a stretch of its height: where it starts and ends.
struct Stretch {
    low: f64,
    high: f64,
    ends: [Side; 2],
}

/// The runs of wall between two heights.
struct Slab {
    low: f64,
    high: f64,
    runs: Vec<[Side; 2]>,
}

/// A corner of an outline: along the wall in the middle of the layer, up, and how far it moves
/// along the wall over a foot of depth.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Corner {
    along: f64,
    up: f64,
    lean: f64,
}

/// A solid of the wall: the depths it runs between, its outline and the holes in that.
struct Piece {
    depths: [f64; 2],
    outer: Vec<Corner>,
    holes: Vec<Vec<Corner>>,
}

/// The saved mesh with its corners welded, along the wall.
struct Welded {
    corners: Vec<[f64; 3]>,
    triangles: Vec<[usize; 3]>,
}

impl Welded {
    fn of(triangles: &[Triangle]) -> Welded {
        let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
        let mut welded = Welded {
            corners: Vec::new(),
            triangles: Vec::with_capacity(triangles.len()),
        };
        for &(a, b, c) in triangles {
            let id = [a, b, c].map(|p| {
                let key = p.map(|x| (x / WELD_FEET).round() as i64);
                *ids.entry(key).or_insert_with(|| {
                    welded.corners.push(p);
                    welded.corners.len() - 1
                })
            });
            if id[0] != id[1] && id[1] != id[2] && id[2] != id[0] {
                welded.triangles.push(id);
            }
        }
        welded
    }

    /// The outlines of the wall at `depth`, where no corner lies: none where the mesh isn't
    /// closed there.
    fn section(&self, depth: f64) -> Option<Vec<Vec<Point>>> {
        type Crossed = (usize, usize);
        let mut next: BTreeMap<Crossed, (Crossed, Point)> = BTreeMap::new();
        for triangle in &self.triangles {
            let mut left = None;
            let mut entered = None;
            for k in 0..3 {
                let (i, j) = (triangle[k], triangle[(k + 1) % 3]);
                let (p, q) = (self.corners[i], self.corners[j]);
                if (p[1] > depth) == (q[1] > depth) {
                    continue;
                }
                let (low, high) = (i.min(j), i.max(j));
                let (a, b) = (self.corners[low], self.corners[high]);
                let share = (depth - a[1]) / (b[1] - a[1]);
                let at = [0, 2].map(|axis| a[axis] + share * (b[axis] - a[axis]));
                if p[1] > depth {
                    left = Some(((low, high), at));
                } else {
                    entered = Some((low, high));
                }
            }
            let (Some((from, at)), Some(to)) = (left, entered) else {
                continue;
            };
            if next.insert(from, (to, at)).is_some() || next.len() > MOST_EDGES {
                return None;
            }
        }
        let mut rings = Vec::new();
        while let Some((&first, _)) = next.iter().next() {
            let mut ring = Vec::new();
            let mut at = first;
            while let Some((to, point)) = next.remove(&at) {
                ring.push(point);
                at = to;
            }
            if at != first {
                return None;
            }
            let ring = turns(ring);
            if !ring.is_empty() {
                rings.push(ring);
            }
        }
        Some(rings)
    }
}

/// Whether `p` lies on the line from `before` to `after`, or is `before`.
fn is_straight(before: Point, p: Point, after: Point) -> bool {
    let run = [after[0] - before[0], after[1] - before[1]];
    let length = run[0].hypot(run[1]);
    let off = run[0] * (p[1] - before[1]) - run[1] * (p[0] - before[0]);
    (p[0] - before[0]).hypot(p[1] - before[1]) < SAME_FEET / 2.0
        || off.abs() <= STRAIGHT_FEET * length
}

/// `ring` with the points alone where it turns; empty where it holds nothing.
fn turns(mut ring: Vec<Point>) -> Vec<Point> {
    let (mut at, mut held) = (0, 0);
    while ring.len() > 2 && held < ring.len() {
        let n = ring.len();
        if is_straight(ring[(at + n - 1) % n], ring[at], ring[(at + 1) % n]) {
            ring.remove(at);
            at = if at == 0 { 0 } else { at - 1 };
            held = 0;
        } else {
            at = (at + 1) % n;
            held += 1;
        }
    }
    if ring.len() > 2 { ring } else { Vec::new() }
}

/// The edges of `rings` that aren't level, and those that reach the end of the mesh on a slope.
fn edges(rings: &[Vec<Point>]) -> (Vec<Edge>, Vec<Past>) {
    let mut edges = Vec::new();
    let mut past = Vec::new();
    for ring in rings {
        let n = ring.len();
        for i in 0..n {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            if (p[1] - q[1]).abs() <= SNAP_FEET {
                continue;
            }
            let (low, high) = (p[1].min(q[1]), p[1].max(q[1]));
            let upright = (p[0] - q[0]).abs() <= SAME_FEET;
            let line = if upright {
                Line::upright((p[0] + q[0]) / 2.0)
            } else {
                line_through(p, q)
            };
            edges.push(Edge {
                low,
                high,
                line,
                upright,
            });
            if !upright {
                continue;
            }
            for (inner, end) in [(ring[(i + n - 1) % n], p), (ring[(i + 2) % n], q)] {
                let sloping = (0..2).all(|axis| (inner[axis] - end[axis]).abs() > SAME_FEET);
                if sloping {
                    past.push(Past {
                        low,
                        high,
                        line: line_through(inner, end),
                        start: end[0] < inner[0],
                    });
                }
            }
        }
    }
    (edges, past)
}

/// The line through two points of different heights.
fn line_through(p: Point, q: Point) -> Line {
    let slope = (q[0] - p[0]) / (q[1] - p[1]);
    Line {
        slope,
        offset: p[0] - slope * p[1],
    }
}

/// `values` in order, each once.
fn levels(mut values: Vec<f64>, apart: f64) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| *a - *b <= apart);
    values
}

/// An upright item of the drawn wall: its plan, along the wall and to its left, and the
/// heights it stands between.
struct Item {
    plan: Vec<Point>,
    low: f64,
    high: f64,
}

/// The drawn wall `items` at `depth`, where no corner of a plan lies, over its height: none
/// where it's in two runs at one height.
fn stretches(items: &[Item], depth: f64) -> Option<Vec<Stretch>> {
    let limits = levels(
        items
            .iter()
            .flat_map(|item| [item.low, item.high])
            .collect(),
        SNAP_FEET,
    );
    let mut out: Vec<Stretch> = Vec::new();
    for (&low, &high) in limits.iter().zip(limits.iter().skip(1)) {
        let middle = (low + high) / 2.0;
        let mut runs: Vec<[Side; 2]> = Vec::new();
        for item in items
            .iter()
            .filter(|item| item.low < middle && middle < item.high)
        {
            let mut crossed: Vec<Side> = item
                .plan
                .iter()
                .zip(item.plan.iter().cycle().skip(1))
                .filter(|(p, q)| (p[1] > depth) != (q[1] > depth))
                .map(|(p, q)| {
                    let lean = (q[0] - p[0]) / (q[1] - p[1]);
                    Side {
                        line: Line::upright(p[0] + lean * (depth - p[1])),
                        lean: if lean.abs() <= SNAP_FEET { 0.0 } else { lean },
                    }
                })
                .collect();
            crossed.sort_by(|a, b| a.line.offset.total_cmp(&b.line.offset));
            runs.extend(crossed.chunks_exact(2).map(|pair| [pair[0], pair[1]]));
        }
        runs.sort_by(|a, b| a[0].line.offset.total_cmp(&b[0].line.offset));
        let mut whole: Option<[Side; 2]> = None;
        for run in runs {
            match &mut whole {
                None => whole = Some(run),
                Some([_, end]) if run[0].line.offset <= end.line.offset + SAME_FEET => {
                    if run[1].line.offset > end.line.offset {
                        *end = run[1];
                    }
                }
                Some(_) => return None,
            }
        }
        let Some(ends) = whole else {
            continue;
        };
        let goes_on = |last: &Stretch| {
            (last.high - low).abs() <= SNAP_FEET
                && last.ends.iter().zip(&ends).all(|(a, b)| {
                    (a.line.offset - b.line.offset).abs() <= SNAP_FEET
                        && (a.lean - b.lean).abs() <= SNAP_FEET
                })
        };
        match out.last_mut() {
            Some(last) if goes_on(last) => last.high = high,
            _ => out.push(Stretch { low, high, ends }),
        }
    }
    Some(out)
}

/// The runs of wall at one depth: those the mesh has there, `rings`, with the first of them
/// from where the drawn layer starts and the last one to where it ends, if that's no more than
/// `most_past` past the mesh.
fn slabs(rings: &[Vec<Point>], drawn: &[Stretch], most_past: f64) -> Option<Vec<Slab>> {
    let (edges, past) = edges(rings);
    let mut out = Vec::new();
    for stretch in drawn {
        let [start, end] = stretch.ends;
        let [from, to] = [start.line.offset, end.line.offset];
        let within = |up: f64| up > stretch.low && up < stretch.high;
        let mut cuts = vec![stretch.low, stretch.high];
        cuts.extend(
            rings
                .iter()
                .flatten()
                .map(|p| p[1])
                .filter(|&up| within(up)),
        );
        let sloping = edges
            .iter()
            .filter(|edge| !edge.upright)
            .map(|edge| (edge.low, edge.high, edge.line))
            .chain(past.iter().map(|past| (past.low, past.high, past.line)));
        for (low, high, line) in sloping {
            for (at, lean) in [
                (from, start.lean),
                (to, end.lean),
                (from + most_past, 0.0),
                (to - most_past, 0.0),
            ] {
                let up = (at - line.offset) / line.slope;
                if up > low && up < high && within(up) {
                    // A slope that meets a mitre meets it at another height at each depth.
                    if lean != 0.0 {
                        return None;
                    }
                    cuts.push(up);
                }
            }
        }
        let cuts = levels(cuts, SNAP_FEET);
        for (&low, &high) in cuts.iter().zip(cuts.iter().skip(1)) {
            let middle = (low + high) / 2.0;
            let mut crossed: Vec<(f64, &Edge)> = edges
                .iter()
                .filter(|edge| edge.low < middle && middle < edge.high)
                .map(|edge| (edge.line.at(middle), edge))
                .collect();
            if crossed.len() % 2 == 1 {
                return None;
            }
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));
            let pairs: Vec<&[(f64, &Edge)]> = crossed
                .chunks_exact(2)
                .filter(|pair| pair[1].0 - pair[0].0 > SNAP_FEET)
                .collect();
            let cut = |edge: &Edge| Side {
                line: edge.line,
                lean: 0.0,
            };
            let mut runs: Vec<[Side; 2]> = pairs
                .iter()
                .map(|pair| [cut(pair[0].1), cut(pair[1].1)])
                .collect();
            for (side, own) in [start, end].into_iter().enumerate() {
                let (Some(pair), Some(run)) = (
                    if side == 0 {
                        pairs.first()
                    } else {
                        pairs.last()
                    },
                    if side == 0 {
                        runs.first_mut()
                    } else {
                        runs.last_mut()
                    },
                ) else {
                    continue;
                };
                let (at, edge) = pair[side];
                let outward = if side == 0 { 1.0 } else { -1.0 };
                let further = (at - own.line.offset) * outward;
                if !edge.upright || further < -SAME_FEET || further > most_past {
                    continue;
                }
                run[side] = own;
                for past in past
                    .iter()
                    .filter(|past| past.start == (side == 0))
                    .filter(|past| past.low < middle && middle < past.high)
                {
                    let on = past.line.at(middle);
                    if (on - own.line.offset) * outward > 0.0 && (at - on) * outward > 0.0 {
                        if own.lean != 0.0 {
                            return None;
                        }
                        run[side] = Side {
                            line: past.line,
                            lean: 0.0,
                        };
                    }
                }
            }
            let runs = runs
                .into_iter()
                .filter_map(|[left, right]| {
                    let left = if left.line.at(middle) < from {
                        start
                    } else {
                        left
                    };
                    let right = if right.line.at(middle) > to {
                        end
                    } else {
                        right
                    };
                    (right.line.at(middle) - left.line.at(middle) > SNAP_FEET)
                        .then_some([left, right])
                })
                .collect();
            out.push(Slab { low, high, runs });
        }
    }
    Some(out)
}

/// The places along the wall at one height where a run's side is, each once, and which of them
/// each run of the slab below and of the one above starts and ends at.
struct Level {
    corners: Vec<Corner>,
    runs: [Vec<[usize; 2]>; 2],
}

impl Level {
    fn of(up: f64, below: &[[Side; 2]], above: &[[Side; 2]]) -> Option<Level> {
        let mut sides: Vec<(f64, f64)> = below
            .iter()
            .chain(above)
            .flatten()
            .map(|side| (side.line.at(up), side.lean))
            .collect();
        sides.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut corners: Vec<Corner> = Vec::new();
        for (along, lean) in sides {
            match corners.last_mut() {
                Some(last) if along - last.along <= SAME_FEET / 2.0 => {
                    // One place moves with depth one way only.
                    if (last.lean - lean).abs() > SNAP_FEET {
                        return None;
                    }
                }
                _ => corners.push(Corner { along, up, lean }),
            }
        }
        let place = |side: &Side| {
            let along = side.line.at(up);
            corners
                .iter()
                .rposition(|corner| corner.along <= along + SNAP_FEET)
        };
        let places = |runs: &[[Side; 2]]| -> Option<Vec<[usize; 2]>> {
            runs.iter()
                .map(|[left, right]| Some([place(left)?, place(right)?]))
                .collect()
        };
        let runs = [places(below)?, places(above)?];
        Some(Level { corners, runs })
    }
}

/// The outlines of the runs of `slabs`, with the wall on the left of every edge: the outer
/// ones counter-clockwise and the holes clockwise. None where two of them meet in a point.
fn outlines(slabs: &[Slab]) -> Option<Vec<Vec<Corner>>> {
    let mut levels: Vec<Level> = Vec::with_capacity(slabs.len() + 1);
    // The levels each slab stands between.
    let mut stands: Vec<[usize; 2]> = Vec::with_capacity(slabs.len());
    for (i, slab) in slabs.iter().enumerate() {
        let joined = |next: usize| {
            slabs
                .get(next)
                .filter(|next| (next.low - slab.high).abs() <= SNAP_FEET)
        };
        let below = i
            .checked_sub(1)
            .and_then(|last| slabs.get(last))
            .is_some_and(|last| (slab.low - last.high).abs() <= SNAP_FEET);
        if !below {
            levels.push(Level::of(slab.low, &[], &slab.runs)?);
        }
        let above: &[[Side; 2]] = joined(i + 1).map_or(&[], |next| next.runs.as_slice());
        levels.push(Level::of(slab.high, &slab.runs, above)?);
        stands.push([levels.len() - 2, levels.len() - 1]);
    }
    type Node = (usize, usize);
    let mut next: BTreeMap<Node, Node> = BTreeMap::new();
    let mut join = |from: Node, to: Node| from == to || next.insert(from, to).is_none();
    for (slab, &[low, high]) in slabs.iter().zip(&stands) {
        for run in 0..slab.runs.len() {
            let ([left0, right0], [left1, right1]) =
                (levels[low].runs[1][run], levels[high].runs[0][run]);
            if !join((high, left1), (low, left0)) || !join((low, right0), (high, right1)) {
                return None;
            }
        }
    }
    for (at, level) in levels.iter().enumerate() {
        for i in 0..level.corners.len().saturating_sub(1) {
            let [below, above] = [0, 1].map(|side: usize| {
                level.runs[side]
                    .iter()
                    .any(|&[from, to]| from <= i && i < to)
            });
            let joined = match (below, above) {
                (false, true) => join((at, i), (at, i + 1)),
                (true, false) => join((at, i + 1), (at, i)),
                _ => true,
            };
            if !joined {
                return None;
            }
        }
    }
    let mut out = Vec::new();
    while let Some((&first, _)) = next.iter().next() {
        let mut ring: Vec<Corner> = Vec::new();
        let mut at = first;
        while let Some(to) = next.remove(&at) {
            ring.push(levels[at.0].corners[at.1]);
            at = to;
        }
        if at != first {
            return None;
        }
        let ring = corners(ring);
        if !ring.is_empty() {
            out.push(ring);
        }
    }
    Some(out)
}

/// `ring` with the corners alone where it turns; empty where it holds nothing. A corner on a
/// level edge is none, whatever moves with depth at its ends.
fn corners(mut ring: Vec<Corner>) -> Vec<Corner> {
    let (mut at, mut held) = (0, 0);
    while ring.len() > 2 && held < ring.len() {
        let n = ring.len();
        let (before, p, after) = (ring[(at + n - 1) % n], ring[at], ring[(at + 1) % n]);
        let level = (before.up - after.up).abs() <= SNAP_FEET;
        let one_lean = before.lean == p.lean && p.lean == after.lean;
        let point = |corner: Corner| [corner.along, corner.up];
        if (level || one_lean) && is_straight(point(before), point(p), point(after)) {
            ring.remove(at);
            at = if at == 0 { 0 } else { at - 1 };
            held = 0;
        } else {
            at = (at + 1) % n;
            held += 1;
        }
    }
    if ring.len() > 2 { ring } else { Vec::new() }
}

fn points(ring: &[Corner]) -> Vec<Point2> {
    ring.iter()
        .map(|corner| (corner.along, corner.up))
        .collect()
}

/// Whether `ring` goes round `p`.
fn holds(ring: &[Corner], p: Corner) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|(a, b)| (a.up > p.up) != (b.up > p.up))
        .filter(|(a, b)| p.along < a.along + (b.along - a.along) * (p.up - a.up) / (b.up - a.up))
        .count()
        % 2
        == 1
}

impl Piece {
    /// The solids of `rings`, each outer ring with the holes in it, between two depths.
    fn all(rings: Vec<Vec<Corner>>, depths: [f64; 2]) -> Option<Vec<Piece>> {
        let (outer, holes): (Vec<_>, Vec<_>) = rings
            .into_iter()
            .partition(|ring| signed_area(&points(ring)) > 0.0);
        let mut pieces: Vec<Piece> = outer
            .into_iter()
            .map(|outer| Piece {
                depths,
                outer,
                holes: Vec::new(),
            })
            .collect();
        for hole in holes {
            let first = *hole.first()?;
            pieces
                .iter_mut()
                .filter(|piece| holds(&piece.outer, first))
                .min_by(|a, b| {
                    let size = |piece: &Piece| signed_area(&points(&piece.outer));
                    size(a).total_cmp(&size(b))
                })?
                .holes
                .push(hole);
        }
        Some(pieces)
    }

    fn volume(&self) -> f64 {
        let area = |ring: &Vec<Corner>| signed_area(&points(ring)).abs();
        let holes: f64 = self.holes.iter().map(area).sum();
        (area(&self.outer) - holes) * (self.depths[1] - self.depths[0])
    }

    /// Whether `next`, a solid of the depths behind this one, goes on from it.
    fn goes_on(&self, next: &Piece) -> bool {
        let same = |a: &Vec<Corner>, b: &Vec<Corner>| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(p, q)| {
                    p.lean == 0.0
                        && q.lean == 0.0
                        && (p.along - q.along).abs() <= STRAIGHT_FEET
                        && (p.up - q.up).abs() <= STRAIGHT_FEET
                })
        };
        (self.depths[1] - next.depths[0]).abs() <= SAME_FEET
            && same(&self.outer, &next.outer)
            && self.holes.len() == next.holes.len()
            && self.holes.iter().zip(&next.holes).all(|(a, b)| same(a, b))
    }

    /// The solid in the element's axes: the outline extruded across the wall, or where an end
    /// moves with depth, a body of faces.
    fn solid(&self, wall: &WallBox) -> Option<SolidShape> {
        let outer = points(&self.outer);
        let holes: Vec<Vec<Point2>> = self.holes.iter().map(|hole| points(hole)).collect();
        let [front, back] = self.depths;
        let all = || self.outer.iter().chain(self.holes.iter().flatten());
        if all().all(|corner| corner.lean == 0.0) {
            // The outline's own up is the wall's where it's extruded towards the wall's right.
            let (x, y) = wall.plan_point(0.0, back);
            let (across_x, across_y) = wall.plan_point(0.0, -1.0);
            let (along_x, along_y) = wall.plan_point(1.0, 0.0);
            return Some(SolidShape::PlacedExtrusion {
                profile: if holes.is_empty() {
                    ProfileDef::ArbitraryClosed { points: outer }
                } else {
                    ProfileDef::ArbitraryWithVoids {
                        points: outer,
                        voids: holes,
                    }
                },
                origin_feet: [x, y, 0.0],
                axis: [across_x, across_y, 0.0],
                ref_direction: [along_x, along_y, 0.0],
                depth_feet: back - front,
            });
        }
        let leans: HashMap<[u64; 2], f64> = all()
            .map(|corner| ([corner.along.to_bits(), corner.up.to_bits()], corner.lean))
            .collect();
        let section = exact_section(&outer, &holes)?;
        let known = |p: &Point2| leans.contains_key(&[p.0.to_bits(), p.1.to_bits()]);
        if !section
            .rings
            .iter()
            .flatten()
            .chain(&section.cap_points)
            .all(known)
        {
            return None;
        }
        let middle = (front + back) / 2.0;
        let mesh = prism(&section, |p, t| {
            let depth = back + t * (front - back);
            let lean = leans
                .get(&[p.0.to_bits(), p.1.to_bits()])
                .copied()
                .unwrap_or(0.0);
            let (x, y) = wall.plan_point(p.0 + lean * (depth - middle), depth);
            [x, y, p.1]
        });
        Some(SolidShape::FacetedBrep {
            vertices_feet: mesh.vertices,
            triangles: mesh
                .triangles
                .into_iter()
                .map(|[a, b, c]| BrepTriangle(a, b, c))
                .collect(),
        })
    }
}

/// The body of the wall of several layers at `index` with the cuts of its saved mesh
/// `primitives` (see the module's documentation): none where that takes nothing off the drawn
/// body less its openings, where the two can't be read together, or where an opening written
/// in the wall takes more than the mesh has cut for it. `through_left_out` says that Revit's
/// export of the file's release leaves out a floor that runs into the wall through its whole
/// thickness and out of its end ([`cut_left_out`]).
pub(super) fn read(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: &OpeningCutter,
    through_left_out: bool,
) -> Option<SolidShape> {
    let wall = WallBox::of(model, index)?;
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape,
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    let items: Vec<Item> = wall_prisms(body, solid_shape.as_ref())?
        .into_iter()
        .map(|prism| Item {
            plan: prism.ring.iter().map(|p| wall.along_and_left(*p)).collect(),
            low: prism.low,
            high: prism.high,
        })
        .collect();
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        for (a, b, c) in oriented(primitive)? {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let drawn = levels(
        items
            .iter()
            .flat_map(|item| &item.plan)
            .map(|p| p[1])
            .collect(),
        SAME_FEET,
    );
    let saved = levels(
        triangles
            .iter()
            .flat_map(|&(a, b, c)| [a[1], b[1], c[1]])
            .collect(),
        SAME_FEET,
    );
    let faces = |levels: &[f64]| Some([*levels.first()?, *levels.last()?]);
    let ([right, left], [mesh_right, mesh_left]) = (faces(&drawn)?, faces(&saved)?);
    if (right - mesh_right).abs() > SAME_FEET || (left - mesh_left).abs() > SAME_FEET {
        return None;
    }
    let depths = levels(drawn.into_iter().chain(saved).collect(), SAME_FEET);
    if depths.len() > MOST_DEPTHS {
        return None;
    }
    let mesh = Welded::of(&triangles);
    let most_past = f64::max(PAST_THICKNESSES * (left - right), LEAST_PAST_FEET);
    let mut pieces: Vec<Piece> = Vec::new();
    for (&front, &back) in depths.iter().zip(depths.iter().skip(1)) {
        let middle = (front + back) / 2.0;
        let slabs = slabs(
            &mesh.section(middle)?,
            &stretches(&items, middle)?,
            most_past,
        )?;
        for piece in Piece::all(outlines(&slabs)?, [front, back])? {
            match pieces.iter_mut().find(|last| last.goes_on(&piece)) {
                Some(last) => last.depths[1] = back,
                None => pieces.push(piece),
            }
        }
    }
    let volume: f64 = pieces.iter().map(Piece::volume).sum();
    let whole = drawn_triangles(model, index, &wall)?;
    let held = volume_of(&wall.less_openings(index, openings, &whole)?);
    if volume >= held || same_volume(held, volume) || wall_volume(&triangles).is_none() {
        return None;
    }
    if through_left_out && cut_left_out(&wall, &triangles) {
        return None;
    }
    let mut solids: Vec<SolidShape> = pieces
        .iter()
        .map(|piece| piece.solid(&wall))
        .collect::<Option<_>>()?;
    let solid = match solids.len() {
        0 => return None,
        1 => solids.pop()?,
        _ => SolidShape::Compound(solids),
    };
    let made = wall.triangles(&body_mesh(Body::Solid(&solid))?)?;
    let left = wall.less_openings(index, openings, &made)?;
    (same_volume(volume_of(&made), volume) && same_volume(volume_of(&left), volume))
        .then_some(solid)
}

/// Give each wall of `found`, an index into the entities and what [`read`] gave for it, that
/// body, and say so in its record's properties.
pub(super) fn stand(model: &mut IfcModel, found: Vec<(usize, SolidShape)>) {
    for (index, solid) in found {
        if let Some(IfcEntity::BuildingElement {
            solid_shape,
            property_set: Some(own),
            ..
        }) = model.entities.get_mut(index)
        {
            *solid_shape = Some(solid);
            own.properties.push(Property {
                name: WALL_CUT_SOURCE_PROPERTY.into(),
                value: PropertyValue::Text(SAVED_MESH_BODY_SOURCE.into()),
            });
        }
    }
}
