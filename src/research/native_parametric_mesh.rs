//! Bounded UV-grid meshing for decoded parametric surfaces.

use crate::native_parameters::ObjectGraph;
use crate::native_parametric_surface::ParametricSurface;
use crate::native_saved_mesh::recovery::switch_enabled;
use crate::native_saved_mesh::{FaceMesh, SAME_VERTEX_FEET, close_at_vertex, meet_at_vertex};
use crate::vector_math::distance;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct ParametricMesh {
    pub vertices: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

fn uv_point(v: &crate::graph_value::Fv) -> Result<[f64; 2]> {
    let a = v.as_array().context("UV array")?;
    ensure!(a.len() == 2, "UV dimension");
    let p = [
        a[0].as_f64().context("UV number")?,
        a[1].as_f64().context("UV number")?,
    ];
    ensure!(p.iter().all(|x| x.is_finite()), "nonfinite UV");
    Ok(p)
}

/// The grid a `Face` is meshed on: its surface, the knots along `u` and `v`, the
/// trim loop in the surface's parameters and the parameter rectangle the face
/// spans. Public for `probe_1683_ruled_grids`, which prints what sets a ruled
/// face's cells.
#[derive(Debug)]
pub struct FaceGrid {
    pub surface: ParametricSurface,
    /// The chord's steps along `u` and every trim point's `u`.
    pub u: Vec<f64>,
    /// The chord's steps along `v`, and every trim point's `v` where the face is
    /// meshed on its grid (`rectangular`): a face cut by its trim is cut across at
    /// the chord's steps and at its trim's steps (`trim_steps`).
    pub v: Vec<f64>,
    /// The points of every trim loop, edge after edge: the source of the `u` knots
    /// (and of the `v` knots of a face meshed on its grid).
    pub trim: Vec<[f64; 2]>,
    pub bounds: [[f64; 2]; 2],
    /// Whether the face's one trim loop is the rectangle `bounds`, so that the grid's
    /// cells are the face's; then `loops` is empty.
    pub rectangular: bool,
    repaired_hermite_perimeter: bool,
    /// Where it is not, each trim loop as a closed polygon in the surface's
    /// parameters (the first is the outer one, the others holes), its last point not
    /// repeated; the face is the part of the grid inside them (#1706).
    pub loops: Vec<Vec<[f64; 2]>>,
    /// The edges, by object index, that this face and the plane beside it both draw
    /// straight between the edge's saved points (`keeps_saved_chords`, #2094).
    pub chord_edges: std::collections::BTreeSet<usize>,
    /// Each span between two saved points of those edges, in the surface's parameters:
    /// a trimmed face's vertices along one lie on the line between its ends.
    pub chords: Vec<[[f64; 2]; 2]>,
    pub(crate) anchored_edges: BTreeMap<usize, usize>,
    plane_anchors: BTreeMap<[i64; 2], [f64; 3]>,
}

/// Whether a face on `surface` and a plane draw an edge they share that crosses both
/// of the surface's parameters straight between the edge's saved points. Where each
/// draws such an edge its own way they part by the edge's bow, and the faces measured
/// to meet once both take the saved points are these:
/// - a ruled face with a spline profile (#2094), where Revit's export of the BIM4LCA
///   timber office's flights puts the plane's vertices on those lines;
/// - a surface of revolution, where the faces parted by up to 0.006 ft on Snowdon
///   Towers and the BIM4LCA files (#2098);
/// - a cone, on Snowdon Towers Plumbing (#2098).
///
/// A ruled face between plain curves is left out: the one body measured with such an
/// edge (on Snowdon Towers Architectural) meets no better for the rule.
fn keeps_saved_chords(surface: &ParametricSurface) -> bool {
    use crate::native_parametric_surface::Curve;
    match surface {
        ParametricSurface::RuledSurf {
            profile1, profile2, ..
        } => matches!(profile1, Curve::Hermite { .. }) || matches!(profile2, Curve::Hermite { .. }),
        ParametricSurface::SurfRev { .. } | ParametricSurface::ConeSurf { .. } => true,
        // Not measured at a plane on this branch (#1941 predates #2099).
        ParametricSurface::HermiteSurf { .. } => false,
    }
}

// A face whose trim is the complete rectangle of its parameters (including analytic
// collapsed poles) is meshed on its grid; merely lying on the rectangle's perimeter
// is insufficient. Any other trim, or several loops, is cut into the grid's cells
// (`trimmed_cells`, #1706).
//
// The component comes back with whether `main`'s guard, which refused one with
// an edge naming fewer than two faces anywhere in it, would have refused it:
// such a component is drawn only because the guard was narrowed (#1683).
fn ruled_surface_component(
    g: &ObjectGraph,
    start_face: usize,
) -> Result<(std::collections::BTreeSet<usize>, bool)> {
    // The saved graph does not consistently materialize Edge -> Face pointer
    // records in g.edges.  Resolve the authoritative m_pFace pair on each
    // Edge instead; pointer() also covers token-only references.  Malformed
    // disconnected edges are ignored while building this component index so
    // they cannot taint an otherwise resolvable ruled-surface component.
    let mut adjacency: BTreeMap<usize, std::collections::BTreeSet<usize>> = BTreeMap::new();
    let mut invalid_by_face = std::collections::BTreeSet::new();
    for (edge_index, edge) in g
        .objects
        .iter()
        .enumerate()
        .filter(|(_, object)| object.class_name == "Edge")
    {
        let Some(faces) = edge
            .fields
            .get("m_pFace")
            .and_then(|value| value.as_array())
        else {
            continue;
        };
        let resolved = faces
            .iter()
            .map(|value| {
                crate::native_saved_mesh::pointer(g, edge_index, value)
                    .ok()
                    .flatten()
            })
            .collect::<Vec<_>>();
        let valid_faces = resolved
            .iter()
            .filter_map(|target| *target)
            .filter(|target| {
                g.objects
                    .get(*target)
                    .is_some_and(|object| object.class_name == "Face")
            })
            .collect::<Vec<_>>();
        if faces.len() != 2 || valid_faces.len() != 2 {
            invalid_by_face.extend(valid_faces);
            continue;
        }
        let first = valid_faces[0];
        let second = valid_faces[1];
        adjacency.entry(first).or_default().insert(second);
        adjacency.entry(second).or_default().insert(first);
    }
    let mut component = std::collections::BTreeSet::from([start_face]);
    let mut queue = std::collections::VecDeque::from([start_face]);
    while let Some(face) = queue.pop_front() {
        for &other_face in adjacency.get(&face).into_iter().flatten() {
            if component.insert(other_face) {
                queue.push_back(other_face);
            }
        }
    }
    // An edge that names fewer than two faces leaves a face's neighbours unknown
    // only where it borders a ruled face. The shared grid sizes the ruled faces
    // of a component alike, a ruled face's neighbours are the faces its own
    // edges name, and an edge of a plane or a cylinder that names one face (a
    // boundary of the faces the graph holds, as on four roofs of Snowdon Towers
    // Architectural, #1683) cannot join two ruled faces.
    let ruled = |face: usize| {
        g.objects
            .get(face)
            .and_then(|object| object.fields.get("m_pSurf"))
            .and_then(|value| {
                crate::native_saved_mesh::pointer(g, face, value)
                    .ok()
                    .flatten()
            })
            .and_then(|surface| g.objects.get(surface))
            .is_some_and(|surface| surface.class_name == "RuledSurf")
    };
    if let Some(face) = component
        .iter()
        .find(|face| ruled(**face) && invalid_by_face.contains(face))
    {
        anyhow::bail!("malformed ruled-surface edge is connected to face {face}");
    }
    let refused_before = component.iter().any(|face| invalid_by_face.contains(face));
    Ok((component, refused_before))
}

/// How many rows a ruled face needs between its profiles so that, cut into `steps` along them, no
/// cell's two triangles leave it by more than `bar` feet.
///
/// Its lines from one profile to the other are straight, so a cell leaves them only by its twist:
/// what its four corners lack of a parallelogram, out of their plane. The triangles are off by a
/// quarter of that at most, in the cell's middle. Between two parallel profiles there's none. A
/// profile that is curved has a bow of its own, so there the twist gets a quarter of the bar.
fn ruled_rows(
    profile1: &crate::native_parametric_surface::Curve,
    profile2: &crate::native_parametric_surface::Curve,
    steps: usize,
    bar: f64,
) -> f64 {
    // A collapsed ruled face (a cone to a point) has no twist between its profiles.
    if [profile1, profile2]
        .iter()
        .any(|curve| matches!(curve, crate::native_parametric_surface::Curve::Point(_)))
    {
        return 1.;
    }
    let straight = [profile1, profile2]
        .iter()
        .all(|curve| matches!(curve, crate::native_parametric_surface::Curve::Line { .. }));
    let bar = if straight { bar } else { bar / 4. };
    let corners = |i: usize| {
        [profile1, profile2].map(|curve| {
            let [from, to] = curve.range();
            curve.eval(from + (to - from) * i as f64 / steps as f64)
        })
    };
    let less = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| a[k] - b[k]) };
    let length = |p: [f64; 3]| p.iter().map(|x| x * x).sum::<f64>().sqrt();
    let mut farthest = 0.0_f64;
    let mut before = corners(0);
    for i in 1..=steps {
        let here = corners(i);
        let along = less(here[0], before[0]);
        let across = less(before[1], before[0]);
        let twist = less(less(here[1], here[0]), across);
        let normal = [
            along[1] * across[2] - along[2] * across[1],
            along[2] * across[0] - along[0] * across[2],
            along[0] * across[1] - along[1] * across[0],
        ];
        // A cell with two corners in one place or nearly collinear edges has no stable plane.
        let normal_len = length(normal);
        let off = if normal_len > 1e-9 * length(along) * length(across) {
            (0..3).map(|k| twist[k] * normal[k]).sum::<f64>().abs() / normal_len
        } else {
            length(twist)
        };
        farthest = farthest.max(off);
        before = here;
    }
    (farthest / (4. * bar)).ceil().max(1.)
}

/// The most steps a face's grid may have in one direction.
const AXIS_STEPS: f64 = 10_000.;

/// The most steps [`ruled_rows`] walks for one component, over all of its faces.
const ROW_STEPS: f64 = 100_000.;

/// The most trim loops a face may hold.
const MAX_TRIM_LOOPS: usize = 64;

/// A loop's edges' samples, and beside each the edge's object index where it is drawn
/// straight between its saved points.
type LoopSegments = (Vec<Vec<[f64; 2]>>, Vec<Option<usize>>);

/// The samples of each edge of the loop at `li` of the face `fi`, edge by edge, in the
/// face's parameters and clamped to the surface's envelope `env`. A loop has at least
/// `least` edges. Beside each, where `saved_chords` (the face's surface
/// `keeps_saved_chords`), the edge's object index if it is one the face draws straight
/// between its saved points: its other face's surface is a plane, and its samples,
/// before they are clamped, change both parameters (as the plane's side reads them,
/// `native_saved_mesh::isoparametric_axis`).
fn loop_segments(
    g: &ObjectGraph,
    fi: usize,
    li: usize,
    env: [[f64; 2]; 2],
    least: usize,
    saved_chords: bool,
) -> Result<LoopSegments> {
    use crate::native_saved_mesh::pointer;
    let l = &g.objects[li];
    ensure!(
        ["EdgeLoop", "EdgeLoopWithChainEnvelopes"].contains(&l.class_name.as_str()),
        "unsupported trim loop"
    );
    ensure!(l.fields["m_open"] == false, "open trim loop");
    ensure!(
        pointer(g, li, &l.fields["m_pFace"])? == Some(fi),
        "loop owner mismatch"
    );
    let mut cur = pointer(g, li, &l.fields["m_next"])?.context("empty trim")?;
    let mut seen = std::collections::BTreeSet::new();
    let mut segments = Vec::new();
    let mut chord_edges = Vec::new();
    while cur != li {
        ensure!(seen.insert(cur), "trim edge cycle");
        let e = &g.objects[cur];
        ensure!(e.class_name == "Edge", "nonedge trim member");
        let faces = e.fields["m_pFace"].as_array().context("edge face pair")?;
        ensure!(faces.len() == 2, "edge face pair length");
        let mut side = None;
        for (i, p) in faces.iter().enumerate() {
            if pointer(g, cur, p)? == Some(fi) {
                ensure!(side.is_none(), "ambiguous face side");
                side = Some(i);
            }
        }
        let side = side.context("edge does not belong to face")?;
        let ends = e.fields["m_firstAndLastEdgePnts"]
            .as_array()
            .context("edge endpoints")?;
        ensure!(ends.len() == 2, "edge endpoint count");
        let mut points = vec![uv_point(&ends[0]["uv"][side])?];
        for p in e.fields["m_interiorEdgePnts"]
            .as_array()
            .context("edge interior points")?
        {
            points.push(uv_point(&p["uv"][side])?);
        }
        points.push(uv_point(&ends[1]["uv"][side])?);
        // An edge whose other face does not resolve to a plane is not one: nothing
        // here refuses a face that is drawn without it.
        let chord = saved_chords
            && crate::native_saved_mesh::isoparametric_axis(&points).is_none()
            && pointer(g, cur, &faces[1 - side])
                .ok()
                .flatten()
                .and_then(|other| {
                    let surface = g.objects.get(other)?.fields.get("m_pSurf")?;
                    pointer(g, other, surface).ok().flatten()
                })
                .is_some_and(|si| g.objects.get(si).is_some_and(|s| s.class_name == "Plane"));
        chord_edges.push(chord.then_some(cur));
        segments.push(points);
        cur = pointer(g, cur, &e.fields["m_next"][side])?.context("null trim next")?;
    }
    ensure!(segments.len() >= least, "too few parametric edges");
    ensure!(
        segments.iter().all(|s: &Vec<_>| !s.is_empty()),
        "empty parametric edge"
    );
    for segment in &mut segments {
        for p in segment {
            for k in 0..2 {
                ensure!(
                    p[k] >= env[0][k] - 1e-7 && p[k] <= env[1][k] + 1e-7,
                    "trim outside surface envelope"
                );
                p[k] = p[k].clamp(env[0][k], env[1][k]);
            }
        }
    }
    Ok((segments, chord_edges))
}

