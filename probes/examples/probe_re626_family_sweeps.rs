//! RE-626 (#156): of the sweeps real files hold, how many does `FormDocument::sweep`
//! read, why does it refuse the others, and do the ones it builds match the
//! mesh Revit saved for them?
//!
//! FACT under test: a `SweepElem` whose path (a sketch, or a `Path3d`
//! element's curve loops) is one planar chain of lines and arcs, and whose
//! profile is drawn in a plane across it, is the profile carried along the
//! path, mitred where two lines meet at an angle (`Sweep::solid`). A
//! profile sketch is stored in the family's coordinates where it stands; a
//! profile family's type holds its loops in the profile's own coordinates
//! (`m_arrProfileLoops`), placed by the sweep's `ProfileRefPlane`.
//!
//! The oracle is the sweep's own saved display geometry: its channel-103
//! `GElement` record, meshed by `native_saved_mesh`, as RE-327 holds an
//! extrusion to it (`sweep_mesh_agreement`, as RE-327's `mesh_agreement`): the volume within 1% and the chord
//! allowance, and the bounding box, every mesh vertex and samples of the
//! solid's surface within 0.01 ft.
//!
//! A `.rfa` is read from its own plain groups (`native_form_geometry`); any
//! other file is a project, whose loaded families' documents are read.
//!
//! Output, one record per line (differences and counts only, no coordinate,
//! area or volume of the model):
//!   file <file name> release <layout release>
//!   native: <error>
//!   sweep <document> <id> void <b> visible <v> path <sketch|3d>:L<n>A<n> <open|closed> profile <sketch|family>:L<n>A<n>
//!        mesh <complete|partial|none> [deficit_rel .. slack_rel .. bbox .. vertex .. surface ..] verdict <..>
//!   unbuilt <document> <id> <reason>
//!   tally <key> <n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re626_family_sweeps -- FILE.rfa|FILE.rvt

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::native_family_forms::family_records_in;
use rvt::research::native_form_geometry::{self, Curve3, FormDocument, sweep_mesh_agreement};
use rvt::research::native_parameters::{self, GraphLimits, ObjectGraph};
use rvt::research::native_saved_mesh;

type V3 = [f64; 3];

const WANTED: [&str; 7] = [
    "SweepElem",
    "Path3d",
    "FamilySymbol",
    "ProfileRefPlane",
    "CurveElem",
    "SketchPlane",
    "VarSketch",
];
const LIMITS: GraphLimits = GraphLimits {
    max_values: 2_000_000,
    max_objects: 2_000_000,
    max_depth: 128,
};
const MESH_LIMITS: GraphLimits = GraphLimits {
    max_values: 20_000_000,
    max_objects: 20_000_000,
    max_depth: 128,
};
/// How far the bounding box, a mesh vertex or a surface sample may be off, feet.
const TOLERANCE_FEET: f64 = 0.01;
/// How many `sweep` and `unbuilt` lines a file prints.
const LINES: usize = 400;

struct Run {
    document: FormDocument,
    graphics: BTreeMap<u64, ObjectGraph>,
}

fn standalone(rf: &mut RevitFile) -> Result<Vec<(String, Run)>> {
    let document = native_form_geometry::open(rf)?;
    let mut forms = FormDocument::default();
    native_form_geometry::walk(rf, &document, &[102], |entry| {
        let class = entry.class.unwrap_or("-");
        if !WANTED.contains(&class) {
            return Ok(());
        }
        if let Ok(graph) =
            native_parameters::decode_graph_with_limits(entry.body, &document.registry, &LIMITS)
        {
            forms.insert(entry.id, graph);
        }
        Ok(())
    })?;
    let wanted: BTreeSet<u64> = forms.sweep_ids().into_iter().collect();
    let mut graphics = BTreeMap::new();
    native_form_geometry::walk(rf, &document, &[103], |entry| {
        if entry.class != Some("GElement") || !wanted.contains(&entry.id) {
            return Ok(());
        }
        if let Ok(graph) = native_parameters::decode_graph_with_limits(
            entry.body,
            &document.registry,
            &MESH_LIMITS,
        ) {
            graphics.insert(entry.id, graph);
        }
        Ok(())
    })?;
    Ok(vec![(
        "document".to_string(),
        Run {
            document: forms,
            graphics,
        },
    )])
}

