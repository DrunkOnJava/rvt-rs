//! The element each family instance is hosted on, as Revit's own exporter asks for it (RE-573).
//!
//! A `FamilyInstance`'s record names its host in `m_hostId`. One placed on a face names the
//! `SketchPlane` made for it there, and the plane's `GeomOnPlaneRef` names the element whose
//! face it lies on. A part nested in another instance (`m_superInstanceId`), such as a window's
//! trim, has that one's host in its record, and to the exporter it has none.
//!
//! Before it asks for a host, the exporter asks the element's type for its Function, which a
//! door's and a floor's have ([`type_functions`], RE-582).

use crate::RevitFile;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::element_id;
use crate::native_metadata::identifier;
use crate::partition_room_parameters::FUNCTION_PARAMETER;
use std::collections::{BTreeMap, BTreeSet};

fn fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "FamilyInstance" => &["m_id", "m_hostId", "m_superInstanceId", "m_masterSymbolId"],
        "SketchPlane" => &["m_id", "m_geomRef", "m_elemId"],
        "Floor" => &["m_id", "m_floorAttributesId"],
        "FamilySymbol" => &[
            "m_id",
            "m_params",
            "m_int",
            "m_paramSet",
            "m_paramId",
            "m_value",
        ],
        "FloorAttributes" => &["m_id", "m_paramSet", "m_paramId", "m_value"],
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

/// The Function of the type of each of `elements`, the ElementIds of doors and floors, whose type
/// says one: 0 for an interior one (RE-582). A type holds it in its set of integers under
/// [`FUNCTION_PARAMETER`], and a door's in its `FamilyParams` where the family has the parameter
/// as one of its own. None measured has both.
pub fn type_functions(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, i64>> {
    let mut types: BTreeMap<u64, u64> = BTreeMap::new();
    read(rf, elements.clone(), |class, record| {
        let member = match class {
            "FamilyInstance" => "m_masterSymbolId",
            "Floor" => "m_floorAttributesId",
            _ => return,
        };
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first());
        if let Some(of) = root
            .and_then(|root| root.fields.get(member))
            .and_then(element_id)
        {
            types.insert(record.identity.element_id, of);
        }
    })?;
    let mut functions: BTreeMap<u64, i64> = BTreeMap::new();
    read(rf, types.values().copied().collect(), |_, record| {
        let mut objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let function = objects.find_map(|object| {
            let (list, value) = match object.class_name.as_str() {
                "FamilyParams" => ("m_params", "m_int"),
                "ParamValueSetInt" => ("m_paramSet", "m_value"),
                _ => return None,
            };
            let entry = object.fields.get(list)?.as_array()?.iter().find(|entry| {
                entry.get("m_paramId").and_then(|id| identifier(id).ok())
                    == Some(FUNCTION_PARAMETER)
            })?;
            entry.get(value)?.as_i64()
        });
        if let Some(function) = function {
            functions.insert(record.identity.element_id, function);
        }
    })?;
    Ok(types
        .into_iter()
        .filter_map(|(element, of)| Some((element, *functions.get(&of)?)))
        .collect())
}
