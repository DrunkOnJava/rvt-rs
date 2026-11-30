//! #2186: which of the crack check's tests refuses a ramp flight's body, on the mesh the
//! exporter hands `body_volume`.
//!
//! FACT under test: `mesh_volume::cracked_mesh_volume` gives a body a volume only when, after
//! welding its vertices to a 1e-6 ft grid, no directed edge is used twice, at most 5,000 edges
//! are open, and every open edge is longer than the crack tolerance and covered end to end by
//! open edges running the other way within it. `tools/re/ramp_flight_volumes_vs_ifc.py`
//! replays those tests on IfcOpenShell's mesh of the written file, whose coordinates are
//! rounded to 0.000001 m and which held 11,400 triangles for BIM4LCA flight 1386050, where
//! rvt-rs's own mesh holds 11,684. This probe runs the same tests on rvt-rs's own mesh, before
//! anything is written, so the two can be told apart.
//!
//! For every `IfcRampFlight` the export writes with a triangulated body it prints:
//!   flight tag=<Tag> vertices=<n> triangles=<n> degenerate=<n> repeated=<n> open=<n>
//!     short_1e-5=<n> uncovered_1e-6=<n> uncovered_1e-5=<n> uncovered_1e-4=<n>
//! - `degenerate`: triangles two of whose corners weld to one point, which the check skips;
//! - `repeated`: directed edges used more than once (any refuses);
//! - `short_1e-5`: open edges no longer than 0.00001 ft (the check refuses those at its own
//!   tolerance);
//! - `uncovered_*`: open edges not covered end to end at that tolerance, in feet.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_2186_flight_crack_checks -- MODEL.rvt
//! ```
use anyhow::Result;
use rvt::RevitFile;
use rvt::ifc::entities::{BrepTriangle, IfcEntity, SolidShape};
use std::collections::HashMap;

const WELD_FEET: f64 = 1e-6;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The open edges no opposite open edge covers end to end within `crack` feet, as
/// `cracked_mesh_volume` tests them; an open edge no longer than `crack` counts as uncovered.
fn uncovered(points: &[[f64; 3]], open: &[(u32, u32)], crack: f64) -> usize {
    let mut count = 0;
    for &(from, to) in open {
        let (p, q) = (points[from as usize], points[to as usize]);
        let along = sub(q, p);
        let length = dot(along, along).sqrt();
        if length <= crack {
            count += 1;
            continue;
        }
        let unit = along.map(|c| c / length);
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for &(other_from, other_to) in open {
            let (a, b) = (points[other_from as usize], points[other_to as usize]);
            if dot(sub(a, b), unit) <= 0.0 {
                continue;
            }
            let off_line = |x: [f64; 3]| {
                let offset = sub(x, p);
                let t = dot(offset, unit);
                let gap = sub(offset, unit.map(|c| c * t));
                (t, dot(gap, gap).sqrt())
            };
            let ((ta, da), (tb, db)) = (off_line(a), off_line(b));
            if da > crack || db > crack {
                continue;
            }
            spans.push((ta.min(tb), ta.max(tb)));
        }
        spans.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut reached = 0.0_f64;
        for (start, end) in spans {
            if start > reached + crack {
                break;
            }
            reached = reached.max(end);
        }
        if reached < length - crack {
            count += 1;
        }
    }
    count
}

