//! Level ElementId binding from a partition element record's counted
//! reference list (#219, RE-27).
//!
//! RE-23 read the slot *before* a record's own id in the counted list
//! at `+0x88` to find a door's host wall, and RE-25 read the last slot
//! of the *second* list to find a sketch line's owner. This reads the
//! same first list for a different fact: a placed instance names the
//! Revit `Level` that hosts it, as a plain ElementId slot.
//!
//! The rule is **exactly one**: a record whose reference list names no
//! recovered Level, or names two or more, resolves to `None`. That is
//! not a tuning choice — a Revit column or wall carries both a base
//! constraint and a top constraint, and on
//! `2024_Core_Interior.rvt` every `OST_Columns` record that names a
//! Level at all names two of them. Picking one of the pair by slot
//! position would be a guess, so the element keeps whatever the
//! elevation join gives it (which for those columns is already exact).
//!
//! See `reports/element-framing/RE-27-level-reference-storey-bind.md`.
//!
//! A record that names exactly two Levels names its base and top
//! constraint (RE-59). The list does not order them. Revit's own exports
//! always contain the element in the higher of the two that lies at or
//! below the record's base, or in the lower one when neither does: the
//! element's base constraint ([`base_constraint_level`]).
//!
//! A record that names no Level keeps its reference list
//! ([`REFERENCES_FIELD`], RE-60). A railing then takes the Level of the one
//! stair or ramp it names. Any other element takes a Level only where two
//! readings agree: the Level of the objects it names (each object
//! `01 00 00 00 · u64 id · u64 Level id`), and the highest Level at or below
//! its base ([`level_at_or_below`]). A plumbing fixture takes the Level of
//! the objects it names on its own (RE-68 §6). What's then still without one is
//! on the Level its own native record is on, or on none, and then on the storey
//! its bottom gives ([`storey_at_base`], RE-553).

use std::collections::{BTreeMap, BTreeSet};

/// Field carrying the recovered host `Level` ElementId on a
/// record-backed element.
pub const LEVEL_REFERENCE_FIELD: &str = "m_levelId";

/// Value recorded for where [`LEVEL_REFERENCE_FIELD`] came from.
pub const LEVEL_REFERENCE_SOURCE: &str = "partition_element_record_reference_list";

/// [`LEVEL_BIND_SOURCE_FIELD`] of a room bound to the Level its own parameter
/// block names (RE-29), where its record's reference list names none (#1947).
pub const ROOM_PARAMETER_BLOCK_SOURCE: &str = "partition_room_parameter_block";

/// Property the emitted element carries [`LEVEL_REFERENCE_FIELD`] on.
pub const LEVEL_ELEMENT_ID_PROPERTY: &str = "LevelElementId";

/// Field carrying the Levels a record names, in list order, when it names
/// exactly two (RE-59), or, for a structural framing record, two or more
/// (RE-454).
pub const CONSTRAINT_LEVELS_FIELD: &str = "m_constraintLevelIds";

/// Field recording how [`LEVEL_REFERENCE_FIELD`] was chosen when it is not
/// the single Level a record names.
pub const LEVEL_BIND_SOURCE_FIELD: &str = "m_levelBindSource";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a Level chosen by
/// [`base_constraint_level`].
pub const BASE_CONSTRAINT_SOURCE: &str = "partition_element_record_base_constraint";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a beam or brace given the highest
/// Level its record names, its Reference Level (RE-175, RE-454).
pub const FRAMING_REFERENCE_LEVEL_SOURCE: &str = "partition_element_record_reference_level";

