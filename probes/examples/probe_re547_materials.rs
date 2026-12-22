//! RE-547 FACT: from Revit 2015 on each material's own `MaterialElem` record holds its name
//! and shading, and a family instance's own Structural Material, where it has one, takes the
//! place of its type's.
//!
//! Counts only, no name or value of the file:
//!
//! - `materials <n> shaded=<n>`: the materials read, and those with a colour;
//! - `types <n> structural=<n>`: the family types placed, and those that draw everything in
//!   their own Structural Material;
//! - `instances <n> own=<n>`: the family instances of those last types, and those with a
//!   Structural Material of their own.
//!
//! Each element's material is held to Revit's by `tools/re/element_materials_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re547_materials -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_instance_materials::{
    own_structural_materials, structural_material_types,
};
use rvt::research::partition_materials::material_records;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re547_materials MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let materials = material_records(&mut rf);
    println!(
        "materials {} shaded={}",
        materials.len(),
        materials
            .values()
            .filter(|material| material.appearance.is_some())
            .count()
    );
    // The type each family instance is of.
    let mut type_of: BTreeMap<u64, u64> = BTreeMap::new();
    let options = Options {
        selected_classes: BTreeSet::from(["FamilyInstance".to_string()]),
        graph_fields: Some(|_| Some(&["m_id", "m_masterSymbolId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let master = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first()?.fields.get("m_masterSymbolId"))
            .and_then(|id| {
                let id = id.get("m_id")?;
                id.get("m_id64").or_else(|| id.get("m_id"))?.as_u64()
            });
        type_of.extend(master.map(|master| (record.identity.element_id, master)));
        Ok(())
    })?;
    let types: BTreeSet<u64> = type_of.values().copied().collect();
    let structural = structural_material_types(&mut rf, &types)?;
    println!("types {} structural={}", types.len(), structural.len());
    let instances: BTreeSet<u64> = type_of
        .iter()
        .filter(|(_, master)| structural.contains(master))
        .map(|(id, _)| *id)
        .collect();
    let own = own_structural_materials(&mut rf, &instances)?;
    println!("instances {} own={}", instances.len(), own.len());
    Ok(())
}