/// Whether the edges of a loop join end to end in model coordinates, either way
/// round, and close.
fn loop_closes(surface: &ParametricSurface, segments: &[Vec<[f64; 2]>]) -> Result<bool> {
    for reverse in [false, true] {
        let first = if reverse {
            *segments[0].last().unwrap()
        } else {
            segments[0][0]
        };
        let mut last = if reverse {
            segments[0][0]
        } else {
            *segments[0].last().unwrap()
        };
        let mut valid = true;
        for seg in &segments[1..] {
            let p = surface.evaluate(last[0], last[1])?;
            let a = seg[0];
            let b = *seg.last().unwrap();
            if distance(p, surface.evaluate(a[0], a[1])?) < 1e-7 {
                last = b;
            } else if distance(p, surface.evaluate(b[0], b[1])?) < 1e-7 {
                last = a;
            } else {
                valid = false;
                break;
            }
        }
        if valid
            && distance(
                surface.evaluate(first[0], first[1])?,
                surface.evaluate(last[0], last[1])?,
            ) < 1e-7
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// #2085, for `probe_2085_trim_breaks`: where a loop's edges stop joining, as
/// `loop_closes` reads them.
#[derive(Debug, Clone)]
pub struct TrimBreak {
    /// The loop's place in its face, 0 for the first.
    pub loop_index: usize,
    /// The loop's edges.
    pub edges: usize,
    /// The edges the attempt that joined the most joined before it broke; `edges` where
    /// only the step back to the first point fails.
    pub chained: usize,
    /// From the last joined point to the nearer end of the next edge, or back to the first
    /// point where every edge joined, in model coordinates.
    pub gap: f64,
    /// Whether an edge of the loop not yet joined, other than the next, has an end within
    /// 1e-7 of the last joined point.
    pub other_meets: bool,
    /// The larger of the two parameters' differences across that gap.
    pub param_gap: f64,
    /// The smallest of `JOIN_BOUNDS` within which the whole loop joins, each edge at its
    /// nearer end and back to the first point, either way round; `None` within none.
    pub joins_within: Option<f64>,
    /// The shortest edge's span between its two ends, in model coordinates: an edge shorter
    /// than a bound has both ends within it of the same point.
    pub shortest_edge: f64,
    /// At the bound the loop joins within: each join's parameter gap over the surface's
    /// parameter range, the largest of those that are not a pole or a seam.
    pub small_gap: f64,
    /// Joins whose parameters jump by more than `JUMP` of their range where the point halfway
    /// between them in the parameters is the same point too (a side that collapses: a pole).
    pub pole_joins: usize,
    /// Joins whose parameters jump by more than `JUMP` of their range where the point halfway
    /// between them is not the same point (a seam or another jump).
    pub seam_joins: usize,
}

/// #2085: a join's parameter gap over the surface's range above which it is a jump (a pole
/// or a seam) rather than an edge's end read a little off.
pub const JUMP: f64 = 1e-2;

/// The joins of a loop at `bound`, as `joins_within` makes them on the first way round that
/// joins: the largest relative parameter gap that is not a jump, the pole joins and the
/// seam joins.
fn join_kinds(
    at: &impl Fn([f64; 2]) -> Result<[f64; 3]>,
    segments: &[Vec<[f64; 2]>],
    env: [[f64; 2]; 2],
    bound: f64,
) -> Result<(f64, usize, usize)> {
    let range = [
        (env[1][0] - env[0][0]).abs().max(1e-12),
        (env[1][1] - env[0][1]).abs().max(1e-12),
    ];
    let relative = |p: [f64; 2], q: [f64; 2]| {
        ((p[0] - q[0]).abs() / range[0]).max((p[1] - q[1]).abs() / range[1])
    };
    for reverse in [false, true] {
        let (first, mut last) = if reverse {
            (*segments[0].last().unwrap(), segments[0][0])
        } else {
            (segments[0][0], *segments[0].last().unwrap())
        };
        let mut pairs = Vec::new();
        let mut joined = true;
        for seg in &segments[1..] {
            let p = at(last)?;
            let (a, b) = (seg[0], *seg.last().unwrap());
            let (da, db) = (distance(p, at(a)?), distance(p, at(b)?));
            let (gap, near, other) = if da <= db { (da, a, b) } else { (db, b, a) };
            if gap >= bound {
                joined = false;
                break;
            }
            pairs.push((last, near));
            last = other;
        }
        if !joined || distance(at(first)?, at(last)?) >= bound {
            continue;
        }
        pairs.push((last, first));
        let (mut small, mut poles, mut seams) = (0.0_f64, 0, 0);
        for (p, q) in pairs {
            let gap = relative(p, q);
            if gap <= JUMP {
                small = small.max(gap);
                continue;
            }
            let half = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
            if distance(at(half)?, at(p)?) < bound {
                poles += 1;
            } else {
                seams += 1;
            }
        }
        return Ok((small, poles, seams));
    }
    Ok((f64::NAN, 0, 0))
}

/// #2085: the bounds `TrimBreak::joins_within` tries, in model units (feet).
pub const JOIN_BOUNDS: [f64; 4] = [1e-6, 1e-5, 1e-4, 1e-3];

/// Whether the loop's edges join end to end within `bound` in model coordinates, each edge
/// at its nearer end, and close, either way round.
fn joins_within(
    at: &impl Fn([f64; 2]) -> Result<[f64; 3]>,
    segments: &[Vec<[f64; 2]>],
    bound: f64,
) -> Result<bool> {
    for reverse in [false, true] {
        let (first, mut last) = if reverse {
            (*segments[0].last().unwrap(), segments[0][0])
        } else {
            (segments[0][0], *segments[0].last().unwrap())
        };
        let mut joined = true;
        for seg in &segments[1..] {
            let p = at(last)?;
            let (a, b) = (seg[0], *seg.last().unwrap());
            let (da, db) = (distance(p, at(a)?), distance(p, at(b)?));
            let (gap, other) = if da <= db { (da, b) } else { (db, a) };
            if gap >= bound {
                joined = false;
                break;
            }
            last = other;
        }
        if joined && distance(at(first)?, at(last)?) < bound {
            return Ok(true);
        }
    }
    Ok(false)
}

/// #2085, for `probe_2085_trim_breaks`: the face's surface class and, for each loop of
/// the face whose edges do not join end to end within 1e-7 in model coordinates, where
/// they stop, on the attempt (the first edge either way round) that joins the most.
pub fn trim_breaks(g: &ObjectGraph, fi: usize) -> Result<(String, Vec<TrimBreak>)> {
    use crate::native_saved_mesh::pointer;
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let si = pointer(g, fi, &f.fields["m_pSurf"])?.context("face surface")?;
    let class = g.objects[si].class_name.to_string();
    let surface = ParametricSurface::read(g, si)?;
    let env = surface.bounds();
    let saved_chords = keeps_saved_chords(&surface);
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    let mut breaks = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut next = Some(pointer(g, fi, &f.fields["m_pFirstLoop"])?.context("face loop")?);
    let mut loop_index = 0;
    while let Some(li) = next {
        ensure!(seen.insert(li), "trim loop cycle");
        ensure!(loop_index < MAX_TRIM_LOOPS, "too many trim loops");
        let least = if loop_index == 0 { 2 } else { 1 };
        let (segments, _) = loop_segments(g, fi, li, env, least, saved_chords)?;
        if !loop_closes(&surface, &segments)? {
            let mut best: Option<TrimBreak> = None;
            for reverse in [false, true] {
                let (first, mut last) = if reverse {
                    (*segments[0].last().unwrap(), segments[0][0])
                } else {
                    (segments[0][0], *segments[0].last().unwrap())
                };
                let mut chained = 1;
                let mut gap = None;
                for seg in &segments[1..] {
                    let p = at(last)?;
                    let (a, b) = (seg[0], *seg.last().unwrap());
                    let (da, db) = (distance(p, at(a)?), distance(p, at(b)?));
                    if da < 1e-7 {
                        last = b;
                    } else if db < 1e-7 {
                        last = a;
                    } else {
                        let near = if da <= db { a } else { b };
                        let param_gap = (near[0] - last[0]).abs().max((near[1] - last[1]).abs());
                        gap = Some((da.min(db), param_gap));
                        break;
                    }
                    chained += 1;
                }
                let p = at(last)?;
                let (gap, param_gap) = match gap {
                    Some(gap) => gap,
                    None => (
                        distance(at(first)?, p),
                        (first[0] - last[0]).abs().max((first[1] - last[1]).abs()),
                    ),
                };
                let mut other_meets = false;
                for seg in segments.iter().skip(chained + 1) {
                    if distance(p, at(seg[0])?) < 1e-7
                        || distance(p, at(*seg.last().unwrap())?) < 1e-7
                    {
                        other_meets = true;
                    }
                }
                let found = TrimBreak {
                    loop_index,
                    edges: segments.len(),
                    chained,
                    gap,
                    other_meets,
                    param_gap,
                    joins_within: None,
                    shortest_edge: 0.,
                    small_gap: f64::NAN,
                    pole_joins: 0,
                    seam_joins: 0,
                };
                if best.as_ref().is_none_or(|b| {
                    found.chained > b.chained || (found.chained == b.chained && found.gap < b.gap)
                }) {
                    best = Some(found);
                }
            }
            if let Some(mut b) = best {
                for bound in JOIN_BOUNDS {
                    if joins_within(&at, &segments, bound)? {
                        b.joins_within = Some(bound);
                        break;
                    }
                }
                let mut shortest = f64::INFINITY;
                for seg in &segments {
                    shortest = shortest.min(distance(at(seg[0])?, at(*seg.last().unwrap())?));
                }
                b.shortest_edge = shortest;
                if let Some(bound) = b.joins_within {
                    (b.small_gap, b.pole_joins, b.seam_joins) =
                        join_kinds(&at, &segments, env, bound)?;
                }
                breaks.push(b);
            }
        }
        loop_index += 1;
        next = pointer(g, li, &g.objects[li].fields["m_nextLoop"])?;
    }
    Ok((class, breaks))
}

/// Whether the one loop of a face is the rectangle `min`..`max` of its own
/// parameters: every edge along one of its sides, and the sides covered whole (a
/// revolution's side may collapse to a pole). `Ok(false)` where an edge crosses
/// the rectangle; an error where edges lie on the sides and do not cover them.
fn trim_is_rectangle(
    surface: &ParametricSurface,
    segments: &[Vec<[f64; 2]>],
    min: [f64; 2],
    max: [f64; 2],
    bound: f64,
    try_joined_polygon: bool,
) -> Result<TrimOutline> {
    use crate::native_parametric_surface::Curve;
    let mut sides: [Vec<[f64; 2]>; 4] = std::array::from_fn(|_| Vec::new());
    for seg in segments {
        for pair in seg.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12 {
                continue;
            }
            let (side, axis) = if (a[1] - min[1]).abs() < 1e-7 && (b[1] - min[1]).abs() < 1e-7 {
                (0, 0)
            } else if (a[0] - max[0]).abs() < 1e-7 && (b[0] - max[0]).abs() < 1e-7 {
                (1, 1)
            } else if (a[1] - max[1]).abs() < 1e-7 && (b[1] - max[1]).abs() < 1e-7 {
                (2, 0)
            } else if (a[0] - min[0]).abs() < 1e-7 && (b[0] - min[0]).abs() < 1e-7 {
                (3, 1)
            } else {
                return Ok(TrimOutline::General);
            };
            sides[side].push([a[axis].min(b[axis]), a[axis].max(b[axis])]);
        }
    }
    let mut use_polygon = false;
    for (side, intervals) in sides.iter_mut().enumerate() {
        let axis = if side % 2 == 0 { 0 } else { 1 };
        let corner = if matches!(side, 0 | 3) { min } else { max };
        // Whether two places along this side are one vertex to Revit, in a loop that joins so.
        let one_vertex = |a: f64, b: f64| -> Result<bool> {
            let at = |t: f64| {
                let mut p = corner;
                p[axis] = t;
                surface.evaluate(p[0], p[1])
            };
            Ok(bound >= SAME_VERTEX_FEET && distance(at(a)?, at(b)?) < SAME_VERTEX_FEET)
        };
        // Revit saves no edge as short as that.
        if intervals.is_empty()
            && one_vertex(min[axis], max[axis])?
            && one_vertex(min[axis], min[axis].midpoint(max[axis]))?
        {
            continue;
        }
        if intervals.is_empty() {
            // A revolution's pole, or the explicitly saved point at one
            // end of a ruled patch, collapses a horizontal UV side.
            let v = if side == 0 { min[1] } else { max[1] };
            let ruled_pole = matches!(&surface,
                ParametricSurface::RuledSurf { profile1: Curve::Point(_), .. } if v == 0.)
                || matches!(&surface,
                    ParametricSurface::RuledSurf { profile2: Curve::Point(_), .. } if v == 1.);
            ensure!(
                axis == 0 && (matches!(surface, ParametricSurface::SurfRev { .. }) || ruled_pole),
                "missing rectangular trim side"
            );
            let a = surface.evaluate(min[0], v)?;
            let b = surface.evaluate((min[0] + max[0]) * 0.5, v)?;
            let c = surface.evaluate(max[0], v)?;
            ensure!(
                distance(a, b) < 1e-9 && distance(a, c) < 1e-9,
                "missing noncollapsed trim side"
            );
            continue;
        }
        intervals.sort_by(|a, b| a[0].total_cmp(&b[0]));
        // Keep the joined polygon for narrow gaps. A full rectangle would
        // lose the boundaries of its saved edge segments.
        let within_gap = |a: f64, b: f64| -> Result<bool> {
            if !try_joined_polygon || a >= b {
                return Ok(false);
            }
            Ok(surface.hermite_iso_trim_length_within(axis, corner[1 - axis], a, b, 1e-6))
        };
        let mut end = min[axis];
        for p in intervals {
            if (p[0] - end).abs() >= 1e-7 && !one_vertex(end, p[0])? {
                ensure!(
                    within_gap(end, p[0])?,
                    "overlapping or incomplete trim perimeter"
                );
                use_polygon = true;
            }
            end = p[1];
        }
        if (end - max[axis]).abs() >= 1e-7 && !one_vertex(end, max[axis])? {
            ensure!(within_gap(end, max[axis])?, "incomplete trim perimeter");
            use_polygon = true;
        }
    }
    Ok(if use_polygon {
        TrimOutline::RepairedHermitePerimeter
    } else {
        TrimOutline::Rectangular
    })
}

#[derive(Clone, Copy)]
enum TrimOutline {
    Rectangular,
    General,
    RepairedHermitePerimeter,
}

/// A loop as a closed polygon in the surface's parameters: each edge's samples in the
/// direction that continues the one before, and the last point (the first again)
/// dropped. At `STRICT_JOIN`, the ordinary path requires agreement in both
/// coordinate systems, except along a pole of a surface of revolution
/// ([`pole_between`]): there two ends that are one point in model coordinates
/// but not in the parameters both stay, and the polygon runs along the pole
/// between them. Experimental recovery can join a small parameter gap
/// with a midpoint checked in model space. At a looser `bound`, edges join
/// at their nearer end within it, and where the
/// parameters do not meet the polygon steps across the gap only where it is within
/// `JUMP` of the surface's parameter range; a pole and a seam are still refused there.
fn loop_polygon(
    surface: &ParametricSurface,
    segments: &[Vec<[f64; 2]>],
    bound: f64,
    keeps: &Keeps,
    relaxed: bool,
) -> Result<Vec<[f64; 2]>> {
    if bound >= SAME_VERTEX_FEET {
        return loop_polygon_at_vertices(surface, segments);
    }
    if bound > STRICT_JOIN {
        return loop_polygon_within(surface, segments, bound, keeps);
    }
    let same =
        |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() <= 1e-9 && (a[1] - b[1]).abs() <= 1e-9;
    // A pair that already meets in model space may have slightly different parameters.
    // Compare their gap to the range on each axis, then check the midpoint in model space.
    let range = relaxed.then(|| {
        let env = surface.bounds();
        std::array::from_fn(|axis| (env[1][axis] - env[0][axis]).abs().max(1e-12))
    });
    let near = |p, q| match range {
        Some(range) => parameters_join(p, q, range, STRICT_JOIN),
        None => same(p, q),
    };
    let meet = |p: [f64; 2], q: [f64; 2]| -> Result<[f64; 2]> {
        if same(p, q) {
            return Ok(p);
        }
        let middle = [p[0].midpoint(q[0]), p[1].midpoint(q[1])];
        let point = surface.evaluate(middle[0], middle[1])?;
        ensure!(
            distance(point, surface.evaluate(p[0], p[1])?) < STRICT_JOIN
                && distance(point, surface.evaluate(q[0], q[1])?) < STRICT_JOIN,
            "merged trim join exceeds model-space bound"
        );
        Ok(middle)
    };
    for reverse in [false, true] {
        let mut ring: Vec<[f64; 2]> = if reverse {
            segments[0].iter().rev().copied().collect()
        } else {
            segments[0].clone()
        };
        let mut joined = true;
        // Whether the ring keeps two entries for one point on a pole.
        let mut on_pole = false;
        for seg in &segments[1..] {
            let last = *ring.last().unwrap();
            let p = surface.evaluate(last[0], last[1])?;
            let (a, b) = (seg[0], *seg.last().unwrap());
            if distance(p, surface.evaluate(a[0], a[1])?) < 1e-7 {
                if near(last, a) {
                    *ring.last_mut().unwrap() = meet(last, a)?;
                    ring.extend(seg.iter().skip(1).copied());
                } else if pole_between(surface, last, a)? {
                    // Both ends stay: the polygon runs along the pole between them.
                    ring.extend(seg.iter().copied());
                    on_pole = true;
                } else {
                    joined = false;
                    break;
                }
            } else if distance(p, surface.evaluate(b[0], b[1])?) < 1e-7 {
                if near(last, b) {
                    *ring.last_mut().unwrap() = meet(last, b)?;
                    ring.extend(seg.iter().rev().skip(1).copied());
                } else if pole_between(surface, last, b)? {
                    ring.extend(seg.iter().rev().copied());
                    on_pole = true;
                } else {
                    joined = false;
                    break;
                }
            } else {
                joined = false;
                break;
            }
        }
        if !joined {
            continue;
        }
        let (first, last) = (ring[0], *ring.last().unwrap());
        let closing = distance(
            surface.evaluate(first[0], first[1])?,
            surface.evaluate(last[0], last[1])?,
        );
        if near(first, last) && closing < 1e-7 {
            ring[0] = meet(first, last)?;
            ring.pop();
            ensure!(
                distinct_points(surface, &ring, on_pole)? >= 3,
                "a trim loop needs three points"
            );
            return Ok(ring);
        }
        if closing < 1e-7 && pole_between(surface, last, first)? {
            // Both ends stay here too, so the ring's entries are not its points.
            ensure!(
                distinct_points(surface, &ring, true)? >= 3,
                "a trim loop needs three points"
            );
            return Ok(ring);
        }
    }
    loop_polygon_at_vertices(surface, segments)
}

/// [`loop_polygon`] where the loop's edges end at vertices of Revit's, up to
/// [`SAME_VERTEX_FEET`] apart. Both ends stay ([`meet_at_vertex`]), and the polygon runs between
/// them where that run is at the vertex, too, which it isn't across a seam.
fn loop_polygon_at_vertices(
    surface: &ParametricSurface,
    segments: &[Vec<[f64; 2]>],
) -> Result<Vec<[f64; 2]>> {
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    let same =
        |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() <= 1e-7 && (a[1] - b[1]).abs() <= 1e-7;
    let near = |p: [f64; 2], q: [f64; 2]| {
        let apart = at(p).and_then(|p| Ok(distance(p, at(q)?)));
        apart.is_ok_and(|feet| feet < SAME_VERTEX_FEET)
    };
    // Test reversal in 3D model coordinates, since UV axes can differ in scale on curved surfaces.
    let turns_back = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        let (Ok(a), Ok(b), Ok(c)) = (at(a), at(b), at(c)) else {
            return false;
        };
        (0..3).map(|k| (b[k] - a[k]) * (c[k] - b[k])).sum::<f64>() < 0.
    };
    let at_one_vertex = |p: [f64; 2], q: [f64; 2]| -> Result<bool> {
        let from = at(p)?;
        for t in [0.25, 0.5, 0.75, 1.] {
            let between = std::array::from_fn(|k| p[k] + t * (q[k] - p[k]));
            if distance(from, at(between)?) >= SAME_VERTEX_FEET {
                return Ok(false);
            }
        }
        Ok(true)
    };
    for reverse in [false, true] {
        let mut ring = segments[0].clone();
        if reverse {
            ring.reverse();
        }
        let mut joined = true;
        for seg in &segments[1..] {
            let last = *ring.last().context("empty trim edge")?;
            let p = at(last)?;
            let mut next = seg.clone();
            if distance(p, at(seg[seg.len() - 1])?) < distance(p, at(seg[0])?) {
                next.reverse();
            }
            if same(last, next[0]) {
                ring.extend(next.into_iter().skip(1));
            } else if at_one_vertex(last, next[0])? {
                meet_at_vertex(&mut ring, next, near, turns_back);
            } else {
                joined = false;
                break;
            }
        }
        let (first, last) = (ring[0], ring[ring.len() - 1]);
        if joined && at_one_vertex(last, first)? {
            if same(last, first) {
                ring.pop();
            } else {
                close_at_vertex(&mut ring, near, turns_back);
            }
            if ring.len() >= 3 {
                return Ok(ring);
            }
        }
    }
    anyhow::bail!("a trim loop does not close in the surface's parameters")
}

