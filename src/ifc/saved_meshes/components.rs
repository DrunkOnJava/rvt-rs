//! Saved bodies of framing families assembled from nested instances.
//!
//! The #2357 model has framing owners with no surfaces of their own. Their
//! visible component references have identity transforms because each target
//! already holds graphics in document coordinates. Confirm those references
//! against both instances' native records. Shared components already exported
//! with their saved meshes contribute through their own IFC element. Fold the
//! saved surfaces of the other components into their framing owner's body.

use super::{IfcEntity, IfcModel, Primitive, PropertyValue, SAVED_MESH_BODY_SOURCE, SolidShape};
use crate::{
    RevitFile,
    control::WalkerControl,
    native_document,
    native_graphics_traversal::VIEW_COMPONENT_DIAGNOSTIC,
    native_metadata::identifier,
    native_saved_mesh::{GraphicsMeshes, recovery::SavedMeshRecovery},
};
use std::collections::{BTreeMap, BTreeSet};

/// References from a graphics walk with no other unresolved branches.
pub(super) fn document_components(meshes: &GraphicsMeshes) -> Option<Vec<u64>> {
    let mut refs = meshes.document_components.clone();
    if meshes.unbounded_faces != 0
        || meshes.has_collapsed_ruled_profile
        || refs.len() != meshes.diagnostics.len()
        || !meshes
            .diagnostics
            .iter()
            .all(|message| message.ends_with(VIEW_COMPONENT_DIAGNOSTIC))
    {
        return None;
    }
    refs.sort_unstable();
    Some(refs)
}

struct FamilyParts {
    owner: Option<u64>,
    children: Vec<u64>,
}

fn family_parts(
    rf: &mut RevitFile,
    parents: &BTreeMap<u64, (usize, Vec<u64>)>,
    exported: &BTreeMap<u64, bool>,
    control: &WalkerControl,
) -> anyhow::Result<BTreeMap<u64, FamilyParts>> {
    let mut read = BTreeMap::new();
    let mut requested = BTreeSet::new();
    let mut frontier: BTreeSet<u64> = parents.keys().copied().collect();
    // Use the native graph depth budget for the separate record traversal too.
    for _ in 0..crate::native_parameters::GraphLimits::default().max_depth {
        if frontier.is_empty() {
            break;
        }
        control.check()?;
        requested.extend(frontier.iter().copied());
        let options = native_document::Options {
            selected_ids: std::mem::take(&mut frontier),
            graph_fields: Some(|_| {
                Some(&["m_id", "m_invisible", "m_subInstTable", "m_superInstanceId"])
            }),
            ..Default::default()
        };
        native_document::extract_graphs(rf, &options, |record| {
            let id = record.identity.element_id;
            let Some(root) = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first())
            else {
                return Ok(());
            };
            if root.class_name != "FamilyInstance"
                || root.fields["m_invisible"].as_bool() != Some(false)
            {
                return Ok(());
            }
            let Ok(owner) = identifier(&root.fields["m_superInstanceId"]) else {
                return Ok(());
            };
            let Some(entries) = root.fields["m_subInstTable"].as_array() else {
                return Ok(());
            };
            let mut children = Vec::with_capacity(entries.len());
            for entry in entries {
                let Ok(child) =
                    identifier(&entry["first"]).and_then(|value| Ok(u64::try_from(value)?))
                else {
                    return Ok(());
                };
                children.push(child);
            }
            children.sort_unstable();
            if parents.get(&id).is_some_and(|(_, refs)| refs != &children) {
                return Ok(());
            }
            if parents.contains_key(&id) || !exported.contains_key(&id) {
                frontier.extend(children.iter().filter(|child| !requested.contains(child)));
            }
            read.insert(
                id,
                FamilyParts {
                    owner: u64::try_from(owner).ok(),
                    children,
                },
            );
            Ok(())
        })?;
    }
    Ok(read)
}

