//! Recover small, witnessed trim gaps in an otherwise closed planar carrier (RE-579).
//!
//! A corner is moved only where three planes meet within [`GAP_FT`] of every stored end there,
//! one edge's two stored sides both end within [`WITNESS_FT`] of that point, and the carrier so
//! closed is one closed, oriented shell. Anything else keeps the refusal.
use super::{
    FaceMesh, PLANAR_STATION_PAIR_BUDGET, PointerIndex, face_loops, loop_edges, plane_mesh, point,
    point_distance, validate_face_loop,
};
use crate::native_parameters::ObjectGraph;
use anyhow::{Context, Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

type Xyz = [f64; 3];
type Uv = [f64; 2];
type End = (usize, usize);
const AGREEMENT_FT: f64 = 1e-7;
/// How near an edge's two stored sides end to the planes' corner to witness it.
const WITNESS_FT: f64 = 1e-9;
/// How far a stored end may be from it: 0.03 mm (the maintainer, 2026-12-23, #2259).
const GAP_FT: f64 = 1e-4;
const MAX_FACES: usize = 128;
const MAX_STATIONS: usize = 2048;

fn dot(a: Xyz, b: Xyz) -> f64 {
    (0..3).map(|axis| a[axis] * b[axis]).sum()
}

fn diff(a: Xyz, b: Xyz) -> Xyz {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn cross(a: Xyz, b: Xyz) -> Xyz {
    std::array::from_fn(|axis| {
        a[(axis + 1) % 3] * b[(axis + 2) % 3] - a[(axis + 2) % 3] * b[(axis + 1) % 3]
    })
}

struct Plane {
    origin: Xyz,
    x: Xyz,
    y: Xyz,
    normal: Xyz,
    orient: bool,
}

impl Plane {
    fn read(graph: &ObjectGraph, index: &PointerIndex<'_>, id: usize) -> Result<Self> {
        let object = &graph.objects[id];
        ensure!(object.class_name == "Face", "invalid carrier face");
        let face = &object.fields;
        ensure!(
            face["m_faceRegions"]
                .as_array()
                .is_some_and(<[_]>::is_empty),
            "face regions"
        );
        let surface = index
            .resolve(id, &face["m_pSurf"])?
            .context("missing surface")?;
        let surface = &graph.objects[surface];
        ensure!(surface.class_name == "Plane", "nonplanar carrier");
        let fields = &surface.fields;
        let origin = point(&fields["m_origin"])?;
        let x = point(&fields["m_xVec"])?;
        let y = point(&fields["m_yVec"])?;
        let n = cross(x, y);
        let length = dot(n, n).sqrt();
        ensure!(length.is_finite() && length > 1e-8, "singular plane");
        let orient = fields["m_orientFlag"]
            .as_bool()
            .context("plane orientation")?
            ^ (face["m_faceFlags_v9"].as_u64().context("face flags")? & 2 != 0);
        Ok(Self {
            origin,
            x,
            y,
            normal: n.map(|value| value / length),
            orient,
        })
    }

    fn xyz(&self, uv: Uv) -> Xyz {
        std::array::from_fn(|axis| self.origin[axis] + uv[0] * self.x[axis] + uv[1] * self.y[axis])
    }

    fn uv(&self, xyz: Xyz) -> Result<Uv> {
        let delta = diff(xyz, self.origin);
        let determinant = dot(cross(self.x, self.y), cross(self.x, self.y));
        let uv = [
            (dot(delta, self.x) * dot(self.y, self.y) - dot(delta, self.y) * dot(self.x, self.y))
                / determinant,
            (dot(delta, self.y) * dot(self.x, self.x) - dot(delta, self.x) * dot(self.x, self.y))
                / determinant,
        ];
        ensure!(
            point_distance(xyz, self.xyz(uv)) <= AGREEMENT_FT,
            "station leaves incident plane"
        );
        Ok(uv)
    }
}

#[derive(Default)]
struct Edge {
    sides: [Option<(usize, Vec<Xyz>)>; 2],
}

impl Edge {
    fn samples(&self, end: usize) -> Result<[Xyz; 2]> {
        let [Some((_, a)), Some((_, b))] = &self.sides else {
            anyhow::bail!("nonreciprocal carrier edge");
        };
        Ok(if end == 0 {
            [a[0], b[0]]
        } else {
            [a[a.len() - 1], b[b.len() - 1]]
        })
    }
}

fn oriented_ring(
    raw: &[(usize, usize)],
    face: usize,
    edges: &BTreeMap<usize, Edge>,
    first_end: usize,
) -> Option<Vec<End>> {
    let xyz = |(edge, end): End| {
        let (_, points) = edges[&edge]
            .sides
            .iter()
            .flatten()
            .find(|(id, _)| *id == face)?;
        Some(points[if end == 0 { 0 } else { points.len() - 1 }])
    };
    let first = (raw.first()?.0, first_end);
    let mut ring = vec![first];
    for &(edge, _) in &raw[1..] {
        let &(last, start) = ring.last()?;
        let end = xyz((last, 1 - start))?;
        let near = point_distance(end, xyz((edge, 0))?) <= GAP_FT;
        let far = point_distance(end, xyz((edge, 1))?) <= GAP_FT;
        if near == far {
            return None;
        }
        ring.push((edge, usize::from(far)));
    }
    let &(last, start) = ring.last()?;
    (point_distance(xyz((last, 1 - start))?, xyz(first)?) <= GAP_FT).then_some(ring)
}

fn corner(
    ends: &[End],
    edges: &BTreeMap<usize, Edge>,
    planes: &BTreeMap<usize, Plane>,
) -> Result<(Xyz, bool)> {
    let pairs = ends
        .iter()
        .map(|&(edge, end)| edges[&edge].samples(end))
        .collect::<Result<Vec<_>>>()?;
    let first = pairs[0][0];
    if pairs
        .iter()
        .flatten()
        .all(|&p| point_distance(first, p) <= AGREEMENT_FT)
    {
        return Ok((first, false));
    }
    let faces = ends
        .iter()
        .flat_map(|&(edge, _)| edges[&edge].sides.iter().flatten().map(|(face, _)| *face))
        .collect::<BTreeSet<_>>();
    ensure!(ends.len() == 3 && faces.len() == 3, "ambiguous trim corner");
    let planes: Vec<_> = faces.iter().map(|face| &planes[face]).collect();
    let (a, b, c) = (planes[0], planes[1], planes[2]);
    let determinant = dot(a.normal, cross(b.normal, c.normal));
    ensure!(determinant.abs() > 1e-8, "singular corner");
    let offsets = [a, b, c].map(|plane| dot(plane.normal, diff(plane.origin, first)));
    let vectors = [
        cross(b.normal, c.normal),
        cross(c.normal, a.normal),
        cross(a.normal, b.normal),
    ];
    let position = std::array::from_fn(|axis| {
        first[axis] + (0..3).map(|i| offsets[i] * vectors[i][axis]).sum::<f64>() / determinant
    });
    ensure!(
        pairs
            .iter()
            .flatten()
            .all(|&p| point_distance(p, position) <= GAP_FT)
            && pairs.iter().any(|pair| pair
                .iter()
                .all(|&p| point_distance(p, position) <= WITNESS_FT)),
        "corner has no reciprocal stored witness"
    );
    Ok((position, true))
}

fn key(position: Xyz) -> [u64; 3] {
    position.map(|component| {
        if component == 0. {
            0
        } else {
            component.to_bits()
        }
    })
}

pub(super) fn repair(
    graph: &ObjectGraph,
    index: &PointerIndex<'_>,
    carrier: usize,
) -> Result<Vec<FaceMesh>> {
    let pointers = graph.objects[carrier].fields["m_pFaces"]
        .as_array()
        .context("face list")?;
    ensure!(
        (4..=MAX_FACES).contains(&pointers.len()),
        "carrier face budget"
    );
    let mut planes = BTreeMap::new();
    let mut faces = Vec::new();
    let mut edges = BTreeMap::<usize, Edge>::new();
    let mut station_count = 0;
    for pointer in pointers {
        let face = index.resolve(carrier, pointer)?.context("carrier face")?;
        let plane = Plane::read(graph, index, face)?;
        let mut rings = Vec::new();
        for ring in face_loops(graph, index, face)? {
            validate_face_loop(graph, index, face, ring)?;
            let ring = loop_edges(graph, index, face, ring)?;
            ensure!(ring.len() >= 3, "short planar ring");
            for &(edge, side) in &ring {
                ensure!(side < 2, "invalid reciprocal edge");
                let fields = &graph.objects[edge].fields;
                ensure!(
                    fields["m_pFace"]
                        .as_array()
                        .is_some_and(|faces| faces.len() == 2),
                    "invalid edge face pair"
                );
                let ends = fields["m_firstAndLastEdgePnts"]
                    .as_array()
                    .context("edge endpoints")?;
                let middle = fields["m_interiorEdgePnts"]
                    .as_array()
                    .context("interior stations")?;
                ensure!(
                    ends.len() == 2 && middle.len() <= MAX_STATIONS,
                    "edge point budget"
                );
                station_count += middle.len() + 2;
                ensure!(station_count <= MAX_STATIONS, "carrier point budget");
                let stations = ends[..1]
                    .iter()
                    .chain(middle)
                    .chain(&ends[1..])
                    .map(|sample| point(&sample["uv"][side]).map(|uv| plane.xyz(uv)))
                    .collect::<Result<Vec<_>>>()?;
                ensure!(
                    edges.entry(edge).or_default().sides[side]
                        .replace((face, stations))
                        .is_none(),
                    "nonunique edge incidence"
                );
            }
            rings.push(ring);
        }
        ensure!(
            !rings.is_empty() && planes.insert(face, plane).is_none(),
            "empty or duplicate face"
        );
        faces.push((face, rings));
    }

    let mut contacts = BTreeMap::<End, Vec<End>>::new();
    let mut oriented = Vec::new();
    for (face, rings) in faces {
        let mut face_rings = Vec::new();
        for raw in rings {
            let mut directions =
                (0..2).filter_map(|start| oriented_ring(&raw, face, &edges, start));
            let ring = directions.next().context("disconnected planar ring")?;
            ensure!(directions.next().is_none(), "ambiguous ring orientation");
            for (&(edge, start), &next) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let end = (edge, 1 - start);
                contacts.entry(end).or_default().push(next);
                contacts.entry(next).or_default().push(end);
            }
            face_rings.push(ring);
        }
        oriented.push((face, face_rings));
    }

    let mut corners = BTreeMap::new();
    let mut witnessed = false;
    for &root in contacts.keys() {
        if corners.contains_key(&root) {
            continue;
        }
        let mut pending = vec![root];
        let mut group = BTreeSet::new();
        while let Some(end) = pending.pop() {
            if group.insert(end) {
                ensure!(
                    group.len() <= 16 && contacts[&end].len() == 2,
                    "nonmanifold source corner"
                );
                pending.extend(contacts[&end].iter().copied());
            }
        }
        let (position, repaired) =
            corner(&group.iter().copied().collect::<Vec<_>>(), &edges, &planes)?;
        witnessed |= repaired;
        corners.extend(group.into_iter().map(|end| (end, position)));
    }
    ensure!(witnessed, "no witnessed planar trim gap");

    let mut shared = BTreeMap::new();
    for (edge, sides) in edges {
        let [Some((left, a)), Some((right, b))] = sides.sides else {
            anyhow::bail!("unpaired carrier edge");
        };
        ensure!(left != right && a.len() == b.len(), "invalid edge pairing");
        let start = corners[&(edge, 0)];
        let end = corners[&(edge, 1)];
        for points in [&a, &b] {
            for (i, next, corrected) in [(0, 1, start), (points.len() - 1, points.len() - 2, end)] {
                ensure!(
                    point_distance(points[i], corrected)
                        < 0.5 * point_distance(points[i], points[next]),
                    "correction would overtake the next stored station"
                );
            }
        }
        let mut stations = vec![start];
        for (&p, &q) in a[1..a.len() - 1].iter().zip(&b[1..b.len() - 1]) {
            ensure!(
                point_distance(p, q) <= AGREEMENT_FT,
                "stored planar edge sides disagree"
            );
            stations.push(p);
        }
        stations.push(end);
        shared.insert(edge, stations);
    }

    let mut meshes = Vec::new();
    let mut incidences = BTreeMap::<_, [usize; 2]>::new();
    for (face, rings) in oriented {
        let plane = &planes[&face];
        let mut canonical = BTreeMap::new();
        let mut uv_rings = Vec::new();
        for ring in rings {
            let mut uv_ring = Vec::new();
            for (edge, start) in ring {
                let points = &shared[&edge];
                for offset in 0..points.len() - 1 {
                    let xyz = points[if start == 0 {
                        offset
                    } else {
                        points.len() - 1 - offset
                    }];
                    let uv = plane.uv(xyz)?;
                    let old = canonical.insert(key(plane.xyz(uv)), xyz);
                    ensure!(old.is_none(), "repeated planar trim station");
                    uv_ring.push(uv);
                }
            }
            uv_rings.push(uv_ring);
        }
        let mut station_pairs_left = PLANAR_STATION_PAIR_BUDGET;
        let (vertices, triangles) = plane_mesh(
            &uv_rings,
            plane.orient,
            plane.origin,
            plane.x,
            plane.y,
            &mut 0,
            &mut station_pairs_left,
        )?;
        let vertices = vertices
            .iter()
            .map(|&p| {
                canonical
                    .get(&key(p))
                    .copied()
                    .context("missing canonical station")
            })
            .collect::<Result<Vec<_>>>()?;
        let normal = if plane.orient {
            plane.normal
        } else {
            plane.normal.map(|value| -value)
        };
        for triangle in &triangles {
            let [a, b, c] = triangle.map(|i| vertices[i as usize]);
            ensure!(
                dot(cross(diff(b, a), diff(c, a)), normal) > 1e-12,
                "collapsed or reversed triangle"
            );
            let [a, b, c] = [a, b, c].map(key);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                let counts = incidences.entry((from.min(to), from.max(to))).or_default();
                counts[usize::from(from > to)] += 1;
            }
        }
        let fields = &graph.objects[face].fields;
        meshes.push(FaceMesh {
            face_index: face,
            face_tag: fields["m_GInfo"]["m_tag"].as_i64().unwrap_or(-1),
            render_style_id: crate::native_metadata::identifier(&fields["m_renderStyleId"])
                .context("render style id")?,
            normals: vec![normal; vertices.len()],
            vertices,
            triangles,
            normal,
            analytic_surface: None,
            trim_uv: Vec::new(),
        });
    }
    ensure!(
        !incidences.is_empty() && incidences.values().all(|counts| *counts == [1, 1]),
        "repaired carrier is not closed and oriented"
    );
    Ok(meshes)
}
