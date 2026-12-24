//! The cuts of a wall of several layers, from the mesh Revit saved for it (RE-588).
//!
//! rvt-rs makes such a wall of its layers, and ends each where Revit's export ends it. It
//! doesn't know every cut: a roof, a beam or another wall can run into the wall. The saved
//! mesh has all of them, but it ends flat at a corner, where the layers end one by one. So
//! the wall is made of both ([`read`]). At each depth in the wall and each height the mesh
//! gives the runs of wall there are, and the drawn body says where the first of them starts
//! and the last one ends.
//!
//! What comes out is a solid for each depth between two corners of either: an extrusion across
//! the wall, or where a mitre or a roof that slopes across the wall changes the runs with
//! depth, a body of faces. None goes on past the face where two layers meet, as Revit's export
//! writes such a wall as an item for each layer.
//!
//! On the walls of five projects whose body is Revit's already the runs give that same body
//! back, on all 1,084 that are read. Of those that aren't, 104 become Revit's.

use super::IfcModel;
use super::body_geometry::{
    LAYER_THICKNESS_TOLERANCE_FEET, Mesh, Placement, Point2, exact_section, prism, signed_area,
};
use super::entities::{BrepTriangle, IfcEntity, ProfileDef, Property, PropertyValue, SolidShape};
use super::mesh_wall_ends::{
    WallBox, cut_left_out, drawn_triangles, same_volume, volume_of, wall_volume,
};
use super::mesh_wall_quantities::{Triangle, oriented, with_shared_corners};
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

thread_local! {
    static WHY: std::cell::Cell<&'static str> = const { std::cell::Cell::new("") };
}

fn why(reason: &'static str) {
    WHY.with(|held| held.set(reason));
}

/// Why the last wall was left as it was drawn.
pub(super) fn left_for() -> &'static str {
    WHY.with(std::cell::Cell::get)
}

fn trial(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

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
    ends: [f64; 2],
}

/// The runs of wall at one depth between two heights, each from one line to another.
struct Slab {
    low: f64,
    high: f64,
    runs: Vec<[Line; 2]>,
}

