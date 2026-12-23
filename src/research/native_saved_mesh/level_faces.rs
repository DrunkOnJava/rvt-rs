//! Whether a point is in a saved solid, from its floors and ceilings alone (RE-551).
//!
//! A line straight up from a point in a solid leaves it through one more of them than it enters
//! by, and so does one straight down. Neither crosses an upright wall. So a room is read here
//! though one of its walls can't be meshed, and though the edges around a face don't quite meet.

use super::{
    EdgeSide, PLANAR_FACE_POINT_BUDGET, PointerIndex, face_loops, inside, point,
    ring_segments_recorded,
};
use crate::native_parameters::ObjectGraph;
use anyhow::{Context, Result, bail, ensure};

type Xyz = [f64; 3];

/// The widest gap between two edges of a loop that is closed, feet: 1.5 mm. The widest seen is
/// 0.7 mm (#2411), and an edge as short as that may be joined at its far end, which doubles it.
const GAP_FEET: f64 = 0.005;

/// A plane this near to upright, by the height of its unit normal, isn't crossed. Neither is a
/// cylinder whose axis is as near to it.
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
    /// The height of the face's plane at a plan point.
    pub(crate) fn height(&self, [x, y]: [f64; 2]) -> f64 {
        self.slope[0] * x + self.slope[1] * y + self.slope[2]
    }

    /// The face's height over or under `at`, where it is over or under it.
    pub(crate) fn height_at(&self, [x, y, _]: Xyz) -> Option<f64> {
        let around = self.loops.iter().filter(|ring| inside([x, y], ring));
        (around.count() % 2 == 1).then(|| self.height([x, y]))
    }
}

/// Whether the solid that has these `faces` holds `at`. Where an odd number of them is over it
/// but not under it, or the other way round, one is missing, and it isn't known to.
pub(crate) fn holds(faces: &[LevelFace], at: Xyz) -> bool {
    let heights = faces.iter().filter_map(|face| face.height_at(at));
    let (mut over, mut under) = (0usize, 0usize);
    for height in heights {
        if height > at[2] {
            over += 1;
        } else {
            under += 1;
        }
    }
    over % 2 == 1 && under % 2 == 1
}

fn length(v: Xyz) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn apart(a: Xyz, b: Xyz) -> f64 {
    length(std::array::from_fn(|k| a[k] - b[k]))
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

/// The faces of the solid that `graph` draws which aren't upright, in model feet, and the widest
/// gap that was closed between two of their edges.
///
/// An error where one of them isn't a plane, or where its edges leave a gap over [`GAP_FEET`].
pub(crate) fn level_faces<'a>(
    graph: &'a ObjectGraph,
    resolver: &dyn Fn(u64) -> Option<&'a ObjectGraph>,
) -> Result<(Vec<LevelFace>, f64)> {
    let selection = crate::native_graphics_traversal::select_graphics_impl(
        graph, resolver, 3, false, false, false, false,
    );
    if let Some(first) = selection.diagnostics.first() {
        bail!("{}", first.message);
    }
    let mut faces = Vec::new();
    let (mut points, mut widest) = (0usize, 0.0f64);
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
        let turned = |v: Xyz| -> Xyz {
            std::array::from_fn(|i| m[i][0] * v[0] + m[i][1] * v[1] + m[i][2] * v[2])
        };
        let listed = solid.fields["m_pFaces"].as_array().context("no faces")?;
        for pointer in listed {
            let face = index
                .resolve(selected.object_index, pointer)?
                .context("a face is missing")?;
            let surface = index
                .resolve(face, &owner.objects[face].fields["m_pSurf"])?
                .context("a face without a surface")?;
            let surface = &owner.objects[surface];
            if surface.class_name == "CylSurf" {
                let axis = turned(point::<3>(&surface.fields["m_zVec"])?);
                ensure!(
                    axis[0].hypot(axis[1]) <= UPRIGHT * length(axis),
                    "a cylinder on its side"
                );
                continue;
            }
            ensure!(
                surface.class_name == "Plane",
                "a {} face",
                surface.class_name
            );
            let origin = turned(point::<3>(&surface.fields["m_origin"])?);
            let origin: Xyz = std::array::from_fn(|i| origin[i] + m[i][3]);
            let x = turned(point::<3>(&surface.fields["m_xVec"])?);
            let y = turned(point::<3>(&surface.fields["m_yVec"])?);
            let normal = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            let size = length(normal);
            ensure!(size.is_finite() && size > 1e-12, "a plane without a normal");
            if normal[2].abs() <= UPRIGHT * size {
                continue;
            }
            let [a, b] = [-normal[0] / normal[2], -normal[1] / normal[2]];
            let mut read = LevelFace {
                slope: [a, b, origin[2] - a * origin[0] - b * origin[1]],
                loops: Vec::new(),
            };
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
                ensure!(gap <= GAP_FEET, "a gap of {gap:.6} ft in a loop");
                widest = widest.max(gap);
                points += ring.len();
                ensure!(points <= POINT_BUDGET, "too many points");
                read.loops
                    .push(ring.into_iter().map(|[x, y, _]| [x, y]).collect());
            }
            ensure!(!read.loops.is_empty(), "a face without an edge");
            faces.push(read);
        }
    }
    ensure!(!faces.is_empty(), "no floor");
    Ok((faces, widest))
}
