//! #2186: how far an open body's volume can lie from the closed body's, on the mesh the
//! exporter hands `mesh_volume::bounded_open_mesh_volume`, before anything is written.
//!
//! FACT under test: the rule welds a body's vertices to a 1e-6 ft grid, refuses an open body with
//! an edge used twice the same way, traces the open edges into loops (sorted, and at a point several open
//! edges leave, the one turning back most sharply on the edge it came in by), closes each loop
//! with its smallest ears, and gives the volume only when the patches' unsigned area times the
//! farthest vertex's distance from the centroid over three is within 1e-5 of the volume. This
//! probe runs those steps on every triangulated body the export writes, and for the ramp flights
//! also with the opposite choice at a branching point (the straightest), and with the floor no
//! patch can beat (each loop's vector area), so the choice can be judged.
//!
//! It prints, for each ramp flight:
//!   flight tag=<Tag> triangles=<n> degenerate=<n> repeated=<n> open=<n> loops=<n> branching=<n>
//!     sharpest_bound_relative=<r> straightest_bound_relative=<r> floor_relative=<r>
//!     volume_cuft=<v> reach_ft=<ft>
//! and for every triangulated body, one total:
//!   bodies triangulated=<n> closed=<n> closed_sharing=<n> closed_twice=<n> open_within=<n>
//!     open_refused=<n> refused_why=<..> nearest_within=<ratio> nearest_refused=<ratio>
//! where `open_within` would get a volume from the rule and `open_refused` would not.
//!
//! A closed body may use an edge more than once, if it does so as often each way, as solids that
//! touch along one do, and if each face has a solid behind it (RE-603, #2213). `closed_sharing`
//! counts those among `closed`, and `closed_twice` those of them with a triangle that's there
//! twice. The other bodies that use an edge more than once are refused as `uneven` (not as often
//! each way), `sharing_and_open`, `inside_out` (a face with nothing behind it: a part wound
//! inwards, or a sheet drawn from both sides) or `many_triangles` (more than the 5,000 that are
//! looked behind). A line `inside_out <class> <n>` follows for each class that has any.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_2186_flight_crack_checks -- MODEL.rvt
//! ```
use anyhow::Result;
use rvt::RevitFile;
use rvt::ifc::entities::{BrepTriangle, IfcEntity, SolidShape};
use std::collections::{BTreeMap, HashMap, HashSet};

const WELD_FEET: f64 = 1e-6;
const CLOSING_RELATIVE: f64 = 1e-5;
const MAX_OPEN_EDGES: usize = 5_000;
const BEHIND_FEET: f64 = 1e-4;
const MAX_FACES_LOOKED_BEHIND: usize = 5_000;

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The welded mesh as the rule builds it.
struct Welded {
    points: Vec<[f64; 3]>,
    /// The triangles' corners, but for those of degenerate ones.
    corners: Vec<[[f64; 3]; 3]>,
    signed_volume: f64,
    reach: f64,
    degenerate: usize,
    /// Edges used more than once one way.
    repeated: usize,
    /// Those of them that aren't used as often the other way.
    uneven: usize,
    /// Whether two triangles have the same corners and wind the same way.
    drawn_twice: bool,
    open: Vec<(u32, u32)>,
}

fn weld(vertices: &[[f64; 3]], triangles: &[BrepTriangle]) -> Welded {
    let mut welded: HashMap<[i64; 3], u32> = HashMap::new();
    let mut ids = Vec::with_capacity(vertices.len());
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut centre = [0.0; 3];
    for point in vertices {
        let key = point.map(|c| (c / WELD_FEET).round() as i64);
        let next = welded.len() as u32;
        let id = *welded.entry(key).or_insert(next);
        if id == next {
            points.push(*point);
        }
        ids.push(id);
        for (total, coordinate) in centre.iter_mut().zip(point) {
            *total += coordinate;
        }
    }
    let n = vertices.len().max(1) as f64;
    centre = centre.map(|sum| sum / n);
    let reach = points
        .iter()
        .map(|p| {
            let d = sub(*p, centre);
            dot(d, d).sqrt()
        })
        .fold(0.0_f64, f64::max);
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    let mut faces: HashSet<[u32; 3]> = HashSet::new();
    let mut corners = Vec::with_capacity(triangles.len());
    let mut drawn_twice = false;
    let (mut degenerate, mut sum) = (0, 0.0);
    for BrepTriangle(a, b, c) in triangles {
        let (ia, ib, ic) = (ids[*a as usize], ids[*b as usize], ids[*c as usize]);
        if ia == ib || ib == ic || ic == ia {
            degenerate += 1;
            continue;
        }
        for edge in [(ia, ib), (ib, ic), (ic, ia)] {
            *edges.entry(edge).or_insert(0) += 1;
        }
        let mut face = [ia, ib, ic];
        let first = (0..3).min_by_key(|&corner| face[corner]).unwrap_or(0);
        face.rotate_left(first);
        drawn_twice |= !faces.insert(face);
        corners.push([ia, ib, ic].map(|id| points[id as usize]));
        let at = |id: u32| sub(points[id as usize], centre);
        sum += dot(at(ia), cross(at(ib), at(ic)));
    }
    let repeated = edges.values().filter(|&&seen| seen != 1).count();
    let uneven = edges
        .iter()
        .filter(|&(&(f, t), seen)| *seen != 1 && edges.get(&(t, f)) != Some(seen))
        .count();
    let mut open: Vec<(u32, u32)> = edges
        .keys()
        .filter(|&&(f, t)| !edges.contains_key(&(t, f)))
        .copied()
        .collect();
    open.sort_unstable();
    Welded {
        points,
        corners,
        signed_volume: sum / 6.0,
        reach,
        degenerate,
        repeated,
        uneven,
        drawn_twice,
        open,
    }
}

