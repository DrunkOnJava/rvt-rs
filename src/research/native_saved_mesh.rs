//! Tessellation of bounded saved planar and cylindrical BRep faces. No application or vendor runtime.
use crate::graph_value::Fv;
use crate::native_graphics_traversal::Placed;
use crate::native_parameters::ObjectGraph;
use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub(crate) mod level_faces;
mod planar_corner;
pub(crate) mod recovery;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceMesh {
    pub face_index: usize,
    pub face_tag: i64,
    pub render_style_id: i64,
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub normal: [f64; 3],
    #[serde(default)]
    pub normals: Vec<[f64; 3]>,
    #[serde(default)]
    pub analytic_surface: Option<AnalyticCylinder>,
    #[serde(default)]
    pub trim_uv: Vec<[f64; 2]>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticCylinder {
    pub center: [f64; 3],
    pub radius: f64,
    pub x_vec: [f64; 3],
    pub y_vec: [f64; 3],
    pub z_vec: [f64; 3],
    pub orient_flag: bool,
    pub u_range: [f64; 2],
    pub v_range: [f64; 2],
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CylinderTessellationProfile {
    pub chord_error: f64,
    pub max_v_edge: f64,
}
impl Default for CylinderTessellationProfile {
    fn default() -> Self {
        Self {
            chord_error: 0.001,
            max_v_edge: 1.0,
        }
    }
}
struct PointerIndex<'a> {
    graph: &'a ObjectGraph,
    lookup: &'a crate::native_parameters::PointerLookup,
}
impl<'a> PointerIndex<'a> {
    fn new(graph: &'a ObjectGraph) -> Self {
        Self {
            graph,
            lookup: graph.lookup(),
        }
    }
    fn resolve(&self, source: usize, v: &Fv) -> Result<Option<usize>> {
        let g = self.graph;
        let t = v["pointer_token"]
            .as_u64()
            .context("missing pointer token")?;
        if t == 0 {
            return Ok(None);
        }
        let off = v["offset"].as_u64().context("pointer offset")? as usize;
        let edges = self
            .lookup
            .edges
            .get(&(source, off))
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if edges.len() == 1 {
            let e = &g.edges[edges[0]];
            let target = g
                .objects
                .get(e.target_object_index)
                .context("pointer target out of bounds")?;
            ensure!(
                e.pointer_token as u64 == t && target.class_tag == e.target_class_tag,
                "pointer edge metadata mismatch"
            );
            if let Some(tag) = v["class_tag"].as_u64() {
                ensure!(
                    tag == target.class_tag as u64,
                    "pointer target class mismatch"
                )
            }
            return Ok(Some(e.target_object_index));
        }
        ensure!(edges.is_empty(), "ambiguous pointer edge");
        ensure!(t != u32::MAX as u64, "unresolved anonymous pointer");
        let objs = self.lookup.tokens.get(&t).map(Vec::as_slice).unwrap_or(&[]);
        ensure!(objs.len() == 1, "unresolved or ambiguous token {t}");
        Ok(Some(objs[0]))
    }
}
pub fn pointer(g: &ObjectGraph, source: usize, v: &Fv) -> Result<Option<usize>> {
    PointerIndex::new(g).resolve(source, v)
}
fn point<const N: usize>(v: &Fv) -> Result<[f64; N]> {
    let a = v.as_array().context("point array")?;
    ensure!(a.len() == N, "point dimension");
    let mut p = [0.; N];
    for (i, x) in a.iter().enumerate() {
        p[i] = x.as_f64().context("point number")?;
        ensure!(p[i].is_finite(), "nonfinite point")
    }
    Ok(p)
}
/// The angle, in degrees, within which a stored facet normal must lie of its
/// facet's winding normal for [`normals_follow_winding`] (RE-342).
pub const NORMAL_WINDING_TOLERANCE_DEGREES: f64 = 0.1;
/// Whether `normals` holds one stored normal per facet of `facets` and every
/// one lies within [`NORMAL_WINDING_TOLERANCE_DEGREES`] of the winding normal
/// of its facet over `points`. A facet whose corners are collinear or out of
/// range, a stored normal of no length and one that is not a number make it
/// false, and so does a mesh of no facets, which has nothing that follows
/// anything. A mesh that binds its normals per facet (`m_normalsFlag` 2) is
/// read only where this holds (RE-342): the stored normal is never taken on
/// trust.
pub fn normals_follow_winding(
    points: &[[f64; 3]],
    facets: &[[u32; 3]],
    normals: &[[f64; 3]],
) -> bool {
    let limit = NORMAL_WINDING_TOLERANCE_DEGREES.to_radians().cos();
    !facets.is_empty()
        && facets.len() == normals.len()
        && facets.iter().zip(normals).all(|(facet, stored)| {
            let corner = |i: u32| points.get(i as usize).copied();
            let (Some(a), Some(b), Some(c)) =
                (corner(facet[0]), corner(facet[1]), corner(facet[2]))
            else {
                return false;
            };
            let winding = crate::vector_math::cross(
                crate::vector_math::sub(b, a),
                crate::vector_math::sub(c, a),
            );
            let winding_length = crate::vector_math::dot(winding, winding).sqrt();
            let stored_length = crate::vector_math::dot(*stored, *stored).sqrt();
            winding_length > 1e-12
                && stored_length > 1e-9
                && crate::vector_math::dot(winding, *stored) / (winding_length * stored_length)
                    >= limit
        })
}
/// Whether no facet is turned over, by `normals`, one for each of `points` (`m_normalsFlag` 0):
/// one is where the normal of each of its corners points against its winding (RE-643). A normal
/// is the mean of the facets around its point, so where two steep sides meet it can lean more
/// than a right angle from one of them.
fn point_normals_follow_winding(
    points: &[[f64; 3]],
    facets: &[[u32; 3]],
    normals: &[[f64; 3]],
) -> bool {
    use crate::vector_math::{cross, dot, sub};
    points.len() == normals.len()
        && facets.iter().all(|facet| {
            let [a, b, c] = facet.map(|at| points[at as usize]);
            let winding = cross(sub(b, a), sub(c, a));
            facet
                .iter()
                .any(|at| dot(winding, normals[*at as usize]) >= 0.0)
        })
}
fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-7
}
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn area(r: &[[f64; 2]]) -> f64 {
    (0..r.len())
        .map(|i| r[i][0] * r[(i + 1) % r.len()][1] - r[(i + 1) % r.len()][0] * r[i][1])
        .sum::<f64>()
        / 2.
}
fn retain_boundary_points(
    points: &[[f64; 2]],
    boundary_edges: &BTreeSet<(u32, u32)>,
    triangles: &mut Vec<[u32; 3]>,
    work: &mut u64,
) -> Result<()> {
    retain_boundary_points_within(points, boundary_edges, triangles, work, PLANAR_WORK_BUDGET)
}

/// [`retain_boundary_points`] charging its work to `work`, the face's, and refusing the
/// face once that is past `budget` (#1748): one unit for each edge of a triangle it
/// tests against a point, and as many more as there are boundary edges where that edge
/// has to be tested against all of them.
fn retain_boundary_points_within(
    points: &[[f64; 2]],
    boundary_edges: &BTreeSet<(u32, u32)>,
    triangles: &mut Vec<[u32; 3]>,
    work: &mut u64,
    budget: u64,
) -> Result<()> {
    // Which points a triangle uses, kept as splits add them, instead of a
    // search of every triangle for every point.
    let mut used = vec![false; points.len()];
    for &vertex in triangles.iter().flatten() {
        if let Some(slot) = used.get_mut(vertex as usize) {
            *slot = true;
        }
    }
    for pi in 0..points.len() {
        if used[pi] {
            continue;
        }
        let p = points[pi];
        let mut split = None;
        for (ti, t) in triangles.iter().enumerate() {
            for edge in 0..3 {
                let a = t[edge] as usize;
                let b = t[(edge + 1) % 3] as usize;
                *work += 1;
                ensure!(*work <= budget, PLANAR_BUDGET_EXCEEDED);
                // Only an edge that contains this sample can restore it.
                // Check that before scanning the original boundary edges.
                let ab = [points[b][0] - points[a][0], points[b][1] - points[a][1]];
                let ap = [p[0] - points[a][0], p[1] - points[a][1]];
                let length2 = ab[0] * ab[0] + ab[1] * ab[1];
                let dot = ap[0] * ab[0] + ap[1] * ab[1];
                if !(length2 > 1e-24
                    && dot > 1e-12
                    && dot < length2 - 1e-12
                    && cross(points[a], points[b], p).abs() <= 1e-8)
                {
                    continue;
                }
                let edge_key = (
                    t[edge].min(t[(edge + 1) % 3]),
                    t[edge].max(t[(edge + 1) % 3]),
                );
                let on_edge = boundary_edges.contains(&edge_key);
                if !on_edge {
                    *work += boundary_edges.len() as u64;
                    ensure!(*work <= budget, PLANAR_BUDGET_EXCEEDED);
                }
                let boundary_line = on_edge
                    || boundary_edges.iter().any(|(u, v)| {
                        cross(points[*u as usize], points[*v as usize], points[a]).abs() <= 1e-8
                            && cross(points[*u as usize], points[*v as usize], points[b]).abs()
                                <= 1e-8
                            && cross(points[*u as usize], points[*v as usize], p).abs() <= 1e-8
                    });
                if boundary_line {
                    let c = t[(edge + 2) % 3];
                    split = Some((
                        ti,
                        [t[edge], pi as u32, c],
                        [pi as u32, t[(edge + 1) % 3], c],
                    ));
                    break;
                }
            }
            if split.is_some() {
                break;
            }
        }
        // A ring that repeats its first point as its last (a conduit's end
        // cap, its two samples 1e-12 ft apart) leaves the copy out of every
        // triangle: the point is there already, through its twin.
        if split.is_none() && (0..points.len()).any(|j| j != pi && used[j] && close(points[j], p)) {
            used[pi] = true;
            continue;
        }
        let Some((ti, first, second)) = split else {
            bail!("boundary sample was discarded by triangulation")
        };
        triangles[ti] = first;
        triangles.push(second);
        used[pi] = true;
    }
    Ok(())
}

/// How far the chord between two neighbouring points of a crossing edge may leave
/// the edge (feet): a quarter of the 0.001 ft bar the scorers hold meshes to (#1706).
const EDGE_SAGITTA: f64 = 2.5e-4;
/// The most times a span between two samples is halved. A halving takes off most of a
/// chord's deviation (a half, not three quarters, where the point found splits a steep
/// span unevenly), so a smooth edge settles in a dozen; one still above the bound at
/// the limit never settles.
const EDGE_REFINEMENT_DEPTH: u32 = 32;
/// The most points one edge may be given, so that a hostile file cannot ask for more.
const EDGE_POINT_BUDGET: usize = 100_000;

/// What a crossing edge's refinement may spend: halvings of one span, and points in all;
/// and how far the chord between two neighbouring points may leave the edge.
struct EdgeLimits {
    depth: u32,
    points: usize,
    sagitta: f64,
}
#[cfg(test)]
const EDGE_LIMITS: EdgeLimits = EdgeLimits {
    depth: EDGE_REFINEMENT_DEPTH,
    points: EDGE_POINT_BUDGET,
    sagitta: EDGE_SAGITTA,
};
/// The text a crossing edge's refinement is refused with when it would give the edge
/// more points than its limits allow.
const EDGE_POINTS_EXCEEDED: &str = "edge refinement point budget exceeded";
/// How close to the plane (feet) a point solved onto it must lie.
const EDGE_ON_PLANE: f64 = 1e-9;

/// The parameter an edge's samples run along, `0` for `u` and `1` for `v`, where
/// the other is constant to 1e-7 along all of them; None where they change both.
pub(crate) fn isoparametric_axis(samples: &[[f64; 2]]) -> Option<usize> {
    let (start, end) = (*samples.first()?, *samples.last()?);
    let axis = if (start[1] - end[1]).abs() < 1e-7 && (start[0] - end[0]).abs() > 1e-7 {
        0
    } else if (start[0] - end[0]).abs() < 1e-7 && (start[1] - end[1]).abs() > 1e-7 {
        1
    } else {
        return None;
    };
    samples
        .iter()
        .all(|uv| (uv[1 - axis] - start[1 - axis]).abs() < 1e-7)
        .then_some(axis)
}

/// The unit normal of a plane with the basis `x`, `y`.
fn unit_normal(x: [f64; 3], y: [f64; 3]) -> Result<[f64; 3]> {
    let normal = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ];
    let length = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
    ensure!(
        length.is_finite() && length > 1e-12,
        "singular shared plane basis"
    );
    Ok(normal.map(|v| v / length))
}

fn point_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// How far `p` is from the chord `a`-`b`, in space.
fn distance_to_chord(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
    let along = (0..3).map(|k| (p[k] - a[k]) * ab[k]).sum::<f64>();
    let length = (0..3).map(|k| ab[k] * ab[k]).sum::<f64>();
    let t = if length > 0. {
        (along / length).clamp(0., 1.)
    } else {
        0.
    };
    point_distance(p, std::array::from_fn(|k| a[k] + t * ab[k]))
}

/// [`refine_crossing_edge_within`] at an edge's own limits, as the tests take it.
#[cfg(test)]
fn refine_crossing_edge(
    evaluate: &dyn Fn([f64; 2]) -> Result<[f64; 3]>,
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    samples: &[[f64; 2]],
) -> Result<Vec<[f64; 2]>> {
    refine_crossing_edge_within(evaluate, plane_origin, plane_normal, samples, &EDGE_LIMITS)
}

/// The samples of an edge between a plane and a curved face that runs across both
/// of the curved face's parameters (a slanted plane through a cylinder: an
/// ellipse), with the points of the edge itself that keep the chord between
/// neighbours within [`EDGE_SAGITTA`] of the edge put between them (#1706).
///
/// The samples are the graph's, in the curved face's parameters; `evaluate` is
/// that surface. Between two samples the parameter that changes more is held at
/// its middle value and the other is solved for, by Newton's method, until the
/// point of the surface is within [`EDGE_ON_PLANE`] of the plane: a point of the
/// edge itself. Where it is farther from the chord than the bound it is put
/// between the samples and each half is looked at in turn, to
/// [`EDGE_REFINEMENT_DEPTH`] halvings. The chord is judged against the edge and
/// not against the surface, which a chord leaves by the surface's own curvature
/// wherever the strips of the curved face are cut finer than that, and an
/// interval that holds an extremum of the parameter solved for has the edge
/// outside the samples' own values on both sides. A point that does not reach the
/// plane, or lies farther from the middle of the chord than the chord is long (the
/// other branch of the intersection), or a span that is still above the bound after
/// the last halving, or more points than `limits` allow, is an error: the
/// edge keeps being refused as it was. The plane's polygon and the cylinder's loop
/// both take this list (less the points beyond the cylinder's envelope, which both
/// leave out), so their vertices along the edge are the same.
fn refine_crossing_edge_within(
    evaluate: &dyn Fn([f64; 2]) -> Result<[f64; 3]>,
    plane_origin: [f64; 3],
    plane_normal: [f64; 3],
    samples: &[[f64; 2]],
    limits: &EdgeLimits,
) -> Result<Vec<[f64; 2]>> {
    ensure!(samples.len() >= 2, "an edge needs two samples");
    let signed = |p: [f64; 3]| -> f64 {
        (0..3)
            .map(|k| (p[k] - plane_origin[k]) * plane_normal[k])
            .sum()
    };
    let mut out = vec![samples[0]];
    for pair in samples.windows(2) {
        bisect_crossing_edge(evaluate, &signed, limits, pair[0], pair[1], 0, &mut out)?;
        out.push(pair[1]);
    }
    Ok(out)
}

fn bisect_crossing_edge(
    evaluate: &dyn Fn([f64; 2]) -> Result<[f64; 3]>,
    signed: &dyn Fn([f64; 3]) -> f64,
    limits: &EdgeLimits,
    a: [f64; 2],
    b: [f64; 2],
    depth: u32,
    out: &mut Vec<[f64; 2]>,
) -> Result<()> {
    let (point_a, point_b) = (evaluate(a)?, evaluate(b)?);
    let chord = point_distance(point_a, point_b);
    ensure!(chord.is_finite(), "edge refinement left the surface");
    // Two samples closer than the bound hold the edge between them within it.
    if chord <= limits.sagitta {
        return Ok(());
    }
    let chord_middle: [f64; 3] = std::array::from_fn(|k| (point_a[k] + point_b[k]) / 2.);
    let middle = [(a[0] + b[0]) / 2., (a[1] + b[1]) / 2.];
    // The parameter that changes more is held at its middle value and the other is
    // solved so that the point is in the plane: the point of the edge there.
    let solved = usize::from((b[0] - a[0]).abs() >= (b[1] - a[1]).abs());
    let along = |x: f64| -> [f64; 2] {
        let mut uv = middle;
        uv[solved] = x;
        uv
    };
    let height = |x: f64| -> Result<f64> { Ok(signed(evaluate(along(x))?)) };
    let mut x = middle[solved];
    let mut reached = false;
    for _ in 0..30 {
        let value = height(x)?;
        if value.abs() <= EDGE_ON_PLANE {
            reached = true;
            break;
        }
        let step = 1e-6 * (1. + x.abs());
        // A curved face ends at its range, and at its border the slope is that of the inner side.
        let slope = match (height(x + step), height(x - step)) {
            (Ok(ahead), Ok(behind)) => (ahead - behind) / (2. * step),
            (Ok(ahead), Err(_)) => (ahead - value) / step,
            (Err(_), Ok(behind)) => (value - behind) / step,
            (Err(error), Err(_)) => return Err(error),
        };
        ensure!(
            slope.is_finite() && slope.abs() > 1e-9,
            "edge refinement found no slope"
        );
        let mut next = x - value / slope;
        ensure!(next.is_finite(), "edge refinement left the parameters");
        if evaluate(along(next)).is_err() {
            // The step leaves the curved face, so it goes as far as the face's border.
            let mut inside = x;
            for _ in 0..60 {
                let halfway = inside.midpoint(next);
                if evaluate(along(halfway)).is_ok() {
                    inside = halfway;
                } else {
                    next = halfway;
                }
            }
            if (inside - x).abs() <= 1e-12 * (1. + x.abs()) {
                // The face ends before the plane does, and the edge is at its border there.
                reached = value.abs() < SAME_VERTEX_FEET;
                break;
            }
            next = inside;
        }
        x = next;
    }
    ensure!(reached, "edge refinement did not reach the plane");
    let exact = along(x);
    let point = evaluate(exact)?;
    // The edge between the samples is no farther from the middle of their chord than
    // the chord is long; the other branch of the intersection is.
    ensure!(
        point_distance(point, chord_middle) <= chord + 1e-6,
        "edge refinement left its span"
    );
    let deviation = distance_to_chord(point, point_a, point_b);
    ensure!(deviation.is_finite(), "edge refinement left the surface");
    if deviation <= limits.sagitta {
        return Ok(());
    }
    ensure!(
        depth < limits.depth,
        "edge refinement is still above the bound after {} halvings",
        limits.depth
    );
    ensure!(out.len() < limits.points, EDGE_POINTS_EXCEEDED);
    bisect_crossing_edge(evaluate, signed, limits, a, exact, depth + 1, out)?;
    out.push(exact);
    bisect_crossing_edge(evaluate, signed, limits, exact, b, depth + 1, out)
}

/// The cylinder side of [`refined_plane_edge`] (#1706): the loop of a cylinder
/// takes along an edge it shares with a plane, where that edge runs across both
/// its parameters, the points [`refine_crossing_edge_within`] gives, as the plane's
/// polygon does. Any other edge is as the graph stores it. `limit` is the most
/// points the edge may add to its ring, the first not counted: an edge that would
/// give more is refused as [`CYLINDER_BUDGET_EXCEEDED`] before it is built (#1815).
/// The ring's budget is below an edge's own [`EDGE_POINT_BUDGET`], so an edge that
/// runs out of points always refuses the face now, where before #1815 one past
/// [`EDGE_POINT_BUDGET`] kept its stored samples; the plane that shares it refuses
/// at [`PLANAR_FACE_POINT_BUDGET`] first, so the element was not drawn either way.
///
/// Any other error is not an edge to refuse here: the loop keeps the samples the
/// graph stored, as it did before, and the plane's side, which does refuse,
/// decides whether the element is drawn.
fn refined_curved_edge(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    edge_index: usize,
    side: usize,
    original: &[[f64; 2]],
    limit: usize,
) -> Result<Vec<[f64; 2]>> {
    if isoparametric_axis(original).is_some() {
        return Ok(original.to_vec());
    }
    let edge = &g.objects[edge_index];
    let faces = edge.fields["m_pFace"]
        .as_array()
        .context("edge face pair")?;
    ensure!(faces.len() == 2, "edge face pair length");
    let Some(other) = index.resolve(edge_index, &faces[1 - side])? else {
        return Ok(original.to_vec());
    };
    let Some(other_surface) = index.resolve(other, &g.objects[other].fields["m_pSurf"])? else {
        return Ok(original.to_vec());
    };
    let Some(own_surface) = index.resolve(face, &g.objects[face].fields["m_pSurf"])? else {
        return Ok(original.to_vec());
    };
    if g.objects[other_surface].class_name == "CylSurf"
        && g.objects[own_surface].class_name == "CylSurf"
    {
        return refined_cylinder_pair_edge(
            g,
            edge_index,
            side,
            original,
            own_surface,
            other_surface,
            limit,
        );
    }
    if g.objects[other_surface].class_name != "Plane"
        || g.objects[own_surface].class_name != "CylSurf"
    {
        return Ok(original.to_vec());
    }
    let plane = &g.objects[other_surface];
    let origin = point::<3>(&plane.fields["m_origin"])?;
    let normal = unit_normal(
        point::<3>(&plane.fields["m_xVec"])?,
        point::<3>(&plane.fields["m_yVec"])?,
    )?;
    let cylinder = &g.objects[own_surface];
    let center = point::<3>(&cylinder.fields["m_center"])?;
    let x_vec = point::<3>(&cylinder.fields["m_xVec"])?;
    let y_vec = point::<3>(&cylinder.fields["m_yVec"])?;
    let z_vec = point::<3>(&cylinder.fields["m_zVec"])?;
    let radius = cylinder.fields["m_radius"]
        .as_f64()
        .context("cylinder radius")?;
    let evaluate = move |uv: [f64; 2]| -> Result<[f64; 3]> {
        let (sn, cs) = uv[0].sin_cos();
        Ok(std::array::from_fn(|k| {
            center[k] + radius * (cs * x_vec[k] + sn * y_vec[k]) + uv[1] * z_vec[k]
        }))
    };
    let envelope = cylinder_envelope(&cylinder.fields["m_Envelope"]["m_corners"])?;
    let limits = EdgeLimits {
        depth: EDGE_REFINEMENT_DEPTH,
        points: limit.saturating_add(1).min(EDGE_POINT_BUDGET),
        sagitta: EDGE_SAGITTA,
    };
    let refined = refine_crossing_edge_within(&evaluate, origin, normal, original, &limits)
        .map_err(|error| {
            // The ring's points left ran out: its budget is below the edge's own.
            if limits.points < EDGE_POINT_BUDGET && error.to_string() == EDGE_POINTS_EXCEEDED {
                anyhow!(CYLINDER_BUDGET_EXCEEDED)
            } else {
                error
            }
        })?;
    Ok(within_envelope(refined, original, envelope))
}

/// A cylinder surface's frame and radius, as `cylinder_face` reads them.
struct CylinderFrame {
    center: [f64; 3],
    x_vec: [f64; 3],
    y_vec: [f64; 3],
    z_vec: [f64; 3],
    radius: f64,
    envelope: ([f64; 2], [f64; 2]),
}

impl CylinderFrame {
    fn read(surface: &crate::native_parameters::GraphObject) -> Result<Self> {
        Ok(Self {
            center: point::<3>(&surface.fields["m_center"])?,
            x_vec: point::<3>(&surface.fields["m_xVec"])?,
            y_vec: point::<3>(&surface.fields["m_yVec"])?,
            z_vec: point::<3>(&surface.fields["m_zVec"])?,
            radius: surface.fields["m_radius"]
                .as_f64()
                .context("cylinder radius")?,
            envelope: cylinder_envelope(&surface.fields["m_Envelope"]["m_corners"])?,
        })
    }

    fn evaluate(&self, uv: [f64; 2]) -> [f64; 3] {
        let (sn, cs) = uv[0].sin_cos();
        std::array::from_fn(|k| {
            self.center[k]
                + self.radius * (cs * self.x_vec[k] + sn * self.y_vec[k])
                + uv[1] * self.z_vec[k]
        })
    }

    /// The point's distance from the axis less the radius: 0 on the surface.
    fn signed(&self, p: [f64; 3]) -> f64 {
        let q: [f64; 3] = std::array::from_fn(|k| p[k] - self.center[k]);
        let along = crate::vector_math::dot(q, self.z_vec);
        let radial: [f64; 3] = std::array::from_fn(|k| q[k] - along * self.z_vec[k]);
        crate::vector_math::dot(radial, radial).sqrt() - self.radius
    }

    /// The point in the surface's parameters, `u` taken on the turn nearest `near`.
    fn uv_of(&self, p: [f64; 3], near: f64) -> [f64; 2] {
        let q: [f64; 3] = std::array::from_fn(|k| p[k] - self.center[k]);
        let v = crate::vector_math::dot(q, self.z_vec);
        let u =
            crate::vector_math::dot(q, self.y_vec).atan2(crate::vector_math::dot(q, self.x_vec));
        let tau = std::f64::consts::TAU;
        [u + tau * ((near - u) / tau).round(), v]
    }

    fn holds(&self, uv: [f64; 2]) -> bool {
        let (low, high) = self.envelope;
        (0..2).all(|k| uv[k] >= low[k] - 1e-9 && uv[k] <= high[k] + 1e-9)
    }
}

/// #2104: the loop of a cylinder takes, along an edge it shares with another cylinder
/// where both faces' saved samples run across both their parameters, the points where
/// the two cylinders meet between the samples, as [`refine_crossing_edge_within`] puts
/// the points where a cylinder meets a plane: bisected in the parameters of the edge's
/// side 0, each point solved onto the side 1 cylinder, until the chord between
/// neighbours is within half the faces' own chord (`CylinderTessellationProfile::chord_error`)
/// of the edge. Side 1 takes the same points in
/// its own parameters, so both faces hold one list, and every point lies on both
/// surfaces: neither face's vertices leave its own cylinder (#2107, row 5). A point
/// beyond either face's envelope is left out by both. Where the samples do not run
/// across both parameters on both sides, or the two sides' sample counts differ, the
/// loop keeps the samples the graph stored, and so does a refinement that fails, apart
/// from the cylinder's point budget, which refuses as it does at a plane.
fn refined_cylinder_pair_edge(
    g: &ObjectGraph,
    edge_index: usize,
    side: usize,
    original: &[[f64; 2]],
    own_surface: usize,
    other_surface: usize,
    limit: usize,
) -> Result<Vec<[f64; 2]>> {
    let edge = &g.objects[edge_index];
    let ends = edge.fields["m_firstAndLastEdgePnts"]
        .as_array()
        .context("edge endpoints")?;
    ensure!(ends.len() == 2, "edge endpoint count");
    let interior = edge.fields["m_interiorEdgePnts"]
        .as_array()
        .context("edge interior points")?;
    let samples = |k: usize| -> Result<Vec<[f64; 2]>> {
        let mut pts = vec![point::<2>(&ends[0]["uv"][k])?];
        for p in interior {
            pts.push(point::<2>(&p["uv"][k])?);
        }
        pts.push(point::<2>(&ends[1]["uv"][k])?);
        Ok(pts)
    };
    let (first, second) = (samples(0)?, samples(1)?);
    if isoparametric_axis(&first).is_some()
        || isoparametric_axis(&second).is_some()
        || first.len() != second.len()
    {
        return Ok(original.to_vec());
    }
    let (s0, s1) = if side == 0 {
        (own_surface, other_surface)
    } else {
        (other_surface, own_surface)
    };
    let (c0, c1) = (
        CylinderFrame::read(&g.objects[s0])?,
        CylinderFrame::read(&g.objects[s1])?,
    );
    let evaluate = |uv: [f64; 2]| -> Result<[f64; 3]> { Ok(c0.evaluate(uv)) };
    let signed = |p: [f64; 3]| c1.signed(p);
    let limits = EdgeLimits {
        depth: EDGE_REFINEMENT_DEPTH,
        points: limit.saturating_add(1).min(EDGE_POINT_BUDGET),
        // Half the faces' own chord: at the whole chord, two downpipes on each BIM4LCA
        // housing file part by up to 0.0019 ft between the shared points, past the
        // 0.001 ft they are held to (#2111, RE-496).
        sagitta: CylinderTessellationProfile::default().chord_error / 2.,
    };
    // Side 0's points, each with the index of the saved sample it is, if it is one.
    let mut refined = vec![first[0]];
    let mut saved = vec![Some(0)];
    for (i, pair) in first.windows(2).enumerate() {
        let start = refined.len();
        let bisected = bisect_crossing_edge(
            &evaluate,
            &signed,
            &limits,
            pair[0],
            pair[1],
            0,
            &mut refined,
        );
        if let Err(error) = bisected {
            if limits.points < EDGE_POINT_BUDGET && error.to_string() == EDGE_POINTS_EXCEEDED {
                return Err(anyhow!(CYLINDER_BUDGET_EXCEEDED));
            }
            return Ok(original.to_vec());
        }
        saved.extend(std::iter::repeat_n(None, refined.len() - start));
        refined.push(pair[1]);
        saved.push(Some(i + 1));
    }
    // Side 1's, the saved samples as stored and the others on the turn of the last sample.
    let mut near = second[0][0];
    let mut mapped = Vec::with_capacity(refined.len());
    for (uv, index) in refined.iter().zip(&saved) {
        let other = match index {
            Some(i) => second[*i],
            None => c1.uv_of(c0.evaluate(*uv), near),
        };
        near = other[0];
        mapped.push(other);
    }
    let keep: Vec<bool> = refined
        .iter()
        .zip(&mapped)
        .zip(&saved)
        .map(|((a, b), index)| index.is_some() || (c0.holds(*a) && c1.holds(*b)))
        .collect();
    let mine = if side == 0 { refined } else { mapped };
    Ok(mine
        .into_iter()
        .zip(keep)
        .filter_map(|(uv, kept)| kept.then_some(uv))
        .collect())
}

