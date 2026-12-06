//! #2110: each stair run's style, as the class of the run cell its graph
//! holds, beside the `m_runType` its treads give and whether
//! `native_stairs::native_run_shapes` gives it a shape.
//!
//! FACT under test: a `StairsRun` record's graph holds one run cell, a
//! `StairsStraightRunCell`, `StairsSpiralRunCell`, `StairsSketchedRunCell` or
//! `StairsWinderRunCell`, and that class is the run's style, which revit-ifc
//! turns into the flight type's `PredefinedType` by name
//! (`StairsExporter.GetValidatedStairFlightType`, CLEANROOM.md source 5:
//! straight `STRAIGHT`, spiral `SPIRAL`, winder `WINDER`, sketched
//! `NOTDEFINED`). On the BIM4LCA timber office, the 28 runs Revit's export
//! writes `STRAIGHT` hold a straight cell, its one `SPIRAL` run a spiral cell
//! and its two `NOTDEFINED` runs a sketched cell. The treads' `m_runType`
//! does not give the style: those sketched runs' treads give 0, 1 and 2.
//! `tools/re/run_cells_vs_ifc.py` pairs each run with Revit's flight by Tag.
//!
//! Output, per `StairsRun` record, then a count:
//!   run <id> treads <n> run_types <value,...|none> shape <run_type|none> cells <class,...|none>
//!   sketched-objects <run id> <class:count ...>   (a run holding a sketched cell)
//!   sketched-cell <run id> <the cell's fields as JSON, first 2,000 characters>
//!   runs <n> with a shape <n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2110_run_types -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_stairs::native_run_shapes;

/// A run's tread count, the `m_runType` values its treads give, and the
/// classes of the run cells its graph holds.
type Run = (usize, BTreeSet<Option<i64>>, Vec<String>);

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: ["StairsRun".to_string()].into(),
        ..Options::default()
    };
    let mut runs: BTreeMap<u64, Run> = BTreeMap::new();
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
        let cells: Vec<String> = graph
            .objects
            .iter()
            .filter(|o| o.class_name.ends_with("RunCell"))
            .map(|o| o.class_name.clone())
            .collect();
        // What a sketched run's graph holds beside its cell, and the cell's
        // own fields: whether the run's path is there to read (#2110).
        if cells.iter().any(|c| c == "StairsSketchedRunCell") {
            let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
            for object in &graph.objects {
                *classes.entry(object.class_name.as_str()).or_default() += 1;
            }
            let listed: Vec<String> = classes.iter().map(|(c, n)| format!("{c}:{n}")).collect();
            println!(
                "sketched-objects {} {}",
                record.identity.element_id,
                listed.join(" ")
            );
            for object in graph
                .objects
                .iter()
                .filter(|o| o.class_name == "StairsSketchedRunCell")
            {
                let fields = serde_json::to_string(&object.fields).unwrap_or_default();
                let shown: String = fields.chars().take(2000).collect();
                println!("sketched-cell {} {shown}", record.identity.element_id);
            }
        }
        runs.insert(record.identity.element_id, (treads.len(), values, cells));
        Ok(())
    })?;
    let ids: BTreeSet<u64> = runs.keys().copied().collect();
    let shapes = native_run_shapes(&mut rf, &ids)?;
    for (id, (treads, values, cells)) in &runs {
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
        let cells = if cells.is_empty() {
            "none".to_string()
        } else {
            cells.join(",")
        };
        println!(
            "run {id} treads {treads} run_types {} shape {shape} cells {cells}",
            values.join(",")
        );
    }
    println!("runs {} with a shape {}", runs.len(), shapes.len());
    Ok(())
}