/// Whether there's a solid right behind each triangle, as `mesh_volume::solid_behind_each_face`
/// has it: the surfaces go round a point there at least once.
fn solid_behind_each_face(w: &Welded) -> bool {
    let outward = w.signed_volume.signum();
    let length = |v: [f64; 3]| dot(v, v).sqrt();
    w.corners.iter().all(|&[a, b, c]| {
        let normal = cross(sub(b, a), sub(c, a));
        let twice_area = length(normal);
        let longest = length(sub(b, a))
            .max(length(sub(c, b)))
            .max(length(sub(a, c)));
        let inside = twice_area / (3.0 * longest);
        if inside.is_nan() || inside < 10.0 * WELD_FEET {
            return true;
        }
        let behind = outward * BEHIND_FEET.min(inside / 10.0) / twice_area;
        let point: [f64; 3] =
            std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0 - behind * normal[k]);
        let half_angles: f64 = w
            .corners
            .iter()
            .map(|corners| {
                let [a, b, c] = corners.map(|corner| sub(corner, point));
                let (la, lb, lc) = (length(a), length(b), length(c));
                let below = la * lb * lc + dot(a, b) * lc + dot(b, c) * la + dot(c, a) * lb;
                dot(a, cross(b, c)).atan2(below)
            })
            .sum();
        (outward * half_angles / (2.0 * std::f64::consts::PI)).round() >= 1.0
    })
}

/// The loops traced through the open edges, each edge once: at a point several leave, the
/// one turning back most sharply (`sharpest`) or going most nearly straight on (not
/// `sharpest`), the lower index on a tie. None where a trace does not come back to its start.
fn loops(w: &Welded, sharpest: bool) -> Option<(Vec<Vec<u32>>, usize)> {
    let mut outgoing: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for (index, &(from, _)) in w.open.iter().enumerate() {
        outgoing.entry(from).or_default().push(index);
    }
    let branching = outgoing.values().filter(|v| v.len() > 1).count();
    let mut used = vec![false; w.open.len()];
    let mut out = Vec::new();
    for start in 0..w.open.len() {
        if used[start] {
            continue;
        }
        let first = w.open[start].0;
        let mut ring = vec![first];
        let mut at = start;
        loop {
            used[at] = true;
            let to = w.open[at].1;
            if to == first {
                break;
            }
            ring.push(to);
            let inward = sub(w.points[to as usize], w.points[w.open[at].0 as usize]);
            let mut next = None;
            let mut best = f64::INFINITY;
            for &candidate in outgoing.get(&to)? {
                if used[candidate] {
                    continue;
                }
                let outward = sub(
                    w.points[w.open[candidate].1 as usize],
                    w.points[to as usize],
                );
                let lengths = (dot(inward, inward) * dot(outward, outward)).sqrt();
                let turn = if lengths > 0.0 {
                    dot(inward, outward) / lengths
                } else {
                    1.0
                };
                let key = if sharpest { turn } else { -turn };
                if key < best {
                    best = key;
                    next = Some(candidate);
                }
            }
            at = next?;
        }
        out.push(ring);
    }
    Some((out, branching))
}

fn triangle_area(points: &[[f64; 3]], a: u32, b: u32, c: u32) -> f64 {
    let n = cross(
        sub(points[b as usize], points[a as usize]),
        sub(points[c as usize], points[a as usize]),
    );
    dot(n, n).sqrt() / 2.0
}

