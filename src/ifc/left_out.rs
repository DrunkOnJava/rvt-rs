//! Elements taken out of a model that is already built (RE-557).
//!
//! A family can be made of nested shared families alone. Revit then has an element for the outer
//! instance and one for each nested one, and the outer one draws nothing: its saved graphics
//! hold no surface. So do the graphics of a family of void forms, which only cuts its hosts.
//! Revit's exporter writes a family instance that is no door or window only when its body has a
//! solid or a mesh (`FamilyInstanceExporter` in revit-ifc, CLEANROOM.md source 5), so its export
//! has no such element, where rvt-rs drew its record's box.
//!
//! The pass that reads the saved graphics finds them, when the model's relations are there
//! already. Each leaves an [`IfcEntity::LeftOut`] in its place, so that every other index stands.

use super::IfcModel;
use super::entities::{IfcEntity, PropertyValue};
use crate::partition_element_records::LeftOutElement;
use std::collections::BTreeSet;

/// The [`super::SkippedExportItem::reason`] of the elements [`leave_out`] takes out.
pub(super) const DRAWS_NOTHING_REASON: &str = "element_draws_nothing";

/// The reason of the elements left out as nested in another, by an export that doesn't read the
/// saved graphics and so can't tell whether they draw anything.
pub(super) const NESTED_REASON: &str = "element_nested_graphics_not_read";

/// The ElementId of `entity` where it is a family instance.
pub(super) fn family_instance(entity: &IfcEntity) -> Option<u64> {
    let IfcEntity::BuildingElement {
        type_guid: Some(tag),
        property_set: Some(set),
        ..
    } = entity
    else {
        return None;
    };
    let is_one = set.properties.iter().any(|property| {
        property.name == "RevitClass"
            && matches!(&property.value, PropertyValue::Text(class) if class == "FamilyInstance")
    });
    is_one.then(|| tag.parse().ok()).flatten()
}

/// The family instances of `model` whose ElementId is one of `ids`, by index.
pub(super) fn instances_among(model: &IfcModel, ids: &BTreeSet<u32>) -> BTreeSet<usize> {
    let is_one = |entity: &IfcEntity| {
        family_instance(entity)
            .and_then(|id| u32::try_from(id).ok())
            .is_some_and(|id| ids.contains(&id))
    };
    (0..model.entities.len())
        .filter(|&index| is_one(&model.entities[index]))
        .collect()
}

/// Whether Revit's exporter writes `entity` only with a body: a family instance written as none
/// of the entities that stand without one. An opening is what a family that only cuts can be
/// written as.
fn needs_a_body(entity: &IfcEntity) -> bool {
    let stands_without = matches!(
        entity,
        IfcEntity::BuildingElement { ifc_type, .. } if matches!(
            ifc_type.as_str(),
            "IFCDOOR" | "IFCWINDOW" | "IFCOPENINGELEMENT" | "IFCSPACE"
        )
    );
    !stands_without && family_instance(entity).is_some()
}

/// Those of `draw_nothing`, elements by index into `model.entities`, that need a body. An
/// element whose site model lines are written draws those, and isn't one.
pub(super) fn gone(model: &IfcModel, draw_nothing: &BTreeSet<usize>) -> BTreeSet<usize> {
    draw_nothing
        .iter()
        .copied()
        .filter(|index| !model.site_footprints.contains_key(index))
        .filter(|index| model.entities.get(*index).is_some_and(needs_a_body))
        .collect()
}

/// Take those of `gone` out of `list`. Whether that emptied it.
fn loses_all(list: &mut Vec<usize>, gone: &BTreeSet<usize>) -> bool {
    let before = list.len();
    list.retain(|index| !gone.contains(index));
    list.is_empty() && before > 0
}

/// Take the elements of `draw_nothing` that need a body ([`gone`]) out of `model`, and what
/// stands or falls with each: its property sets, its ports and the openings cut in it. The
/// other relations lose it, and one that then relates nothing goes too.
pub(super) fn leave_out(
    model: &mut IfcModel,
    draw_nothing: &BTreeSet<usize>,
) -> Vec<LeftOutElement> {
    let gone = gone(model, draw_nothing);
    if gone.is_empty() {
        return Vec::new();
    }
    let mut references = super::host_references(model);
    let mut left_out = Vec::new();
    for index in &gone {
        let Some(entity) = model.entities.get_mut(*index) else {
            continue;
        };
        let reference = references.remove(index);
        let taken = std::mem::replace(
            entity,
            IfcEntity::LeftOut {
                tag: None,
                reference,
            },
        );
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid,
            ..
        } = taken
        else {
            continue;
        };
        left_out.push(LeftOutElement {
            element_id: type_guid.as_deref().and_then(|tag| tag.parse().ok()),
            class: ifc_type,
            stream: None,
            offset: None,
            detail: None,
        });
        if let IfcEntity::LeftOut { tag, .. } = entity {
            *tag = type_guid;
        }
    }
    let ids: BTreeSet<u32> = left_out.iter().filter_map(|one| one.element_id).collect();
    for entity in &mut model.entities {
        let goes_too = match entity {
            IfcEntity::BuildingElement {
                host_element_index, ..
            } => {
                *host_element_index = host_element_index.filter(|host| !gone.contains(host));
                false
            }
            IfcEntity::ElementPropertySet { element, .. } | IfcEntity::Port { element, .. } => {
                gone.contains(element)
            }
            IfcEntity::PortConnection { a, b, .. } => gone.contains(a) || gone.contains(b),
            IfcEntity::VoidOpening { host, .. }
            | IfcEntity::WallProfileOpening { host, .. }
            | IfcEntity::HostedCutOpening { host, .. }
            | IfcEntity::WallCutOpening { host, .. }
            | IfcEntity::WallProfilePocket { host, .. } => gone.contains(host),
            IfcEntity::Aggregate { whole, parts } => {
                loses_all(parts, &gone) || gone.contains(whole)
            }
            IfcEntity::SpaceContainment { space, elements } => {
                loses_all(elements, &gone) || gone.contains(space)
            }
            IfcEntity::HostCoverings { host, coverings } => {
                loses_all(coverings, &gone) || gone.contains(host)
            }
            IfcEntity::System { members, .. } | IfcEntity::Group { members, .. } => {
                loses_all(members, &gone)
            }
            IfcEntity::DistributionSystem { members, ports, .. } => {
                ports.retain(|(id, _)| !ids.contains(id));
                loses_all(members, &gone) && ports.is_empty()
            }
            _ => false,
        };
        if goes_too {
            *entity = IfcEntity::LeftOut {
                tag: None,
                reference: None,
            };
        }
    }
    for index in &gone {
        model.material_layer_usages.remove(index);
        model.opening_cuts.remove(index);
        model.opening_solids.remove(index);
        model.filler_sizes.remove(index);
        model.part_materials.remove(index);
        model.body_pieces.remove(index);
    }
    model
        .material_constituent_sets
        .retain_mut(|set| !loses_all(&mut set.elements, &gone));
    left_out
}