/// Whether the straight run in the parameters from `p` to `q` is one point in model
/// coordinates by the surface's construction: a pole of a surface of revolution, where
/// its profile meets the axis and every `u` gives the same point. A trim loop around a
/// dome or a half-dome steps along it between two edges whose `u` differ but whose
/// points are the same. Only a surface of revolution qualifies, and only a run along `u`
/// (the same `v` at both ends): every point of the run is then the profile's point at
/// that `v` turned about the axis, so all lie within twice its distance from the axis,
/// which must be under `STRICT_JOIN`. A seam (the profile away from the axis) is not
/// taken for a pole, and no other kind of surface joins here: a `HermiteSurf`'s points
/// between two parameters follow the file's tangents, which its ends do not bound.
fn pole_between(surface: &ParametricSurface, p: [f64; 2], q: [f64; 2]) -> Result<bool> {
    let ParametricSurface::SurfRev { x, y, profile, .. } = surface else {
        return Ok(false);
    };
    if p[1].to_bits() != q[1].to_bits() {
        return Ok(false);
    }
    // Both ends inside the surface's range; `evaluate` refuses either outside it.
    surface.evaluate(p[0], p[1])?;
    surface.evaluate(q[0], q[1])?;
    let at = profile.eval(p[1]);
    // `x (a cos u - b sin u) + y (a sin u + b cos u)` lies within `(|x| + |y|) hypot(a, b)`
    // of the axis, whatever `u`.
    let off_axis = at[0].hypot(at[1]) * (distance(*x, [0.; 3]) + distance(*y, [0.; 3]));
    Ok(2. * off_axis < STRICT_JOIN)
}

/// How many points of `ring` are distinct in model coordinates, counted up to three,
/// where it may keep two entries for one point on a pole; otherwise its length.
fn distinct_points(surface: &ParametricSurface, ring: &[[f64; 2]], on_pole: bool) -> Result<usize> {
    if !on_pole {
        return Ok(ring.len());
    }
    let mut seen: Vec<[f64; 3]> = Vec::with_capacity(3);
    for p in ring {
        let at = surface.evaluate(p[0], p[1])?;
        if seen.iter().all(|s| distance(*s, at) >= STRICT_JOIN) {
            seen.push(at);
            if seen.len() == 3 {
                break;
            }
        }
    }
    Ok(seen.len())
}

/// The join of the strict path, in model units (feet).
const STRICT_JOIN: f64 = 1e-7;

/// #2085 candidate: the largest parameter gap, over the surface's range on its axis, across
/// which the strict path's polygon joins two ends that meet in model coordinates. On the
/// open models every failing join is under 6e-5 of the range or a jump of 1 per cent or
/// more, and on shifatrHtH's save every one is under 1e-4 (#2085).
const STRICT_PARAMETER_GAP: f64 = 1e-4;

/// Whether the polygon may join `p` and `q` in the parameters, on the path a loop's
/// `bound` puts it on: the same point there, or a gap over the surface's `range` within
/// `STRICT_PARAMETER_GAP` on the strict path and within `JUMP` on the bounded one. The
/// polygon and the probe's replay of it (`polygon_breaks`) both ask this.
fn parameters_join(p: [f64; 2], q: [f64; 2], range: [f64; 2], bound: f64) -> bool {
    if (p[0] - q[0]).abs() <= 1e-9 && (p[1] - q[1]).abs() <= 1e-9 {
        return true;
    }
    let gap = ((p[0] - q[0]).abs() / range[0]).max((p[1] - q[1]).abs() / range[1]);
    gap <= if bound > STRICT_JOIN {
        JUMP
    } else {
        STRICT_PARAMETER_GAP
    }
}

/// #2085, for `probe_2085_trim_breaks`: where a loop's polygon in the surface's
/// parameters fails, on the attempt (first edge either way round) that gets furthest.
#[derive(Debug, Clone)]
pub struct PolygonBreak {
    /// The loop's place in its face, 0 for the first.
    pub loop_index: usize,
    /// The loop's edges.
    pub edges: usize,
    /// The edges joined before the join that fails; `edges` where it is the closing step.
    pub joined: usize,
    /// Whether the loop joins only within a bound looser than 1e-7 (the candidate's path).
    pub bounded: bool,
    /// Whether the two points meet in model coordinates within the loop's bound; where
    /// they do not, the polygon fails as `loop_closes` would.
    pub meets: bool,
    /// The larger of the two parameters' differences across the failing join.
    pub param_gap: f64,
    /// That difference over the surface's parameter range on its axis.
    pub relative_gap: f64,
    /// Whether the point halfway across the join in the parameters is the same point in
    /// model coordinates, within the loop's bound (a side that collapses).
    pub halfway_same: bool,
}

/// #2085, for `probe_2085_trim_breaks`: the face's surface class and, for each loop of
/// the face whose polygon in the parameters fails (as `face_grid` builds it), where.
/// #2085, for `probe_2085_trim_breaks`: for a face whose surface keeps saved chords at a
/// plane, how many ends of its chord edges (edges drawn straight to a plane) its polygon
/// holds, how many of those a merged join moved off the edge's own end (the plane beside it
/// keeps that end), and the largest such move in model coordinates.
pub fn merged_chord_ends(g: &ObjectGraph, fi: usize) -> Result<(String, usize, usize, f64)> {
    use crate::native_saved_mesh::pointer;
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let si = pointer(g, fi, &f.fields["m_pSurf"])?.context("face surface")?;
    let class = g.objects[si].class_name.to_string();
    let surface = ParametricSurface::read(g, si)?;
    let env = surface.bounds();
    let saved_chords = keeps_saved_chords(&surface);
    let (mut ends, mut moved, mut largest) = (0usize, 0usize, 0.0_f64);
    if !saved_chords {
        return Ok((class, ends, moved, largest));
    }
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    let mut seen = std::collections::BTreeSet::new();
    let mut next = Some(pointer(g, fi, &f.fields["m_pFirstLoop"])?.context("face loop")?);
    let mut loop_index = 0;
    while let Some(li) = next {
        ensure!(seen.insert(li), "trim loop cycle");
        ensure!(loop_index < MAX_TRIM_LOOPS, "too many trim loops");
        let least = if loop_index == 0 { 2 } else { 1 };
        let (segments, edges) = loop_segments(g, fi, li, env, least, saved_chords)?;
        let bound = if loop_closes(&surface, &segments)? {
            Some(STRICT_JOIN)
        } else {
            loop_join_bound(&surface, &segments)?
        };
        if let Some(ring) =
            bound.and_then(|b| loop_polygon(&surface, &segments, b, &Keeps::new(), false).ok())
        {
            for (seg, edge) in segments.iter().zip(&edges) {
                if edge.is_none() {
                    continue;
                }
                for end in [seg[0], *seg.last().unwrap()] {
                    ends += 1;
                    let nearest = ring
                        .iter()
                        .copied()
                        .min_by(|a, b| {
                            let da = (a[0] - end[0]).hypot(a[1] - end[1]);
                            let db = (b[0] - end[0]).hypot(b[1] - end[1]);
                            da.total_cmp(&db)
                        })
                        .context("empty polygon")?;
                    if (nearest[0] - end[0]).hypot(nearest[1] - end[1]) > 1e-12 {
                        moved += 1;
                        largest = largest.max(distance(at(nearest)?, at(end)?));
                    }
                }
            }
        }
        loop_index += 1;
        next = pointer(g, li, &g.objects[li].fields["m_nextLoop"])?;
    }
    Ok((class, ends, moved, largest))
}

pub fn polygon_breaks(g: &ObjectGraph, fi: usize) -> Result<(String, Vec<PolygonBreak>)> {
    use crate::native_saved_mesh::pointer;
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let si = pointer(g, fi, &f.fields["m_pSurf"])?.context("face surface")?;
    let class = g.objects[si].class_name.to_string();
    let surface = ParametricSurface::read(g, si)?;
    let env = surface.bounds();
    let range = [
        (env[1][0] - env[0][0]).abs().max(1e-12),
        (env[1][1] - env[0][1]).abs().max(1e-12),
    ];
    let saved_chords = keeps_saved_chords(&surface);
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    let mut breaks = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut next = Some(pointer(g, fi, &f.fields["m_pFirstLoop"])?.context("face loop")?);
    let mut loop_index = 0;
    while let Some(li) = next {
        ensure!(seen.insert(li), "trim loop cycle");
        ensure!(loop_index < MAX_TRIM_LOOPS, "too many trim loops");
        let least = if loop_index == 0 { 2 } else { 1 };
        let (segments, _) = loop_segments(g, fi, li, env, least, saved_chords)?;
        let strict = loop_closes(&surface, &segments)?;
        let bound = if strict {
            Some(STRICT_JOIN)
        } else {
            loop_join_bound(&surface, &segments)?
        };
        let failing = match bound {
            Some(bound) => loop_polygon(&surface, &segments, bound, &Keeps::new(), false)
                .is_err()
                .then_some(bound),
            None => None,
        };
        if let Some(bound) = failing {
            // Where the attempt that gets furthest fails, judged as the polygon judges a
            // join on its path, as `parameters_join` judges it.
            let mut best: Option<PolygonBreak> = None;
            for reverse in [false, true] {
                let (first, mut last) = if reverse {
                    (*segments[0].last().unwrap(), segments[0][0])
                } else {
                    (segments[0][0], *segments[0].last().unwrap())
                };
                let mut joined = 1;
                let mut failed: Option<([f64; 2], [f64; 2], bool)> = None;
                for seg in &segments[1..] {
                    let p = at(last)?;
                    let (a, b) = (seg[0], *seg.last().unwrap());
                    let (da, db) = (distance(p, at(a)?), distance(p, at(b)?));
                    let (gap, near, other) = if da <= db { (da, a, b) } else { (db, b, a) };
                    let ok = gap < bound && parameters_join(last, near, range, bound);
                    if !ok {
                        failed = Some((last, near, gap < bound));
                        break;
                    }
                    last = other;
                    joined += 1;
                }
                let (p, q, meets) = match failed {
                    Some(f) => f,
                    None => (last, first, distance(at(first)?, at(last)?) < bound),
                };
                let param_gap = (p[0] - q[0]).abs().max((p[1] - q[1]).abs());
                let relative_gap =
                    ((p[0] - q[0]).abs() / range[0]).max((p[1] - q[1]).abs() / range[1]);
                let half = [(p[0] + q[0]) / 2., (p[1] + q[1]) / 2.];
                let halfway_same = distance(at(half)?, at(p)?) < bound.max(1e-7);
                let found = PolygonBreak {
                    loop_index,
                    edges: segments.len(),
                    joined,
                    bounded: !strict,
                    meets,
                    param_gap,
                    relative_gap,
                    halfway_same,
                };
                // The attempt the polygon fails on is one whose edges meet up to there: the
                // wrong way round breaks at the first join, apart in model coordinates.
                if best
                    .as_ref()
                    .is_none_or(|b| (found.meets, found.joined) > (b.meets, b.joined))
                {
                    best = Some(found);
                }
            }
            breaks.extend(best);
        }
        loop_index += 1;
        next = pointer(g, li, &g.objects[li].fields["m_nextLoop"])?;
    }
    Ok((class, breaks))
}

/// The bounds a trim loop's near ends may join within, in model coordinates: under
/// 0.00001 ft, where two ends count as one point, the bound Griffin chose for a plane's or
/// cylinder's ring (2026-11-21, #2085, RE-497). `JOIN_BOUNDS` keeps the wider ones for the
/// probe's census of where loops would join.
const LOOP_JOIN_BOUNDS: [f64; 2] = [1e-6, 1e-5];

