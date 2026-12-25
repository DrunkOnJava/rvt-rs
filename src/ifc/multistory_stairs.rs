//! A stair that repeats is written on each storey it stands on (#1977, RE-642).
//!
//! Revit has one stair for all of them. Its export writes the stair on its own Level and a copy,
//! with its own parts, on each further one. The file lists those Levels in the stair's own record
//! ([`crate::native_multistory_stairs`]). A copy is its original again, moved up or down by the
//! difference of the two Levels, and Revit's differs from its original in this and nothing else
//! (RE-463, RE-642):
//!
//! - the stair and each part but a railing take the name of the original with `:2` appended, a
//!   second copy `:3` and so on; all keep the original's `Tag`;
//! - the copy of the stair, of its flights and of its landings has no type object, and its
//!   stringers keep theirs;
//! - its flights' `PredefinedType` is `NOTDEFINED`;
//! - each `GlobalId` is a hash of the original's and the copy's number ([`copy_global_id`]).

use std::collections::BTreeMap;

use anyhow::Result;

use super::IfcModel;
use super::entities::{IfcEntity, Property, PropertySet, PropertyValue};
use crate::RevitFile;
use crate::native_multistory_stairs::RepeatedStair;

/// Property of a copy's record set: the ElementId of the stair it repeats.
pub(crate) const MULTISTORY_COPY_PROPERTY: &str = "MultistoryCopyOf";

/// Whether the element of `ifc_type` with the record set `set` is a copy of a
/// multistory stair that Revit's export gives no type object: the stair, its
/// flights and its landing. Its stringers keep their originals' type (30 of 30
/// on Snowdon Towers architectural, RE-463) and its railings have none either way.
pub(crate) fn copy_without_type_object(ifc_type: &str, set: Option<&PropertySet>) -> bool {
    !ifc_type.eq_ignore_ascii_case("IFCMEMBER")
        && set.is_some_and(|set| {
            set.properties
                .iter()
                .any(|property| property.name == MULTISTORY_COPY_PROPERTY)
        })
}

/// How far two elevations may differ for a Level to be a storey's, feet.
const ELEVATION_TOLERANCE_FEET: f64 = 1e-6;

/// The most entities the copies of a file may add. No building comes near it; a damaged file
/// could otherwise ask for more than memory holds.
const MOST_ENTITIES: usize = 1 << 20;

/// What the pass did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct MultistoryReport {
    /// Stairs that repeat.
    pub(crate) stairs: usize,
    /// Copies written.
    pub(crate) copies: usize,
    /// Entities those copies added to the model.
    pub(crate) entities: usize,
    /// Why a copy wasn't written, by reason, with how many.
    pub(crate) left_out: BTreeMap<&'static str, usize>,
}

/// The reasons [`MultistoryReport::left_out`] counts.
pub(crate) mod reason {
    /// A Level that the stair names isn't among the Level records.
    pub(crate) const LEVEL_NOT_READ: &str = "level_not_read";
    /// The stair isn't exported as a stair carried by parts.
    pub(crate) const STAIR_NOT_EXPORTED: &str = "stair_not_exported_with_parts";
    /// The Level the copy stands on is no storey of the export, and none is below it.
    pub(crate) const STOREY_NOT_FOUND: &str = "copy_level_is_no_storey";
    /// A part cannot be moved: it has no location, or the model keeps
    /// something about it by index that a copy would not carry, or it has no
    /// record set to carry the copy's mark where the writer needs the mark.
    pub(crate) const NOT_MOVABLE: &str = "stair_part_not_movable";
    /// The copies before it have added [`super::MOST_ENTITIES`].
    pub(crate) const BEYOND_LIMIT: &str = "copies_beyond_limit";
}

/// The parts of each aggregate of a model, by the index of its whole.
type PartsOf = BTreeMap<usize, Vec<usize>>;

/// The index of each stair of a model that parts carry, by ElementId.
type StairIndexes = BTreeMap<u64, usize>;

/// The aggregates of `model` and, among their wholes, the stairs.
fn stairs_carried_by_parts(model: &IfcModel) -> (PartsOf, StairIndexes) {
    let parts_of: PartsOf = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::Aggregate { whole, parts } => Some((*whole, parts.clone())),
            _ => None,
        })
        .collect();
    let mut stairs: StairIndexes = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type != "IFCSTAIR" || !parts_of.contains_key(&index) {
            continue;
        }
        if let Ok(id) = tag.parse::<u64>() {
            stairs.entry(id).or_insert(index);
        }
    }
    (parts_of, stairs)
}

