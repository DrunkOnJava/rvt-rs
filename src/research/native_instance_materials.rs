//! The materials a family instance's own parameters give it, from its native
//! record (RE-200, #355).
//!
//! A family instance's record holds its instance parameter values in the
//! `FamilyParams` object its `m_pInstParams` points to: one `m_params` entry
//! per parameter, whose `m_elemId` is the value of an ElementId parameter. A
//! material parameter's value is a material's ElementId. Geometry bound to
//! such a parameter has no fixed material in its type's map (RE-82: the
//! value is unset), so the instance's value is its material. On the R2025
//! models, the window trims and muntins of `12_Rooms_Door_Windows.rvt` to
//! `17_Rooms_Stairs_Spiral.rvt` have only unset values in their types' maps,
//! and their instance parameters name Revit's set on every one (RE-200).

use crate::native_json::identifier_i64;
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document, native_metadata::identifier};
use std::collections::{BTreeMap, BTreeSet};

/// `STRUCTURAL_MATERIAL_PARAM`, the BuiltInParameter of a structural member's material.
const STRUCTURAL_MATERIAL: i64 = -1_005_500;

/// The fields [`structural_types`] and [`own_structural_materials`] read.
fn structural_material_fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_params",
        "m_geomTag2MaterialId",
        "m_renderStyleId",
    ])
}

/// The value a record's own parameters give Structural Material, -1 where it is unset.
fn structural_material(graph: &ObjectGraph) -> Option<i64> {
    parameter_elements(graph)
        .find(|(parameter, _)| *parameter == STRUCTURAL_MATERIAL)
        .map(|(_, element)| element)
}

/// The elements a record's parameters name, by parameter: a material's, a level's, -1.
fn parameter_elements(graph: &ObjectGraph) -> impl Iterator<Item = (i64, i64)> + '_ {
    let params = graph
        .objects
        .iter()
        .find(|object| object.class_name == "FamilyParams")
        .and_then(|params| params.fields.get("m_params")?.as_array());
    params.into_iter().flatten().filter_map(|value| {
        let parameter = identifier_i64(value.get("m_paramId")?)?;
        Some((parameter, identifier_i64(value.get("m_elemId")?)?))
    })
}

/// Where the types of structural elements take their material from (RE-547).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct StructuralTypes {
    /// The family types that draw everything in their Structural Material: every value of
    /// the type's material map is the parameter's. An instance may have its own. Whether the
    /// type sets it: where it doesn't, its parts are unset too, and could be another
    /// parameter's.
    pub by_parameter: BTreeMap<u64, bool>,
    /// The wall foundation types, with the material each is drawn in.
    pub foundations: BTreeMap<u64, u32>,
}

