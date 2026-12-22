//! RE-547 FACT: from Revit 2015 on each material's own `MaterialElem` record holds its name
//! and shading, and a family instance's own Structural Material, where it has one, takes the
//! place of its type's.
//!
//! Counts only, no name or value of the file:
//!
//! - `materials <n> shaded=<n>`: the materials read, and those with a colour;
//! - `types <n> structural=<n> foundations=<n>`: the family types placed, those that draw
//!   everything in their own Structural Material, and the wall foundation types;
//! - `instances <n> own=<n>`: the family instances of those last types, and those drawn in a
//!   Structural Material of their own.
//!
//! Each element's material is held to Revit's by `tools/re/element_materials_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re547_materials -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::research::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use rvt::research::native_instance_materials::{own_structural_materials, structural_types};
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
    let mut foundations: BTreeSet<u64> = BTreeSet::new();
    let options = Options {
        selected_classes: ["FamilyInstance", "ContFootingType"]
            .map(str::to_string)
            .into(),
        graph_fields: Some(|_| Some(&["m_id", "m_masterSymbolId"])),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let id = record.identity.element_id;
        if record.class_name.as_deref() == Some("ContFootingType") {
            foundations.insert(id);
            return Ok(());
        }
        let master = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first()?.fields.get("m_masterSymbolId"))
            .and_then(|id| {
                let id = id.get("m_id")?;
                id.get("m_id64").or_else(|| id.get("m_id"))?.as_u64()
            });
        type_of.extend(master.map(|master| (id, master)));
        Ok(())
    })?;
    let mut types: BTreeSet<u64> = type_of.values().copied().collect();
    let placed = types.len();
    types.extend(foundations);
    let found = structural_types(&mut rf, &types)?;
    println!(
        "types {placed} structural={} foundations={}",
        found.by_parameter.len(),
        found.foundations.len()
    );
    let instances: BTreeMap<u64, bool> = type_of
        .iter()
        .filter_map(|(id, master)| Some((*id, *found.by_parameter.get(master)?)))
        .collect();
    let ids: BTreeSet<u32> = materials.keys().copied().collect();
    let own = own_structural_materials(&mut rf, &instances, &ids)?;
    println!("instances {} own={}", instances.len(), own.len());
    Ok(())
}
