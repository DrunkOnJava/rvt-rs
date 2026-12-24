//! The linked models a host project places, read from their native records
//! (#2290).
//!
//! A Revit link has two elements: an `RvtLinkSymbol` is the type, which names
//! the linked file, and an `RvtLinkInstance` is one placement of it. The
//! symbol's `SymbolInfo.m_name` is the linked model's name and its
//! `m_otherDocModelLocation.m_lastKnownModelPath.m_path` is the path Revit
//! saved for it. The instance's `InstanceInfo` holds the two fields that place
//! the link: `m_symbolId`, the type's ElementId, and `m_Trf`, whose `m_3x3`
//! holds three rows of a rotation and whose `m_or` holds the origin in feet.
//! The type and instance are joined by `m_symbolId`; the instance record
//! itself has no transform field.
//!
//! On the Revit 2019 host of #2290, both links are in TransmissionData and
//! both pairs decode: 5925394 / 5925395 (SITE) and 5965529 / 5965530 (MEP).
//! The first has a non-identity origin; the stored `m_Trf` values agree
//! exactly with the transforms the add-in read through `GetTransform()`.
//! `GetTotalTransform()` was not recorded there, so no claim is made about a
//! rotation or offset that API adds.
//!
//! A link that is attached to a linked file has an instance of its own in the
//! host, placed where the host sees it, whose `m_parentInstanceId` is the
//! instance of the file that holds it. One that is overlaid there has none
//! (RE-607).
//!
//! Whether Revit loads a link when it opens the host is in the
//! `TransmissionData` stream, by the type's ElementId. An ordinary file's link
//! is loaded as it was when the file was saved (`LastSavedLoadState`), and a
//! transmitted file's as its sender wished (`DesiredLoadState`). A link inside
//! a linked file has no entry: it's loaded when the one that holds it is.
//!
//! Only files whose partitions were all read are accepted: an unread
//! partition could hold a link's instance and leave only its symbol behind.
//! A file opened with a stream limit that skips a partition is refused with
//! the unread partitions named, rather than returning partial links.

use crate::graph_value::Fv;
use crate::native_json::identifier_u64;
use crate::native_parameters::ObjectGraph;
use crate::streams::TRANSMISSION_DATA;
use crate::{Error, RevitFile, native_document};
use encoding_rs::UTF_16LE;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::{BTreeMap, BTreeSet};

/// Where a host places one linked model, from its instance's `InstanceInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkPlacement {
    /// The three rows of `m_Trf.m_3x3`, in Revit's internal coordinate
    /// orientation. The stored values are read as they are, not recomposed.
    ///
    /// A point of the linked model, multiplied by each row and moved by
    /// [`Self::origin`], is that point in the host. The BIM4LCA housing models'
    /// linked IFC files are turned that way by +60.63 degrees, which undoes the
    /// -60.63 degrees Revit's own export of the host turns its site by.
    pub basis: [[f64; 3]; 3],
    /// `m_Trf.m_or`, the placement's origin in feet.
    pub origin: [f64; 3],
}

/// One host instance of a linked model and the type it names.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkedModel {
    /// The `RvtLinkInstance` element's ElementId.
    pub instance_id: u64,
    /// The `RvtLinkSymbol` element's ElementId, from the instance's
    /// `InstanceInfo.m_symbolId`.
    pub symbol_id: u64,
    /// The linked model's name: the type's `SymbolInfo.m_name`.
    pub name: String,
    /// The linked model's saved path: the type's
    /// `m_otherDocModelLocation.m_lastKnownModelPath.m_path`.
    pub path: String,
    /// The instance's `InstanceInfo.m_Trf`.
    pub placement: LinkPlacement,
    /// The instance of the linked file that holds this link, for a link inside
    /// a linked file: `m_parentInstanceId`.
    pub parent_id: Option<u64>,
    /// Whether Revit leaves the link unloaded when it opens the host.
    pub unloaded: bool,
}

