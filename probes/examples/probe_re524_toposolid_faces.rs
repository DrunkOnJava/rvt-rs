//! RE-524: what keeps a toposolid's saved mesh from decoding whole.
//!
//! FACT: on the BIM4LCA terrain files 4 of 6 and 12 of 35 toposolids and sub-divisions
//! (concrete, office and housing) have no body, their saved graphics not decoding whole
//! (`SavedMeshRefusal`). Of the 120 ruled faces with a point for a profile, 117 run from
//! a spline to that point and 3 from an arc, and most of those printed cover only part
//! of the surface's `v` range, where RE-443 reads an arc over the whole of it; none runs
//! from a line. The other failures are edges whose two faces put a sample 1e-5 to 1e-3 ft
//! apart, and boundaries that do not close. For each toposolid the export writes this
//! prints what its saved graphics hold and, for the faces and edges that fail, the
//! numbers that decide whether a reader could take them:
//!
//! - `topo <id> faces=<n> <surface>=<n>.. refused=<why>`: the faces by surface class, and
//!   what the mesh reader says of the whole;
//! - `face <id> <face> <surface> <why>`: a face that does not mesh alone, up to 6 a
//!   toposolid, with a ruled one's envelope, its two profiles (a line's or an arc's ends)
//!   and its saved points;
//! - `edge <id> <classes> samples=<n> gap=<ft>`: up to 6 edges a toposolid whose two faces
//!   put a sample more than 1e-7 ft apart, the farthest first;
//! - `census`: the failing faces by surface, profiles and reason, and the edges by the two
//!   surfaces' classes and the decade of their gap, over the file.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re524_toposolid_faces -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::ifc::RvtDocExporter;
use rvt::ifc::entities::IfcEntity;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_parameters::ObjectGraph;
use rvt::research::native_parametric_surface::ParametricSurface;
use rvt::research::native_saved_mesh::{face, graphics_with_resolver_at_detail, pointer};

type Point = [f64; 3];

fn numbers<const N: usize>(v: &Fv) -> Option<[f64; N]> {
    let a = v.as_array()?;
    let mut out = [0.; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = a.get(i)?.as_f64()?;
    }
    Some(out)
}

fn shown(p: Point) -> String {
    format!("({:.4},{:.4},{:.4})", p[0], p[1], p[2])
}

fn surface_index(g: &ObjectGraph, fi: usize) -> Option<usize> {
    pointer(g, fi, &g.objects[fi].fields["m_pSurf"]).ok()?
}

/// The point a surface puts at its parameters, for the classes a toposolid holds.
fn point_at(g: &ObjectGraph, si: usize, uv: [f64; 2]) -> Option<Point> {
    let s = &g.objects[si];
    let plane = |origin: &str| -> Option<[Point; 3]> {
        Some([
            numbers(&s.fields[origin])?,
            numbers(&s.fields["m_xVec"])?,
            numbers(&s.fields["m_yVec"])?,
        ])
    };
    match s.class_name.as_str() {
        "Plane" => {
            let [o, x, y] = plane("m_origin")?;
            Some(std::array::from_fn(|k| o[k] + uv[0] * x[k] + uv[1] * y[k]))
        }
        "CylSurf" => {
            let [c, x, y] = plane("m_center")?;
            let z: Point = numbers(&s.fields["m_zVec"])?;
            let r = s.fields["m_radius"].as_f64()?;
            let (sin, cos) = uv[0].sin_cos();
            Some(std::array::from_fn(|k| {
                c[k] + r * (cos * x[k] + sin * y[k]) + uv[1] * z[k]
            }))
        }
        _ => ParametricSurface::read(g, si)
            .ok()?
            .evaluate(uv[0], uv[1])
            .ok(),
    }
}

/// A ruled surface's profile: its class, and a line's or an arc's two ends.
fn profile(g: &ObjectGraph, si: usize, field: &str) -> String {
    let Ok(target) = pointer(g, si, &g.objects[si].fields[field]) else {
        return "unresolved".into();
    };
    let Some(target) = target else {
        return "point".into();
    };
    let curve = &g.objects[target];
    let ends = numbers::<2>(&curve.fields["m_endParams"]);
    let line = match (
        curve.class_name.as_str(),
        numbers::<3>(&curve.fields["m_origin"]),
        numbers::<3>(&curve.fields["m_dirVec"]),
        ends,
    ) {
        ("GLine", Some(o), Some(d), Some(t)) => {
            let at = |t: f64| shown(std::array::from_fn(|k| o[k] + t * d[k]));
            format!("{}..{}", at(t[0]), at(t[1]))
        }
        _ => format!("{ends:?}"),
    };
    format!("{} {line}", curve.class_name)
}