/// Those of `types` that take their material from one place (RE-547).
pub fn structural_types(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
) -> anyhow::Result<StructuralTypes> {
    let mut found = StructuralTypes::default();
    if types.is_empty() {
        return Ok(found);
    }
    let options = native_document::Options {
        selected_ids: types.clone(),
        graph_fields: Some(structural_material_fields),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let Some((graph, root)) = record
            .graph
            .as_ref()
            .and_then(|graph| Some((graph, &graph.objects.first()?.fields)))
        else {
            return Ok(());
        };
        match record.class_name.as_deref() {
            Some("FamilySymbol") => {
                let map = root
                    .get("m_geomTag2MaterialId")
                    .and_then(|map| map.as_array());
                let one = structural_material(graph).filter(|value| {
                    map.is_some_and(|map| {
                        !map.is_empty()
                            && map.iter().all(|entry| {
                                entry.get("second").and_then(identifier_i64) == Some(*value)
                            })
                    })
                });
                found
                    .by_parameter
                    .extend(one.map(|material| (id, material > 0)));
            }
            Some("ContFootingType") => {
                let material = root
                    .get("m_renderStyleId")
                    .and_then(identifier_i64)
                    .and_then(|material| u32::try_from(material).ok());
                found
                    .foundations
                    .extend(material.map(|material| (id, material)));
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(found)
}

/// The Structural Material each of `instances` has of its own, by the instance's ElementId
/// (RE-547); each is given with whether its type sets one. An instance that leaves it to its
/// type is left out, and one whose type sets none and that sets another of `materials` too:
/// Revit's exports draw such a beam in that one, its finish.
pub fn own_structural_materials(
    rf: &mut RevitFile,
    instances: &BTreeMap<u64, bool>,
    materials: &BTreeSet<u32>,
) -> anyhow::Result<BTreeMap<u64, u32>> {
    let mut own = BTreeMap::new();
    if instances.is_empty() {
        return Ok(own);
    }
    let options = native_document::Options {
        selected_ids: instances.keys().copied().collect(),
        graph_fields: Some(structural_material_fields),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let graph = record.graph.as_ref();
        if let (Some(graph), Some("FamilyInstance")) = (graph, record.class_name.as_deref()) {
            let another = || {
                parameter_elements(graph).any(|(parameter, element)| {
                    parameter != STRUCTURAL_MATERIAL
                        && u32::try_from(element).is_ok_and(|id| materials.contains(&id))
                })
            };
            let material = structural_material(graph)
                .and_then(|material| u32::try_from(material).ok())
                .filter(|_| instances.get(&id) == Some(&true) || !another());
            own.extend(material.map(|material| (id, material)));
        }
        Ok(())
    })?;
    Ok(own)
}

/// What an instance's own parameters put in the place of one of its type's materials.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Replacement {
    pub own: BTreeSet<u32>,
    /// Whether another parameter of the type has the same material and the instance leaves
    /// it: what is drawn by that one keeps it.
    pub kept: bool,
}

/// The materials a record's parameters name, by parameter. An unset one is left out.
fn material_parameters(graph: &ObjectGraph, materials: &BTreeSet<u32>) -> BTreeMap<i64, u32> {
    let params = graph
        .objects
        .iter()
        .find(|object| object.class_name == "FamilyParams")
        .and_then(|params| params.fields.get("m_params")?.as_array());
    params
        .into_iter()
        .flatten()
        .filter_map(|value| {
            let material = u32::try_from(identifier_i64(value.get("m_elemId")?)?).ok()?;
            let parameter = identifier_i64(value.get("m_paramId")?)?;
            materials
                .contains(&material)
                .then_some((parameter, material))
        })
        .collect()
}

/// The materials each of `instances`, by ElementId with its type's, sets for a parameter of
/// its own where its type sets another (RE-549), by the type's material. An instance that
/// sets none is left out.
pub fn own_parameter_materials(
    rf: &mut RevitFile,
    instances: &BTreeMap<u64, u64>,
    materials: &BTreeSet<u32>,
) -> anyhow::Result<BTreeMap<u64, BTreeMap<u32, Replacement>>> {
    let mut replaced = BTreeMap::new();
    if instances.is_empty() {
        return Ok(replaced);
    }
    let options = |selected_ids: BTreeSet<u64>| native_document::Options {
        selected_ids,
        graph_fields: Some(structural_material_fields),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    let mut types: BTreeMap<u64, BTreeMap<i64, u32>> = BTreeMap::new();
    let ids = instances.values().copied().collect();
    native_document::extract_graphs(rf, &options(ids), |record| {
        if let Some(graph) = record.graph.as_ref() {
            let of_type = material_parameters(graph, materials);
            if !of_type.is_empty() {
                types.insert(record.identity.element_id, of_type);
            }
        }
        Ok(())
    })?;
    let ids = instances
        .iter()
        .filter(|(_, of)| types.contains_key(of))
        .map(|(id, _)| *id)
        .collect::<BTreeSet<u64>>();
    if ids.is_empty() {
        return Ok(replaced);
    }
    native_document::extract_graphs(rf, &options(ids), |record| {
        let id = record.identity.element_id;
        let (Some(graph), Some(of_type)) = (
            record.graph.as_ref(),
            instances.get(&id).and_then(|of| types.get(of)),
        ) else {
            return Ok(());
        };
        let own = material_parameters(graph, materials);
        let mut found: BTreeMap<u32, Replacement> = BTreeMap::new();
        for (parameter, material) in of_type {
            match own.get(parameter).filter(|own| *own != material) {
                Some(own) => {
                    found.entry(*material).or_default().own.insert(*own);
                }
                None => found.entry(*material).or_default().kept = true,
            }
        }
        found.retain(|_, replacement| !replacement.own.is_empty());
        if !found.is_empty() {
            replaced.insert(id, found);
        }
        Ok(())
    })?;
    Ok(replaced)
}

/// The materials among the instance parameter values of each of
/// `instances`, by the instance's ElementId, in the order its parameters
/// hold them, each once. An ElementId that is not one of `materials` is not
/// a material value (a parameter can name another element). An instance
/// with no material value is left out. Errs where the native record path
/// does not read the file's release.
pub fn instance_parameter_materials(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
    materials: &BTreeSet<u32>,
) -> anyhow::Result<BTreeMap<u64, Vec<u32>>> {
    let mut out: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
    if instances.is_empty() {
        return Ok(out);
    }
    let options = native_document::Options {
        selected_ids: instances.clone(),
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let Some(root) = graph.objects.first() else {
            return Ok(());
        };
        if root.class_name != "FamilyInstance" {
            return Ok(());
        }
        // Only the object the root's own `m_pInstParams` points to: the
        // record's graph can hold other parameter objects.
        let Some(offset) = root
            .fields
            .get("m_pInstParams")
            .and_then(|pointer| pointer["offset"].as_u64())
        else {
            return Ok(());
        };
        let Some(target) = graph
            .edges
            .iter()
            .find(|edge| edge.source_object_index == 0 && edge.pointer_offset as u64 == offset)
            .and_then(|edge| graph.objects.get(edge.target_object_index))
        else {
            return Ok(());
        };
        if target.class_name != "FamilyParams" {
            return Ok(());
        }
        let Some(params) = target.fields.get("m_params").and_then(|v| v.as_array()) else {
            return Ok(());
        };
        let mut found: Vec<u32> = Vec::new();
        for value in params {
            let Some(id) = value
                .get("m_elemId")
                .and_then(|id| identifier(id).ok())
                .and_then(|id| u32::try_from(id).ok())
            else {
                continue;
            };
            if materials.contains(&id) && !found.contains(&id) {
                found.push(id);
            }
        }
        if !found.is_empty() {
            out.insert(record.identity.element_id, found);
        }
        Ok(())
    })?;
    Ok(out)
}
