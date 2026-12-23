//! RE-547 FACT: from Revit 2015 on each material's own `MaterialElem` record holds its name
//! and shading, and a wall foundation's type names its material in `m_renderStyleId`.
//!
//! Counts only, no name or value of the file, unless `--colons` asks for the materials whose
//! saved name has a colon:
//!
//! - `materials <n> shaded=<n>`: the materials read, and those with a colour;
//! - `declared <n>`: the `MaterialElem` records the file has, each of which should be read;
//! - `foundation types <n>`: the wall foundation types that name one of them;
//! - with `--colons`, `<id> saved "<name>" read "<name>"` of each material whose saved name has
//!   a colon. Revit gives a name from after its first colon, in its API (`Material.Name`) and
//!   in its IFC export.
//!
//! Each element's material is held to Revit's by `tools/re/element_materials_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re547_materials -- model.rvt [--colons]
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::partition_curtain_materials::foundation_type_materials;
use rvt::research::partition_materials::material_records;
use std::collections::BTreeSet;

fn main() -> anyhow::Result<()> {
    let (options, paths): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|arg| arg == "--colons");
    let [path] = paths.as_slice() else {
        anyhow::bail!("usage: probe_re547_materials MODEL.rvt [--colons]");
    };
    let colons = !options.is_empty();
    let mut rf = RevitFile::open_with_limits(path, rvt::cli::open_limits(None, None, true))?;
    let materials = material_records(&mut rf);
    let shaded = materials
        .values()
        .filter(|material| material.appearance.is_some())
        .count();
    println!("materials {} shaded={shaded}", materials.len());
    let mut declared: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["MaterialElem".to_string()]),
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        declared.insert(record.identity.element_id);
        Ok(())
    })?;
    println!("declared {}", declared.len());
    let ids: BTreeSet<u32> = materials.keys().copied().collect();
    let foundations = foundation_type_materials(&mut rf, &ids)?;
    println!("foundation types {}", foundations.len());
    for (id, material) in materials.iter().filter(|_| colons) {
        if material.saved_name.contains(':') {
            println!(
                "{id} saved {:?} read {:?}",
                material.saved_name, material.name
            );
        }
    }
    for stream in rf.unread_streams() {
        eprintln!("not read: {stream}");
    }
    Ok(())
}