/// The element that each one of a copied stair repeats, by index: the stair's and its parts',
/// which both stairs have in one order (RE-589). A copy names no material, as in Revit's export,
/// so what it's drawn in is its original's.
pub(super) fn originals(model: &IfcModel) -> BTreeMap<usize, usize> {
    let repeats = |index: usize| {
        let IfcEntity::BuildingElement {
            property_set: Some(set),
            ..
        } = model.entities.get(index)?
        else {
            return None;
        };
        set.properties
            .iter()
            .find_map(|property| match &property.value {
                PropertyValue::Integer(id) if property.name == MULTISTORY_COPY_PROPERTY => {
                    u64::try_from(*id).ok()
                }
                _ => None,
            })
    };
    let (parts_of, stairs) = stairs_carried_by_parts(model);
    let mut found = BTreeMap::new();
    for (&copy, parts) in &parts_of {
        let Some(&original) = repeats(copy).and_then(|id| stairs.get(&id)) else {
            continue;
        };
        let Some(repeated) = parts_of.get(&original) else {
            continue;
        };
        if original == copy || repeated.len() != parts.len() {
            continue;
        }
        found.insert(copy, original);
        found.extend(parts.iter().copied().zip(repeated.iter().copied()));
    }
    found
}

/// A Level's elevation in feet, and its storey in the model: its own where it is a building
/// story, and otherwise the nearest one below it, as for any element on it (RE-118).
type LevelAt = (f64, Option<usize>);

/// What the file says of the stairs that repeat, and its Levels by ElementId.
#[derive(Debug)]
pub(crate) struct MultistoryRead {
    stairs: Vec<RepeatedStair>,
    levels: BTreeMap<u64, LevelAt>,
}

/// Read the stairs of `rf` that repeat, for [`attach`]. `None`, and nothing read
/// from the file, where the model holds no stair carried by parts; `None` too where no
/// stair of the file repeats.
///
/// The export makes this read before the saved-graphics pass, while the handle
/// still holds the partitions' inflated copies: that pass lets them go, and a
/// read after it inflates the whole file again for these records alone (+408
/// MiB of peak and +1 s on Snowdon Towers architectural, Measure run
/// 43566139741 of the first version of this pass, #1977).
pub(crate) fn read(rf: &mut RevitFile, model: &IfcModel) -> Result<Option<MultistoryRead>> {
    if stairs_carried_by_parts(model).1.is_empty() {
        return Ok(None);
    }
    let stairs = crate::native_multistory_stairs::repeated_stairs(rf)?;
    if stairs.is_empty() {
        return Ok(None);
    }
    let release = rf.layout_release()?;
    let mut levels: BTreeMap<u64, LevelAt> = BTreeMap::new();
    let mut below = None;
    for level in crate::partition_level_records::recover_partition_levels(rf, release)? {
        if level.building_story != Some(false) {
            below = model.building_storeys.iter().position(|storey| {
                storey.name == level.name
                    && (storey.elevation_feet - level.elevation_feet).abs()
                        <= ELEVATION_TOLERANCE_FEET
            });
        }
        levels.insert(u64::from(level.element_id), (level.elevation_feet, below));
    }
    Ok(Some(MultistoryRead { stairs, levels }))
}

/// Write the copies of the stairs `read` found into `model`, as it
/// stands after the passes that give its stairs their bodies.
pub(crate) fn attach(model: &mut IfcModel, read: &MultistoryRead) -> MultistoryReport {
    let mut report = MultistoryReport {
        stairs: read.stairs.len(),
        ..MultistoryReport::default()
    };
    let (parts_of, stairs) = stairs_carried_by_parts(model);
    for repeated in &read.stairs {
        // Revit numbers the copies in the order of their Levels' ElementIds.
        for (number, level) in (2..).zip(&repeated.copies_on) {
            let mut copy = || {
                if report.entities >= MOST_ENTITIES {
                    return Err(reason::BEYOND_LIMIT);
                }
                let &whole = stairs
                    .get(&repeated.stair)
                    .ok_or(reason::STAIR_NOT_EXPORTED)?;
                let at = |id| read.levels.get(id).ok_or(reason::LEVEL_NOT_READ);
                let (&(base, _), &(elevation, storey)) = (at(&repeated.base_level)?, at(level)?);
                let place = Place {
                    number,
                    shift_feet: elevation - base,
                    storey: storey.ok_or(reason::STOREY_NOT_FOUND)?,
                };
                let parts = parts_of.get(&whole).map_or(&[][..], Vec::as_slice);
                copy_stair(model, whole, parts, &place, repeated.stair).ok_or(reason::NOT_MOVABLE)
            };
            match copy() {
                Ok(added) => {
                    report.copies += 1;
                    report.entities += added;
                }
                Err(reason) => *report.left_out.entry(reason).or_default() += 1,
            }
        }
    }
    report
}

