//! #2112: why does the glass-part writer give no door, window or lamp its runs?
//!
//! FACT under test: the saved-mesh pass gives an element per-part transparency runs only when
//! the release is measured (2024), the file's materials are named by ElementId, the model holds
//! a transparency for a material of that name, and one of the element's parts names a
//! see-through one. This prints each link of that chain from a real export.
//!
//! Output, one model per run:
//!   release <n> | material names by id <n> | model materials <n>, with transparency <n>, see-through <n>
//!   see-through material <name> transparency <t>
//!   part runs <n> elements
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2112_part_runs -- MODEL.rvt

use rvt::RevitFile;
use rvt::ifc::{ExportOptions, run_export};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let release = rf.basic_file_info()?.version;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let names =
        rvt::research::partition_materials::scan_material_names(&mut rf, release, &declared)
            .unwrap_or_default();
    let run = run_export(&mut rf, &ExportOptions::default())?;
    let model = &run.model;
    let with = model
        .materials
        .iter()
        .filter(|m| m.transparency.is_some())
        .count();
    let clear: Vec<_> = model
        .materials
        .iter()
        .filter(|m| m.transparency.is_some_and(|t| t > 0.0))
        .collect();
    println!(
        "release {release} (model {:?}) | material names by id {} | model materials {}, with transparency {with}, see-through {}",
        model.global_ids.revit_version,
        names.len(),
        model.materials.len(),
        clear.len()
    );
    for m in clear.iter().take(20) {
        let named = names.values().any(|n| n == &m.name);
        println!(
            "see-through material {:?} transparency {:?} named by an id: {named}",
            m.name, m.transparency
        );
    }
    println!("part runs {} elements", model.part_transparencies.len());
    Ok(())
}
