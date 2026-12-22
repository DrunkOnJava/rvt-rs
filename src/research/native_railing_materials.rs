//! The materials a railing is drawn in, from the native records of its parts (RE-548).
//!
//! A `BaseRailing` names its type (`m_stairsRailingAttrId`), the symbol that holds its shape
//! (`m_baseRailingSymbolId`) and its top and hand rails (`m_continuousRailIds`). Its materials
//! are those of the parts it has:
//!
//! - its other rails, which the type lists, from Revit 2019 on in a `NonContinuousRailInfo`
//!   each (`m_materialId`), before that together in its `RailStructure` (`m_materialIds`), a
//!   rail that has none being in its category's;
//! - its top rail and hand rails (`TopRail`, `HandRail`), each in its own type's
//!   (`m_typeId`, `m_materialId`);
//! - the supports of its hand rails (`m_supportIds`), and the balusters, posts and panels
//!   placed in it (each `InstanceInfo` of the symbol), in the material map of their family
//!   type (`m_geomTag2MaterialId`, RE-82).
//!
//! What the type lists isn't it: a short railing may have room for no baluster, and a hand
//! rail's type may name a support that no hand rail of the railing has. A part whose material
//! is unset is in `<Unnamed>` in Revit's exports.

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_stair_materials::PartMaterials;
use crate::partition_materials::native_category_material;
use std::collections::{BTreeMap, BTreeSet};

/// `OST_StairsRailingRail`.
const RAILS: i64 = -2_000_128;
/// The categories of balusters, and of hand rails, top rails and their supports and ends.
const OTHER_PARTS: [i64; 5] = [-2_000_127, -2_000_946, -2_000_947, -2_000_948, -2_000_949];

fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_stairsRailingAttrId",
        "m_baseRailingSymbolId",
        "m_continuousRailIds",
        "m_typeId",
        "m_supportIds",
        "m_materialId",
        "m_materialIds",
        "m_masterSymbolId",
        "m_symbolId",
        "m_geomTag2MaterialId",
    ])
}

/// Runs `each` over the current record of each of `ids`.
fn read(
    rf: &mut RevitFile,
    ids: BTreeSet<u64>,
    mut each: impl FnMut(&str, &Record),
) -> anyhow::Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let options = Options {
        selected_ids: ids,
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        if let Some(class) = record.class_name.clone() {
            each(&class, &record);
        }
        Ok(())
    })?;
    Ok(())
}

/// The ids `record`'s objects of class `class` name at `field`, one each or a list, -1 for
/// one that is unset.
fn named(record: &Record, class: &str, field: &str) -> Vec<i64> {
    let objects = record.graph.iter().flat_map(|graph| &graph.objects);
    objects
        .filter(|object| object.class_name == class)
        .filter_map(|object| object.fields.get(field))
        .flat_map(|value| value.as_array().unwrap_or(std::slice::from_ref(value)))
        .filter_map(identifier_i64)
        .collect()
}

/// The ids in `record`'s list `field`, each an id or a pair whose second is one.
fn listed(record: &Record, field: &str) -> Vec<u64> {
    let root = record
        .graph
        .as_ref()
        .and_then(|graph| graph.objects.first());
    let list = root.and_then(|root| root.fields.get(field)?.as_array());
    list.into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = identifier_i64(entry.get("second").unwrap_or(entry))?;
            u64::try_from(id).ok()
        })
        .collect()
}

/// What a railing's record names: its type, its symbol, and its top and hand rails.
struct Railing {
    of: u64,
    symbol: u64,
    continuous: Vec<u64>,
}

