//! #2110: whether a file's stairs, runs and their types set the IFC export
//! parameters that decide the predefined type Revit's IFC4 export writes.
//!
//! FACT under test: revit-ifc (CLEANROOM.md source 5;
//! `ExporterUtil.GetExportTypeFromTypeParameter` and
//! `GetIFCExportElementParameterInfo`) takes a stair or flight type's
//! predefined type from `IFC_EXPORT_PREDEFINEDTYPE_TYPE` and
//! `IFC_EXPORT_ELEMENT_TYPE_AS` on the Revit type, and an element's from
//! `IFC_EXPORT_PREDEFINEDTYPE` and `IFC_EXPORT_ELEMENT_AS`, before anything
//! else. A run's own style can give only an IFC4 flight type or `NOTDEFINED`
//! (`StairsExporter.GetValidatedStairFlightType`). On the reporter's Revit
//! 2027 model, three exports write 9 flight types and 7 stairs `USERDEFINED`
//! with an `ElementType` of `NOTDEFINED`, while Snowdon Towers' export writes
//! none. If CHL's types set one of those parameters, that is where the value
//! comes from.
//!
//! The parameters are read by the reader rvt-rs already has
//! (`partition_ifc_export_overrides::scan_export_parameters`, RE-45). Records of
//! class `Stairs` (on the MEP sample projects), `StairsElement`, `StairsRun`,
//! `StairsLanding`, `StairsType`, `StairsRunType` and `StairsLandingType` say
//! which elements to report.
//!
//! Output, one line per such record:
//!   record <id> <class> name=<type name, or -> export_as=<v|-> predefined=<v|->
//!     type_export_as=<v|-> type_predefined=<v|->
//! then `classes <class=count ...>`, `with_parameters <class=count ...>`
//! counting the records that set any of the four, and `file_owners` counting
//! every element of the file that sets one, by parameter.
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2110_stair_type_parameters -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::partition_ifc_export_overrides::scan_export_parameters;

const CLASSES: [&str; 7] = [
    "Stairs",
    "StairsElement",
    "StairsRun",
    "StairsLanding",
    "StairsType",
    "StairsRunType",
    "StairsLandingType",
];

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let parameters = scan_export_parameters(&mut rf, version, &declared)?;
    let selected_classes: BTreeSet<String> = CLASSES.iter().map(|c| c.to_string()).collect();
    let mut records: BTreeMap<u64, (String, String)> = BTreeMap::new();
    extract_graphs(
        &mut rf,
        &Options {
            selected_classes,
            ..Options::default()
        },
        |record| {
            let class = record.class_name.clone().unwrap_or_default();
            let name = record
                .graph
                .as_ref()
                .and_then(|graph| {
                    graph
                        .objects
                        .iter()
                        .find(|o| o.class_name == "SymbolInfo")
                        .and_then(|o| o.fields.get("m_name")?.as_str())
                })
                .unwrap_or("-")
                .to_string();
            records.insert(record.identity.element_id, (class, name));
            Ok(())
        },
    )?;
    let show = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".into());
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut with: BTreeMap<String, usize> = BTreeMap::new();
    for (id, (class, name)) in &records {
        *counts.entry(class.clone()).or_default() += 1;
        let set = u32::try_from(*id)
            .ok()
            .and_then(|id| parameters.get(&id))
            .cloned()
            .unwrap_or_default();
        let any = set.export_as.is_some()
            || set.predefined_type.is_some()
            || set.type_export_as.is_some()
            || set.type_predefined_type.is_some();
        if any {
            *with.entry(class.clone()).or_default() += 1;
        }
        println!(
            "record {id} {class} name={name} export_as={} predefined={} type_export_as={} type_predefined={}",
            show(&set.export_as),
            show(&set.predefined_type),
            show(&set.type_export_as),
            show(&set.type_predefined_type),
        );
    }
    let census = |map: &BTreeMap<String, usize>| {
        map.iter()
            .map(|(c, n)| format!("{c}={n}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    println!("classes {}", census(&counts));
    println!("with_parameters {}", census(&with));
    // Every element of the file the reader found a parameter on, so a stair
    // count of zero can be told from a reader that read nothing on this
    // release (RE-45 is measured on Revit 2024 and 2025 only).
    let count =
        |f: fn(&rvt::research::partition_ifc_export_overrides::ExportParameters) -> bool| {
            parameters.values().filter(|p| f(p)).count()
        };
    println!(
        "file_owners {} export_as={} predefined={} type_export_as={} type_predefined={}",
        parameters.len(),
        count(|p| p.export_as.is_some()),
        count(|p| p.predefined_type.is_some()),
        count(|p| p.type_export_as.is_some()),
        count(|p| p.type_predefined_type.is_some()),
    );
    Ok(())
}