fn project(rf: &mut RevitFile) -> Result<Vec<(String, Run)>> {
    let options = Options {
        selected_classes: BTreeSet::from(["Family".to_string()]),
        releases: native_document::NATIVE_RELEASES,
        ..Options::default()
    };
    let mut families: BTreeSet<u64> = BTreeSet::new();
    native_document::extract_graphs(rf, &options, |record| {
        if record.graph.is_some() {
            families.insert(record.identity.element_id);
        }
        Ok(())
    })?;
    println!("families {}", families.len());
    let classes: BTreeSet<String> = WANTED.iter().map(|c| c.to_string()).collect();
    let records = family_records_in(
        rf,
        &families,
        &classes,
        &native_document::NATIVE_RELEASES,
        None,
    )?;
    let mut runs: BTreeMap<u64, Run> = BTreeMap::new();
    for (family, items) in records {
        let mut document = FormDocument::default();
        for (id, graph) in items {
            document.insert(id, graph);
        }
        if !document.sweep_ids().is_empty() {
            runs.insert(
                family,
                Run {
                    document,
                    graphics: BTreeMap::new(),
                },
            );
        }
    }
    println!("families-with-sweeps {}", runs.len());
    let with_forms: BTreeSet<u64> = runs.keys().copied().collect();
    let ids: BTreeSet<u64> = runs
        .values()
        .flat_map(|run| run.document.sweep_ids())
        .collect();
    let graphics = family_records_in(
        rf,
        &with_forms,
        &BTreeSet::from(["GElement".to_string()]),
        &native_document::NATIVE_RELEASES,
        Some(&ids),
    )?;
    for (family, items) in graphics {
        if let Some(run) = runs.get_mut(&family) {
            for (id, graph) in items {
                run.graphics.insert(id, graph);
            }
        }
    }
    Ok(runs
        .into_iter()
        .map(|(family, run)| (format!("family-{family}"), run))
        .collect())
}

fn bump(tally: &mut BTreeMap<String, usize>, key: impl Into<String>) {
    *tally.entry(key.into()).or_default() += 1;
}

/// A refusal with its digits written as `#`, so that reasons that differ only
/// in an id or a count are one tally.
fn reason(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_ascii_digit() { '#' } else { c })
        .take(120)
        .collect()
}

/// How many lines and arcs `curves` holds, as `L<n>A<n>`.
fn shape(curves: &[Curve3]) -> String {
    let lines = curves
        .iter()
        .filter(|c| matches!(c, Curve3::Line { .. }))
        .count();
    format!("L{lines}A{}", curves.len() - lines)
}

