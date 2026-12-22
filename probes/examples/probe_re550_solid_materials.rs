//! RE-550 FACT: Revit's exports list for an element the material of each of its solids, and a
//! solid's is the one that covers the most area of its faces
//! (`BodyExporter.GetBestMaterialIdForGeometry` of revit-ifc, CLEANROOM.md source 5). Each face
//! of a saved body names its own in `m_renderStyleId`.
//!
//! It reads every family instance's body by itself, where the reader reads one for all that a
//! symbol draws, and counts where the two agree:
//!
//! - `instances <n> read=<n>`: the family instances, and those whose solids' materials are read;
//! - `by symbol same=<n> different=<n> missing=<n>`: the reader's against each one's own.
//!
//! With `--list`, one line per element read, tab-separated, with names, never for a held-out
//! model: `solids <ElementId> <none> <built in> <materials>`, where the second and third say
//! whether a solid has no material and whether one has only one of Revit's own.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re550_solid_materials -- model.rvt [--list]
//! ```

use std::collections::BTreeSet;

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_solid_materials::{solid_materials, solid_materials_of_each};
use rvt::research::partition_materials::material_records;

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        anyhow::bail!("usage: probe_re550_solid_materials MODEL.rvt [--list]");
    };
    let list = args.next().as_deref() == Some("--list");
    let mut rf = RevitFile::open(&path)?;
    let materials = material_records(&mut rf);
    let mut ids: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_fields: Some(|_| Some(&["m_id"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        ids.insert(record.identity.element_id);
        Ok(())
    })?;
    let by_symbol = solid_materials(&mut rf, &ids)?;
    let each: Vec<u64> = ids.iter().copied().collect();
    let own = solid_materials_of_each(&mut rf, &each)?;
    println!("instances {} read={}", ids.len(), own.len());
    let same = own
        .iter()
        .filter(|(id, own)| by_symbol.get(id) == Some(own));
    let missing = own.keys().filter(|id| !by_symbol.contains_key(id)).count();
    let same = same.count();
    println!(
        "by symbol same={same} different={} missing={missing}",
        own.len() - same - missing
    );
    if list {
        for (id, own) in &own {
            let mut names: Vec<String> = own
                .materials
                .iter()
                .map(|id| {
                    materials
                        .get(id)
                        .map_or_else(|| format!("?{id}"), |material| material.name.clone())
                })
                .collect();
            names.sort();
            names.dedup();
            println!(
                "solids\t{id}\t{}\t{}\t{}",
                u8::from(own.unset),
                u8::from(own.built_in),
                names.join("|")
            );
        }
    }
    Ok(())
}
