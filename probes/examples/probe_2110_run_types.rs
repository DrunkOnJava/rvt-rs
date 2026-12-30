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
//!   sketched-path <run id> <i> <class> from <x,y,z> to <x,y,z> (feet)   (each
//!     `m_oPathSegments` entry, resolved to its graph object; a `GLine`'s end
//!     points from its origin, direction and parameter range; a path chains end
//!     to end, which is what tells it from a boundary)
//!   run-stair <run id> stair <m_stairsId> cells <class,...|none> segments <n|->   (every
//!     run record, the stair it names and, for a sketched run, its path's
//!     segment count: the exporter counts a stair's runs, `Stairs.GetStairsRuns`)
//!   stair-record <stair id> <the StairsElement root's fields as JSON, first 1,500 characters>
//!   runs <n> with a shape <n>
//!   stair-type <stair id> runs <n> straight <n> landings <n> type <rvt-rs's name|none> unnamed <bool>
//!     (every stair a run names; `unnamed` is whether the export takes it for one the
//!     exporter leaves `NOTDEFINED`, `IfcModel::stairs_without_flights`)
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2110_run_types -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::ifc::Exporter;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::native_saved_mesh::pointer;
use rvt::research::native_stairs::{native_run_reads, stair_predefined_type};

/// A run's tread count, the `m_runType` values its treads give, and the
/// classes of the run cells its graph holds.
type Run = (usize, BTreeSet<Option<i64>>, Vec<String>);

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: ["StairsRun".to_string(), "StairsElement".to_string()].into(),
        ..Options::default()
    };
    let mut runs: BTreeMap<u64, Run> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        if record.class_name.as_deref() == Some("StairsElement") {
            if let Some(root) = record.graph.as_ref().and_then(|g| g.objects.first()) {
                let fields = serde_json::to_string(&root.fields).unwrap_or_default();
                let shown: String = fields.chars().take(1500).collect();
                println!("stair-record {} {shown}", record.identity.element_id);
            }
            return Ok(());
        }
        if record.class_name.as_deref() != Some("StairsRun") {
            return Ok(());
        }
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let stair = graph
            .objects
            .first()
            .and_then(|root| root.fields.get("m_stairsId"))
            .map(|value| {
                value
                    .get("m_id")
                    .and_then(|id| id.get("m_id64"))
                    .and_then(Fv::as_i64)
                    .map_or_else(
                        || serde_json::to_string(value).unwrap_or_default(),
                        |id| id.to_string(),
                    )
            })
            .unwrap_or_else(|| "-".into());
        let run_cells: Vec<&str> = graph
            .objects
            .iter()
            .filter(|o| o.class_name.ends_with("RunCell"))
            .map(|o| o.class_name.as_str())
            .collect();
        let segments = graph
            .objects
            .iter()
            .find(|o| o.class_name == "StairsSketchedRunCell")
            .and_then(|cell| cell.fields.get("m_oPathSegments"))
            .and_then(Fv::as_array)
            .map_or_else(|| "-".to_string(), |list| list.len().to_string());
        println!(
            "run-stair {} stair {stair} cells {} segments {segments}",
            record.identity.element_id,
            if run_cells.is_empty() {
                "none".to_string()
            } else {
                run_cells.join(",")
            }
        );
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
            for (index, object) in graph
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.class_name == "StairsSketchedRunCell")
            {
                let fields = serde_json::to_string(&object.fields).unwrap_or_default();
                let shown: String = fields.chars().take(2000).collect();
                println!("sketched-cell {} {shown}", record.identity.element_id);
                let segments = object
                    .fields
                    .get("m_oPathSegments")
                    .and_then(Fv::as_array)
                    .unwrap_or(&[]);
                for (i, segment) in segments.iter().enumerate() {
                    let Ok(Some(target)) = pointer(graph, index, segment) else {
                        println!(
                            "sketched-path {} {i} unresolved",
                            record.identity.element_id
                        );
                        continue;
                    };
                    let curve = &graph.objects[target];
                    let triple = |name: &str| -> Option<[f64; 3]> {
                        let values: Vec<f64> = curve
                            .fields
                            .get(name)?
                            .as_array()?
                            .iter()
                            .filter_map(Fv::as_f64)
                            .collect();
                        <[f64; 3]>::try_from(values).ok()
                    };
                    let range: Option<[f64; 2]> = curve
                        .fields
                        .get("m_endParams")
                        .and_then(Fv::as_array)
                        .and_then(|values| {
                            let values: Vec<f64> = values.iter().filter_map(Fv::as_f64).collect();
                            <[f64; 2]>::try_from(values).ok()
                        });
                    match (triple("m_origin"), triple("m_dirVec"), range) {
                        (Some(o), Some(d), Some([t0, t1])) if curve.class_name == "GLine" => {
                            let at = |t: f64| {
                                format!(
                                    "{:.4},{:.4},{:.4}",
                                    o[0] + d[0] * t,
                                    o[1] + d[1] * t,
                                    o[2] + d[2] * t
                                )
                            };
                            println!(
                                "sketched-path {} {i} GLine from {} to {}",
                                record.identity.element_id,
                                at(t0),
                                at(t1)
                            );
                        }
                        _ => println!(
                            "sketched-path {} {i} {} fields {}",
                            record.identity.element_id,
                            curve.class_name,
                            serde_json::to_string(&curve.fields)
                                .unwrap_or_default()
                                .chars()
                                .take(400)
                                .collect::<String>()
                        ),
                    }
                }
            }
        }
        runs.insert(record.identity.element_id, (treads.len(), values, cells));
        Ok(())
    })?;
    let ids: BTreeSet<u64> = runs.keys().copied().collect();
    let reads = native_run_reads(&mut rf, &ids)?;
    let shapes = &reads.shapes;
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
    if reads.parts_missing {
        println!("parts-missing: a run or landing record is not read");
    }
    let model = rvt::ifc::RvtDocExporter.export(&mut rf)?;
    for (stair, runs) in &reads.runs_of_stair {
        let landings = reads.landings_of_stair.get(stair).map_or(0, BTreeSet::len);
        let straight = runs.keys().filter(|id| reads.straight.contains(id)).count();
        let named = runs
            .keys()
            .map(|id| shapes.get(id).copied())
            .collect::<Option<Vec<_>>>()
            .and_then(|shapes| stair_predefined_type(&shapes, landings));
        let unnamed =
            u32::try_from(*stair).is_ok_and(|stair| model.stairs_without_flights.contains(&stair));
        println!(
            "stair-type {stair} runs {} straight {straight} landings {landings} type {} unnamed {unnamed}",
            runs.len(),
            named.unwrap_or("none")
        );
    }
    Ok(())
}
