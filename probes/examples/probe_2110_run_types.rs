//! #2110: each stair run's `m_runType` as its treads give it, and whether
//! `native_stairs::native_run_shapes` gives the run a shape.
//!
//! FACT under test: which `m_runType` the runs carry whose flight types
//! Revit's export leaves `NOTDEFINED` (the BIM4LCA timber office, exported by
//! Revit 24.0.5), and the run of Autodesk's rac_basic sample that rvt-rs
//! types by flight type 141730, so that a Revit 2027 rule writing a
//! `NOTDEFINED` flight type as `USERDEFINED` can be narrowed to a measured
//! value. revit-ifc's `StairsExporter.GetValidatedStairFlightType` names a
//! winder run `WINDER` (CLEANROOM.md source 5), while rvt-rs writes every run
//! whose shape it does not read as `NOTDEFINED`.
//!
//! The run's own record is printed too: revit-ifc reads a flight's style
//! from the run (`StairsRun.StairsRunStyle`), not its treads, so each root
//! member holding an integer is listed, to find one that splits the
//! office's straight, spiral and `NOTDEFINED` runs.
//!
//! Output, per `StairsRun` record, then a count:
//!   run <id> treads <n> run_types <value,...|none> shape <run_type|none>
//!   root <id> <member>=<integer> ...
//!   object <id> <class> <path>=<integer> ...   (each object of the run's
//!     graph other than its treads, integers to two levels down)
//!   runs <n> with a shape <n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2110_run_types -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_stairs::native_run_shapes;

/// `prefix.member=value` for each integer in `value`, to `depth` levels.
fn integers(value: &Fv, prefix: &str, depth: usize, out: &mut Vec<String>) {
    if let Some(number) = value.as_i64() {
        out.push(format!("{prefix}={number}"));
        return;
    }
    if depth == 0 {
        return;
    }
    for (name, member) in value
        .as_object()
        .into_iter()
        .flat_map(|object| object.iter())
    {
        let path = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}.{name}")
        };
        integers(member, &path, depth - 1, out);
    }
}

/// A run's tread count and the `m_runType` values its treads give.
type Run = (usize, BTreeSet<Option<i64>>);

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: ["StairsRun".to_string()].into(),
        ..Options::default()
    };
    let mut runs: BTreeMap<u64, Run> = BTreeMap::new();
    let mut roots: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    let mut objects: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        if record.class_name.as_deref() != Some("StairsRun") {
            return Ok(());
        }
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let treads: Vec<&Fv> = graph
            .objects
            .iter()
            .filter(|o| o.class_name == "StairsTreadInfo")
            .map(|o| &o.fields)
            .collect();
        let values: BTreeSet<Option<i64>> = treads
            .iter()
            .map(|t| t.get("m_runType").and_then(Fv::as_i64))
            .collect();
        runs.insert(record.identity.element_id, (treads.len(), values));
        if let Some(root) = graph.objects.first() {
            let members: Vec<String> = root
                .fields
                .as_object()
                .into_iter()
                .flat_map(|object| object.iter())
                .filter_map(|(name, value)| Some(format!("{name}={}", value.as_i64()?)))
                .collect();
            roots.insert(record.identity.element_id, members);
        }
        let lines: Vec<String> = graph
            .objects
            .iter()
            .filter(|o| o.class_name != "StairsTreadInfo")
            .map(|o| {
                let mut found = Vec::new();
                integers(&o.fields, "", 3, &mut found);
                format!("{} {}", o.class_name, found.join(" "))
            })
            .collect();
        objects.insert(record.identity.element_id, lines);
        Ok(())
    })?;
    let ids: BTreeSet<u64> = runs.keys().copied().collect();
    let shapes = native_run_shapes(&mut rf, &ids)?;
    for (id, (treads, values)) in &runs {
        let values: Vec<String> = values
            .iter()
            .map(|value| match value {
                Some(value) => value.to_string(),
                None => "none".to_string(),
            })
            .collect();
        let shape = match shapes.get(id) {
            Some(shape) => shape.run_type.to_string(),
            None => "none".to_string(),
        };
        println!(
            "run {id} treads {treads} run_types {} shape {shape}",
            values.join(",")
        );
        if let Some(members) = roots.get(id) {
            println!("root {id} {}", members.join(" "));
        }
        for line in objects.get(id).into_iter().flatten() {
            println!("object {id} {line}");
        }
    }
    println!("runs {} with a shape {}", runs.len(), shapes.len());
    Ok(())
}
