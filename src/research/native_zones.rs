//! HVAC zones, from their own native records (RE-541).
//!
//! A zone is a `ZoneElement` record that lists its spaces in `m_spaceIds`. Its name is a
//! saved built-in parameter of its own. Every project has one default zone
//! (`m_bDefault`), which holds the spaces put in no other; Revit's export leaves it out.
//! Revit 2027 has no such record: its zones are `GenericZone`s, which aren't read.

use crate::graph_value::Fv;
use crate::native_json::{agree, element_id};
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// The built-in parameter that holds a zone's name.
const ZONE_NAME: i64 = -1_114_300;

/// An HVAC zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeZone {
    /// Its name, which is never empty.
    pub name: String,
    /// The ElementIds of its spaces.
    pub spaces: BTreeSet<u64>,
}

fn zone(graph: &ObjectGraph) -> Option<NativeZone> {
    let root = &graph.objects.first()?.fields;
    if root.get("m_bDefault")?.as_bool()? {
        return None;
    }
    let spaces = root.get("m_spaceIds")?.as_array()?;
    let name = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ParamValueSetAString")
        .filter_map(|object| object.fields.get("m_paramSet")?.as_array())
        .flatten()
        .find(|entry| {
            entry
                .get("m_paramId")
                .and_then(crate::native_json::identifier_i64)
                == Some(ZONE_NAME)
        })
        .and_then(|entry| entry.get("m_value").and_then(Fv::as_str))
        .filter(|name| !name.is_empty())?;
    Some(NativeZone {
        name: name.to_string(),
        spaces: spaces.iter().filter_map(element_id).collect(),
    })
}

/// The file's zones but the default one, by ElementId, on every release the native
/// record path reads. One whose copies in several partitions don't say the same is left
/// out.
pub fn zones(rf: &mut RevitFile) -> anyhow::Result<BTreeMap<u64, NativeZone>> {
    let options = native_document::Options {
        selected_classes: ["ZoneElement".to_string()].into(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    let mut read = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        if record.class_name.as_deref() == Some("ZoneElement") {
            let zone = record.graph.as_ref().and_then(zone);
            agree(&mut read, record.identity.element_id, zone);
        }
        Ok(())
    })?;
    Ok(read
        .into_iter()
        .filter_map(|(id, zone)| Some((id, zone?)))
        .collect())
}