/// A corner of a solid: where it is at the front of its depths and at their back.
type Corner = [Point; 2];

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
        let mut runs: Vec<[f64; 2]> = Vec::new();
        for item in items
            .iter()
            .filter(|item| item.low < middle && middle < item.high)
        {
            let mut crossed: Vec<f64> = item
                .plan
                .iter()
                .zip(item.plan.iter().cycle().skip(1))
                .filter(|(p, q)| (p[1] > depth) != (q[1] > depth))
                .map(|(p, q)| p[0] + (q[0] - p[0]) * (depth - p[1]) / (q[1] - p[1]))
                .collect();
            crossed.sort_by(f64::total_cmp);
            runs.extend(crossed.chunks_exact(2).map(|pair| [pair[0], pair[1]]));
        }
        runs.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut whole: Option<[f64; 2]> = None;
        for run in runs {
            match &mut whole {
                None => whole = Some(run),
                Some([_, end]) if run[0] <= *end + SAME_FEET => *end = end.max(run[1]),
                Some(_) => return None,
            }
        }
        let Some(ends) = whole else {
            continue;
        };
        let goes_on = |last: &Stretch| {
            (last.high - low).abs() <= SNAP_FEET
                && last
                    .ends
                    .iter()
                    .zip(&ends)
                    .all(|(a, b)| (a - b).abs() <= SNAP_FEET)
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
/// `most_past` past the mesh. None where the mesh has wall at a height at which the drawn layer
/// has none: then the drawn ends are no guide.
fn slabs(
    rings: &[Vec<Point>],
    drawn: &[Stretch],
    most_past: f64,
    by_mesh: [bool; 2],
) -> Option<Vec<Slab>> {
    let (edges, past) = edges(rings);
    let bare = |edge: &Edge| {
        let shared = |stretch: &Stretch| edge.high.min(stretch.high) - edge.low.max(stretch.low);
        let held: f64 = drawn.iter().map(|stretch| shared(stretch).max(0.0)).sum();
        edge.high - edge.low - held > SAME_FEET
    };
    if edges.iter().any(bare) {
        return None;
    }
    let mut out = Vec::new();
    for stretch in drawn {
        let [mut from, mut to] = stretch.ends;
        if by_mesh[0] {
            from = f64::NEG_INFINITY;
        }
        if by_mesh[1] {
            to = f64::INFINITY;
        }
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
            cuts.extend(
                [from, to, from + most_past, to - most_past]
                    .map(|at| (at - line.offset) / line.slope)
                    .into_iter()
                    .filter(|&up| up > low && up < high && within(up)),
            );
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
            let mut runs: Vec<[Line; 2]> = pairs
                .iter()
                .map(|pair| [pair[0].1.line, pair[1].1.line])
                .collect();
            for (side, own) in [from, to].into_iter().enumerate() {
                let ends = if side == 0 {
                    (pairs.first(), runs.first_mut())
                } else {
                    (pairs.last(), runs.last_mut())
                };
                let (Some(pair), Some(run)) = ends else {
                    continue;
                };
                let (at, edge) = pair[side];
                let outward = if side == 0 { 1.0 } else { -1.0 };
                let further = (at - own) * outward;
                if by_mesh[side] || !edge.upright || further < -SAME_FEET || further > most_past {
                    continue;
                }
                run[side] = Line::upright(own);
                for past in past
                    .iter()
                    .filter(|past| past.start == (side == 0))
                    .filter(|past| past.low < middle && middle < past.high)
                {
                    let on = past.line.at(middle);
                    if (on - own) * outward > 0.0 && (at - on) * outward > 0.0 {
                        run[side] = past.line;
                    }
                }
            }
            let runs = runs
                .into_iter()
                .filter_map(|[left, right]| {
                    let left = if left.at(middle) < from {
                        Line::upright(from)
                    } else {
                        left
                    };
                    let right = if right.at(middle) > to {
                        Line::upright(to)
                    } else {
                        right
                    };
                    (right.at(middle) - left.at(middle) > SNAP_FEET).then_some([left, right])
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
    up: f64,
    places: Vec<f64>,
    runs: [Vec<[usize; 2]>; 2],
}

impl Level {
    fn of(up: f64, below: &[[Line; 2]], above: &[[Line; 2]]) -> Option<Level> {
        let sides = below.iter().chain(above).flatten();
        let places = levels(sides.map(|line| line.at(up)).collect(), SAME_FEET / 2.0);
        let place = |line: &Line| {
            let along = line.at(up);
            places.iter().rposition(|&at| at <= along + SNAP_FEET)
        };
        let of_runs = |runs: &[[Line; 2]]| -> Option<Vec<[usize; 2]>> {
            runs.iter()
                .map(|[left, right]| Some([place(left)?, place(right)?]))
                .collect()
        };
        let runs = [of_runs(below)?, of_runs(above)?];
        Some(Level { up, places, runs })
    }
}

/// The outlines of the runs of `slabs`, with the wall on the left of every edge: the outer
/// ones counter-clockwise and the holes clockwise. None where two of them meet in a point.
fn outlines(slabs: &[Slab]) -> Option<Vec<Vec<Point>>> {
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
        let above: &[[Line; 2]] = joined(i + 1).map_or(&[], |next| next.runs.as_slice());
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
        for i in 0..level.places.len().saturating_sub(1) {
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
        let mut ring: Vec<Point> = Vec::new();
        let mut at = first;
        while let Some(to) = next.remove(&at) {
            ring.push([levels[at.0].places[at.1], levels[at.0].up]);
            at = to;
        }
        if at != first {
            return None;
        }
        let ring = turns(ring);
        if !ring.is_empty() {
            out.push(ring);
        }
    }
    Some(out)
}

/// The outlines of the wall between two depths, each corner where it is at both. They're read
/// at a quarter of the way, halfway and at three quarters, where no corner of the mesh or of a
/// plan lies, and carried on. None where the three haven't the same corners, each on a straight
/// line: then something else changes on the way.
fn between(at: [Vec<Vec<Point>>; 3]) -> Option<Vec<Vec<Corner>>> {
    let [near, middle, far] = at;
    if near.len() != middle.len() || far.len() != middle.len() {
        return None;
    }
    let corner = |p: Point, halfway: Point, q: Point| {
        let bends = |axis: usize| (p[axis] + q[axis]) / 2.0 - halfway[axis];
        if (0..2).any(|axis| bends(axis).abs() > STRAIGHT_FEET) {
            return None;
        }
        let moved = [q[0] - p[0], q[1] - p[1]];
        Some(if moved.iter().all(|by| by.abs() <= STRAIGHT_FEET) {
            [halfway; 2]
        } else {
            [
                [0, 1].map(|axis| p[axis] - moved[axis] / 2.0),
                [0, 1].map(|axis| q[axis] + moved[axis] / 2.0),
            ]
        })
    };
    near.iter()
        .zip(&middle)
        .zip(&far)
        .map(|((near, middle), far)| {
            if near.len() != middle.len() || far.len() != middle.len() {
                return None;
            }
            near.iter()
                .zip(middle)
                .zip(far)
                .map(|((p, halfway), q)| corner(*p, *halfway, *q))
                .collect()
        })
        .collect()
}

/// The points of `ring` at a share of the way from its front to its back.
fn points(ring: &[Corner], share: f64) -> Vec<Point2> {
    ring.iter()
        .map(|[front, back]| {
            let [along, up] = [0, 1].map(|axis| front[axis] + share * (back[axis] - front[axis]));
            (along, up)
        })
        .collect()
}

/// Whether `ring` goes round `p`.
fn holds(ring: &[Point2], p: Point2) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|(a, b)| (a.1 > p.1) != (b.1 > p.1))
        .filter(|(a, b)| p.0 < a.0 + (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1))
        .count()
        % 2
        == 1
}

impl Piece {
    /// The solids of `rings`, each outer ring with the holes in it, between two depths.
    fn all(rings: Vec<Vec<Corner>>, depths: [f64; 2]) -> Option<Vec<Piece>> {
        let size = |ring: &[Corner]| signed_area(&points(ring, 0.5));
        let (outer, holes): (Vec<_>, Vec<_>) = rings.into_iter().partition(|ring| size(ring) > 0.0);
        let mut pieces: Vec<Piece> = outer
            .into_iter()
            .map(|outer| Piece {
                depths,
                outer,
                holes: Vec::new(),
            })
            .collect();
        for hole in holes {
            let first = *points(&hole, 0.5).first()?;
            pieces
                .iter_mut()
                .filter(|piece| holds(&points(&piece.outer, 0.5), first))
                .min_by(|a, b| size(&a.outer).total_cmp(&size(&b.outer)))?
                .holes
                .push(hole);
        }
        Some(pieces)
    }

    fn rings(&self) -> impl Iterator<Item = &Vec<Corner>> {
        std::iter::once(&self.outer).chain(&self.holes)
    }

    /// The volume between its front and its back. The outline moves evenly, so its area is a
    /// square of the depth, which three of them give exactly.
    fn volume(&self) -> f64 {
        let area = |share: f64| -> f64 {
            self.rings()
                .map(|ring| signed_area(&points(ring, share)))
                .sum()
        };
        (area(0.0) + 4.0 * area(0.5) + area(1.0)) / 6.0 * (self.depths[1] - self.depths[0])
    }

    /// Whether `next`, a solid of the depths behind this one, goes on from it the same way.
    fn goes_on(&self, next: &Piece) -> bool {
        let [here, there] = [self, next].map(|piece| piece.depths[1] - piece.depths[0]);
        let same = |a: &Vec<Corner>, b: &Vec<Corner>| {
            a.len() == b.len()
                && a.iter().zip(b).all(|(p, q)| {
                    (0..2).all(|axis| {
                        let slope = (p[1][axis] - p[0][axis]) / here;
                        let straight_on = p[1][axis] + slope * there;
                        (p[1][axis] - q[0][axis]).abs() <= STRAIGHT_FEET
                            && (straight_on - q[1][axis]).abs() <= STRAIGHT_FEET
                    })
                })
        };
        (self.depths[1] - next.depths[0]).abs() <= SAME_FEET
            && self.holes.len() == next.holes.len()
            && self.rings().zip(next.rings()).all(|(a, b)| same(a, b))
    }

    /// Take `next`, which goes on from this one, into it.
    fn take(&mut self, next: Piece) {
        self.depths[1] = next.depths[1];
        let mine = std::iter::once(&mut self.outer).chain(&mut self.holes);
        let others = std::iter::once(next.outer).chain(next.holes);
        for (ring, other) in mine.zip(others) {
            for (corner, further) in ring.iter_mut().zip(other) {
                corner[1] = further[1];
            }
        }
    }

    /// Its surface in the element's axes, where `plan` puts a point along the wall and to its
    /// left.
    fn mesh(&self, plan: &dyn Fn(f64, f64) -> Point2) -> Option<Mesh> {
        let key = |p: &Point2| [p.0.to_bits(), p.1.to_bits()];
        let known: HashMap<[u64; 2], &Corner> = self
            .rings()
            .flat_map(|ring| points(ring, 0.5).into_iter().zip(ring))
            .map(|(p, corner)| (key(&p), corner))
            .collect();
        let holes: Vec<Vec<Point2>> = self.holes.iter().map(|hole| points(hole, 0.5)).collect();
        let section = exact_section(&points(&self.outer, 0.5), &holes)?;
        let read = || section.rings.iter().flatten().chain(&section.cap_points);
        if !read().all(|p| known.contains_key(&key(p))) {
            return None;
        }
        let [front, back] = self.depths;
        // From the back to the front, so that the outline's own up is the wall's.
        Some(prism(&section, |p, share| {
            let (depth, side) = if share < 0.5 { (back, 1) } else { (front, 0) };
            let [along, up] = known
                .get(&key(&p))
                .map_or([p.0, p.1], |corner| corner[side]);
            let (x, y) = plan(along, depth);
            [x, y, up]
        }))
    }

    /// The solid in the element's axes: the outline extruded across the wall, or where it
    /// changes with depth, a body of faces: those of `mesh`, its surface.
    fn solid(&self, plan: &dyn Fn(f64, f64) -> Point2, mesh: Mesh) -> SolidShape {
        if self.rings().flatten().any(|[front, back]| front != back) {
            return SolidShape::FacetedBrep {
                vertices_feet: mesh.vertices,
                triangles: mesh
                    .triangles
                    .into_iter()
                    .map(|[a, b, c]| BrepTriangle(a, b, c))
                    .collect(),
            };
        }
        let outer = points(&self.outer, 0.5);
        let holes: Vec<Vec<Point2>> = self.holes.iter().map(|hole| points(hole, 0.5)).collect();
        let [front, back] = self.depths;
        // The outline's own up is the wall's where it's extruded towards the wall's right.
        let (x, y) = plan(0.0, back);
        let (across_x, across_y) = plan(0.0, -1.0);
        let (along_x, along_y) = plan(1.0, 0.0);
        SolidShape::PlacedExtrusion {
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
        }
    }
}

/// The body of the wall of several layers at `index` with the cuts of its saved mesh
/// `primitives` (see the module's documentation): none where that takes nothing off the drawn
/// body less its openings, where the two can't be read together, or where an opening written
/// in the wall isn't where the mesh has a hole. `through_left_out` says that Revit's export
/// of the file's release leaves out a floor that runs into the wall through its whole
/// thickness and out of its end ([`cut_left_out`]).
pub(super) fn read(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: &OpeningCutter,
    through_left_out: bool,
) -> Option<SolidShape> {
    why("no box");
    let wall = WallBox::of(model, index)?;
    let IfcEntity::BuildingElement {
        extrusion: Some(body),
        solid_shape,
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    why("drawn as no prisms");
    let items: Vec<Item> = wall_prisms(body, solid_shape.as_ref())?
        .into_iter()
        .map(|prism| Item {
            plan: prism.ring.iter().map(|p| wall.along_and_left(*p)).collect(),
            low: prism.low,
            high: prism.high,
        })
        .collect();
    why("mesh faces both ways");
    let mut triangles: Vec<Triangle> = Vec::new();
    for primitive in primitives {
        for (a, b, c) in oriented(primitive)? {
            triangles.push((wall.local(a), wall.local(b), wall.local(c)));
        }
    }
    let triangles = with_shared_corners(triangles);
    let of_items = |axis: usize| -> Vec<f64> {
        let points = items.iter().flat_map(|item| &item.plan);
        levels(points.map(|p| p[axis]).collect(), SAME_FEET)
    };
    let of_mesh = |axis: usize| -> Vec<f64> {
        let corners = triangles.iter().flat_map(|&(a, b, c)| [a, b, c]);
        levels(corners.map(|p| p[axis]).collect(), SAME_FEET)
    };
    // The mesh may be narrower than the drawn wall, since a whole layer can be cut away. Where
    // it reaches further, the drawn wall is no guide to its ends.
    let reaches = |levels: &[f64]| Some([*levels.first()?, *levels.last()?]);
    let [right, left] = reaches(&of_items(1))?;
    let most_past = f64::max(PAST_THICKNESSES * (left - right), LEAST_PAST_FEET);
    // An end where the drawn layers all stop at one place, square across the wall, says nothing
    // the mesh doesn't: there's no corner known there.
    let mut by_mesh = [false; 2];
    if trial("RVT_TRY_SIDES") {
        let depths = levels(of_items(1), SAME_FEET);
        let mut ends: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
        for (&front, &back) in depths.iter().zip(depths.iter().skip(1)) {
            for share in [0.25, 0.75] {
                for stretch in stretches(&items, front + share * (back - front))? {
                    ends[0].push(stretch.ends[0]);
                    ends[1].push(stretch.ends[1]);
                }
            }
        }
        by_mesh = ends.map(|ends| levels(ends, SAME_FEET).len() == 1);
    }
    why("mesh goes further");
    for axis in [0, 1] {
        let ([low, high], [mesh_low, mesh_high]) =
            (reaches(&of_items(axis))?, reaches(&of_mesh(axis))?);
        let past = |side: usize| {
            if axis == 0 && (trial("RVT_TRY_CLIP") || by_mesh[side]) {
                most_past
            } else {
                SAME_FEET
            }
        };
        if mesh_low < low - past(0) || mesh_high > high + past(1) {
            return None;
        }
    }
    let (drawn, saved) = (of_items(1), of_mesh(1));
    let meet = layer_faces(model, index, &wall, [right, left]);
    let depths = levels(
        drawn.into_iter().chain(saved).chain(meet.clone()).collect(),
        SAME_FEET,
    );
    if depths.len() > MOST_DEPTHS {
        return None;
    }
    let mesh = Welded::of(&triangles);
    let mut pieces: Vec<Piece> = Vec::new();
    for (&front, &back) in depths.iter().zip(depths.iter().skip(1)) {
        let at = |share: f64| {
            let depth = front + share * (back - front);
            why("a section isn't closed");
            let rings = mesh.section(depth)?;
            why("two runs of a layer");
            let drawn = stretches(&items, depth)?;
            why("a layer isn't in the mesh");
            // A layer no longer than the corners at its two ends can be missing for them alone.
            let short = |stretch: &Stretch| stretch.ends[1] - stretch.ends[0] <= 2.0 * most_past;
            if rings.is_empty() && drawn.iter().all(short) {
                return None;
            }
            why("the mesh has wall where the layer has none");
            let slabs = slabs(&rings, &drawn, most_past, by_mesh)?;
            why("outlines meet");
            outlines(&slabs)
        };
        let three = [at(0.25)?, at(0.5)?, at(0.75)?];
        why("changes on the way");
        let rings = between(three)?;
        why("a hole without its outline");
        // A piece goes on through the wall as far as its layer does.
        let new_layer = meet.iter().any(|face| (face - front).abs() <= SAME_FEET);
        for piece in Piece::all(rings, [front, back])? {
            let mut before = pieces.iter_mut().filter(|_| !new_layer);
            match before.find(|last| last.goes_on(&piece)) {
                Some(last) => last.take(piece),
                None => pieces.push(piece),
            }
        }
    }
    let volume: f64 = pieces.iter().map(Piece::volume).sum();
    let whole = drawn_triangles(model, index, &wall)?;
    let held = volume_of(&wall.less_openings(index, openings, &whole)?);
    why("the same");
    if same_volume(held, volume) || (volume >= held && by_mesh == [false; 2]) {
        return None;
    }
    why("mesh isn't closed");
    wall_volume(&triangles)?;
    why("a cut that's left out");
    if through_left_out && cut_left_out(&wall, &triangles) {
        return None;
    }
    let plan = |along: f64, left: f64| wall.plan_point(along, left);
    let meshes: Vec<Mesh> = pieces
        .iter()
        .map(|piece| piece.mesh(&plan))
        .collect::<Option<_>>()?;
    let made: Vec<Triangle> = meshes
        .iter()
        .map(|mesh| wall.triangles(mesh))
        .collect::<Option<Vec<_>>>()?
        .concat();
    // The openings written in the wall are cut out of this body as well, so the mesh must have
    // a hole for each of them already.
    why("an opening isn't in the mesh");
    let left = volume_of(&wall.less_openings(index, openings, &made)?);
    if !same_volume(volume_of(&made), volume) || !same_volume(left, volume) {
        return None;
    }
    let mut solids: Vec<SolidShape> = pieces
        .iter()
        .zip(meshes)
        .map(|(piece, mesh)| piece.solid(&plan, mesh))
        .collect();
    match solids.len() {
        0 | 1 => solids.pop(),
        _ => Some(SolidShape::Compound(solids)),
    }
}

/// Whether the wall of several layers at `index` holds more, or less, as it's drawn than its
/// saved mesh `primitives` does, by more than the ends of its layers make: then it lacks a cut.
pub(super) fn differs(
    model: &IfcModel,
    index: usize,
    primitives: &[Primitive],
    openings: &OpeningCutter,
) -> Option<bool> {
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
    let triangles = with_shared_corners(triangles);
    let saved = wall_volume(&triangles)?;
    let whole = drawn_triangles(model, index, &wall)?;
    let held = volume_of(&wall.less_openings(index, openings, &whole)?);
    let depths = levels(
        items
            .iter()
            .flat_map(|item| item.plan.iter().map(|p| p[1]))
            .chain(triangles.iter().flat_map(|&(a, b, c)| [a[1], b[1], c[1]]))
            .collect(),
        SAME_FEET,
    );
    if depths.len() > MOST_DEPTHS {
        return None;
    }
    let mesh = Welded::of(&triangles);
    let mut ends = 0.0;
    for (&front, &back) in depths.iter().zip(depths.iter().skip(1)) {
        let depth = (front + back) / 2.0;
        let rings = mesh.section(depth)?;
        let reach = levels(rings.iter().flatten().map(|p| p[0]).collect(), SNAP_FEET);
        let (Some(low), Some(high)) = (reach.first(), reach.last()) else {
            continue;
        };
        for stretch in stretches(&items, depth)? {
            let [from, to] = stretch.ends;
            ends += (back - front)
                * (stretch.high - stretch.low)
                * ((from - low).abs() + (to - high).abs());
        }
    }
    Some((held - saved).abs() > ends && !same_volume(held, saved))
}

/// The solids of a wall's layers, where its body is one mesh: `corners` and `triangles`, in the
/// wall's own axes. `exterior` is the plan direction to its exterior face there, and `widths`
/// its layers', the exterior one first. Each solid has the place of its layer among them. None
/// where the mesh isn't closed or as thick as they are together, or where they don't add up to
/// it.
pub(super) fn layers_of_mesh(
    corners: &[[f64; 3]],
    triangles: &[BrepTriangle],
    exterior: [f64; 2],
    widths: &[f64],
) -> Option<Vec<(usize, SolidShape)>> {
    let [out_x, out_y] = exterior;
    // Along the wall with its exterior to the left, to the left, and up.
    let local = |index: u32| -> Option<[f64; 3]> {
        let [x, y, z] = *corners.get(usize::try_from(index).ok()?)?;
        Some([x * out_y - y * out_x, x * out_x + y * out_y, z])
    };
    let plan = |along: f64, left: f64| (along * out_y + left * out_x, left * out_y - along * out_x);
    let triangles: Vec<Triangle> = triangles
        .iter()
        .map(|&BrepTriangle(a, b, c)| Some((local(a)?, local(b)?, local(c)?)))
        .collect::<Option<_>>()?;
    let triangles = with_shared_corners(triangles);
    let of_mesh = levels(
        triangles
            .iter()
            .flat_map(|&(a, b, c)| [a[1], b[1], c[1]])
            .collect(),
        SAME_FEET,
    );
    let (inside, outside) = (*of_mesh.first()?, *of_mesh.last()?);
    let total: f64 = widths.iter().sum();
    if (outside - inside - total).abs() > LAYER_THICKNESS_TOLERANCE_FEET {
        return None;
    }
    // Where each layer ends, from the exterior face inwards; the last one at the other face.
    let mut face = outside;
    let mut ends: Vec<f64> = Vec::with_capacity(widths.len());
    for width in widths {
        face -= width;
        ends.push(face);
    }
    *ends.last_mut()? = f64::NEG_INFINITY;
    let depths = levels(
        of_mesh
            .into_iter()
            .chain(ends.iter().copied().filter(|end| end.is_finite()))
            .collect(),
        SAME_FEET,
    );
    if depths.len() > MOST_DEPTHS {
        return None;
    }
    let mesh = Welded::of(&triangles);
    let mut pieces: Vec<(usize, Piece)> = Vec::new();
    for (&front, &back) in depths.iter().zip(depths.iter().skip(1)) {
        let layer = ends.iter().position(|end| (front + back) / 2.0 > *end)?;
        let at = |share: f64| {
            let mut rings = mesh.section(front + share * (back - front))?;
            // They go round what they hold clockwise.
            for ring in &mut rings {
                ring.reverse();
            }
            Some(rings)
        };
        for piece in Piece::all(between([at(0.25)?, at(0.5)?, at(0.75)?])?, [front, back])? {
            let mut before = pieces.iter_mut().filter(|(at, _)| *at == layer);
            match before.find(|(_, last)| last.goes_on(&piece)) {
                Some((_, last)) => last.take(piece),
                None => pieces.push((layer, piece)),
            }
        }
    }
    let volume: f64 = pieces.iter().map(|(_, piece)| piece.volume()).sum();
    if volume <= 0.0 || !same_volume(volume_of(&triangles), volume) {
        return None;
    }
    pieces
        .iter()
        .map(|(layer, piece)| Some((*layer, piece.solid(&plan, piece.mesh(&plan)?))))
        .collect()
}

/// Where the layers of the wall at `index` meet, to the left of its middle, between its two
/// `faces`. Empty where they aren't known, or don't add up to the wall.
fn layer_faces(model: &IfcModel, index: usize, wall: &WallBox, faces: [f64; 2]) -> Vec<f64> {
    let Some(IfcEntity::BuildingElement {
        type_guid: Some(tag),
        location_feet,
        rotation_radians,
        ..
    }) = model.entities.get(index)
    else {
        return Vec::new();
    };
    let layers = tag
        .parse()
        .ok()
        .and_then(|id: u32| model.element_layers.get(&id));
    let Some(layers) = layers.filter(|layers| !layers.stacked) else {
        return Vec::new();
    };
    let placement = Placement::new(*location_feet, *rotation_radians);
    let [x, y] = layers.exterior_normal;
    let exterior = (
        x * placement.cos + y * placement.sin,
        y * placement.cos - x * placement.sin,
    );
    let [_, outward] = wall.along_and_left(exterior);
    let [right, left] = faces;
    let total: f64 = layers.layers.iter().map(|layer| layer.width_feet).sum();
    if outward.abs() < 0.5 || (left - right - total).abs() > LAYER_THICKNESS_TOLERANCE_FEET {
        return Vec::new();
    }
    let mut face = if outward > 0.0 { left } else { right };
    let mut found = Vec::new();
    for layer in layers
        .layers
        .iter()
        .take(layers.layers.len().saturating_sub(1))
    {
        face -= outward.signum() * layer.width_feet;
        found.push(face);
    }
    found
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
