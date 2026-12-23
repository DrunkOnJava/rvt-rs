//! The element each family instance is hosted on, as Revit's own exporter asks for it (RE-573).
//!
//! A `FamilyInstance`'s record names its host in `m_hostId`. One placed on a face names the
//! `SketchPlane` made for it there, and the plane's `GeomOnPlaneRef` names the element whose
//! face it lies on. A part nested in another instance (`m_superInstanceId`), such as a window's
//! trim, has that one's host in its record, and to the exporter it has none.

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::element_id;
use std::collections::{BTreeMap, BTreeSet};

fn fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "FamilyInstance" => &["m_id", "m_hostId", "m_superInstanceId"],
        "SketchPlane" => &["m_id", "m_geomRef", "m_elemId"],
        _ => &["m_id"],
    })
}

/// Runs `each` over the current record of each of `ids` with its class.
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

/// The host of each of `instances` that is a family instance of its own, not nested in another,
/// and has one, by ElementId. `known` says which ids are elements with a value of their own,
/// which no sketch plane is.
pub fn instance_hosts(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
    known: impl Fn(u64) -> bool,
) -> anyhow::Result<BTreeMap<u64, u64>> {
    let mut hosts: BTreeMap<u64, u64> = BTreeMap::new();
    read(rf, instances.clone(), |class, record| {
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first());
        let named = |field: &str| {
            root.filter(|_| class == "FamilyInstance")
                .and_then(|root| root.fields.get(field))
                .and_then(element_id)
        };
        if let (Some(host), None) = (named("m_hostId"), named("m_superInstanceId")) {
            hosts.insert(record.identity.element_id, host);
        }
    })?;
    let planes: BTreeSet<u64> = hosts.values().copied().filter(|id| !known(*id)).collect();
    let mut lies_on: BTreeMap<u64, Option<u64>> = BTreeMap::new();
    read(rf, planes, |class, record| {
        if class != "SketchPlane" {
            return;
        }
        let objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let element = objects
            .filter(|object| object.class_name == "GeomOnPlaneRef")
            .find_map(|object| object.fields.get("m_geomRef")?.get("m_elemId"))
            .and_then(element_id);
        lies_on.insert(record.identity.element_id, element);
    })?;
    hosts.retain(|_, host| match lies_on.get(host) {
        Some(Some(element)) => {
            *host = *element;
            true
        }
        Some(None) => false,
        None => true,
    });
    Ok(hosts)
}