/// A patch closing `ring`, cut one ear at a time, always the ear of smallest area.
fn smallest_ear_area(points: &[[f64; 3]], ring: &[u32]) -> f64 {
    let mut ring = ring.to_vec();
    let mut area = 0.0;
    while ring.len() > 3 {
        let n = ring.len();
        let mut best = (0, f64::INFINITY);
        for i in 0..n {
            let ear = triangle_area(points, ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            if ear < best.1 {
                best = (i, ear);
            }
        }
        area += best.1;
        ring.remove(best.0);
    }
    if let [a, b, c] = ring[..] {
        area += triangle_area(points, a, b, c);
    }
    area
}

/// The magnitude of a loop's vector area: no patch closing it has less unsigned area.
fn vector_area(points: &[[f64; 3]], ring: &[u32]) -> f64 {
    let mut total = [0.0_f64; 3];
    for (i, &a) in ring.iter().enumerate() {
        let c = cross(
            points[a as usize],
            points[ring[(i + 1) % ring.len()] as usize],
        );
        for (t, x) in total.iter_mut().zip(c) {
            *t += x;
        }
    }
    dot(total, total).sqrt() / 2.0
}

/// The bound relative to the volume, as the rule computes it, for one set of loops.
fn relative(w: &Welded, rings: &[Vec<u32>], area: impl Fn(&[[f64; 3]], &[u32]) -> f64) -> f64 {
    let patches: f64 = rings.iter().map(|r| area(&w.points, r)).sum();
    patches * w.reach / 3.0 / w.signed_volume.abs().max(f64::MIN_POSITIVE)
}

/// What the rule gives a body: Ok(None) closed, Ok(Some(ratio)) open with that bound,
/// Err(why) refused before the bound.
fn verdict(w: &Welded) -> std::result::Result<Option<f64>, &'static str> {
    if w.uneven > 0 {
        return Err("uneven");
    }
    if w.open.is_empty() {
        return if w.repeated == 0 {
            Ok(None)
        } else if w.corners.len() > MAX_FACES_LOOKED_BEHIND {
            Err("many_triangles")
        } else if solid_behind_each_face(w) {
            Ok(None)
        } else {
            Err("inside_out")
        };
    }
    if w.repeated > 0 {
        return Err("sharing_and_open");
    }
    if w.open.len() > MAX_OPEN_EDGES {
        return Err("over_cap");
    }
    let Some((rings, _)) = loops(w, true) else {
        return Err("unclosed");
    };
    Ok(Some(relative(w, &rings, smallest_ear_area)))
}

fn main() -> Result<()> {
    let path = std::env::args()
        .skip(1)
        .find(|a| !a.starts_with("--"))
        .ok_or_else(|| anyhow::anyhow!("usage: probe_2186_flight_crack_checks MODEL.rvt"))?;
    let mut rf = RevitFile::open(&path)?;
    let run = rvt::ifc::run_export(&mut rf, &rvt::ifc::ExportOptions::default())?;
    let (mut bodies, mut closed, mut within, mut refused_bound) = (0, 0, 0, 0);
    let (mut sharing, mut twice) = (0, 0);
    let mut inside_out: BTreeMap<&str, usize> = BTreeMap::new();
    let mut refused_why: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut nearest_within, mut nearest_refused) = (0.0_f64, f64::INFINITY);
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
        let (SolidShape::FacetedBrep {
            vertices_feet,
            triangles,
        }
        | SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }) = shape
        else {
            continue;
        };
        bodies += 1;
        let w = weld(vertices_feet, triangles);
        match verdict(&w) {
            Ok(None) => {
                closed += 1;
                sharing += usize::from(w.repeated > 0);
                twice += usize::from(w.repeated > 0 && w.drawn_twice);
            }
            Ok(Some(ratio)) if ratio <= CLOSING_RELATIVE => {
                within += 1;
                nearest_within = nearest_within.max(ratio);
            }
            Ok(Some(ratio)) => {
                refused_bound += 1;
                nearest_refused = nearest_refused.min(ratio);
            }
            Err(why) => {
                *refused_why.entry(why).or_insert(0) += 1;
                if why == "inside_out" {
                    *inside_out.entry(ifc_type.as_str()).or_insert(0) += 1;
                }
            }
        }
        if ifc_type.eq_ignore_ascii_case("IfcRampFlight") {
            let tag = type_guid.as_deref().unwrap_or("-");
            let (sharp, straight, floor, count, branching) =
                match (loops(&w, true), loops(&w, false)) {
                    (Some((s, branching)), Some((t, _))) => (
                        relative(&w, &s, smallest_ear_area),
                        relative(&w, &t, smallest_ear_area),
                        relative(&w, &s, vector_area),
                        s.len(),
                        branching,
                    ),
                    _ => (f64::NAN, f64::NAN, f64::NAN, 0, 0),
                };
            println!(
                "flight tag={tag} triangles={} degenerate={} repeated={} open={} loops={count} branching={branching} sharpest_bound_relative={sharp:.3e} straightest_bound_relative={straight:.3e} floor_relative={floor:.3e} volume_cuft={:.6} reach_ft={:.4}",
                triangles.len(),
                w.degenerate,
                w.repeated,
                w.open.len(),
                w.signed_volume.abs(),
                w.reach,
            );
        }
    }
    let why: Vec<String> = refused_why
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect();
    println!(
        "bodies triangulated={bodies} closed={closed} closed_sharing={sharing} closed_twice={twice} open_within={within} open_refused={} refused_why=bound:{refused_bound},{} nearest_within={nearest_within:.3e} nearest_refused={nearest_refused:.3e}",
        refused_bound + refused_why.values().sum::<usize>(),
        why.join(","),
    );
    for (class, bodies) in &inside_out {
        println!("inside_out {class} {bodies}");
    }
    Ok(())
}
