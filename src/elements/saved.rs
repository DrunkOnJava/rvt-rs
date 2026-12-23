//! Every element saved in a file, whatever its class (#2468): its ElementId, its `UniqueId`,
//! the class of its record and the ids each record opens with.
//!
//! [`crate::walker::iter_elements`] gives the elements rvt-rs decodes, which are those that become
//! something in an export. This is the list to match a file with another program's by: curtain
//! grid lines, top rails, groups, views and types are in it too, and nothing of them but what
//! [`SavedElement`] holds.

use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::parse_mode::{Decoded, Diagnostics, Warning};
use crate::{ElementId, Error, Result, RevitFile, elem_table};
use serde::Serialize;
use std::collections::BTreeSet;

/// An element as its record opens. An id is none where the element has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct SavedElement {
    /// Its ElementId.
    pub id: ElementId,
    /// Revit's `UniqueId`.
    pub unique_id: String,
    /// The class of its record, by the file's own name for it (`SWall`, `CurtainGridLine`,
    /// `DBViewDrafting`), which isn't always the Revit API's.
    pub class_name: String,
    /// The level it's associated with (`m_assocLevelId`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level_id: Option<ElementId>,
    /// The view it belongs to (`m_ownerDBViewId`), as a dimension or a tag does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_view_id: Option<ElementId>,
    /// The loaded family whose own document it's a part of (`m_famId`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family_id: Option<ElementId>,
    /// The element that `Global/ElemTable` gives as its owner: a curtain grid line's wall, a top
    /// rail's railing, a flight's stair or the group a member is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<ElementId>,
    /// The phase it was created in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_phase_id: Option<ElementId>,
    /// The phase it was demolished in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub demolished_phase_id: Option<ElementId>,
    /// The design option it's in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub design_option_id: Option<ElementId>,
}

/// Every element saved in the file, by ElementId, on Revit 2015 to 2027.
///
/// The list is complete where each element that `Global/ElemTable` declares is in it. Where
/// some aren't, a `saved-elements-missing` warning says how many, `skipped_records` counts them
/// and `failed_streams` names the partitions that weren't read because they are over the limits
/// the file was opened with ([`crate::reader::OpenLimits`]). Where no record can be read, as on
/// a family file or one of another release, the list is empty and the warning is
/// `saved-elements-unread`.
pub fn saved_elements_lossy(rf: &mut RevitFile) -> Decoded<Vec<SavedElement>> {
    let options = Options {
        graph_classes: Some(BTreeSet::new()),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut elements = Vec::new();
    let mut listed = BTreeSet::new();
    let read = extract_graphs(rf, &options, |record| {
        let base = record.base.as_ref();
        let class_name = record
            .class_name
            .or_else(|| base.map(|base| base.class_name.clone()));
        let set = |id: Option<i64>| id.filter(|&id| id > 0).map(ElementId::new);
        let id = record.identity.element_id;
        let own = i64::try_from(id).ok().map(ElementId::new);
        elements.extend(class_name.zip(own).map(|(class_name, own)| {
            listed.insert(id);
            SavedElement {
                id: own,
                unique_id: record.identity.unique_id,
                class_name,
                level_id: set(base.map(|base| base.associated_level_id)),
                owner_view_id: set(base.map(|base| base.owner_view_id)),
                family_id: set(base.map(|base| base.family_id)),
                owner_id: set(Some(record.identity.owning_element_id)),
                created_phase_id: set(base.map(|base| base.created_phase_id)),
                demolished_phase_id: set(base.map(|base| base.demolished_phase_id)),
                design_option_id: set(base.map(|base| base.design_option_id)),
            }
        }));
        Ok(())
    });
    let mut diagnostics = Diagnostics::default();
    let unread = |detail: String| {
        Warning::new(
            "saved-elements-unread",
            format!("the file's elements can't be listed: {detail}"),
        )
    };
    let summary = match read {
        Ok(summary) => summary,
        Err(error) => {
            diagnostics.warn(unread(format!("{error:#}")));
            return Decoded::partial(Vec::new(), diagnostics);
        }
    };
    let declared = match elem_table::parse_records(rf) {
        Ok(records) => elem_table::declared_ids(&records),
        Err(error) => {
            diagnostics.warn(unread(error.to_string()));
            return Decoded::partial(Vec::new(), diagnostics);
        }
    };
    elements.sort_by_key(|element| element.id);
    let missing = declared
        .iter()
        .filter(|id| !listed.contains(&u64::from(**id)))
        .count();
    if missing == 0 {
        return Decoded::complete(elements);
    }
    for partition in &summary.unread_partitions {
        diagnostics.fail_stream(format!("Partitions/{partition}"));
    }
    let over_limit = if diagnostics.failed_streams.is_empty() {
        String::new()
    } else {
        let streams = diagnostics.failed_streams.join(", ");
        format!(": {streams} is over the limits the file was opened with")
    };
    diagnostics.skipped_records = missing;
    diagnostics.warn(Warning::new(
        "saved-elements-missing",
        format!(
            "{missing} of {} elements aren't in the list{over_limit}",
            declared.len()
        ),
    ));
    Decoded::partial(elements, diagnostics)
}

/// [`saved_elements_lossy`]'s list, where it's complete.
///
/// # Errors
///
/// Where it isn't, with what is missing.
pub fn saved_elements_strict(rf: &mut RevitFile) -> Result<Vec<SavedElement>> {
    let read = saved_elements_lossy(rf);
    match read.diagnostics.warnings.first() {
        None => Ok(read.value),
        Some(warning) => Err(Error::Malformed {
            what: "list of saved elements",
            detail: warning.message.clone(),
        }),
    }
}
