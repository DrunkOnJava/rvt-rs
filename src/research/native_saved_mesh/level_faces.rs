//! Whether a point is in a saved solid, from its floors and ceilings alone (RE-551).
//!
//! A line straight up from a point in a solid leaves it through one more of them than it enters
//! by, and never crosses an upright wall. So a room is read here though one of its walls can't
//! be meshed, and though the edges around a face don't quite meet.
//!
//! What isn't read is noticed: over a closed solid the faces that look up cover as much plan as
//! those that look down.

use super::{
    EdgeSide, PLANAR_FACE_POINT_BUDGET, PointerIndex, face_loops, inside, point,
    ring_segments_recorded,
};
use crate::native_parameters::ObjectGraph;
use anyhow::{Context, Result, bail, ensure};

type Xyz = [f64; 3];

/// The widest gap between two edges of a loop that is closed, feet: 3 mm.
const GAP_FEET: f64 = 0.01;

/// How much of the plan the faces that look up and those that look down may differ by.
const PLAN_SHARE: f64 = 1e-3;

/// A plane this near to upright, by the height of its unit normal, isn't crossed.
const UPRIGHT: f64 = 1e-6;

/// The most points the faces of one solid may hold.
const POINT_BUDGET: usize = 10 * PLANAR_FACE_POINT_BUDGET;

/// A face of a solid that isn't upright.
#[derive(Debug, Clone)]
pub(crate) struct LevelFace {
    /// Its height at the plan point (x, y) is `slope[0] * x + slope[1] * y + slope[2]`.
    slope: Xyz,
    /// Its loops in plan. A point in an odd number of them is over or under the face.
    pub(crate) loops: Vec<Vec<[f64; 2]>>,
}

impl LevelFace {
    /// The face's height at the plan place of `at`, where the face is over or under it.
    pub(crate) fn height_at(&self, at: Xyz) -> Option<f64> {
        let plan = [at[0], at[1]];
        let held = self.loops.iter().filter(|ring| inside(plan, ring)).count() % 2 == 1;
        held.then(|| self.height([at[0], at[1]]))
    }

    /// The height of the face's plane at a plan point.
    pub(crate) fn height(&self, [x, y]: [f64; 2]) -> f64 {
        self.slope[0] * x + self.slope[1] * y + self.slope[2]
    }
}

fn apart(a: Xyz, b: Xyz) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

