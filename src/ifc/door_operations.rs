//! Which way each exported door opens, for its type object (RE-542).

use super::entities::{FillerSize, IfcEntity};
use crate::{RevitFile, native_door_operations};
use std::collections::BTreeMap;

/// Add an [`IfcEntity::DoorOperations`] for the doors of `entities` whose operation the
/// file tells; `sizes` holds their `OverallWidth`s. A file whose records don't read adds
/// nothing.
pub(super) fn attach(
    rf: &mut RevitFile,
    entities: &mut Vec<IfcEntity>,
    sizes: &BTreeMap<usize, FillerSize>,
) {
    let mut doors: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in entities.iter().enumerate() {
        if let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        {
            if ifc_type == "IFCDOOR" {
                if let Ok(id) = tag.parse() {
                    doors.entry(id).or_default().push(index);
                }
            }
        }
    }
    let widths = doors
        .iter()
        .map(|(id, indices)| {
            let width = indices.first().and_then(|index| sizes.get(index));
            (*id, width.map(|size| size.width_feet))
        })
        .collect();
    let found = native_door_operations::door_operations(rf, &widths).unwrap_or_default();
    let mut operations: Vec<(usize, String)> = found
        .iter()
        .flat_map(|(id, operation)| {
            doors[id]
                .iter()
                .map(move |index| (*index, (*operation).to_string()))
        })
        .collect();
    if !operations.is_empty() {
        operations.sort();
        entities.push(IfcEntity::DoorOperations { operations });
    }
}