/// #2085 candidate: the smallest of `LOOP_JOIN_BOUNDS` within which the loop's edges join
/// whole, each at its nearer end; `None` where none does, or where an edge is shorter
/// than that bound, so that either of its ends would join.
fn loop_join_bound(surface: &ParametricSurface, segments: &[Vec<[f64; 2]>]) -> Result<Option<f64>> {
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    for bound in LOOP_JOIN_BOUNDS {
        if joins_within(&at, segments, bound)? {
            for seg in segments {
                if distance(at(seg[0])?, at(*seg.last().unwrap())?) < bound {
                    return Ok(None);
                }
            }
            return Ok(Some(bound));
        }
    }
    Ok(None)
}

/// #2085: the gaps of a loop the coordinated join takes, by where each is
/// in the loop (0 the closing gap), and whether it keeps Q, the next edge's end, or P, the
/// loop's own last point ([`crate::native_saved_mesh::coordinated_join_keeps`]).
type Keeps = BTreeMap<usize, bool>;

/// Whether the loop's edges join whole within `bound`, each at its nearer end and none of them
/// shorter than it.
fn joins_whole(
    surface: &ParametricSurface,
    segments: &[Vec<[f64; 2]>],
    bound: f64,
) -> Result<bool> {
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    for seg in segments {
        if distance(at(seg[0])?, at(*seg.last().unwrap())?) < bound {
            return Ok(false);
        }
    }
    joins_within(&at, segments, bound)
}

/// `loop_polygon` at a bound looser than `STRICT_JOIN` (#2085 candidate). A gap at or over
/// `bound` that `keeps` names, under the coordinated join's limit, keeps the end it names
/// instead of the point halfway; a step across a seam or to a pole is still refused.
fn loop_polygon_within(
    surface: &ParametricSurface,
    segments: &[Vec<[f64; 2]>],
    bound: f64,
    keeps: &Keeps,
) -> Result<Vec<[f64; 2]>> {
    let limit = crate::native_saved_mesh::COORDINATED_LIMIT;
    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
    let env = surface.bounds();
    let range = [
        (env[1][0] - env[0][0]).abs().max(1e-12),
        (env[1][1] - env[0][1]).abs().max(1e-12),
    ];
    let same =
        |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() <= 1e-9 && (a[1] - b[1]).abs() <= 1e-9;
    // Whether the polygon may step from `p` to `q` in the parameters: the same point
    // there, or a gap within `JUMP` of the range. A pole and a seam are refused here;
    // the strict path joins across a surface of revolution's pole (`pole_between`).
    let steps = |p: [f64; 2], q: [f64; 2]| -> Result<bool> {
        if same(p, q) {
            return Ok(true);
        }
        let gap = ((p[0] - q[0]).abs() / range[0]).max((p[1] - q[1]).abs() / range[1]);
        Ok(gap <= JUMP)
    };
    // A loose join contributes one vertex. Keeping both ends can leave the
    // adjacent segments crossing inside a strip.
    let meet = |p: [f64; 2], q: [f64; 2]| -> Result<[f64; 2]> {
        if same(p, q) {
            return Ok(p);
        }
        let middle = [p[0].midpoint(q[0]), p[1].midpoint(q[1])];
        let point = at(middle)?;
        ensure!(
            distance(point, at(p)?) < bound && distance(point, at(q)?) < bound,
            "merged trim join exceeds model-space bound"
        );
        Ok(middle)
    };
    for reverse in [false, true] {
        let mut ring: Vec<[f64; 2]> = if reverse {
            segments[0].iter().rev().copied().collect()
        } else {
            segments[0].clone()
        };
        let mut joined = true;
        for (k, seg) in segments.iter().enumerate().skip(1) {
            let last = *ring.last().unwrap();
            let p = at(last)?;
            let (a, b) = (seg[0], *seg.last().unwrap());
            let (da, db) = (distance(p, at(a)?), distance(p, at(b)?));
            let forward = da <= db;
            let (gap, near) = if forward { (da, a) } else { (db, b) };
            // With no keeps this is the loose join's own test, unchanged. As on a cylinder, an
            // approved gap is taken only where the edge's far end is at least the limit away, so
            // that its near end is the only one that could join.
            let keep = keeps
                .get(&k)
                .copied()
                .filter(|_| gap >= bound && gap < limit && da.max(db) >= limit);
            if (gap >= bound && keep.is_none()) || !steps(last, near)? {
                joined = false;
                break;
            }
            let skip = match keep {
                None => {
                    *ring.last_mut().unwrap() = meet(last, near)?;
                    1
                }
                // P, the loop's own point, stays, and the next edge's near end is dropped.
                Some(false) => 1,
                // Q stays: the loop's last point gives way to the next edge's near end.
                Some(true) => {
                    ring.pop();
                    0
                }
            };
            if forward {
                ring.extend(seg.iter().skip(skip).copied());
            } else {
                ring.extend(seg.iter().rev().skip(skip).copied());
            }
        }
        if !joined {
            continue;
        }
        let (first, last) = (ring[0], *ring.last().unwrap());
        let closing = distance(at(first)?, at(last)?);
        if closing < bound && steps(last, first)? {
            ring[0] = meet(first, last)?;
            ring.pop();
            ensure!(ring.len() >= 3, "a trim loop needs three points");
            return Ok(ring);
        }
        // The closing gap: P is the loop's last point and Q its first.
        let wide = closing >= bound && closing < limit;
        if let (Some(&keep_q), true) = (keeps.get(&0), wide && steps(last, first)?) {
            if keep_q {
                ring.pop();
            } else {
                ring.remove(0);
            }
            ensure!(ring.len() >= 3, "a trim loop needs three points");
            return Ok(ring);
        }
    }
    anyhow::bail!("a trim loop does not close in the surface's parameters")
}

/// How far a revolved profile's points lie from the axis (the surface frame's `z`) for
/// the parameters from `lo` to `hi`, never less: the farthest of 64 equal steps' ends,
/// and half a step's length of the most the point can move (`speed`, the length of the
/// profile's derivative at most) added, since the farthest point can lie between two.
fn profile_reach(
    profile: &crate::native_parametric_surface::Curve,
    lo: f64,
    hi: f64,
    speed: f64,
) -> f64 {
    const STEPS: usize = 64;
    let reach = (0..=STEPS)
        .map(|i| {
            let q = profile.eval(lo + (hi - lo) * i as f64 / STEPS as f64);
            q[0].hypot(q[1])
        })
        .fold(0., f64::max);
    reach + speed * (hi - lo).abs() / STEPS as f64 / 2.
}

/// The `v` of every vertex of the trim `rings` that a strip beside it would pass by
/// (#1737): one whose two neighbours are not on opposite sides of its `u`, so that the
/// trim does not run through it from one strip to the next. A step of the trim along
/// its strip boundary has such a vertex at each end, and so has a cusp, the tip of a
/// hole; the strip that the step or the cusp does not bound has a cell edge along the
/// boundary that runs past the vertex, and a cut at its `v` is what makes it one
/// vertex of both strips' cells. Where the trim runs through its vertex, the strips
/// on both sides have it for a corner and the vertex is no cut.
fn trim_steps(rings: &[Vec<[f64; 2]>]) -> Vec<f64> {
    // Which side of `p`'s strip boundary `q` is on, none where it is on it.
    let side = |p: [f64; 2], q: [f64; 2]| -> Option<bool> {
        if q[0] - p[0] > KNOT_TOLERANCE {
            Some(true)
        } else if p[0] - q[0] > KNOT_TOLERANCE {
            Some(false)
        } else {
            None
        }
    };
    let mut steps = Vec::new();
    for ring in rings {
        for (i, &p) in ring.iter().enumerate() {
            let before = ring[(i + ring.len() - 1) % ring.len()];
            let after = ring[(i + 1) % ring.len()];
            let runs_through =
                matches!((side(p, before), side(p, after)), (Some(a), Some(b)) if a != b);
            if !runs_through {
                steps.push(p[1]);
            }
        }
    }
    steps
}