/// The materials of each of `railings`, by ElementId. One is left out where a record of its
/// parts isn't read, and where a part other than its rails has no material of its own but
/// its category has: what Revit writes there isn't measured.
pub fn railing_materials(
    rf: &mut RevitFile,
    railings: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, PartMaterials>> {
    let material = |id: i64| u32::try_from(id).ok();
    let positive = |ids: Vec<i64>| -> Vec<u64> {
        ids.into_iter()
            .filter_map(|id| u64::try_from(id).ok())
            .collect()
    };
    let mut parts: BTreeMap<u64, Railing> = BTreeMap::new();
    read(rf, railings.clone(), |class, record| {
        let root = |field| positive(named(record, class, field)).first().copied();
        let both = root("m_stairsRailingAttrId").zip(root("m_baseRailingSymbolId"));
        if let (Some((of, symbol)), "BaseRailing") = (both, class) {
            let continuous = listed(record, "m_continuousRailIds");
            let railing = Railing {
                of,
                symbol,
                continuous,
            };
            parts.insert(record.identity.element_id, railing);
        }
    })?;
    // The types' rails, the family types placed in the symbols, and each top or hand rail's
    // type and supports.
    let mut rails: BTreeMap<u64, PartMaterials> = BTreeMap::new();
    let mut placed: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    let mut continuous: BTreeMap<u64, (u64, Vec<u64>)> = BTreeMap::new();
    let ids = parts
        .values()
        .flat_map(|railing| {
            [railing.of, railing.symbol]
                .into_iter()
                .chain(railing.continuous.iter().copied())
        })
        .collect();
    read(rf, ids, |class, record| {
        let id = record.identity.element_id;
        match class {
            "StairsRailingAttr" => {
                let mut own = named(record, "NonContinuousRailInfo", "m_materialId");
                own.extend(named(record, "RailStructure", "m_materialIds"));
                rails.insert(id, own.into_iter().map(material).collect());
            }
            "BaseRailingSym" => {
                let symbols = positive(named(record, "InstanceInfo", "m_symbolId"));
                placed.insert(id, symbols);
            }
            "TopRail" | "HandRail" => {
                let of = positive(named(record, class, "m_typeId"));
                if let Some(of) = of.first() {
                    continuous.insert(id, (*of, listed(record, "m_supportIds")));
                }
            }
            _ => {}
        }
    })?;
    // Each support's family type.
    let mut supports: BTreeMap<u64, u64> = BTreeMap::new();
    let ids = continuous
        .values()
        .flat_map(|(_, supports)| supports.iter().copied())
        .collect();
    read(rf, ids, |class, record| {
        let of = positive(named(record, class, "m_masterSymbolId"));
        if let (Some(of), "FamilyInstance") = (of.first(), class) {
            supports.insert(record.identity.element_id, *of);
        }
    })?;
    // What each top or hand rail type and each family type is drawn in.
    let mut drawn: BTreeMap<u64, PartMaterials> = BTreeMap::new();
    let ids = continuous
        .values()
        .map(|(of, _)| *of)
        .chain(supports.values().copied())
        .chain(placed.values().flatten().copied())
        .collect();
    read(rf, ids, |class, record| {
        let materials: PartMaterials = match class {
            "TopRailType" | "HandRailType" => named(record, class, "m_materialId")
                .into_iter()
                .map(material)
                .collect(),
            "FamilySymbol" => record
                .graph
                .as_ref()
                .and_then(|graph| {
                    let map = graph.objects.first()?.fields.get("m_geomTag2MaterialId")?;
                    map.as_array()
                })
                .into_iter()
                .flatten()
                .filter_map(|entry| identifier_i64(entry.get("second")?))
                .map(material)
                .collect(),
            _ => return,
        };
        drawn.insert(record.identity.element_id, materials);
    })?;
    let rails_category = native_category_material(rf, RAILS)?;
    let mut other_category = false;
    for category in OTHER_PARTS {
        other_category |= native_category_material(rf, category)?.is_some();
    }
    let of_railing = |railing: &Railing| -> Option<PartMaterials> {
        let mut types: BTreeSet<u64> = placed.get(&railing.symbol)?.iter().copied().collect();
        for part in &railing.continuous {
            let (of, held_by) = continuous.get(part)?;
            types.insert(*of);
            for support in held_by {
                types.insert(*supports.get(support)?);
            }
        }
        let mut found = PartMaterials::new();
        for of in &types {
            found.extend(drawn.get(of)?.iter().copied());
        }
        if other_category && found.contains(&None) {
            return None;
        }
        let own = rails.get(&railing.of)?.iter();
        found.extend(own.map(|own| own.or(rails_category)));
        (!found.is_empty()).then_some(found)
    };
    Ok(parts
        .iter()
        .filter_map(|(id, railing)| Some((*id, of_railing(railing)?)))
        .collect())
}
