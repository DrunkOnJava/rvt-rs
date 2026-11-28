//! #2112: which doors, windows and lamps does the saved-mesh pass give per-part transparency
//! runs, and from what?
//!
//! FACT: on Revit 2024 a saved part's render style is a material's ElementId, the file names its
//! materials by ElementId, and the model holds each one's transparency by name; an element whose
//! parts are of see-through and other materials gets runs. On the BIM4LCA office as built
//! (Measure 46196608771) 814 materials are named by id, 134 are see-through, and 385 elements get
//! runs: every door, window and lamp Revit's export draws with both a see-through and an opaque
//! style (73, 269 and 43). Verify with `-f nordic=true -f models=nordic-office-as-built -f
//! probe=probe_2112_part_runs`.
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
