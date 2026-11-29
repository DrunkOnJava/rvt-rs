//! #2110: which text parameters a file's stair and flight types hold, to see
//! whether they set the predefined type Revit's IFC4 export writes on them.
//!
//! FACT under test: revit-ifc (CLEANROOM.md source 5;
//! `ExporterUtil.GetExportTypeFromTypeParameter` and
//! `GetIFCExportElementParameterInfo`) takes a stair or flight type's
//! predefined type from two parameters a user can set on the Revit type,
//! `IFC_EXPORT_PREDEFINEDTYPE_TYPE` and `IFC_EXPORT_ELEMENT_TYPE_AS`. On the
//! element, it reads `IFC_EXPORT_PREDEFINEDTYPE` and `IFC_EXPORT_ELEMENT_AS`
//! first. A run's own style can give only an IFC4 flight type or `NOTDEFINED`
//! (`StairsExporter.GetValidatedStairFlightType`). On the reporter's Revit
//! 2027 model, three exports write 9 flight types and 7 stairs `USERDEFINED`
//! with an `ElementType` of `NOTDEFINED`, and Snowdon Towers' export writes
//! none. If CHL's types hold one of those parameters, that is where the value
//! comes from. Which built-in id each parameter has in a file is not known
//! yet, so this prints every text parameter a record holds, with its id.
//!
//! Output, one line per record of a stair, run, landing or their types:
//!   record <id> <class> name=<type name, or -> text_params=<count>
//!   param <id> <parameter id> <value as JSON, cut at 200 characters>
//! and a last line `classes <class=count ...>`.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2110_stair_type_parameters -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{Options, extract_graphs};

const CLASSES: [&str; 6] = [
    "Stairs",
    "StairsRun",
    "StairsLanding",
    "StairsType",
    "StairsRunType",
    "StairsLandingType",
];

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let selected_classes: BTreeSet<String> = CLASSES.iter().map(|c| c.to_string()).collect();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    extract_graphs(
        &mut rf,
        &Options {
            selected_classes,
            ..Options::default()
        },
        |record| {
            let Some(graph) = record.graph.as_ref() else {
                return Ok(());
            };
            let id = record.identity.element_id;
            let class = record.class_name.clone().unwrap_or_default();
            *counts.entry(class.clone()).or_default() += 1;
            let name = graph
                .objects
                .iter()
                .find(|o| o.class_name == "SymbolInfo")
                .and_then(|o| o.fields.get("m_name")?.as_str())
                .unwrap_or("-")
                .to_string();
            let params: Vec<(i64, String)> = graph
                .objects
                .iter()
                .filter(|o| o.class_name == "ParamValueSetAString")
                .filter_map(|o| o.fields.get("m_paramSet")?.as_array())
                .flatten()
                .filter_map(|value| {
                    let param = value
                        .get("m_paramId")?
                        .get("m_id")?
                        .get("m_id64")?
                        .as_i64()?;
                    let text: String = value
                        .get("m_value")?
                        .to_string()
                        .chars()
                        .take(200)
                        .collect();
                    Some((param, text))
                })
                .collect();
            println!(
                "record {id} {class} name={name} text_params={}",
                params.len()
            );
            for (param, text) in params {
                println!("param {id} {param} {text}");
            }
            Ok(())
        },
    )?;
    let census: Vec<String> = counts.iter().map(|(c, n)| format!("{c}={n}")).collect();
    println!("classes {}", census.join(" "));
    Ok(())
}