/// Field carrying the reference list of a record that names no Level,
/// less its own id (RE-60).
pub const REFERENCES_FIELD: &str = "m_referenceIds";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a railing given the Level of
/// the stair or ramp its record names (RE-60).
pub const HOST_SOURCE: &str = "partition_element_record_host";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for an element given the Level
/// the objects its record names carry, where that is also the highest
/// Level at or below its base (RE-60).
pub const LEVEL_OBJECT_SOURCE: &str = "partition_element_record_level_object";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a plumbing fixture given the
/// Level the objects its record names carry, whatever its base elevation
/// (RE-68 §6).
pub const PLUMBING_LEVEL_OBJECT_SOURCE: &str = "partition_element_record_plumbing_level_object";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a stair or ramp whose base sits
/// exactly at one Level's elevation (RE-68).
pub const BASE_AT_LEVEL_SOURCE: &str = "partition_element_record_base_at_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for an element given the Level of
/// the one element of its own class its record names, such as a part of a
/// nested light-fixture family (RE-68).
pub const SAME_CLASS_HOST_SOURCE: &str = "partition_element_record_same_class_host";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for an element placed by its base
/// elevation (RE-68, RE-553, [`storey_at_base`]).
pub const BASE_ELEVATION_SOURCE: &str = "partition_element_record_base_elevation";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for an element of Revit 2015 to 2023
/// given the Level its own native record names, where its element record's list
/// names none (RE-369, #2395).
pub const NATIVE_LEVEL_SOURCE: &str = "native_record_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a beam or brace of Revit 2015 to 2023 that
/// neither its own record nor its element record's second list gives a Level: the one
/// its sketch plane lies on (RE-544, #2395).
pub const SKETCH_PLANE_LEVEL_SOURCE: &str = "native_sketch_plane_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a beam or brace of Revit 2015 to 2023 on a
/// sketch plane that lies on no Level: the Level at height 0 that is also the file's first
/// (RE-544, #2414).
pub const OWN_PLANE_LEVEL_SOURCE: &str = "native_own_plane_first_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a column whose record names three
/// or more Levels, given the highest of them at or below its record box's base
/// ([`below_base_level`], #1842, RE-469).
pub const COLUMN_BASE_LEVEL_SOURCE: &str = "partition_element_record_column_base_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for an element whose reference lists name no one
/// Level, and whose own native record is on one (`m_assocLevelId`, RE-553), or whose lists name
/// several, where that one isn't the one its base gives (RE-598).
pub const ASSOCIATED_LEVEL_SOURCE: &str = "native_associated_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a family instance on a work plane: its Schedule
/// Level, or the Level that plane lies on (RE-598).
pub const WORK_PLANE_LEVEL_SOURCE: &str = "native_work_plane_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a part of a family instance given the Level of
/// the one it's nested in (RE-598).
pub const OWNER_LEVEL_SOURCE: &str = "native_owner_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a beam system given the highest storey
/// Level at or below the lowest end of its beams' lines (RE-537).
pub const BEAM_SYSTEM_BASE_LEVEL_SOURCE: &str = "native_beam_system_base_level";

/// Value of [`LEVEL_BIND_SOURCE_FIELD`] for a truss given the Level its own record is
/// drawn from (RE-537).
pub const TRUSS_REFERENCE_LEVEL_SOURCE: &str = "native_truss_reference_level";

/// The storey of an assembly, by the bottom of its lowest part (RE-600).
pub const ASSEMBLY_BASE_LEVEL_SOURCE: &str = "native_assembly_base_level";

/// How far above the bottom of an element that's on no Level its storey may be (RE-553).
/// Revit's export of the BIM4LCA office has a ramp on the storey 0.1 m (0.3281 ft) above its
/// bottom, and that of Snowdon Towers leaves an element 0.3333 ft below a storey on the one
/// beneath it.
pub const STOREY_REACH_FEET: f64 = 0.33;

/// The storey of an element that's on no Level, by the bottom of its record box, as in Revit's
/// exports (RE-553): the highest of `storeys` at or below it, one up to [`STOREY_REACH_FEET`]
/// above it included, or the lowest where there's none. `None` where two share that elevation.
pub fn storey_at_base(storeys: &BTreeMap<u32, f64>, base_feet: f64) -> Option<u32> {
    if !base_feet.is_finite() {
        return None;
    }
    let below = storeys
        .values()
        .copied()
        .filter(|at| *at <= base_feet + STOREY_REACH_FEET)
        .max_by(f64::total_cmp);
    let at = below.or_else(|| storeys.values().copied().min_by(f64::total_cmp))?;
    let mut on = storeys.iter().filter(|(_, storey)| **storey == at);
    let (id, _) = on.next()?;
    on.next().is_none().then_some(*id)
}

