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
