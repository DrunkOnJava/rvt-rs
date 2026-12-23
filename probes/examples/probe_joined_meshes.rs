//! RE-517: the mesh Revit saved for each wall and beam, beside the body the export draws (#1839).
//!
//! FACT under test: Revit cuts a wall or a beam back where it joins another element, and the
//! display mesh it saves for the element is the cut body. So where that mesh closes, its ends are
//! the ends of Revit's own export, also where the body rvt-rs builds from the element's line, its
//! joins and its record box ends somewhere else. It holds on 1,584 of 1,585 beams (RE-517). On walls
//! it holds for a wall of one layer; Revit's export often cuts the layers of a layered wall one by
//! one at a corner, where the mesh ends flat.
//!
//! A saved solid can also hold faces with no boundary loop, which no triangle comes from
//! (`GraphicsMeshes::unbounded_faces`). Whether such a face is a gap in the body or a face a join
//! took away whole is what `closed` says: the triangles are of the other faces alone, so a mesh that
//! closes with `loopless` faces left out had no gap where they were.
//!
//! Output, feet in the document's own frame, one line for each exported element:
//!
//!   joined <id> type=<IFCWALL|..> parts=<n> source=<BodySource|-> status=<status|none> why=<kind|->
//!     loopless=<n> empty_trim=<n> closed=<fine|coarse|no|-> volume=<ft3|-> z=<lo>,<hi>|-
//!     hull=<x,y;..>|- body_z=<lo>,<hi>|- body=<x,y;..>|- body_volume=<ft3|-> layers=<n> pieces=<n>
//!     ends=<a>,<b>|- sides=<s>|- section=<same|other|-> cut=<square|other|->
//!
//! The last four are for a beam that's drawn along its line where no mesh is read, held to that
//! body (RE-581): the share of its section that the mesh covers at each end, the least share of a
//! side, whether its width and height are the beam's, and whether both its ends are flat and square
//! to the line. They're the numbers the export goes by for a mesh that isn't closed.
//!
//! `layers` counts the layers of the element's material layer set, 0 where it has none, and `pieces`
//! the separate surfaces of the saved mesh. `parts` counts the exported entities with the element's Tag; `body` is the plan hull of them all
//! and `hull` that of the saved mesh. `body_volume` is what the exported body encloses, `-` where it
//! doesn't close or comes from a saved mesh: a hollow section drawn solid has its ends and faces right. `closed` is `fine` where, the triangles wound as their saved
//! normals point and their points welded at 1e-6 ft as the export's own quantities weld them, as many
//! run along every edge one way as the other, and `coarse` where they do welded at 1e-3 ft. `why` is
//! the mesh's first diagnostic, its digits masked. Then counts:
//!
//!   joined_total type=<..> closed=<..> loopless=<yes|no> elements=<n>
//!
//! `RVT_PROBE_TYPES` names other exported classes than walls and beams, comma separated.
//!
//! With a second argument it also writes every saved mesh and every exported body there, one JSON
//! object a line (`id`, `mesh` and `body`, each `v` points and `t` triangles): the shapes themselves,
//! for a model that may be looked at element by element.
//!
//! `tools/re/joined_meshes_vs_ifc.py` holds both bodies against Revit's export of the same save and
//! prints counts only.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_joined_meshes -- MODEL.rvt > joined.txt
//! ```

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::saved_meshes::beam_mesh_reading;
use rvt::ifc::{ExportOptions, IfcModel, SavedMeshChoice, run_export};
use rvt::research::native_document::Options;
use rvt::research::native_saved_mesh::GraphicsMeshes;
use rvt::research::native_saved_scene::extract_at_detail;

const DETAIL: i64 = 3;
const FINE_FEET: f64 = 1e-6;
const COARSE_FEET: f64 = 1e-3;
/// The `BodySource` of a beam drawn along its line.
const ALONG_LINE: &str = "partition_beam_axis";

type P3 = [f64; 3];

/// One element as the export draws it: its class, how many entities carry its Tag, where its body
/// comes from, and the points of its body.
#[derive(Default)]
struct Drawn {
    ifc_type: String,
    parts: usize,
    source: String,
    points: Vec<P3>,
    triangles: Vec<[usize; 3]>,
    layers: usize,
}

