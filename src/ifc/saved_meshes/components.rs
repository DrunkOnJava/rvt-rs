//! Saved bodies of families assembled from nested instances.
//!
//! The #2357 model has framing owners with no surfaces of their own. Their
//! visible component references have identity transforms because each target
//! already holds graphics in document coordinates. Confirm those references
//! against both instances' native records. Shared components already exported
//! with their saved meshes contribute through their own IFC element. Fold the
//! saved surfaces of the other components into their owner's body. An
//! assembly of generic models can also contain exported assemblies. Recover
//! those from the leaves up and relate the exported parts without copying
//! their geometry into the whole.

use super::{IfcEntity, IfcModel, Primitive, PropertyValue, SAVED_MESH_BODY_SOURCE, SolidShape};
use crate::{
    RevitFile,
    control::WalkerControl,
    ifc::step_writer::{Placement, placements},
    native_document,
    native_graphics_traversal::VIEW_COMPONENT_DIAGNOSTIC,
    native_metadata::identifier,
    native_saved_mesh::{GraphicsMeshes, recovery::SavedMeshRecovery},
};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

const SAVED_COMPONENTS_BODY_SOURCE: &str = "saved_graphics_parts";

pub(super) struct ComponentOwner {
    pub(super) index: usize,
    pub(super) references: Vec<u64>,
    pub(super) aggregate: bool,
    pub(super) has_mesh: bool,
}

#[derive(Default)]
pub(super) struct ComponentRecovery {
    pub(super) replaced: BTreeSet<usize>,
    pub(super) triangles: usize,
}

struct ExportedPart {
    index: usize,
    saved_body: bool,
}

/// `None` marks a Tag shared by more than one IFC element.
type ExportedParts = BTreeMap<u64, Option<ExportedPart>>;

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
    parents: &BTreeMap<u64, ComponentOwner>,
    exported: &ExportedParts,
    control: &WalkerControl,
) -> anyhow::Result<BTreeMap<u64, FamilyParts>> {
    let mut read = BTreeMap::new();
    let mut requested = BTreeSet::new();
    let mut frontier: BTreeSet<u64> = parents
        .iter()
        .filter_map(|(&id, owner)| (!owner.has_mesh).then_some(id))
        .collect();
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
            // The main graphics pass has released its full partition copies.
            // Walk the stored groups for the component records too.
            uncached_partitions: !rf.recording_value_sources(),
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
            if parents
                .get(&id)
                .is_some_and(|owner| owner.references != children)
            {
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

/// The missing surfaces and the IFC elements that already carry the other parts.
#[derive(Default)]
struct DrawnParts<'a> {
    surfaces: Vec<&'a Primitive>,
    absorbed: Vec<u64>,
    exported: Vec<usize>,
}

/// Follow only reciprocal native relationships and complete Saved meshes.
/// An exported child must already provide saved geometry or qualified parts.
fn missing_surfaces<'a>(
    id: u64,
    family: &BTreeMap<u64, FamilyParts>,
    graphics: &'a BTreeMap<u64, GraphicsMeshes>,
    exported: &ExportedParts,
    recovered: &BTreeSet<u64>,
) -> Option<DrawnParts<'a>> {
    let mut pending: Vec<_> = family
        .get(&id)?
        .children
        .iter()
        .map(|&child| (id, child))
        .collect();
    let mut seen = BTreeSet::from([id]);
    let mut drawn = DrawnParts::default();
    let mut vertices = 0u32;
    while let Some((owner, child)) = pending.pop() {
        let record = family.get(&child)?;
        if !seen.insert(child) || record.owner != Some(owner) {
            return None;
        }
        if let Some(part) = exported.get(&child) {
            let part = part.as_ref()?;
            if !(recovered.contains(&child) || part.saved_body && record.children.is_empty()) {
                return None;
            }
            drawn.exported.push(part.index);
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
            drawn.surfaces.push(primitive);
        }
        drawn.absorbed.push(child);
        pending.extend(
            record
                .children
                .iter()
                .map(|&descendant| (child, descendant)),
        );
    }
    Some(drawn)
}

/// The depth of a candidate in its verified native owner chain. A nested
/// candidate must belong to a qualifying aggregate and be listed by it.
fn owner_depth(
    id: u64,
    parents: &BTreeMap<u64, ComponentOwner>,
    family: &BTreeMap<u64, FamilyParts>,
) -> Option<usize> {
    let mut id = id;
    for depth in 0..crate::native_parameters::GraphLimits::default().max_depth {
        let candidate = parents.get(&id)?;
        let record = family.get(&id)?;
        if candidate.references != record.children {
            return None;
        }
        let Some(owner) = record.owner else {
            if candidate.has_mesh {
                return None;
            }
            // The measured generic-model case is an assembly with assembly
            // parts. A direct boxed child must qualify in its own right.
            let contains_boxed_assembly = record.children.iter().any(|child| {
                parents
                    .get(child)
                    .zip(family.get(child))
                    .is_some_and(|(part, native)| {
                        part.aggregate
                            && !part.has_mesh
                            && part.references == native.children
                            && native.owner == Some(id)
                    })
            });
            return (!candidate.aggregate || contains_boxed_assembly).then_some(depth);
        };
        if !candidate.aggregate
            || !parents.get(&owner)?.aggregate
            || family.get(&owner)?.children.binary_search(&id).is_err()
        {
            return None;
        }
        id = owner;
    }
    None
}

