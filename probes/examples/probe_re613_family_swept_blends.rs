//! RE-613 (#156): of the swept blends real files hold, how many does
//! `FormDocument::swept_blend` read, why does it refuse the others, and do
//! the ones it builds match the mesh Revit saved for them?
//!
//! FACT under test: a `SweptBlendElem` whose path is one line or one arc and
//! whose two profiles (sketches stored where they stand, or profile families'
//! types placed on their `ProfileRefPlane`, as RE-612 reads a sweep's) stand
//! across the path at its two ends, each one loop of the same curves, is the
//! first profile moved point by point to the second along the path
//! (`SweptBlend::solid`). Which curve of the second profile corresponds to
//! which of the first is not in the records the reader reads: the probe
//! judges the reader's pairing (the turn whose corresponding curves start
//! nearest each other) and also names every turn that would match.
//!
//! The oracle is the swept blend's own saved display geometry: its
//! channel-103 `GElement` record, meshed by `native_saved_mesh`
//! (`swept_blend_mesh_agreement`, as RE-327's `mesh_agreement`): the volume
//! within 0.01% and the chord allowance, and the bounding box, every mesh
//! vertex and samples of the solid's surface within 0.01 ft.
//!
//! Output, one record per line (differences and counts only, no coordinate,
//! area or volume of the model):
//!   file <file name> release <layout release>
//!   native: <error>
//!   blend <document> <id> void <b> visible <v> path <sketch|3d>:L<n>A<n> profiles <sketch|family>:L<n>A<n> <sketch|family>:L<n>A<n>
//!        pairs <n> turn <n> mesh <complete|partial|none> [deficit_rel .. slack_rel .. bbox .. vertex .. surface ..]
//!        verdict <..> rotations-matching <list|->
//!   unbuilt <document> <id> <reason>
//!   tally <key> <n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re613_family_swept_blends -- FILE.rfa|FILE.rvt

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use rvt::RevitFile;
use rvt::research::native_document::{self, Options};
use rvt::research::native_family_forms::family_records_in;
use rvt::research::native_form_geometry::{
    self, Curve3, FormDocument, SweptBlendSolid, swept_blend_mesh_agreement,
};
use rvt::research::native_parameters::{self, GraphLimits, ObjectGraph};
use rvt::research::native_saved_mesh;

type V3 = [f64; 3];

const WANTED: [&str; 7] = [
    "SweptBlendElem",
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
/// How many `blend` and `unbuilt` lines a file prints.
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
    let wanted: BTreeSet<u64> = forms.swept_blend_ids().into_iter().collect();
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
        if !document.swept_blend_ids().is_empty() {
            runs.insert(
                family,
                Run {
                    document,
                    graphics: BTreeMap::new(),
                },
            );
        }
    }
    println!("families-with-swept-blends {}", runs.len());
    let with_forms: BTreeSet<u64> = runs.keys().copied().collect();
    let ids: BTreeSet<u64> = runs
        .values()
        .flat_map(|run| run.document.swept_blend_ids())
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

/// A mesh's vertices and triangles, one index space.
fn flatten(meshes: &native_saved_mesh::GraphicsMeshes) -> (Vec<V3>, Vec<[u32; 3]>) {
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
    (vertices, triangles)
}