fn drawn(model: &IfcModel, types: &BTreeSet<String>) -> BTreeMap<u64, Drawn> {
    let mut out: BTreeMap<u64, Drawn> = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            property_set,
            location_feet,
            rotation_radians,
            material_layer_set_index,
            ..
        } = entity
        else {
            continue;
        };
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        let class = ifc_type.to_ascii_uppercase();
        if !types.contains(&class) {
            continue;
        }
        let one = out.entry(id).or_default();
        one.ifc_type = class;
        one.parts += 1;
        if let Some(text) = property_set
            .iter()
            .flat_map(|set| &set.properties)
            .find_map(|property| match &property.value {
                PropertyValue::Text(text) if property.name == "BodySource" => Some(text.clone()),
                _ => None,
            })
        {
            one.source = text;
        }
        if let Some(set) = material_layer_set_index.and_then(|i| model.material_layer_sets.get(i)) {
            one.layers = set.layers.len();
        }
        let placement = Placement::new(*location_feet, *rotation_radians);
        if let Some(mesh) = element_body(entity, &model.representation_maps).and_then(body_mesh) {
            let base = one.points.len();
            one.points
                .extend(mesh.vertices.iter().map(|p| placement.apply(*p)));
            one.triangles
                .extend(mesh.triangles.iter().map(|t| t.map(|i| base + i as usize)));
        }
    }
    out
}

fn turn(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// One side of the hull of `points`, given in order along it, without its last point.
fn side(points: impl Iterator<Item = [f64; 2]>) -> Vec<[f64; 2]> {
    let mut chain: Vec<[f64; 2]> = Vec::new();
    for p in points {
        while chain.len() >= 2 && turn(chain[chain.len() - 2], chain[chain.len() - 1], p) <= 0.0 {
            chain.pop();
        }
        chain.push(p);
    }
    chain.pop();
    chain
}

/// The convex hull in plan, counter-clockwise.
fn hull(points: &[P3]) -> Vec<[f64; 2]> {
    let mut points: Vec<[f64; 2]> = points
        .iter()
        .filter(|p| p.iter().all(|v| v.is_finite()))
        .map(|p| [p[0], p[1]])
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let mut hull = side(points.iter().copied());
    hull.extend(side(points.iter().rev().copied()));
    hull
}

/// The volume the triangles enclose where, their points welded at `weld` feet, as many of them run
/// along every edge one way as the other: one closed surface, or several that touch.
fn enclosed(points: &[P3], triangles: &[[usize; 3]], weld: f64) -> Option<f64> {
    let first = points.first()?;
    let mut welded: HashMap<[i64; 3], usize> = HashMap::new();
    let mut ids = Vec::with_capacity(points.len());
    for p in points {
        if !p.iter().all(|v| v.is_finite()) {
            return None;
        }
        let next = welded.len();
        ids.push(
            *welded
                .entry(p.map(|v| (v / weld).round() as i64))
                .or_insert(next),
        );
    }
    // Each edge from its lower point to its higher: the triangles that run along it that way, less
    // those that run back.
    let mut edges: HashMap<(usize, usize), i64> = HashMap::new();
    let mut volume = 0.0;
    for t in triangles {
        let [a, b, c] = t.map(|i| ids[i]);
        if a == b || b == c || c == a {
            continue;
        }
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((from.min(to), from.max(to))).or_default() +=
                if from < to { 1 } else { -1 };
        }
        let [p, q, r] = t.map(|i| [0, 1, 2].map(|k| points[i][k] - first[k]));
        volume += dot(p, cross(q, r));
    }
    let volume = volume.abs() / 6.0;
    (!edges.is_empty() && edges.values().all(|&n| n == 0) && volume > 0.0).then_some(volume)
}