/// The loop its edges make, each joined at its nearer end, and the widest gap between two. Of
/// the two ways round the first edge it's the one that leaves the smaller gap.
fn joined(edges: &[Vec<Xyz>]) -> Option<(Vec<Xyz>, f64)> {
    let way = |reversed: bool| {
        let mut edges = edges.iter();
        let mut out = edges.next()?.clone();
        if reversed {
            out.reverse();
        }
        let mut widest = 0.0f64;
        for edge in edges {
            let last = *out.last()?;
            let (head, tail) = (apart(last, *edge.first()?), apart(last, *edge.last()?));
            widest = widest.max(head.min(tail));
            if head <= tail {
                out.extend(edge);
            } else {
                out.extend(edge.iter().rev());
            }
        }
        widest = widest.max(apart(*out.last()?, *out.first()?));
        Some((out, widest))
    };
    [way(false)?, way(true)?]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Twice the signed area of a plan loop.
fn doubled_area(ring: &[[f64; 2]]) -> f64 {
    let Some(&[x0, y0]) = ring.first() else {
        return 0.0;
    };
    let turned = |pair: &[[f64; 2]]| match pair {
        [[ax, ay], [bx, by]] => (ax - x0) * (by - y0) - (bx - x0) * (ay - y0),
        _ => 0.0,
    };
    ring.windows(2).map(turned).sum()
}

/// The faces of the solid that `graph` draws which aren't upright, in model feet.
///
/// An error where the solid has something else than planes and upright walls, where its loops
/// leave a gap over [`GAP_FEET`], or where it isn't closed over its plan.
pub(crate) fn level_faces<'a>(
    graph: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
) -> Result<Vec<LevelFace>> {
    let selection = crate::native_graphics_traversal::select_graphics_impl(
        graph, resolver, 3, false, false, false, false,
    );
    if let Some(first) = selection.diagnostics.first() {
        bail!("{}", first.message);
    }
    let (mut faces, mut up, mut down) = (Vec::new(), 0.0f64, 0.0f64);
    let mut points = 0usize;
    for selected in &selection.selected {
        let owner = match selected.source_owner_id {
            None => graph,
            Some(id) => resolver(id).context("a symbol isn't read")?,
        };
        let index = PointerIndex::new(owner);
        let solid = owner
            .objects
            .get(selected.object_index)
            .context("no such object")?;
        ensure!(
            solid.class_name == "Geometry",
            "the solid is a {}",
            solid.class_name
        );
        let m = selected.world_transform;
        let turned =
            |v: Xyz| -> Xyz { std::array::from_fn(|i| (0..3).map(|j| m[i][j] * v[j]).sum()) };
        let listed = solid.fields["m_pFaces"].as_array().context("no faces")?;
        for pointer in listed {
            let face = index
                .resolve(selected.object_index, pointer)?
                .context("a face is missing")?;
            let fields = &owner.objects[face].fields;
            let surface = index
                .resolve(face, &fields["m_pSurf"])?
                .context("a face without a surface")?;
            let surface = &owner.objects[surface];
            if surface.class_name != "Plane" {
                // Upright as a rule. Where it isn't, the plan it covers is missing below.
                continue;
            }
            let origin = turned(point::<3>(&surface.fields["m_origin"])?);
            let origin: Xyz = std::array::from_fn(|i| origin[i] + m[i][3]);
            let x = turned(point::<3>(&surface.fields["m_xVec"])?);
            let y = turned(point::<3>(&surface.fields["m_yVec"])?);
            let normal = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            let size = apart(normal, [0.0; 3]);
            ensure!(size.is_finite() && size > 1e-12, "a plane without a normal");
            if normal[2].abs() <= UPRIGHT * size {
                continue;
            }
            let slope = [-normal[0] / normal[2], -normal[1] / normal[2]];
            let mut read = LevelFace {
                slope: [
                    slope[0],
                    slope[1],
                    origin[2] - slope[0] * origin[0] - slope[1] * origin[1],
                ],
                loops: Vec::new(),
            };
            let mut areas = Vec::new();
            for ring in face_loops(owner, &index, face)? {
                let left = POINT_BUDGET - points;
                let edges = ring_segments_recorded(
                    owner,
                    &index,
                    face,
                    ring,
                    EdgeSide::Stored,
                    left,
                    None,
                )?;
                let placed = |[u, v]: [f64; 2]| -> Xyz {
                    std::array::from_fn(|i| origin[i] + u * x[i] + v * y[i])
                };
                let edges: Vec<Vec<Xyz>> = edges
                    .into_iter()
                    .map(|edge| edge.into_iter().map(placed).collect())
                    .collect();
                let (ring, gap) = joined(&edges).context("a loop without edges")?;
                ensure!(gap <= GAP_FEET, "a gap of {gap:.4} ft in a loop");
                points += ring.len();
                ensure!(points <= POINT_BUDGET, "too many points");
                let ring: Vec<[f64; 2]> = ring.into_iter().map(|[x, y, _]| [x, y]).collect();
                areas.push(doubled_area(&ring).abs());
                read.loops.push(ring);
            }
            ensure!(!read.loops.is_empty(), "a face without an edge");
            // The largest loop is the outline, and the others are holes in it.
            let outline = areas.iter().copied().fold(0.0, f64::max);
            let area = 2.0 * outline - areas.iter().sum::<f64>();
            // Which way the face looks, as its mesh has it.
            let along = surface.fields["m_orientFlag"]
                .as_bool()
                .context("no orientation")?
                ^ (fields["m_faceFlags_v9"].as_u64().context("no flags")? & 2 != 0);
            if (normal[2] > 0.0) == along {
                up += area;
            } else {
                down += area;
            }
            faces.push(read);
        }
    }
    ensure!(!faces.is_empty(), "no floor");
    ensure!(
        (up - down).abs() <= PLAN_SHARE * (up + down),
        "not closed: {:.1} sq ft look up and {:.1} down",
        up / 2.0,
        down / 2.0
    );
    Ok(faces)
}