/// Follow only reciprocal native relationships and complete Saved meshes.
/// An exported child must already provide saved geometry in its own IFC body.
fn missing_surfaces<'a>(
    id: u64,
    family: &BTreeMap<u64, FamilyParts>,
    graphics: &'a BTreeMap<u64, GraphicsMeshes>,
    exported: &BTreeMap<u64, bool>,
) -> Option<Vec<&'a Primitive>> {
    let mut pending: Vec<_> = family
        .get(&id)?
        .children
        .iter()
        .map(|&child| (id, child))
        .collect();
    let mut seen = BTreeSet::from([id]);
    let mut surfaces = Vec::new();
    let mut vertices = 0u32;
    while let Some((owner, child)) = pending.pop() {
        let record = family.get(&child)?;
        if !seen.insert(child) || record.owner != Some(owner) {
            return None;
        }
        if let Some(&saved_body) = exported.get(&child) {
            if !saved_body || !record.children.is_empty() {
                return None;
            }
            continue;
        }
        let mesh = graphics.get(&child)?;
        if document_components(mesh)? != record.children
            || (mesh.primitives.is_empty() && record.children.is_empty())
        {
            return None;
        }
        for primitive in &mesh.primitives {
            vertices = vertices.checked_add(u32::try_from(primitive.vertices.len()).ok()?)?;
            surfaces.push(primitive);
        }
        pending.extend(
            record
                .children
                .iter()
                .map(|&descendant| (child, descendant)),
        );
    }
    Some(surfaces)
}

pub(super) fn attach(
    rf: &mut RevitFile,
    model: &mut IfcModel,
    options: &native_document::Options,
    recovery: Option<SavedMeshRecovery>,
    control: &WalkerControl,
    parents: BTreeMap<u64, (usize, Vec<u64>)>,
) -> anyhow::Result<Vec<(usize, usize)>> {
    if parents.is_empty() {
        return Ok(Vec::new());
    }
    let mut exported = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            solid_shape,
            property_set,
            ..
        } = entity
        else {
            continue;
        };
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        let saved_body = solid_shape.is_some() && property_set.as_ref().is_some_and(|set| {
            set.properties.iter().any(|property| property.name == "BodySource"
                && matches!(&property.value, PropertyValue::Text(text) if text == SAVED_MESH_BODY_SOURCE))
        });
        // An ambiguous tag cannot vouch for a component.
        exported
            .entry(id)
            .and_modify(|body| *body = false)
            .or_insert(saved_body);
    }
    let family = family_parts(rf, &parents, &exported, control)?;
    let parents: Vec<_> = parents
        .into_iter()
        .filter_map(|(id, (index, refs))| {
            let root = family.get(&id)?;
            (root.owner.is_none() && root.children == refs).then_some((id, index))
        })
        .collect();
    if parents.is_empty() {
        return Ok(Vec::new());
    }

    let mut options = options.clone();
    options.selected_ids = family
        .keys()
        .filter(|id| !exported.contains_key(id))
        .copied()
        .collect();
    let mut graphics = BTreeMap::new();
    if !options.selected_ids.is_empty() {
        crate::native_saved_scene::extract_in_batches_with_recovery(
            rf,
            &options,
            3,
            control,
            recovery,
            |element| {
                graphics.insert(element.identity.element_id, element.meshes);
                Ok(())
            },
        )?;
    }

    let mut recovered = Vec::new();
    for (id, index) in parents {
        let Some(surfaces) = missing_surfaces(id, &family, &graphics, &exported) else {
            continue;
        };
        let IfcEntity::BuildingElement {
            location_feet: Some(origin),
            rotation_radians,
            extrusion,
            solid_shape,
            property_set: Some(set),
            ..
        } = &mut model.entities[index]
        else {
            continue;
        };
        let (vertices, triangles) = super::local_mesh(surfaces, *origin, *rotation_radians);
        if triangles.is_empty() {
            continue;
        }
        recovered.push((index, triangles.len()));
        *solid_shape = Some(SolidShape::TriangulatedFaceSet {
            vertices_feet: vertices,
            triangles,
        });
        *extrusion = None;
        super::describe_saved_mesh(set);
    }
    Ok(recovered)
}