/// The grid the face at `fi` is meshed on, or why it is not meshed (a trim loop
/// that does not close, a ruled face whose neighbours the graph does not resolve,
/// a surface that is not read). A face whose one loop is the rectangle of its
/// parameters is meshed on the grid; any other loop, or several, is cut into its
/// cells: strips between the `u` knots (every trim point's `u` is one) cut across at
/// the chord's `v` steps and at those of the trim's steps (`trim_steps`).
pub fn face_grid(g: &ObjectGraph, fi: usize) -> Result<FaceGrid> {
    use crate::native_parametric_surface::Curve;
    use crate::native_saved_mesh::pointer;
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    ensure!(
        f.fields["m_faceRegions"]
            .as_array()
            .is_some_and(|items| items.is_empty()),
        "face regions need subdivision"
    );
    let si = pointer(g, fi, &f.fields["m_pSurf"])?.context("face surface")?;
    let surface = ParametricSurface::read(g, si)?;
    let env = surface.bounds();
    let research_trim = crate::native_saved_mesh::hermite_recovery_enabled();
    // Every loop of the face, the first the outer one: [loop][edge][sample] in the
    // surface's parameters.
    let mut loops: Vec<Vec<Vec<[f64; 2]>>> = Vec::new();
    let mut seen_loops = std::collections::BTreeSet::new();
    let saved_chords = keeps_saved_chords(&surface);
    let mut chord_edges = std::collections::BTreeSet::new();
    let mut chords = Vec::new();
    let use_anchors = matches!(&surface, ParametricSurface::SurfRev { .. })
        && crate::native_saved_mesh::shared_plane_anchor_enabled();
    let mut anchored_edges = BTreeMap::new();
    let mut plane_anchors = BTreeMap::new();
    let mut bounds = Vec::new();
    let mut keeps = Vec::new();
    // Whether an edge that crosses both parameters is shared with a face that is no plane. Such
    // an edge follows the grid of each of its faces.
    let mut crosses_curved = false;
    let mut next = Some(pointer(g, fi, &f.fields["m_pFirstLoop"])?.context("face loop")?);
    while let Some(li) = next {
        ensure!(seen_loops.insert(li), "trim loop cycle");
        ensure!(loops.len() < MAX_TRIM_LOOPS, "too many trim loops");
        let least = if loops.is_empty() { 2 } else { 1 };
        let (segments, edges) = loop_segments(g, fi, li, env, least, saved_chords)?;
        // Strict and coordinated joins stay available on the default path.
        let (bound, keep) = if loop_closes(&surface, &segments)? {
            (STRICT_JOIN, Keeps::new())
        } else {
            let loose =
                if research_trim && matches!(&surface, ParametricSurface::HermiteSurf { .. }) {
                    loop_join_bound(&surface, &segments)?
                } else {
                    None
                };
            if let Some(bound) = loose {
                (bound, Keeps::new())
            } else {
                // The gaps the coordinated join takes; the polygon still refuses the loop if any
                // other gap is at or over the touching bound.
                let keep: Keeps = crate::native_saved_mesh::coordinated_join_keeps(g, fi, li)?
                    .into_iter()
                    .map(|(at, keep_q, _)| (at, keep_q))
                    .collect();
                if keep.is_empty() {
                    // Keep HermiteSurf inside its measured opt-in repair scope (<= 1e-5 ft).
                    ensure!(
                        !matches!(&surface, ParametricSurface::HermiteSurf { .. })
                            && joins_whole(&surface, &segments, SAME_VERTEX_FEET)?,
                        "disconnected parametric trim in model coordinates"
                    );
                    (SAME_VERTEX_FEET, keep)
                } else {
                    // `loop_join_bound`'s guard, kept: an edge shorter than the bound could join
                    // at either end, so the loop stays refused.
                    let at = |p: [f64; 2]| surface.evaluate(p[0], p[1]);
                    for seg in &segments {
                        ensure!(
                            distance(at(seg[0])?, at(*seg.last().unwrap())?)
                                >= LOOP_JOIN_BOUNDS[LOOP_JOIN_BOUNDS.len() - 1],
                            "disconnected parametric trim in model coordinates"
                        );
                    }
                    (LOOP_JOIN_BOUNDS[LOOP_JOIN_BOUNDS.len() - 1], keep)
                }
            }
        };
        bounds.push(bound);
        keeps.push(keep);
        // The spans come from the clamped samples the loop's polygon is made of, so
        // that a vertex the cells put on one lies on it exactly.
        for (points, edge) in segments.iter().zip(&edges) {
            crosses_curved |=
                edge.is_none() && crate::native_saved_mesh::isoparametric_axis(points).is_none();
            if let Some(edge) = edge {
                chord_edges.insert(*edge);
                chords.extend(points.windows(2).map(|w| [w[0], w[1]]));
                let anchor = if use_anchors {
                    crate::native_saved_mesh::saved_plane_anchor(g, fi, *edge, &surface, points)?
                } else {
                    None
                };
                if let Some(anchor) = anchor {
                    let key = uv_knot_key(anchor.uv);
                    let position = anchor.position;
                    if let Some(other) = plane_anchors.get(&key) {
                        ensure!(
                            distance(*other, position) < 1e-7,
                            "competing shared plane anchors"
                        );
                    } else {
                        plane_anchors.insert(key, position);
                    }
                    anchored_edges.insert(*edge, anchor.sample);
                }
            }
        }
        loops.push(segments);
        next = pointer(g, li, &g.objects[li].fields["m_nextLoop"])?;
    }
    let trim = loops
        .iter()
        .flatten()
        .flatten()
        .copied()
        .collect::<Vec<_>>();
    let min = std::array::from_fn(|k| trim.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
    let max = std::array::from_fn(|k| trim.iter().map(|p| p[k]).fold(f64::NEG_INFINITY, f64::max));
    ensure!(
        max[0] > min[0] && max[1] > min[1],
        "degenerate parametric domain"
    );
    let outline = if loops.len() == 1 {
        let try_joined_polygon = matches!(&surface, ParametricSurface::HermiteSurf { .. })
            && bounds[0] <= 1e-6
            && (research_trim
                || switch_enabled(|| std::env::var_os("RVT_2085_HERMITE_PERIMETER").is_some()));
        trim_is_rectangle(&surface, &loops[0], min, max, bounds[0], try_joined_polygon)?
    } else {
        TrimOutline::General
    };
    let rectangular = matches!(outline, TrimOutline::Rectangular);
    // RE-443 measured only rectangular point/arc patches. The general trim
    // reader (RE-430) must not widen that new surface's measured boundary.
    let collapsed = matches!(
        &surface,
        ParametricSurface::RuledSurf {
            profile1: Curve::Point(_),
            ..
        } | ParametricSurface::RuledSurf {
            profile2: Curve::Point(_),
            ..
        }
    );
    ensure!(
        !collapsed || rectangular,
        "unqualified collapsed ruled trim"
    );
    let polygons = if rectangular {
        Vec::new()
    } else {
        loops
            .iter()
            .zip(bounds.iter().zip(&keeps))
            .map(|(segments, (bound, keep))| {
                loop_polygon(&surface, segments, *bound, keep, research_trim)
            })
            .collect::<Result<Vec<_>>>()?
    };
    const CHORD: f64 = 0.001;
    const HERMITE_CHORD: f64 = 0.0005;
    let length = |p: [f64; 3]| p.iter().map(|x| x * x).sum::<f64>().sqrt();
    let angular = |r: f64| {
        (4. * (CHORD / (2. * r.max(CHORD))).min(1.).sqrt().asin()).min(std::f64::consts::FRAC_PI_2)
    };
    let (du, dv) = match &surface {
        ParametricSurface::SurfRev { profile, .. } => match profile {
            Curve::Point(_) => anyhow::bail!("point revolution profile is unqualified"),
            Curve::Line {
                origin, direction, ..
            } => {
                let radius = [min[1], max[1]]
                    .into_iter()
                    .map(|v| (origin[0] + v * direction[0]).hypot(origin[1] + v * direction[1]))
                    .fold(0., f64::max);
                // A line in one plane with the axis makes a cylinder, a cone or a disc, and lies
                // in it whole. Any other makes a surface that curves along it, too. Where a face
                // of another curved surface shares an edge that crosses the grid, the steps stay:
                // the edge is only as close to the surface as they are.
                let beside = origin[0] * direction[1] - origin[1] * direction[0];
                let in_plane = beside.abs() <= 1e-9 * length(*direction);
                let step = if in_plane && !crosses_curved {
                    max[1] - min[1]
                } else {
                    1. / length(*direction)
                };
                (angular(radius), step)
            }
            // A step around the axis bows from its chord by the radius the
            // profile reaches over the face's own `v`: the grid takes the farthest.
            Curve::Arc { radius, .. } => (
                angular(profile_reach(profile, min[1], max[1], *radius)),
                angular(*radius),
            ),
            // The second derivative of `c + a cos t x + b sin t y` is at most
            // max(a, b) long, so a step in `t` bows no further from its chord
            // than the same step on a circle of that radius.
            Curve::Ellipse { x_len, y_len, .. } => (
                angular(profile_reach(profile, min[1], max[1], x_len.max(*y_len))),
                angular(x_len.max(*y_len)),
            ),
            // A spline profile (RE-311) is cut into the equal steps its largest
            // second difference asks for, and a step around the axis takes the
            // farthest the profile reaches.
            Curve::Hermite { .. } | Curve::Nurbs { .. } => {
                let steps = profile.spline_steps(min[1], max[1], CHORD);
                let speed = profile.speed(min[1], max[1]);
                (
                    angular(profile_reach(profile, min[1], max[1], speed)),
                    (max[1] - min[1]) / steps as f64,
                )
            }
        },
        ParametricSurface::ConeSurf { half_angle, .. } => {
            // The generators are straight: only the angle needs a chord bound.
            let far = min[1].abs().max(max[1].abs());
            (angular(far * half_angle.sin()), 1.)
        }
        // One step across the face: its grid is the knots added below, every node
        // parameter in it and the cuts the curvature of its patches asks for (RE-460).
        ParametricSurface::HermiteSurf { .. } => (max[0] - min[0], max[1] - min[1]),
        ParametricSurface::RuledSurf {
            profile1, profile2, ..
        } => {
            // A face whose neighbours the graph does not resolve is refused: what
            // is drawn from it would hold a hole the graph does not show.
            let (component, narrowed) = ruled_surface_component(g, fi)?;
            if !narrowed {
                // A component `main`'s guard accepted keeps the steps along its
                // profiles that it always had (#1683).
                //
                // A shared normalized grid across ruled patches preserves their
                // common straight generator edges even when profile lengths differ.
                let mut n = 1.0_f64;
                let mut profiles = Vec::new();
                for i in component.into_iter().filter(|i| {
                    g.objects
                        .get(*i)
                        .and_then(|face| face.fields.get("m_pSurf"))
                        .is_some()
                }) {
                    let Some(surface_index) = pointer(g, i, &g.objects[i].fields["m_pSurf"])?
                    else {
                        continue;
                    };
                    if g.objects[surface_index].class_name != "RuledSurf" {
                        continue;
                    }
                    let s = ParametricSurface::read(g, surface_index)?;
                    let ParametricSurface::RuledSurf {
                        profile1, profile2, ..
                    } = s
                    else {
                        continue;
                    };
                    // Each profile's chord (its end less its start) and the
                    // normalized steps its own curvature needs: one per foot
                    // along a line, and the angular step of its largest radius
                    // across an arc or an ellipse.
                    let profile_steps = |c: &Curve| -> ([f64; 3], f64) {
                        let r = c.range();
                        let chord = match c {
                            Curve::Line { direction, .. } => {
                                std::array::from_fn(|k| direction[k] * (r[1] - r[0]))
                            }
                            _ => {
                                let (a, b) = (c.eval(r[0]), c.eval(r[1]));
                                std::array::from_fn(|k| b[k] - a[k])
                            }
                        };
                        let steps = match c {
                            Curve::Point(_) => 1.,
                            Curve::Line { .. } => length(chord).ceil(),
                            Curve::Arc { radius, .. } => {
                                ((r[1] - r[0]).abs() / angular(*radius)).ceil()
                            }
                            Curve::Ellipse { x_len, y_len, .. } => {
                                ((r[1] - r[0]).abs() / angular(x_len.max(*y_len))).ceil()
                            }
                            Curve::Hermite { .. } | Curve::Nurbs { .. } => {
                                c.spline_steps(r[0], r[1], CHORD) as f64
                            }
                        };
                        (chord, steps)
                    };
                    let (da, na) = profile_steps(&profile1);
                    let (db, nb) = profile_steps(&profile2);
                    let mixed = length(std::array::from_fn(|k| da[k] - db[k]));
                    n = n.max((mixed / CHORD).sqrt().ceil()).max(na).max(nb);
                    profiles.push([profile1, profile2]);
                }
                // The walk is once for each face and each step. More than `ROW_STEPS` aren't walked:
                // such a component keeps as many rows as it has steps.
                let rows = if n * profiles.len() as f64 <= ROW_STEPS {
                    let rows =
                        |[one, other]: &[Curve; 2]| ruled_rows(one, other, n as usize, CHORD);
                    profiles.iter().map(rows).fold(1., f64::max)
                } else {
                    n
                };
                (1. / n, 1. / rows)
            } else {
                // Each face takes the grid its own surface needs. Its generators are
                // straight, so a neighbour's finer grid along a shared generator
                // adds vertices on the same line and opens no gap (#1683: one grid
                // for the whole component gave a roof of 23 ruled faces 1.1 million
                // triangles where Revit's own body has 1,259). The normalized steps
                // are the angular step of the largest radius across an arc or an
                // ellipse, none along a line, and the twist: a surface between two
                // lines leaves its corners' plane by the corners' second difference
                // along the plane's normal, so a face whose four corners lie in one
                // plane is flat whatever its profiles' lengths, and any other keeps
                // the whole difference, as before.
                let range_steps = |c: &Curve| -> f64 {
                    let r = c.range();
                    match c {
                        Curve::Point(_) => 1.,
                        Curve::Line { .. } => 1.,
                        Curve::Arc { radius, .. } => {
                            ((r[1] - r[0]).abs() / angular(*radius)).ceil()
                        }
                        Curve::Ellipse { x_len, y_len, .. } => {
                            ((r[1] - r[0]).abs() / angular(x_len.max(*y_len))).ceil()
                        }
                        Curve::Hermite { .. } | Curve::Nurbs { .. } => {
                            c.spline_steps(r[0], r[1], CHORD) as f64
                        }
                    }
                };
                let corner = |u: f64, v: f64| surface.evaluate(u, v);
                let c00 = corner(env[0][0], env[0][1])?;
                let c10 = corner(env[1][0], env[0][1])?;
                let c01 = corner(env[0][0], env[1][1])?;
                let c11 = corner(env[1][0], env[1][1])?;
                let twist: [f64; 3] = std::array::from_fn(|k| c00[k] - c10[k] - c01[k] + c11[k]);
                let a: [f64; 3] = std::array::from_fn(|k| c10[k] - c00[k]);
                let b: [f64; 3] = std::array::from_fn(|k| c01[k] - c00[k]);
                let normal = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                let normal_length = length(normal);
                let flat = normal_length > 0.
                    && (twist.iter().zip(normal).map(|(t, n)| t * n).sum::<f64>() / normal_length)
                        .abs()
                        < 1e-8;
                let twisted = if flat { 0. } else { length(twist) };
                // `u` runs along the profiles, `v` between them. The profiles' arcs
                // ask for steps along `u` alone, and the twist for `twisted / CHORD`
                // cells in all, however they divide between the two: a face of a long
                // arc between two straight generators needs its arc's steps and one
                // cell across, not as many across as along.
                //
                // Between two straight profiles the surface is a bilinear patch, and
                // cut into `n_u * n_v` cells of two triangles it leaves them by
                // `twisted / (4 * n_u * n_v)` at most (at a cell's middle), so a
                // quarter of the cells hold the bar (#1683: the roofs' faces of 11 to
                // 24 ft of twist asked 4 times that). A curved profile adds its own
                // bow, up to the bar, to the twist's, so such a face keeps the margin.
                let straight = matches!(profile1, Curve::Line { .. })
                    && matches!(profile2, Curve::Line { .. });
                let cells = twisted / if straight { 4. * CHORD } else { CHORD };
                let n_u = cells
                    .sqrt()
                    .ceil()
                    .max(range_steps(profile1))
                    .max(range_steps(profile2))
                    .max(1.);
                let n_v = (cells / n_u).ceil().max(1.);
                (1. / n_u, 1. / n_v)
            }
        }
    };
    // RE-443: generators from a point to an arc are straight. Keep the reviewed
    // u grid (the arc-only grid misses the tighter native-reference bounds),
    // but remove redundant subdivisions along v. Trim knots are still added.
    let dv = if collapsed { 1. } else { dv };
    // The chord's steps along axis `k`, with the coordinates `extra` added. A face cut
    // by its trim takes every trim point in `u` (each strip between two `u` knots must
    // be crossed whole by the trim segments that meet it) but in `v` only the steps
    // of its trim (`trim_steps`): a trim point's `v` as a cut ran across the whole
    // face and left a row of thin cells at each, and none of them but the steps is a
    // vertex a strip beside it would pass by (#1737).
    let axis = |k: usize, step: f64, extra: &[f64]| -> Result<Vec<f64>> {
        let count = ((max[k] - min[k]) / step).ceil().max(1.);
        ensure!(
            count.is_finite() && count <= AXIS_STEPS,
            "parametric axis budget exceeded"
        );
        let count = count as usize;
        let mut a = (0..=count)
            .map(|i| min[k] + (max[k] - min[k]) * i as f64 / count as f64)
            .collect::<Vec<_>>();
        a.extend_from_slice(extra);
        a.sort_by(f64::total_cmp);
        a.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
        Ok(a)
    };
    // A Hermite face's grid holds the knots of its patches too (RE-460), cut at half the
    // chord the other surfaces keep: the patch lies within 0.001 ft of Revit's own points
    // on every edge sample measured, and the other half of the bar is left to the mesh.
    let [hermite_u, hermite_v] = surface
        .hermite_knots([min, max], HERMITE_CHORD)?
        .unwrap_or_default();
    let trim_u: Vec<f64> = trim
        .iter()
        .map(|p| p[0])
        .chain(
            // Every polygon's, since the strict path merges joins too (#2085 candidate);
            // a point not merged is a segment's own, already in `trim`.
            polygons.iter().flatten().map(|p| p[0]),
        )
        .chain(hermite_u.iter().copied())
        .collect();
    let trim_v: Vec<f64> = if rectangular {
        trim.iter().map(|p| p[1]).collect::<Vec<_>>()
    } else {
        trim_steps(&polygons)
    }
    .into_iter()
    .chain(hermite_v.iter().copied())
    .collect();
    Ok(FaceGrid {
        u: axis(0, du, &trim_u)?,
        v: axis(1, dv, &trim_v)?,
        surface,
        trim,
        bounds: [min, max],
        rectangular,
        repaired_hermite_perimeter: matches!(outline, TrimOutline::RepairedHermitePerimeter),
        loops: polygons,
        chord_edges,
        chords,
        anchored_edges,
        plane_anchors,
    })
}

pub(crate) fn mesh_grid(g: &ObjectGraph, fi: usize, grid: &FaceGrid) -> Result<ParametricMesh> {
    let flags = g.objects[fi].fields["m_faceFlags_v9"]
        .as_u64()
        .context("face flags")?;
    let orient = flags & 2 == 0;
    if grid.rectangular {
        tessellate_uv(
            &grid.surface,
            &grid.u,
            &grid.v,
            grid.bounds,
            orient,
            2_000_000,
        )
    } else {
        tessellate_trimmed(
            &grid.surface,
            &grid.loops,
            [&grid.u, &grid.v],
            &grid.chords,
            &grid.plane_anchors,
            orient,
            2_000_000,
        )
    }
}

pub fn face(g: &ObjectGraph, fi: usize) -> Result<FaceMesh> {
    face_with_perimeter_evidence(g, fi).map(|(mesh, _)| mesh)
}

pub(crate) fn face_with_perimeter_evidence(g: &ObjectGraph, fi: usize) -> Result<(FaceMesh, bool)> {
    let grid = face_grid(g, fi)?;
    let mesh = mesh_grid(g, fi, &grid)?;
    Ok((
        face_from_mesh(g, fi, grid.trim, mesh)?,
        grid.repaired_hermite_perimeter,
    ))
}

pub(crate) fn face_from_mesh(
    g: &ObjectGraph,
    fi: usize,
    trim_uv: Vec<[f64; 2]>,
    mesh: ParametricMesh,
) -> Result<FaceMesh> {
    let f = &g.objects[fi];
    Ok(FaceMesh {
        face_index: fi,
        face_tag: f.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
        render_style_id: crate::native_metadata::identifier(&f.fields["m_renderStyleId"])?,
        normal: mesh.normals[0],
        vertices: mesh.vertices,
        normals: mesh.normals,
        triangles: mesh.triangles,
        analytic_surface: None,
        trim_uv,
    })
}

pub fn tessellate(
    surface: &ParametricSurface,
    u_segments: usize,
    v_segments: usize,
    max_vertices: usize,
) -> Result<ParametricMesh> {
    ensure!(
        u_segments > 0 && v_segments > 0 && max_vertices > 3 && max_vertices <= u32::MAX as usize,
        "invalid parametric mesh budget"
    );
    let e = surface.bounds();
    let u_count = u_segments
        .checked_add(1)
        .ok_or_else(|| anyhow::anyhow!("U grid overflow"))?;
    let v_count = v_segments
        .checked_add(1)
        .ok_or_else(|| anyhow::anyhow!("V grid overflow"))?;
    let grid_count = u_count
        .checked_mul(v_count)
        .ok_or_else(|| anyhow::anyhow!("parametric mesh vertex count overflow"))?;
    ensure!(
        grid_count <= max_vertices,
        "parametric mesh vertex budget exceeded"
    );
    ensure!(
        grid_count <= u32::MAX as usize,
        "parametric mesh exceeds index range"
    );
    let mut us = Vec::with_capacity(u_count);
    let mut vs = Vec::with_capacity(v_count);
    for i in 0..=u_segments {
        us.push(e[0][0] + (e[1][0] - e[0][0]) * (i as f64 / u_segments as f64));
    }
    for j in 0..=v_segments {
        vs.push(e[0][1] + (e[1][1] - e[0][1]) * (j as f64 / v_segments as f64));
    }
    tessellate_uv(surface, &us, &vs, e, true, max_vertices)
}

pub fn tessellate_uv(
    surface: &ParametricSurface,
    u_knots: &[f64],
    v_knots: &[f64],
    trim: [[f64; 2]; 2],
    orient: bool,
    max_vertices: usize,
) -> Result<ParametricMesh> {
    ensure!(
        u_knots.len() >= 2
            && v_knots.len() >= 2
            && max_vertices > 3
            && max_vertices <= u32::MAX as usize,
        "invalid parametric mesh budget"
    );
    ensure!(
        u_knots.iter().all(|x| x.is_finite())
            && v_knots.iter().all(|x| x.is_finite())
            && u_knots.windows(2).all(|w| w[1] > w[0])
            && v_knots.windows(2).all(|w| w[1] > w[0]),
        "knots must be finite and strictly increasing"
    );
    ensure!(
        trim.iter().flatten().all(|x| x.is_finite())
            && trim[1][0] > trim[0][0]
            && trim[1][1] > trim[0][1],
        "invalid trim rectangle"
    );
    let bounds = surface.bounds();
    ensure!(
        trim[0][0] >= bounds[0][0]
            && trim[1][0] <= bounds[1][0]
            && trim[0][1] >= bounds[0][1]
            && trim[1][1] <= bounds[1][1],
        "trim outside surface envelope"
    );
    let (Some(u_first), Some(u_last), Some(v_first), Some(v_last)) = (
        u_knots.first(),
        u_knots.last(),
        v_knots.first(),
        v_knots.last(),
    ) else {
        anyhow::bail!("empty knot vector");
    };
    ensure!(
        *u_first >= trim[0][0]
            && *u_last <= trim[1][0]
            && *v_first >= trim[0][1]
            && *v_last <= trim[1][1],
        "knots outside trim rectangle"
    );
    let count = u_knots
        .len()
        .checked_mul(v_knots.len())
        .ok_or_else(|| anyhow::anyhow!("parametric mesh vertex count overflow"))?;
    ensure!(
        count <= max_vertices && count <= u32::MAX as usize,
        "parametric mesh vertex budget exceeded"
    );
    let mut vertices = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    for &v in v_knots {
        for &u in u_knots {
            vertices.push(surface.evaluate(u, v)?);
            let mut n = surface.normal(u, v)?;
            if !orient {
                for value in &mut n {
                    *value = -*value;
                }
            }
            normals.push(n);
        }
    }
    let cells = u_knots
        .len()
        .checked_sub(1)
        .zip(v_knots.len().checked_sub(1))
        .and_then(|(u, v)| u.checked_mul(v))
        .ok_or_else(|| anyhow::anyhow!("parametric mesh cell count overflow"))?;
    let mut triangles = Vec::with_capacity(
        cells
            .checked_mul(2)
            .ok_or_else(|| anyhow::anyhow!("parametric triangle count overflow"))?,
    );
    let surface_orient = surface.orientation();
    let winding = surface_orient == orient;
    let stride = u_knots.len();
    for j in 0..v_knots.len() - 1 {
        for i in 0..u_knots.len() - 1 {
            let a = (j * stride + i) as u32;
            let b = a + 1;
            let c = ((j + 1) * stride + i + 1) as u32;
            let d = ((j + 1) * stride + i) as u32;
            let add_triangle =
                |x: u32, y: u32, z: u32, triangles: &mut Vec<[u32; 3]>| -> Result<()> {
                    match keep_triangle(
                        vertices[x as usize],
                        vertices[y as usize],
                        vertices[z as usize],
                    ) {
                        Some(true) => triangles.push(if winding { [x, y, z] } else { [x, z, y] }),
                        Some(false) => {}
                        None => anyhow::bail!("noncollapsed degenerate parametric triangle"),
                    }
                    Ok(())
                };
            add_triangle(a, b, c, &mut triangles)?;
            add_triangle(a, c, d, &mut triangles)?;
        }
    }
    ensure!(
        !triangles.is_empty(),
        "parametric surface produced no triangles"
    );
    Ok(ParametricMesh {
        vertices,
        normals,
        triangles,
    })
}

/// How long (feet) the longest edge of a triangle with no area may be for it to be
/// dust. The knots of a face's grid and those of its trim loops can lie a few
/// millionths of a unit apart, and the cell between two such knots is a sliver of
/// the surface: the ones the 2023 and 2024 samples and the BIM4LCA offices hold
/// have no edge over 3e-5 ft. A tenth of the 0.001 ft the scorers compare vertices
/// at: the crack that dropping such a triangle leaves is narrower than that.
const DUST_EDGE: f64 = 1e-4;
/// How short (feet) an edge is to count as collapsed: its two vertices are one
/// point. A pole is exact, but two parameters that differ by less than the 1e-9 at
/// which two knots are one can still be two vertices (the rounding that numbers
/// them falls between), and on a surface of up to 10 ft to the unit they lie up to
/// 1e-8 ft apart: the ones the 2023 and 2024 samples hold are 1.0e-10 and 6.6e-10.
const COLLAPSED_EDGE: f64 = 1e-8;

/// Whether a triangle of a face's cells is kept: `Some(true)` it has area,
/// `Some(false)` it has none and nothing to lose (an edge collapsed at a pole, or
/// dust), `None` it has none and an edge longer than dust, a needle, which cells of
/// a sound surface and trim never hold and the face is refused for.
fn keep_triangle(p: [f64; 3], q: [f64; 3], r: [f64; 3]) -> Option<bool> {
    let u = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
    let v = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
    let area = (u[1] * v[2] - u[2] * v[1])
        .hypot((u[2] * v[0] - u[0] * v[2]).hypot(u[0] * v[1] - u[1] * v[0]));
    if !area.is_finite() {
        return None;
    }
    if area > 1e-12 {
        return Some(true);
    }
    let square = |x: [f64; 3], y: [f64; 3]| {
        let d = [y[0] - x[0], y[1] - x[1], y[2] - x[2]];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    };
    let edges = [square(p, q), square(q, r), square(r, p)];
    let shortest = edges.iter().copied().fold(f64::INFINITY, f64::min);
    let longest = edges.iter().copied().fold(0.0, f64::max);
    (shortest <= COLLAPSED_EDGE * COLLAPSED_EDGE || longest <= DUST_EDGE * DUST_EDGE)
        .then_some(false)
}

/// How close (in parameter units) a trim point must be to a knot, and two parameters
/// to be one.
const KNOT_TOLERANCE: f64 = 1e-9;
/// Work a hostile file can ask of `trimmed_cells`: strips times trim segments.
const STRIP_BUDGET: usize = 20_000_000;
/// The knots of `v` the trapezoids of `trimmed_cells` may scan in all: each trapezoid
/// walks every one of them to find where to cut it, which `STRIP_BUDGET` does not count,
/// so a hostile trim of many segments over many `v` knots could ask some 4e10 (#1815).
/// It is counted as each trapezoid is cut, as the planar faces' work is
/// (`native_saved_mesh::PLANAR_WORK_BUDGET`, the same 250,000,000, about two seconds of
/// one face).
const CUT_BUDGET: usize = 250_000_000;
/// The text a trimmed face is refused with once its trapezoids' scans pass [`CUT_BUDGET`].
const CUT_BUDGET_EXCEEDED: &str = "trim cut budget exceeded";
/// The most triangles a trimmed face may come to.
const TRIANGLE_BUDGET: usize = 4_000_000;

/// The points of a trimmed face in (u, v) and its triangles, by their indices.
#[cfg(test)]
type Cells = (Vec<[f64; 2]>, Vec<[u32; 3]>);
/// A trim loop's edge between two of its points: the loop, and the edge's first point.
type Span = (usize, usize);
/// The points of a trimmed face in (u, v), its triangles by their indices, and beside
/// each point the span of [`trimmed_cells_on`]'s `spans` it lies on.
type TaggedCells = (Vec<[f64; 2]>, Vec<[u32; 3]>, Vec<Option<Span>>);
/// A span's two ends in the surface's parameters, as `FaceGrid::chords` holds them.
type Chord = [[f64; 2]; 2];
/// A span along a strip's edge: the lower and upper `v` of its ends, and which span.
type Side = (f64, f64, Span);
/// Two points by their parameters rounded to the knot tolerance.
type EndKeys = ([i64; 2], [i64; 2]);

/// One trim segment, oriented so that `u0 < u1`.
#[derive(Clone, Copy)]
struct Segment {
    u0: f64,
    v0: f64,
    u1: f64,
    v1: f64,
    /// The loop edge it is, where that edge is one of the spans asked about.
    span: Option<Span>,
}

impl Segment {
    /// Where the segment is at `u`, exactly at its ends.
    fn at(&self, u: f64) -> f64 {
        if (u - self.u0).abs() <= KNOT_TOLERANCE {
            self.v0
        } else if (u - self.u1).abs() <= KNOT_TOLERANCE {
            self.v1
        } else {
            self.v0 + (u - self.u0) * (self.v1 - self.v0) / (self.u1 - self.u0)
        }
    }
}

fn on_knots(knots: &[f64], x: f64) -> bool {
    let i = knots.partition_point(|k| *k < x - KNOT_TOLERANCE);
    knots
        .get(i)
        .is_some_and(|k| (*k - x).abs() <= KNOT_TOLERANCE)
}

/// The part of the convex polygon `ring` on one side of `v = at`: `v >= at` where
/// `lower`, else `v <= at` (Sutherland-Hodgman against one line).
fn clip_v(ring: &[[f64; 2]], at: f64, lower: bool) -> Vec<[f64; 2]> {
    let keep = |p: [f64; 2]| if lower { p[1] >= at } else { p[1] <= at };
    let mut out = Vec::new();
    for (&a, &b) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        if keep(a) {
            out.push(a);
        }
        if keep(a) != keep(b) {
            let t = (at - a[1]) / (b[1] - a[1]);
            out.push([a[0] + t * (b[0] - a[0]), at]);
        }
    }
    out
}

