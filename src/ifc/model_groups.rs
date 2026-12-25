//! Each model group as an `IfcGroup` that holds what's written of its members (RE-599).

use super::entities::IfcEntity;
use crate::RevitFile;
use crate::built_in_names::Names;
use crate::native_model_groups::{ModelGroup, model_groups};
use std::collections::{BTreeSet, HashMap};

/// Add an [`IfcEntity::Group`] for each model group that holds an element of `entities`, or
/// another such group, as Revit's exports do. They name it after its type and its ElementId.
///
/// An opening that nothing fills goes with the element it's cut in, whatever cuts it. A family
/// instance that is only an opening, since its type draws nothing, is in no group, even if its
/// group lists it. So it is in Revit's exports, for all 136 such openings of two projects.
///
/// A file whose records don't read adds nothing.
pub(super) fn attach(rf: &mut RevitFile, entities: &mut Vec<IfcEntity>) {
    let groups = model_groups(rf).unwrap_or_default();
    if groups.is_empty() {
        return;
    }
    let built_in = Names::of(rf);
    let mut elements: HashMap<u64, Vec<usize>> = HashMap::new();
    let mut openings: HashMap<usize, Vec<usize>> = HashMap::new();
    for (index, entity) in entities.iter().enumerate() {
        match entity {
            IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCOPENINGELEMENT" => {}
            IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ..
            } => {
                if let Ok(id) = tag.parse() {
                    elements.entry(id).or_default().push(index);
                }
            }
            IfcEntity::VoidOpening { host, .. }
            | IfcEntity::WallProfileOpening { host, .. }
            | IfcEntity::HostedCutOpening { host, .. }
            | IfcEntity::WallCutOpening { host, .. }
            | IfcEntity::WallProfilePocket { host, .. } => {
                openings.entry(*host).or_default().push(index);
            }
            _ => {}
        }
    }
    let within = |group: &ModelGroup| -> Vec<u64> {
        let inner = group.members.iter().filter(|id| groups.contains_key(id));
        inner.copied().collect()
    };
    // A group is written after the ones in it, so that it can name them. Groups that hold each
    // other never come up.
    let mut waits_for: HashMap<u64, usize> = HashMap::new();
    let mut holders: HashMap<u64, Vec<u64>> = HashMap::new();
    let mut ready: BTreeSet<u64> = BTreeSet::new();
    for (id, group) in groups.iter() {
        let inner = within(group);
        if inner.is_empty() {
            ready.insert(*id);
        }
        waits_for.insert(*id, inner.len());
        for held in inner {
            holders.entry(held).or_default().push(*id);
        }
    }
    let mut written: HashMap<u64, usize> = HashMap::new();
    while let Some(id) = ready.pop_first() {
        for holder in holders.get(&id).into_iter().flatten() {
            if let Some(waits) = waits_for.get_mut(holder) {
                *waits -= 1;
                if *waits == 0 {
                    ready.insert(*holder);
                }
            }
        }
        let Some(group) = groups.get(&id) else {
            continue;
        };
        let mut members: BTreeSet<usize> = BTreeSet::new();
        for member in &group.members {
            members.extend(written.get(member));
            for &element in elements.get(member).into_iter().flatten() {
                members.insert(element);
                members.extend(openings.get(&element).into_iter().flatten());
            }
        }
        let Some(tag) = u32::try_from(id).ok().filter(|_| !members.is_empty()) else {
            continue;
        };
        let of_type = format!("{}:{}", built_in.name("Model Group"), group.type_name);
        let excluded = if group.members_excluded {
            built_in.name(" (members excluded)")
        } else {
            ""
        };
        written.insert(id, entities.len());
        entities.push(IfcEntity::Group {
            id: tag,
            name: format!("{of_type}{excluded}:{tag}"),
            object_type: Some(of_type),
            members: members.into_iter().collect(),
        });
    }
}