/// The parameter box of a cylinder surface, from its `m_Envelope` corners.
fn cylinder_envelope(corners: &Fv) -> Result<([f64; 2], [f64; 2])> {
    let corners = corners.as_array().context("cylinder envelope")?;
    ensure!(corners.len() == 2, "cylinder envelope bounds");
    Ok((point::<2>(&corners[0])?, point::<2>(&corners[1])?))
}

/// The points of a refined crossing edge that a cylinder's loop and the plane's
/// polygon both take: the samples the graph gave, and the points of the edge
/// inside the cylinder's envelope. The envelope is made from the samples, so a
/// point of the edge between two of them can lie a sagitta beyond it, and
/// `cylinder_face` refuses a loop outside its envelope: both sides leave that
/// point out, so that they hold one list.
fn within_envelope(
    refined: Vec<[f64; 2]>,
    original: &[[f64; 2]],
    (low, high): ([f64; 2], [f64; 2]),
) -> Vec<[f64; 2]> {
    refined
        .into_iter()
        .filter(|uv| {
            original.contains(uv)
                || (0..2).all(|k| uv[k] >= low[k] - 1e-9 && uv[k] <= high[k] + 1e-9)
        })
        .collect()
}

pub(crate) struct SharedPlaneAnchor {
    pub sample: usize,
    pub uv: [f64; 2],
    pub position: [f64; 3],
}

/// A saved plane endpoint may anchor a revolution's shared chord if the remaining
/// paired samples already meet. The caller must use this point on both sides.
pub(crate) fn saved_plane_anchor(
    g: &ObjectGraph,
    curved_face: usize,
    edge_index: usize,
    surface: &crate::native_parametric_surface::ParametricSurface,
    samples: &[[f64; 2]],
) -> Result<Option<SharedPlaneAnchor>> {
    if samples.len() < 3 {
        return Ok(None);
    }
    let edge = &g.objects[edge_index];
    let faces = edge.fields["m_pFace"]
        .as_array()
        .context("edge face pair")?;
    ensure!(faces.len() == 2, "edge face pair length");
    let curved_side = usize::from(pointer(g, edge_index, &faces[0])? != Some(curved_face));
    ensure!(
        pointer(g, edge_index, &faces[curved_side])? == Some(curved_face),
        "edge does not belong to revolution"
    );
    let plane_side = 1 - curved_side;
    let Some(plane_face) = pointer(g, edge_index, &faces[plane_side])? else {
        return Ok(None);
    };
    let Some(plane_index) = pointer(g, plane_face, &g.objects[plane_face].fields["m_pSurf"])?
    else {
        return Ok(None);
    };
    let plane = &g.objects[plane_index];
    if plane.class_name != "Plane" {
        return Ok(None);
    }
    let origin = point::<3>(&plane.fields["m_origin"])?;
    let x = point::<3>(&plane.fields["m_xVec"])?;
    let y = point::<3>(&plane.fields["m_yVec"])?;
    let normal = unit_normal(x, y)?;
    let ends = edge.fields["m_firstAndLastEdgePnts"]
        .as_array()
        .context("edge endpoints")?;
    ensure!(ends.len() == 2, "edge endpoint count");
    let inner = edge.fields["m_interiorEdgePnts"]
        .as_array()
        .context("edge interior samples")?;
    ensure!(
        inner.len() + 2 == samples.len(),
        "shared edge sample count mismatch"
    );
    let saved = std::iter::once(&ends[0])
        .chain(inner)
        .chain(std::iter::once(&ends[1]));
    let mut planar = Vec::with_capacity(samples.len());
    let mut curved = Vec::with_capacity(samples.len());
    for (p, &uv) in saved.zip(samples) {
        let plane_uv = point::<2>(&p["uv"][plane_side])?;
        planar.push(std::array::from_fn(|k| {
            origin[k] + plane_uv[0] * x[k] + plane_uv[1] * y[k]
        }));
        curved.push(surface.evaluate(uv[0], uv[1])?);
    }
    // Experimental limit. The caller still enables the anchor trial explicitly.
    Ok(
        single_saved_plane_endpoint(&curved, &planar, normal, PLANE_ANCHOR_LIMIT).map(|sample| {
            SharedPlaneAnchor {
                sample,
                uv: samples[sample],
                position: planar[sample],
            }
        }),
    )
}

fn single_saved_plane_endpoint(
    curved: &[[f64; 3]],
    planar: &[[f64; 3]],
    normal: [f64; 3],
    max_gap: f64,
) -> Option<usize> {
    let normal_length = normal.iter().map(|value| value * value).sum::<f64>();
    if curved.len() != planar.len()
        || curved.len() < 3
        || !max_gap.is_finite()
        || max_gap <= 1e-7
        || !normal_length.is_finite()
        || (normal_length - 1.0).abs() > 1e-10
    {
        return None;
    }
    let mut chosen = None;
    for (i, (&a, &b)) in curved.iter().zip(planar).enumerate() {
        let d = crate::vector_math::distance(a, b);
        if !d.is_finite() {
            return None;
        }
        if d <= 1e-7 {
            continue;
        }
        let normal_gap = (0..3).map(|k| (a[k] - b[k]) * normal[k]).sum::<f64>().abs();
        if chosen.is_some()
            || (i != 0 && i + 1 != curved.len())
            || d >= max_gap
            || normal_gap <= 1e-7
        {
            return None;
        }
        chosen = Some(i);
    }
    chosen
}

#[derive(Debug, PartialEq)]
enum ChordPoint {
    Stored(usize),
    Interior([f64; 3]),
}

// Read the boundary emitted by the trimmed tessellator. Keep the original edge
// endpoints and samples so connected edges on the plane keep their stored UVs.
fn subdivide_planar_chord(
    vertices: &[[f64; 3]],
    triangles: &[[u32; 3]],
    saved: &[[f64; 3]],
    limit: usize,
) -> Result<Vec<ChordPoint>> {
    const TOLERANCE: f64 = 1e-7;
    let point_budget = limit.saturating_add(1).min(EDGE_POINT_BUDGET);
    ensure!(saved.len() >= 2, "missing saved planar chord");
    ensure!(saved.len() <= point_budget, PLANAR_BUDGET_EXCEEDED);
    let work = (triangles.len() as u64)
        .saturating_mul(3)
        .saturating_mul((saved.len() - 1) as u64);
    ensure!(work <= PLANAR_WORK_BUDGET, PLANAR_BUDGET_EXCEEDED);

    let mut points = vec![ChordPoint::Stored(0)];
    for (span, ends) in saved.windows(2).enumerate() {
        let [a, b] = [ends[0], ends[1]];
        let axis: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
        let squared = axis.iter().map(|v| v * v).sum::<f64>();
        ensure!(
            squared.is_finite() && squared > TOLERANCE.powi(2),
            "degenerate saved planar chord"
        );
        let slack = TOLERANCE / squared.sqrt();
        let along = |p: [f64; 3]| -> Option<f64> {
            let t = (0..3).map(|k| (p[k] - a[k]) * axis[k]).sum::<f64>() / squared;
            let projected = std::array::from_fn(|k| a[k] + t * axis[k]);
            ((-slack..=1. + slack).contains(&t) && point_distance(p, projected) <= TOLERANCE)
                .then_some(t)
        };

        // An edge used by two triangles is in the face interior, even if it lies
        // on the line through a trim segment.
        let mut uses = BTreeMap::new();
        for &[a, b, c] in triangles {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let p = *vertices
                    .get(i as usize)
                    .context("shared chord mesh index")?;
                let q = *vertices
                    .get(j as usize)
                    .context("shared chord mesh index")?;
                let (Some(s), Some(t)) = (along(p), along(q)) else {
                    continue;
                };
                if (s - t).abs() <= f64::EPSILON {
                    continue;
                }
                let (i, j, start) = if s < t { (i, j, s) } else { (j, i, t) };
                let (count, _) = uses.entry((i, j)).or_insert((0, start));
                *count += 1;
                ensure!(*count <= 2, "nonmanifold shared chord segment");
                ensure!(uses.len() <= EDGE_POINT_BUDGET, PLANAR_BUDGET_EXCEEDED);
            }
        }
        let mut boundary: Vec<_> = uses
            .into_iter()
            .filter_map(|(edge, (count, t))| (count == 1).then_some((t, edge)))
            .collect();
        boundary.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let &(_, (first, _)) = boundary.first().context("missing shared chord segments")?;
        let index_point = |i: u32| vertices[i as usize];
        ensure!(
            point_distance(index_point(first), a) <= TOLERANCE,
            "shared chord starts at a different sample"
        );
        let mut previous = first;
        for (segment, &(_, (i, j))) in boundary.iter().enumerate() {
            ensure!(
                i == previous,
                "disconnected or ambiguous shared chord segments"
            );
            ensure!(points.len() < point_budget, PLANAR_BUDGET_EXCEEDED);
            previous = j;
            if segment + 1 < boundary.len() {
                points.push(ChordPoint::Interior(index_point(j)));
            }
        }
        ensure!(
            point_distance(index_point(previous), b) <= TOLERANCE,
            "shared chord ends at a different sample"
        );
        points.push(ChordPoint::Stored(span + 1));
    }
    Ok(points)
}

pub(crate) fn shared_plane_anchor_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    recovery::switch_enabled(|| {
        *ON.get_or_init(|| std::env::var_os("RVT_2085_SHARED_PLANE_ANCHOR").is_some())
    })
}

pub(crate) fn hermite_recovery_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    recovery::switch_enabled(|| {
        *ON.get_or_init(|| std::env::var_os("RVT_2085_HERMITE_RECOVERY").is_some())
    })
}

fn shared_chord_subdivisions_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    recovery::switch_enabled(|| {
        *ON.get_or_init(|| std::env::var_os("RVT_2085_SHARED_CHORD_SUBDIVISIONS").is_some())
    })
}

// Refine a particular shared edge in its curved surface's parameter domain.
// The planar side is reconstructed from the same evaluated 3D positions, not
// from interpolation along the old polygon's chords. `limit` is the most points
// the edge may add to its ring, the first not counted: an edge that would give
// more is refused as `planar face budget exceeded` before it is built (#1770).
fn refined_plane_edge(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    edge_index: usize,
    plane_side: usize,
    original: Vec<[f64; 2]>,
    limit: usize,
) -> Result<Vec<[f64; 2]>> {
    let edge = &g.objects[edge_index];
    let faces = edge.fields["m_pFace"]
        .as_array()
        .context("edge face pair")?;
    ensure!(faces.len() == 2, "edge face pair length");
    let other_side = 1 - plane_side;
    let Some(other) = index.resolve(edge_index, &faces[other_side])? else {
        return Ok(original);
    };
    let other_surface = index
        .resolve(other, &g.objects[other].fields["m_pSurf"])?
        .context("shared edge surface missing")?;
    let kind = g.objects[other_surface].class_name.as_str();
    if !matches!(kind, "CylSurf" | "SurfRev" | "RuledSurf" | "ConeSurf") {
        return Ok(original);
    }
    type SurfaceEval = Box<dyn Fn([f64; 2]) -> Result<[f64; 3]>>;
    // Whether the curved face draws this edge straight between its saved points
    // (`FaceGrid::chord_edges`), which the plane's side then does too.
    let mut saved_chords = false;
    let mut shared_endpoint = None;
    let mut chord_mesh = None;
    let mut shared_strip_edges = SharedStripEdges::new();
    let mut range = None;
    let (u_values, v_values, evaluate): (Vec<f64>, Vec<f64>, SurfaceEval) = if kind == "CylSurf" {
        let profile = CylinderTessellationProfile::default();
        let mesh = cylinder_face_with_shared_edges(g, other, profile, &mut shared_strip_edges)?;
        let cylinder = mesh
            .analytic_surface
            .context("cylinder analytic metadata missing")?;
        let min: [f64; 2] = std::array::from_fn(|k| {
            mesh.trim_uv
                .iter()
                .map(|p| p[k])
                .fold(f64::INFINITY, f64::min)
        });
        let max: [f64; 2] = std::array::from_fn(|k| {
            mesh.trim_uv
                .iter()
                .map(|p| p[k])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        let step = (4.
            * (profile.chord_error / (2. * cylinder.radius))
                .min(1.)
                .sqrt()
                .asin())
        .min(std::f64::consts::FRAC_PI_2);
        let us = tessellation_axis(min[0], max[0], step, mesh.trim_uv.iter().map(|p| p[0]))?;
        let vs = tessellation_axis(
            min[1],
            max[1],
            profile.max_v_edge,
            mesh.trim_uv.iter().map(|p| p[1]),
        )?;
        let eval = Box::new(move |uv: [f64; 2]| {
            let (sn, cs) = uv[0].sin_cos();
            Ok(std::array::from_fn(|k| {
                cylinder.center[k]
                    + cylinder.radius * (cs * cylinder.x_vec[k] + sn * cylinder.y_vec[k])
                    + uv[1] * cylinder.z_vec[k]
            }))
        });
        (us, vs, eval)
    } else {
        let grid = crate::native_parametric_mesh::face_grid(g, other)?;
        saved_chords = grid.chord_edges.contains(&edge_index);
        if let Some(&sample) = grid.anchored_edges.get(&edge_index) {
            ensure!(
                saved_chords && !grid.rectangular,
                "missing shared plane chord"
            );
            shared_endpoint = Some(sample);
            if shared_chord_subdivisions_enabled() {
                chord_mesh = Some(crate::native_parametric_mesh::mesh_grid(g, other, &grid)?);
            }
        }
        range = Some(grid.surface.bounds());
        (
            grid.u,
            grid.v,
            Box::new(move |uv: [f64; 2]| grid.surface.evaluate(uv[0], uv[1])),
        )
    };
    let ends = edge.fields["m_firstAndLastEdgePnts"]
        .as_array()
        .context("edge endpoints")?;
    ensure!(ends.len() == 2, "edge endpoint count");
    let mut samples = vec![point::<2>(&ends[0]["uv"][other_side])?];
    for sample in edge.fields["m_interiorEdgePnts"]
        .as_array()
        .context("edge interior samples")?
    {
        samples.push(point::<2>(&sample["uv"][other_side])?);
    }
    samples.push(point::<2>(&ends[1]["uv"][other_side])?);
    if let Some(range) = range {
        // The curved face's own loop takes a sample up to 1e-7 past its range as one on its
        // border, where its surface can be evaluated.
        for sample in &mut samples {
            for k in 0..2 {
                let within = sample[k].clamp(range[0][k], range[1][k]);
                if (1e-9..=1e-7).contains(&(sample[k] - within).abs()) {
                    sample[k] = within;
                }
            }
        }
    }
    let start = samples[0];
    let end = *samples.last().unwrap();
    let axis = isoparametric_axis(&samples);
    let plane_index = index
        .resolve(face, &g.objects[face].fields["m_pSurf"])?
        .context("plane surface missing")?;
    let plane = &g.objects[plane_index];
    ensure!(
        plane.class_name == "Plane",
        "edge refinement requires a plane"
    );
    let origin = point::<3>(&plane.fields["m_origin"])?;
    let x = point::<3>(&plane.fields["m_xVec"])?;
    let y = point::<3>(&plane.fields["m_yVec"])?;
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let xx = dot(x, x);
    let xy = dot(x, y);
    let yy = dot(y, y);
    let det = xx * yy - xy * xy;
    ensure!(
        det.is_finite() && det > 1e-24,
        "singular shared plane basis"
    );
    let project_model = |q: [f64; 3]| -> ([f64; 2], f64) {
        let d = std::array::from_fn(|k| q[k] - origin[k]);
        let dx = dot(d, x);
        let dy = dot(d, y);
        let p = [(dx * yy - dy * xy) / det, (dy * xx - dx * xy) / det];
        let residual = (0..3)
            .map(|k| (origin[k] + p[0] * x[k] + p[1] * y[k] - q[k]).powi(2))
            .sum::<f64>();
        (p, residual)
    };
    let project_within = |uv: [f64; 2], feet: f64| -> Result<[f64; 2]> {
        let (p, residual) = project_model(evaluate(uv)?);
        ensure!(
            residual <= feet * feet,
            "shared curved edge leaves adjacent plane"
        );
        Ok(p)
    };
    let project = |uv: [f64; 2]| project_within(uv, 1e-7);
    // The two faces hold the edge apart by no more than what is one vertex to Revit.
    let settle = |uv: [f64; 2]| project_within(uv, SAME_VERTEX_FEET);
    let own_point = |uv: [f64; 2]| -> [f64; 3] {
        std::array::from_fn(|k| origin[k] + uv[0] * x[k] + uv[1] * y[k])
    };
    ensure!(
        samples.len() == original.len(),
        "shared edge sample count mismatch"
    );
    // #2085: an end sample of the curved face's
    // that leaves the plane, within `PLANE_ANCHOR_LIMIT` of the plane's own saved sample there,
    // is taken as that saved sample, which Revit's export holds at a contributor's chairs. The
    // samples between must still lie on the plane.
    let last = samples.len() - 1;
    let anchor = |i: usize| -> Result<Option<[f64; 2]>> {
        // Only the revolution trim planner supplies a coordinated endpoint.
        if kind == "SurfRev" && shared_plane_anchor_enabled() {
            return Ok((shared_endpoint == Some(i)).then_some(original[i]));
        }
        // An end sample that lies on the plane where the plane's own saved sample
        // is needs no anchor.
        let on_plane = project(samples[i]);
        if on_plane.as_ref().is_ok_and(|p| close(*p, original[i])) {
            return Ok(None);
        }
        let q = evaluate(samples[i])?;
        let own: [f64; 3] =
            std::array::from_fn(|k| origin[k] + original[i][0] * x[k] + original[i][1] * y[k]);
        let apart = (0..3).map(|k| (q[k] - own[k]).powi(2)).sum::<f64>().sqrt();
        // One that lies on the plane but off that sample (a plane's corner rounded
        // differently from the curved face's) is anchored only where the gap runs
        // along the curve the two faces meet on: the plane's sample lies on the
        // curved surface to within a tenth of the gap, so the two differ in where
        // along that curve the edge ends, not across it. On Snowdon Towers
        // Architectural (2024) such gaps are 1.2e-5 to 1.2e-4 ft, with 1.4% to 5.4%
        // of each off the curved surface. A gap within the plane and across the
        // curve is refused, as `single_saved_plane_endpoint` refuses every gap
        // within the plane.
        if on_plane.is_ok()
            && !surface_distance(&*evaluate, samples[i], own).is_ok_and(|off| off <= apart / 10.)
        {
            return Ok(None);
        }
        Ok((apart < SAME_VERTEX_FEET).then_some(original[i]))
    };
    let anchors = [anchor(0)?, anchor(last)?];
    // The edge's ends, by the curved face's samples: the point an anchor names, else the
    // sample projected onto the plane.
    let project_end = |uv: [f64; 2], end: Option<usize>| -> Result<[f64; 2]> {
        match end.and_then(|e| anchors[e]) {
            Some(point) => Ok(point),
            None => settle(uv),
        }
    };
    for (i, (uv, expected)) in samples.iter().zip(&original).enumerate() {
        if (i == 0 && anchors[0].is_some()) || (i == last && anchors[1].is_some()) {
            continue;
        }
        if project(*uv).is_ok_and(|p| close(p, *expected)) {
            continue;
        }
        let (q, own) = (evaluate(*uv)?, own_point(*expected));
        let apart = (0..3).map(|k| (q[k] - own[k]).powi(2)).sum::<f64>().sqrt();
        if apart >= SAME_VERTEX_FEET {
            project(*uv)?;
            bail!("shared edge surface samples disagree");
        }
    }
    if let Some(mesh) = chord_mesh {
        let saved = original
            .iter()
            .map(|uv| std::array::from_fn(|k| origin[k] + uv[0] * x[k] + uv[1] * y[k]))
            .collect::<Vec<_>>();
        return subdivide_planar_chord(&mesh.vertices, &mesh.triangles, &saved, limit)?
            .into_iter()
            .map(|point| match point {
                ChordPoint::Stored(i) => Ok(original[i]),
                ChordPoint::Interior(world) => {
                    let (uv, residual) = project_model(world);
                    ensure!(residual <= 1e-14, "shared chord leaves adjacent plane");
                    Ok(uv)
                }
            })
            .collect();
    }
    if shared_endpoint.is_some() {
        return Ok(original);
    }
    if let Some(plan) = shared_strip_edges.remove(&edge_index) {
        ensure!(
            plan.len() <= limit.saturating_add(1),
            PLANAR_BUDGET_EXCEEDED
        );
        return plan.into_iter().map(settle).collect();
    }
    let Some(axis) = axis else {
        // Along an edge that crosses both parameters of a face that draws it straight
        // between its saved points (`FaceGrid::chord_edges`), the plane keeps them too,
        // so the two meet: refined onto the cut curve, the plane parted from the curved
        // face by the edge's bow (#2094, #2098).
        if saved_chords {
            return Ok(original);
        }
        // An edge that runs across both parameters of the curved face (a slanted
        // plane through a cylinder is an ellipse in its parameters) has no grid
        // line to follow: the polygon takes the points of the edge itself that
        // keep its chords within the bar of the surface, the same points the
        // curved face's loop takes (#1706).
        let normal = unit_normal(x, y)?;
        let limits = EdgeLimits {
            depth: EDGE_REFINEMENT_DEPTH,
            points: limit.saturating_add(1).min(EDGE_POINT_BUDGET),
            sagitta: EDGE_SAGITTA,
        };
        let mut refined =
            refine_crossing_edge_within(evaluate.as_ref(), origin, normal, &samples, &limits)
                .map_err(|error| {
                    // The face's points left, not the edge's own budget, ran out.
                    if limits.points < EDGE_POINT_BUDGET
                        && error.to_string() == EDGE_POINTS_EXCEEDED
                    {
                        anyhow!(PLANAR_BUDGET_EXCEEDED)
                    } else {
                        error
                    }
                })?;
        if kind == "CylSurf" {
            // The cylinder's loop leaves out the points beyond its envelope, and so
            // does the polygon, so that the two hold one list.
            refined = within_envelope(
                refined,
                &samples,
                cylinder_envelope(&g.objects[other_surface].fields["m_Envelope"]["m_corners"])?,
            );
        }
        let ends = (samples[0], samples[last]);
        return refined
            .into_iter()
            .map(|uv| {
                let end = if uv == ends.0 {
                    Some(0)
                } else if uv == ends.1 {
                    Some(1)
                } else {
                    None
                };
                project_end(uv, end)
            })
            .collect();
    };
    let knots = if axis == 0 { u_values } else { v_values };
    let lo = start[axis].min(end[axis]);
    let hi = start[axis].max(end[axis]);
    let mut values = knots
        .into_iter()
        .filter(|v| *v > lo + 1e-12 && *v < hi - 1e-12)
        .collect::<Vec<_>>();
    values.insert(0, lo);
    values.push(hi);
    if start[axis] > end[axis] {
        values.reverse();
    }
    // Each is projected through the other face's surface: the face's points left
    // are counted before the first is.
    ensure!(
        values.len() <= limit.saturating_add(1),
        PLANAR_BUDGET_EXCEEDED
    );
    let count = values.len();
    values
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let mut uv = start;
            uv[axis] = t;
            let end = if i == 0 {
                Some(0)
            } else if i + 1 == count {
                Some(1)
            } else {
                None
            };
            project_end(uv, end)
        })
        .collect()
}

/// How far `target` lies from a curved surface near `uv`: Gauss-Newton steps from `uv` to
/// the surface point nearest it, with central differences for the tangents. Meant for a
/// target within a small gap of the surface point at `uv`; one the steps do not reach
/// is as far as the last step left it.
fn surface_distance(
    evaluate: &dyn Fn([f64; 2]) -> Result<[f64; 3]>,
    mut uv: [f64; 2],
    target: [f64; 3],
) -> Result<f64> {
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    const H: f64 = 1e-6;
    for _ in 0..8 {
        let p = evaluate(uv)?;
        let r: [f64; 3] = std::array::from_fn(|k| target[k] - p[k]);
        let tangent = |k: usize| -> Result<[f64; 3]> {
            let mut lo = uv;
            let mut hi = uv;
            lo[k] -= H;
            hi[k] += H;
            let (a, b) = (evaluate(lo)?, evaluate(hi)?);
            Ok(std::array::from_fn(|j| (b[j] - a[j]) / (2. * H)))
        };
        let (du, dv) = (tangent(0)?, tangent(1)?);
        let (a, b, c) = (dot(du, du), dot(du, dv), dot(dv, dv));
        let det = a * c - b * b;
        if !det.is_finite() || det <= 1e-24 {
            break;
        }
        let (ru, rv) = (dot(du, r), dot(dv, r));
        let step = [(c * ru - b * rv) / det, (a * rv - b * ru) / det];
        uv = [uv[0] + step[0], uv[1] + step[1]];
        if step[0].hypot(step[1]) <= 1e-15 {
            break;
        }
    }
    let p = evaluate(uv)?;
    Ok((0..3)
        .map(|k| (target[k] - p[k]).powi(2))
        .sum::<f64>()
        .sqrt())
}

/// How far, in feet, a curved face's end sample may lie from the plane's saved sample that
/// the anchor takes: just over the 3.88e-4 ft a contributor's chairs part by at their four
/// plane edges (#2085), fitted to one family on one save.
const PLANE_ANCHOR_LIMIT: f64 = 3.9e-4;

fn inside(p: [f64; 2], r: &[[f64; 2]]) -> bool {
    let mut hit = false;
    for i in 0..r.len() {
        let a = r[i];
        let b = r[(i + 1) % r.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            hit = !hit
        }
    }
    hit
}
/// Which side of a plane-to-cylinder edge a loop's samples are refined on (#1706).
#[derive(Clone, Copy, PartialEq, Eq)]
enum EdgeSide {
    /// The loop of a plane: an edge it shares with a curved face follows that
    /// face's grid ([`refined_plane_edge`]).
    Plane,
    /// The loop of a cylinder: an edge it shares with a plane that crosses it
    /// takes the points the plane's side takes ([`refined_curved_edge`]).
    Cylinder,
    /// Neither: each edge keeps the points the graph stores, for [`ring_gaps`] (#2085).
    Stored,
}
/// The trim ring of the cylinder face `face`, its loop `li`, held to
/// [`CYLINDER_RING_POINT_BUDGET`] points (#1815).
fn ring(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<Vec<[f64; 2]>> {
    ring_impl(
        g,
        index,
        face,
        li,
        EdgeSide::Cylinder,
        CYLINDER_RING_POINT_BUDGET,
    )
}
/// The edges' points a ring holds once an edge of `edge` points joins its `held`:
/// the edge's first is the last of the one before it, so it is not counted. `None`
/// where that is more than `limit`, or does not fit a `usize`.
fn ring_points_with(held: usize, edge: usize, limit: usize) -> Option<usize> {
    held.checked_add(edge.saturating_sub(1))
        .filter(|total| *total <= limit)
}
/// The ring of the loop `li` of `face`, in the surface's parameters. A ring is
/// bounded as it is built: the edges' points it holds may not pass `limit`, the
/// points the face's rings may still hold, counted as each edge is read and before
/// any of its refinement is made, so that the refusal does not wait for the ring to
/// be built (#1770, #1815). A planar face's rings are refused past it as
/// [`PLANAR_BUDGET_EXCEEDED`], a cylinder's trim ring as [`CYLINDER_BUDGET_EXCEEDED`].
fn ring_impl(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
    refine: EdgeSide,
    limit: usize,
) -> Result<Vec<[f64; 2]>> {
    ring_impl_recorded(g, index, face, li, refine, limit, None)
}
fn ring_impl_recorded(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
    refine: EdgeSide,
    limit: usize,
    recorded: Option<&mut Vec<RecordedCylinderEdge>>,
) -> Result<Vec<[f64; 2]>> {
    let segments = ring_segments_recorded(g, index, face, li, refine, limit, recorded)?;
    // A loop whose neighbours cannot be read joins as before: the coordinated join fails closed.
    let keeps = coordinated_keeps(g, index, face, li)
        .map(|keeps| {
            keeps
                .into_iter()
                .map(|(at, (keep, _))| (at, keep))
                .collect()
        })
        .unwrap_or_default();
    joined_ring_keeping(segments, || step_length(g, index, face), &keeps)
}

/// The widest gap the coordinated join takes, in feet: just over the widest of the 40 chair
/// pairs its conditions take, 3.728e-4 ft apart in model coordinates (#2085, a contributor's
/// save). It is fitted to one family on one save, and the one pair there where Revit keeps both
/// ends, at about 1.1e-4 ft, is kept out by the conditions, not by this.
pub(crate) const COORDINATED_LIMIT: f64 = 3.75e-4;

/// Which end a ring keeps at a gap the coordinated join takes: its own last point (P), or the
/// next edge's nearer end (Q).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Keep {
    Own,
    Next,
}

