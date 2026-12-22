//! The materials a family type's geometry is drawn in, from the type's
//! native record (RE-203, #355).
//!
//! RE-82 reads a type's geometry-material map by scanning its value block
//! for a counted map of material ElementIds. The map is the type's
//! `FamilySymbol.m_geomTag2MaterialId`: its keys are geometry tags, its
//! values material ElementIds, −1 where the type fixes no material (RE-149).
//! Where the type nests a component Revit exports as an element of its own,
//! the scan also picks up the component's materials: Snowdon Towers' 21
//! "Counter Top w Sink Hole" take their sink's three appliance materials as
//! well as "Counter Top". Read by name, the map holds "Counter Top" alone,
//! Revit's set (RE-203). Geometry mapped to −1 is exported as one more
//! material, `<Unnamed>` (RE-149). The scan also takes for a map any count
//! followed by a number that is a material's ElementId, and in a project made
//! from a template those are as small as 540: `rme_advanced`'s fittings and
//! air terminals, whose maps are all −1, were "Wood - Laminated" (RE-525).
//! Revit 2015 to 2023 hold the same map with a 4-byte id (RE-473).

use crate::native_json::{element_id, identifier_i64};
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// A type's geometry materials: the materials its map names, in map order,
/// each once, and whether it also maps geometry to no material (−1).
#[derive(Clone, Debug, Default)]
pub struct GeometryMaterials {
    pub materials: Vec<u32>,
    pub unset: bool,
    /// The type's family (`m_familyId`).
    pub family: Option<u64>,
}

/// The materials each of `types` maps its geometry to, by the type's
/// ElementId: the values of its `m_geomTag2MaterialId` that are among
/// `materials`, and whether any value is −1. A type whose map names none of
/// them is left out. Errs on a release before Revit 2015.
pub fn geometry_materials(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
    materials: &BTreeSet<u32>,
) -> anyhow::Result<BTreeMap<u64, GeometryMaterials>> {
    Ok(geometry_maps(rf, types, materials)?.0)
}

/// A type's `m_geomTag2MaterialId` that holds entries, whatever its values.
#[derive(Clone, Debug, Default)]
pub struct GeometryMap {
    /// Every value is −1: no geometry has a material of its own.
    pub all_unset: bool,
    /// The type's family (`m_familyId`).
    pub family: Option<u64>,
}

/// The types of a [`geometry_maps`] read: what their maps name, which hold
/// any entry, and which were read at all.
pub type TypeMaps = (
    BTreeMap<u64, GeometryMaterials>,
    BTreeMap<u64, GeometryMap>,
    BTreeSet<u64>,
);

/// [`geometry_materials`], each type of `types` whose
/// `m_geomTag2MaterialId` holds any entry, whatever its values: a type with
/// geometry, though its map may name no material (every value −1, RE-149)
/// or only materials not among `materials` (RE-299); and every type whose
/// record the read decoded with that field, so a caller can tell a type
/// whose map is empty from one the read did not reach (#1247).
pub fn geometry_maps(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
    materials: &BTreeSet<u32>,
) -> anyhow::Result<TypeMaps> {
    let mut out = BTreeMap::new();
    let mut mapped = BTreeMap::new();
    let mut read = BTreeSet::new();
    if types.is_empty() {
        return Ok((out, mapped, read));
    }
    let options = native_document::Options {
        selected_ids: types.clone(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(root) = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
        else {
            return Ok(());
        };
        let Some(map) = root
            .fields
            .get("m_geomTag2MaterialId")
            .and_then(crate::graph_value::Fv::as_array)
        else {
            return Ok(());
        };
        read.insert(record.identity.element_id);
        let mut found = GeometryMaterials {
            family: root.fields.get("m_familyId").and_then(element_id),
            ..GeometryMaterials::default()
        };
        if !map.is_empty() {
            let all_unset = map
                .iter()
                .all(|entry| entry.get("second").and_then(identifier_i64) == Some(-1));
            mapped.insert(
                record.identity.element_id,
                GeometryMap {
                    all_unset,
                    family: found.family,
                },
            );
        }
        for entry in map {
            let Some(id) = entry.get("second").and_then(identifier_i64) else {
                continue;
            };
            if id == -1 {
                found.unset = true;
            } else if let Some(id) = u32::try_from(id)
                .ok()
                .filter(|id| materials.contains(id) && !found.materials.contains(id))
            {
                found.materials.push(id);
            }
        }
        if !found.materials.is_empty() {
            out.insert(record.identity.element_id, found);
        }
        Ok(())
    })?;
    Ok((out, mapped, read))
}
