//! Model groups, from their own native records (RE-599, #2495).
//!
//! A group is an `ElementGroup` record. Its list of pairs (`ElementIdIndexPairSet.m_data`) has
//! everything the group holds, other groups too, and `GroupAssocMembership.m_groupId` names its
//! type, an `ElementGroupType` with its name in `SymbolInfo`. The type of a model group has a
//! `ModelGroupPlacementHelper`. That of a detail group, which belongs to one view, has a
//! `ViewSpecificGroupPlacementHelper`. Where members of the type were taken out of the group,
//! `m_excludedIndices` says which.
//!
//! On six projects with Revit's own IFC4 exports these are the members of all 176 groups there.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::{agree, element_id};
use crate::native_parameters::ObjectGraph;
use std::collections::{BTreeMap, BTreeSet};

/// A model group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelGroup {
    pub type_name: String,
    /// What it holds, by ElementId: elements of every kind, sketches and dimensions among them,
    /// and other groups.
    pub members: BTreeSet<u64>,
    /// Whether members of its type were taken out of it.
    pub members_excluded: bool,
}

/// The fields of the first object of `class`.
fn fields<'a>(graph: &'a ObjectGraph, class: &str) -> Option<&'a Fv> {
    let object = graph.objects.iter().find(|o| o.class_name == class)?;
    Some(&object.fields)
}

fn array<'a>(fields: Option<&'a Fv>, name: &str) -> &'a [Fv] {
    fields
        .and_then(|fields| fields.get(name)?.as_array())
        .unwrap_or_default()
}

/// The file's model groups, by ElementId. One whose type isn't read, or whose copies in several
/// partitions don't say the same, is left out.
pub fn model_groups(rf: &mut RevitFile) -> anyhow::Result<BTreeMap<u64, ModelGroup>> {
    let options = Options {
        selected_classes: ["ElementGroup", "ElementGroupType"]
            .map(String::from)
            .into(),
        releases: NATIVE_RELEASES,
        graph_fields: Some(|_| {
            Some(&[
                "m_id",
                "m_data",
                "m_elementId",
                "m_excludedIndices",
                "m_groupId",
                "m_name",
            ])
        }),
        ..Options::default()
    };
    // Each group's type, members and whether some were taken out.
    type Held = (u64, BTreeSet<u64>, bool);
    let mut groups: BTreeMap<u64, Option<Held>> = BTreeMap::new();
    let mut names: BTreeMap<u64, Option<String>> = BTreeMap::new();
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match record.class_name.as_deref() {
            Some("ElementGroup") => {
                let of_type = fields(graph, "GroupAssocMembership")
                    .and_then(|membership| membership.get("m_groupId").and_then(element_id));
                let members = array(fields(graph, "ElementIdIndexPairSet"), "m_data")
                    .iter()
                    .filter_map(|pair| pair.get("m_elementId").and_then(element_id))
                    .collect();
                let excluded = array(fields(graph, "ElementGroup"), "m_excludedIndices");
                let held = of_type.map(|of_type| (of_type, members, !excluded.is_empty()));
                agree(&mut groups, id, held);
            }
            Some("ElementGroupType") => {
                let name = fields(graph, "ModelGroupPlacementHelper")
                    .and(fields(graph, "SymbolInfo"))
                    .and_then(|info| info.get("m_name")?.as_str())
                    .map(str::to_string);
                agree(&mut names, id, name);
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(groups
        .into_iter()
        .filter_map(|(id, held)| {
            let (of_type, members, members_excluded) = held?;
            let type_name = names.get(&of_type)?.clone()?;
            let group = ModelGroup {
                type_name,
                members,
                members_excluded,
            };
            Some((id, group))
        })
        .collect())
}
