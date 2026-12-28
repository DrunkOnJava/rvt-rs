//! #2559 flight prototype probe: dump every legacy stair's run/tread summary.
//!
//! Read-only. Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2559_flights -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{self, NATIVE_RELEASES, Options};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut file = RevitFile::open(&path)?;

    let mut stairs: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    native_document::extract(
        &mut file,
        &Options {
            selected_classes: BTreeSet::from(["Stairs".to_string()]),
            releases: NATIVE_RELEASES,
            ..Default::default()
        },
        |record| {
            let id = record.identity.element_id;
            if let Some(graph) = record.graph.as_ref() {
                for o in &graph.objects {
                    if o.class_name != "Stairs" {
                        continue;
                    }
                    let value = serde_json::to_value(&o.fields)?;
                    if let Some(n) = value
                        .pointer("/m_stairsSymbolId/m_id/m_id")
                        .and_then(|v| v.as_u64())
                    {
                        stairs.entry(id).or_default().insert(n);
                    }
                }
            }
            Ok(())
        },
    )?;
    for (stair, symbols) in &stairs {
        for sym in symbols {
            native_document::extract(
                &mut file,
                &Options {
                    selected_ids: BTreeSet::from([*sym]),
                    releases: NATIVE_RELEASES,
                    ..Default::default()
                },
                |record| {
                    let Some(graph) = record.graph.as_ref() else {
                        return Ok(());
                    };
                    println!(
                        "==== stair {stair} symbol {sym} objects {}",
                        graph.objects.len()
                    );
                    for (oi, o) in graph.objects.iter().enumerate() {
                        if o.class_name == "StairsSym" {
                            let value = serde_json::to_value(&o.fields)?;
                            for field in [
                                "m_stairsRunInfoArr",
                                "m_stairsTreadInfoArr",
                                "m_treadRearOffset",
                                "m_savedHeight",
                            ] {
                                let text = serde_json::to_string(
                                    value.get(field).unwrap_or(&serde_json::Value::Null),
                                )?;
                                println!("  StairsSym.{field} = {}", &text[..text.len().min(700)]);
                            }
                        }
                        if o.class_name == "StairsRunInfo" {
                            let v = serde_json::to_value(&o.fields)?;
                            let pick = |k: &str| {
                                serde_json::to_string(v.get(k).unwrap_or(&serde_json::Value::Null))
                                    .unwrap_or_default()
                            };
                            println!(
                                "  run obj{oi}: firstRiser {} lastRiser {} runType {} origin {} start {} end {} riserDir {} runDirProj {} slope {} flipped {}",
                                pick("m_firstRiser"),
                                pick("m_lastRiser"),
                                pick("m_runType"),
                                pick("m_origin"),
                                pick("m_startLineEnds"),
                                pick("m_endLineEnds"),
                                pick("m_riserDir"),
                                pick("m_runDirProj"),
                                pick("m_slope"),
                                pick("m_flipped")
                            );
                        }
                        if o.class_name == "StairsTreadInfo" {
                            let v = serde_json::to_value(&o.fields)?;
                            let pick = |k: &str| {
                                serde_json::to_string(v.get(k).unwrap_or(&serde_json::Value::Null))
                                    .unwrap_or_default()
                            };
                            println!(
                                "  tread obj{oi}: runNum {} runType {} origin {} depth {} flipped {}",
                                pick("m_runNum"),
                                pick("m_runType"),
                                pick("m_origin"),
                                pick("m_actDepth"),
                                pick("m_flipped")
                            );
                        }
                    }
                    Ok(())
                },
            )?;
        }
    }
    Ok(())
}