fn judge(label: &str, run: &Run, tally: &mut BTreeMap<String, usize>, lines: &mut usize) {
    for id in run.document.sweep_ids() {
        bump(tally, "sweeps");
        let built = run
            .document
            .sweep(id)
            .and_then(|sweep| sweep.solid().map(|solid| (sweep, solid)));
        let (sweep, solid) = match built {
            Ok(pair) => pair,
            Err(error) => {
                let why = reason(&error);
                bump(tally, format!("refused: {why}"));
                if *lines < LINES {
                    *lines += 1;
                    println!("unbuilt {label} {id} {why}");
                }
                continue;
            }
        };
        bump(tally, if sweep.cutting { "built void" } else { "built" });
        let meshes = run.graphics.get(&id).map(native_saved_mesh::graphics);
        let (state, verdict, detail) = match &meshes {
            None => ("none", "no saved mesh".to_string(), String::new()),
            Some(meshes) if meshes.primitives.is_empty() => {
                ("none", "no saved mesh".to_string(), String::new())
            }
            Some(meshes) if !meshes.diagnostics.is_empty() || meshes.unbounded_faces != 0 => {
                // The faces that did decode: are their vertices on the solid?
                let vertex = meshes
                    .primitives
                    .iter()
                    .flat_map(|primitive| primitive.vertices.iter())
                    .map(|v| solid.surface_distance(*v))
                    .fold(0.0, f64::max);
                let on = if vertex <= TOLERANCE_FEET {
                    "on"
                } else {
                    "off"
                };
                (
                    "partial",
                    format!("saved mesh partial, its vertices {on} the solid"),
                    format!(" vertex {vertex:.6}"),
                )
            }
            Some(meshes) => {
                let mut vertices: Vec<V3> = Vec::new();
                let mut triangles: Vec<[u32; 3]> = Vec::new();
                for primitive in &meshes.primitives {
                    let base = u32::try_from(vertices.len()).unwrap_or(u32::MAX);
                    vertices.extend(primitive.vertices.iter().copied());
                    triangles.extend(
                        primitive
                            .triangles
                            .iter()
                            .map(|t| [base + t[0], base + t[1], base + t[2]]),
                    );
                }
                let mut low = [f64::INFINITY; 3];
                let mut high = [f64::NEG_INFINITY; 3];
                for v in &vertices {
                    for k in 0..3 {
                        low[k] = low[k].min(v[k]);
                        high[k] = high[k].max(v[k]);
                    }
                }
                let (solid_low, solid_high) = solid.bounding_box();
                let bbox = (0..3)
                    .map(|k| {
                        (low[k] - solid_low[k])
                            .abs()
                            .max((high[k] - solid_high[k]).abs())
                    })
                    .fold(0.0, f64::max);
                match sweep_mesh_agreement(&solid, &vertices, &triangles) {
                    None => (
                        "complete",
                        "mesh too large to compare".to_string(),
                        String::new(),
                    ),
                    Some(a) => {
                        let ok = a.volume_agrees()
                            && bbox <= TOLERANCE_FEET
                            && a.vertex_max <= TOLERANCE_FEET
                            && a.surface_max <= TOLERANCE_FEET;
                        let v = a.mesh_volume.max(f64::MIN_POSITIVE);
                        (
                            "complete",
                            if ok {
                                "MATCH".to_string()
                            } else {
                                "DIFFER".to_string()
                            },
                            format!(
                                " deficit_rel {:.3e} slack_rel {:.3e} bbox {bbox:.6} vertex {:.6} surface {:.6}",
                                a.volume_deficit / v,
                                a.volume_slack / v,
                                a.vertex_max,
                                a.surface_max
                            ),
                        )
                    }
                }
            }
        };
        bump(tally, format!("built: {verdict}, {state} mesh"));
        let half_turn = std::f64::consts::PI + 1e-9;
        if sweep
            .path
            .iter()
            .any(|c| matches!(c, Curve3::Arc { start, end, .. } if (end - start).abs() > half_turn))
        {
            bump(
                tally,
                format!("built with an arc over half a turn: {verdict}"),
            );
        }
        bump(
            tally,
            format!(
                "built by profile: {}, {verdict}",
                if sweep.profile_family {
                    "family"
                } else {
                    "sketch"
                }
            ),
        );
        bump(
            tally,
            format!(
                "built by path: {} {}, {verdict}",
                if sweep.path_3d { "3d" } else { "sketch" },
                if shape(&sweep.path) == "L1A0" {
                    "one line"
                } else {
                    "several curves"
                }
            ),
        );
        if *lines < LINES {
            *lines += 1;
            println!(
                "sweep {label} {id} void {} visible {} path {}{} {} profile {}{} mesh {state}{detail} verdict {verdict}",
                sweep.cutting,
                sweep.visible.map_or("-".to_string(), |v| v.to_string()),
                if sweep.path_3d { "3d:" } else { "sketch:" },
                shape(&sweep.path),
                if solid.closed { "closed" } else { "open" },
                if sweep.profile_family {
                    "family:"
                } else {
                    "sketch:"
                },
                shape(&sweep.profile)
            );
        }
    }
}

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re626_family_sweeps FILE"))?;
    let mut rf = RevitFile::open(&path)?;
    let release = rf.layout_release()?;
    // The name only: a path names the machine's folders, which kept evidence must not.
    let name = std::path::Path::new(&path)
        .file_name()
        .map_or_else(|| path.clone(), |name| name.to_string_lossy().into_owned());
    println!("file {name} release {release}");
    let runs = if path.ends_with(".rfa") {
        standalone(&mut rf)
    } else {
        project(&mut rf)
    };
    let runs = match runs {
        Ok(runs) => runs,
        Err(error) => {
            println!("native: {error:#}");
            return Ok(());
        }
    };
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    let mut lines = 0usize;
    for (label, run) in &runs {
        judge(label, run, &mut tally, &mut lines);
    }
    for (key, n) in &tally {
        println!("tally {key} {n}");
    }
    Ok(())
}
