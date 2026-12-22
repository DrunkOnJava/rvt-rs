//! RE-545 FACT: a family instance's own record names the symbol that draws it, and Revit's
//! export writes one type object for each such symbol. An instance that keeps a copy of its
//! shape for itself has a type of its own.
//!
//! Prints, for each class of family instance rvt-rs exports, how many there are, how many
//! symbols draw them, how many of those are not the type itself and how many instances have
//! a shape of their own. Counts only. The type objects of an export are held to Revit's by
//! `tools/re/type_objects_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re545_type_symbols -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use rvt::research::native_instance_types::original_symbols;
use std::collections::{BTreeMap, BTreeSet};

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re545_type_symbols MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let mut classes: BTreeMap<u64, &str> = BTreeMap::new();
    for entity in &model.entities {
        if let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        {
            classes.extend(tag.parse().ok().map(|id| (id, ifc_type.as_str())));
        }
    }
    let drawn_by = original_symbols(&mut rf, &classes.keys().copied().collect())?;
    #[derive(Default)]
    struct Tally {
        instances: usize,
        own_shape: usize,
        symbols: BTreeSet<u64>,
        variants: BTreeSet<u64>,
    }
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    for (id, symbol) in &drawn_by {
        let tally = tallies.entry(classes[id]).or_default();
        tally.instances += 1;
        let Some(symbol) = *symbol else {
            tally.own_shape += 1;
            continue;
        };
        tally.symbols.insert(symbol);
        let its_type = u32::try_from(*id)
            .ok()
            .and_then(|id| model.element_type_ids.get(&id));
        if its_type.is_some_and(|its_type| u64::from(*its_type) != symbol) {
            tally.variants.insert(symbol);
        }
    }
    for (class, tally) in &tallies {
        println!(
            "{class}: {} family instances, {} with a shape of their own, {} symbols, {} of them variants of a type",
            tally.instances,
            tally.own_shape,
            tally.symbols.len(),
            tally.variants.len()
        );
    }
    Ok(())
}