/// The signed area of a polygon.
fn polygon_area(ring: &[[f64; 2]]) -> f64 {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
        .map(|(a, b)| (a[0] * b[1] - b[0] * a[1]) / 2.0)
        .sum()
}

/// Whether `p` is inside `ring` (even-odd).
fn inside_polygon(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut odd = false;
    for (&a, &b) in ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .take(ring.len())
    {
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            odd = !odd;
        }
    }
    odd
}

/// The area the loops enclose, by even-odd: each loop counts for its own area, added
/// when an even number of the other loops contain it and taken away when an odd
/// number do, whichever way it turns.
fn enclosed_area(loops: &[Vec<[f64; 2]>]) -> f64 {
    loops
        .iter()
        .enumerate()
        .map(|(i, ring)| {
            // A vertex that is not on another loop says which loops contain this one.
            let probe = ring
                .iter()
                .copied()
                .find(|p| {
                    loops.iter().enumerate().all(|(j, other)| {
                        j == i
                            || other
                                .iter()
                                .zip(other.iter().cycle().skip(1))
                                .take(other.len())
                                .all(|(a, b)| point_to_segment(*p, *a, *b) > KNOT_TOLERANCE)
                    })
                })
                .unwrap_or(ring[0]);
            let depth = loops
                .iter()
                .enumerate()
                .filter(|(j, other)| *j != i && inside_polygon(other, probe))
                .count();
            let area = polygon_area(ring).abs();
            if depth.is_multiple_of(2) { area } else { -area }
        })
        .sum()
}

fn point_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0. {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
}

/// [`trimmed_cells_on`] with no spans asked about: the cells alone.
#[cfg(test)]
fn trimmed_cells(loops: &[Vec<[f64; 2]>], u_knots: &[f64], v_knots: &[f64]) -> Result<Cells> {
    let (points, triangles, _) =
        trimmed_cells_on(loops, u_knots, v_knots, &std::collections::BTreeSet::new())?;
    Ok((points, triangles))
}

/// The cells of a face whose trim is not the rectangle of its grid: the region
/// inside `loops` (every loop closed and its last point not repeated; the holes
/// are loops inside the first), cut by the grid's `u_knots` into strips and by
/// `v_knots` across them. The `u` of every point of every loop must be a knot,
/// so that within a strip each trim segment runs from one side to the other and
/// the strip's region is a set of trapezoids between them, which the `v_knots`
/// cut into convex pieces that are fanned into triangles, counter-clockwise in
/// (u, v). A point's `v` need not be a knot: the `v_knots` are the cuts the
/// surface's curvature asks for, and a trim point's `v` as a cut would run across
/// every trapezoid that holds it (#1737). Those the trim does not run through from
/// one strip to the next (`trim_steps`) have to be, or an edge of one strip's cells
/// runs straight past a vertex of the next strip's, a crack inside the face. The
/// triangles must cover the area the loops enclose, or the loops cross each other
/// or themselves. Returns the points in (u, v) and the triangles (#1706).
///
/// Beside each point it returns the span of `spans` it lies on, strictly
/// between the span's ends: each point is made on the trapezoid edges of the segments
/// that bound its cells, so the segment it lies on is known when it is made, and no
/// search is run (#2094). A span along a strip's edge (its two ends at one `u`) holds
/// the points made on the trapezoid sides at that `u` between its ends.
fn trimmed_cells_on(
    loops: &[Vec<[f64; 2]>],
    u_knots: &[f64],
    v_knots: &[f64],
    spans: &std::collections::BTreeSet<Span>,
) -> Result<TaggedCells> {
    ensure!(
        !loops.is_empty() && loops.iter().all(|ring| ring.len() >= 3),
        "a trim loop needs three points"
    );
    let increasing = |knots: &[f64]| {
        knots.len() >= 2
            && knots.iter().all(|k| k.is_finite())
            && knots.windows(2).all(|w| w[1] > w[0])
    };
    ensure!(
        increasing(u_knots) && increasing(v_knots),
        "knots must be finite and strictly increasing"
    );
    let mut segments = Vec::new();
    // The spans along a strip's edge, by their `u` to the knot tolerance: their `v`
    // range and which span.
    let mut sides: BTreeMap<i64, Vec<Side>> = BTreeMap::new();
    for (r, ring) in loops.iter().enumerate() {
        for (i, (&a, &b)) in ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .take(ring.len())
            .enumerate()
        {
            ensure!(
                a.iter().chain(&b).all(|x| x.is_finite()),
                "nonfinite trim point"
            );
            ensure!(
                on_knots(u_knots, a[0]),
                "a trim point's u is not on the grid's knots"
            );
            let span = spans.contains(&(r, i)).then_some((r, i));
            // A segment along a strip's edge bounds no strip.
            if (b[0] - a[0]).abs() <= KNOT_TOLERANCE {
                if let Some(span) = span {
                    sides.entry(knot_key(a[0])).or_default().push((
                        a[1].min(b[1]),
                        a[1].max(b[1]),
                        span,
                    ));
                }
                continue;
            }
            let (p, q) = if a[0] < b[0] { (a, b) } else { (b, a) };
            segments.push(Segment {
                u0: p[0],
                v0: p[1],
                u1: q[0],
                v1: q[1],
                span,
            });
        }
    }
    // The span a side point at `u` lies on, strictly between the span's ends.
    let side_span = |p: [f64; 2]| -> Option<Span> {
        let key = knot_key(p[0]);
        sides
            .range(key.saturating_sub(1)..=key.saturating_add(1))
            .flat_map(|(_, list)| list.iter())
            .find(|(lo, hi, _)| p[1] > lo + KNOT_TOLERANCE && p[1] < hi - KNOT_TOLERANCE)
            .map(|(_, _, span)| *span)
    };
    let mut tags: Vec<Option<Span>> = Vec::new();
    let enclosed = enclosed_area(loops);
    ensure!(
        (u_knots.len() - 1).saturating_mul(segments.len()) <= STRIP_BUDGET,
        "trim strip budget exceeded"
    );
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut index: std::collections::HashMap<(i64, i64), u32> = std::collections::HashMap::new();
    let mut vertex = |p: [f64; 2],
                      tag: Option<Span>,
                      points: &mut Vec<[f64; 2]>,
                      tags: &mut Vec<Option<Span>>|
     -> Result<u32> {
        let key = (knot_key(p[0]), knot_key(p[1]));
        if let Some(&i) = index.get(&key) {
            let held = &mut tags[i as usize];
            if held.is_none() {
                *held = tag;
            }
            return Ok(i);
        }
        let i = u32::try_from(points.len()).context("trim vertex count overflow")?;
        points.push(p);
        tags.push(tag);
        index.insert(key, i);
        Ok(i)
    };
    let mut covered = 0.0;
    let mut cut_work = 0usize;
    for w in u_knots.windows(2) {
        let (left, right) = (w[0], w[1]);
        // Every point is a knot, so a segment that meets the strip crosses all of it.
        let mut active: Vec<&Segment> = segments
            .iter()
            .filter(|s| s.u0 <= left + KNOT_TOLERANCE && s.u1 >= right - KNOT_TOLERANCE)
            .collect();
        if active.is_empty() {
            continue;
        }
        let middle = (left + right) / 2.0;
        // Exclude a segment admitted by endpoint tolerance if it does not
        // cross the interior of this narrow strip.
        if !active.len().is_multiple_of(2) && right - left < KNOT_TOLERANCE {
            active.retain(|s| s.u0 <= middle && middle < s.u1);
        }
        active.sort_by(|a, b| a.at(middle).total_cmp(&b.at(middle)));
        ensure!(
            active.len().is_multiple_of(2),
            "a trim loop is open or crosses itself"
        );
        let mut previous_top = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for pair in active.chunks_exact(2) {
            let (low_left, low_right) = (pair[0].at(left), pair[0].at(right));
            let (high_left, high_right) = (pair[1].at(left), pair[1].at(right));
            ensure!(
                high_left >= low_left - KNOT_TOLERANCE
                    && high_right >= low_right - KNOT_TOLERANCE
                    && low_left >= previous_top.0 - KNOT_TOLERANCE
                    && low_right >= previous_top.1 - KNOT_TOLERANCE,
                "trim segments cross inside a strip"
            );
            previous_top = (high_left, high_right);
            if high_left - low_left <= KNOT_TOLERANCE && high_right - low_right <= KNOT_TOLERANCE {
                continue;
            }
            // A point made on the trapezoid's lower or upper edge lies on that segment.
            let (bottom, top) = (*pair[0], *pair[1]);
            let on = |s: &Segment, p: [f64; 2]| {
                s.span.filter(|_| {
                    p[0] > s.u0 + KNOT_TOLERANCE
                        && p[0] < s.u1 - KNOT_TOLERANCE
                        && (p[1] - s.at(p[0])).abs() <= KNOT_TOLERANCE
                })
            };
            let tag_of = |p: [f64; 2]| {
                on(&bottom, p)
                    .or_else(|| on(&top, p))
                    .or_else(|| side_span(p))
            };
            let trapezoid = [
                [left, low_left],
                [right, low_right],
                [right, high_right],
                [left, high_left],
            ];
            // Cut across at every knot of v inside the trapezoid, each of which it scans.
            cut_work = cut_work.saturating_add(v_knots.len());
            ensure!(cut_work <= CUT_BUDGET, CUT_BUDGET_EXCEEDED);
            let low = low_left.min(low_right);
            let high = high_left.max(high_right);
            let mut cuts = vec![low];
            cuts.extend(
                v_knots
                    .iter()
                    .copied()
                    .filter(|v| *v > low + KNOT_TOLERANCE && *v < high - KNOT_TOLERANCE),
            );
            cuts.push(high);
            for band in cuts.windows(2) {
                let mut piece = clip_v(&clip_v(&trapezoid, band[0], true), band[1], false);
                piece.dedup_by(|a, b| (a[0] - b[0]).abs() <= 1e-12 && (a[1] - b[1]).abs() <= 1e-12);
                if piece.len() > 1 && {
                    let (a, b) = (piece[0], piece[piece.len() - 1]);
                    (a[0] - b[0]).abs() <= 1e-12 && (a[1] - b[1]).abs() <= 1e-12
                } {
                    piece.pop();
                }
                if piece.len() < 3 {
                    continue;
                }
                let first = vertex(piece[0], tag_of(piece[0]), &mut points, &mut tags)?;
                for pair in piece[1..].windows(2) {
                    let area = ((pair[0][0] - piece[0][0]) * (pair[1][1] - piece[0][1])
                        - (pair[1][0] - piece[0][0]) * (pair[0][1] - piece[0][1]))
                        / 2.0;
                    if area <= 0.0 {
                        continue;
                    }
                    covered += area;
                    let b = vertex(pair[0], tag_of(pair[0]), &mut points, &mut tags)?;
                    let c = vertex(pair[1], tag_of(pair[1]), &mut points, &mut tags)?;
                    triangles.push([first, b, c]);
                }
                ensure!(
                    triangles.len() <= TRIANGLE_BUDGET,
                    "trim triangle count overflow"
                );
            }
        }
    }
    ensure!(
        !triangles.is_empty() && (covered - enclosed).abs() <= 1e-9 * enclosed.abs().max(1e-9),
        "the trim loops cross each other or themselves"
    );
    Ok((points, triangles, tags))
}