/// How many separate surfaces the triangles make, their points welded at a thousandth of a foot.
fn pieces(points: &[P3], triangles: &[[usize; 3]]) -> usize {
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut welded: HashMap<[i64; 3], usize> = HashMap::new();
    let ids: Vec<usize> = points
        .iter()
        .map(|p| {
            let next = welded.len();
            *welded
                .entry(p.map(|v| (v / COARSE_FEET).round() as i64))
                .or_insert(next)
        })
        .collect();
    let mut parent: Vec<usize> = (0..welded.len()).collect();
    for t in triangles {
        let [a, b, c] = t.map(|i| ids[i]);
        for (from, to) in [(a, b), (b, c)] {
            let (x, y) = (root(&mut parent, from), root(&mut parent, to));
            parent[x] = y;
        }
    }
    let used: BTreeSet<usize> = triangles.iter().flatten().map(|&i| ids[i]).collect();
    let roots: BTreeSet<usize> = used.iter().map(|&i| root(&mut parent, i)).collect();
    roots.len()
}

fn shape(points: &[P3], triangles: &[[usize; 3]]) -> serde_json::Value {
    serde_json::json!({ "v": points, "t": triangles })
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The visible points and triangles of a saved mesh, each triangle wound as its saved normals
/// point: the triangles' own winding is not kept the same from one face to the next.
fn visible(meshes: &GraphicsMeshes) -> (Vec<P3>, Vec<[usize; 3]>) {
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for primitive in &meshes.primitives {
        if primitive.hidden || primitive.filtered {
            continue;
        }
        let base = points.len();
        points.extend_from_slice(&primitive.vertices);
        let known = primitive.normals.len() == primitive.vertices.len();
        for t in &primitive.triangles {
            let [a, mut b, mut c] = t.map(|i| i as usize);
            let at = |i: usize| primitive.vertices.get(i).copied();
            let (Some(p), Some(q), Some(r)) = (at(a), at(b), at(c)) else {
                continue;
            };
            if known {
                let less = |u: P3, v: P3| [u[0] - v[0], u[1] - v[1], u[2] - v[2]];
                let normal = cross(less(q, p), less(r, p));
                let outward = [a, b, c].iter().fold([0.0; 3], |sum, &i| {
                    let n = primitive.normals[i];
                    [sum[0] + n[0], sum[1] + n[1], sum[2] + n[2]]
                });
                if dot(normal, outward) < 0.0 {
                    std::mem::swap(&mut b, &mut c);
                }
            }
            triangles.push([base + a, base + b, base + c]);
        }
    }
    (points, triangles)
}

/// A diagnostic's last clause as one token, each run of digits one `#`.
fn kind(text: &str) -> String {
    let clause = text.rsplit(':').next().unwrap_or(text);
    let mut out = String::new();
    for c in clause.trim().chars().take(80) {
        let c = match c {
            '0'..='9' => '#',
            c if c.is_ascii_alphanumeric() || c == '.' => c,
            _ => '_',
        };
        if !(matches!(c, '#' | '_') && out.ends_with(c)) {
            out.push(c);
        }
    }
    if out.is_empty() {
        "unnamed".into()
    } else {
        out
    }
}

fn span(points: &[P3]) -> String {
    let (lo, hi) = points
        .iter()
        .map(|p| p[2])
        .filter(|z| z.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| {
            (lo.min(z), hi.max(z))
        });
    if lo <= hi {
        format!("{lo:.6},{hi:.6}")
    } else {
        "-".into()
    }
}

fn outline(points: &[P3]) -> String {
    let hull = hull(points);
    if hull.len() < 3 {
        return "-".into();
    }
    let corners: Vec<String> = hull
        .iter()
        .map(|p| format!("{:.6},{:.6}", p[0], p[1]))
        .collect();
    corners.join(";")
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_joined_meshes MODEL.rvt"))?;
    let types: BTreeSet<String> = std::env::var("RVT_PROBE_TYPES")
        .unwrap_or_else(|_| "IFCWALL,IFCBEAM".into())
        .split(',')
        .map(|name| name.trim().to_ascii_uppercase())
        .filter(|name| !name.is_empty())
        .collect();
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let elements = drawn(&model, &types);
    // The beams drawn along their lines, before any saved mesh is read. One whose body would be a
    // box is drawn from its mesh whatever this says, and that box is no section to hold it to.
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let lines = run_export(&mut rf, &options)?.model;
    let mut along_line: BTreeMap<u64, Option<&IfcEntity>> = BTreeMap::new();
    for entity in &lines.entities {
        if let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            property_set: Some(set),
            ..
        } = entity
        {
            let along = set.properties.iter().any(|property| {
                property.name == "BodySource"
                    && matches!(&property.value, PropertyValue::Text(text) if text == ALONG_LINE)
            });
            if let Some(id) = tag.parse::<u64>().ok().filter(|_| along) {
                // An element of several bodies has no one line.
                along_line
                    .entry(id)
                    .and_modify(|held| *held = None)
                    .or_insert(Some(entity));
            }
        }
    }
    let options = Options {
        selected_ids: elements.keys().copied().collect(),
        max_graph_values: 1_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let scene = extract_at_detail(&mut rf, &options, DETAIL)?;
    let mut saved = BTreeMap::new();
    for element in &scene.elements {
        saved.insert(element.id, element);
    }
    let mut shapes = match std::env::args().nth(2) {
        Some(out) => Some(std::io::BufWriter::new(std::fs::File::create(out)?)),
        None => None,
    };
    let mut totals: BTreeMap<(String, &str, bool), usize> = BTreeMap::new();
    for (id, one) in &elements {
        let element = saved.get(id);
        let (points, triangles) = element.map_or_else(Default::default, |e| visible(&e.meshes));
        let (closed, volume) = if triangles.is_empty() {
            ("-", None)
        } else if let Some(volume) = enclosed(&points, &triangles, FINE_FEET) {
            ("fine", Some(volume))
        } else if let Some(volume) = enclosed(&points, &triangles, COARSE_FEET) {
            ("coarse", Some(volume))
        } else {
            ("no", None)
        };
        let loopless = element.map_or(0, |e| e.meshes.unbounded_faces);
        let reading = element
            .and_then(|e| beam_mesh_reading((*along_line.get(id)?)?, &e.meshes.primitives))
            .map_or_else(
                || "ends=- sides=- section=- cut=-".to_string(),
                |of| {
                    format!(
                        "ends={:.4},{:.4} sides={:.4} section={} cut={}",
                        of.ends[0],
                        of.ends[1],
                        of.sides,
                        if of.same_section { "same" } else { "other" },
                        if of.square { "square" } else { "other" },
                    )
                },
            );
        println!(
            "joined {id} type={} parts={} source={} status={} why={} loopless={loopless} empty_trim={} closed={closed} volume={} z={} hull={} body_z={} body={} body_volume={} layers={} pieces={} {reading}",
            one.ifc_type,
            one.parts,
            if one.source.is_empty() {
                "-"
            } else {
                &one.source
            },
            element.map_or("none", |e| e.status.as_str()),
            element
                .and_then(|e| e.meshes.diagnostics.first())
                .map_or_else(|| "-".to_string(), |text| kind(text)),
            element.map_or(0, |e| e.meshes.empty_trim_faces),
            volume.map_or_else(|| "-".to_string(), |v| format!("{v:.6}")),
            span(&points),
            outline(&points),
            span(&one.points),
            outline(&one.points),
            // A body from a saved mesh has both sides of each face, which enclose nothing.
            enclosed(&one.points, &one.triangles, COARSE_FEET)
                .filter(|volume| *volume > FINE_FEET)
                .map_or_else(|| "-".to_string(), |v| format!("{v:.6}")),
            one.layers,
            pieces(&points, &triangles),
        );
        if let Some(out) = shapes.as_mut() {
            let line = serde_json::json!({
                "id": id,
                "mesh": shape(&points, &triangles),
                "body": shape(&one.points, &one.triangles),
            });
            writeln!(out, "{line}")?;
        }
        *totals
            .entry((one.ifc_type.clone(), closed, loopless > 0))
            .or_default() += 1;
    }
    for ((ifc_type, closed, loopless), count) in &totals {
        println!(
            "joined_total type={ifc_type} closed={closed} loopless={} elements={count}",
            if *loopless { "yes" } else { "no" }
        );
    }
    Ok(())
}