/// A gap of a loop's stored edges at or over [`RING_TOUCHING`], each edge joined at its nearer
/// end as the #2085 probe joins them: `at` the edge after it (0 the closing gap), `a` and `b` the
/// edges before and after, and whether P and Q are their edges' stored first points.
struct LoopGap {
    at: usize,
    a: usize,
    b: usize,
    p_first: bool,
    q_first: bool,
    d: f64,
}

/// The loop `li` of `face` as its edges and each edge's side of it, in the loop's order.
fn loop_edges(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<Vec<(usize, usize)>> {
    let mut cur = index
        .resolve(li, &g.objects[li].fields["m_next"])?
        .context("empty loop")?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    while cur != li {
        ensure!(seen.insert(cur), "edge chain cycle before loop sentinel");
        let e = &g.objects[cur];
        ensure!(e.class_name == "Edge", "nonedge loop member");
        let faces = e.fields["m_pFace"].as_array().context("edge face pair")?;
        let mut side = None;
        for (i, p) in faces.iter().enumerate() {
            if index.resolve(cur, p)? == Some(face) {
                ensure!(side.is_none(), "ambiguous edge face side");
                side = Some(i);
            }
        }
        let side = side.context("edge not on the face")?;
        out.push((cur, side));
        cur = index
            .resolve(cur, &e.fields["m_next"][side])?
            .context("null next edge")?;
    }
    Ok(out)
}

/// The face other than `face` that the edge `e` bounds.
fn other_face(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    e: usize,
    face: usize,
) -> Result<Option<usize>> {
    let faces = g.objects[e].fields["m_pFace"]
        .as_array()
        .context("edge face pair")?;
    let mut other = None;
    for p in faces {
        match index.resolve(e, p)? {
            Some(f) if f != face => other = Some(f),
            _ => {}
        }
    }
    Ok(other)
}

/// `face`'s surface class, and the length of a straight step between two of its parameters:
/// along the surface on a plane or cylinder ([`step_length`]), and in model coordinates on a
/// surface the parametric reader evaluates.
fn face_length(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
) -> Result<(StepLength, String)> {
    let si = index
        .resolve(face, &g.objects[face].fields["m_pSurf"])?
        .context("face surface")?;
    let class = g.objects[si].class_name.clone();
    if matches!(class.as_str(), "Plane" | "CylSurf") {
        return Ok((step_length(g, index, face)?, class));
    }
    let surface = crate::native_parametric_surface::ParametricSurface::read(g, si)?;
    let length: StepLength = Box::new(move |a: [f64; 2], b: [f64; 2]| -> f64 {
        match (surface.evaluate(a[0], a[1]), surface.evaluate(b[0], b[1])) {
            (Ok(p), Ok(q)) => (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt(),
            // A point the surface cannot place is no join.
            _ => f64::INFINITY,
        }
    });
    Ok((length, class))
}

/// The gaps of the loop `li` of `face` at or over [`RING_TOUCHING`]: each edge joined at its
/// nearer end, of the two ways round the first edge the one whose widest gap is smaller.
fn loop_gaps(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<Vec<LoopGap>> {
    let edges = loop_edges(g, index, face, li)?;
    ensure!(!edges.is_empty(), "empty loop");
    let mut ends = Vec::with_capacity(edges.len());
    for (e, side) in &edges {
        let pts = g.objects[*e].fields["m_firstAndLastEdgePnts"]
            .as_array()
            .context("edge endpoints")?;
        ensure!(pts.len() == 2, "edge endpoint count");
        ends.push([
            point::<2>(&pts[0]["uv"][*side])?,
            point::<2>(&pts[1]["uv"][*side])?,
        ]);
    }
    let (length, _) = face_length(g, index, face)?;
    let mut best: Option<(f64, Vec<LoopGap>)> = None;
    for reverse in [false, true] {
        let (first, mut last) = if reverse {
            (ends[0][1], ends[0][0])
        } else {
            (ends[0][0], ends[0][1])
        };
        let (first_is_first, mut last_is_first) = (!reverse, reverse);
        let (mut prev, mut worst, mut gaps) = (0usize, 0f64, Vec::new());
        for (k, [h, t]) in ends.iter().copied().enumerate().skip(1) {
            let ((near, near_first), (far, far_first)) = if length(last, h) <= length(last, t) {
                ((h, true), (t, false))
            } else {
                ((t, false), (h, true))
            };
            let d = length(last, near);
            worst = worst.max(d);
            if d >= RING_TOUCHING {
                gaps.push(LoopGap {
                    at: k,
                    a: edges[prev].0,
                    b: edges[k].0,
                    p_first: last_is_first,
                    q_first: near_first,
                    d,
                });
            }
            (last, last_is_first, prev) = (far, far_first, k);
        }
        let d = length(last, first);
        worst = worst.max(d);
        if d >= RING_TOUCHING {
            gaps.push(LoopGap {
                at: 0,
                a: edges[prev].0,
                b: edges[0].0,
                p_first: last_is_first,
                q_first: first_is_first,
                d,
            });
        }
        if best.as_ref().is_none_or(|(w, _)| worst < *w) {
            best = Some((worst, gaps));
        }
    }
    Ok(best.map(|(_, gaps)| gaps).unwrap_or_default())
}

/// The loops of `face`, first to last.
fn face_loops(g: &ObjectGraph, index: &PointerIndex<'_>, face: usize) -> Result<Vec<usize>> {
    let (mut next, mut seen, mut loops) = (
        index.resolve(face, &g.objects[face].fields["m_pFirstLoop"])?,
        BTreeSet::new(),
        Vec::new(),
    );
    while let Some(li) = next {
        ensure!(seen.insert(li), "loop-list cycle");
        loops.push(li);
        next = index.resolve(li, &g.objects[li].fields["m_nextLoop"])?;
    }
    Ok(loops)
}

/// Whether a `GNurbSpline` draws the surface `si` (RE-311): it's turned about an axis, or one
/// of the two that a ruled surface runs between.
fn has_spline_profile(g: &ObjectGraph, index: &PointerIndex<'_>, si: usize) -> bool {
    let fields = &g.objects[si].fields;
    ["m_pProfileCurve", "m_pProfileCurve1", "m_pProfileCurve2"]
        .iter()
        .filter_map(|name| index.resolve(si, fields.get(name)?).ok()?)
        .any(|curve| g.objects[curve].class_name == "GNurbSpline")
}

/// Whether the edge `e`'s face other than `face` is a spline (`HermiteSurf`).
fn leads_to_spline(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    e: usize,
    face: usize,
) -> Result<bool> {
    let Some(other) = other_face(g, index, e, face)? else {
        return Ok(false);
    };
    let surface = index.resolve(other, &g.objects[other].fields["m_pSurf"])?;
    Ok(surface.is_some_and(|si| g.objects[si].class_name == "HermiteSurf"))
}

/// #2085: the gaps of the loop `li` of `face` that the coordinated join takes, which end each
/// keeps and how wide it is. Both rings are cylinders, or both revolved faces (`SurfRev`), the
/// two kinds measured. A gap qualifies only as the chair save's 48 stored corner pairs do: one of its
/// edges bounds another face whose loop holds a gap at the same stored end of that edge, the
/// other edge of each of the two rings leads to a spline face, one ring reads `last/first` (P
/// the edge's last point, Q the next edge's first) and the other `first/first` or `last/last`,
/// and both gaps are under [`COORDINATED_LIMIT`]. There Revit keeps the `last/first` ring's Q,
/// which is the other ring's P.
fn coordinated_keeps(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<BTreeMap<usize, (Keep, f64)>> {
    let mut keeps = BTreeMap::new();
    let class = |f: usize| -> Result<String> {
        let si = index
            .resolve(f, &g.objects[f].fields["m_pSurf"])?
            .context("face surface")?;
        Ok(g.objects[si].class_name.clone())
    };
    let own = class(face)?;
    if !matches!(own.as_str(), "CylSurf" | "SurfRev") {
        return Ok(keeps);
    }
    for gap in loop_gaps(g, index, face, li)? {
        let mut views = Vec::new();
        for (shared, first, own_other) in [(gap.a, gap.p_first, gap.b), (gap.b, gap.q_first, gap.a)]
        {
            if !leads_to_spline(g, index, own_other, face)? {
                continue;
            }
            let Some(neighbour) = other_face(g, index, shared, face)? else {
                continue;
            };
            if class(neighbour)? != own {
                continue;
            }
            for oli in face_loops(g, index, neighbour)? {
                for t in loop_gaps(g, index, neighbour, oli)? {
                    let (at_end, their_other) = if t.a == shared {
                        (t.p_first == first, t.b)
                    } else if t.b == shared {
                        (t.q_first == first, t.a)
                    } else {
                        continue;
                    };
                    if at_end && leads_to_spline(g, index, their_other, neighbour)? {
                        views.push(t);
                    }
                }
            }
        }
        // Exactly one other ring holds the corner, or the gap is left to the existing guard.
        let [view] = views.as_slice() else {
            continue;
        };
        let (mine, theirs) = ((gap.p_first, gap.q_first), (view.p_first, view.q_first));
        let same_end = |c: (bool, bool)| c.0 == c.1;
        let keep = if mine == (false, true) && same_end(theirs) {
            Keep::Next
        } else if same_end(mine) && theirs == (false, true) {
            Keep::Own
        } else {
            continue;
        };
        let width = gap.d.max(view.d);
        if width < COORDINATED_LIMIT {
            keeps.insert(gap.at, (keep, width));
        }
    }
    Ok(keeps)
}

/// #2085: the gaps of the loop `li` of face `fi` that the coordinated
/// join takes, whether or not it is switched on, each as where it is in the loop (0 the closing
/// gap), whether it keeps Q (the next edge's end) and its width in the join's own measure. The
/// export's revolved faces and the #2085 probe call this, so all three read the same rule.
pub fn coordinated_join_keeps(
    g: &ObjectGraph,
    fi: usize,
    li: usize,
) -> Result<Vec<(usize, bool, f64)>> {
    // Only cylinders and revolved faces are measured: the index is not built for the rest.
    let face = g.objects.get(fi).context("face index")?;
    let surface = pointer(g, fi, &face.fields["m_pSurf"])?;
    if !surface.is_some_and(|si| matches!(g.objects[si].class_name.as_str(), "CylSurf" | "SurfRev"))
    {
        return Ok(Vec::new());
    }
    let index = PointerIndex::new(g);
    Ok(coordinated_keeps(g, &index, fi, li)?
        .into_iter()
        .map(|(at, (keep, width))| (at, keep == Keep::Next, width))
        .collect())
}
/// The length on a plane or cylinder face's surface of a straight step between two points
/// of its parameters: a chord on a plane, a helix on a cylinder. A step across a cylinder's
/// seam is so a whole turn long, not the distance between its ends (#2085).
type StepLength = Box<dyn Fn([f64; 2], [f64; 2]) -> f64>;
fn step_length(g: &ObjectGraph, index: &PointerIndex<'_>, face: usize) -> Result<StepLength> {
    let si = index
        .resolve(face, &g.objects[face].fields["m_pSurf"])?
        .context("face surface")?;
    let s = &g.objects[si];
    match s.class_name.as_str() {
        "Plane" => {
            let x = point::<3>(&s.fields["m_xVec"])?;
            let y = point::<3>(&s.fields["m_yVec"])?;
            Ok(Box::new(move |a: [f64; 2], b: [f64; 2]| -> f64 {
                let (du, dv) = (b[0] - a[0], b[1] - a[1]);
                (0..3)
                    .map(|k| (du * x[k] + dv * y[k]).powi(2))
                    .sum::<f64>()
                    .sqrt()
            }))
        }
        "CylSurf" => {
            // `cylinder_face` holds the basis orthonormal, so a straight step in the
            // parameters is a helix of radius `r`.
            let r = s.fields["m_radius"].as_f64().context("cylinder radius")?;
            let z = point::<3>(&s.fields["m_zVec"])?;
            let height = (0..3).map(|k| z[k] * z[k]).sum::<f64>().sqrt();
            Ok(Box::new(move |a: [f64; 2], b: [f64; 2]| -> f64 {
                (r * (b[0] - a[0])).hypot(height * (b[1] - a[1]))
            }))
        }
        other => bail!("unsupported surface {other}"),
    }
}
/// Check the recorded loop header before walking or repairing its edges.
fn validate_face_loop(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<()> {
    let l = &g.objects[li];
    ensure!(
        ["EdgeLoop", "EdgeLoopWithChainEnvelopes"].contains(&l.class_name.as_str()),
        "unsupported loop {}",
        l.class_name
    );
    ensure!(l.fields["m_open"] == false, "open face loop");
    ensure!(
        index.resolve(li, &l.fields["m_pFace"])? == Some(face),
        "loop owner mismatch"
    );
    Ok(())
}

/// The edges of the loop `li` of `face` in the loop's order, each as its points in the
/// surface's parameters, refined as `refine` says and bounded as [`ring_impl`] says.
fn ring_segments_recorded(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
    refine: EdgeSide,
    limit: usize,
    mut recorded: Option<&mut Vec<RecordedCylinderEdge>>,
) -> Result<Vec<Vec<[f64; 2]>>> {
    validate_face_loop(g, index, face, li)?;
    let l = &g.objects[li];
    let mut cur = index
        .resolve(li, &l.fields["m_next"])?
        .context("empty loop")?;
    let mut seen = BTreeSet::new();
    let mut segments = Vec::new();
    let mut held = 0usize;
    let exceeded = match refine {
        EdgeSide::Plane | EdgeSide::Stored => PLANAR_BUDGET_EXCEEDED,
        EdgeSide::Cylinder => CYLINDER_BUDGET_EXCEEDED,
    };
    while cur != li {
        ensure!(seen.insert(cur), "edge chain cycle before loop sentinel");
        let e = &g.objects[cur];
        ensure!(e.class_name == "Edge", "nonedge loop member");
        let faces = e.fields["m_pFace"].as_array().context("edge face pair")?;
        let sides: Vec<_> = faces
            .iter()
            .enumerate()
            .filter_map(|(i, p)| match index.resolve(cur, p) {
                Ok(Some(f)) if f == face => Some(Ok(i)),
                Err(e) => Some(Err(e)),
                _ => None,
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(sides.len() == 1, "ambiguous edge face side");
        let side = sides[0];
        let endpoints = e.fields["m_firstAndLastEdgePnts"]
            .as_array()
            .context("edge endpoints")?;
        ensure!(endpoints.len() == 2, "edge endpoint count");
        let interior = e.fields["m_interiorEdgePnts"]
            .as_array()
            .context("edge interior points")?;
        // The graph's own points of the edge, ends included, before any is copied.
        ring_points_with(held, interior.len() + 2, limit).context(exceeded)?;
        let mut pts = vec![point::<2>(&endpoints[0]["uv"][side])?];
        for p in interior {
            pts.push(point::<2>(&p["uv"][side])?)
        }
        pts.push(point::<2>(&endpoints[1]["uv"][side])?);
        pts = match refine {
            EdgeSide::Plane => refined_plane_edge(g, index, face, cur, side, pts, limit - held)?,
            EdgeSide::Cylinder => {
                match refined_curved_edge(g, index, face, cur, side, &pts, limit - held) {
                    Ok(refined) => refined,
                    // The ring's points running out is the one error a cylinder's loop
                    // refuses; any other keeps the samples the graph stored.
                    Err(error) if error.to_string() == CYLINDER_BUDGET_EXCEEDED => {
                        return Err(error);
                    }
                    Err(_) => pts,
                }
            }
            EdgeSide::Stored => pts,
        };
        held = ring_points_with(held, pts.len(), limit).context(exceeded)?;
        if let Some(edges) = recorded.as_deref_mut() {
            edges.push(RecordedCylinderEdge {
                edge: cur,
                side,
                points: pts.clone(),
            });
        }
        segments.push(pts);
        cur = index
            .resolve(cur, &e.fields["m_next"][side])?
            .context("null next edge")?;
    }
    Ok(segments)
}
/// One ring from a loop's edges, each joined to the ring at whichever of its ends lies
/// within 1e-7 of the ring's last point in the surface's parameters ([`close`]), and the
/// last edge's far end back at the first point.
///
/// #2085: a ring whose edges do not all meet so joins where every gap's step along the
/// surface (`length`) is under [`RING_TOUCHING`], each such pair of ends being one point,
/// the ring's own, as [`close`] makes them: the next edge's stored end is dropped, so its
/// first span starts up to that distance off it, and no edge is added. Griffin chose to join
/// no wider gap (2026-11-21). A ring with an edge whose ends lie
/// within that distance of each other, or of the ring's last point, which could join at
/// either end, stays refused.
// The export joins through `joined_ring_keeping`; the touching join's tests keep this form.
#[cfg(test)]
fn joined_ring(
    segments: Vec<Vec<[f64; 2]>>,
    length: impl FnOnce() -> Result<StepLength>,
) -> Result<Vec<[f64; 2]>> {
    joined_ring_keeping(segments, length, &BTreeMap::new())
}

/// [`joined_ring`], with the gaps the coordinated join takes (#2085).
fn joined_ring_keeping(
    segments: Vec<Vec<[f64; 2]>>,
    length: impl FnOnce() -> Result<StepLength>,
    keeps: &BTreeMap<usize, Keep>,
) -> Result<Vec<[f64; 2]>> {
    // Saved circular loops can be represented by two connected arc edges
    // (typically two semicircles). A third edge is not a topology invariant;
    // closure, nonzero area, and connected ordering below remain mandatory.
    ensure!(segments.len() >= 2, "too few boundary edges");
    ensure!(
        segments.iter().all(|s: &Vec<_>| !s.is_empty()),
        "empty boundary edge"
    );
    let mut output = joined_within(&segments, None, keeps);
    if output.is_none() {
        // A surface whose steps cannot be measured keeps the strict join's refusal.
        if let Ok(length) = length() {
            for under in [RING_TOUCHING, SAME_VERTEX_FEET] {
                let longer = |s: &Vec<[f64; 2]>| length(s[0], s[s.len() - 1]) >= under;
                if output.is_none() && segments.iter().all(longer) {
                    let length = &*length;
                    output = joined_within(&segments, Some(Loose { length, under }), keeps);
                }
            }
        }
    }
    let mut out = output.context("disconnected UV boundary")?;
    out.dedup_by(|a, b| close(*a, *b));
    ensure!(
        out.len() >= 3 && area(&out).abs() > 1e-12,
        "degenerate boundary"
    );
    Ok(out)
}

/// Two ends of a ring's edges this close along the surface, in feet, are one point (#2085):
/// 0.003 mm, which takes in the gaps of the BIM4LCA office mullions (3e-6 ft) and walls
/// (2e-7 ft) whose bodies and quantities then match Revit's export. Wider gaps stay
/// refused: from 1e-4 ft up a piece of edge looks missing, and those between 1e-5 and
/// 1e-4 ft are not read.
const RING_TOUCHING: f64 = 1e-5;
/// Two points this close, in feet, are one vertex to Revit: 0.16 mm, the value of
/// `Application.VertexTolerance` in its API. Of the 1,678 outlines with a gap that RE-623 counts,
/// 1,661 are within it, up to 99% of it.
pub(crate) const SAME_VERTEX_FEET: f64 = 0.000_523_383_279_5;
/// Join `next` to the outline `ring` at two ends that are one vertex to Revit
/// ([`SAME_VERTEX_FEET`]). Revit saves no edge shorter than that and leaves the outline open
/// there, so both ends stay, where the faces across their edges end too. Where an edge runs
/// past the vertex the outline would run back, and that edge's end goes, with any other point
/// of it that's `at_vertex` with the other edge's end and runs back.
pub(crate) fn meet_at_vertex(
    ring: &mut Vec<[f64; 2]>,
    mut next: Vec<[f64; 2]>,
    at_vertex: impl Fn([f64; 2], [f64; 2]) -> bool,
    runs_back: impl Fn([f64; 2], [f64; 2], [f64; 2]) -> bool,
) {
    let mut ended = false;
    while let [.., before, last] = ring[..] {
        if !(at_vertex(last, next[0]) && runs_back(before, last, next[0])) {
            break;
        }
        ring.pop();
        ended = true;
    }
    if let (false, Some(&last)) = (ended, ring.last()) {
        while next.len() > 1 && at_vertex(last, next[0]) && runs_back(last, next[0], next[1]) {
            next.remove(0);
        }
    }
    ring.extend(next);
}
/// [`meet_at_vertex`] for the outline's last end and its first.
pub(crate) fn close_at_vertex(
    ring: &mut Vec<[f64; 2]>,
    at_vertex: impl Fn([f64; 2], [f64; 2]) -> bool,
    runs_back: impl Fn([f64; 2], [f64; 2], [f64; 2]) -> bool,
) {
    let mut ended = false;
    while let [first, _, .., before, last] = ring[..] {
        if !(at_vertex(last, first) && runs_back(before, last, first)) {
            break;
        }
        ring.pop();
        ended = true;
    }
    while let (false, [first, second, .., _, last]) = (ended, &ring[..]) {
        if !(at_vertex(*last, *first) && runs_back(*last, *first, *second)) {
            break;
        }
        ring.remove(0);
    }
}
/// Where a ring joins ends that part: how a gap's step along the surface is measured, and
/// `under` what step, in feet, two ends are one point.
#[derive(Clone, Copy)]
struct Loose<'a> {
    length: &'a dyn Fn([f64; 2], [f64; 2]) -> f64,
    under: f64,
}
/// The ring `segments` make, each edge joined at its end within 1e-7 of the ring's last
/// point in the parameters ([`close`]). With `loose`, an edge whose nearer end's step
/// along the surface is under its bound joins too, that end taken as the ring's
/// last point, and so may the last edge's far end and the first point. `None` where
/// neither way round the first edge closes.
fn joined_within(
    segments: &[Vec<[f64; 2]>],
    loose: Option<Loose<'_>>,
    keeps: &BTreeMap<usize, Keep>,
) -> Option<Vec<[f64; 2]>> {
    for reverse in [false, true] {
        let mut out = segments[0].clone();
        if reverse {
            out.reverse()
        };
        let mut valid = true;
        for (k, s) in segments.iter().enumerate().skip(1) {
            let last = *out.last().unwrap();
            let tail = *s.last().unwrap();
            if close(last, s[0]) {
                out.extend_from_slice(&s[1..])
            } else if close(last, tail) {
                out.extend(s.iter().rev().skip(1).copied())
            } else if let Some(Loose { length, under }) = loose {
                let (head_step, tail_step) = (length(last, s[0]), length(last, tail));
                let (near, far) = (head_step.min(tail_step), head_step.max(tail_step));
                // With no coordinated join this is the touching join's own test, unchanged.
                let keep = keeps.get(&k).copied();
                let joins = if near < under {
                    far >= under
                } else {
                    keep.is_some() && near < COORDINATED_LIMIT && far >= COORDINATED_LIMIT
                };
                if !joins {
                    valid = false;
                    break;
                }
                if near >= RING_TOUCHING && keep.is_none() {
                    let mut next = s.clone();
                    if tail_step <= head_step {
                        next.reverse();
                    }
                    let su = length([0., 0.], [1., 0.]);
                    let sv = length([0., 0.], [0., 1.]);
                    let turns_back = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
                        (b[0] - a[0]) * (c[0] - b[0]) * su * su
                            + (b[1] - a[1]) * (c[1] - b[1]) * sv * sv
                            < 0.
                    };
                    meet_at_vertex(&mut out, next, |a, b| length(a, b) < under, turns_back);
                    continue;
                }
                // Keeping Q drops the ring's own last point instead of the next edge's end.
                let skip = if near >= RING_TOUCHING && keep == Some(Keep::Next) {
                    out.pop();
                    0
                } else {
                    1
                };
                if head_step < tail_step {
                    out.extend_from_slice(&s[skip..])
                } else {
                    out.extend(s.iter().rev().skip(skip).copied())
                }
            } else {
                valid = false;
                break;
            }
        }
        if !valid {
            continue;
        }
        let (first, last) = (out[0], *out.last().unwrap());
        if close(first, last) {
            out.pop();
            if out.len() >= 3 {
                return Some(out);
            }
            continue;
        }
        // The closing gap: P is the ring's last point and Q its first.
        if let Some(Loose { length, under }) = loose {
            let d = length(last, first);
            match keeps.get(&0) {
                Some(Keep::Own) if (RING_TOUCHING..COORDINATED_LIMIT).contains(&d) => {
                    out.remove(0);
                }
                Some(Keep::Next) if (RING_TOUCHING..COORDINATED_LIMIT).contains(&d) => {
                    out.pop();
                }
                _ if d < RING_TOUCHING => {
                    out.pop();
                }
                _ if d < under => {
                    let su = length([0., 0.], [1., 0.]);
                    let sv = length([0., 0.], [0., 1.]);
                    let turns_back = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
                        (b[0] - a[0]) * (c[0] - b[0]) * su * su
                            + (b[1] - a[1]) * (c[1] - b[1]) * sv * sv
                            < 0.
                    };
                    close_at_vertex(&mut out, |a, b| length(a, b) < under, turns_back);
                }
                _ => continue,
            }
            if out.len() >= 3 {
                return Some(out);
            }
        }
    }
    None
}

/// The rings of the plane face `fi` as its polygon takes them, for `probe_2085_trim_breaks`.
pub fn plane_rings(g: &ObjectGraph, fi: usize) -> Result<Vec<Vec<[f64; 2]>>> {
    let index = PointerIndex::new(g);
    let ring = |li| {
        let limit = PLANAR_FACE_POINT_BUDGET;
        ring_impl(g, &index, fi, li, EdgeSide::Plane, limit)
    };
    face_loops(g, &index, fi)?.into_iter().map(ring).collect()
}

/// How far apart neighbouring edges' ends lie in one ring of a plane or cylinder face,
/// which the ring's join joins only within 1e-7 in the surface's parameters (#2085).
#[derive(Debug, Clone, Copy, Default)]
pub struct JointGaps {
    /// The largest gap, from the ring's last point to the next edge's nearer end or from
    /// the last edge's far end back to the first point, in the surface's parameters; of
    /// the two ways round the first edge can be taken, the one whose largest gap is
    /// smaller.
    pub parameters: f64,
    /// That gap's difference in each parameter, from the ring's point to the edge's.
    pub components: [f64; 2],
    /// The largest of the same gaps in feet, through the surface.
    pub feet: f64,
    /// The largest of the same gaps as a straight step in the parameters measures along
    /// the surface: a chord on a plane, a helix on a cylinder, a whole turn across a seam.
    pub step: f64,
    /// The gaps not within 1e-7.
    pub open: usize,
    /// Of those, the ones that run back along the edge before them in feet, so that the
    /// next edge starts behind where the last one ended (an overshoot, not a gap).
    pub backward: usize,
}

/// One ring of a plane or cylinder face as its reader builds it, read for #2085.
#[derive(Debug, Clone)]
pub struct RingGaps {
    /// The loop's place in the face's loop list, from 0.
    pub loop_index: usize,
    /// The loop's edges.
    pub edges: usize,
    /// Its edges with the points the graph stores.
    pub stored: JointGaps,
    /// The shortest step along the surface between one stored edge's own two ends.
    pub shortest_edge: f64,
    /// Its edges as the reader refines them, or the refinement's error.
    pub refined: std::result::Result<JointGaps, String>,
    /// Where the refinement failed: the cylinder faces beside the loop whose own ring is
    /// refused as a disconnected UV boundary. A plane meshes such a neighbour to share
    /// their edge (`refined_plane_edge`), so its refusal becomes the plane's.
    pub disconnected_neighbours: Vec<usize>,
}

/// The rings of the plane or cylinder face `fi` as [`face`] builds them, with how far
/// apart their edges' ends lie (#2085). A plane's every loop is read, each with the
/// whole face's point budget rather than what the loops before it leave; a cylinder's
/// one or two loops with the budget [`cylinder_face`] gives them.
pub fn ring_gaps(g: &ObjectGraph, fi: usize) -> Result<Vec<RingGaps>> {
    let index = PointerIndex::new(g);
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let si = index
        .resolve(fi, &f.fields["m_pSurf"])?
        .context("face surface")?;
    let s = &g.objects[si];
    type Surface = Box<dyn Fn([f64; 2]) -> [f64; 3]>;
    let (refine, surface): (EdgeSide, Surface) = match s.class_name.as_str() {
        "Plane" => {
            let origin = point::<3>(&s.fields["m_origin"])?;
            let x = point::<3>(&s.fields["m_xVec"])?;
            let y = point::<3>(&s.fields["m_yVec"])?;
            (
                EdgeSide::Plane,
                Box::new(move |uv: [f64; 2]| -> [f64; 3] {
                    std::array::from_fn(|k| origin[k] + uv[0] * x[k] + uv[1] * y[k])
                }),
            )
        }
        "CylSurf" => {
            let center = point::<3>(&s.fields["m_center"])?;
            let x = point::<3>(&s.fields["m_xVec"])?;
            let y = point::<3>(&s.fields["m_yVec"])?;
            let z = point::<3>(&s.fields["m_zVec"])?;
            let r = s.fields["m_radius"].as_f64().context("cylinder radius")?;
            (
                EdgeSide::Cylinder,
                Box::new(move |uv: [f64; 2]| -> [f64; 3] {
                    let (sn, cs) = uv[0].sin_cos();
                    std::array::from_fn(|k| center[k] + r * (cs * x[k] + sn * y[k]) + uv[1] * z[k])
                }),
            )
        }
        other => bail!("unsupported surface {other}"),
    };
    let mut loops = Vec::new();
    let mut seen = BTreeSet::new();
    let mut next = index.resolve(fi, &f.fields["m_pFirstLoop"])?;
    while let Some(li) = next {
        ensure!(seen.insert(li), "loop-list cycle");
        loops.push(li);
        next = index.resolve(li, &g.objects[li].fields["m_nextLoop"])?;
    }
    let limit = match (refine, loops.len()) {
        (EdgeSide::Cylinder, 1) => CYLINDER_RING_POINT_BUDGET,
        (EdgeSide::Cylinder, n) => CYLINDER_RING_POINT_BUDGET / n.max(1),
        _ => PLANAR_FACE_POINT_BUDGET,
    };
    let step = step_length(g, &index, fi)?;
    let mut out = Vec::new();
    for (loop_index, &li) in loops.iter().enumerate() {
        let stored = ring_segments_recorded(g, &index, fi, li, EdgeSide::Stored, usize::MAX, None)?;
        let (refined, disconnected_neighbours) =
            match ring_segments_recorded(g, &index, fi, li, refine, limit, None) {
                Ok(segments) => (Ok(joint_gaps(&segments, &*surface, &*step)), Vec::new()),
                Err(error) => (
                    Err(format!("{error:#}")),
                    disconnected_cylinders_beside(g, &index, fi, li)?,
                ),
            };
        out.push(RingGaps {
            loop_index,
            edges: stored.len(),
            stored: joint_gaps(&stored, &*surface, &*step),
            shortest_edge: stored
                .iter()
                .filter(|s| !s.is_empty())
                .map(|s| step(s[0], s[s.len() - 1]))
                .fold(f64::INFINITY, f64::min),
            refined,
            disconnected_neighbours,
        });
    }
    Ok(out)
}

/// The gaps [`joined_ring`] meets joining `segments`, each edge at its nearer end.
fn joint_gaps(
    segments: &[Vec<[f64; 2]>],
    surface: &dyn Fn([f64; 2]) -> [f64; 3],
    step: &dyn Fn([f64; 2], [f64; 2]) -> f64,
) -> JointGaps {
    let segments: Vec<&Vec<[f64; 2]>> = segments.iter().filter(|s| !s.is_empty()).collect();
    let Some(first) = segments.first() else {
        return JointGaps::default();
    };
    let span = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut best: Option<JointGaps> = None;
    for reverse in [false, true] {
        // Each edge's last point and the one before it, the way round it is taken.
        let ends = |s: &[[f64; 2]], forward: bool| {
            let n = s.len();
            if forward {
                (s[n.saturating_sub(2)], s[n - 1])
            } else {
                (s[1.min(n - 1)], s[0])
            }
        };
        let start = if reverse {
            first[first.len() - 1]
        } else {
            first[0]
        };
        let (mut before, mut last) = ends(first.as_slice(), !reverse);
        let mut gaps = JointGaps::default();
        let mut note = |before: [f64; 2], a: [f64; 2], b: [f64; 2]| {
            let d = span(a, b);
            if !close(a, b) {
                gaps.open += 1;
                let (p, q, r) = (surface(before), surface(a), surface(b));
                if (0..3).map(|k| (q[k] - p[k]) * (r[k] - q[k])).sum::<f64>() < 0. {
                    gaps.backward += 1;
                }
            }
            if d > gaps.parameters {
                gaps.parameters = d;
                gaps.components = [b[0] - a[0], b[1] - a[1]];
            }
            let (p, q) = (surface(a), surface(b));
            let feet = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
            gaps.feet = gaps.feet.max(feet);
            gaps.step = gaps.step.max(step(a, b));
        };
        for s in &segments[1..] {
            let (head, tail) = (s[0], s[s.len() - 1]);
            let forward = span(last, head) <= span(last, tail);
            let near = if forward { head } else { tail };
            note(before, last, near);
            (before, last) = ends(s.as_slice(), forward);
        }
        note(before, last, start);
        if best.is_none_or(|b| gaps.parameters < b.parameters) {
            best = Some(gaps);
        }
    }
    best.unwrap_or_default()
}

/// The cylinder faces across the edges of the loop `li` of `face` whose own ring is
/// refused as a disconnected UV boundary.
fn disconnected_cylinders_beside(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    face: usize,
    li: usize,
) -> Result<Vec<usize>> {
    let mut beside = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut cur = index
        .resolve(li, &g.objects[li].fields["m_next"])?
        .context("empty loop")?;
    while cur != li && seen.insert(cur) {
        let e = &g.objects[cur];
        let faces = e.fields["m_pFace"].as_array().context("edge face pair")?;
        let mut side = None;
        for (i, p) in faces.iter().enumerate() {
            if index.resolve(cur, p)? == Some(face) {
                side = Some(i);
            }
        }
        let side = side.context("edge face side")?;
        for p in faces
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != side)
            .map(|(_, p)| p)
        {
            if let Some(other) = index.resolve(cur, p)? {
                beside.insert(other);
            }
        }
        cur = index
            .resolve(cur, &e.fields["m_next"][side])?
            .context("null next edge")?;
    }
    let mut out = Vec::new();
    for other in beside {
        let surface = index.resolve(other, &g.objects[other].fields["m_pSurf"])?;
        if surface.is_some_and(|si| g.objects[si].class_name == "CylSurf")
            && cylinder_face(g, other, CylinderTessellationProfile::default())
                .is_err_and(|e| format!("{e:#}").contains("disconnected UV boundary"))
        {
            out.push(other);
        }
    }
    Ok(out)
}

fn tessellation_axis(
    min: f64,
    max: f64,
    step: f64,
    knots: impl Iterator<Item = f64>,
) -> Result<Vec<f64>> {
    ensure!(
        min.is_finite() && max.is_finite() && step.is_finite() && step > 0. && max > min,
        "invalid tessellation axis"
    );
    let count = ((max - min) / step).ceil();
    ensure!(
        count.is_finite() && (1. ..=2_000_000.).contains(&count),
        "tessellation axis too large"
    );
    let n = count as usize;
    let mut values = (0..=n)
        .map(|i| min + (max - min) * i as f64 / n as f64)
        .collect::<Vec<_>>();
    values.extend(knots.filter(|v| v.is_finite() && *v > min && *v < max));
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
    ensure!(values.len() >= 2, "degenerate tessellation axis");
    Ok(values)
}
const FACE_REGIONS: &str = "face regions need subdivision";
/// The most triangle pairs `plane_regions_tile` clips for one face.
const REGION_WORK: usize = 4_000_000;
type Triangle = [[f64; 2]; 3];
fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let t = if length > 0. {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - (a[0] + t * dx)).hypot(p[1] - (a[1] + t * dy))
}
/// Whether `p` lies inside `outline` or within `tolerance` (UV units) of it.
fn inside_or_on(p: [f64; 2], outline: &[[f64; 2]], tolerance: f64) -> bool {
    inside(p, outline)
        || (0..outline.len())
            .any(|i| segment_distance(p, outline[i], outline[(i + 1) % outline.len()]) <= tolerance)
}
/// `outline` as counter-clockwise triangles whose areas add up to its own, or
/// an error where they do not (a ring that crosses itself).
fn triangles_of(outline: &[[f64; 2]]) -> Result<Vec<Triangle>> {
    let holes: Vec<u32> = Vec::new();
    let mut indices = Vec::<u32>::new();
    earcut::Earcut::new().earcut(outline.iter().copied(), &holes, &mut indices);
    let mut triangles = Vec::new();
    let mut sum = 0.;
    for t in indices.chunks_exact(3) {
        ensure!(
            t.iter().all(|&k| (k as usize) < outline.len()),
            FACE_REGIONS
        );
        let mut triangle = [
            outline[t[0] as usize],
            outline[t[1] as usize],
            outline[t[2] as usize],
        ];
        let twice = cross(triangle[0], triangle[1], triangle[2]);
        if twice.abs() <= 1e-14 {
            continue;
        }
        if twice < 0. {
            triangle.swap(1, 2);
        }
        sum += twice.abs() / 2.;
        triangles.push(triangle);
    }
    let whole = area(outline).abs();
    ensure!(
        !triangles.is_empty() && (sum - whole).abs() <= 1e-7 * whole.max(1e-6),
        FACE_REGIONS
    );
    Ok(triangles)
}
/// The area `subject` shares with the counter-clockwise triangle `clip`:
/// Sutherland–Hodgman against its three sides.
fn shared_area(subject: &Triangle, clip: &Triangle) -> f64 {
    let mut polygon: Vec<[f64; 2]> = subject.to_vec();
    for (i, &a) in clip.iter().enumerate() {
        let b = clip[(i + 1) % 3];
        let side = |p: [f64; 2]| (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        let input = std::mem::take(&mut polygon);
        for (j, &p) in input.iter().enumerate() {
            let q = input[(j + 1) % input.len()];
            let (sp, sq) = (side(p), side(q));
            if sp >= 0. {
                polygon.push(p);
            }
            if (sp >= 0.) != (sq >= 0.) {
                let t = sp / (sp - sq);
                polygon.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]);
            }
        }
        if polygon.len() < 3 {
            return 0.;
        }
    }
    area(&polygon).abs()
}
/// The area two sets of triangles share, in UV units squared, counting the
/// triangle pairs clipped in `work`.
fn shared_area_of(a: &[Triangle], b: &[Triangle], work: &mut usize) -> Result<f64> {
    *work = work.saturating_add(a.len().saturating_mul(b.len()));
    ensure!(*work <= REGION_WORK, FACE_REGIONS);
    Ok(a.iter()
        .map(|s| b.iter().map(|c| shared_area(s, c)).sum::<f64>())
        .sum())
}
/// Whether `regions`, rings in the parent's UV plane, tile `parent`, a single
/// ring (RE-329). `tolerance` is a length in UV units and, times the parent's
/// area, the tolerance on every area compared. Every region vertex lies inside
/// the parent or within `tolerance` of its outline; every region's area is
/// inside the parent (the area it shares with the parent's triangles equals
/// its own, which also refuses an edge that crosses a notch of a non-convex
/// parent); no two regions share area (so no region is listed twice); and the
/// regions' areas add up to the parent's. The overlap is measured as an area,
/// both outlines triangulated and each pair of triangles clipped, not by a
/// centroid test, because two non-convex tiles can overlap with neither
/// centroid inside the other, and not by bounding boxes, which say nothing of
/// a notch. A ring that crosses itself, or more regions or triangle pairs than
/// the bounds allow, does not tile. Testing a region's vertices against the parent
/// costs the product of their counts, which is charged to `work`, the face's counter
/// ([`PLANAR_WORK_BUDGET`]): a face past it does not tile (#1770).
fn regions_tile(
    parent: &[[f64; 2]],
    regions: &[&[[f64; 2]]],
    tolerance: f64,
    work: &mut u64,
) -> bool {
    regions_tile_within(parent, regions, tolerance, work, PLANAR_WORK_BUDGET)
}

/// [`regions_tile`] with the work it may charge to `face_work` given as `budget`.
fn regions_tile_within(
    parent: &[[f64; 2]],
    regions: &[&[[f64; 2]]],
    tolerance: f64,
    face_work: &mut u64,
    budget: u64,
) -> bool {
    if regions.len() > 256 {
        return false;
    }
    let parent_area = area(parent).abs();
    let area_tolerance = tolerance * parent_area.max(1e-6);
    let Ok(parent_triangles) = triangles_of(parent) else {
        return false;
    };
    let mut tiles: Vec<Vec<Triangle>> = Vec::new();
    let mut covered = 0.;
    let mut work = 0usize;
    for outline in regions {
        *face_work =
            face_work.saturating_add((outline.len() as u64).saturating_mul(parent.len() as u64));
        if *face_work > budget {
            return false;
        }
        if !outline.iter().all(|&p| inside_or_on(p, parent, tolerance)) {
            return false;
        }
        let Ok(tile) = triangles_of(outline) else {
            return false;
        };
        let tile_area = area(outline).abs();
        let Ok(inside_area) = shared_area_of(&tile, &parent_triangles, &mut work) else {
            return false;
        };
        if (inside_area - tile_area).abs() > area_tolerance {
            return false;
        }
        covered += tile_area;
        tiles.push(tile);
    }
    for (i, a) in tiles.iter().enumerate() {
        for b in &tiles[i + 1..] {
            match shared_area_of(a, b, &mut work) {
                Ok(shared) if shared <= area_tolerance => {}
                _ => return false,
            }
        }
    }
    (covered - parent_area).abs() <= area_tolerance
}
/// A plane face whose regions are further plane faces on the same plane, each
/// with one loop and no regions of its own, listed once, that tile its single
/// outline (`regions_tile`) only has its area split (RE-329): the face is
/// drawn whole. Anything else keeps the face refused.
fn plane_regions_tile(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    fi: usize,
    plane: usize,
    regions: &[Fv],
    work: &mut u64,
) -> Result<()> {
    let basis = |si: usize| -> Result<[[f64; 3]; 3]> {
        let s = &g.objects[si];
        Ok([
            point::<3>(&s.fields["m_origin"])?,
            point::<3>(&s.fields["m_xVec"])?,
            point::<3>(&s.fields["m_yVec"])?,
        ])
    };
    // The parent's ring and every region's are earcut and tested against each other,
    // so together they hold no more points than one planar face may (#1770).
    let mut left = PLANAR_FACE_POINT_BUDGET;
    let mut single_ring = |face: usize| -> Result<Vec<[f64; 2]>> {
        let li = index
            .resolve(face, &g.objects[face].fields["m_pFirstLoop"])?
            .context(FACE_REGIONS)?;
        ensure!(
            index
                .resolve(li, &g.objects[li].fields["m_nextLoop"])?
                .is_none(),
            FACE_REGIONS
        );
        let ring = ring_impl(g, index, face, li, EdgeSide::Cylinder, left)?;
        left = left.saturating_sub(ring.len());
        Ok(ring)
    };
    let parent_basis = basis(plane)?;
    let parent = single_ring(fi)?;
    ensure!(regions.len() <= 256, FACE_REGIONS);
    let mut listed = BTreeSet::new();
    let mut outlines: Vec<Vec<[f64; 2]>> = Vec::new();
    for value in regions {
        let ri = index.resolve(fi, value)?.context(FACE_REGIONS)?;
        ensure!(listed.insert(ri), FACE_REGIONS);
        let region = &g.objects[ri];
        ensure!(
            region.class_name == "Face"
                && region.fields["m_faceRegions"]
                    .as_array()
                    .is_some_and(|items| items.is_empty()),
            FACE_REGIONS
        );
        let si = index
            .resolve(ri, &region.fields["m_pSurf"])?
            .context(FACE_REGIONS)?;
        ensure!(g.objects[si].class_name == "Plane", FACE_REGIONS);
        ensure!(
            basis(si)?
                .iter()
                .flatten()
                .zip(parent_basis.iter().flatten())
                .all(|(a, b)| (a - b).abs() <= 1e-9),
            FACE_REGIONS
        );
        outlines.push(single_ring(ri)?);
    }
    let rings: Vec<&[[f64; 2]]> = outlines.iter().map(Vec::as_slice).collect();
    let tiles = regions_tile(&parent, &rings, 1e-7, work);
    // A face the budget stopped says so, as every other planar face does.
    ensure!(
        tiles,
        if *work > PLANAR_WORK_BUDGET {
            PLANAR_BUDGET_EXCEEDED
        } else {
            FACE_REGIONS
        }
    );
    Ok(())
}
/// Whether the meshes of a planar face's regions tile the mesh of the face
/// itself: every region lies inside the face (the area it shares with the
/// face's triangles equals its own), no two regions share area, and their
/// areas add up to the face's. The triangles are projected onto the parent
/// surface's plane, so their number, not their ring count, sets the work.
fn region_meshes_tile(
    parent: &FaceMesh,
    regions: &[FaceMesh],
    origin: [f64; 3],
    x: [f64; 3],
    y: [f64; 3],
) -> bool {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let length = |v: [f64; 3]| dot(v, v).sqrt();
    let x_length = length(x);
    let y_length = length(y);
    if !x_length.is_finite() || !y_length.is_finite() || x_length <= 1e-12 || y_length <= 1e-12 {
        return false;
    }
    let u = x.map(|value| value / x_length);
    let y_along_u = dot(y, u);
    let y_orthogonal = std::array::from_fn(|k| y[k] - u[k] * y_along_u);
    let y_orthogonal_length = length(y_orthogonal);
    if !y_orthogonal_length.is_finite() || y_orthogonal_length <= 1e-12 {
        return false;
    }
    let v = y_orthogonal.map(|value| value / y_orthogonal_length);
    let project = |p: [f64; 3]| -> [f64; 2] {
        let d = std::array::from_fn(|k| p[k] - origin[k]);
        [dot(d, u), dot(d, v)]
    };
    let triangles = |mesh: &FaceMesh| -> Option<Vec<Triangle>> {
        let mut out = Vec::with_capacity(mesh.triangles.len());
        for t in &mesh.triangles {
            let a = *mesh.vertices.get(t[0] as usize)?;
            let b = *mesh.vertices.get(t[1] as usize)?;
            let c = *mesh.vertices.get(t[2] as usize)?;
            let mut triangle = [project(a), project(b), project(c)];
            if cross(triangle[0], triangle[1], triangle[2]) < 0. {
                triangle.swap(1, 2);
            }
            out.push(triangle);
        }
        Some(out)
    };
    let triangle_area = |t: &Triangle| cross(t[0], t[1], t[2]).abs() / 2.;
    let Some(parent_triangles) = triangles(parent) else {
        return false;
    };
    let parent_area: f64 = parent_triangles.iter().map(triangle_area).sum();
    if !parent_area.is_finite() || parent_area <= 0. {
        return false;
    }
    let tolerance = 1e-7;
    let area_tolerance = tolerance * parent_area.max(1e-6);
    let mut tiles: Vec<Vec<Triangle>> = Vec::with_capacity(regions.len());
    let mut covered = 0.;
    let mut work = 0usize;
    for region in regions {
        let Some(tile) = triangles(region) else {
            return false;
        };
        let own_area: f64 = tile.iter().map(triangle_area).sum();
        if !own_area.is_finite() {
            return false;
        }
        let Ok(inside) = shared_area_of(&tile, &parent_triangles, &mut work) else {
            return false;
        };
        if (inside - own_area).abs() > area_tolerance {
            return false;
        }
        covered += own_area;
        tiles.push(tile);
    }
    for (i, a) in tiles.iter().enumerate() {
        for b in &tiles[i + 1..] {
            match shared_area_of(a, b, &mut work) {
                Ok(shared) if shared <= area_tolerance => {}
                _ => return false,
            }
        }
    }
    (covered - parent_area).abs() <= area_tolerance
}
/// A planar face as a whole, with the meshes of its regions, where those carry
/// render styles other than its own and tile it. The regions may each hold several
/// rings (for example a trim with a hole beside the region that fills it),
/// so the split is proven on their triangles rather than on one ring each.
/// `None` leaves the face to [`face_indexed`]: it has no regions, is not a
/// planar face, or every region has the parent's render style.
fn face_region_meshes(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    fi: usize,
) -> Result<Option<(FaceMesh, Vec<FaceMesh>)>> {
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    if index.resolve(fi, &f.fields["m_pFirstLoop"])?.is_none() {
        return Ok(None);
    }
    let regions = f.fields["m_faceRegions"]
        .as_array()
        .context("face regions")?;
    if regions.is_empty() {
        return Ok(None);
    }
    let pi = index
        .resolve(fi, &f.fields["m_pSurf"])?
        .context("face surface")?;
    let parent_surface = &g.objects[pi];
    if parent_surface.class_name != "Plane" {
        return Ok(None);
    }
    let parent_style = crate::native_metadata::identifier(&f.fields["m_renderStyleId"])
        .context("render style id")?;
    let basis = |si: usize| -> Result<[[f64; 3]; 3]> {
        let s = &g.objects[si];
        Ok([
            point::<3>(&s.fields["m_origin"])?,
            point::<3>(&s.fields["m_xVec"])?,
            point::<3>(&s.fields["m_yVec"])?,
        ])
    };
    let parent_basis = basis(pi)?;
    let mut region_indices = Vec::with_capacity(regions.len());
    let mut other_style = false;
    for value in regions {
        let ri = index.resolve(fi, value)?.context(FACE_REGIONS)?;
        let region = &g.objects[ri];
        ensure!(
            region.class_name == "Face"
                && region.fields["m_faceRegions"]
                    .as_array()
                    .is_some_and(|items| items.is_empty()),
            FACE_REGIONS
        );
        let si = index
            .resolve(ri, &region.fields["m_pSurf"])?
            .context(FACE_REGIONS)?;
        ensure!(g.objects[si].class_name == "Plane", FACE_REGIONS);
        ensure!(
            basis(si)?
                .iter()
                .flatten()
                .zip(parent_basis.iter().flatten())
                .all(|(a, b)| (a - b).abs() <= 1e-9),
            FACE_REGIONS
        );
        let style = crate::native_metadata::identifier(&region.fields["m_renderStyleId"])
            .context("render style id")?;
        other_style |= style != parent_style;
        region_indices.push((ri, si));
    }
    if !other_style {
        return Ok(None);
    }
    ensure!(regions.len() <= 256, FACE_REGIONS);
    let mut work = 0;
    let mut station_pairs_left = PLANAR_STATION_PAIR_BUDGET;
    let parent = plane_face_mesh(g, index, fi, pi, &mut work, &mut station_pairs_left)?
        .context(FACE_REGIONS)?;
    let mut meshes = Vec::with_capacity(region_indices.len());
    for (ri, si) in region_indices {
        let mesh = plane_face_mesh(g, index, ri, si, &mut work, &mut station_pairs_left)?
            .context(FACE_REGIONS)?;
        meshes.push(mesh);
    }
    let [origin, x, y] = parent_basis;
    ensure!(
        region_meshes_tile(&parent, &meshes, origin, x, y),
        FACE_REGIONS
    );
    Ok(Some((parent, meshes)))
}
/// One face as a whole, and its regions where it's a planar face that they tile and one of
/// them has another render style. Every other face is the single mesh of [`face_indexed`].
fn face_with_regions(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    fi: usize,
    hermite_perimeter: Option<&mut Option<bool>>,
) -> Result<Option<(FaceMesh, Vec<FaceMesh>)>> {
    // Where the regions' meshes don't tile the face, or one isn't read, it's the face as a whole
    // or its refusal: `face_indexed` tests the regions' outlines itself.
    if let Ok(Some(split)) = face_region_meshes(g, index, fi) {
        return Ok(Some(split));
    }
    Ok(face_indexed(g, index, fi, hermite_perimeter)?.map(|whole| (whole, Vec::new())))
}
/// Returns no mesh for a face with no trimming boundary (an auxiliary surface).
pub fn face(g: &ObjectGraph, fi: usize) -> Result<Option<FaceMesh>> {
    face_indexed(g, &PointerIndex::new(g), fi, None)
}
/// The meshes of one face. A planar face whose regions carry render styles
/// other than its own is split into those regions when they tile it, so each
/// part keeps its material (RE-555). Every other face is the single mesh of
/// [`face`], including an auxiliary face with no trimming boundary (`None`).
pub fn face_parts(g: &ObjectGraph, fi: usize) -> Result<Option<Vec<FaceMesh>>> {
    let face = face_with_regions(g, &PointerIndex::new(g), fi, None)?;
    Ok(face.map(|(whole, regions)| {
        if regions.is_empty() {
            vec![whole]
        } else {
            regions
        }
    }))
}
fn face_indexed(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    fi: usize,
    hermite_perimeter: Option<&mut Option<bool>>,
) -> Result<Option<FaceMesh>> {
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let Some(_) = index.resolve(fi, &f.fields["m_pFirstLoop"])? else {
        return Ok(None);
    };
    let regions = f.fields["m_faceRegions"]
        .as_array()
        .context("face regions")?;
    let pi = index
        .resolve(fi, &f.fields["m_pSurf"])?
        .context("face surface")?;
    let p = &g.objects[pi];
    if p.class_name == "CylSurf" {
        return Ok(Some(cylinder_face(
            g,
            fi,
            CylinderTessellationProfile::default(),
        )?));
    }
    // `HermiteSurf` (RE-460) is routed only behind `RVT_2085_HERMITE_RECOVERY`, as its
    // bodies are measured against Revit's exports on the contributor's family alone (#2085).
    if let Some(evidence) = hermite_perimeter.filter(|_| p.class_name == "HermiteSurf") {
        let (mesh, repaired) = crate::native_parametric_mesh::face_with_perimeter_evidence(g, fi)?;
        *evidence = Some(evidence.unwrap_or(false) || repaired);
        return Ok(Some(mesh));
    }
    if matches!(p.class_name.as_str(), "SurfRev" | "RuledSurf" | "ConeSurf") {
        return Ok(Some(crate::native_parametric_mesh::face(g, fi)?));
    }
    ensure!(
        p.class_name == "Plane",
        "unsupported surface {}",
        p.class_name
    );
    // The work of the whole face: the tests of its regions, its outer rings and a
    // second try after a split share one budget (#1748, #1770).
    let mut work = 0;
    if !regions.is_empty() {
        plane_regions_tile(g, index, fi, pi, regions, &mut work)?;
    }
    let mut station_pairs_left = PLANAR_STATION_PAIR_BUDGET;
    plane_face_mesh(g, index, fi, pi, &mut work, &mut station_pairs_left)
}

/// One planar face's own mesh: its loops, surface orientation and render style.
/// A caller that reads face regions decides whether this face or its regions
/// are the surface it draws.
fn plane_face_mesh(
    g: &ObjectGraph,
    index: &PointerIndex<'_>,
    fi: usize,
    pi: usize,
    work: &mut u64,
    station_pairs_left: &mut u64,
) -> Result<Option<FaceMesh>> {
    let f = g.objects.get(fi).context("face index")?;
    ensure!(f.class_name == "Face", "not Face");
    let p = g.objects.get(pi).context("face surface")?;
    ensure!(
        p.class_name == "Plane",
        "unsupported surface {}",
        p.class_name
    );
    let Some(mut li) = index.resolve(fi, &f.fields["m_pFirstLoop"])? else {
        return Ok(None);
    };
    let origin = point::<3>(&p.fields["m_origin"])?;
    let x = point::<3>(&p.fields["m_xVec"])?;
    let y = point::<3>(&p.fields["m_yVec"])?;
    let orient = p.fields["m_orientFlag"]
        .as_bool()
        .context("plane orientation")?
        ^ (f.fields["m_faceFlags_v9"].as_u64().context("face flags")? & 2 != 0);
    let mut normal = [
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ];
    let norm = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
    ensure!(norm > 1e-12, "singular plane");
    for v in &mut normal {
        *v /= if orient { norm } else { -norm }
    }
    let mut loops = Vec::new();
    let mut seen = BTreeSet::new();
    let mut points = 0;
    loop {
        ensure!(seen.insert(li), "loop-list cycle");
        let ring = ring_impl(
            g,
            index,
            fi,
            li,
            EdgeSide::Plane,
            PLANAR_FACE_POINT_BUDGET - points,
        )?;
        points = planar_points_with(points, ring.len()).context(PLANAR_BUDGET_EXCEEDED)?;
        loops.push(ring);
        match index.resolve(li, &g.objects[li].fields["m_nextLoop"])? {
            Some(next) => li = next,
            None => break,
        }
    }
    let (vertices, triangles) =
        match plane_mesh(&loops, orient, origin, x, y, work, station_pairs_left) {
            Err(error) if error.to_string().starts_with(AREA_MISMATCH) => {
                // The outline of two lobes that touch at a vertex is one ring that visits
                // it twice, which earcut covers a sliver beside (#1732): split, once.
                match split_pinched_rings(&loops, work, PLANAR_WORK_BUDGET)? {
                    Some(split) => {
                        plane_mesh(&split, orient, origin, x, y, work, station_pairs_left).map_err(
                            |second| {
                                // A face the second try runs out of budget on says so.
                                if second.to_string().starts_with(PLANAR_BUDGET_EXCEEDED) {
                                    second
                                } else {
                                    error
                                }
                            },
                        )?
                    }
                    None => return Err(error),
                }
            }
            other => other?,
        };
    let vertex_count = vertices.len();
    Ok(Some(FaceMesh {
        face_index: fi,
        face_tag: f.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
        render_style_id: crate::native_metadata::identifier(&f.fields["m_renderStyleId"])
            .context("render style id")?,
        vertices,
        triangles,
        normal,
        normals: vec![normal; vertex_count],
        analytic_surface: None,
        trim_uv: Vec::new(),
    }))
}

/// The text a planar face is refused with when its triangles do not add up to its rings' area.
const AREA_MISMATCH: &str = "triangulated area mismatch";

/// The most points all the rings of one planar face may hold (#1748). Earcut,
/// `retain_boundary_points` and `split_pinched_rings` are super-linear in a face's
/// points, and a hostile file can give each edge of a ring up to
/// [`EDGE_POINT_BUDGET`] of them: they are counted as each edge is read, before the
/// edge is refined, so that no more than the points left are ever made (#1770); the
/// parent's ring and the regions' rings of a face with regions share one such budget,
/// the trimmed-cell path has its own budgets. The
/// largest planar face of the 2023 to 2027 samples, the BIM4LCA models and the
/// reference models holds 2,308 points (Autodesk's Snowdon Towers Architectural), so
/// this is 4.3 times it.
const PLANAR_FACE_POINT_BUDGET: usize = 10_000;

/// The most work one planar face may ask in all (#1748): its outer rings and the
/// second try after a split share it. It is counted by [`retain_boundary_points_within`]
/// (for each point earcut left out, a triangle edge containing that point may
/// need a scan of all boundary edges), by [`split_pinched_rings`] (every pair of
/// points of a ring it compares) and by [`conform_used_planar_stations`] (each
/// candidate edge and station pair it tests). When the limit was introduced,
/// the boundary search used up to 14,597,894 units on the `rme` samples, so this
/// is 17 times that, about two seconds of one face.
const PLANAR_WORK_BUDGET: u64 = 250_000_000;

/// Limit the optional conform pass within the shared planar work budget.
const PLANAR_STATION_PAIR_BUDGET: u64 = 1_000_000;

/// The text a planar face is refused with when its rings hold more points than
/// [`PLANAR_FACE_POINT_BUDGET`], before any of them is triangulated.
const PLANAR_BUDGET_EXCEEDED: &str = "planar face budget exceeded";

/// The most points the trim ring of one cylinder face may hold (#1815). Its edges
/// shared with a plane that crosses it take the points that plane's polygon takes,
/// and each plane's are held to [`PLANAR_FACE_POINT_BUDGET`]; a cylinder cut by its
/// two end planes, the column or pipe, needs at most twice that. Without it each
/// such edge could hold [`EDGE_POINT_BUDGET`] points and a loop of many the sum,
/// all of which the face's tessellation then walks.
const CYLINDER_RING_POINT_BUDGET: usize = 2 * PLANAR_FACE_POINT_BUDGET;

/// The most trim loops a cylinder face is meshed with. [`crossing_trim_rings`] compares
/// every pair of loops in each strip, so its work grows with their square; the point
/// budget alone would let one face hold thousands. A face with more is refused and
/// falls back as one with loops the mesher cannot read does.
const CYLINDER_TRIM_LOOP_LIMIT: usize = 64;

/// The text a cylinder face is refused with when its trim ring would hold more
/// points than [`CYLINDER_RING_POINT_BUDGET`], counted before each edge is refined.
const CYLINDER_BUDGET_EXCEEDED: &str = "cylinder trim budget exceeded";

/// The points a planar face holds once a ring of `ring` points joins the `points` it
/// has, or `None` where that is over [`PLANAR_FACE_POINT_BUDGET`] or does not fit a
/// `usize`.
fn planar_points_with(points: usize, ring: usize) -> Option<usize> {
    points
        .checked_add(ring)
        .filter(|total| *total <= PLANAR_FACE_POINT_BUDGET)
}

/// The vertices of a planar face and the triangles on them, by their indices.
type PlaneMesh = (Vec<[f64; 3]>, Vec<[u32; 3]>);

/// Split a one-sided triangle edge at an already-used boundary station of
/// this face. Earcut can use that station in other triangles while leaving
/// the longer edge intact. All inserted vertices keep their authored UVs.
fn conform_used_planar_stations(
    points: &[[f64; 2]],
    plane_x: [f64; 3],
    plane_y: [f64; 3],
    triangles: &[[u32; 3]],
    work: &mut u64,
    station_pairs_left: &mut u64,
) -> Result<Option<Vec<[u32; 3]>>> {
    use crate::vector_math::{cross as vector_cross, dot};
    const DISTANCE_FT: f64 = 1e-10;
    if *work >= PLANAR_WORK_BUDGET || *station_pairs_left == 0 {
        return Ok(None);
    }
    let key = |a: u32, b: u32| (a.min(b), a.max(b));
    let mut incidences = BTreeMap::<_, usize>::new();
    for &[a, b, c] in triangles {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *incidences.entry(key(u, v)).or_default() += 1;
        }
    }
    let boundary: Vec<_> = incidences
        .iter()
        .filter_map(|(&edge, &count)| (count == 1).then_some(edge))
        .collect();
    let stations: BTreeSet<_> = boundary.iter().flat_map(|&(a, b)| [a, b]).collect();
    let [u0, v0] = points[0];
    let positions: Vec<[f64; 3]> = points
        .iter()
        .map(|&[u, v]| std::array::from_fn(|k| (u - u0) * plane_x[k] + (v - v0) * plane_y[k]))
        .collect();
    ensure!(
        positions
            .iter()
            .flatten()
            .all(|coordinate| coordinate.is_finite()),
        "invalid planar boundary positions"
    );
    let by_axis: [Vec<u32>; 3] = std::array::from_fn(|axis| {
        let mut order: Vec<_> = stations.iter().copied().collect();
        order.sort_unstable_by(|&a, &b| {
            positions[a as usize][axis]
                .total_cmp(&positions[b as usize][axis])
                .then(a.cmp(&b))
        });
        order
    });
    let local = |a: u32, b: u32| {
        std::array::from_fn(|axis| positions[b as usize][axis] - positions[a as usize][axis])
    };
    let mut splits = BTreeMap::new();
    for (a, b) in boundary {
        let run = local(a, b);
        let length2 = dot(run, run);
        if length2 <= DISTANCE_FT * DISTANCE_FT {
            continue;
        }
        let limit2 = DISTANCE_FT * DISTANCE_FT * length2;
        let margin = DISTANCE_FT * length2.sqrt();
        let mut ordered = Vec::new();
        // A point within the collinearity tolerance lies within this
        // coordinate interval. Use the longest axis of the edge to reduce
        // the station search before doing the physical distance test.
        let axis = (0..3)
            .max_by(|&x, &y| run[x].abs().total_cmp(&run[y].abs()))
            .expect("three physical axes");
        let pa = positions[a as usize][axis];
        let pb = positions[b as usize][axis];
        let lo = pa.min(pb) - DISTANCE_FT;
        let hi = pa.max(pb) + DISTANCE_FT;
        let first = by_axis[axis].partition_point(|&p| positions[p as usize][axis] < lo);
        let end = by_axis[axis].partition_point(|&p| positions[p as usize][axis] <= hi);
        for &p in &by_axis[axis][first..end] {
            if *work >= PLANAR_WORK_BUDGET || *station_pairs_left == 0 {
                return Ok(None);
            }
            *work += 1;
            *station_pairs_left -= 1;
            let toward = local(a, p);
            let along = dot(toward, run);
            if along > margin && along < length2 - margin {
                let off = vector_cross(toward, run);
                if dot(off, off) <= limit2 {
                    ordered.push((along, p));
                }
            }
        }
        if ordered.is_empty() {
            continue;
        }
        ordered.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        ensure!(
            ordered
                .windows(2)
                .all(|pair| pair[1].0 - pair[0].0 > margin),
            "ambiguous coincident planar boundary stations"
        );
        splits.insert(
            (a, b),
            ordered.into_iter().map(|(_, p)| p).collect::<Vec<_>>(),
        );
    }
    if splits.is_empty() {
        return Ok(None);
    }
    let mut result = Vec::with_capacity(triangles.len() + splits.len());
    for &triangle in triangles {
        let mut pending = vec![triangle];
        while let Some(t) = pending.pop() {
            let edge = (0..3).find(|&i| splits.contains_key(&key(t[i], t[(i + 1) % 3])));
            if let Some(i) = edge {
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let mut chain = splits
                    .remove(&key(a, b))
                    .context("planar split edge disappeared")?;
                if a > b {
                    chain.reverse();
                }
                let winding =
                    cross(points[a as usize], points[b as usize], points[c as usize]).signum();
                let mut previous = a;
                for next in chain.into_iter().chain([b]) {
                    let tri = [previous, next, c];
                    let signed_area = cross(
                        points[previous as usize],
                        points[next as usize],
                        points[c as usize],
                    );
                    ensure!(
                        signed_area * winding > 1e-12,
                        "planar boundary split degenerates or reverses a triangle"
                    );
                    pending.push(tri);
                    previous = next;
                }
            } else {
                result.push(t);
            }
        }
    }
    ensure!(splits.is_empty(), "unapplied planar boundary split");
    Ok(Some(result))
}