/// A parameter rounded to the knot tolerance, as `trimmed_cells` numbers its points.
fn knot_key(x: f64) -> i64 {
    (x * 1e9).round() as i64
}
fn uv_knot_key(p: [f64; 2]) -> [i64; 2] {
    p.map(knot_key)
}

/// `vertices`, the model points of a trimmed face's `points`, with every point tagged
/// with a span of `spans` (`trimmed_cells_on`) moved onto the straight line between
/// the span's ends on the surface, at the same fraction of the span (#2094). `None`
/// where no point moves. Each point is read once, so the work is the face's points.
fn on_chords(
    surface: &ParametricSurface,
    points: &[[f64; 2]],
    vertices: &[[f64; 3]],
    tags: &[Option<Span>],
    spans: &BTreeMap<Span, Chord>,
    plane_anchors: &BTreeMap<[i64; 2], [f64; 3]>,
) -> Result<Option<Vec<[f64; 3]>>> {
    if spans.is_empty() {
        return Ok(None);
    }
    let mut ends: BTreeMap<Span, ([f64; 3], [f64; 3])> = BTreeMap::new();
    let mut placed = vertices.to_vec();
    let mut moved = false;
    for (i, tag) in tags.iter().enumerate() {
        let Some(span) = tag else {
            continue;
        };
        let Some(&[a, b]) = spans.get(span) else {
            continue;
        };
        let d = [b[0] - a[0], b[1] - a[1]];
        let length = d[0] * d[0] + d[1] * d[1];
        if length.is_nan() || length <= 0. {
            continue;
        }
        let (from, to) = match ends.get(span) {
            Some(known) => *known,
            None => {
                let endpoint = |uv: [f64; 2]| -> Result<[f64; 3]> {
                    if let Some(&p) = plane_anchors.get(&uv_knot_key(uv)) {
                        Ok(p)
                    } else {
                        surface.evaluate(uv[0], uv[1])
                    }
                };
                let found = (endpoint(a)?, endpoint(b)?);
                ends.insert(*span, found);
                found
            }
        };
        let p = points[i];
        let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / length;
        if t <= 0. || t >= 1. {
            continue;
        }
        placed[i] = std::array::from_fn(|k| from[k] + t * (to[k] - from[k]));
        moved = true;
    }
    Ok(moved.then_some(placed))
}

