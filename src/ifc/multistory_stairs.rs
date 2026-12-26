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
//!
//! A railing needn't stand on every storey of its stair, and its own drawing has it once for each
//! one it stands on, all in one element ([`one_storey`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ops::Range;
use std::sync::Arc;

use anyhow::Result;

use super::IfcModel;
use super::entities::{IfcEntity, Property, PropertySet, PropertyValue};
use crate::RevitFile;
use crate::native_graphics_traversal::Placed;
use crate::native_multistory_stairs::RepeatedStair;
use crate::native_saved_mesh::GraphicsMeshes;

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

/// By ElementId of a railing, how much higher each copy of its stair stands, feet: one list for
/// all the railings of a stair.
pub(crate) type RailingShifts = BTreeMap<u64, Arc<[f64]>>;

/// By ElementId of a railing, which of its stair's copies have it, counted from 0, or None where
/// its drawing isn't read or doesn't say.
pub(crate) type RailingCopies = BTreeMap<u64, Option<BTreeSet<usize>>>;

/// How far two elevations may differ for a Level to be a storey's, feet.
const ELEVATION_TOLERANCE_FEET: f64 = 1e-6;

/// How far a placed cell's origin may be off its cell, feet: the cell, its symbol and its
/// origin round to four places in the drawing.
const SAME_CELL_FEET: f64 = 1e-3;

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
    /// A railing whose drawing doesn't say on which storeys it stands, or isn't read.
    pub(crate) const RAILING_STOREYS_UNKNOWN: &str = "railing_storeys_unknown";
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
            // A whole with no parts isn't carried by any: a legacy sketch stair's copies
            // (#2559) are whole entities, and an empty aggregate would make the copy pass
            // take one for an original that has parts.
            IfcEntity::Aggregate { whole, parts } if !parts.is_empty() => {
                Some((*whole, parts.clone()))
            }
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
/// which both stairs have in one order (RE-589), a railing that isn't on every storey left out.
/// A copy names no material, as in Revit's export, so what it's drawn in is its original's.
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
        if original == copy {
            continue;
        }
        let railing = |index| railing_id(model, index);
        let mut left = repeated.iter().copied();
        let pairs: Option<Vec<(usize, usize)>> = parts
            .iter()
            .map(|&part| Some((part, left.find(|&one| railing(one) == railing(part))?)))
            .collect();
        found.insert(copy, original);
        found.extend(pairs.into_iter().flatten());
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

impl MultistoryRead {
    /// The railings of the stairs that repeat, by ElementId, and how much higher each copy of
    /// the stair stands, feet.
    pub(crate) fn railings(&self, model: &IfcModel) -> RailingShifts {
        let (parts_of, stairs) = stairs_carried_by_parts(model);
        let mut railings = RailingShifts::new();
        for repeated in &self.stairs {
            let at = |id| self.levels.get(id).map_or(f64::NAN, |level| level.0);
            let base = at(&repeated.base_level);
            let shifts: Arc<[f64]> = repeated.copies_on.iter().map(|id| at(id) - base).collect();
            let parts = stairs
                .get(&repeated.stair)
                .and_then(|whole| parts_of.get(whole));
            for &part in parts.into_iter().flatten() {
                if let Some(id) = railing_id(model, part) {
                    railings.insert(id, Arc::clone(&shifts));
                }
            }
        }
        railings
    }
}

/// The ElementId of the railing at `index`, None for another element.
fn railing_id(model: &IfcModel, index: usize) -> Option<u64> {
    match model.entities.get(index)? {
        IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } if ifc_type == "IFCRAILING" => tag.parse().ok(),
        _ => None,
    }
}

/// Leave in a railing's `meshes` what is drawn for its own storey, and give those of `shifts`
/// at which it is drawn too. None, and nothing left out, where it isn't drawn alike on each.
///
/// Revit draws the railing of a stair that repeats once for each storey it stands on, each time
/// as an instance of the same symbols, moved up or down. Its exporter takes one of them (revit-ifc
/// `GeometryUtil.GetOneLevelGeometryElement`, CLEANROOM.md source 5).
pub(super) fn one_storey(meshes: &mut GraphicsMeshes, shifts: &[f64]) -> Option<BTreeSet<usize>> {
    const SAME_FT: f64 = 1e-3;
    if meshes.placed.last().map_or(0, |&(_, end)| end) != meshes.primitives.len() {
        return None;
    }
    // A railing's drawing also has a body without faces, which is on no storey.
    let mut placed: Vec<(Placed, usize)> = Vec::with_capacity(meshes.placed.len());
    let mut before = 0;
    for &(one, end) in &meshes.placed {
        if end > before {
            placed.push((one.filter(|one| one.symbol.is_some())?, end - before));
        }
        before = end;
    }
    let cell = |one: &Placed, up: f64| {
        [one.origin[0], one.origin[1], one.origin[2] + up].map(|x| (x / SAME_FT).round() as i64)
    };
    let held: HashSet<(Option<u64>, [i64; 3])> = placed
        .iter()
        .map(|(one, _)| (one.symbol, cell(one, 0.0)))
        .collect();
    let there = |one: &Placed, up: f64| {
        let at = cell(one, up);
        // Two places a hair apart can round to two cells side by side.
        up.is_finite()
            && (0..27).any(|n: i64| {
                let by = [n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1];
                held.contains(&(
                    one.symbol,
                    std::array::from_fn(|k| at[k].saturating_add(by[k])),
                ))
            })
    };
    let (own, _) = placed
        .iter()
        .find(|(one, _)| one.origin[2].abs() <= SAME_FT)?;
    let copies: BTreeSet<usize> = (0..shifts.len())
        .filter(|&copy| there(own, shifts[copy]))
        .collect();
    if !placed.len().is_multiple_of(1 + copies.len()) {
        return None;
    }
    let kept: Vec<bool> = placed
        .iter()
        .map(|(one, _)| copies.iter().all(|&copy| there(one, shifts[copy])))
        .collect();
    let kept_count = kept.iter().filter(|kept| **kept).count();
    if kept_count * (1 + copies.len()) != placed.len() {
        return None;
    }
    meshes.placed.clear();
    let mut all = std::mem::take(&mut meshes.primitives).into_iter();
    for ((_, count), kept) in placed.iter().zip(kept) {
        let run: Vec<_> = all.by_ref().take(*count).collect();
        if kept {
            meshes.primitives.extend(run);
        }
    }
    Some(copies)
}