fn ruled(g: &ObjectGraph, si: usize) -> String {
    let f = &g.objects[si].fields;
    let point = |name: &str| numbers::<3>(&f[name]).map_or("?".into(), shown);
    format!(
        "envelope={} profile1=[{}] profile2=[{}] point1={} point2={}",
        f["m_Envelope"]["m_corners"].to_json(),
        profile(g, si, "m_pProfileCurve1"),
        profile(g, si, "m_pProfileCurve2"),
        point("m_Point1"),
        point("m_Point2"),
    )
}

fn decade(d: f64) -> String {
    if d <= 0. {
        "0".into()
    } else {
        format!("1e{}", d.log10().ceil() as i32)
    }
}

/// The largest distance between where an edge's two faces put one of its samples.
fn edge_gap(g: &ObjectGraph, ei: usize) -> Option<(String, usize, f64)> {
    let edge = &g.objects[ei];
    let faces = edge.fields["m_pFace"].as_array()?;
    let [a, b] = faces else { return None };
    let side = |v: &Fv| surface_index(g, pointer(g, ei, v).ok()??);
    let surfaces = [side(a)?, side(b)?];
    let ends = edge.fields["m_firstAndLastEdgePnts"].as_array()?;
    let mut samples: Vec<&Fv> = ends.iter().take(1).collect();
    samples.extend(edge.fields["m_interiorEdgePnts"].as_array().unwrap_or(&[]));
    samples.extend(ends.iter().skip(1));
    let mut gap = 0f64;
    for sample in &samples {
        let at = |k: usize| point_at(g, surfaces[k], numbers(&sample["uv"][k])?);
        let (p, q) = (at(0)?, at(1)?);
        gap = gap.max((0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt());
    }
    let mut classes = surfaces.map(|si| g.objects[si].class_name.clone());
    classes.sort();
    Some((classes.join("+"), samples.len(), gap))
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re524_toposolid_faces MODEL.rvt");
    };
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let model = RvtDocExporter.export_with_diagnostics(&mut rf)?.model;
    let terrain: BTreeSet<u64> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                predefined_type: Some(kind),
                type_guid: Some(tag),
                ..
            } if ifc_type == "IFCGEOGRAPHICELEMENT" && kind == "TERRAIN" => tag.parse().ok(),
            _ => None,
        })
        .collect();
    println!("toposolids {}", terrain.len());
    let options = Options {
        selected_ids: terrain,
        channels: BTreeSet::from([103]),
        max_graph_values: 8_000_000,
        max_graph_objects: 1_000_000,
        ..Options::default()
    };
    let mut census: BTreeMap<String, usize> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        let Some(g) = record.graph.as_ref() else {
            println!(
                "topo {id} no graph: {}",
                record.diagnostic.as_deref().unwrap_or("-")
            );
            return Ok(());
        };
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        let mut failed = Vec::new();
        let mut edges = Vec::new();
        for (i, object) in g.objects.iter().enumerate() {
            if object.class_name == "Edge" {
                match edge_gap(g, i) {
                    Some((pair, samples, gap)) => {
                        *census
                            .entry(format!("edge {pair} gap={}", decade(gap)))
                            .or_default() += 1;
                        if gap > 1e-7 {
                            edges.push((gap, pair, samples));
                        }
                    }
                    None => *census.entry("edge unevaluated".into()).or_default() += 1,
                }
            }
            if object.class_name != "Face" {
                continue;
            }
            let Some(si) = surface_index(g, i) else {
                continue;
            };
            let class = g.objects[si].class_name.as_str();
            *classes.entry(class).or_default() += 1;
            if let Err(error) = face(g, i) {
                let why = format!("{error:#}");
                let shape = if class == "RuledSurf" {
                    ruled(g, si)
                } else {
                    String::new()
                };
                let profiles = if class == "RuledSurf" {
                    ["m_pProfileCurve1", "m_pProfileCurve2"]
                        .map(|f| {
                            let full = profile(g, si, f);
                            full.split(' ').next().unwrap_or("-").to_string()
                        })
                        .join("+")
                } else {
                    String::new()
                };
                *census
                    .entry(format!("face {class} [{profiles}] {why}"))
                    .or_default() += 1;
                failed.push(format!("face {id} {i} {class} {why} {shape}"));
            }
        }
        let whole = graphics_with_resolver_at_detail(g, &|_| None, 3);
        println!(
            "topo {id} faces={} {} refused={:?}",
            classes.values().sum::<usize>(),
            classes
                .iter()
                .map(|(class, n)| format!("{class}={n}"))
                .collect::<Vec<_>>()
                .join(" "),
            whole.diagnostics
        );
        for line in failed.iter().take(6) {
            println!("{line}");
        }
        edges.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (gap, pair, samples) in edges.iter().take(6) {
            println!("edge {id} {pair} samples={samples} gap={gap:.3e}");
        }
        Ok(())
    })?;
    for (key, n) in &census {
        println!("census {n} {key}");
    }
    Ok(())
}
