//! What Revit's own exporter asks of an element, its type and its host to say whether it's
//! external, and of a floor to say whether it's load bearing (RE-573, RE-582).
//!
//! A `FamilyInstance`'s record names its host in `m_hostId`. One placed on a face names the
//! `SketchPlane` made for it there, and the plane's `GeomOnPlaneRef` names the element whose
//! face it lies on. A part nested in another instance (`m_superInstanceId`), such as a window's
//! trim, has that one's host in its record, and to the exporter it has none.
//!
//! Before it asks for a host, the exporter asks the element's type for its Function, which a
//! door's and a floor's have ([`type_functions`]).

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::element_id;
use crate::native_metadata::identifier;
use crate::partition_room_parameters::{FLOOR_STRUCTURAL_PARAMETER, FUNCTION_PARAMETER};
use std::collections::{BTreeMap, BTreeSet};

fn fields(class: &str) -> Option<&'static [&'static str]> {
    Some(match class {
        "FamilyInstance" => &["m_id", "m_hostId", "m_superInstanceId", "m_masterSymbolId"],
        "SketchPlane" => &["m_id", "m_geomRef", "m_elemId"],
        "Floor" => &[
            "m_id",
            "m_floorAttributesId",
            "m_paramSet",
            "m_paramId",
            "m_value",
        ],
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

/// What a door or a floor and its type say for themselves ([`type_functions`]), by ElementId.
#[derive(Debug, Clone, Default)]
pub struct TypeFunctions {
    /// The Function of its type, where that has one: 0 for an interior one.
    pub functions: BTreeMap<u64, i64>,
    /// Whether a floor's Structural box is set.
    pub structural: BTreeMap<u64, bool>,
}

/// The value of `parameter` in `record`: in its set of integers, or in the `FamilyParams` of a
/// family's type, where the family has the parameter as one of its own. None measured has both.
fn integer_parameter(record: &Record, parameter: i64) -> Option<i64> {
    let mut objects = record.graph.iter().flat_map(|graph| &graph.objects);
    objects.find_map(|object| {
        let (list, value) = match object.class_name.as_str() {
            "FamilyParams" => ("m_params", "m_int"),
            "ParamValueSetInt" => ("m_paramSet", "m_value"),
            _ => return None,
        };
        let is_it = |entry: &&Fv| {
            entry.get("m_paramId").and_then(|id| identifier(id).ok()) == Some(parameter)
        };
        let entries = object.fields.get(list)?.as_array()?;
        entries.iter().find(is_it)?.get(value)?.as_i64()
    })
}

/// The Function of the type of each of `elements`, the ElementIds of doors and floors, and each
/// floor's Structural box, from their own native records (RE-582).
pub fn type_functions(
    rf: &mut RevitFile,
    elements: &BTreeSet<u64>,
) -> anyhow::Result<TypeFunctions> {
    let mut out = TypeFunctions::default();
    let mut types: BTreeMap<u64, u64> = BTreeMap::new();
    read(rf, elements.clone(), |class, record| {
        let id = record.identity.element_id;
        let member = match class {
            "FamilyInstance" => "m_masterSymbolId",
            "Floor" => "m_floorAttributesId",
            _ => return,
        };
        if class == "Floor" {
            if let Some(set) = integer_parameter(record, FLOOR_STRUCTURAL_PARAMETER) {
                out.structural.insert(id, set == 1);
            }
        }
        let root = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first());
        if let Some(of) = root
            .and_then(|root| root.fields.get(member))
            .and_then(element_id)
        {
            types.insert(id, of);
        }
    })?;
    let mut functions: BTreeMap<u64, i64> = BTreeMap::new();
    read(rf, types.values().copied().collect(), |_, record| {
        if let Some(function) = integer_parameter(record, FUNCTION_PARAMETER) {
            functions.insert(record.identity.element_id, function);
        }
    })?;
    out.functions = types
        .into_iter()
        .filter_map(|(element, of)| Some((element, *functions.get(&of)?)))
        .collect();
    Ok(out)
}