/// Where a copy goes.
struct Place {
    /// Its number among the stairs that are one, the original being 1.
    number: usize,
    shift_feet: f64,
    storey: usize,
}

/// The GlobalId that Revit's exporter gives copy `number` of the element of `ifc_type` whose own
/// is `original`: a hash of the two (revit-ifc `StairsExporter.ExportMultistoryStair`,
/// `RailingExporter.CopyRailingHandle` and `GUIDUtil`, CLEANROOM.md source 5; only the keys'
/// wording is used). It counts the copies of a stair from 2, of a railing from 1 and of any
/// other part from 0.
fn copy_global_id(ifc_type: &str, original: &str, number: usize) -> Option<String> {
    let key = match ifc_type {
        "IFCSTAIR" => format!("{original}Sub-element:IfcStair Copy: {number}"),
        "IFCSTAIRFLIGHT" => format!("{original}Sub-element:IfcStairFlight: {}", number - 2),
        "IFCSLAB" => format!("{original}Sub-element:IfcSlab: {}", number - 2),
        "IFCMEMBER" => format!("{original}Sub-element:IfcMember: {}", number - 2),
        "IFCRAILING" => format!("IfcRailing:{}:{original}", number - 1),
        _ => return None,
    };
    Some(crate::revit_global_ids::hashed_global_id(&key))
}

/// Append the copy of the stair at `whole` and its `parts` at `place`, with the
/// property sets of each, and the aggregate that joins them. `original` is the
/// ElementId the copy repeats.
/// Returns how many entities were added, or `None` where a part cannot be
/// moved (the model is then left as it was).
fn copy_stair(
    model: &mut IfcModel,
    whole: usize,
    parts: &[usize],
    place: &Place,
    original: u64,
) -> Option<usize> {
    let originals: Vec<usize> = std::iter::once(whole)
        .chain(parts.iter().copied())
        .collect();
    // Something the model keeps by entity index, which a copy would not carry.
    if originals.iter().any(|index| {
        model.body_pieces.contains_key(index)
            || model
                .body_pieces
                .values()
                .any(|pieces| pieces.contains(index))
            || model.material_layer_usages.contains_key(index)
            || model.opening_cuts.contains_key(index)
            || model.filler_sizes.contains_key(index)
    }) {
        return None;
    }
    let mut moved: Vec<IfcEntity> = Vec::with_capacity(originals.len());
    let mut ids: Vec<Option<String>> = Vec::with_capacity(originals.len());
    for &index in &originals {
        let mut copy = model.entities.get(index)?.clone();
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            predefined_type,
            storey_index,
            location_feet,
            property_set,
            ..
        } = &mut copy
        else {
            return None;
        };
        let location = location_feet.as_mut()?;
        location[2] += place.shift_feet;
        *storey_index = Some(place.storey);
        if ifc_type.as_str() != "IFCRAILING" {
            name.push_str(&format!(":{}", place.number));
        }
        if ifc_type.as_str() == "IFCSTAIRFLIGHT" {
            *predefined_type = Some("NOTDEFINED".to_string());
        }
        // The mark is what keeps the writer from giving the copy of a stair, a
        // flight, a landing or a railing a type object, which Revit's export
        // doesn't; a stringer's copy keeps its original's, so it needs none.
        match property_set {
            Some(set) => set.properties.push(Property {
                name: MULTISTORY_COPY_PROPERTY.to_string(),
                value: PropertyValue::Integer(i64::try_from(original).ok()?),
            }),
            None if ifc_type.as_str() != "IFCMEMBER" => return None,
            None => {}
        }
        let own = model.global_ids.elements.get(&index);
        ids.push(own.and_then(|own| copy_global_id(ifc_type, own, place.number)));
        moved.push(copy);
    }
    let base = model.entities.len();
    for (offset, id) in ids.into_iter().enumerate() {
        if let Some(id) = id {
            model.global_ids.elements.insert(base + offset, id);
        }
    }
    let new_of: BTreeMap<usize, usize> = originals
        .iter()
        .enumerate()
        .map(|(offset, index)| (*index, base + offset))
        .collect();
    // The property sets the originals carry, for the copies.
    let sets: Vec<(usize, PropertySet)> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::ElementPropertySet { element, set } => {
                new_of.get(element).map(|new| (*new, set.clone()))
            }
            _ => None,
        })
        .collect();
    let added = moved.len() + 1 + sets.len();
    model.entities.extend(moved);
    model.entities.push(IfcEntity::Aggregate {
        whole: base,
        parts: (1..originals.len()).map(|offset| base + offset).collect(),
    });
    model.entities.extend(
        sets.into_iter()
            .map(|(element, set)| IfcEntity::ElementPropertySet { element, set }),
    );
    Some(added)
}
