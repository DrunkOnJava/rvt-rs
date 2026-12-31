//! RE-538 follow-up: the fields of a duct or pipe system type record that
//! `src/ifc/revit_property_sets.rs` reads for `System Type`, `System
//! Classification` and `System Abbreviation`.
//!
//! FACT under test: on a real Revit project each `RbsHvacSystemType` /
//! `RbsPipingSystemType` record carries `SymbolInfo.m_name` (the system type
//! name), a root `m_basicSystemType` (the classification RE-538 measured) and
//! a root `m_abbreviation` (the abbreviation the export writes as `System
//! Abbreviation`). This probe prints those fields for every such record;
//! an absent or empty `m_abbreviation` is printed as `null`, which the
//! export counts in `revit_property_sets_systems.abbreviations_absent`.
//!
//! Output, one JSON object per line, no record cap:
//!   {"class":...,"element_id":...,"name":...,"basic_system_type":...,"abbreviation":...}
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_system_type_fields -- MODEL.rvt
//! ```

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let options = Options {
        selected_classes: ["RbsHvacSystemType", "RbsPipingSystemType"]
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
        let text = |value: Option<&Fv>| match value {
            Some(Fv::Str(value)) if !value.is_empty() => Some(value.to_string()),
            _ => None,
        };
        let name = graph
            .objects
            .iter()
            .find(|object| object.class_name == "SymbolInfo")
            .and_then(|symbol| text(symbol.fields.get("m_name")));
        let classification = fields.get("m_basicSystemType").and_then(Fv::as_i64);
        let abbreviation = fields
            .get("m_abbreviation")
            .and_then(|value| text(Some(value)));
        println!(
            "{{\"class\":\"{class}\",\"element_id\":{},\"name\":{},\"basic_system_type\":{},\"abbreviation\":{}}}",
            record.identity.element_id,
            serde_json::to_string(&name)?,
            classification.map_or("null".to_string(), |value| value.to_string()),
            serde_json::to_string(&abbreviation)?,
        );
        Ok(())
    })?;
    Ok(())
}