fn report(tag: &str, vertices: &[[f64; 3]], triangles: &[BrepTriangle]) {
    let mut welded: HashMap<[i64; 3], u32> = HashMap::new();
    let mut ids = Vec::with_capacity(vertices.len());
    let mut points: Vec<[f64; 3]> = Vec::new();
    for point in vertices {
        let key = point.map(|c| (c / WELD_FEET).round() as i64);
        let next = welded.len() as u32;
        let id = *welded.entry(key).or_insert(next);
        if id == next {
            points.push(*point);
        }
        ids.push(id);
    }
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    let mut degenerate = 0;
    for BrepTriangle(a, b, c) in triangles {
        let (ia, ib, ic) = (ids[*a as usize], ids[*b as usize], ids[*c as usize]);
        if ia == ib || ib == ic || ic == ia {
            degenerate += 1;
            continue;
        }
        for edge in [(ia, ib), (ib, ic), (ic, ia)] {
            *edges.entry(edge).or_insert(0) += 1;
        }
    }
    let repeated = edges.values().filter(|&&n| n > 1).count();
    let open: Vec<(u32, u32)> = edges
        .keys()
        .filter(|&&(f, t)| !edges.contains_key(&(t, f)))
        .copied()
        .collect();
    let short = open
        .iter()
        .filter(|&&(f, t)| {
            let d = sub(points[t as usize], points[f as usize]);
            dot(d, d).sqrt() <= 1e-5
        })
        .count();
    println!(
        "flight tag={tag} vertices={} triangles={} degenerate={degenerate} repeated={repeated} open={} short_1e-5={short} uncovered_1e-6={} uncovered_1e-5={} uncovered_1e-4={}",
        vertices.len(),
        triangles.len(),
        open.len(),
        uncovered(&points, &open, 1e-6),
        uncovered(&points, &open, 1e-5),
        uncovered(&points, &open, 1e-4),
    );
    let lengths: Vec<f64> = open
        .iter()
        .map(|&(f, t)| {
            let d = sub(points[t as usize], points[f as usize]);
            dot(d, d).sqrt()
        })
        .collect();
    let short: Vec<f64> = lengths.iter().copied().filter(|l| *l <= 1e-5).collect();
    let short_1e6 = lengths.iter().filter(|l| **l <= 1e-6).count();
    println!(
        "  short_lengths n={} min={:.3e} max={:.3e} sum={:.3e} no_longer_than_1e-6={short_1e6} total_open_length={:.6}",
        short.len(),
        short.iter().copied().fold(f64::INFINITY, f64::min),
        short.iter().copied().fold(0.0, f64::max),
        short.iter().sum::<f64>(),
        lengths.iter().sum::<f64>(),
    );
    closing_bound(vertices, triangles, &ids, &points, &open);
}

/// #2186: a bound on how far the open mesh's volume, summed from its vertices' centroid as
/// `cracked_mesh_volume` sums it, can lie from the volume of the closed body. The open edges
/// are traced into loops (each open edge used once); each loop is closed by a fan from its first
/// point. Adding those fan triangles closes the mesh, and each one moves the volume by its
/// tetrahedron to the centroid, at most its area times its distance from the centroid over
/// three, so the volumes differ by at most the fans' unsigned area times the farthest vertex's
/// distance over three. A vertex with more than one outgoing open edge is counted; a trace that
/// does not come back to its start is reported, as the loops are then not closed.
fn closing_bound(
    vertices: &[[f64; 3]],
    triangles: &[BrepTriangle],
    ids: &[u32],
    points: &[[f64; 3]],
    open: &[(u32, u32)],
) {
    let n = vertices.len().max(1) as f64;
    let mut centre = [0.0; 3];
    for v in vertices {
        for (total, coordinate) in centre.iter_mut().zip(v) {
            *total += coordinate / n;
        }
    }
    // As the rule sums it: on the welded points, the triangles two of whose corners weld to
    // one point left out.
    let mut volume = 0.0;
    for BrepTriangle(a, b, c) in triangles {
        let (ia, ib, ic) = (ids[*a as usize], ids[*b as usize], ids[*c as usize]);
        if ia == ib || ib == ic || ic == ia {
            continue;
        }
        let (a, b, c) = (
            sub(points[ia as usize], centre),
            sub(points[ib as usize], centre),
            sub(points[ic as usize], centre),
        );
        volume += dot(
            a,
            [
                b[1] * c[2] - b[2] * c[1],
                b[2] * c[0] - b[0] * c[2],
                b[0] * c[1] - b[1] * c[0],
            ],
        ) / 6.0;
    }
    let reach = points
        .iter()
        .map(|v| {
            let d = sub(*v, centre);
            dot(d, d).sqrt()
        })
        .fold(0.0_f64, f64::max);
    let mut outgoing: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, &(f, _)) in open.iter().enumerate() {
        outgoing.entry(f).or_default().push(i);
    }
    let branching = outgoing.values().filter(|v| v.len() > 1).count();
    let mut used = vec![false; open.len()];
    let (mut loops, mut unclosed, mut area, mut largest) = (0usize, 0usize, 0.0_f64, 0.0_f64);
    let mut ear_area = 0.0_f64;
    let mut floor_area = 0.0_f64;
    for start in 0..open.len() {
        if used[start] {
            continue;
        }
        let mut chain = vec![open[start].0];
        let mut at = start;
        let mut closed = false;
        loop {
            used[at] = true;
            let to = open[at].1;
            if to == chain[0] {
                closed = true;
                break;
            }
            chain.push(to);
            let next = outgoing
                .get(&to)
                .and_then(|list| list.iter().copied().find(|&i| !used[i]));
            match next {
                Some(i) => at = i,
                None => break,
            }
        }
        if !closed {
            unclosed += 1;
            continue;
        }
        loops += 1;
        let p0 = points[chain[0] as usize];
        let mut loop_area = 0.0;
        for pair in chain[1..].windows(2) {
            let (a, b) = (
                sub(points[pair[0] as usize], p0),
                sub(points[pair[1] as usize], p0),
            );
            let c = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            loop_area += dot(c, c).sqrt() / 2.0;
        }
        largest = largest.max(loop_area);
        area += loop_area;
        ear_area += ear_clip_area(points, &chain);
        floor_area += vector_area(points, &chain);
    }
    let bound = area * reach / 3.0;
    let ear_bound = ear_area * reach / 3.0;
    let floor_bound = floor_area * reach / 3.0;
    println!(
        "  floor (each loop's vector area) area_sqft={floor_area:.6e} bound_cuft={floor_bound:.6e} bound_relative={:.3e}",
        floor_bound / volume.abs().max(f64::MIN_POSITIVE)
    );
    println!(
        "  smallest_ear_patch area_sqft={ear_area:.6e} bound_cuft={ear_bound:.6e} bound_relative={:.3e}",
        ear_bound / volume.abs().max(f64::MIN_POSITIVE)
    );
    println!(
        "  closing loops={loops} unclosed={unclosed} branching_vertices={branching} area_sqft={area:.6e} largest_loop_sqft={largest:.6e} reach_ft={reach:.4} bound_cuft={bound:.6e} volume_cuft={volume:.6} bound_relative={:.3e}",
        bound / volume.abs().max(f64::MIN_POSITIVE)
    );
}