/// Write the copies of the stairs `read` found into `model`, as it
/// stands after the passes that give its stairs their bodies. `railings` says which
/// copies have which railing.
pub(crate) fn attach(
    model: &mut IfcModel,
    read: &MultistoryRead,
    railings: &RailingCopies,
) -> MultistoryReport {
    let mut report = MultistoryReport {
        stairs: read.stairs.len(),
        ..MultistoryReport::default()
    };
    let (parts_of, stairs) = stairs_carried_by_parts(model);
    for repeated in &read.stairs {
        let whole = stairs.get(&repeated.stair).copied();
        let parts = whole
            .and_then(|whole| parts_of.get(&whole))
            .map_or(&[][..], Vec::as_slice);
        // The box of a stair that stands below its own storey too starts there.
        if let Some(&(_, Some(storey))) = read.levels.get(&repeated.base_level) {
            for &index in whole.iter().chain(parts) {
                if let Some(IfcEntity::BuildingElement { storey_index, .. }) =
                    model.entities.get_mut(index)
                {
                    *storey_index = Some(storey);
                }
            }
        }
        // Revit numbers the copies in the order of their Levels' ElementIds.
        for (number, level) in (2..).zip(&repeated.copies_on) {
            let mut copy = || {
                if report.entities >= MOST_ENTITIES {
                    return Err(reason::BEYOND_LIMIT);
                }
                let whole = whole.ok_or(reason::STAIR_NOT_EXPORTED)?;
                let at = |id| read.levels.get(id).ok_or(reason::LEVEL_NOT_READ);
                let (&(base, _), &(elevation, storey)) = (at(&repeated.base_level)?, at(level)?);
                let place = Place {
                    number,
                    shift_feet: elevation - base,
                    storey: storey.ok_or(reason::STOREY_NOT_FOUND)?,
                };
                let mut unknown = 0;
                let mut standing = parts.to_vec();
                standing.retain(|&part| {
                    let Some(railing) = railing_id(model, part) else {
                        return true;
                    };
                    let copies = railings.get(&railing).and_then(Option::as_ref);
                    unknown += usize::from(copies.is_none());
                    copies.is_some_and(|copies| copies.contains(&(number - 2)))
                });
                copy_stair(model, whole, &standing, &place, repeated.stair)
                    .map(|added| (added, unknown))
                    .ok_or(reason::NOT_MOVABLE)
            };
            match copy() {
                Ok((added, unknown)) => {
                    report.copies += 1;
                    report.entities += added;
                    if unknown > 0 {
                        let left_out = &mut report.left_out;
                        *left_out.entry(reason::RAILING_STOREYS_UNKNOWN).or_default() += unknown;
                    }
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
pub(super) fn copy_global_id(ifc_type: &str, original: &str, number: usize) -> Option<String> {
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

/// Something the model keeps by entity index, which a copy would not carry: the pieces of a
/// body, the layers of a wall, the voids of a wall or the fill of an opening.
fn not_movable(model: &IfcModel, index: usize) -> bool {
    model.body_pieces.contains_key(&index)
        || model
            .body_pieces
            .values()
            .any(|pieces| pieces.contains(&index))
        || model.material_layer_usages.contains_key(&index)
        || model.opening_cuts.contains_key(&index)
        || model.filler_sizes.contains_key(&index)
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
    if originals.iter().any(|&index| not_movable(model, index)) {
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

/// A legacy sketch stair's own drawing, split into its storey cells (#2559).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LegacyCells {
    /// The cell drawn at the element's own placement: the primitives the element keeps.
    pub own: Range<usize>,
    /// The other cells, lowest first.
    pub copies: Vec<LegacyCell>,
}

/// One placed storey of a legacy sketch stair's drawing.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LegacyCell {
    /// Where the cell stands from the element's own placement, feet. Only a rise: the saved
    /// drawing places the storeys of one legacy stair one above another at the same plan.
    pub origin: [f64; 3],
    /// The cell's primitives, by their index in the drawing's.
    pub primitives: Range<usize>,
}

/// Split a legacy sketch stair's placed drawing into its storey cells (#2559).
///
/// A legacy `Stairs` record has one element for all the storeys it was drawn on: the drawing's
/// `placed` holds one cell per storey, all instances of the one symbol, the element itself at
/// offset zero. `None` unless the cells cover every primitive exactly once, every cell is a
/// symbol instance that stands straight above the element's own placement, and at least one
/// other storey is drawn. In doubt the element keeps its whole drawing, as before.
pub(super) fn legacy_storey_cells(
    placed: &[(Option<Placed>, usize)],
    primitives: usize,
) -> Option<LegacyCells> {
    if primitives == 0 || placed.last()?.1 != primitives {
        return None;
    }
    let mut cells: Vec<(Placed, Range<usize>)> = Vec::new();
    let mut symbol: Option<u64> = None;
    let mut before = 0usize;
    let mut ended = false;
    for &(one, end) in placed {
        if end < before || end > primitives {
            return None;
        }
        if end == before {
            // A placement that draws no face: the drawing is complete.
            ended = true;
            continue;
        }
        if ended {
            return None;
        }
        let one = one.filter(|one| one.symbol.is_some())?;
        let cell_symbol = one.symbol?;
        if *symbol.get_or_insert(cell_symbol) != cell_symbol {
            return None;
        }
        if !one.origin.iter().all(|coordinate| coordinate.is_finite())
            || one.origin[0].abs() > SAME_CELL_FEET
            || one.origin[1].abs() > SAME_CELL_FEET
        {
            return None;
        }
        cells.push((one, before..end));
        before = end;
    }
    if before != primitives || cells.len() < 2 {
        return None;
    }
    // One cell is the element itself; two there, or two at the same height, are not a stair
    // repeated storey by storey.
    let own = cells
        .iter()
        .position(|(one, _)| one.origin[2].abs() <= SAME_CELL_FEET)?;
    let mut heights: Vec<i64> = cells
        .iter()
        .map(|(one, _)| (one.origin[2] / SAME_CELL_FEET).round() as i64)
        .collect();
    heights.sort_unstable();
    if heights.windows(2).any(|pair| pair[0] == pair[1]) {
        return None;
    }
    let (_, own) = cells.swap_remove(own);
    let mut copies: Vec<LegacyCell> = cells
        .into_iter()
        .map(|(one, primitives)| LegacyCell {
            origin: one.origin,
            primitives,
        })
        .collect();
    copies.sort_by(|a, b| a.origin[2].total_cmp(&b.origin[2]));
    Some(LegacyCells { own, copies })
}

/// A legacy sketch stair railing's own drawing, split by storey height (#2559).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LegacyRailingCells {
    /// The primitives drawn at the element's own placement.
    pub own: Vec<Range<usize>>,
    /// The other heights, lowest first.
    pub copies: Vec<LegacyRailingCell>,
}

/// One other storey height of a legacy stair railing's drawing.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LegacyRailingCell {
    /// Where the cell stands from the element's own placement, feet: only a rise.
    pub origin: [f64; 3],
    /// The cell's primitives, by their index in the drawing's.
    pub primitives: Vec<Range<usize>>,
}

/// Split a legacy sketch stair railing's placed drawing by storey height (#2559).
///
/// Unlike a legacy stair, the railing's `placed` interleaves empty placements between the
/// placements that draw its faces, and ends in one. Those empty placements are skipped, the
/// rest must cover every primitive exactly once in order, every cell must be a symbol instance
/// straight above the element's own placement, and the cells must fall at two or more distinct
/// heights with exactly one at the element's own height. `None` in doubt: the railing keeps its
/// whole drawing, as before.
pub(super) fn legacy_railing_cells(
    placed: &[(Option<Placed>, usize)],
    primitives: usize,
) -> Option<LegacyRailingCells> {
    if primitives == 0 {
        return None;
    }
    type Cell = (Placed, Range<usize>);
    type HeightGroup = (f64, Vec<Cell>);
    let mut cells: Vec<Cell> = Vec::new();
    let mut symbol: Option<u64> = None;
    let mut before = 0usize;
    for &(one, end) in placed {
        if end < before || end > primitives {
            return None;
        }
        if end == before {
            // A placement that draws no face, between or after the drawn ones.
            continue;
        }
        let one = one.filter(|one| one.symbol.is_some())?;
        let symbol_now = one.symbol?;
        if symbol.is_some_and(|first| first != symbol_now) {
            return None;
        }
        symbol = Some(symbol_now);
        if !one.origin.iter().all(|coordinate| coordinate.is_finite())
            || one.origin[0].abs() > SAME_CELL_FEET
            || one.origin[1].abs() > SAME_CELL_FEET
        {
            return None;
        }
        cells.push((one, before..end));
        before = end;
    }
    if before != primitives || cells.len() < 2 {
        return None;
    }
    // Group the cells by height. The saved drawing repeats the railing storey by storey at the
    // same plan; cells at the same height are pieces of one storey's drawing.
    cells.sort_by(|a, b| a.0.origin[2].total_cmp(&b.0.origin[2]));
    let mut groups: Vec<HeightGroup> = Vec::new();
    for (one, range) in cells {
        match groups.last_mut() {
            Some((height, group)) if (one.origin[2] - *height).abs() <= SAME_CELL_FEET => {
                group.push((one, range));
            }
            _ => groups.push((one.origin[2], vec![(one, range)])),
        }
    }
    let own_at = groups
        .iter()
        .position(|(height, _)| height.abs() <= SAME_CELL_FEET)?;
    if groups.len() < 2 {
        return None;
    }
    let own = groups.remove(own_at).1;
    let own = own.into_iter().map(|(_, range)| range).collect();
    let copies = groups
        .into_iter()
        .map(|(height, group)| LegacyRailingCell {
            origin: [group[0].0.origin[0], group[0].0.origin[1], height],
            primitives: group.into_iter().map(|(_, range)| range).collect(),
        })
        .collect();
    Some(LegacyRailingCells { own, copies })
}

/// A copy of a legacy sketch stair, made ready before the model changes (#2559).
///
/// Unlike a stair carried by parts, a legacy stair is one whole entity on each storey: its copy
/// adds no aggregate. Everything that could refuse the copy is checked by
/// [`prepare_legacy_stair`], so [`write_legacy_stair`] can't leave a half-made copy behind.
pub(super) struct LegacyCopy {
    entity: IfcEntity,
    name: String,
    global_id: String,
    property_sets: Vec<PropertySet>,
}

impl LegacyCopy {
    /// The copy's name: its original's with `:number` appended.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The GlobalId the copy takes.
    pub(super) fn global_id(&self) -> &str {
        &self.global_id
    }

    /// Stamp the copy's `BodySource`, as the pass stamps the original's once its body is made.
    /// The copy was cloned before that stamp, when it still held the record box's source.
    pub(super) fn set_body_source(&mut self, source: &str) {
        if let IfcEntity::BuildingElement {
            property_set: Some(set),
            ..
        } = &mut self.entity
        {
            for property in &mut set.properties {
                if property.name == "BodySource" {
                    property.value = PropertyValue::Text(source.to_string());
                }
            }
        }
    }
}

/// Whether `id` is any GlobalId the model already holds: an element's, a storey's, a type's or
/// the project's, site's or building's.
fn global_id_taken(model: &IfcModel, id: &str) -> bool {
    let ids = &model.global_ids;
    ids.document.as_deref() == Some(id)
        || ids.project.as_deref() == Some(id)
        || ids.site.as_deref() == Some(id)
        || ids.building.as_deref() == Some(id)
        || ids.elements.values().any(|other| other == id)
        || ids.storeys.values().any(|other| other == id)
        || ids.types.values().any(|other| other == id)
        || ids.element_types.values().any(|other| other == id)
}

/// Prepare the copy `number` of the whole legacy stair at `index` for another `storey` (#2559),
/// moved up by `shift_feet`, without adding it to `model`. `original` is the stair's ElementId.
///
/// The copy's placement, name, property sets and `MultistoryCopyOf` follow a multistory copy's:
/// its location rises by `shift_feet`, its name gains `:number`, and its GlobalId is the hash of
/// the original's and `number`. `reserved` holds the names and GlobalIds of copies already
/// prepared in this pass; `None` where the original can't be copied as a whole, or where the
/// copy's name or GlobalId would repeat one the model or an earlier copy already has.
pub(super) fn prepare_legacy_stair(
    model: &IfcModel,
    index: usize,
    number: usize,
    shift_feet: f64,
    storey: usize,
    original: u64,
    reserved: &[(String, String)],
) -> Option<LegacyCopy> {
    if number < 2 || !shift_feet.is_finite() {
        return None;
    }
    if storey >= model.building_storeys.len() {
        return None;
    }
    let original = i64::try_from(original).ok()?;
    let original_global_id = legacy_stair_global_id(model, index)?;
    let mut copy = model.entities.get(index)?.clone();
    let IfcEntity::BuildingElement {
        ifc_type,
        name,
        storey_index,
        location_feet,
        property_set,
        ..
    } = &mut copy
    else {
        return None;
    };
    if ifc_type != "IFCSTAIR" {
        return None;
    }
    let location = location_feet.as_mut()?;
    location[2] += shift_feet;
    if !location[2].is_finite() {
        return None;
    }
    *storey_index = Some(storey);
    let copy_name = format!("{name}:{number}");
    let taken_name = |other: &str| other == copy_name;
    let name_taken = model.entities.iter().any(|entity| match entity {
        IfcEntity::BuildingElement { name, .. } => taken_name(name),
        _ => false,
    }) || reserved.iter().any(|(name, _)| taken_name(name));
    if name_taken {
        return None;
    }
    let global_id = copy_global_id("IFCSTAIR", &original_global_id, number)?;
    if global_id_taken(model, &global_id) || reserved.iter().any(|(_, id)| *id == global_id) {
        return None;
    }
    let set = property_set.as_mut()?;
    set.properties.push(Property {
        name: MULTISTORY_COPY_PROPERTY.to_string(),
        value: PropertyValue::Integer(original),
    });
    *name = copy_name.clone();
    let property_sets: Vec<PropertySet> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::ElementPropertySet { element, set } if *element == index => {
                Some(set.clone())
            }
            _ => None,
        })
        .collect();
    Some(LegacyCopy {
        entity: copy,
        name: copy_name,
        global_id,
        property_sets,
    })
}

/// Add the legacy stair copy `copy` to `model` and return the new entity's index (#2559). Its
/// name, GlobalId and property sets were already checked by [`prepare_legacy_stair`].
pub(super) fn write_legacy_stair(model: &mut IfcModel, copy: LegacyCopy) -> usize {
    let index = model.entities.len();
    model.entities.push(copy.entity);
    model.global_ids.elements.insert(index, copy.global_id);
    model
        .entities
        .extend(
            copy.property_sets
                .into_iter()
                .map(|set| IfcEntity::ElementPropertySet {
                    element: index,
                    set,
                }),
        );
    index
}

/// The GlobalId of the legacy stair at `index`, where it can be copied as a whole: it is an
/// `IFCSTAIR` with a placement and a property set, the model keeps none of it by entity index,
/// and its GlobalId is known to derive its copies' from.
pub(super) fn legacy_stair_global_id(model: &IfcModel, index: usize) -> Option<String> {
    let IfcEntity::BuildingElement {
        ifc_type,
        location_feet: Some(_),
        property_set: Some(_),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    if ifc_type != "IFCSTAIR" || not_movable(model, index) {
        return None;
    }
    model.global_ids.elements.get(&index).cloned()
}

/// Prepare the copy `number` of the legacy stair railing at `index` for another `storey` (#2559),
/// moved up by `shift_feet`, without adding it to `model`. `original_stair` is the stair's
/// ElementId its record names.
///
/// A railing copy keeps its original's name (Revit repeats it on every storey) and property
/// sets, gains `MultistoryCopyOf` naming the stair, rises in place, and takes a deterministic
/// GlobalId from the original's and `number`. (Revit's 2019 legacy-stair export gives its
/// storey-specific railing children GlobalIds that no known hash key reproduces; these copies
/// are therefore stable and unique but not byte-identical to the oracle in GlobalId.) `reserved`
/// holds the names and GlobalIds of copies already prepared in this pass; only the GlobalIds
/// matter here because Revit repeats a railing's name on every storey. `None` where the original
/// can't be copied as a whole, or where the copy's GlobalId would repeat one the model or an
/// earlier copy already has.
pub(super) fn prepare_legacy_railing(
    model: &IfcModel,
    index: usize,
    number: usize,
    shift_feet: f64,
    storey: usize,
    original_stair: u64,
    reserved: &[(String, String)],
) -> Option<LegacyCopy> {
    if number < 2 || !shift_feet.is_finite() {
        return None;
    }
    if storey >= model.building_storeys.len() {
        return None;
    }
    let original_stair = i64::try_from(original_stair).ok()?;
    let original_global_id = legacy_railing_global_id(model, index)?;
    let mut copy = model.entities.get(index)?.clone();
    let IfcEntity::BuildingElement {
        ifc_type,
        name,
        storey_index,
        location_feet,
        property_set,
        ..
    } = &mut copy
    else {
        return None;
    };
    if ifc_type != "IFCRAILING" {
        return None;
    }
    let location = location_feet.as_mut()?;
    location[2] += shift_feet;
    if !location[2].is_finite() {
        return None;
    }
    *storey_index = Some(storey);
    let global_id = copy_global_id("IFCRAILING", &original_global_id, number)?;
    if global_id_taken(model, &global_id) || reserved.iter().any(|(_, id)| *id == global_id) {
        return None;
    }
    let set = property_set.as_mut()?;
    set.properties.push(Property {
        name: MULTISTORY_COPY_PROPERTY.to_string(),
        value: PropertyValue::Integer(original_stair),
    });
    let copy_name = name.clone();
    let property_sets: Vec<PropertySet> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::ElementPropertySet { element, set } if *element == index => {
                Some(set.clone())
            }
            _ => None,
        })
        .collect();
    Some(LegacyCopy {
        entity: copy,
        name: copy_name,
        global_id,
        property_sets,
    })
}

/// The GlobalId of the legacy stair railing at `index`, where it can be copied as a whole.
pub(super) fn legacy_railing_global_id(model: &IfcModel, index: usize) -> Option<String> {
    let IfcEntity::BuildingElement {
        ifc_type,
        location_feet: Some(_),
        property_set: Some(_),
        ..
    } = model.entities.get(index)?
    else {
        return None;
    };
    if ifc_type != "IFCRAILING" || not_movable(model, index) {
        return None;
    }
    model.global_ids.elements.get(&index).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ifc::Storey;

    /// A stair or flight of a model, with the property set a multistory copy's mark goes in.
    fn stair(ifc_type: &str, name: &str, tag: Option<&str>, storey: usize, z: f64) -> IfcEntity {
        IfcEntity::BuildingElement {
            ifc_type: ifc_type.to_string(),
            name: name.to_string(),
            type_guid: tag.map(str::to_string),
            predefined_type: None,
            storey_index: Some(storey),
            material_index: None,
            property_set: Some(PropertySet {
                name: "Pset_StairCommon".to_string(),
                properties: vec![Property {
                    name: "Reference".to_string(),
                    value: PropertyValue::Text("x".to_string()),
                }],
            }),
            location_feet: Some([0.0, 0.0, z]),
            rotation_radians: None,
            extrusion: None,
            host_element_index: None,
            material_layer_set_index: None,
            material_profile_set_index: None,
            solid_shape: None,
            representation_map_index: None,
        }
    }

    fn extra_set() -> PropertySet {
        PropertySet {
            name: "Pset_StairExtra".to_string(),
            properties: vec![Property {
                name: "IsExternal".to_string(),
                value: PropertyValue::Text("false".to_string()),
            }],
        }
    }

    /// Two storeys, one assembled stair carried by its flight and one whole legacy stair. The
    /// assembled stair makes `read` find repeated stairs; the legacy stair's own native record
    /// repeats as well, which is what a mixed model hands to [`attach`].
    fn mixed_model() -> IfcModel {
        let mut model = IfcModel {
            building_storeys: vec![
                Storey {
                    name: "Level 1".to_string(),
                    elevation_feet: 0.0,
                },
                Storey {
                    name: "Level 2".to_string(),
                    elevation_feet: 10.0,
                },
            ],
            ..IfcModel::default()
        };
        model
            .entities
            .push(stair("IFCSTAIR", "Stair A", Some("100"), 0, 0.0));
        model
            .entities
            .push(stair("IFCSTAIRFLIGHT", "Flight A", None, 0, 0.0));
        model.entities.push(IfcEntity::Aggregate {
            whole: 0,
            parts: vec![1],
        });
        model
            .entities
            .push(stair("IFCSTAIR", "Legacy Stair", Some("200"), 0, 0.0));
        model.entities.push(IfcEntity::ElementPropertySet {
            element: 3,
            set: extra_set(),
        });
        model.global_ids.elements.insert(0, "G-STAIR-A".to_string());
        model
            .global_ids
            .elements
            .insert(1, "G-FLIGHT-A".to_string());
        model
            .global_ids
            .elements
            .insert(3, "G-LEGACY-STAIR".to_string());
        model
    }

    /// Both stairs' native records say they repeat on the second storey (Levels 10 and 20).
    fn mixed_read() -> MultistoryRead {
        MultistoryRead {
            stairs: vec![
                RepeatedStair {
                    stair: 100,
                    base_level: 10,
                    copies_on: BTreeSet::from([20]),
                },
                RepeatedStair {
                    stair: 200,
                    base_level: 11,
                    copies_on: BTreeSet::from([21]),
                },
            ],
            levels: BTreeMap::from([
                (10, (0.0, Some(0))),
                (20, (10.0, Some(1))),
                (11, (0.0, Some(0))),
                (21, (10.0, Some(1))),
            ]),
        }
    }

    fn names(model: &IfcModel) -> Vec<String> {
        model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                IfcEntity::BuildingElement { name, .. } => Some(name.clone()),
                _ => None,
            })
            .collect()
    }

    /// Entities and models don't implement `PartialEq`; their serialized form is the observable
    /// content a regression cares about (storey, location, name, properties, GlobalIds).
    fn same<A: serde::Serialize, B: serde::Serialize>(a: &A, b: &B) -> bool {
        serde_json::to_value(a).unwrap() == serde_json::to_value(b).unwrap()
    }

    fn has_aggregate_of(model: &IfcModel, index: usize) -> bool {
        model.entities.iter().any(|entity| match entity {
            IfcEntity::Aggregate { whole, parts } => *whole == index || parts.contains(&index),
            _ => false,
        })
    }

    #[test]
    fn assembled_copies_leave_legacy_copies_and_their_storeys_alone() {
        let mut model = mixed_model();
        let prepared = prepare_legacy_stair(&model, 3, 2, 10.0, 1, 200, &[])
            .expect("the legacy stair's copy can be prepared");
        let copy_name = prepared.name().to_string();
        let copy_id = prepared.global_id().to_string();
        assert_eq!(copy_name, "Legacy Stair:2");
        // Preparing doesn't touch the model; writing adds the copy and its property sets only.
        assert_eq!(model.entities.len(), 5);
        let copy_index = write_legacy_stair(&mut model, prepared);
        assert_eq!(copy_index, 5);
        assert_eq!(model.entities.len(), 7);
        assert!(!has_aggregate_of(&model, copy_index));
        assert!(!has_aggregate_of(&model, 3));
        assert_eq!(model.global_ids.elements.get(&copy_index), Some(&copy_id));
        assert!(same(
            &model.entities[copy_index + 1],
            &IfcEntity::ElementPropertySet {
                element: copy_index,
                set: extra_set(),
            }
        ));
        let IfcEntity::BuildingElement {
            storey_index,
            location_feet,
            property_set,
            ..
        } = &model.entities[copy_index]
        else {
            panic!("the legacy copy is a building element");
        };
        assert_eq!(*storey_index, Some(1));
        assert_eq!(location_feet.unwrap()[2], 10.0);
        assert!(
            property_set
                .as_ref()
                .unwrap()
                .properties
                .iter()
                .any(|property| {
                    property.name == MULTISTORY_COPY_PROPERTY
                        && matches!(property.value, PropertyValue::Integer(value) if value == 200)
                })
        );
        let original = model.entities[3].clone();
        let copy_before = model.entities[copy_index].clone();
        let read = mixed_read();
        let report = attach(&mut model, &read, &RailingCopies::new());
        // Only the assembled stair is copied; the legacy record is left out and changes nothing.
        assert_eq!(report.stairs, 2);
        assert_eq!(report.copies, 1);
        assert_eq!(report.left_out.get(reason::STAIR_NOT_EXPORTED), Some(&1));
        assert!(same(&model.entities[3], &original));
        assert!(same(&model.entities[copy_index], &copy_before));
        assert_eq!(model.global_ids.elements.get(&copy_index), Some(&copy_id));
        assert_eq!(model.entities.len(), 7 + report.entities);
        assert_eq!(
            names(&model),
            vec![
                "Stair A",
                "Flight A",
                "Legacy Stair",
                "Legacy Stair:2",
                "Stair A:2",
                "Flight A:2"
            ]
        );
        let assembled_copy = model
            .entities
            .iter()
            .position(|entity| {
                matches!(entity, IfcEntity::BuildingElement { name, .. } if name == "Stair A:2")
            })
            .unwrap();
        let mapped = originals(&model);
        assert_eq!(mapped.get(&assembled_copy), Some(&0));
        assert!(!mapped.contains_key(&copy_index));
        assert!(!mapped.values().any(|&original| original == copy_index));
        assert!(!mapped.values().any(|&original| original == 3));
    }

    #[test]
    fn an_empty_aggregate_neither_carries_a_legacy_copy_nor_makes_it_an_original() {
        let mut model = mixed_model();
        let prepared = prepare_legacy_stair(&model, 3, 2, 10.0, 1, 200, &[])
            .expect("the legacy stair's copy can be prepared");
        let copy_index = write_legacy_stair(&mut model, prepared);
        // What the old legacy path left behind: a whole copy with no parts. It must not enter
        // the assembled stairs' bookkeeping.
        model.entities.push(IfcEntity::Aggregate {
            whole: copy_index,
            parts: Vec::new(),
        });
        let (parts_of, stairs) = stairs_carried_by_parts(&model);
        assert!(!parts_of.contains_key(&copy_index));
        assert!(!stairs.contains_key(&200));
        assert!(!originals(&model).contains_key(&copy_index));
        let before = model.entities.clone();
        let report = attach(&mut model, &mixed_read(), &RailingCopies::new());
        assert_eq!(report.copies, 1);
        assert_eq!(report.left_out.get(reason::STAIR_NOT_EXPORTED), Some(&1));
        for (index, entity) in before.iter().enumerate() {
            assert!(same(&model.entities[index], entity));
        }
        assert!(!has_aggregate_of(&model, 3));
        let mapped = originals(&model);
        assert!(!mapped.contains_key(&copy_index));
        assert!(!mapped.values().any(|&original| original == copy_index));
        assert_eq!(
            names(&model),
            vec![
                "Stair A",
                "Flight A",
                "Legacy Stair",
                "Legacy Stair:2",
                "Stair A:2",
                "Flight A:2"
            ]
        );
    }

    #[test]
    fn legacy_copy_preparation_refuses_name_or_global_id_collisions_without_touching_the_model() {
        let model = mixed_model();
        let before = model.clone();
        let prepared = prepare_legacy_stair(&model, 3, 2, 10.0, 1, 200, &[])
            .expect("the legacy stair's copy can be prepared");
        let copy_name = prepared.name().to_string();
        let copy_id = prepared.global_id().to_string();
        assert!(
            same(&model, &before),
            "preparing changes nothing in the model"
        );
        // A name already in the model.
        let mut name_taken = model.clone();
        name_taken
            .entities
            .push(stair("IFCSTAIR", &copy_name, None, 1, 10.0));
        assert!(prepare_legacy_stair(&name_taken, 3, 2, 10.0, 1, 200, &[]).is_none());
        // A GlobalId already in the model, whether an element's, a storey's or a type's.
        for place in 0..3 {
            let mut id_taken = model.clone();
            match place {
                0 => {
                    id_taken.global_ids.elements.insert(99, copy_id.clone());
                }
                1 => {
                    id_taken.global_ids.storeys.insert(0, copy_id.clone());
                }
                _ => {
                    id_taken.global_ids.types.insert(1, copy_id.clone());
                }
            }
            assert!(prepare_legacy_stair(&id_taken, 3, 2, 10.0, 1, 200, &[]).is_none());
        }
        // A name or GlobalId an earlier copy of the same pass was given.
        assert!(
            prepare_legacy_stair(
                &model,
                3,
                2,
                10.0,
                1,
                200,
                &[(copy_name.clone(), "another-id".to_string())],
            )
            .is_none()
        );
        assert!(
            prepare_legacy_stair(
                &model,
                3,
                2,
                10.0,
                1,
                200,
                &[("another-name".to_string(), copy_id.clone())],
            )
            .is_none()
        );
        // Number 3 is free: another name and another GlobalId.
        let third = prepare_legacy_stair(
            &model,
            3,
            3,
            20.0,
            1,
            200,
            &[(copy_name.clone(), copy_id.clone())],
        )
        .expect("copy 3 doesn't collide with copy 2");
        assert_eq!(third.name(), "Legacy Stair:3");
        assert_ne!(third.global_id(), copy_id);
        // The original, its storey or its ElementId can't make a valid copy.
        assert!(prepare_legacy_stair(&model, 3, 2, 10.0, 9, 200, &[]).is_none());
        assert!(prepare_legacy_stair(&model, 3, 1, 10.0, 1, 200, &[]).is_none());
        assert!(prepare_legacy_stair(&model, 3, 2, f64::NAN, 1, 200, &[]).is_none());
    }

    #[test]
    fn legacy_railing_cells_skip_empty_placements_and_group_cells_by_height() {
        let upper = Placed {
            symbol: Some(7),
            origin: [0.0, 0.0, 12.0],
        };
        let own = Placed {
            symbol: Some(7),
            origin: [0.0, 0.0, 0.0],
        };
        // The railing's placed list interleaves empty placements between the drawn cells.
        let placed = vec![
            (Some(upper), 3),
            (None, 3),
            (Some(upper), 5),
            (Some(own), 8),
            (None, 8),
            (Some(own), 10),
            (None, 10),
        ];
        let cells = legacy_railing_cells(&placed, 10).expect("two storey heights are a split");
        assert_eq!(cells.own, vec![5..8, 8..10]);
        assert_eq!(cells.copies.len(), 1);
        assert_eq!(cells.copies[0].origin, [0.0, 0.0, 12.0]);
        assert_eq!(cells.copies[0].primitives, vec![0..3, 3..5]);
        assert!(
            legacy_railing_cells(&placed, 11).is_none(),
            "primitives left undrawn"
        );
        assert!(legacy_railing_cells(&placed, 0).is_none());
    }

    #[test]
    fn legacy_railing_cells_refuse_a_plan_offset_or_a_single_height() {
        let own = Placed {
            symbol: Some(7),
            origin: [0.0, 0.0, 0.0],
        };
        let upper = Placed {
            symbol: Some(7),
            origin: [0.0, 0.0, 12.0],
        };
        let aside = Placed {
            symbol: Some(7),
            origin: [1.0, 0.0, 12.0],
        };
        assert!(legacy_railing_cells(&[(Some(own), 2), (Some(aside), 4)], 4).is_none());
        assert!(legacy_railing_cells(&[(Some(own), 2), (Some(own), 4)], 4).is_none());
        assert!(legacy_railing_cells(&[(Some(upper), 2), (Some(upper), 4)], 4).is_none());
        assert!(
            legacy_railing_cells(&[(Some(own), 2), (None, 4)], 4).is_none(),
            "a drawn cell must name its symbol instance"
        );
    }

    #[test]
    fn legacy_railing_copy_keeps_its_name_and_moves_up_under_its_stair() {
        let mut model = IfcModel {
            building_storeys: vec![
                Storey {
                    name: "01 - Entry Level".to_string(),
                    elevation_feet: 0.0,
                },
                Storey {
                    name: "02 - Floor".to_string(),
                    elevation_feet: 12.0,
                },
            ],
            ..IfcModel::default()
        };
        let mut railing = stair(
            "IFCRAILING",
            "Railing:900mm Pipe:173057",
            Some("173057"),
            0,
            0.5,
        );
        if let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            ..
        } = &mut railing
        {
            *location_feet = Some([1.5, -2.0, 0.5]);
            *rotation_radians = Some(0.25);
        }
        model.entities.push(railing);
        model.entities.push(IfcEntity::ElementPropertySet {
            element: 0,
            set: extra_set(),
        });
        model.global_ids.elements.insert(0, "G-RAILING".to_string());
        let before = model.clone();
        let prepared = prepare_legacy_railing(&model, 0, 2, 12.0, 1, 172987, &[])
            .expect("the railing's copy can be prepared");
        assert!(
            same(&model, &before),
            "preparing changes nothing in the model"
        );
        assert_eq!(prepared.name(), "Railing:900mm Pipe:173057");
        assert_eq!(
            prepared.global_id(),
            crate::revit_global_ids::hashed_global_id("IfcRailing:1:G-RAILING")
        );
        let copy_id = prepared.global_id().to_string();
        let copy_index = write_legacy_stair(&mut model, prepared);
        let IfcEntity::BuildingElement {
            storey_index,
            location_feet,
            rotation_radians,
            property_set,
            ..
        } = &model.entities[copy_index]
        else {
            panic!("the railing's copy is a building element");
        };
        assert_eq!(*storey_index, Some(1));
        assert_eq!(*location_feet, Some([1.5, -2.0, 12.5]));
        assert_eq!(*rotation_radians, Some(0.25));
        assert!(property_set.as_ref().unwrap().properties.iter().any(|property| {
            property.name == MULTISTORY_COPY_PROPERTY
                && matches!(property.value, PropertyValue::Integer(value) if value == 172987)
        }));
        assert_eq!(model.global_ids.elements.get(&copy_index), Some(&copy_id));
        // A GlobalId another railing copy already took is refused; a name isn't, because Revit
        // repeats a railing's name on every storey.
        assert!(
            prepare_legacy_railing(
                &model,
                0,
                2,
                12.0,
                1,
                172987,
                &[(String::new(), copy_id.clone())]
            )
            .is_none()
        );
        assert!(prepare_legacy_railing(&model, 0, 1, 12.0, 1, 172987, &[]).is_none());
        assert!(prepare_legacy_railing(&model, 0, 2, f64::NAN, 1, 172987, &[]).is_none());
        assert!(prepare_legacy_railing(&model, 0, 2, 12.0, 9, 172987, &[]).is_none());
        // The copy just written took that GlobalId, so preparing it a second time is refused.
        assert!(prepare_legacy_railing(&model, 0, 2, 12.0, 1, 172987, &[]).is_none());
    }

    #[test]
    fn legacy_railing_copy_global_id_is_stable_and_differs_from_the_revit_2019_oracle() {
        // Revit 2019's legacy-stair railing children (e.g. railing 173057's copy
        // 1759Pqdjb98hCM14jcmYHW) do not come from the revit-ifc `IfcRailing:<n - 1>:<GlobalId>`
        // key: that key gives 1A75TAvj1CQIuRrf0t5nCI. The prototype keeps the deterministic,
        // unique key derivation and records the oracle mismatch as a caveat.
        assert_eq!(
            copy_global_id("IFCRAILING", "0pdA10JIjC5PyNOAg5efkn", 2).as_deref(),
            Some("1A75TAvj1CQIuRrf0t5nCI")
        );
        assert_ne!(
            copy_global_id("IFCRAILING", "0pdA10JIjC5PyNOAg5efkn", 2).as_deref(),
            Some("1759Pqdjb98hCM14jcmYHW")
        );
    }
}