/// The vertices on the plane (`origin + u x + v y`) and the triangles of a planar face's
/// rings `loops`, in the plane's own coordinates: every ring at an even nesting depth is
/// an outer ring and the rings one level in are its holes. The triangles must add up to
/// the area the rings enclose.
fn plane_mesh(
    loops: &[Vec<[f64; 2]>],
    orient: bool,
    origin: [f64; 3],
    x: [f64; 3],
    y: [f64; 3],
    work: &mut u64,
    station_pairs_left: &mut u64,
) -> Result<PlaneMesh> {
    // A face can contain multiple disconnected outer rings, with nested holes.
    let depths: Vec<_> = loops
        .iter()
        .enumerate()
        .map(|(i, r)| {
            loops
                .iter()
                .enumerate()
                .filter(|(j, s)| *j != i && inside(r[0], s))
                .count()
        })
        .collect();
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for (i, outer) in loops
        .iter()
        .enumerate()
        .filter(|(i, _)| depths[*i] % 2 == 0)
    {
        let mut pts = outer.clone();
        let mut holes = Vec::new();
        let mut boundary_edges = BTreeSet::new();
        let mut add_boundary_edges = |start: usize, end: usize| {
            for k in start..end {
                let a = k as u32;
                let b = (if k + 1 == end { start } else { k + 1 }) as u32;
                boundary_edges.insert((a.min(b), a.max(b)));
            }
        };
        add_boundary_edges(0, pts.len());
        let mut expected = area(outer).abs();
        for (j, h) in loops.iter().enumerate() {
            if depths[j] == depths[i] + 1 && inside(h[0], outer) {
                holes.push(pts.len() as u32);
                let start = pts.len();
                pts.extend_from_slice(h);
                add_boundary_edges(start, pts.len());
                expected -= area(h).abs()
            }
        }
        let mut ts = Vec::<u32>::new();
        earcut::Earcut::new().earcut(pts.iter().copied(), &holes, &mut ts);
        ensure!(
            !ts.is_empty() && ts.len().is_multiple_of(3),
            "triangulation failed"
        );
        let mut earcut_triangles = ts
            .chunks_exact(3)
            .map(|t| [t[0], t[1], t[2]])
            .collect::<Vec<_>>();
        ensure!(
            earcut_triangles
                .iter()
                .flatten()
                .all(|i| (*i as usize) < pts.len()),
            "triangle bounds"
        );
        // Earcut can retain collinear points only in zero-area triangles. Drop
        // those first so boundary restoration does not mistake them for usable
        // incident triangles and subsequently leave a T-junction behind.
        earcut_triangles.retain(|t| {
            cross(pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]).abs() > 1e-12
        });
        retain_boundary_points(&pts, &boundary_edges, &mut earcut_triangles, work)?;
        // Keep the validated triangulation if the safe split cannot be proved.
        if let Ok(Some(conformed)) =
            conform_used_planar_stations(&pts, x, y, &earcut_triangles, work, station_pairs_left)
        {
            earcut_triangles = conformed;
        }
        let mut sum = 0.;
        let base = vertices.len() as u32;
        for t in &mut earcut_triangles {
            ensure!(
                t.iter().all(|v| (*v as usize) < pts.len()),
                "triangle bounds"
            );
            let a = cross(pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
            sum += a.abs() / 2.;
            if a.abs() <= 1e-12 {
                continue;
            }
            if (a > 0.) != orient {
                t.swap(1, 2)
            }
            triangles.push([base + t[0], base + t[1], base + t[2]])
        }
        ensure!(
            (sum - expected).abs() <= 1e-7 * expected.max(1.),
            "{AREA_MISMATCH}: {sum} vs {expected}"
        );
        for uv in pts {
            vertices.push(std::array::from_fn(|k| {
                origin[k] + uv[0] * x[k] + uv[1] * y[k]
            }))
        }
    }
    if triangles.is_empty() {
        bail!("no bounded triangles")
    }
    Ok((vertices, triangles))
}