/// A three-element numeric field, with no non-finite value.
fn vector3(value: &Fv) -> Option<[f64; 3]> {
    let [x, y, z] = value.as_array()? else {
        return None;
    };
    let out = [x.as_f64()?, y.as_f64()?, z.as_f64()?];
    out.iter().all(|number| number.is_finite()).then_some(out)
}

/// The non-empty string `field` of the first object of `class` in `graph`.
fn text(graph: &ObjectGraph, class: &str, field: &str) -> Option<String> {
    graph
        .objects
        .iter()
        .find(|object| object.class_name == class)
        .and_then(|object| object.fields.get(field))
        .and_then(Fv::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// `(name, path)` of an `RvtLinkSymbol` graph.
fn symbol(graph: &ObjectGraph) -> Option<(String, String)> {
    let name = text(graph, "SymbolInfo", "m_name")?;
    let root = graph
        .objects
        .iter()
        .find(|object| object.class_name == "RvtLinkSymbol")?;
    let location = root.fields.get("m_otherDocModelLocation")?;
    let path = location
        .get("m_lastKnownModelPath")?
        .get("m_path")?
        .as_str()?;
    if path.is_empty() {
        return None;
    }
    Some((name, path.to_string()))
}

/// What an `RvtLinkInstance` graph says of its link.
struct Instance {
    symbol_id: u64,
    placement: LinkPlacement,
    parent_id: Option<u64>,
}

/// The type, placement and holder that an `RvtLinkInstance` graph names.
fn instance(graph: &ObjectGraph) -> Option<Instance> {
    let info = graph
        .objects
        .iter()
        .find(|object| object.class_name == "InstanceInfo")?;
    let symbol_id = info.fields.get("m_symbolId").and_then(identifier_u64)?;
    if symbol_id == 0 {
        return None;
    }
    let transform = info.fields.get("m_Trf")?;
    let rows = transform.get("m_3x3")?.as_array()?;
    let [row0, row1, row2] = rows else {
        return None;
    };
    let placement = LinkPlacement {
        basis: [vector3(row0)?, vector3(row1)?, vector3(row2)?],
        origin: vector3(transform.get("m_or")?)?,
    };
    let parent_id = graph
        .objects
        .iter()
        .find(|object| object.class_name == "RvtLinkInstance")
        .and_then(|object| object.fields.get("m_parentInstanceId"))
        .and_then(identifier_u64)
        .filter(|&id| id != 0);
    Some(Instance {
        symbol_id,
        placement,
        parent_id,
    })
}

/// The link types that Revit leaves unloaded when it opens the host, by ElementId, from the
/// `ExternalFileReference` entries of its `TransmissionData`. A type that was saved as `Not
/// Found` isn't one of them. None where the host has no such stream, or none that reads as XML.
fn unloaded_types(rf: &mut RevitFile) -> anyhow::Result<BTreeSet<u64>> {
    let bytes = match rf.read_stream(TRANSMISSION_DATA) {
        Ok(bytes) => bytes,
        Err(Error::StreamNotFound(_)) => return Ok(BTreeSet::new()),
        Err(error) => return Err(error.into()),
    };
    // The text follows its own length.
    let (text, _, _) = UTF_16LE.decode(&bytes);
    let xml = text.find('<').map_or("", |start| &text[start..]);
    let mut reader = Reader::from_str(xml);
    let mut unloaded = BTreeSet::new();
    let mut state_name = "LastSavedLoadState";
    let (mut field, mut id, mut state) = (String::new(), None, String::new());
    loop {
        match reader.read_event() {
            Ok(Event::Start(tag)) => {
                field = tag.name().into_inner().to_string();
                if field == "TransmissionData" {
                    let sent = tag.attributes().flatten().any(|attribute| {
                        attribute.key.into_inner() == "isTransmitted" && &*attribute.value == "true"
                    });
                    if sent {
                        state_name = "DesiredLoadState";
                    }
                }
                if field == "ExternalFileReference" {
                    (id, state) = (None, String::new());
                }
            }
            Ok(Event::Text(value)) => {
                if field == "ElementId" {
                    id = value.trim().parse::<u64>().ok();
                } else if field == state_name {
                    state = value.trim().to_string();
                }
            }
            Ok(Event::End(tag)) => {
                if tag.name().into_inner() == "ExternalFileReference" && state == "Unloaded" {
                    unloaded.extend(id);
                }
                field.clear();
            }
            Ok(Event::Eof) | Err(_) => return Ok(unloaded),
            Ok(_) => {}
        }
    }
}

/// Every host instance of a linked model, in instance ElementId order, with
/// its type's ids, name and saved path, its own placement, and whether Revit
/// loads it.
///
/// Reads `RvtLinkSymbol` and `RvtLinkInstance` records through the native
/// record path. An instance whose type was not read, a selected record
/// without a decoded graph, a symbol without both name and path or an
/// instance without a finite placement, or a file with an unread partition is
/// an error rather than an omitted link. A file with no links returns an
/// empty list. A linked file is not opened and no IFC is written.
pub fn linked_models(rf: &mut RevitFile) -> anyhow::Result<Vec<LinkedModel>> {
    let mut symbols: BTreeMap<u64, (String, String)> = BTreeMap::new();
    let mut instances: BTreeMap<u64, Instance> = BTreeMap::new();
    let options = native_document::Options {
        selected_classes: BTreeSet::from([
            "RvtLinkSymbol".to_string(),
            "RvtLinkInstance".to_string(),
        ]),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    let summary = native_document::extract_graphs(rf, &options, |record| {
        let id = record.identity.element_id;
        let class = record.class_name.as_deref().unwrap_or("unknown");
        let Some(graph) = record.graph.as_ref() else {
            anyhow::bail!(
                "{class} {id}: native graph not decoded ({}{})",
                record.status,
                record
                    .diagnostic
                    .as_deref()
                    .map(|reason| format!(": {reason}"))
                    .unwrap_or_default()
            );
        };
        match class {
            "RvtLinkSymbol" => {
                let (name, path) = symbol(graph).ok_or_else(|| {
                    anyhow::anyhow!(
                        "RvtLinkSymbol {id}: expected SymbolInfo.m_name and \
                         m_otherDocModelLocation.m_lastKnownModelPath.m_path"
                    )
                })?;
                symbols.insert(id, (name, path));
            }
            "RvtLinkInstance" => {
                let found = instance(graph).ok_or_else(|| {
                    anyhow::anyhow!(
                        "RvtLinkInstance {id}: expected InstanceInfo.m_symbolId and \
                         m_Trf with a finite 3x3 m_3x3 and m_or"
                    )
                })?;
                instances.insert(id, found);
            }
            _ => {}
        }
        Ok(())
    })?;
    if !summary.unread_partitions.is_empty() {
        anyhow::bail!(
            "linked models need every partition read; unread partitions: {:?}. \
             Open the file with a stream limit that reads them.",
            summary.unread_partitions
        );
    }
    let unloaded = if instances.is_empty() {
        BTreeSet::new()
    } else {
        unloaded_types(rf)?
    };
    let mut links = Vec::with_capacity(instances.len());
    for (&instance_id, found) in &instances {
        let symbol_id = found.symbol_id;
        let (name, path) = symbols.get(&symbol_id).ok_or_else(|| {
            anyhow::anyhow!(
                "RvtLinkInstance {instance_id} names RvtLinkSymbol {symbol_id}, \
                 which was not read"
            )
        })?;
        links.push(LinkedModel {
            instance_id,
            symbol_id,
            name: name.clone(),
            path: path.clone(),
            placement: found.placement.clone(),
            parent_id: found.parent_id,
            unloaded: holders(&instances, instance_id)
                .any(|link| unloaded.contains(&link.symbol_id)),
        });
    }
    Ok(links)
}

/// The link with this instance id, the one that holds it, the one that holds that, and so on.
/// Each once, so that a chain that leads back to itself ends.
fn holders(instances: &BTreeMap<u64, Instance>, id: u64) -> impl Iterator<Item = &Instance> {
    let mut left = instances.len();
    std::iter::successors(instances.get(&id), move |link| {
        left = left.checked_sub(1)?;
        link.parent_id.and_then(|parent| instances.get(&parent))
    })
}
