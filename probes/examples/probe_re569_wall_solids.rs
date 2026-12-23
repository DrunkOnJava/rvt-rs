//! #1046 (RE-569): the solids a wall's saved graphics hold, and what Revit's exporter would take
//! from each for the wall's quantities.
//!
//! FACT under test: revit-ifc's `PropertyUtil.CreateWallBaseQuantities` (CLEANROOM.md source 5)
//! goes through a wall's solids one by one. Of each it takes the area of its largest vertical
//! face, for `NetSideArea`, and the largest area inside the first loop of a vertical face, for
//! `GrossSideArea`, and adds them up. The saved graphics hold the same solids, one `Geometry`
//! object each, and each face's loops in the order the exporter gets them.
//! `tools/re/wall_solids_vs_ifc.py` holds both sums to Revit's own export.
//!
//! Output, one JSON object a line, model feet:
//!   {"id": <wall>, "partial": <anything not decoded>, "solids": [{"volume": <signed sum>,
//!    "closed": <every edge has its reverse once>, "faces": <count>,
//!    "vertical": [[<net area>, <first loop's area or null>], ...]}, ...], "z": [<low>, <high>]}
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re569_wall_solids -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_saved_mesh::Primitive;
use rvt::research::native_saved_scene::extract_at_detail;
use serde_json::json;

type Point = [f64; 3];

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Each triangle's corners, wound as its face's normals point.
fn triangles(face: &Primitive) -> Vec<[Point; 3]> {
    let at = |i: u32| face.vertices[i as usize];
    face.triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(at);
            let outward = face.normals.get(t[0] as usize).copied().unwrap_or_default();
            if dot(cross(sub(b, a), sub(c, a)), outward) < 0.0 {
                [a, c, b]
            } else {
                [a, b, c]
            }
        })
        .collect()
}

fn solid(faces: &[&Primitive]) -> serde_json::Value {
    let key = |p: Point| p.map(|v| (v * 1e6).round() as i64);
    let origin = faces[0].vertices.first().copied().unwrap_or_default();
    let mut volume = 0.0;
    let mut edges: HashMap<([i64; 3], [i64; 3]), u32> = HashMap::new();
    let mut vertical = Vec::new();
    for face in faces {
        let mut area = 0.0;
        for [a, b, c] in triangles(face) {
            let normal = cross(sub(b, a), sub(c, a));
            area += dot(normal, normal).sqrt() / 2.0;
            volume += dot(sub(a, origin), cross(sub(b, origin), sub(c, origin))) / 6.0;
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if key(from) != key(to) {
                    *edges.entry((key(from), key(to))).or_default() += 1;
                }
            }
        }
        if face.normals.iter().all(|normal| normal[2].abs() <= 1e-6) {
            vertical.push(json!([area, face.first_loop_area]));
        }
    }
    let closed = edges
        .iter()
        .all(|(&(from, to), &seen)| seen == 1 && edges.get(&(to, from)) == Some(&1));
    json!({"volume": volume, "closed": closed, "faces": faces.len(), "vertical": vertical})
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let mut walls: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["SWall".to_string(), "ArcWall".to_string()]),
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        walls.insert(record.identity.element_id);
        Ok(())
    })?;
    let options = Options {
        selected_ids: walls,
        releases: NATIVE_RELEASES,
        max_graph_values: 8_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(&mut rf, &options, 3)?;
    for element in &scene.elements {
        let meshes = &element.meshes;
        let mut solids: BTreeMap<(Option<u64>, usize), Vec<&Primitive>> = BTreeMap::new();
        for face in &meshes.primitives {
            solids
                .entry((face.source_owner_id, face.object_index))
                .or_default()
                .push(face);
        }
        let heights = || {
            meshes
                .primitives
                .iter()
                .flat_map(|face| face.vertices.iter())
        };
        let low = heights().map(|p| p[2]).fold(f64::INFINITY, f64::min);
        let high = heights().map(|p| p[2]).fold(f64::NEG_INFINITY, f64::max);
        println!(
            "{}",
            json!({
                "id": element.identity.element_id,
                "partial": !meshes.diagnostics.is_empty() || meshes.unbounded_faces > 0,
                "solids": solids.values().map(|faces| solid(faces)).collect::<Vec<_>>(),
                "z": [low, high],
            })
        );
    }
    Ok(())
}