/// The rings of `loops` with each that visits a vertex twice split there into the rings
/// it is made of (the outline of two lobes that touch at a vertex is one such ring), or
/// `None` when no ring does. A ring of two points has no area and is dropped; a ring
/// that starts at the shared vertex is turned to start at the next, so that the nesting
/// test does not read the point where two rings touch (#1732). Each pair of points it
/// compares is a unit of the face's `work`, so that a ring of many lobes is refused
/// past `budget` instead of searched in time that grows with the cube of its points
/// (#1748).
fn split_pinched_rings(
    loops: &[Vec<[f64; 2]>],
    work: &mut u64,
    budget: u64,
) -> Result<Option<Vec<Vec<[f64; 2]>>>> {
    let mut out = Vec::new();
    let mut split_any = false;
    for ring in loops {
        let mut pending = vec![ring.clone()];
        while let Some(mut ring) = pending.pop() {
            ring.dedup_by(|a, b| close(*a, *b));
            while ring.len() > 1 && close(ring[0], ring[ring.len() - 1]) {
                ring.pop();
            }
            let mut twice = None;
            'search: for i in 0..ring.len() {
                for j in i + 1..ring.len() {
                    *work += 1;
                    ensure!(*work <= budget, PLANAR_BUDGET_EXCEEDED);
                    if close(ring[i], ring[j]) {
                        twice = Some((i, j));
                        break 'search;
                    }
                }
            }
            let Some((i, j)) = twice else {
                if ring.len() >= 3 {
                    out.push(ring);
                }
                continue;
            };
            split_any = true;
            let mut lobe = ring[i..j].to_vec();
            lobe.rotate_left(1);
            let mut rest = ring[..i].to_vec();
            rest.extend_from_slice(&ring[j..]);
            if i == 0 {
                rest.rotate_left(1);
            }
            pending.push(lobe);
            pending.push(rest);
        }
    }
    Ok(split_any.then_some(out))
}

/// Tessellate one Face whose saved surface is a bounded cylindrical surface.
/// The analytic surface and UV trim are retained alongside the mesh.
// Experimental: preserve an agreed analytic plane/cylinder edge through strip clipping.
#[derive(Clone)]
struct RecordedCylinderEdge {
    edge: usize,
    side: usize,
    points: Vec<[f64; 2]>,
}

type SharedStripEdges = BTreeMap<usize, Vec<[f64; 2]>>;
type UvKey = [u64; 2];

fn uv_key(point: [f64; 2]) -> UvKey {
    point.map(|v| if v == 0. { 0 } else { v.to_bits() })
}

struct SharedStripPlanner<'a, 'g> {
    graph: &'g ObjectGraph,
    index: &'a PointerIndex<'g>,
    cylinder: &'a AnalyticCylinder,
    knots: &'a [f64],
    ring: &'a [[f64; 2]],
    spans_by_u: Vec<(f64, usize)>,
}

type StripSpanInsertions = Vec<(usize, Vec<[f64; 2]>)>;

impl SharedStripPlanner<'_, '_> {
    fn curve_point(&self, [u, v]: [f64; 2]) -> [f64; 3] {
        let cyl = self.cylinder;
        let (s, c) = u.sin_cos();
        std::array::from_fn(|k| {
            cyl.center[k] + cyl.radius * (c * cyl.x_vec[k] + s * cyl.y_vec[k]) + v * cyl.z_vec[k]
        })
    }

    fn consistent_plane(&self, source: &RecordedCylinderEdge) -> Option<([f64; 3], [f64; 3])> {
        let edge = &self.graph.objects[source.edge];
        let faces = edge.fields["m_pFace"].as_array()?;
        if faces.len() != 2 {
            return None;
        }
        let plane_side = 1 - source.side;
        let plane_face = self.index.resolve(source.edge, &faces[plane_side]).ok()??;
        let surface = self
            .index
            .resolve(
                plane_face,
                &self.graph.objects[plane_face].fields["m_pSurf"],
            )
            .ok()??;
        let plane = &self.graph.objects[surface];
        if plane.class_name != "Plane" {
            return None;
        }
        let o = point::<3>(&plane.fields["m_origin"]).ok()?;
        let x = point::<3>(&plane.fields["m_xVec"]).ok()?;
        let y = point::<3>(&plane.fields["m_yVec"]).ok()?;
        let normal = unit_normal(x, y).ok()?;
        let ends = edge.fields["m_firstAndLastEdgePnts"].as_array()?;
        let [first, last] = ends else { return None };
        let middle = edge.fields["m_interiorEdgePnts"].as_array()?;
        for p in std::iter::once(first)
            .chain(middle)
            .chain(std::iter::once(last))
        {
            let [u, v] = point::<2>(&p["uv"][plane_side]).ok()?;
            let plane_point = std::array::from_fn(|k| o[k] + u * x[k] + v * y[k]);
            let curved_point = self.curve_point(point::<2>(&p["uv"][source.side]).ok()?);
            if point_distance(plane_point, curved_point) > EDGE_ON_PLANE {
                return None;
            }
        }
        Some((o, normal))
    }

    fn retained_span(&self, source: [[f64; 2]; 2]) -> Option<(usize, [[f64; 2]; 2])> {
        // The ring join may retain the adjacent edge's copy of a coincident endpoint.
        // Search near the same grid knot, then require unique 3D endpoint agreement.
        const U_ROUNDOFF: f64 = 1e-12;
        let low = source[0][0].min(source[1][0]);
        let start = self
            .spans_by_u
            .partition_point(|&(u, _)| u < low - U_ROUNDOFF);
        let mut found = None;
        for &(u, span) in &self.spans_by_u[start..] {
            if u > low + U_ROUNDOFF {
                break;
            }
            let mut ends = [self.ring[span], self.ring[(span + 1) % self.ring.len()]];
            if (source[0][0] < source[1][0]) != (ends[0][0] < ends[1][0]) {
                ends.reverse();
            }
            if (0..2).all(|i| {
                (source[i][0] - ends[i][0]).abs() <= U_ROUNDOFF
                    && point_distance(self.curve_point(source[i]), self.curve_point(ends[i]))
                        <= EDGE_ON_PLANE
            }) {
                if found.is_some() {
                    return None;
                }
                found = Some((span, ends));
            }
        }
        found
    }

    fn edge(
        &self,
        source: &RecordedCylinderEdge,
        max_added: usize,
    ) -> Option<(Vec<[f64; 2]>, StripSpanInsertions)> {
        let points = &source.points;
        let [first, .., last] = points.as_slice() else {
            return None;
        };
        let direction = (last[0] - first[0]).signum();
        if isoparametric_axis(points).is_some()
            || (last[0] - first[0]).abs() >= std::f64::consts::PI
            || points
                .windows(2)
                .any(|p| direction * (p[1][0] - p[0][0]) <= 1e-12)
        {
            return None;
        }
        let (origin, normal) = self.consistent_plane(source)?;
        let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let signed = |point: [f64; 3]| dot(std::array::from_fn(|k| point[k] - origin[k]), normal);
        let v_slope = dot(self.cylinder.z_vec, normal);
        if v_slope.abs() < 1e-7
            || points
                .iter()
                .any(|&p| signed(self.curve_point(p)).abs() > EDGE_ON_PLANE)
        {
            return None;
        }

        let mut plan = Vec::<[f64; 2]>::new();
        let mut insertions = Vec::new();
        let mut added = 0;
        for pair in points.windows(2) {
            let (span, [a, b]) = self.retained_span([pair[0], pair[1]])?;
            if signed(self.curve_point(a)).abs() > EDGE_ON_PLANE
                || signed(self.curve_point(b)).abs() > EDGE_ON_PLANE
            {
                return None;
            }
            match plan.last() {
                None => plan.push(a),
                Some(prior) if uv_key(*prior) == uv_key(a) => {}
                Some(_) => return None,
            }
            let low = a[0].min(b[0]);
            let high = a[0].max(b[0]);
            let start = self.knots.partition_point(|u| *u <= low + 1e-12);
            let stop = self.knots.partition_point(|u| *u < high - 1e-12);
            let mut inserts = Vec::new();
            for &u in self.knots.get(start..stop)? {
                let v = -signed(self.curve_point([u, 0.])) / v_slope;
                let q = [u, v];
                if !v.is_finite()
                    || v < self.cylinder.v_range[0] - 1e-9
                    || v > self.cylinder.v_range[1] + 1e-9
                    || signed(self.curve_point(q)).abs() > EDGE_ON_PLANE
                    || added >= max_added
                    || points.len() + added >= EDGE_POINT_BUDGET
                {
                    return None;
                }
                inserts.push(q);
                added += 1;
            }
            if direction < 0. {
                inserts.reverse();
            }
            plan.extend_from_slice(&inserts);
            plan.push(b);
            if !inserts.is_empty() {
                if uv_key(self.ring[span]) != uv_key(a) {
                    inserts.reverse();
                }
                insertions.push((span, inserts));
            }
        }
        if insertions.is_empty() {
            return None;
        }
        for pair in plan.windows(2) {
            let a = self.curve_point(pair[0]);
            let b = self.curve_point(pair[1]);
            let middle_u = (pair[0][0] + pair[1][0]) * 0.5;
            let v = -signed(self.curve_point([middle_u, 0.])) / v_slope;
            if distance_to_chord(self.curve_point([middle_u, v]), a, b)
                > EDGE_SAGITTA + EDGE_ON_PLANE
            {
                return None;
            }
        }
        Some((plan, insertions))
    }
}

fn plan_shared_strip_edges(
    mut planner: SharedStripPlanner<'_, '_>,
    recorded: &[RecordedCylinderEdge],
    plans: &mut SharedStripEdges,
) -> Option<Vec<[f64; 2]>> {
    let ring = planner.ring;
    planner.spans_by_u = (0..ring.len())
        .map(|i| (ring[i][0].min(ring[(i + 1) % ring.len()][0]), i))
        .collect();
    planner
        .spans_by_u
        .sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let mut inserts = BTreeMap::new();
    let mut remaining = CYLINDER_RING_POINT_BUDGET.checked_sub(ring.len())?;
    for edge in recorded {
        if let Some((plan, spans)) = planner.edge(edge, remaining) {
            if spans.iter().any(|(i, _)| inserts.contains_key(i)) {
                continue;
            }
            remaining -= spans.iter().map(|(_, points)| points.len()).sum::<usize>();
            inserts.extend(spans);
            plans.insert(edge.edge, plan);
        }
    }
    if inserts.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for (i, &point) in ring.iter().enumerate() {
        out.push(point);
        if let Some(points) = inserts.remove(&i) {
            out.extend(points);
        }
    }
    Some(out)
}

pub fn cylinder_face(
    g: &ObjectGraph,
    fi: usize,
    profile: CylinderTessellationProfile,
) -> Result<FaceMesh> {
    cylinder_face_with_shared_edges(g, fi, profile, &mut BTreeMap::new())
}