/// Whether `solid` matches the complete mesh, with the measures printed.
fn measure(
    solid: &SweptBlendSolid,
    vertices: &[V3],
    triangles: &[[u32; 3]],
) -> (Option<bool>, String) {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for v in vertices {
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
    match swept_blend_mesh_agreement(solid, vertices, triangles) {
        None => (None, " mesh too large to compare".to_string()),
        Some(a) => {
            let ok = a.volume_agrees()
                && bbox <= TOLERANCE_FEET
                && a.vertex_max <= TOLERANCE_FEET
                && a.surface_max <= TOLERANCE_FEET;
            let v = a.mesh_volume.max(f64::MIN_POSITIVE);
            (
                Some(ok),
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

fn judge(label: &str, run: &Run, tally: &mut BTreeMap<String, usize>, lines: &mut usize) {
    for id in run.document.swept_blend_ids() {
        bump(tally, "swept blends");
        let built = run
            .document
            .swept_blend(id)
            .and_then(|blend| blend.solid().map(|solid| (blend, solid)));
        let (blend, solid) = match built {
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
        bump(tally, if blend.cutting { "built void" } else { "built" });
        let count = solid.sections[0].len();
        let meshes = run.graphics.get(&id).map(native_saved_mesh::graphics);
        let (state, verdict, detail, matching) = match &meshes {
            None => (
                "none",
                "no saved mesh".to_string(),
                String::new(),
                String::new(),
            ),
            Some(meshes) if meshes.primitives.is_empty() => (
                "none",
                "no saved mesh".to_string(),
                String::new(),
                String::new(),
            ),
            Some(meshes) if !meshes.diagnostics.is_empty() || meshes.unbounded_faces != 0 => {
                // The faces that did decode: are their vertices on the solid?
                let (vertices, _) = flatten(meshes);
                let mut on_list = Vec::new();
                let mut vertex0 = 0.0;
                for k in 0..count {
                    let Ok(turned) = blend.solid_turned(k) else {
                        continue;
                    };
                    let worst = vertices
                        .iter()
                        .map(|v| turned.surface_distance(*v))
                        .fold(0.0, f64::max);
                    if k == solid.rotation {
                        vertex0 = worst;
                    }
                    if worst <= TOLERANCE_FEET {
                        on_list.push(k.to_string());
                    }
                }
                let on = if vertex0 <= TOLERANCE_FEET {
                    "on"
                } else {
                    "off"
                };
                (
                    "partial",
                    format!("saved mesh partial, its vertices {on} the solid"),
                    format!(" vertex {vertex0:.6}"),
                    on_list.join(","),
                )
            }
            Some(meshes) => {
                let (vertices, triangles) = flatten(meshes);
                let (ok, detail) = measure(&solid, &vertices, &triangles);
                let mut matching = Vec::new();
                for k in 0..count {
                    let Ok(turned) = blend.solid_turned(k) else {
                        continue;
                    };
                    if measure(&turned, &vertices, &triangles).0 == Some(true) {
                        matching.push(k.to_string());
                    }
                }
                let verdict = match ok {
                    None => "mesh too large to compare",
                    Some(true) => "MATCH",
                    Some(false) => "DIFFER",
                };
                ("complete", verdict.to_string(), detail, matching.join(","))
            }
        };
        bump(tally, format!("built: {verdict}, {state} mesh"));
        bump(
            tally,
            format!(
                "built by path: {} {}, {verdict}",
                if blend.path_3d { "3d" } else { "sketch" },
                shape(&blend.path)
            ),
        );
        if !matching.is_empty() || state != "none" {
            bump(
                tally,
                format!(
                    "rotations matching, {state} mesh: {}",
                    if matching.is_empty() {
                        "none".to_string()
                    } else if matching == solid.rotation.to_string() {
                        "the chosen turn only".to_string()
                    } else {
                        format!("{} of {count}", matching.split(',').count())
                    }
                ),
            );
        }
        if *lines < LINES {
            *lines += 1;
            let kind = |family: bool| if family { "family:" } else { "sketch:" };
            println!(
                "blend {label} {id} void {} visible {} path {}{} profiles {}{} {}{} pairs {} turn {} mesh {state}{detail} verdict {verdict} rotations-matching {}",
                blend.cutting,
                blend.visible.map_or("-".to_string(), |v| v.to_string()),
                if blend.path_3d { "3d:" } else { "sketch:" },
                shape(&blend.path),
                kind(blend.profile_ids[0].1),
                shape(&blend.profiles[0]),
                kind(blend.profile_ids[1].1),
                shape(&blend.profiles[1]),
                blend.vertex_pairs,
                solid.rotation,
                if matching.is_empty() { "-" } else { &matching },
            );
        }
    }
}

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("usage: probe_re613_family_swept_blends FILE"))?;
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
