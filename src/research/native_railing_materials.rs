//! The materials a railing is drawn in, from the native records of its parts (RE-548).
//!
//! A `BaseRailing` names its type (`m_stairsRailingAttrId`) and the symbol that holds its
//! shape (`m_baseRailingSymbolId`). Its materials are those of:
//!
//! - its rails, the `NonContinuousRailInfo` of the type (`m_materialId`), a rail that has none
//!   being in its category's;
//! - its top rail and hand rails, whose types the type names (`TopRailType`, `HandRailType`,
//!   `m_materialId`);
//! - the balusters, posts and panels placed in it: each `InstanceInfo` of the symbol names a
//!   family type, whose material map (`m_geomTag2MaterialId`, RE-82) has them. The type's list
//!   of balusters isn't it: a short railing may have room for none.
//!
//! A part whose material is unset is in `<Unnamed>` in Revit's exports.

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::identifier_i64;
use crate::native_stair_materials::PartMaterials;
use crate::partition_materials::native_category_material;
use std::collections::{BTreeMap, BTreeSet};

/// `OST_StairsRailingRail`.
const RAILS: i64 = -2_000_128;
/// The categories of balusters, hand rails and top rails.
const OTHER_PARTS: [i64; 3] = [-2_000_127, -2_000_946, -2_000_947];

fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_stairsRailingAttrId",
        "m_baseRailingSymbolId",
        "m_topRailTypeId",
        "m_primaryHandRailTypeId",
        "m_secondaryHandRailTypeId",
        "m_materialId",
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

/// The ids `record`'s objects of class `class` name at `field`, -1 for one that is unset.
fn named(record: &Record, class: &str, field: &str) -> Vec<i64> {
    let objects = record.graph.iter().flat_map(|graph| &graph.objects);
    objects
        .filter(|object| object.class_name == class)
        .filter_map(|object| identifier_i64(object.fields.get(field)?))
        .collect()
}

/// A railing type: its rails' materials, and its top and hand rails' types.
#[derive(Debug, Default, Clone)]
struct RailingType {
    rails: PartMaterials,
    continuous: BTreeSet<u64>,
}

/// The materials of each of `railings`, by ElementId. One is left out where a record of its
/// parts isn't read, and where a baluster, top rail or hand rail has no material of its own
/// but its category has: what Revit writes there isn't measured.
pub fn railing_materials(
    rf: &mut RevitFile,
    railings: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, PartMaterials>> {
    // Each railing's type and symbol.
    let mut parts: BTreeMap<u64, [u64; 2]> = BTreeMap::new();
    read(rf, railings.clone(), |class, record| {
        let root = |field| {
            let id = named(record, class, field).first().copied()?;
            u64::try_from(id).ok()
        };
        let both = root("m_stairsRailingAttrId").zip(root("m_baseRailingSymbolId"));
        if let (Some((of, symbol)), "BaseRailing") = (both, class) {
            parts.insert(record.identity.element_id, [of, symbol]);
        }
    })?;
    let material = |id: i64| u32::try_from(id).ok();
    let mut types: BTreeMap<u64, RailingType> = BTreeMap::new();
    let mut placed: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
    let ids = parts.values().flatten().copied().collect();
    read(rf, ids, |class, record| {
        let id = record.identity.element_id;
        match class {
            "StairsRailingAttr" => {
                let rails = named(record, "NonContinuousRailInfo", "m_materialId");
                let continuous = [
                    "m_topRailTypeId",
                    "m_primaryHandRailTypeId",
                    "m_secondaryHandRailTypeId",
                ]
                .iter()
                .flat_map(|field| named(record, class, field))
                .filter_map(|id| u64::try_from(id).ok())
                .collect();
                types.insert(
                    id,
                    RailingType {
                        rails: rails.into_iter().map(material).collect(),
                        continuous,
                    },
                );
            }
            "BaseRailingSym" => {
                let symbols = named(record, "InstanceInfo", "m_symbolId");
                placed.insert(
                    id,
                    symbols
                        .into_iter()
                        .filter_map(|id| u64::try_from(id).ok())
                        .collect(),
                );
            }
            _ => {}
        }
    })?;
    // What each top rail, hand rail and placed family type is drawn in.
    let mut drawn: BTreeMap<u64, PartMaterials> = BTreeMap::new();
    let ids = types
        .values()
        .flat_map(|of| &of.continuous)
        .chain(placed.values().flatten())
        .copied()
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
    let rails_category = native_category_material(rf, RAILS).unwrap_or(None);
    let mut other_category = false;
    for category in OTHER_PARTS {
        other_category |= native_category_material(rf, category)
            .unwrap_or(None)
            .is_some();
    }
    let of_railing = |[of, symbol]: &[u64; 2]| -> Option<PartMaterials> {
        let of = types.get(of)?;
        let mut others = PartMaterials::new();
        for part in of.continuous.iter().chain(placed.get(symbol)?) {
            others.extend(drawn.get(part)?.iter().copied());
        }
        if other_category && others.contains(&None) {
            return None;
        }
        let rails = of.rails.iter().map(|own| own.or(rails_category));
        others.extend(rails);
        (!others.is_empty()).then_some(others)
    };
    Ok(parts
        .iter()
        .filter_map(|(id, parts)| Some((*id, of_railing(parts)?)))
        .collect())
}