fn cylinder_face_with_shared_edges(
    g: &ObjectGraph,
    fi: usize,
    profile: CylinderTessellationProfile,
    plans: &mut SharedStripEdges,
) -> Result<FaceMesh> {
    ensure!(
        profile.chord_error.is_finite() && profile.chord_error > 0.,
        "invalid cylinder chord error"
    );
    ensure!(
        profile.max_v_edge.is_finite() && profile.max_v_edge > 0.,
        "invalid cylinder V edge"
    );
    let index = PointerIndex::new(g);
    let face = g.objects.get(fi).context("face index")?;
    ensure!(face.class_name == "Face", "not Face");
    ensure!(
        face.fields["m_faceRegions"]
            .as_array()
            .is_some_and(|items| items.is_empty()),
        "face regions need subdivision"
    );
    let surface_index = index
        .resolve(fi, &face.fields["m_pSurf"])?
        .context("face surface")?;
    let surface = &g.objects[surface_index];
    ensure!(
        surface.class_name == "CylSurf",
        "unsupported surface {}",
        surface.class_name
    );
    let center = point::<3>(&surface.fields["m_center"])?;
    let radius = surface.fields["m_radius"]
        .as_f64()
        .context("cylinder radius")?;
    ensure!(radius.is_finite() && radius > 0., "invalid cylinder radius");
    let x_vec = point::<3>(&surface.fields["m_xVec"])?;
    let y_vec = point::<3>(&surface.fields["m_yVec"])?;
    let z_vec = point::<3>(&surface.fields["m_zVec"])?;
    let dot = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let norm = |a: [f64; 3]| dot(a, a).sqrt();
    ensure!(
        (norm(x_vec) - 1.).abs() < 1e-7
            && (norm(y_vec) - 1.).abs() < 1e-7
            && (norm(z_vec) - 1.).abs() < 1e-7,
        "cylinder basis not unit"
    );
    ensure!(
        dot(x_vec, y_vec).abs() < 1e-7
            && dot(x_vec, z_vec).abs() < 1e-7
            && dot(y_vec, z_vec).abs() < 1e-7,
        "cylinder basis not orthogonal"
    );
    let cross_xy = [
        x_vec[1] * y_vec[2] - x_vec[2] * y_vec[1],
        x_vec[2] * y_vec[0] - x_vec[0] * y_vec[2],
        x_vec[0] * y_vec[1] - x_vec[1] * y_vec[0],
    ];
    // A left-handed basis is the same cylinder: only the surface's own
    // normal, ∂P/∂u × ∂P/∂v as on a plane, turns inward (#1247).
    let handed = if dot(cross_xy, z_vec) > 0. { 1. } else { -1. };
    let envelope = surface.fields["m_Envelope"]["m_corners"]
        .as_array()
        .context("cylinder envelope")?;
    ensure!(envelope.len() == 2, "cylinder envelope bounds");
    let u_range = [
        envelope[0][0].as_f64().context("u min")?,
        envelope[1][0].as_f64().context("u max")?,
    ];
    let v_range = [
        envelope[0][1].as_f64().context("v min")?,
        envelope[1][1].as_f64().context("v max")?,
    ];
    ensure!(
        u_range.iter().chain(v_range.iter()).all(|v| v.is_finite()),
        "nonfinite cylinder envelope"
    );
    ensure!(
        u_range[1] > u_range[0]
            && u_range[1] - u_range[0] <= std::f64::consts::TAU + 1e-7
            && v_range[1] > v_range[0],
        "invalid cylinder envelope or seam crossing"
    );
    let loop_index = index
        .resolve(fi, &face.fields["m_pFirstLoop"])?
        .context("cylinder trim loop")?;
    // Two loops on part of a turn are rings meshed band by band (`band_mesh`), whose
    // points are all the face's, for its steps and for the plane beside it
    // (`refined_plane_edge`). Two making a full turn, a tube with no seam edge, are
    // refused: no saved file read so far has one to check a reader against.
    let enable_strip_plan = recovery::agreeing_strip_enabled();
    let mut recorded = Vec::new();
    let (trim_uv, rings) =
        match index.resolve(loop_index, &g.objects[loop_index].fields["m_nextLoop"])? {
            None if enable_strip_plan => (
                ring_impl_recorded(
                    g,
                    &index,
                    fi,
                    loop_index,
                    EdgeSide::Cylinder,
                    CYLINDER_RING_POINT_BUDGET,
                    Some(&mut recorded),
                )?,
                None,
            ),
            None => (ring(g, &index, fi, loop_index)?, None),
            Some(second) => {
                // Two or more loops (an outer boundary and the holes cut in it, or
                // several pieces) share the face's point budget, which bounds the
                // work however many there are: a loop given too few points for its
                // edges is refused as the budget's own error.
                let mut loops = vec![loop_index, second];
                let mut seen: BTreeSet<usize> = loops.iter().copied().collect();
                while let Some(next) = index.resolve(
                    *loops.last().unwrap(),
                    &g.objects[*loops.last().unwrap()].fields["m_nextLoop"],
                )? {
                    ensure!(seen.insert(next), "loop-list cycle");
                    loops.push(next);
                    ensure!(
                        loops.len() <= CYLINDER_TRIM_LOOP_LIMIT,
                        "cylinder trim loop count exceeded"
                    );
                }
                ensure!(
                    (u_range[1] - u_range[0] - std::f64::consts::TAU).abs() > 1e-7,
                    "two cylinder trim loops on a full turn unsupported"
                );
                let budget = CYLINDER_RING_POINT_BUDGET / loops.len();
                let rings = loops
                    .iter()
                    .map(|&li| ring_impl(g, &index, fi, li, EdgeSide::Cylinder, budget))
                    .collect::<Result<Vec<_>>>()?;
                (rings.iter().flatten().copied().collect(), Some(rings))
            }
        };
    ensure!(!trim_uv.is_empty(), "empty cylinder trim");
    let mut trim_min = [f64::INFINITY; 2];
    let mut trim_max = [f64::NEG_INFINITY; 2];
    for uv in &trim_uv {
        for k in 0..2 {
            trim_min[k] = trim_min[k].min(uv[k]);
            trim_max[k] = trim_max[k].max(uv[k]);
        }
    }
    ensure!(
        (trim_min[0] - trim_max[0]).abs() > 1e-12 && (trim_min[1] - trim_max[1]).abs() > 1e-12,
        "degenerate cylinder trim"
    );
    let tol = 1e-7;
    for (a, b) in trim_uv
        .iter()
        .zip(trim_uv.iter().cycle().skip(1))
        .take(trim_uv.len())
    {
        ensure!(
            a[0] >= u_range[0] - tol
                && a[0] <= u_range[1] + tol
                && a[1] >= v_range[0] - tol
                && a[1] <= v_range[1] + tol
                && b[0] >= u_range[0] - tol
                && b[0] <= u_range[1] + tol
                && b[1] >= v_range[0] - tol
                && b[1] <= v_range[1] + tol,
            "cylinder trim outside envelope"
        );
        ensure!(
            (b[0] - a[0]).hypot(b[1] - a[1]) > tol,
            "repeated cylinder trim vertex"
        );
    }
    // A loop that runs round its UV box, side by side, is meshed as a grid;
    // any other is cut into strips across U (#1247).
    let rectangular = trim_uv.len() >= 4 && {
        let mut covered = [0.; 4];
        let mut perimeter = 0.;
        let mut on_sides = true;
        for (a, b) in trim_uv
            .iter()
            .zip(trim_uv.iter().cycle().skip(1))
            .take(trim_uv.len())
        {
            let du = b[0] - a[0];
            let dv = b[1] - a[1];
            let length = du.hypot(dv);
            let side = if dv.abs() < tol && (a[1] - trim_min[1]).abs() < tol {
                Some(0)
            } else if du.abs() < tol && (a[0] - trim_max[0]).abs() < tol {
                Some(1)
            } else if dv.abs() < tol && (a[1] - trim_max[1]).abs() < tol {
                Some(2)
            } else if du.abs() < tol && (a[0] - trim_min[0]).abs() < tol {
                Some(3)
            } else {
                None
            };
            let Some(side) = side else {
                on_sides = false;
                break;
            };
            covered[side] += length;
            perimeter += length;
        }
        let expected_perimeter = 2. * ((trim_max[0] - trim_min[0]) + (trim_max[1] - trim_min[1]));
        on_sides
            && (perimeter - expected_perimeter).abs() <= tol * expected_perimeter.max(1.)
            && (covered[0] - (trim_max[0] - trim_min[0])).abs() <= tol
            && (covered[1] - (trim_max[1] - trim_min[1])).abs() <= tol
            && (covered[2] - (trim_max[0] - trim_min[0])).abs() <= tol
            && (covered[3] - (trim_max[1] - trim_min[1])).abs() <= tol
    };
    // Keep a full-turn trim from collapsing to coincident seam vertices when a
    // deliberately coarse profile is supplied. This is a geometric validity
    // bound, independent of the analytic chord-error policy.
    let sagitta_ratio = (profile.chord_error / (2. * radius)).min(1.);
    let angular_step = (4. * sagitta_ratio.sqrt().asin()).min(std::f64::consts::FRAC_PI_2);
    ensure!(
        angular_step.is_finite() && angular_step > 0.,
        "cylinder tessellation precision underflow"
    );
    let u_values = tessellation_axis(
        trim_min[0],
        trim_max[0],
        angular_step,
        trim_uv.iter().map(|p| p[0]),
    )
    .context("cylinder tessellation grid too large")?;
    let v_values = tessellation_axis(
        trim_min[1],
        trim_max[1],
        profile.max_v_edge,
        trim_uv.iter().map(|p| p[1]),
    )
    .context("cylinder tessellation grid too large")?;
    const MAX_GRID_VERTICES: usize = 2_000_000;
    ensure!(
        u_values.len() <= MAX_GRID_VERTICES && v_values.len() <= MAX_GRID_VERTICES,
        "cylinder tessellation grid too large"
    );
    let nu = u_values.len() - 1;
    let nv = v_values.len() - 1;
    let grid_vertices = (nu + 1)
        .checked_mul(nv + 1)
        .context("cylinder vertex count overflow")?;
    let grid_triangles = nu
        .checked_mul(nv)
        .and_then(|v| v.checked_mul(2))
        .context("cylinder triangle count overflow")?;
    ensure!(
        grid_vertices <= MAX_GRID_VERTICES && grid_triangles <= MAX_GRID_VERTICES * 2,
        "cylinder tessellation grid too large"
    );
    let orient = surface.fields["m_orientFlag"]
        .as_bool()
        .context("cylinder orientation")?
        ^ (face.fields["m_faceFlags_v9"]
            .as_u64()
            .context("face flags")?
            & 2
            != 0);
    let eval = |u: f64, v: f64| {
        let (s, c) = u.sin_cos();
        [
            center[0] + radius * (c * x_vec[0] + s * y_vec[0]) + v * z_vec[0],
            center[1] + radius * (c * x_vec[1] + s * y_vec[1]) + v * z_vec[1],
            center[2] + radius * (c * x_vec[2] + s * y_vec[2]) + v * z_vec[2],
        ]
    };
    let analytic_surface = Some(AnalyticCylinder {
        center,
        radius,
        x_vec,
        y_vec,
        z_vec,
        orient_flag: orient,
        u_range,
        v_range,
    });
    if let Some(rings) = rings {
        let (vertices, normals, triangles) =
            band_mesh(&rings, &u_values, orient, handed, eval, [x_vec, y_vec])?;
        return Ok(FaceMesh {
            face_index: fi,
            face_tag: face.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
            render_style_id: crate::native_metadata::identifier(&face.fields["m_renderStyleId"])?,
            vertices,
            triangles,
            normal: normals[0],
            normals,
            analytic_surface,
            trim_uv,
        });
    }
    if !rectangular {
        let mut strip_plans = SharedStripEdges::new();
        let final_trim = enable_strip_plan
            .then(|| {
                plan_shared_strip_edges(
                    SharedStripPlanner {
                        graph: g,
                        index: &index,
                        cylinder: analytic_surface.as_ref().expect("analytic cylinder"),
                        knots: &u_values,
                        ring: &trim_uv,
                        spans_by_u: Vec::new(),
                    },
                    &recorded,
                    &mut strip_plans,
                )
            })
            .flatten();
        let (vertices, normals, triangles) = strip_mesh(
            final_trim.as_deref().unwrap_or(&trim_uv),
            &u_values,
            radius,
            orient,
            handed,
            eval,
            [x_vec, y_vec],
        )?;
        plans.extend(strip_plans);
        return Ok(FaceMesh {
            face_index: fi,
            face_tag: face.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
            render_style_id: crate::native_metadata::identifier(&face.fields["m_renderStyleId"])?,
            vertices,
            triangles,
            normal: normals[0],
            normals,
            analytic_surface,
            trim_uv,
        });
    }
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    for &v in v_values.iter().take(nv + 1) {
        for &u in u_values.iter().take(nu + 1) {
            vertices.push(eval(u, v));
            let (s, c) = u.sin_cos();
            let sign = if orient { handed } else { -handed };
            let n = [
                sign * (c * x_vec[0] + s * y_vec[0]),
                sign * (c * x_vec[1] + s * y_vec[1]),
                sign * (c * x_vec[2] + s * y_vec[2]),
            ];
            normals.push(n);
        }
    }
    let mut triangles = Vec::new();
    let row = nu + 1;
    for j in 0..nv {
        for i in 0..nu {
            let a = (j * row + i) as u32;
            let b = a + 1;
            let c = a + row as u32;
            let d = c + 1;
            if orient {
                triangles.extend([[a, b, d], [a, d, c]]);
            } else {
                triangles.extend([[a, d, b], [a, c, d]]);
            }
        }
    }
    Ok(FaceMesh {
        face_index: fi,
        face_tag: face.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
        render_style_id: crate::native_metadata::identifier(&face.fields["m_renderStyleId"])?,
        vertices,
        triangles,
        normal: normals[0],
        normals,
        analytic_surface,
        trim_uv,
    })
}

/// Vertices, normals and triangles of a cylinder face.
type CylinderStrips = (Vec<[f64; 3]>, Vec<[f64; 3]>, Vec<[u32; 3]>);

/// A cylinder face whose trim loop is not its UV box: the loop is clipped to
/// strips across U no wider than the grid's angular step, each strip earcut in
/// arc-length coordinates, so every edge stays within the chord bound while V,
/// along which the cylinder is straight, needs no division. The strips must
/// cover the loop's own area, or the loop is taken as self-intersecting.
fn strip_mesh(
    trim_uv: &[[f64; 2]],
    u_values: &[f64],
    radius: f64,
    orient: bool,
    handed: f64,
    eval: impl Fn(f64, f64) -> [f64; 3],
    [x_vec, y_vec]: [[f64; 3]; 2],
) -> Result<CylinderStrips> {
    // Each strip clips the whole loop: bound the work a hostile file can ask.
    ensure!(
        u_values.len().saturating_mul(trim_uv.len()) <= 20_000_000,
        "cylinder trim strip budget exceeded"
    );
    let sign = if orient { handed } else { -handed };
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    let mut covered = 0.;
    for w in u_values.windows(2) {
        let piece = clip_u(&clip_u(trim_uv, w[0], true), w[1], false);
        if piece.len() < 3 {
            continue;
        }
        let pts: Vec<[f64; 2]> = piece.iter().map(|p| [p[0] * radius, p[1]]).collect();
        let mut ts = Vec::<u32>::new();
        earcut::Earcut::new().earcut(pts.iter().copied(), &[], &mut ts);
        let base = u32::try_from(vertices.len()).context("cylinder vertex count overflow")?;
        for p in &piece {
            vertices.push(eval(p[0], p[1]));
            let (s, c) = p[0].sin_cos();
            normals.push([
                sign * (c * x_vec[0] + s * y_vec[0]),
                sign * (c * x_vec[1] + s * y_vec[1]),
                sign * (c * x_vec[2] + s * y_vec[2]),
            ]);
        }
        for t in ts.chunks_exact(3) {
            ensure!(
                t.iter().all(|&i| (i as usize) < pts.len()),
                "triangle bounds"
            );
            let a = cross(pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]);
            if a.abs() <= 1e-12 {
                continue;
            }
            covered += a.abs() / 2.;
            let t = if (a > 0.) == orient {
                [t[0], t[1], t[2]]
            } else {
                [t[0], t[2], t[1]]
            };
            triangles.push([base + t[0], base + t[1], base + t[2]]);
        }
        ensure!(
            triangles.len() <= 4_000_000,
            "cylinder triangle count overflow"
        );
    }
    let scaled: Vec<[f64; 2]> = trim_uv.iter().map(|p| [p[0] * radius, p[1]]).collect();
    let expected = area(&scaled).abs();
    ensure!(
        !triangles.is_empty() && (covered - expected).abs() <= 1e-6 * expected.max(1e-6),
        "self-intersecting cylinder trim"
    );
    Ok((vertices, normals, triangles))
}

/// A cylinder face's mesh from several trim rings, strip by strip across U. The steps
/// fall on every ring point (`tessellation_axis` takes them), so each ring edge crosses
/// a strip whole or not at all, and the strip is covered between its crossings taken
/// in pairs by height (even-odd): a hole and separate regions alike.
///
/// Even-odd fills the part two crossing rings share, so rings that cross are first
/// found ([`crossing_trim_rings`]): those enclosed together by a ring none of them
/// crosses (cutouts that overlap, #2248) are drawn as their union; any other crossing
/// (a cutout across the outer boundary, pieces that overlap) is refused.
fn band_mesh(
    rings: &[Vec<[f64; 2]>],
    u_values: &[f64],
    orient: bool,
    handed: f64,
    eval: impl Fn(f64, f64) -> [f64; 3],
    [x_vec, y_vec]: [[f64; 3]; 2],
) -> Result<CylinderStrips> {
    let edges: usize = rings.iter().map(Vec::len).sum();
    // Each strip reads every edge: bound the work a hostile file can ask.
    ensure!(
        u_values.len().saturating_mul(edges) <= 20_000_000,
        "cylinder trim strip budget exceeded"
    );
    let groups = crossing_trim_rings(rings, u_values)?;
    let sign = if orient { handed } else { -handed };
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut triangles = Vec::new();
    for w in u_values.windows(2) {
        let (w0, w1) = (w[0], w[1]);
        let by_ring = strip_crossings(rings, w0, w1);
        let mut crossings: Vec<[f64; 2]> = Vec::new();
        for (ring, found) in by_ring.iter().enumerate() {
            if !groups.iter().any(|group| group.contains(&ring)) {
                crossings.extend_from_slice(found);
            }
        }
        for group in &groups {
            let mut spans = Vec::new();
            for &ring in group {
                spans.extend(ring_spans(&by_ring[ring])?);
            }
            for [below, above] in union_of_spans(spans)? {
                crossings.extend([below, above]);
            }
        }
        ensure!(
            crossings.len().is_multiple_of(2),
            "cylinder trim rings cross a strip an odd number of times"
        );
        crossings.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
        for pair in crossings.chunks_exact(2) {
            let (below, above) = (pair[0], pair[1]);
            if (above[0] - below[0]).abs() <= STRIP_TOL && (above[1] - below[1]).abs() <= STRIP_TOL
            {
                continue;
            }
            let base = u32::try_from(vertices.len()).context("cylinder vertex count overflow")?;
            for [u, v] in [
                [w0, below[0]],
                [w1, below[1]],
                [w1, above[1]],
                [w0, above[0]],
            ] {
                vertices.push(eval(u, v));
                let (s, c) = u.sin_cos();
                normals.push(std::array::from_fn(|k| {
                    sign * (c * x_vec[k] + s * y_vec[k])
                }));
            }
            // The corners run counterclockwise in (u, v), as `strip_mesh` keeps them
            // where the face faces that way.
            let quad = if orient {
                [[0, 1, 2], [0, 2, 3]]
            } else {
                [[0, 2, 1], [0, 3, 2]]
            };
            for t in quad {
                triangles.push([base + t[0], base + t[1], base + t[2]]);
            }
        }
        ensure!(
            triangles.len() <= 4_000_000,
            "cylinder triangle count overflow"
        );
    }
    ensure!(!triangles.is_empty(), "empty cylinder trim");
    Ok((vertices, normals, triangles))
}

/// The height tolerance of [`band_mesh`]'s strips.
const STRIP_TOL: f64 = 1e-9;

/// Where each ring's edges cross the strip from `w0` to `w1`, as heights at its two
/// sides, by ring.
fn strip_crossings(rings: &[Vec<[f64; 2]>], w0: f64, w1: f64) -> Vec<Vec<[f64; 2]>> {
    let mid = w0 + (w1 - w0) / 2.;
    rings
        .iter()
        .map(|ring| {
            let mut found = Vec::new();
            for (a, b) in ring
                .iter()
                .zip(ring.iter().cycle().skip(1))
                .take(ring.len())
            {
                let (lo, hi) = if a[0] <= b[0] { (*a, *b) } else { (*b, *a) };
                // Endpoint tolerance checks that the edge spans the strip.
                // The midpoint keeps nearby edges outside a narrow strip from
                // contributing a crossing through that tolerance. Use a half-open
                // interval so a ring vertex merged into a nearby knot still counts
                // once when it falls exactly at the midpoint (#2357).
                if lo[0] > w0 + STRIP_TOL || hi[0] < w1 - STRIP_TOL || lo[0] > mid || hi[0] <= mid {
                    continue;
                }
                // A strip edge can fall up to the grid's 1e-12 join outside the ring edge,
                // which on an edge that narrow in U is a large share of its height: the
                // crossing is kept on the edge.
                let at = |u: f64| {
                    lo[1] + (hi[1] - lo[1]) * ((u - lo[0]) / (hi[0] - lo[0])).clamp(0., 1.)
                };
                found.push([at(w0), at(w1)]);
            }
            found
        })
        .collect()
}

/// The spans of one strip a single ring covers: its crossings taken in pairs by
/// height, each as `[below, above]`.
fn ring_spans(crossings: &[[f64; 2]]) -> Result<Vec<[[f64; 2]; 2]>> {
    ensure!(
        crossings.len().is_multiple_of(2),
        "cylinder trim ring crosses a strip an odd number of times"
    );
    let mut sorted = crossings.to_vec();
    sorted.sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
    Ok(sorted.chunks_exact(2).map(|p| [p[0], p[1]]).collect())
}

