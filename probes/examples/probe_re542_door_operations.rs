//! RE-542 FACT: Revit's export takes a door type's `OperationType` from text on the type, or
//! else from the swing the type draws, as the first floor plan of its first door's Level
//! shows it.
//!
//! Prints a line for each exported door whose operation the file tells, its ElementId and
//! the operation, and then how many doors have each. Held to the operation of the same
//! door's `IfcDoorType` in Revit's own export by `tools/re/door_operations_vs_ifc.py`.
//!
//! ```text
//! cargo run --release -p rvt-probes --example probe_re542_door_operations -- model.rvt
//! ```

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re542_door_operations MODEL.rvt");
    };
    let mut rf = RevitFile::open(&path)?;
    let model = run_export(&mut rf, &ExportOptions::default())?.model;
    let mut operations = BTreeMap::new();
    for entity in &model.entities {
        if let IfcEntity::DoorOperations { operations: read } = entity {
            operations.extend(read.iter().map(|(index, said)| (*index, said.as_str())));
        }
    }
    let mut tally: BTreeMap<&str, usize> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        {
            if ifc_type == "IFCDOOR" {
                let said = operations.get(&index).copied().unwrap_or("not known");
                *tally.entry(said).or_default() += 1;
                println!("{tag} {said}");
            }
        }
    }
    println!("{tally:?}");
    Ok(())
}