fn main() -> Result<()> {
    let path = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .ok_or_else(|| anyhow::anyhow!("usage: probe_2186_flight_crack_checks MODEL.rvt"))?;
    let mut rf = RevitFile::open(&path)?;
    let run = rvt::ifc::run_export(&mut rf, &rvt::ifc::ExportOptions::default())?;
    let mut flights = 0;
    for entity in &run.model.entities {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            solid_shape: Some(shape),
            ..
        } = entity
        else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IfcRampFlight") {
            continue;
        }
        let tag = type_guid.as_deref().unwrap_or("-");
        match shape {
            SolidShape::FacetedBrep {
                vertices_feet,
                triangles,
            }
            | SolidShape::TriangulatedFaceSet {
                vertices_feet,
                triangles,
            } => {
                flights += 1;
                report(tag, vertices_feet, triangles);
            }
            _ => println!("flight tag={tag} body=not-triangulated"),
        }
    }
    println!("total flights={flights}");
    Ok(())
}

/// The unsigned area of a patch closing one loop, cut one ear at a time, always the ear of
/// smallest area: where a loop is a slit, out along one side of an edge and back along the
/// other, this zips the two sides, where a fan from one point spans the edge's bow.
fn ear_clip_area(points: &[[f64; 3]], chain: &[u32]) -> f64 {
    let tri = |a: u32, b: u32, c: u32| {
        let (u, v) = (
            sub(points[b as usize], points[a as usize]),
            sub(points[c as usize], points[a as usize]),
        );
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        dot(n, n).sqrt() / 2.0
    };
    let mut ring: Vec<u32> = chain.to_vec();
    let mut total = 0.0;
    while ring.len() > 3 {
        let n = ring.len();
        let (best, area) = (0..n)
            .map(|i| (i, tri(ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n])))
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .unwrap_or((0, 0.0));
        total += area;
        ring.remove(best);
    }
    if ring.len() == 3 {
        total += tri(ring[0], ring[1], ring[2]);
    }
    total
}

/// The magnitude of a loop's vector area, half the sum of the cross products of its points
/// taken in turn: no patch that closes the loop has less unsigned area.
fn vector_area(points: &[[f64; 3]], chain: &[u32]) -> f64 {
    let mut total = [0.0_f64; 3];
    for (i, &a) in chain.iter().enumerate() {
        let (p, q) = (
            points[a as usize],
            points[chain[(i + 1) % chain.len()] as usize],
        );
        let c = [
            p[1] * q[2] - p[2] * q[1],
            p[2] * q[0] - p[0] * q[2],
            p[0] * q[1] - p[1] * q[0],
        ];
        for (t, x) in total.iter_mut().zip(c) {
            *t += x;
        }
    }
    dot(total, total).sqrt() / 2.0
}