/// The face's cells inside its trim loops (`trimmed_cells`), on the surface, with the
/// points on `chords` moved onto them where every triangle keeps its area
/// ([`on_chords`]). The triangles turn the way the grid's do for the same orientation.
fn tessellate_trimmed(
    surface: &ParametricSurface,
    loops: &[Vec<[f64; 2]>],
    [u_knots, v_knots]: [&[f64]; 2],
    chords: &[[[f64; 2]; 2]],
    plane_anchors: &BTreeMap<[i64; 2], [f64; 3]>,
    orient: bool,
    max_vertices: usize,
) -> Result<ParametricMesh> {
    // Each chord is the span of the loop edge between the same two points, either way
    // round: the loops' points are the samples the chords were taken from.
    let mut by_ends: BTreeMap<EndKeys, Chord> = BTreeMap::new();
    let key = uv_knot_key;
    for &[a, b] in chords {
        by_ends.insert((key(a), key(b)), [a, b]);
        by_ends.insert((key(b), key(a)), [a, b]);
    }
    let mut spans: BTreeMap<Span, Chord> = BTreeMap::new();
    if !by_ends.is_empty() {
        for (r, ring) in loops.iter().enumerate() {
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                if let Some(chord) = by_ends.get(&(key(a), key(b))) {
                    spans.insert((r, i), *chord);
                }
            }
        }
    }
    let wanted: std::collections::BTreeSet<Span> = spans.keys().copied().collect();
    if !plane_anchors.is_empty() {
        let used_anchors = spans
            .values()
            .flatten()
            .map(|&p| key(p))
            .collect::<std::collections::BTreeSet<_>>();
        ensure!(
            plane_anchors.keys().all(|p| used_anchors.contains(p)),
            "shared plane anchor misses trim chord"
        );
    }
    let (points, cells, tags) = trimmed_cells_on(loops, u_knots, v_knots, &wanted)?;
    ensure!(
        points.len() <= max_vertices && points.len() <= u32::MAX as usize,
        "parametric mesh vertex budget exceeded"
    );
    let mut vertices = Vec::with_capacity(points.len());
    let mut normals = Vec::with_capacity(points.len());
    let mut applied = std::collections::BTreeSet::new();
    for p in &points {
        let k = key(*p);
        let position = if let Some(&a) = plane_anchors.get(&k) {
            applied.insert(k);
            a
        } else {
            surface.evaluate(p[0], p[1])?
        };
        vertices.push(position);
        let mut n = surface.normal(p[0], p[1])?;
        if !orient {
            for value in &mut n {
                *value = -*value;
            }
        }
        normals.push(n);
    }
    ensure!(
        applied.len() == plane_anchors.len(),
        "shared plane anchor misses mesh vertex"
    );
    let winding = surface.orientation() == orient;
    // The cells' triangles on `vertices`, or `None` where one is a needle.
    let triangulate = |vertices: &[[f64; 3]]| -> Option<Vec<[u32; 3]>> {
        let mut triangles = Vec::with_capacity(cells.len());
        for &[a, b, c] in &cells {
            if keep_triangle(
                vertices[a as usize],
                vertices[b as usize],
                vertices[c as usize],
            )? {
                triangles.push(if winding { [a, b, c] } else { [a, c, b] });
            }
        }
        Some(triangles)
    };
    // Points moved onto their spans (`on_chords`) are kept only where every triangle
    // still has area; anything else in that step leaves the face's points on the
    // surface, as they were before it, so that it never refuses a face.
    let chord_positions = on_chords(surface, &points, &vertices, &tags, &spans, plane_anchors);
    let held = if plane_anchors.is_empty() {
        chord_positions.unwrap_or(None)
    } else {
        chord_positions?
    };
    let placed = held.map(|v| (triangulate(&v), v));
    ensure!(
        plane_anchors.is_empty()
            || placed
                .as_ref()
                .is_none_or(|(triangles, _)| triangles.is_some()),
        "shared plane anchor cannot preserve chord triangles"
    );
    let (vertices, triangles) = match placed {
        Some((Some(triangles), drawn)) => (drawn, triangles),
        _ => {
            let triangles =
                triangulate(&vertices).context("noncollapsed degenerate parametric triangle")?;
            (vertices, triangles)
        }
    };
    ensure!(
        !triangles.is_empty(),
        "parametric surface produced no triangles"
    );
    Ok(ParametricMesh {
        vertices,
        normals,
        triangles,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        CUT_BUDGET, CUT_BUDGET_EXCEEDED, Keeps, inside_polygon, keep_triangle, loop_polygon_within,
        profile_reach, trim_steps, trimmed_cells,
    };
    use crate::native_parametric_surface::{Curve, ParametricSurface};

    // How a trimmed face's cutting can run away: many trapezoids each scanning every knot
    // of v, though no knot lies inside any of them and no triangle is made; the count of
    // that work wrapping round; or the count refusing a face it should keep (#1815).
    #[test]
    fn a_trim_whose_trapezoids_scan_too_many_v_knots_is_refused() {
        // One strip, 200 bands of a serpentine loop, each a trapezoid of its own, and
        // 1,500,001 knots of v above them all: 300,000,200 scans asked.
        let mut ring = Vec::new();
        for band in 0..400 {
            let v = band as f64;
            if band % 2 == 0 {
                ring.extend([[0.0, v], [1.0, v]]);
            } else {
                ring.extend([[1.0, v], [0.0, v]]);
            }
        }
        let v_knots: Vec<f64> = (0..1_500_001).map(|k| 10_000.0 + k as f64 * 1e-3).collect();
        assert!(200 * v_knots.len() > CUT_BUDGET);
        let error = trimmed_cells(&[ring], &[0.0, 1.0], &v_knots).unwrap_err();
        assert_eq!(error.to_string(), CUT_BUDGET_EXCEEDED);
    }

    #[test]
    fn a_trim_under_the_cut_budget_is_cut_as_before() {
        // The same loop of four bands over a few knots of v, two of them inside its
        // bands: it is cut whole, every triangle inside the loop and their area the
        // loop's, 2.
        let mut ring = Vec::new();
        for band in 0..4 {
            let v = band as f64;
            if band % 2 == 0 {
                ring.extend([[0.0, v], [1.0, v]]);
            } else {
                ring.extend([[1.0, v], [0.0, v]]);
            }
        }
        check(&[ring], &[0.0, 1.0], &[0.0, 0.5, 2.5, 4.0], 2.0);
    }

    // How a triangle of a face's cells can be wrong, and the one thing that looks
    // wrong and is not.
    #[test]
    fn a_needle_is_refused_whatever_its_area() {
        // Three distinct points on one line, 0.01 ft apart: no area, no collapse.
        assert_eq!(
            keep_triangle([0., 0., 0.], [0.01, 0., 0.], [0.02, 0., 0.]),
            None
        );
        // A hair 0.01 ft long and 1e-11 ft wide: its area is under the floor too.
        assert_eq!(
            keep_triangle([0., 0., 0.], [0.01, 0., 0.], [0.005, 1e-11, 0.]),
            None
        );
    }

    #[test]
    fn non_finite_points_are_never_kept_or_dropped() {
        assert_eq!(
            keep_triangle([0., 0., 0.], [1., 0., 0.], [f64::NAN, 1., 0.]),
            None
        );
        assert_eq!(
            keep_triangle([0., 0., 0.], [1., 0., 0.], [f64::INFINITY, 1., 0.]),
            None
        );
    }

    #[test]
    fn dust_and_a_collapsed_pole_are_dropped_and_a_real_triangle_kept() {
        // The sliver of the BIM4LCA office's 43 toilets: edges 5.6e-8, 1.8e-6, 1.8e-6.
        assert_eq!(
            keep_triangle([0., 0., 0.], [1.8e-6, 0., 0.], [0.9e-6, 5.6e-8, 0.]),
            Some(false)
        );
        // A pole: two of the three points coincide, the third a foot away.
        assert_eq!(
            keep_triangle([0., 0., 0.], [0., 0., 0.], [1., 0., 0.]),
            Some(false)
        );
        // The same where the points are 6.6e-10 ft apart (two parameters one knot
        // tolerance apart), the third 1.1e-3 ft away: still one point.
        assert_eq!(
            keep_triangle([0., 0., 0.], [6.6e-10, 0., 0.], [1.1e-3, 0., 0.]),
            Some(false)
        );
        // A hair 1e-7 ft apart at one end is not one point, and a foot long.
        assert_eq!(
            keep_triangle([0., 0., 0.], [1e-7, 0., 0.], [1., 0., 0.]),
            None
        );
        // Dust has to be all dust: one edge over 1e-4 ft keeps a hair a needle.
        assert_eq!(
            keep_triangle([0., 0., 0.], [2e-4, 0., 0.], [1e-4, 1e-9, 0.]),
            None
        );
        assert_eq!(
            keep_triangle([0., 0., 0.], [1., 0., 0.], [0., 1., 0.]),
            Some(true)
        );
    }

    fn triangle_area(points: &[[f64; 2]], t: &[u32; 3]) -> f64 {
        let (a, b, c) = (
            points[t[0] as usize],
            points[t[1] as usize],
            points[t[2] as usize],
        );
        ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])) / 2.0
    }

    /// Every triangle turns counter-clockwise and lies inside the loops, and their
    /// areas add up to `expected`.
    fn check(
        loops: &[Vec<[f64; 2]>],
        u: &[f64],
        v: &[f64],
        expected: f64,
    ) -> (Vec<[f64; 2]>, Vec<[u32; 3]>) {
        let (points, triangles) = trimmed_cells(loops, u, v).unwrap();
        let mut total = 0.0;
        for t in &triangles {
            assert!(t.iter().all(|i| (*i as usize) < points.len()));
            let area = triangle_area(&points, t);
            assert!(area > 0.0, "{t:?} turns clockwise");
            total += area;
            let middle = [
                (points[t[0] as usize][0] + points[t[1] as usize][0] + points[t[2] as usize][0])
                    / 3.0,
                (points[t[0] as usize][1] + points[t[1] as usize][1] + points[t[2] as usize][1])
                    / 3.0,
            ];
            let inside = loops
                .iter()
                .filter(|ring| inside_polygon(ring, middle))
                .count()
                % 2
                == 1;
            assert!(inside, "{t:?} lies outside the loops at {middle:?}");
        }
        assert!(
            (total - expected).abs() < 1e-9,
            "{total} against {expected}"
        );
        (points, triangles)
    }

    #[test]
    fn an_l_shape_is_covered_once_whichever_way_it_turns() {
        let ccw = vec![vec![
            [0., 0.],
            [2., 0.],
            [2., 1.],
            [1., 1.],
            [1., 2.],
            [0., 2.],
        ]];
        check(&ccw, &[0., 1., 2.], &[0., 1., 2.], 3.0);
        let cw = vec![vec![
            [0., 0.],
            [0., 2.],
            [1., 2.],
            [1., 1.],
            [2., 1.],
            [2., 0.],
        ]];
        check(&cw, &[0., 1., 2.], &[0., 1., 2.], 3.0);
    }

    #[test]
    fn a_near_trim_join_does_not_leave_two_crossing_segments() {
        let surface = ParametricSurface::RuledSurf {
            envelope: [[0., 0.], [1., 1.]],
            orient: true,
            profile1: Curve::line([0., 0., 0.], [1., 0., 0.], [0., 1.]),
            profile2: Curve::line([0., 1., 0.], [1., 0., 0.], [0., 1.]),
        };
        // On the two sloping edges of the trim, the first ends to the right of
        // where the next begins. Keeping both points makes the edges cross.
        let apex = 0.5 + 2e-7;
        let left = 0.5 - 2e-7;
        let mut segments = vec![
            vec![[0., 0.], [apex, apex]],
            vec![[left, apex], [1., 0.]],
            vec![[1., 0.], [1., 1.]],
            vec![[1., 1.], [0., 1.]],
            vec![[0., 1.], [0., 0.]],
        ];
        for _ in 0..2 {
            let ring = loop_polygon_within(&surface, &segments, 1e-6, &Keeps::new()).unwrap();
            let mut knots = vec![0., 0.25, left, apex, 0.75, 1.];
            knots.extend(ring.iter().map(|p| p[0]));
            knots.sort_by(f64::total_cmp);
            knots.dedup();
            check(&[ring], &knots, &[0., 1.], 1. - apex / 2.);
            // The same near join is now the closing step.
            segments.rotate_left(1);
        }
    }

    #[test]
    fn a_hole_is_left_out_whichever_way_it_turns() {
        let outer = vec![[0., 0.], [3., 0.], [3., 3.], [0., 3.]];
        let against = vec![[1., 1.], [1., 2.], [2., 2.], [2., 1.]];
        let along = vec![[1., 1.], [2., 1.], [2., 2.], [1., 2.]];
        let knots = [0., 1., 2., 3.];
        check(&[outer.clone(), against], &knots, &knots, 8.0);
        check(&[outer, along], &knots, &knots, 8.0);
        let ring = vec![
            vec![[0., 0.], [4., 0.], [4., 4.], [0., 4.]],
            vec![[2., 1.], [1., 2.], [2., 3.], [3., 2.]],
        ];
        let knots = [0., 1., 2., 3., 4.];
        check(&ring, &knots, &knots, 14.0);
    }

    #[test]
    fn a_diagonal_trim_is_cut_at_the_knots_it_crosses() {
        let triangle = vec![vec![[0., 0.], [2., 0.], [0., 2.]]];
        let (points, _) = check(&triangle, &[0., 1., 2.], &[0., 1., 2.], 2.0);
        // The diagonal crosses u = 1 at v = 1 and v = 1 at u = 1: one point, not two.
        let at_the_crossing = points
            .iter()
            .filter(|p| (p[0] - 1.0).abs() < 1e-12 && (p[1] - 1.0).abs() < 1e-12)
            .count();
        assert_eq!(at_the_crossing, 1, "{points:?}");
    }

    #[test]
    fn a_strip_with_two_bars_is_covered_without_its_notch() {
        // A C opening to the right: right of u = 1 the strips hold a bar below and a bar above.
        let c = vec![vec![
            [0., 0.],
            [3., 0.],
            [3., 1.],
            [1., 1.],
            [1., 2.],
            [3., 2.],
            [3., 3.],
            [0., 3.],
        ]];
        check(&c, &[0., 1., 3.], &[0., 1., 2., 3.], 7.0);
    }

    #[test]
    fn two_loops_that_share_an_edge_make_one_rectangle() {
        let two = vec![
            vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
            vec![[1., 0.], [2., 0.], [2., 1.], [1., 1.]],
        ];
        check(&two, &[0., 1., 2.], &[0., 1.], 2.0);
    }

    #[test]
    fn a_rectangle_is_cut_at_every_knot() {
        let r = vec![vec![[0., 0.], [3., 0.], [3., 2.], [0., 2.]]];
        let (points, _) = check(&r, &[0., 1., 2., 3.], &[0., 1., 2.], 6.0);
        // Every crossing of a u knot and a v knot is a vertex: how each cell is then split
        // into triangles is not what the name promises.
        for u in [0., 1., 2., 3.] {
            for v in [0., 1., 2.] {
                assert!(
                    points
                        .iter()
                        .any(|p| (p[0] - u).abs() < 1e-12 && (p[1] - v).abs() < 1e-12),
                    "no vertex at ({u}, {v}): {points:?}"
                );
            }
        }
    }

    #[test]
    fn a_loop_that_crosses_itself_is_refused() {
        let bowtie = vec![vec![[0., 0.], [2., 2.], [2., 0.], [0., 2.]]];
        assert!(trimmed_cells(&bowtie, &[0., 2.], &[0., 2.]).is_err());
    }

    // How cutting at the chord's `v` steps alone can go wrong: a strip's trapezoid is
    // left without a cover, a corner of the trim is dropped, or the cuts are made
    // at the trim's own `v` again.
    #[test]
    fn a_trim_point_between_the_v_knots_is_a_corner_and_not_a_cut() {
        // The eaves (0, 1.5) and (2, 1.5) and the apex (1, 2.5) of a house lie
        // between the knots of v; its area is 3 + 1.
        let house = vec![vec![[0., 0.], [2., 0.], [2., 1.5], [1., 2.5], [0., 1.5]]];
        let u = [0., 1., 2.];
        let (points, triangles) = check(&house, &u, &[0., 1., 2., 3.], 4.0);
        for corner in &house[0] {
            assert!(
                points
                    .iter()
                    .any(|p| (p[0] - corner[0]).abs() < 1e-12 && (p[1] - corner[1]).abs() < 1e-12),
                "{corner:?} is not a vertex"
            );
        }
        // Cut at the v of the eaves and the apex as well, the same house takes more
        // cells.
        let (_, cut_everywhere) = check(&house, &u, &[0., 1., 1.5, 2., 2.5, 3.], 4.0);
        assert_eq!(triangles.len(), 12);
        assert!(cut_everywhere.len() > triangles.len());
        // Knots that do not reach the trim's v range cut only where they lie.
        check(&house, &u, &[1., 1.2], 4.0);
    }

    #[test]
    fn a_point_on_a_vertical_side_between_the_v_knots_is_covered_all_the_same() {
        // (2, 1) lies on the side u = 2 between (2, 0) and (2, 2), and on no knot of v.
        let r = vec![vec![[0., 0.], [2., 0.], [2., 1.], [2., 2.], [0., 2.]]];
        check(&r, &[0., 1., 2.], &[0., 2.], 4.0);
    }

    #[test]
    fn a_point_off_the_u_knots_a_nonfinite_point_and_bad_knots_are_refused() {
        let off = vec![vec![[0., 0.], [2., 0.], [2.5, 2.], [0., 2.]]];
        assert!(trimmed_cells(&off, &[0., 2.], &[0., 2.]).is_err());
        let nan = vec![vec![[0., 0.], [1., 0.], [f64::NAN, 1.]]];
        assert!(trimmed_cells(&nan, &[0., 1.], &[0., 1.]).is_err());
        let square = vec![vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]]];
        assert!(trimmed_cells(&square, &[0.], &[0., 1.]).is_err());
        assert!(trimmed_cells(&square, &[1., 0.], &[0., 1.]).is_err());
        assert!(trimmed_cells(&[vec![[0., 0.], [1., 0.]]], &[0., 1.], &[0., 1.]).is_err());
        assert!(trimmed_cells(&[], &[0., 1.], &[0., 1.]).is_err());
    }

    // The farthest a revolved profile reaches from the axis, which sets the grid's steps
    // around it: short by any amount and a face's grid would be coarser than its chord.
    fn arc(centre: f64, radius: f64, range: [f64; 2]) -> Curve {
        Curve::Arc {
            center: [centre, 0., 0.],
            x: [1., 0., 0.],
            y: [0., 1., 0.],
            radius,
            range,
        }
    }

    #[test]
    fn the_reach_is_never_less_than_the_farthest_point_of_the_profile() {
        // The farthest point is at t = 0, centre + radius, and no step of 64 ends on it.
        let profile = arc(2., 3., [-0.0013, 0.0007]);
        assert!(profile_reach(&profile, -0.0013, 0.0007, 3.) >= 5.);
        // The whole circle, where the farthest is on a step.
        let circle = arc(0.5, 0.25, [0., std::f64::consts::TAU]);
        assert!(profile_reach(&circle, 0., std::f64::consts::TAU, 0.25) >= 0.75 - 1e-12);
        // An ellipse of axes 2 and 1 about a centre 1 from the axis reaches 3 at t = 0.
        let ellipse = Curve::Ellipse {
            center: [1., 0., 0.],
            x: [1., 0., 0.],
            y: [0., 1., 0.],
            x_len: 2.,
            y_len: 1.,
            range: [-0.4, 0.3],
        };
        assert!(profile_reach(&ellipse, -0.4, 0.3, 2.) >= 3.);
    }

    #[test]
    fn a_part_of_the_profile_that_stays_near_the_axis_does_not_pay_for_the_rest() {
        // A circle of radius 3 about a centre 0.7 from the axis reaches 3.7 on its far side,
        // but the part of it from 3.0 to 3.6 radians lies on the near side, 2.3 to 2.4 from it.
        let profile = arc(0.7, 3., [0., std::f64::consts::TAU]);
        let part = profile_reach(&profile, 3.0, 3.6, 3.);
        let at = |t: f64| (0.7 + 3. * t.cos()).hypot(3. * t.sin());
        assert!(part >= at(3.0).max(at(3.6)) - 1e-9);
        assert!(part < 2.5, "{part}");
        // The bound the whole circle gave, centre plus twice the radius, was 6.7.
        assert!(part < 6.7 / 2.);
    }

    #[test]
    fn a_range_of_one_parameter_reaches_the_point_and_a_reversed_range_the_same_as_its_order() {
        let profile = arc(1., 1., [0., 1.]);
        let one = profile_reach(&profile, 0.5, 0.5, 1.);
        let point = profile.eval(0.5);
        assert!((one - point[0].hypot(point[1])).abs() < 1e-12);
        let forward = profile_reach(&profile, 0.2, 0.9, 1.);
        let backward = profile_reach(&profile, 0.9, 0.2, 1.);
        assert!((forward - backward).abs() < 1e-12);
    }

    /// The edges one triangle uses that are not along the trim: a crack inside the cells,
    /// where the edge of one strip's cells runs straight past a vertex of the next strip's.
    fn free_edges_off_the_trim(
        points: &[[f64; 2]],
        triangles: &[[u32; 3]],
        loops: &[Vec<[f64; 2]>],
    ) -> Vec<(u32, u32)> {
        let mut uses = std::collections::BTreeMap::new();
        for t in triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let on_segment = |p: [f64; 2], a: [f64; 2], b: [f64; 2]| {
            let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            let dot = (p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]);
            let length2 = (b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2);
            cross.abs() < 1e-9 && dot > -1e-9 && dot < length2 + 1e-9
        };
        uses.into_iter()
            .filter(|(_, count)| *count == 1)
            .map(|(edge, _)| edge)
            .filter(|(i, j)| {
                !loops.iter().any(|ring| {
                    ring.iter()
                        .zip(ring.iter().cycle().skip(1))
                        .take(ring.len())
                        .any(|(a, b)| {
                            on_segment(points[*i as usize], *a, *b)
                                && on_segment(points[*j as usize], *a, *b)
                        })
                })
            })
            .collect()
    }

    #[test]
    fn the_vertices_a_strip_beside_passes_by_are_the_steps_and_the_cusps() {
        let steps = |rings: &[Vec<[f64; 2]>]| {
            let mut v = trim_steps(rings);
            v.sort_by(f64::total_cmp);
            v.dedup();
            v
        };
        // An L: every corner is the end of a step along a strip boundary.
        let l = vec![vec![
            [0., 0.],
            [2., 0.],
            [2., 1.],
            [1., 1.],
            [1., 2.],
            [0., 2.],
        ]];
        assert_eq!(steps(&l), vec![0., 1., 2.]);
        // A diamond: the trim runs through its top and bottom vertices, and its left and
        // right ends are cusps.
        let diamond = vec![vec![[1., 0.], [2., 1.], [1., 2.], [0., 1.]]];
        assert_eq!(steps(&diamond), vec![1.]);
        // A square with a diamond hole: the hole's left and right tips are cusps the
        // strips beside them pass by, and its top and bottom vertices are run through.
        let outer = vec![[0., 0.], [4., 0.], [4., 4.], [0., 4.]];
        let hole = vec![[1., 2.], [2., 3.], [3., 2.], [2., 1.]];
        assert_eq!(steps(&[outer, hole]), vec![0., 2., 4.]);
    }

    #[test]
    fn a_step_of_the_trim_is_a_vertex_of_the_strips_on_both_sides_of_it_when_its_v_is_a_knot() {
        let l = vec![vec![
            [0., 0.],
            [2., 0.],
            [2., 1.],
            [1., 1.],
            [1., 2.],
            [0., 2.],
        ]];
        let u = [0., 1., 2.];
        // Cut at the chord's steps alone, the strip on the left runs straight past the
        // corner (1, 1) of the strip on the right: a crack inside the cells.
        let (points, triangles) = check(&l, &u, &[0., 2.], 3.0);
        assert!(!free_edges_off_the_trim(&points, &triangles, &l).is_empty());
        // With the v of the trim's steps as knots, no edge of the cells is free off the trim.
        let mut v = vec![0., 2.];
        v.extend(trim_steps(&l));
        v.sort_by(f64::total_cmp);
        v.dedup();
        let (points, triangles) = check(&l, &u, &v, 3.0);
        assert!(free_edges_off_the_trim(&points, &triangles, &l).is_empty());
    }
}