/// The highest Level whose elevation is at or below `base_feet` (within
/// 1e-3 ft), or `None` when none is, or when two Levels share that
/// elevation.
pub fn level_at_or_below(elevations: &BTreeMap<u32, f64>, base_feet: f64) -> Option<u32> {
    if !base_feet.is_finite() {
        return None;
    }
    let mut best: Option<(u32, f64)> = None;
    let mut tied = false;
    for (&id, &at) in elevations {
        if at > base_feet + 1e-3 {
            continue;
        }
        match best {
            Some((_, seen)) if at < seen => {}
            Some((_, seen)) if at == seen => tied = true,
            _ => {
                best = Some((id, at));
                tied = false;
            }
        }
    }
    if tied { None } else { best.map(|(id, _)| id) }
}

/// The distinct recovered `Level` ElementIds a record's counted reference
/// list names, in list order.
pub fn named_levels(references: &[u64], level_ids: &BTreeSet<u32>) -> Vec<u32> {
    let mut named = Vec::new();
    for slot in references {
        if let Ok(id) = u32::try_from(*slot) {
            if level_ids.contains(&id) && !named.contains(&id) {
                named.push(id);
            }
        }
    }
    named
}

/// The base constraint of an element whose record names exactly two
/// Levels (RE-59): the higher of the two whose elevation is at or below the
/// record's base `base_feet` (within 1e-3 ft), else the lower of the two.
/// `None` unless exactly two Levels are named, both have an elevation and
/// the elevations differ.
///
/// Measured against the storey Revit's own IFC export contains the element
/// in, over every record naming two Levels: Snowdon Towers 650 of 650,
/// 2024_Core_Interior 482 of 482, RE1 Architecture 7 of 7.
pub fn base_constraint_level(
    named: &[u32],
    elevations: &BTreeMap<u32, f64>,
    base_feet: f64,
) -> Option<u32> {
    let [a, b] = named else {
        return None;
    };
    let (ea, eb) = (*elevations.get(a)?, *elevations.get(b)?);
    // Two Levels at one elevation: nothing tells base from top.
    if ea == eb || !base_feet.is_finite() {
        return None;
    }
    let (low, high, high_at) = if ea < eb { (*a, *b, eb) } else { (*b, *a, ea) };
    Some(if high_at <= base_feet + 1e-3 {
        high
    } else {
        low
    })
}

/// The Level of an element whose record names three or more Levels, by its
/// base (#1842, RE-469): the highest named Level whose elevation is at or
/// below `base_feet` (within 1e-3 ft), else the lowest named. `None` unless
/// every named Level has an elevation, and where two named Levels share the
/// deciding elevation.
///
/// Measured on one Revit 2027 structural model, where 48 of 48 columns that
/// name three or more Levels are in the storey Revit's export has them in by
/// it. No model of ours with Revit's export holds such a record.
pub fn below_base_level(
    named: &[u32],
    elevations: &BTreeMap<u32, f64>,
    base_feet: f64,
) -> Option<u32> {
    if named.len() < 3 || !base_feet.is_finite() {
        return None;
    }
    let mut levels: Vec<(u32, f64)> = Vec::with_capacity(named.len());
    for id in named {
        levels.push((*id, *elevations.get(id)?));
    }
    levels.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let chosen = levels
        .iter()
        .rev()
        .find(|(_, at)| *at <= base_feet + 1e-3)
        .or_else(|| levels.first())?;
    let tied = levels.iter().filter(|(_, at)| *at == chosen.1).count() > 1;
    (!tied).then_some(chosen.0)
}

/// The single recovered `Level` ElementId a record's counted
/// reference list names, or `None`.
///
/// Fail closed on both edges: nothing named (the list did not decode,
/// or holds no Level) and more than one distinct Level named.
pub fn unique_level_reference(references: &[u64], level_ids: &BTreeSet<u32>) -> Option<u32> {
    let mut found: Option<u32> = None;
    for slot in references {
        let Ok(id) = u32::try_from(*slot) else {
            continue;
        };
        if !level_ids.contains(&id) {
            continue;
        }
        match found {
            None => found = Some(id),
            Some(seen) if seen == id => {}
            // Two distinct Levels: base and top constraint, with
            // nothing in the bytes saying which is which.
            Some(_) => return None,
        }
    }
    found
}