/// The rings of a cylinder face that cross, in groups each to be drawn as its union;
/// an error where a crossing has no such reading. Two rings cross where they share
/// area and neither lies inside the other, read strip by strip at both sides of each
/// strip, where the spans are exact: a ring that lies inside another in one strip and
/// beside it in the next crosses it, though no single strip shows it. A group is drawn
/// as its union only where one ring that crosses none of it encloses every ring of it
/// (cutouts of one boundary, or pieces in one cutout): of rings that cross with
/// nothing round them, which is an outer boundary and which a cutout is not known.
fn crossing_trim_rings(rings: &[Vec<[f64; 2]>], u_values: &[f64]) -> Result<Vec<Vec<usize>>> {
    // `flags[i * n + j]`: a span of ring `i` shares height with one of ring `j`
    // (`SHARES`), or lies inside none of ring `j`'s (`OUTSIDE`).
    const SHARES: u8 = 1;
    const OUTSIDE: u8 = 2;
    let n = rings.len();
    if n < 2 {
        return Ok(Vec::new());
    }
    ensure!(
        n <= CYLINDER_TRIM_LOOP_LIMIT,
        "cylinder trim loop count exceeded"
    );
    let mut flags = vec![0u8; n * n];
    // Every ring and pair visited counts, a pair as many steps as it compares spans
    // (at least one), so the strips' work stays within the budget `band_mesh` holds.
    let mut work = 0usize;
    for w in u_values.windows(2) {
        let by_ring = strip_crossings(rings, w[0], w[1]);
        let spans = by_ring
            .iter()
            .map(|c| ring_spans(c))
            .collect::<Result<Vec<_>>>()?;
        for side in 0..2 {
            for i in 0..n {
                work += 1;
                ensure!(work <= 20_000_000, "cylinder trim strip budget exceeded");
                if spans[i].is_empty() {
                    continue;
                }
                for j in 0..n {
                    if i == j {
                        continue;
                    }
                    work += spans[i].len() * spans[j].len().max(1);
                    ensure!(work <= 20_000_000, "cylinder trim strip budget exceeded");
                    for a in &spans[i] {
                        let (a0, a1) = (a[0][side], a[1][side]);
                        let mut inside = false;
                        for b in &spans[j] {
                            let (b0, b1) = (b[0][side], b[1][side]);
                            if a1.min(b1) - a0.max(b0) > STRIP_TOL {
                                flags[i * n + j] |= SHARES;
                            }
                            inside |= b0 <= a0 + STRIP_TOL && a1 <= b1 + STRIP_TOL;
                        }
                        if !inside {
                            flags[i * n + j] |= OUTSIDE;
                        }
                    }
                }
            }
        }
    }
    let crosses = |i: usize, j: usize| {
        flags[i * n + j] & SHARES != 0
            && flags[i * n + j] & OUTSIDE != 0
            && flags[j * n + i] & OUTSIDE != 0
    };
    let encloses = |outer: usize, ring: usize| flags[ring * n + outer] & OUTSIDE == 0;
    // Rings joined by crossings, smallest index as each group's root.
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for i in 0..n {
        for j in i + 1..n {
            if crosses(i, j) {
                let (a, b) = (find(&mut root, i), find(&mut root, j));
                root[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n {
        let r = find(&mut root, i);
        groups.entry(r).or_default().push(i);
    }
    let groups: Vec<Vec<usize>> = groups.into_values().filter(|g| g.len() > 1).collect();
    for group in &groups {
        ensure!(
            (0..n)
                .any(|outer| !group.contains(&outer)
                    && group.iter().all(|&ring| encloses(outer, ring))),
            "cylinder trim rings cross"
        );
    }
    Ok(groups)
}

/// The union of spans of one strip, `[below, above]` each, as disjoint spans; an error
/// where two of them change order inside the strip, which a span of the strip cannot
/// draw.
fn union_of_spans(mut spans: Vec<[[f64; 2]; 2]>) -> Result<Vec<[[f64; 2]; 2]>> {
    // Whether `a` is at or below `b` on both sides of the strip; an error where it is
    // on one side only.
    let at_or_below = |a: [f64; 2], b: [f64; 2]| -> Result<bool> {
        let sides = [a[0] <= b[0] + STRIP_TOL, a[1] <= b[1] + STRIP_TOL];
        ensure!(
            sides[0] == sides[1],
            "cylinder trim rings cross inside a strip"
        );
        Ok(sides[0])
    };
    spans.sort_by(|a, b| (a[0][0] + a[0][1]).total_cmp(&(b[0][0] + b[0][1])));
    let mut out: Vec<[[f64; 2]; 2]> = Vec::new();
    for span in spans {
        if let Some(last) = out.last_mut() {
            ensure!(
                at_or_below(last[0], span[0])?,
                "cylinder trim rings cross inside a strip"
            );
            if at_or_below(span[0], last[1])? {
                if !at_or_below(span[1], last[1])? {
                    last[1] = span[1];
                }
                continue;
            }
        }
        out.push(span);
    }
    Ok(out)
}

/// The part of `ring` on one side of `u = at`: `u >= at` where `lower`, else
/// `u <= at` (Sutherland–Hodgman against one line).
fn clip_u(ring: &[[f64; 2]], at: f64, lower: bool) -> Vec<[f64; 2]> {
    let keep = |p: [f64; 2]| if lower { p[0] >= at } else { p[0] <= at };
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
            let t = (at - a[0]) / (b[0] - a[0]);
            out.push([at, a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Primitive {
    pub source_owner_id: Option<u64>,
    pub object_index: usize,
    pub face_tag: i64,
    pub render_style_id: i64,
    pub material_id: Option<i64>,
    pub vertices: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Whether a branch flagged not visible lies on the way to it. Only a
    /// decode that includes hidden branches ([`graphics_including_hidden`])
    /// holds any (RE-318).
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Whether a filter that rejects the context lies on the way to it. Only
    /// a decode that includes filtered branches ([`graphics_including_filtered`])
    /// holds any (RE-318).
    #[serde(default, skip_serializing_if = "is_false")]
    pub filtered: bool,
    /// The regions the face is split into, where one of them has a render style of its own
    /// ([`face_parts`]): together they cover it, and [`parts`] gives them in its place. The
    /// primitive itself is the whole face, which shares its corners with the faces beside it
    /// where a region's may lie along their edges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<Primitive>,
}
/// The parts that `primitives` are coloured by: the regions of a face that is split into some,
/// in its place, and every other face itself.
pub fn parts(primitives: &[Primitive]) -> impl Iterator<Item = &Primitive> {
    primitives
        .iter()
        .flat_map(|primitive| match primitive.regions.as_slice() {
            [] => std::slice::from_ref(primitive),
            regions => regions,
        })
}
fn is_false(value: &bool) -> bool {
    !*value
}
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct GraphicsMeshes {
    /// A successfully decoded face used a null ruled-profile pointer's point.
    /// Body admission still requires the owning element's measured category.
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_collapsed_ruled_profile: bool,
    /// A face read is drawn by a `GNurbSpline` (RE-311). A body with one is drawn
    /// only where its mesh closes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub has_spline_profile: bool,
    pub primitives: Vec<Primitive>,
    pub diagnostics: Vec<String>,
    pub unbounded_faces: usize,
    /// Boundary-empty cutout records recognized by an observed saved profile.
    /// Their source records remain in the native graph; no surface is invented.
    #[serde(default)]
    pub empty_trim_faces: usize,
    pub rejected_filters: usize,
    #[serde(default)]
    pub excluded_visibility_branches: usize,
    #[serde(default)]
    pub excluded_non_surface_branches: usize,
    /// How many of those are rendered content
    /// ([`crate::native_graphics_traversal::GraphicsSelection::excluded_rendered_assets`]).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub excluded_rendered_assets: usize,
    #[serde(default)]
    pub profile_observations: Vec<String>,
    /// What placed the primitives, in their order: the first instance on the way to a carrier,
    /// and how many primitives there are up to that carrier's last (RE-642).
    #[serde(skip)]
    pub placed: Vec<(Option<Placed>, usize)>,
}
fn is_zero(count: &usize) -> bool {
    *count == 0
}
/// Decode selected saved graphics. Positions and normals are in the owning
/// document frame; length units remain Revit internal feet.
///
/// This and the other entry points but [`graphics_pre2023`] refuse an
/// `InstanceInfo` with no `m_GRepId`, as they did before RE-342 (#1436 let
/// every route read it as the default representation; RE-342 section 9.8
/// narrowed that to [`graphics_pre2023`]). This is research API, outside the
/// semver promise.
pub fn graphics(g: &ObjectGraph) -> GraphicsMeshes {
    graphics_with_resolver(g, &|_| None)
}
pub fn graphics_with_resolver<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
) -> GraphicsMeshes {
    graphics_with_resolver_at_detail(g, resolver, 3)
}
/// Decode the explicit saved3D detail representation (native levels1,2,3).
pub fn graphics_with_resolver_at_detail<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
    detail_level: i64,
) -> GraphicsMeshes {
    graphics_impl(g, resolver, detail_level, false, false, false, false)
}
/// [`graphics_with_resolver_at_detail`] for the graphics of a file of Revit
/// 2015 to 2022: a set `m_bHasScale` on an `InstanceInfo` of the older schema
/// with a rotation matrix is walked through, and so is an `InstanceInfo` with
/// no `m_GRepId` (exactly `m_Trf`, `m_symbolId` and `m_cda`), which is the
/// default representation there (`native_graphics_traversal`, RE-342). Every
/// other reader of this module refuses both, and so does this one on any other release's
/// graphics, which the caller decides by the file's release. A research
/// route: `include_hidden` and `include_filtered` are as in
/// [`graphics_including_hidden`] and [`graphics_including_filtered`].
pub fn graphics_pre2023<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
    detail_level: i64,
    include_hidden: bool,
    include_filtered: bool,
) -> GraphicsMeshes {
    graphics_impl(
        g,
        resolver,
        detail_level,
        include_hidden,
        include_filtered,
        false,
        true,
    )
}
/// [`graphics_with_resolver_at_detail`], also decoding the branches whose
/// visibility flags hide them; each [`Primitive`] one lies on the way to is
/// marked [`Primitive::hidden`] (RE-318).
pub fn graphics_including_hidden<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
    detail_level: i64,
) -> GraphicsMeshes {
    graphics_impl(g, resolver, detail_level, true, false, false, false)
}
/// [`graphics_including_hidden`], also decoding the children of a filter
/// whose conditions reject the context or are not read; each [`Primitive`]
/// one lies on the way to is marked [`Primitive::filtered`] (RE-318).
pub fn graphics_including_filtered<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
    detail_level: i64,
) -> GraphicsMeshes {
    graphics_impl(g, resolver, detail_level, true, true, false, false)
}
/// The decoder behind every `graphics*` entry point. `include_filtered`
/// implies `include_hidden`, as on each route; `rendered_assets` is as in
/// [`crate::native_graphics_traversal::select_graphics_impl`].
pub(crate) fn graphics_impl<'a>(
    g: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
    detail_level: i64,
    include_hidden: bool,
    include_filtered: bool,
    rendered_assets: bool,
    pre2023: bool,
) -> GraphicsMeshes {
    let selection = crate::native_graphics_traversal::select_graphics_impl(
        g,
        resolver,
        detail_level,
        include_hidden || include_filtered,
        include_filtered,
        rendered_assets,
        pre2023,
    );
    let mut out = GraphicsMeshes {
        diagnostics: selection
            .diagnostics
            .iter()
            .map(|d| format!("object {}: {}", d.object_index, d.message))
            .collect(),
        rejected_filters: selection.rejected_filters,
        excluded_visibility_branches: selection.excluded_visibility_branches,
        excluded_non_surface_branches: selection.excluded_non_surface_branches,
        excluded_rendered_assets: selection.excluded_rendered_assets,
        profile_observations: selection.profile_observations,
        ..Default::default()
    };
    let mut pointer_indices = BTreeMap::new();
    // Each owner graph's empty-trim evidence, from one walk of it: the walk
    // for each unbounded face cost faces × objects (#1833).
    let mut empty_trims = BTreeMap::new();
    let recover_hermite = hermite_recovery_enabled();
    let recover_planar_corner = recovery::planar_corner_enabled();
    // Evidence from one resolved owner cannot qualify another owner's Hermite faces.
    let mut hermite_perimeters = BTreeMap::<Option<u64>, bool>::new();
    for selected in selection.selected {
        let g = match selected.source_owner_id {
            None => g,
            Some(id) => match resolver(id) {
                Some(graph) => graph,
                None => {
                    out.diagnostics
                        .push(format!("resolved graphics owner {id} disappeared"));
                    continue;
                }
            },
        };
        let index = pointer_indices
            .entry(selected.source_owner_id)
            .or_insert_with(|| PointerIndex::new(g));
        let oi = selected.object_index;
        let obj = &g.objects[oi];
        let mut decoded = Vec::new();
        let mut hermite_perimeter = None;
        let result = (|| -> Result<()> {
            if obj.class_name == "Geometry" {
                let primitive = |m: FaceMesh| {
                    let normals = if m.normals.len() == m.vertices.len() {
                        m.normals
                    } else {
                        vec![m.normal; m.vertices.len()]
                    };
                    Primitive {
                        source_owner_id: selected.source_owner_id,
                        object_index: oi,
                        face_tag: m.face_tag,
                        render_style_id: m.render_style_id,
                        material_id: None,
                        vertices: m.vertices,
                        normals,
                        triangles: m.triangles,
                        hidden: selected.hidden,
                        filtered: selected.filtered,
                        regions: Vec::new(),
                    }
                };
                let prior_unbounded = out.unbounded_faces;
                let prior_empty_trim = out.empty_trim_faces;
                for ptr in obj.fields["m_pFaces"]
                    .as_array()
                    .context("geometry faces")?
                {
                    let fi = index.resolve(oi, ptr)?.context("null geometry face")?;
                    let mesh = face_with_regions(
                        g,
                        index,
                        fi,
                        recover_hermite.then_some(&mut hermite_perimeter),
                    );
                    if recover_planar_corner
                        && mesh
                            .as_ref()
                            .is_err_and(|error| error.to_string() == "disconnected UV boundary")
                    {
                        if let Ok(meshes) = planar_corner::repair(g, index, oi) {
                            out.unbounded_faces = prior_unbounded;
                            out.empty_trim_faces = prior_empty_trim;
                            decoded = meshes.into_iter().map(primitive).collect();
                            break;
                        }
                    }
                    match mesh? {
                        Some((whole, regions)) => {
                            let face = &g.objects[fi];
                            if let Some(si) = index.resolve(fi, &face.fields["m_pSurf"])? {
                                let surface = &g.objects[si];
                                if surface.class_name == "RuledSurf"
                                    && ["m_pProfileCurve1", "m_pProfileCurve2"].iter().any(|name| {
                                        surface.fields[*name]["pointer_token"].as_u64() == Some(0)
                                    })
                                {
                                    out.has_collapsed_ruled_profile = true;
                                }
                                out.has_spline_profile |= has_spline_profile(g, index, si);
                            }
                            let mut whole = primitive(whole);
                            whole.regions = regions.into_iter().map(primitive).collect();
                            decoded.push(whole);
                        }
                        None => {
                            let empty_trim = empty_trims
                                .entry(selected.source_owner_id)
                                .or_insert_with(|| {
                                    crate::native_empty_faces::EmptyTrimIndex::new(g)
                                });
                            if empty_trim.is_observed_empty_trim_face(g, fi) {
                                out.empty_trim_faces += 1;
                            } else {
                                out.unbounded_faces += 1;
                            }
                        }
                    }
                }
            } else if obj.class_name == "GPolyMesh" {
                let ti = index
                    .resolve(oi, &obj.fields["m_pFacetedTopology"])?
                    .context("faceted topology")?;
                let topology = &g.objects[ti];
                // The schema has some fifty numbered classes of topology. All that were met hold
                // the points, the facets and the normals under the same names, and what some add
                // (which edges to draw, texture coordinates) isn't read (RE-342, RE-629). A mesh
                // that binds one normal to each facet (2) is read whatever its class, but only
                // where every one of them follows the winding: a mesh misread can't pass that.
                // One with a normal for each point (0), which is how a ground from before
                // toposolids is saved, is read where they turn no facet over (RE-643).
                let topology_class = topology.class_name.as_str();
                let f = &topology.fields;
                let vertices = f["m_pointsArr"]
                    .as_array()
                    .context("mesh points")?
                    .iter()
                    .map(point::<3>)
                    .collect::<Result<Vec<_>>>()?;
                let normals = f["m_normalsArr"]
                    .as_array()
                    .context("mesh normals")?
                    .iter()
                    .map(point::<3>)
                    .collect::<Result<Vec<_>>>()?;
                let binding = f["m_normalsFlag"].as_u64();
                let one_a_facet = binding == Some(2);
                ensure!(
                    one_a_facet || (topology_class == "FacetedTopology0" && binding == Some(0)),
                    "unsupported normal binding {} of {topology_class}",
                    binding.map_or_else(|| "unread".to_string(), |flag| flag.to_string())
                );
                let triangles = f["m_facetsArr"]
                    .as_array()
                    .context("mesh facets")?
                    .iter()
                    .map(|v| -> Result<[u32; 3]> {
                        let a = v.as_array().context("facet array")?;
                        ensure!(a.len() == 3, "nontriangle facet");
                        let mut t = [0; 3];
                        for i in 0..3 {
                            t[i] = u32::try_from(a[i].as_u64().context("facet index")?)?;
                            ensure!((t[i] as usize) < vertices.len(), "facet index bounds")
                        }
                        Ok(t)
                    })
                    .collect::<Result<Vec<_>>>()?;
                let one_a_point =
                    !one_a_facet && !normals.is_empty() && normals.len() == vertices.len();
                if one_a_facet {
                    ensure!(
                        normals_follow_winding(&vertices, &triangles, &normals),
                        "stored normals of {topology_class} do not follow the winding"
                    );
                } else if one_a_point {
                    ensure!(
                        point_normals_follow_winding(&vertices, &triangles, &normals),
                        "stored normals do not follow the winding"
                    );
                } else {
                    ensure!(
                        normals.is_empty() || normals.len() == triangles.len(),
                        "unsupported normal cardinality"
                    );
                }
                if selected.rendered_asset_mesh && topology_class == "FacetedTopology8" {
                    // Binding 2 stores normals per facet, whereas Primitive
                    // normals are per vertex. Their validated winding already
                    // encodes face direction. Keep the authored indexed facets.
                    decoded.push(Primitive {
                        source_owner_id: selected.source_owner_id,
                        object_index: oi,
                        face_tag: obj.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
                        render_style_id: crate::native_metadata::identifier(
                            &obj.fields["m_interiorGStyleID"],
                        )
                        .context("rendered mesh style")?,
                        material_id: Some(
                            crate::native_metadata::identifier(&obj.fields["m_materialID"])
                                .context("rendered mesh material")?,
                        )
                        .filter(|value| *value >= 0),
                        vertices,
                        normals: Vec::new(),
                        triangles,
                        hidden: selected.hidden,
                        filtered: selected.filtered,
                        regions: Vec::new(),
                    });
                    return transform(&mut decoded[0], selected.world_transform);
                }
                let (vertices, normals, triangles) = if one_a_point {
                    (vertices, normals, triangles)
                } else {
                    let facet_normals = !normals.is_empty();
                    let mut expanded_vertices = Vec::new();
                    let mut expanded_normals = Vec::new();
                    let mut expanded_triangles = Vec::new();
                    for (i, t) in triangles.iter().enumerate() {
                        let base = expanded_vertices.len() as u32;
                        let normal = if facet_normals {
                            normals[i]
                        } else {
                            let a = vertices[t[0] as usize];
                            let b = vertices[t[1] as usize];
                            let c = vertices[t[2] as usize];
                            let u: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
                            let v: [f64; 3] = std::array::from_fn(|k| c[k] - a[k]);
                            [
                                u[1] * v[2] - u[2] * v[1],
                                u[2] * v[0] - u[0] * v[2],
                                u[0] * v[1] - u[1] * v[0],
                            ]
                        };
                        for idx in t {
                            expanded_vertices.push(vertices[*idx as usize]);
                            expanded_normals.push(normal);
                        }
                        expanded_triangles.push([base, base + 1, base + 2]);
                    }
                    (expanded_vertices, expanded_normals, expanded_triangles)
                };
                decoded.push(Primitive {
                    source_owner_id: selected.source_owner_id,
                    object_index: oi,
                    face_tag: obj.fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
                    render_style_id: crate::native_metadata::identifier(
                        &obj.fields["m_interiorGStyleID"],
                    )
                    .context("polymesh style")?,
                    material_id: Some(
                        crate::native_metadata::identifier(&obj.fields["m_materialID"])
                            .context("polymesh material")?,
                    )
                    .filter(|v| *v >= 0),
                    vertices,
                    normals,
                    triangles,
                    hidden: selected.hidden,
                    filtered: selected.filtered,
                    regions: Vec::new(),
                })
            }
            for mesh in &mut decoded {
                transform(mesh, selected.world_transform)?
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                if let Some(repaired) = hermite_perimeter {
                    *hermite_perimeters
                        .entry(selected.source_owner_id)
                        .or_default() |= repaired;
                }
                out.primitives.extend(decoded);
                out.placed.push((selected.placed, out.primitives.len()));
            }
            Err(e) => out.diagnostics.push(format!("object {oi}: {e:#}")),
        }
    }
    if hermite_perimeters.values().any(|repaired| !repaired) {
        out.diagnostics
            .push("Hermite surface outside the coordinated repair scope".into());
    }
    out
}
fn transform(p: &mut Primitive, m: [[f64; 4]; 4]) -> Result<()> {
    let a = [m[0][0], m[1][0], m[2][0]];
    let b = [m[0][1], m[1][1], m[2][1]];
    let c = [m[0][2], m[1][2], m[2][2]];
    let cp = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let bc = cp(b, c);
    let ca = cp(c, a);
    let ab = cp(a, b);
    let det = (0..3).map(|i| a[i] * bc[i]).sum::<f64>();
    ensure!(
        det.is_finite() && det.abs() > 1e-12,
        "singular graphics transform"
    );
    for v in &mut p.vertices {
        let old = *v;
        *v = std::array::from_fn(|i| m[i][3] + (0..3).map(|j| m[i][j] * old[j]).sum::<f64>());
        ensure!(
            v.iter().all(|x| x.is_finite()),
            "nonfinite transformed vertex"
        )
    }
    for n in &mut p.normals {
        let old = *n;
        *n = std::array::from_fn(|i| (bc[i] * old[0] + ca[i] * old[1] + ab[i] * old[2]) / det);
        let len = n.iter().map(|v| v * v).sum::<f64>().sqrt();
        ensure!(len > 1e-12 && len.is_finite(), "invalid transformed normal");
        for v in n {
            *v /= len
        }
    }
    if det < 0. {
        for t in &mut p.triangles {
            t.swap(1, 2)
        }
    }
    p.regions
        .iter_mut()
        .try_for_each(|region| transform(region, m))
}

#[cfg(test)]
mod tests {
    use super::{
        COORDINATED_LIMIT, EDGE_SAGITTA, EdgeLimits, Keep, PLANAR_FACE_POINT_BUDGET,
        PLANAR_WORK_BUDGET, RING_TOUCHING, StepLength, area, band_mesh, cross, distance_to_chord,
        isoparametric_axis, joined_ring, joined_ring_keeping, normals_follow_winding,
        planar_points_with, refine_crossing_edge, refine_crossing_edge_within, regions_tile,
        regions_tile_within, retain_boundary_points_within, ring_points_with, split_pinched_rings,
        within_envelope,
    };
    use anyhow::Result;
    use std::collections::{BTreeMap, BTreeSet};
    use std::f64::consts::{FRAC_PI_2, PI};

    const TOLERANCE: f64 = 1e-7;

    // The ring split on a fresh face's work, the real budget.
    fn split(loops: &[Vec<[f64; 2]>]) -> Option<Vec<Vec<[f64; 2]>>> {
        let mut work = 0;
        split_pinched_rings(loops, &mut work, PLANAR_WORK_BUDGET).unwrap()
    }

    // One facet whose winding normal is +z.
    fn follows(normal: [f64; 3]) -> bool {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        normals_follow_winding(&points, &[[0, 1, 2]], &[normal])
    }

    fn tilted(degrees: f64) -> [f64; 3] {
        let radians = degrees.to_radians();
        [radians.sin(), 0., radians.cos()]
    }

    #[test]
    fn a_stored_normal_opposite_to_the_winding_is_refused() {
        assert!(!follows([0., 0., -1.]));
    }

    #[test]
    fn a_stored_normal_tilted_past_the_tolerance_is_refused() {
        assert!(!follows(tilted(0.2)));
        assert!(!follows(tilted(-0.2)));
    }

    #[test]
    fn a_stored_normal_inside_the_tolerance_is_kept_whatever_its_length() {
        assert!(follows([0., 0., 1.]));
        assert!(follows([0., 0., 2.]));
        assert!(follows(tilted(0.05)));
    }

    // Its direction is the winding's exactly: only the length guard refuses it.
    #[test]
    fn a_stored_normal_too_short_to_have_a_direction_is_refused() {
        assert!(!follows([0., 0., 1e-10]));
        assert!(follows([0., 0., 1e-8]));
    }

    #[test]
    fn a_stored_normal_of_no_length_or_not_a_number_is_refused() {
        assert!(!follows([0., 0., 0.]));
        assert!(!follows([f64::NAN, 0., 1.]));
        assert!(!follows([f64::INFINITY, 0., 1.]));
    }

    #[test]
    fn a_facet_with_collinear_corners_has_no_winding_to_follow() {
        let points = [[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]];
        assert!(!normals_follow_winding(
            &points,
            &[[0, 1, 2]],
            &[[0., 0., 1.]]
        ));
    }

    #[test]
    fn a_facet_with_a_corner_out_of_range_is_refused() {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        assert!(!normals_follow_winding(
            &points,
            &[[0, 1, 3]],
            &[[0., 0., 1.]]
        ));
    }

    #[test]
    fn fewer_normals_than_facets_are_refused() {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        assert!(!normals_follow_winding(&points, &[[0, 1, 2]], &[]));
    }

    #[test]
    fn more_normals_than_facets_are_refused() {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        assert!(!normals_follow_winding(
            &points,
            &[[0, 1, 2]],
            &[[0., 0., 1.], [0., 0., 1.]]
        ));
    }

    #[test]
    fn a_mesh_of_no_facets_follows_nothing() {
        assert!(!normals_follow_winding(&[], &[], &[]));
        assert!(!normals_follow_winding(&[[0., 0., 0.]], &[], &[]));
    }

    #[test]
    fn a_corner_that_is_not_finite_is_refused() {
        for bad in [f64::NAN, f64::INFINITY] {
            let points = [[0., 0., 0.], [1., 0., 0.], [0., bad, 0.]];
            assert!(!normals_follow_winding(
                &points,
                &[[0, 1, 2]],
                &[[0., 0., 1.]]
            ));
        }
    }

    #[test]
    fn a_facet_that_repeats_a_corner_has_no_winding_to_follow() {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
        for facet in [[0, 0, 1], [0, 1, 1], [2, 1, 2]] {
            assert!(!normals_follow_winding(&points, &[facet], &[[0., 0., 1.]]));
        }
    }

    // The winding normal of a facet with legs of `side` feet is `side * side`
    // long; below 1e-12 it is no direction at all.
    #[test]
    fn a_facet_too_small_to_have_a_winding_direction_is_refused() {
        let facet = |side: f64| {
            let points = [[0., 0., 0.], [side, 0., 0.], [0., side, 0.]];
            normals_follow_winding(&points, &[[0, 1, 2]], &[[0., 0., 1.]])
        };
        assert!(!facet(1e-7));
        assert!(facet(1e-5));
    }

    #[test]
    fn the_tolerance_is_a_tenth_of_a_degree() {
        assert!(follows(tilted(0.099)));
        assert!(!follows(tilted(0.101)));
    }

    #[test]
    fn one_bad_facet_among_good_ones_refuses_the_mesh() {
        let points = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [1., 1., 0.]];
        let facets = [[0, 1, 2], [1, 3, 2]];
        assert!(normals_follow_winding(
            &points,
            &facets,
            &[[0., 0., 1.], [0., 0., 1.]]
        ));
        assert!(!normals_follow_winding(
            &points,
            &facets,
            &[[0., 0., 1.], [0., 0., -1.]]
        ));
    }

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn l_shape() -> Vec<[f64; 2]> {
        vec![[0., 0.], [2., 0.], [2., 1.], [1., 1.], [1., 2.], [0., 2.]]
    }

    fn tile(parent: &[[f64; 2]], regions: &[Vec<[f64; 2]>]) -> bool {
        let rings: Vec<&[[f64; 2]]> = regions.iter().map(Vec::as_slice).collect();
        regions_tile(parent, &rings, TOLERANCE, &mut 0)
    }

    // How the work of a face's regions can go wrong: counted for each call and not for the
    // face, so that a second call on its counter is let through; not counted for a
    // region at all; or a refusal for the budget that cannot be told from a ring that does
    // not tile (the caller says which by whether the counter is past the budget).
    #[test]
    fn the_vertex_tests_of_a_faces_regions_are_charged_to_the_faces_work() {
        let parent = rect(0., 0., 2., 1.);
        let regions = [rect(0., 0., 1., 1.), rect(1., 0., 2., 1.)];
        let rings: Vec<&[[f64; 2]]> = regions.iter().map(Vec::as_slice).collect();
        // Each region's 4 vertices against the parent's 4: 16 a region, 32 in all.
        let mut work = 0;
        assert!(regions_tile_within(
            &parent, &rings, TOLERANCE, &mut work, 32
        ));
        assert_eq!(work, 32);
        let mut work = 0;
        assert!(!regions_tile_within(
            &parent, &rings, TOLERANCE, &mut work, 31
        ));
        assert!(work > 31);
        let mut work = 0;
        assert!(regions_tile_within(
            &parent, &rings, TOLERANCE, &mut work, 40
        ));
        assert!(!regions_tile_within(
            &parent, &rings, TOLERANCE, &mut work, 40
        ));
        assert!(work > 40);
        // Regions that do not tile leave the counter within the budget.
        let left = rect(0., 0., 1., 1.);
        let twice = [left.as_slice(), left.as_slice()];
        let mut work = 0;
        assert!(!regions_tile_within(
            &parent, &twice, TOLERANCE, &mut work, 100
        ));
        assert!(work <= 100);
        // At the real budget the face tiles, as it does through `tile`.
        assert!(tile(&parent, &regions));
    }

    // A region listed twice and the other half missing: the areas add up to the
    // parent's and both lie inside its bounding box, so only the overlap says no.
    #[test]
    fn a_region_listed_twice_with_the_other_half_missing_does_not_tile() {
        let left = rect(0., 0., 1., 1.);
        assert!(!tile(&rect(0., 0., 2., 1.), &[left.clone(), left]));
    }

    // 1.2 + 0.8 is the parent's area of 2, but [1.0, 1.2] is covered twice and
    // [1.8, 2.0] not at all.
    #[test]
    fn overlapping_regions_that_leave_a_gap_of_the_same_area_do_not_tile() {
        let parent = rect(0., 0., 2., 1.);
        assert!(!tile(
            &parent,
            &[rect(0., 0., 1.2, 1.), rect(1., 0., 1.8, 1.)]
        ));
    }

    #[test]
    fn a_gap_between_the_regions_does_not_tile() {
        let parent = rect(0., 0., 2., 1.);
        assert!(!tile(
            &parent,
            &[rect(0., 0., 1., 1.), rect(1., 0., 1.8, 1.)]
        ));
    }

    // The bottom bar (area 2) and a square in the notch (area 1) add up to the
    // L's area of 3 and lie in its bounding box, but the square is outside it.
    #[test]
    fn a_region_in_the_notch_of_an_l_shaped_parent_does_not_tile() {
        assert!(!tile(
            &l_shape(),
            &[rect(0., 0., 2., 1.), rect(1., 1., 2., 2.)]
        ));
    }

    #[test]
    fn a_region_past_the_parents_boundary_by_more_than_the_tolerance_does_not_tile() {
        let parent = rect(0., 0., 2., 1.);
        assert!(!tile(
            &parent,
            &[rect(0., 0., 1., 1.), rect(1., 0., 2.001, 1.)]
        ));
    }

    // A bow-tie's shoelace area is 0 though its triangles cover 0.5: a ring
    // that crosses itself must not tile, not even as its own region.
    #[test]
    fn a_self_crossing_parent_does_not_tile_even_with_itself_as_its_region() {
        let bow_tie = [[0., 0.], [1., 1.], [1., 0.], [0., 1.]];
        assert!(!tile(&bow_tie, &[bow_tie.to_vec()]));
    }

    #[test]
    fn a_region_over_the_boundary_within_the_tolerance_tiles() {
        let parent = rect(0., 0., 2., 1.);
        assert!(tile(
            &parent,
            &[rect(0., 0., 1., 1.), rect(1., 0., 2. + 5e-8, 1.)]
        ));
    }

    // The faces of r2025-12's windows: a parent and the two strips either side
    // of a line at v = 0.14583333333340992, edges 1e-15 apart.
    #[test]
    fn the_two_strips_of_a_window_face_tile() {
        let parent = [
            [-9.123137028441703e-16, 0.],
            [1.9166666666666732, 0.],
            [1.9166666666666732, 0.16666666666666102],
            [-9.123137028441703e-16, 0.16666666666666102],
        ];
        let strips = [
            rect(0., 0., 1.9166666666666723, 0.14583333333340992),
            rect(
                -9.123137028441703e-16,
                0.14583333333340992,
                1.9166666666666732,
                0.16666666666666102,
            ),
        ];
        assert!(tile(&parent, &strips));
    }

    #[test]
    fn the_two_arms_of_an_l_shaped_parent_tile_it() {
        assert!(tile(
            &l_shape(),
            &[rect(0., 0., 2., 1.), rect(0., 1., 1., 2.)]
        ));
    }

    // A cylinder of radius 2 about the vertical through (10, 20, 5): (u, v) is
    // the angle and the height above 5.
    fn cylinder(uv: [f64; 2]) -> Result<[f64; 3]> {
        Ok([10. + 2. * uv[0].cos(), 20. + 2. * uv[0].sin(), 5. + uv[1]])
    }
    // The same of radius 20.
    fn wide_cylinder(uv: [f64; 2]) -> Result<[f64; 3]> {
        Ok([10. + 20. * uv[0].cos(), 20. + 20. * uv[0].sin(), 5. + uv[1]])
    }
    // The slanted plane z = 5 + 0.5 (x - 10), by a point and a unit normal: it cuts the
    // cylinder along v = cos u.
    fn slanted_plane() -> ([f64; 3], [f64; 3]) {
        let length = (0.25f64 + 1.).sqrt();
        ([10., 20., 5.], [-0.5 / length, 0., 1. / length])
    }
    // The plane z = 5 + 3 (x - 10): it cuts the cylinder along v = 6 cos u, which is
    // steeper in v than in u over half of every turn, so the parameter solved for there is u.
    fn steep_plane() -> ([f64; 3], [f64; 3]) {
        let length = 10f64.sqrt();
        ([10., 20., 5.], [-3. / length, 0., 1. / length])
    }
    fn height_over(plane: ([f64; 3], [f64; 3]), p: [f64; 3]) -> f64 {
        (0..3)
            .map(|k| (p[k] - plane.0[k]) * plane.1[k])
            .sum::<f64>()
            .abs()
    }
    // The cut of the slanted plane across the cylinder from u = 0 to a quarter turn, in
    // `count` samples.
    fn cut(count: usize) -> Vec<[f64; 2]> {
        (0..count)
            .map(|i| {
                let u = FRAC_PI_2 * i as f64 / (count - 1) as f64;
                [u, u.cos()]
            })
            .collect()
    }
    // A full turn of a cut of height `scale` cos u in `count` samples, with a phase of
    // 0.37 so that no sample lands on an extremum of the cut.
    fn turn(count: usize, scale: f64) -> Vec<[f64; 2]> {
        (0..count)
            .map(|i| {
                let u = 2. * PI * (i as f64 + 0.37) / count as f64;
                [u, scale * u.cos()]
            })
            .collect()
    }
    // Every point of the true edge between two refined neighbours (v = scale cos u, taken
    // from the formula and not the solver) is within the bound of the chord that joins them.
    fn assert_chords_hold_the_edge(
        surface: fn([f64; 2]) -> Result<[f64; 3]>,
        refined: &[[f64; 2]],
        scale: f64,
    ) {
        for pair in refined.windows(2) {
            let (a, b) = (surface(pair[0]).unwrap(), surface(pair[1]).unwrap());
            for step in 0..=400 {
                let u = pair[0][0] + (pair[1][0] - pair[0][0]) * step as f64 / 400.;
                let edge = surface([u, scale * u.cos()]).unwrap();
                assert!(
                    distance_to_chord(edge, a, b) <= EDGE_SAGITTA * 1.05 + 1e-9,
                    "{pair:?} at u = {u}"
                );
            }
        }
    }

    #[test]
    fn sparse_samples_of_a_slanted_cut_gain_points_on_the_cut() {
        let plane = slanted_plane();
        let coarse = cut(2);
        let refined = refine_crossing_edge(&cylinder, plane.0, plane.1, &coarse).unwrap();
        assert!(refined.len() > 2);
        for uv in &refined {
            assert!(height_over(plane, cylinder(*uv).unwrap()) < 1e-8, "{uv:?}");
        }
        assert_chords_hold_the_edge(cylinder, &refined, 1.);
        // The samples the graph gave are kept, first and last.
        assert_eq!(refined[0], coarse[0]);
        assert_eq!(*refined.last().unwrap(), coarse[1]);
    }

    #[test]
    fn samples_already_within_the_bound_gain_nothing() {
        let plane = slanted_plane();
        let dense = cut(200);
        assert_eq!(
            refine_crossing_edge(&cylinder, plane.0, plane.1, &dense).unwrap(),
            dense
        );
        // Two samples closer than the bound hold the edge between them within it.
        let near = [[2., 2f64.cos()], [2.0001, 2.0001f64.cos()]];
        assert_eq!(
            refine_crossing_edge(&cylinder, plane.0, plane.1, &near).unwrap(),
            near.to_vec()
        );
    }

    #[test]
    fn a_turn_sampled_off_its_extrema_is_refined_where_the_edge_bulges_past_its_samples() {
        // A sample interval that holds the extremum of v has the edge past both its
        // samples, so the value solved for lies outside theirs: such an interval is the
        // rule on a closed ellipse, and a range test on that value refused every one.
        let plane = slanted_plane();
        for count in [8, 12, 24, 48] {
            let samples = turn(count, 1.);
            let refined = refine_crossing_edge(&cylinder, plane.0, plane.1, &samples).unwrap();
            assert!(refined.len() > samples.len(), "{count}");
            for uv in &refined {
                assert!(height_over(plane, cylinder(*uv).unwrap()) < 1e-8, "{uv:?}");
            }
            assert_chords_hold_the_edge(cylinder, &refined, 1.);
        }
    }

    #[test]
    fn samples_straddling_an_extremum_gain_the_extremum() {
        let plane = slanted_plane();
        let samples = [[-PI / 12., (PI / 12.).cos()], [PI / 12., (PI / 12.).cos()]];
        let refined = refine_crossing_edge(&cylinder, plane.0, plane.1, &samples).unwrap();
        assert!(
            refined
                .iter()
                .any(|uv| uv[0].abs() < 1e-9 && (uv[1] - 1.).abs() < 1e-9),
            "{refined:?}"
        );
        assert_chords_hold_the_edge(cylinder, &refined, 1.);
    }

    #[test]
    fn a_steep_cut_is_refined_and_holds_the_edge_where_u_is_the_parameter_solved_for() {
        let plane = steep_plane();
        for count in [8, 12, 24] {
            let samples = turn(count, 6.);
            let refined = refine_crossing_edge(&cylinder, plane.0, plane.1, &samples)
                .unwrap_or_else(|error| panic!("{count}: {error:#}"));
            for uv in &refined {
                assert!(height_over(plane, cylinder(*uv).unwrap()) < 1e-8, "{uv:?}");
            }
            assert_chords_hold_the_edge(cylinder, &refined, 6.);
        }
    }

    #[test]
    fn a_quarter_turn_of_a_wide_cylinder_in_two_samples_is_refined_to_the_bound() {
        let plane = slanted_plane();
        let samples = [[0., 10.], [FRAC_PI_2, 0.]];
        let refined = refine_crossing_edge(&wide_cylinder, plane.0, plane.1, &samples).unwrap();
        for uv in &refined {
            assert!(
                height_over(plane, wide_cylinder(*uv).unwrap()) < 1e-8,
                "{uv:?}"
            );
        }
        // The plane z = 5 + 0.5 (x - 10) cuts the radius-20 cylinder along v = 10 cos u.
        assert_chords_hold_the_edge(wide_cylinder, &refined, 10.);
    }

    #[test]
    fn a_point_of_the_plane_far_from_the_span_is_refused() {
        // The plane z = 100 meets the cylinder, a long way above the cut.
        let error =
            refine_crossing_edge(&cylinder, [10., 20., 100.], [0., 0., 1.], &cut(2)).unwrap_err();
        assert!(format!("{error:#}").contains("left its span"), "{error:#}");
    }

    #[test]
    fn a_span_still_above_the_bound_at_the_depth_limit_is_refused() {
        // The sparse quarter turn needs about a dozen halvings; two are not enough.
        let plane = slanted_plane();
        let limits = EdgeLimits {
            depth: 2,
            points: 1_000,
            sagitta: EDGE_SAGITTA,
        };
        let error =
            refine_crossing_edge_within(&cylinder, plane.0, plane.1, &cut(2), &limits).unwrap_err();
        assert!(format!("{error:#}").contains("2 halvings"), "{error:#}");
        // With the limits of the rule it is refined.
        assert!(refine_crossing_edge(&cylinder, plane.0, plane.1, &cut(2)).is_ok());
    }

    #[test]
    fn an_edge_that_asks_for_more_points_than_the_budget_is_refused() {
        let plane = slanted_plane();
        let limits = EdgeLimits {
            depth: 32,
            points: 3,
            sagitta: EDGE_SAGITTA,
        };
        let error =
            refine_crossing_edge_within(&cylinder, plane.0, plane.1, &cut(2), &limits).unwrap_err();
        assert!(format!("{error:#}").contains("point budget"), "{error:#}");
    }

    #[test]
    fn a_surface_that_gives_no_point_stops_the_refinement() {
        let plane = slanted_plane();
        let broken = |uv: [f64; 2]| -> Result<[f64; 3]> {
            if uv[0] > 0.7 && uv[0] < 0.8 {
                anyhow::bail!("no point")
            }
            cylinder(uv)
        };
        assert!(refine_crossing_edge(&broken, plane.0, plane.1, &cut(2)).is_err());
    }

    #[test]
    fn one_sample_is_no_edge_and_a_surface_of_no_numbers_is_refused() {
        let plane = slanted_plane();
        assert!(refine_crossing_edge(&cylinder, plane.0, plane.1, &cut(2)[..1]).is_err());
        let nan = |_: [f64; 2]| -> Result<[f64; 3]> { Ok([f64::NAN; 3]) };
        assert!(refine_crossing_edge(&nan, plane.0, plane.1, &cut(2)).is_err());
    }

    #[test]
    fn a_point_beyond_the_envelope_is_left_out_of_the_list_both_sides_take() {
        let original = [[0., 0.], [1., 1.]];
        let refined = vec![[0., 0.], [0.5, 0.4], [0.9, 1.0004], [1., 1.]];
        // The point at v = 1.0004 is past the envelope's top, 1; the samples stay
        // wherever they are, and a point inside stays.
        let kept = within_envelope(refined, &original, ([0., 0.], [1., 1.]));
        assert_eq!(kept, vec![[0., 0.], [0.5, 0.4], [1., 1.]]);
        let outside = within_envelope(
            vec![[0., 0.], [2., 2.]],
            &[[0., 0.], [2., 2.]],
            ([0., 0.], [1., 1.]),
        );
        assert_eq!(outside, vec![[0., 0.], [2., 2.]]);
    }

    #[test]
    fn an_edge_along_one_parameter_is_isoparametric_and_one_across_both_is_not() {
        assert_eq!(
            isoparametric_axis(&[[0., 1.], [0.5, 1.], [2., 1.]]),
            Some(0)
        );
        assert_eq!(
            isoparametric_axis(&[[3., 0.], [3., 0.5], [3., 2.]]),
            Some(1)
        );
        // Both change, the endpoints agree on neither or on both, or a sample
        // drifts off the constant parameter, and a single sample is no edge.
        assert_eq!(isoparametric_axis(&cut(5)), None);
        assert_eq!(isoparametric_axis(&[[0., 1.], [2., 1.], [0., 1.]]), None);
        assert_eq!(isoparametric_axis(&[[0., 1.], [0.5, 1.1], [2., 1.]]), None);
        assert_eq!(isoparametric_axis(&[[0., 1.]]), None);
        assert_eq!(isoparametric_axis(&[]), None);
    }

    // Two triangles that touch at the crown (1, 1), visited as one ring: the shape of the
    // outline of the Snowdon sink face of #1732, whose points 10 and 21 are one point.
    fn lobes() -> Vec<[f64; 2]> {
        vec![[0., 1.], [0., 0.], [1., 1.], [2., 0.], [2., 1.], [1., 1.]]
    }

    fn total_area(rings: &[Vec<[f64; 2]>]) -> f64 {
        rings.iter().map(|ring| area(ring).abs()).sum()
    }

    #[test]
    fn a_ring_that_visits_no_vertex_twice_is_not_split() {
        let square = vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
        assert!(split(std::slice::from_ref(&square)).is_none());
        // Repeating the first point to close the ring, or a point twice in a row, is no pinch.
        let closed = vec![[0., 0.], [1., 0.], [1., 1.], [0., 1.], [0., 0.]];
        assert!(split(&[closed]).is_none());
        let doubled = vec![[0., 0.], [1., 0.], [1., 0.], [1., 1.], [0., 1.]];
        assert!(split(&[doubled]).is_none());
        assert!(split(&[]).is_none());
    }

    #[test]
    fn two_lobes_touching_at_a_vertex_become_two_rings_that_do_not_start_there() {
        let rings = split(&[lobes()]).unwrap();
        assert_eq!(rings.len(), 2);
        assert!(rings.iter().all(|ring| ring.len() >= 3));
        // Neither starts at the crown, where the nesting test would read a boundary point.
        assert!(rings.iter().all(|ring| ring[0] != [1., 1.]));
        // The lobes' areas are the whole ring's.
        assert!((total_area(&rings) - area(&lobes()).abs()).abs() < 1e-12);
        assert!((total_area(&rings) - 1.).abs() < 1e-12);
    }

    #[test]
    fn a_ring_that_starts_at_the_shared_vertex_is_split_too() {
        let ring = vec![[1., 1.], [0., 1.], [0., 0.], [1., 1.], [2., 0.], [2., 1.]];
        let rings = split(&[ring]).unwrap();
        assert_eq!(rings.len(), 2);
        assert!(
            rings
                .iter()
                .all(|ring| ring.len() >= 3 && ring[0] != [1., 1.])
        );
        assert!((total_area(&rings) - 1.).abs() < 1e-12);
    }

    #[test]
    fn a_spike_out_and_back_leaves_the_ring_without_it() {
        let ring = vec![[0., 0.], [2., 0.], [2., 2.], [3., 2.], [2., 2.], [0., 2.]];
        let rings = split(&[ring]).unwrap();
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].len(), 4);
        assert!((total_area(&rings) - 4.).abs() < 1e-12);
    }

    #[test]
    fn three_lobes_at_one_vertex_become_three_rings() {
        let ring = vec![
            [0., 0.],
            [1., 0.],
            [1., 1.],
            [0., 0.],
            [-1., 0.],
            [-1., -1.],
            [0., 0.],
            [0., 1.],
            [-1., 1.],
        ];
        let rings = split(std::slice::from_ref(&ring)).unwrap();
        assert_eq!(rings.len(), 3);
        assert!(
            rings
                .iter()
                .all(|ring| ring.len() == 3 && ring[0] != [0., 0.])
        );
        assert!((total_area(&rings) - area(&ring).abs()).abs() < 1e-12);
        assert!((total_area(&rings) - 1.5).abs() < 1e-12);
        // Rings that do not pinch pass through beside one that does.
        let square = vec![[5., 5.], [6., 5.], [6., 6.], [5., 6.]];
        let both = split(&[square.clone(), lobes()]).unwrap();
        assert_eq!(both.len(), 3);
        assert!(both.contains(&square));
    }

    // How a planar face's point budget can go wrong: one point too many let through at its
    // edge, a count that wraps round, or a face of many small rings that no one ring shows.
    #[test]
    fn a_planar_face_at_the_budget_is_kept_and_one_point_over_is_refused() {
        let budget = PLANAR_FACE_POINT_BUDGET;
        assert_eq!(planar_points_with(0, budget), Some(budget));
        assert_eq!(planar_points_with(budget - 3, 3), Some(budget));
        assert_eq!(planar_points_with(budget - 3, 4), None);
        assert_eq!(planar_points_with(0, budget + 1), None);
        assert_eq!(planar_points_with(0, 0), Some(0));
    }

    #[test]
    fn a_count_that_would_wrap_round_is_refused_and_small_rings_add_up() {
        assert_eq!(planar_points_with(usize::MAX, 1), None);
        assert_eq!(planar_points_with(usize::MAX - 1, 5), None);
        let (mut points, mut rings) = (0, 0);
        while let Some(next) = planar_points_with(points, 4) {
            points = next;
            rings += 1;
        }
        assert_eq!(rings, PLANAR_FACE_POINT_BUDGET / 4);
    }

    // How a ring's running count can go wrong: an edge's first point, which is the last of
    // the edge before it, counted twice; one point too many let through at the limit; an
    // edge of one point that underflows it; or a count that wraps round.
    #[test]
    fn a_ring_is_held_to_its_limit_by_its_edges_points_less_each_first() {
        let mut held = 0;
        for _ in 0..3 {
            held = ring_points_with(held, 4, 9).unwrap();
        }
        assert_eq!(held, 9);
        assert_eq!(ring_points_with(8, 2, 9), Some(9));
        assert_eq!(ring_points_with(9, 2, 9), None);
        assert_eq!(ring_points_with(0, 11, 9), None);
        assert_eq!(ring_points_with(5, 1, 9), Some(5));
        assert_eq!(ring_points_with(5, 0, 9), Some(5));
        assert_eq!(ring_points_with(usize::MAX, 2, usize::MAX), None);
        assert_eq!(ring_points_with(2, usize::MAX, usize::MAX), None);
    }

    // A face's points, the edges of its rings and the triangles earcut made of them.
    type Square = (Vec<[f64; 2]>, BTreeSet<(u32, u32)>, Vec<[u32; 3]>);

    // A square whose bottom side holds three points that earcut left out, with the
    // triangles on its corners only: the points the boundary search has to put back.
    fn square_with_a_dropped_side() -> Square {
        let points = vec![
            [0., 0.],
            [0.25, 0.],
            [0.5, 0.],
            [0.75, 0.],
            [1., 0.],
            [1., 1.],
            [0., 1.],
        ];
        let ring = |i: u32| (i.min((i + 1) % 7), i.max((i + 1) % 7));
        (
            points,
            (0..7).map(ring).collect(),
            vec![[0, 4, 5], [0, 5, 6]],
        )
    }

    #[test]
    fn a_boundary_search_past_its_work_is_refused_and_one_within_it_puts_every_point_back() {
        let (points, edges, triangles) = square_with_a_dropped_side();
        // Too little work is refused with the named reason, before a triangle is split.
        let mut refused = triangles.clone();
        let error =
            retain_boundary_points_within(&points, &edges, &mut refused, &mut 0, 5).unwrap_err();
        assert_eq!(error.to_string(), "planar face budget exceeded");
        assert_eq!(refused, triangles);
        // With the budget the face holds, every point is a vertex again and the square's
        // area is kept.
        let mut kept = triangles.clone();
        let mut used = 0;
        retain_boundary_points_within(&points, &edges, &mut kept, &mut used, PLANAR_WORK_BUDGET)
            .unwrap();
        assert!((0..7).all(|i| kept.iter().flatten().any(|v| *v == i)));
        let total: f64 = kept
            .iter()
            .map(|t| {
                cross(
                    points[t[0] as usize],
                    points[t[1] as usize],
                    points[t[2] as usize],
                )
                .abs()
                    / 2.
            })
            .sum();
        assert!((total - 1.0).abs() < 1e-12);
        // Skipping the boundary-edge scan for triangle edges that cannot contain
        // the omitted point keeps work linear in boundary edges per split (#2357).
        let mut shifted = vec![[0, 5, 6], [0, 4, 5]];
        let mut shifted_work = 0;
        retain_boundary_points_within(
            &points,
            &edges,
            &mut shifted,
            &mut shifted_work,
            PLANAR_WORK_BUDGET,
        )
        .unwrap();
        // Each omitted point tests the non-matching triangle's 3 edges for 1 unit
        // each (not 1 + 7 each), so adding a non-matching triangle ahead of the
        // split triangle adds far less than 3 * 3 * edges.len() work.
        assert!(
            shifted_work < used + 20,
            "shifted_work={shifted_work}, used={used}"
        );
    }

    #[test]
    fn the_work_budget_is_one_faces_and_not_each_calls() {
        let (points, edges, triangles) = square_with_a_dropped_side();
        // What one call of the boundary search asks of this square.
        let mut used = 0;
        let mut once = triangles.clone();
        retain_boundary_points_within(&points, &edges, &mut once, &mut used, PLANAR_WORK_BUDGET)
            .unwrap();
        assert!(used > 0);
        // With a budget one call fits in and two do not, the second call of the same face,
        // on the counter the first left, is refused.
        let budget = used + used / 2;
        let mut work = 0;
        let mut first = triangles.clone();
        retain_boundary_points_within(&points, &edges, &mut first, &mut work, budget).unwrap();
        let mut second = triangles.clone();
        let error = retain_boundary_points_within(&points, &edges, &mut second, &mut work, budget)
            .unwrap_err();
        assert_eq!(error.to_string(), "planar face budget exceeded");
    }

    #[test]
    fn a_ring_with_a_late_pinch_is_refused_past_the_work_budget_and_split_within_it() {
        // 30 points of its own, then five lobes that touch at one vertex: the search for
        // a vertex the ring visits twice compares each of the early points with every
        // later one before it reaches the pinch.
        let mut ring: Vec<[f64; 2]> = (0..30).map(|i| [f64::from(i), 0.]).collect();
        for k in 0..5 {
            let x = 101. + f64::from(k);
            ring.extend([[100., 100.], [x, 101.], [x, 102.]]);
        }
        let mut work = 0;
        let error = split_pinched_rings(std::slice::from_ref(&ring), &mut work, 100).unwrap_err();
        assert_eq!(error.to_string(), "planar face budget exceeded");
        let rings = split(&[ring]).unwrap();
        assert_eq!(rings.len(), 5);
    }

    // `band_mesh` (#2102, #2106) is a pure 2D transform of a cylinder face's rings into
    // strips. The ways its crossing count can fail, each tested below:
    // - a ring edge that ends within the endpoint tolerance of a strip narrower than that
    //   tolerance is counted for it, an odd count, and the face is refused;
    // - a ring edge along a strip's own edge (constant u) is counted as a crossing.
    // The rings are in the surface's parameters, drawn flat (`eval` is the identity), so
    // the triangles' area is the area the strips cover.
    fn band_area(rings: &[Vec<[f64; 2]>], step: f64, end: f64) -> Result<f64> {
        let mut u_values: Vec<f64> = (0..)
            .map(|i| f64::from(i) * step)
            .take_while(|u| *u <= end + 1e-12)
            .chain(rings.iter().flatten().map(|p| p[0]))
            .collect();
        u_values.sort_by(f64::total_cmp);
        u_values.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
        let (vertices, _, triangles) = band_mesh(
            rings,
            &u_values,
            true,
            1.,
            |u, v| [u, v, 0.],
            [[1., 0., 0.], [0., 1., 0.]],
        )?;
        Ok(triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| vertices[i as usize]);
                cross([a[0], a[1]], [b[0], b[1]], [c[0], c[1]]).abs() / 2.
            })
            .sum())
    }

    #[test]
    fn a_ring_knot_beside_a_narrow_strip_keeps_the_hole() {
        // shifatrHtH's synthetic rings (#2106): the hole's left edges sit 0.3e-9 and
        // 1.5e-9 before the strip that starts at 0.4999999997 and ends at 0.5.
        let outer = vec![[0., 0.], [2., 0.], [2., 2.], [0., 2.]];
        let hole = vec![
            [0.5 - 1.5e-9, 0.5],
            [1.5 - 1.5e-9, 0.5],
            [1.5 - 1.5e-9, 1.5],
            [0.5 - 0.3e-9, 1.5],
        ];
        let covered = band_area(&[outer, hole], 0.125, 2.).unwrap();
        assert!(
            (covered - 3.000_000_000_6).abs() < 1e-10,
            "covered area {covered}"
        );

        // A trim knot can coincide with the strip midpoint when the grid
        // merged it with a nearby knot. Only one of its incident edges crosses.
        let ring = vec![[0., 0.], [2., 0.], [2., 1.], [1., 1.], [0., 1.]];
        let crossings = super::strip_crossings(&[ring], 1. - 2e-12, 1. + 2e-12);
        assert_eq!(
            super::ring_spans(&crossings[0]).unwrap(),
            vec![[[0., 0.], [1., 1.]]]
        );
    }

    #[test]
    fn a_ring_edge_narrower_than_the_tolerance_is_drawn_inside_the_ring() {
        // Its right edge is 3e-12 wide in U, and its lower knot is joined to the grid's
        // 1.0, so the strip starts 0.5e-12 before the edge does. The midpoint rule counts
        // the edge there; a crossing not kept on the edge would put a vertex a sixth of
        // the edge's height below the ring.
        let ring = vec![[0., 0.], [1. + 0.5e-12, 0.], [1. + 3.5e-12, 1.], [0., 1.]];
        let mut u_values: Vec<f64> = [0., 0.5, 1., 1.5, 2.]
            .into_iter()
            .chain(ring.iter().map(|p| p[0]))
            .collect();
        u_values.sort_by(f64::total_cmp);
        u_values.dedup_by(|a, b| (*a - *b).abs() <= 1e-12);
        let (vertices, _, triangles) = band_mesh(
            std::slice::from_ref(&ring),
            &u_values,
            true,
            1.,
            |u, v| [u, v, 0.],
            [[1., 0., 0.], [0., 1., 0.]],
        )
        .unwrap();
        assert!(!triangles.is_empty());
        assert!(vertices.iter().all(|v| (-1e-9..=1. + 1e-9).contains(&v[1])));
        // A ring vertex landing exactly on a narrow strip's midpoint must be
        // counted once by the half-open interval [lo, hi), not dropped by both
        // incident edges (#2357).
        let mid_vertex_ring = vec![
            [0., 0.],
            [1., 0.],
            [1. + 0.75e-12, 0.5],
            [1. + 1.5e-12, 1.],
            [0., 1.],
        ];
        let covered = band_area(&[mid_vertex_ring], 0.5, 2.).unwrap();
        assert!((covered - 1.).abs() < 1e-9, "covered area {covered}");
    }

    #[test]
    fn a_ring_edge_along_a_strip_edge_is_no_crossing() {
        let square = vec![[0.5, 0.5], [1.5, 0.5], [1.5, 1.5], [0.5, 1.5]];
        let covered = band_area(&[square], 0.5, 2.).unwrap();
        assert!((covered - 1.).abs() < 1e-12, "covered area {covered}");
    }

    // Rings that cross (#2248): even-odd fills the part they share, so the ones a ring
    // that crosses none of them encloses are drawn as their union, and the others are
    // refused, as is a union whose spans change order inside a strip. The ways it can
    // fail: a crossing seen in no single strip, a cutout across the outer boundary
    // (which ring is the cutout is not known), and two edges crossing between knots.

    /// A rectangle in the surface's parameters: counterclockwise, or clockwise as a
    /// cutout.
    fn rectangle([u0, v0]: [f64; 2], [u1, v1]: [f64; 2], cutout: bool) -> Vec<[f64; 2]> {
        let mut ring = vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        if cutout {
            ring.reverse();
        }
        ring
    }

    #[test]
    fn overlapping_cutouts_are_cut_as_their_union() {
        // shifatrHtH's rings (#2248): even-odd fills the 0.3 by 0.7 the cutouts share,
        // 3.84 for the 3.63 the outer ring less their union leaves.
        let outer = rectangle([0., 0.], [1.7, 3.], false);
        let first = rectangle([0.2, 0.3], [0.8, 1.5], true);
        let second = rectangle([0.5, 0.8], [1.3, 2.0], true);
        let covered = band_area(&[outer.clone(), first.clone(), second], 0.125, 1.7).unwrap();
        assert!((covered - 3.63).abs() < 1e-9, "covered area {covered}");
        // Apart, the same cutouts are cut as before.
        let apart = rectangle([1., 1.6], [1.3, 2.1], true);
        let covered = band_area(&[outer, first, apart], 0.125, 1.7).unwrap();
        assert!((covered - 4.23).abs() < 1e-9, "covered area {covered}");
    }

    #[test]
    fn cutouts_that_cross_where_no_strip_shows_it_are_cut_as_their_union() {
        // Between u = 1.5 and 2.5 the second cutout lies inside the first in every
        // strip; past 2.5 it lies beside it. 8 less a union of 2.4, where even-odd
        // leaves 6.
        let outer = rectangle([0., 0.], [4., 2.], false);
        let first = rectangle([0.5, 0.5], [2.5, 1.5], true);
        let second = rectangle([1.5, 0.8], [3.5, 1.2], true);
        let covered = band_area(&[outer, first, second], 0.25, 4.).unwrap();
        assert!((covered - 5.6).abs() < 1e-9, "covered area {covered}");
    }

    #[test]
    fn crossings_without_a_union_to_draw_are_refused() {
        // A cutout across the outer boundary, with nothing round them.
        let outer = rectangle([0., 0.], [2., 2.], false);
        let across = rectangle([1.5, 0.5], [2.5, 1.5], true);
        let error = band_area(&[outer, across], 0.25, 2.5).unwrap_err();
        assert_eq!(error.to_string(), "cylinder trim rings cross");
        // Two enclosed cutouts whose edges cross at u = 2, between the knots 1.8 and 2.1.
        let outer = rectangle([0., 0.], [4., 4.], false);
        let first = vec![[1., 3.], [3., 2.], [3., 1.], [1., 1.]];
        let second = vec![[1., 3.5], [3., 3.5], [3., 2.8], [1., 2.2]];
        let error = band_area(&[outer, first, second], 0.3, 4.).unwrap_err();
        assert_eq!(
            error.to_string(),
            "cylinder trim rings cross inside a strip"
        );
    }
    // #2085's touching join (`joined_ring`, `joined_within`), failure modes first:
    // a gap at or over `RING_TOUCHING` must stay refused; a step across a seam, whose
    // ends coincide in space, must stay refused; an edge both of whose ends lie within
    // the bound of the ring's last point, or shorter than it, must stay refused; and a
    // touching pair must become one point, not two.

    /// A unit square in a plane's parameters, its four sides as edges, the third edge's
    /// start moved by `gap` along the side before it.
    fn square_with_gap(gap: f64) -> Vec<Vec<[f64; 2]>> {
        vec![
            vec![[0., 0.], [1., 0.]],
            vec![[1., 0.], [1., 1.]],
            vec![[1. - gap, 1.], [0., 1.]],
            vec![[0., 1.], [0., 0.]],
        ]
    }

    fn plane_steps() -> Result<StepLength> {
        Ok(Box::new(|a: [f64; 2], b: [f64; 2]| -> f64 {
            (b[0] - a[0]).hypot(b[1] - a[1])
        }))
    }

    #[test]
    fn touching_ends_join_as_one_point() {
        let ring = joined_ring(square_with_gap(RING_TOUCHING / 2.), plane_steps).unwrap();
        assert_eq!(ring.len(), 4, "the touching pair is one point: {ring:?}");
    }

    #[test]
    fn two_ends_within_a_vertex_both_stay_and_a_wider_gap_is_refused() {
        for gap in [RING_TOUCHING * 1.001, SAME_VERTEX_FEET * 0.999] {
            let ring = joined_ring(square_with_gap(gap), plane_steps).unwrap();
            assert_eq!(ring.len(), 5, "{ring:?}");
        }
        let error =
            joined_ring(square_with_gap(SAME_VERTEX_FEET * 1.001), plane_steps).unwrap_err();
        assert_eq!(error.to_string(), "disconnected UV boundary");
    }

    #[test]
    fn a_step_across_a_seam_stays_refused() {
        // On a cylinder of radius 1 the third edge starts at u + 2π: the same point in
        // space, a whole turn along the surface.
        let mut segments = square_with_gap(0.);
        segments[2][0][0] += std::f64::consts::TAU;
        let helix = || -> Result<StepLength> {
            Ok(Box::new(|a: [f64; 2], b: [f64; 2]| -> f64 {
                (b[0] - a[0]).hypot(b[1] - a[1])
            }))
        };
        assert!(joined_ring(segments, helix).is_err());
    }

    #[test]
    fn an_edge_within_the_bound_of_the_ring_stays_refused() {
        // The third edge is shorter than the bound, so either of its ends could join.
        let short = RING_TOUCHING / 4.;
        let segments = vec![
            vec![[0., 0.], [1., 0.]],
            vec![[1., 0.], [1., 1.]],
            vec![[1. - short / 2., 1.], [1. - short, 1.]],
            vec![[1. - short, 1.], [0., 1.]],
            vec![[0., 1.], [0., 0.]],
        ];
        assert!(joined_ring(segments, plane_steps).is_err());
    }

    #[test]
    fn an_edge_whose_ends_both_touch_the_ring_stays_refused() {
        // The third edge (1.125 bounds long) has both ends within the bound of the ring's
        // last point, (1, 1), its far end the nearer. Taken there, as the nearer end would
        // be without the guard, its start meets the fourth edge and the ring closes.
        let d = RING_TOUCHING * 0.75;
        let segments = vec![
            vec![[0., 0.], [1., 0.]],
            vec![[1., 0.], [1., 1.]],
            vec![[1. + d, 1.], [1. - d / 2., 1.]],
            vec![[1. + d, 1.], [0., 1.]],
            vec![[0., 1.], [0., 0.]],
        ];
        assert!(joined_ring(segments, plane_steps).is_err());
    }

    // #2085's coordinated join, failure modes first: a gap at or over
    // `RING_TOUCHING` joins only where it is approved, never at `COORDINATED_LIMIT` or over,
    // and it keeps the end it is told to, at an inner gap and at the closing one.

    #[test]
    fn an_approved_wide_gap_keeps_the_rings_own_point() {
        let gap = RING_TOUCHING * 3.;
        let keeps = BTreeMap::from([(2, Keep::Own)]);
        let ring = joined_ring_keeping(square_with_gap(gap), plane_steps, &keeps).unwrap();
        assert_eq!(ring.len(), 4, "{ring:?}");
        assert!(
            ring.contains(&[1., 1.]) && !ring.contains(&[1. - gap, 1.]),
            "{ring:?}"
        );
    }

    #[test]
    fn keeping_q_drops_the_rings_own_point() {
        let gap = RING_TOUCHING * 3.;
        let keeps = BTreeMap::from([(2, Keep::Next)]);
        let ring = joined_ring_keeping(square_with_gap(gap), plane_steps, &keeps).unwrap();
        assert_eq!(ring.len(), 4, "{ring:?}");
        assert!(
            ring.contains(&[1. - gap, 1.]) && !ring.contains(&[1., 1.]),
            "{ring:?}"
        );
    }

    #[test]
    fn an_approved_gap_wider_than_a_vertex_stays_refused() {
        let keeps = BTreeMap::from([(2, Keep::Own)]);
        let segments = square_with_gap(SAME_VERTEX_FEET * 1.001);
        assert!(joined_ring_keeping(segments, plane_steps, &keeps).is_err());
    }

    #[test]
    fn keeping_p_at_the_closing_gap_drops_the_first_point() {
        let gap = RING_TOUCHING * 3.;
        let segments = vec![
            vec![[0., 0.], [1., 0.]],
            vec![[1., 0.], [1., 1.]],
            vec![[1., 1.], [0., 1.]],
            vec![[0., 1.], [0., gap]],
        ];
        let both = joined_ring(segments.clone(), plane_steps).unwrap();
        assert_eq!(
            both.len(),
            5,
            "without the approval both ends stay: {both:?}"
        );
        let keeps = BTreeMap::from([(0, Keep::Own)]);
        let ring = joined_ring_keeping(segments, plane_steps, &keeps).unwrap();
        assert_eq!(ring.len(), 4, "{ring:?}");
        assert!(
            ring.contains(&[0., gap]) && !ring.contains(&[0., 0.]),
            "{ring:?}"
        );
    }
}
