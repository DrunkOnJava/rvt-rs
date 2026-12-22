//! RE-533 (#834): whether a duct or pipe system's flow is calculated, for telling when
//! Revit writes a port with no flow as `SOURCEANDSINK`.
//!
//! FACT under test: on Snowdon Towers HVAC every connector of a system with some flow
//! that has none itself is `SOURCEANDSINK` in Revit's export, whatever direction the file
//! saves for it, and on `rme_basic` it keeps its direction. The two may differ in what
//! their system types calculate (`RbsSystemType.m_calculationLevel`) or in the state of
//! the system (`RbsSystem.m_systemState`).
//!
//! Output, one JSON value per line, for a file that stays on the reader's machine:
//!   type <id> <root fields that are numbers>
//!   system <id> <type id> <root fields that are numbers>
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re533_flow_systems -- MODEL.rvt
//! ```

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

fn id_of(value: &Fv) -> Option<i64> {
    let id = value.get("m_id")?;
    id.get("m_id64").or_else(|| id.get("m_id"))?.as_i64()
}

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: [
            "RbsHvacSystem",
            "RbsPipingSystem",
            "RbsHvacSystemType",
            "RbsPipingSystemType",
        ]
        .map(String::from)
        .into(),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let Some(Fv::Object(fields)) = graph.objects.first().map(|root| &root.fields) else {
            return Ok(());
        };
        let numbers: Vec<String> = fields
            .iter()
            .filter(|(_, value)| value.is_number() || value.is_boolean())
            .map(|(name, value)| format!("{name:?}:{}", value.to_json()))
            .collect();
        let numbers = format!("{{{}}}", numbers.join(","));
        let id = record.identity.element_id;
        if class.ends_with("Type") {
            println!("type {id} {numbers}");
        } else {
            let kind = fields.get("m_typeId").and_then(id_of).unwrap_or(-1);
            println!("system {id} {kind} {numbers}");
        }
        Ok(())
    })?;
    Ok(())
}
