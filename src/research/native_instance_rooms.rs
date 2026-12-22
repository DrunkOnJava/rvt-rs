//! The room Revit has a family instance in (RE-551).
//!
//! An element Revit's MEP tools know, a light, a terminal, a fixture or a fitting among them,
//! stores it: `FamInstDesignPropertyManager` of its record, or the electrical one, names a
//! room (`m_idRoom`) and an MEP space (`m_idSpace`). Revit's exports put the element in the
//! room, or, where it names none, in the space.
//!
//! One that stores neither is in the room that holds the centre of its box, or the point its
//! family carries for this, its room calculation point: `Family.m_hasRoomCalculationPoint`
//! says whether it does, and the family's own document has it in a `RoomCalculationPoint`.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::identifier_i64;
use std::collections::{BTreeMap, BTreeSet};

fn options(selected_ids: BTreeSet<u64>, fields: crate::native_document::GraphFields) -> Options {
    Options {
        selected_ids,
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    }
}

/// The id `fields` names at `name`, where it's one of an element.
fn named(fields: &Fv, name: &str) -> Option<u64> {
    let id = u64::try_from(identifier_i64(fields.get(name)?)?).ok()?;
    (id > 0).then_some(id)
}

/// The fields of the first object of `record` of class `class`.
fn object<'a>(record: &'a Record, class: &str) -> Option<&'a Fv> {
    let objects = &record.graph.as_ref()?.objects;
    objects
        .iter()
        .find(|object| object.class_name == class)
        .map(|object| &object.fields)
}

/// The room each of `instances` stores, or else its MEP space, by ElementId.
pub fn stored_rooms(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, u32>> {
    let mut found = BTreeMap::new();
    if instances.is_empty() {
        return Ok(found);
    }
    let options = options(instances.clone(), |_| {
        Some(&["m_id", "m_idRoom", "m_idSpace"])
    });
    extract_graphs(rf, &options, |record| {
        let objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let room = objects
            .filter(|object| object.class_name.ends_with("FamInstDesignPropertyManager"))
            .find_map(|object| {
                named(&object.fields, "m_idRoom").or(named(&object.fields, "m_idSpace"))
            });
        if let Some(room) = room.and_then(|id| u32::try_from(id).ok()) {
            found.insert(record.identity.element_id, room);
        }
        Ok(())
    })?;
    Ok(found)
}

/// Three finite numbers.
fn triple(value: &Fv) -> Option<[f64; 3]> {
    let [x, y, z] = value.as_array()? else {
        return None;
    };
    let read = [x.as_f64()?, y.as_f64()?, z.as_f64()?];
    read.iter().all(|v| v.is_finite()).then_some(read)
}

/// The rotation, by its rows, and the origin of a placement.
fn placement(value: &Fv) -> Option<([[f64; 3]; 3], [f64; 3])> {
    let [a, b, c] = value.get("m_3x3")?.as_array()? else {
        return None;
    };
    Some((
        [triple(a)?, triple(b)?, triple(c)?],
        triple(value.get("m_or")?)?,
    ))
}

/// The room calculation point of each of `families` whose document has one, in the family's
/// coordinates.
fn points_of_families(
    rf: &mut RevitFile,
    families: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, [f64; 3]>> {
    const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let class = BTreeSet::from(["RoomCalculationPoint".to_string()]);
    let records = crate::native_family_forms::family_records_in(
        rf,
        families,
        &class,
        &NATIVE_RELEASES,
        None,
    )?;
    let point = |graph: &crate::native_parameters::ObjectGraph| {
        let object = |class: &str| {
            let object = graph.objects.iter().find(|o| o.class_name == class)?;
            Some(&object.fields)
        };
        let own = placement(object("RoomCalculationPoint")?.get("m_trf")?)?;
        (own == (IDENTITY, [0.0; 3])).then_some(())?;
        triple(object("GPoint")?.get("m_coord")?)
    };
    Ok(records
        .iter()
        .filter_map(|(family, records)| match &records[..] {
            [(_, graph)] => Some((*family, point(graph)?)),
            _ => None,
        })
        .collect())
}

/// Where each of `instances`, by ElementId with its family type, has its family's room
/// calculation point, in the project's coordinates: `None` for one that isn't read. An
/// instance whose family carries none is left out.
pub fn own_points(
    rf: &mut RevitFile,
    instances: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, Option<[f64; 3]>>> {
    let mut found = BTreeMap::new();
    if instances.is_empty() {
        return Ok(found);
    }
    let mut families: BTreeSet<u64> = BTreeSet::new();
    let of_class = Options {
        selected_classes: BTreeSet::from(["Family".to_string()]),
        ..options(BTreeSet::new(), |_| {
            Some(&["m_id", "m_hasRoomCalculationPoint"])
        })
    };
    extract_graphs(rf, &of_class, |record| {
        let has = object(&record, "Family")
            .and_then(|family| family.get("m_hasRoomCalculationPoint")?.as_bool());
        if has == Some(true) {
            families.insert(record.identity.element_id);
        }
        Ok(())
    })?;
    if families.is_empty() {
        return Ok(found);
    }
    let mut family_of: BTreeMap<u64, u64> = BTreeMap::new();
    let types = instances.values().copied().collect();
    let options_of_types = options(types, |_| Some(&["m_id", "m_familyId"]));
    extract_graphs(rf, &options_of_types, |record| {
        let family = object(&record, "FamilySymbol").and_then(|of| named(of, "m_familyId"));
        if let Some(family) = family.filter(|family| families.contains(family)) {
            family_of.insert(record.identity.element_id, family);
        }
        Ok(())
    })?;
    let with_one: BTreeSet<u64> = instances
        .iter()
        .filter(|(_, of)| family_of.contains_key(of))
        .map(|(id, _)| *id)
        .collect();
    if with_one.is_empty() {
        return Ok(found);
    }
    let points = points_of_families(rf, &families)?;
    found.extend(with_one.iter().map(|id| (*id, None)));
    let placed = options(with_one, |_| {
        Some(&["m_id", "m_flippedX", "m_flippedY", "m_Trf"])
    });
    extract_graphs(rf, &placed, |record| {
        let id = record.identity.element_id;
        let point = || {
            let [x, y, z] = *points.get(family_of.get(instances.get(&id)?)?)?;
            let instance = object(&record, "FamilyInstance")?;
            let (rows, origin) = placement(object(&record, "InstanceInfo")?.get("m_Trf")?)?;
            // A flipped instance is drawn by a mirrored symbol, which the point isn't.
            let flip = |name: &str| {
                Some(if instance.get(name)?.as_bool()? {
                    -1.0
                } else {
                    1.0
                })
            };
            let (x, y) = (x * flip("m_flippedX")?, y * flip("m_flippedY")?);
            let at = |row: usize| {
                let [a, b, c] = rows[row];
                origin[row] + a * x + b * y + c * z
            };
            Some([at(0), at(1), at(2)])
        };
        found.insert(id, point());
        Ok(())
    })?;
    Ok(found)
}