pub(super) fn attach(
    rf: &mut RevitFile,
    model: &mut IfcModel,
    options: &native_document::Options,
    recovery: Option<SavedMeshRecovery>,
    control: &WalkerControl,
    parents: BTreeMap<u64, ComponentOwner>,
) -> anyhow::Result<ComponentRecovery> {
    if !parents.values().any(|owner| !owner.has_mesh) {
        return Ok(ComponentRecovery::default());
    }
    let mut exported = ExportedParts::new();
    for (index, entity) in model.entities.iter().enumerate() {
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
            .and_modify(|body| *body = None)
            .or_insert(Some(ExportedPart { index, saved_body }));
    }
    let family = family_parts(rf, &parents, &exported, control)?;
    let mut order: Vec<_> = parents
        .iter()
        .filter_map(|(&id, candidate)| {
            Some((Reverse(owner_depth(id, &parents, &family)?), id, candidate))
        })
        .collect();
    if order.is_empty() {
        return Ok(ComponentRecovery::default());
    }
    order.sort_unstable_by_key(|&(depth, id, _)| (depth, id));

    let mut options = options.clone();
    let mut pending: Vec<_> = order
        .iter()
        .flat_map(|&(_, id, _)| family[&id].children.iter().copied())
        .collect();
    options.selected_ids.clear();
    while let Some(id) = pending.pop() {
        if let Some(part) = family.get(&id) {
            if !exported.contains_key(&id) && options.selected_ids.insert(id) {
                pending.extend(&part.children);
            }
        }
    }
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

    let mut available: BTreeSet<_> = if order.iter().any(|(_, _, owner)| owner.aggregate) {
        placements(model)
            .into_iter()
            .enumerate()
            .filter_map(|(index, placement)| {
                matches!(
                    placement,
                    Some(Placement::OnStorey(_) | Placement::InBuilding)
                )
                .then_some(index)
            })
            .collect()
    } else {
        BTreeSet::new()
    };
    let mut recovered_ids = BTreeSet::new();
    let mut recovered = ComponentRecovery::default();
    for (_, id, owner) in order {
        let Some(mut drawn) = missing_surfaces(id, &family, &graphics, &exported, &recovered_ids)
        else {
            continue;
        };
        let index = owner.index;
        let aggregate = owner.aggregate && !drawn.exported.is_empty();
        if aggregate && !drawn.exported.iter().all(|part| available.contains(part)) {
            continue;
        }
        let IfcEntity::BuildingElement {
            location_feet: Some(origin),
            rotation_radians,
            extrusion,
            solid_shape,
            representation_map_index,
            property_set: Some(set),
            ..
        } = &mut model.entities[index]
        else {
            continue;
        };
        let (vertices, triangles) = super::local_mesh(drawn.surfaces, *origin, *rotation_radians);
        let triangle_count = triangles.len();
        let has_mesh = owner.has_mesh || triangle_count > 0;
        if !has_mesh && !aggregate {
            continue;
        }
        if owner.has_mesh {
            let Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: existing_vertices,
                triangles: existing_triangles,
            }) = solid_shape
            else {
                continue;
            };
            let Ok(base) = u32::try_from(existing_vertices.len()) else {
                continue;
            };
            if u32::try_from(vertices.len())
                .ok()
                .and_then(|count| base.checked_add(count))
                .is_none()
            {
                continue;
            }
            existing_vertices.extend(vertices);
            existing_triangles.extend(
                triangles
                    .into_iter()
                    .map(|t| super::BrepTriangle(base + t.0, base + t.1, base + t.2)),
            );
        } else {
            *solid_shape = has_mesh.then_some(SolidShape::TriangulatedFaceSet {
                vertices_feet: vertices,
                triangles,
            });
            recovered.replaced.insert(index);
        }
        recovered.triangles += triangle_count;
        recovered_ids.insert(id);
        *extrusion = None;
        *representation_map_index = None;
        let source = if has_mesh {
            SAVED_MESH_BODY_SOURCE
        } else {
            SAVED_COMPONENTS_BODY_SOURCE
        };
        super::describe_saved_mesh(set, source);
        if aggregate {
            drawn.exported.sort_unstable();
            for part in &drawn.exported {
                available.remove(part);
            }
            model.entities.push(IfcEntity::Aggregate {
                whole: index,
                parts: drawn.exported,
            });
        }
        // Reciprocal ownership makes the surfaces exclusive to this owner.
        // Release the originals as their local meshes take their place.
        for component in drawn.absorbed {
            graphics.remove(&component);
        }
    }
    Ok(recovered)
}
