//! A family instance as the whole of the ones nested in it (#2368), where
//! [`super::ExportOptions::nested_parts`] asks for it.
//!
//! Revit's own export writes each of them as an element of its own and doesn't say what it's
//! nested in, so an export doesn't either unless it's asked to. One that draws nothing itself
//! isn't in Revit's export at all (RE-557). Here it stays, with no body, for the parts it holds.

use super::IfcModel;
use super::entities::{IfcEntity, PropertyValue};
use crate::RevitFile;
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

/// The `BodySource` of an instance that draws nothing and is written for its parts.
const WITHOUT_BODY: &str = "none_nested_parts_only";

/// What [`attach`] did.
pub(super) struct NestedParts {
    /// The instances that others are nested in.
    pub wholes: usize,
    /// The instances nested in them.
    pub parts: usize,
}

/// Relates the family instances of `model` to the ones they are nested in. `draw_nothing`, the
/// elements that draw nothing by index, loses those that stay for their parts.
pub(super) fn attach(
    rf: &mut RevitFile,
    model: &mut IfcModel,
    draw_nothing: &mut BTreeSet<usize>,
) -> Result<NestedParts> {
    // An ElementId that two elements share names neither.
    let mut indices: BTreeMap<u64, Option<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        if let Some(id) = super::left_out::family_instance(entity) {
            indices
                .entry(id)
                .and_modify(|held| *held = None)
                .or_insert(Some(index));
        }
    }
    let outer = crate::native_nested_instances::outer_instances(
        rf,
        indices.keys().copied().collect::<BTreeSet<u64>>(),
    )?;
    let index_of = |id: &u64| indices.get(id).copied().flatten();
    // A panel of a curtain wall or a beam of a truss has its whole already.
    let mut whole_of = super::step_writer::aggregate_wholes(&model.entities);
    let mut parts_of: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (id, of) in &outer {
        let (Some(part), Some(whole)) = (index_of(id), index_of(of)) else {
            continue;
        };
        if whole_of.contains_key(&part) || wholes_above(&whole_of, whole).contains(&part) {
            continue;
        }
        whole_of.insert(part, whole);
        parts_of.entry(whole).or_default().push(part);
    }
    // What draws nothing stays for what it holds, however deep.
    let gone = super::left_out::gone(model, draw_nothing);
    let mut kept: BTreeSet<usize> = BTreeSet::new();
    for part in parts_of.values().flatten() {
        if !gone.contains(part) {
            kept.extend(wholes_above(&whole_of, *part));
        }
    }
    draw_nothing.retain(|index| !kept.contains(index));
    for index in gone.intersection(&kept) {
        take_body(&mut model.entities[*index]);
    }
    parts_of.retain(|whole, parts| {
        parts.retain(|part| !gone.contains(part) || kept.contains(part));
        !parts.is_empty() && (!gone.contains(whole) || kept.contains(whole))
    });
    move_rooms(model, &parts_of, &whole_of);
    let report = NestedParts {
        wholes: parts_of.len(),
        parts: parts_of.values().map(Vec::len).sum(),
    };
    for entity in &mut model.entities {
        if let IfcEntity::Aggregate { whole, parts } = entity {
            parts.extend(parts_of.remove(whole).unwrap_or_default());
        }
    }
    for (whole, parts) in parts_of {
        model.entities.push(IfcEntity::Aggregate { whole, parts });
    }
    Ok(report)
}

/// The whole of `part`, that whole's own whole and so on.
fn wholes_above(whole_of: &BTreeMap<usize, usize>, part: usize) -> BTreeSet<usize> {
    let mut above = BTreeSet::new();
    let mut at = part;
    while let Some(&whole) = whole_of.get(&at) {
        if !above.insert(whole) {
            break;
        }
        at = whole;
    }
    above
}

/// Leaves an element that draws nothing without its record's box.
fn take_body(entity: &mut IfcEntity) {
    let IfcEntity::BuildingElement {
        extrusion,
        solid_shape,
        representation_map_index,
        property_set: Some(set),
        ..
    } = entity
    else {
        return;
    };
    *extrusion = None;
    *solid_shape = None;
    *representation_map_index = None;
    set.properties
        .retain(|property| property.name != "SavedMeshRefusal");
    for property in &mut set.properties {
        if property.name == "BodySource" {
            property.value = PropertyValue::Text(WITHOUT_BODY.into());
        }
    }
}

/// A part reaches its room through its whole. The outermost whole takes the room of its parts
/// where it has none and they are all in one.
fn move_rooms(
    model: &mut IfcModel,
    parts_of: &BTreeMap<usize, Vec<usize>>,
    whole_of: &BTreeMap<usize, usize>,
) {
    let parts: BTreeSet<usize> = parts_of.values().flatten().copied().collect();
    let mut rooms_of: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let mut housed: BTreeSet<usize> = BTreeSet::new();
    for entity in &mut model.entities {
        let IfcEntity::SpaceContainment { space, elements } = entity else {
            continue;
        };
        for element in elements.iter().filter(|element| parts.contains(element)) {
            let outermost = wholes_above(whole_of, *element)
                .into_iter()
                .find(|whole| parts_of.contains_key(whole) && !whole_of.contains_key(whole));
            if let Some(whole) = outermost {
                rooms_of.entry(whole).or_default().insert(*space);
            }
        }
        elements.retain(|element| !parts.contains(element));
        housed.extend(elements.iter().copied());
    }
    for entity in &mut model.entities {
        if let IfcEntity::SpaceContainment { space, elements } = entity {
            let of_parts = rooms_of.iter().filter(|(whole, rooms)| {
                !housed.contains(whole) && rooms.len() == 1 && rooms.contains(space)
            });
            elements.extend(of_parts.map(|(whole, _)| *whole));
        }
    }
}
