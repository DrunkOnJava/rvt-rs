//! #2007 (RE-499): which ramps does Revit's export write as a container (an `IfcRamp` whose
//! `IfcRampFlight` part carries its body), and which as a plain `IfcRamp`?
//!
//! FACT: each `Ramp` record's run list (`m_runBdryMap`) tells them apart. A ramp with at least
//! one run, every run with both side boundaries set (`m_leftBdryId`, `m_rightBdryId` not -1), is
//! a container; a ramp with a run missing a side, or with no run, is plain. Verify on the
//! BIM4LCA office, its terrain model and housing (Measure, `-f nordic=true`) and Snowdon Towers
//! Architectural (`-f samples=true -f sample_years="2024 2024"`): the `ramp <id> run` rows
//! against Revit's export, which `tools/re/ramp_export_shape.py` prints beside them. 14 of 14:
//! containers 1440596, 1385462, 1385641, 1385926, 1386050, 1387294, 1347699, 832422 (two runs,
//! one flight in Revit's export) and 1501264; plain 1439414, 1465824 (right side unset), 1440087,
//! 1465840 (left side unset) and 1386524 (no run). The run list says which ramps are
//! containers, not how many flights each gets.
//!
//! Also prints every field of each `Ramp` record and reads its symbol and every record a Ramp
//! field names (type, levels): the earlier leads, none of which separates the two (#2007).
//!
//! Output, one model per run:
//!   ramp <ElementId> runs <n>
//!   ramp <ElementId> run <i> id <run> left <id|-1> right <id|-1> length <ft> landings [<ids>] landing_line_points <n>
//!   ramp <ElementId> symbol <ElementId>
//!   symbol <ramp ElementId> <symbol ElementId> record <class> objects <class>=<n> ...
//!   symbol <ramp ElementId> <symbol ElementId> field <object class> <name> <value, cut to 400>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2007_ramp_symbols -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{Options, extract_graphs};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let mut symbols: BTreeMap<u64, u64> = BTreeMap::new();
    // Every record a Ramp's own fields name, its type among them, read beside the symbols.
    let mut referred: BTreeMap<u64, u64> = BTreeMap::new();
    extract_graphs(
        &mut rf,
        &Options {
            selected_classes: BTreeSet::from(["Ramp".to_string()]),
            ..Options::default()
        },
        |record| {
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            for object in &graph.objects {
                if object.class_name != "Ramp" {
                    continue;
                }
                if let Some(fields) = object.fields.as_object() {
                    for (name, value) in fields {
                        let cut: String = value.to_string().chars().take(400).collect();
                        println!("ramp {} field {name} {cut}", record.identity.element_id);
                        // The run list is cut above on a ramp with landings: one whole row per run.
                        if name == "m_runBdryMap" {
                            let runs = value.as_array().unwrap_or_default();
                            println!("ramp {} runs {}", record.identity.element_id, runs.len());
                            let id = |v: &rvt::research::graph_value::Fv| {
                                v["m_id"]["m_id64"].as_i64().unwrap_or(i64::MIN)
                            };
                            for (i, run) in runs.iter().enumerate() {
                                let landings: Vec<String> = run["m_landingCenterLineIds"]
                                    .as_array()
                                    .unwrap_or_default()
                                    .iter()
                                    .map(|l| id(l).to_string())
                                    .collect();
                                println!(
                                    "ramp {} run {i} id {} left {} right {} length {} landings [{}] landing_line_points {}",
                                    record.identity.element_id,
                                    id(&run["m_runId"]),
                                    id(&run["m_leftBdryId"]),
                                    id(&run["m_rightBdryId"]),
                                    run["m_runLength"],
                                    landings.join(","),
                                    run["m_landingCenterLine"].as_array().map_or(0, <[_]>::len),
                                );
                            }
                        }
                        if let Some(id) = value["m_id"]["m_id64"]
                            .as_i64()
                            .and_then(|i| u64::try_from(i).ok())
                        {
                            referred.entry(id).or_insert(record.identity.element_id);
                        }
                    }
                }
                let symbol = object.fields["m_stairsSymbolId"]["m_id"]["m_id64"].as_i64();
                if let Some(symbol) = symbol.and_then(|s| u64::try_from(s).ok()) {
                    symbols.insert(record.identity.element_id, symbol);
                }
            }
            Ok(())
        },
    )?;
    for (ramp, symbol) in &symbols {
        println!("ramp {ramp} symbol {symbol}");
    }
    let mut owner: BTreeMap<u64, u64> = symbols.iter().map(|(r, s)| (*s, *r)).collect();
    for (id, ramp) in referred {
        owner.entry(id).or_insert(ramp);
    }
    if owner.is_empty() {
        return Ok(());
    }
    extract_graphs(
        &mut rf,
        &Options {
            selected_ids: owner.keys().copied().collect(),
            ..Options::default()
        },
        |record| {
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            let id = record.identity.element_id;
            let Some(ramp) = owner.get(&id) else {
                return Ok(());
            };
            let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
            for object in &graph.objects {
                *classes.entry(object.class_name.as_str()).or_default() += 1;
            }
            let census: Vec<String> = classes
                .iter()
                .map(|(name, count)| format!("{name}={count}"))
                .collect();
            let class = record.class_name.clone().unwrap_or_default();
            println!(
                "symbol {ramp} {id} record {class} objects {}",
                census.join(" ")
            );
            for object in &graph.objects {
                if let Some(fields) = object.fields.as_object() {
                    for (name, value) in fields {
                        let cut: String = value.to_string().chars().take(400).collect();
                        println!(
                            "symbol {ramp} {id} field {} {name} {cut}",
                            object.class_name
                        );
                    }
                }
            }
            Ok(())
        },
    )?;
    Ok(())
}
