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
//! Only files whose partitions were all read are accepted: an unread
//! partition could hold a link's instance and leave only its symbol behind.
//! A file opened with a stream limit that skips a partition is refused with
//! the unread partitions named, rather than returning partial links.

use crate::graph_value::Fv;
use crate::native_json::identifier_u64;
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document};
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

/// `(symbol_id, placement)` of an `RvtLinkInstance` graph.
fn instance(graph: &ObjectGraph) -> Option<(u64, LinkPlacement)> {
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
    Some((symbol_id, placement))
}

/// Every host instance of a linked model, in instance ElementId order, with
/// its type's ids, name and saved path and its own placement.
///
/// Reads `RvtLinkSymbol` and `RvtLinkInstance` records through the native
/// record path. An instance whose type was not read, a selected record
/// without a decoded graph, a symbol without both name and path or an
/// instance without a finite placement, or a file with an unread partition is
/// an error rather than an omitted link. A file with no links returns an
/// empty list. A linked file is not opened and no IFC is written.
pub fn linked_models(rf: &mut RevitFile) -> anyhow::Result<Vec<LinkedModel>> {
    let mut symbols: BTreeMap<u64, (String, String)> = BTreeMap::new();
    let mut instances: BTreeMap<u64, (u64, LinkPlacement)> = BTreeMap::new();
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
                let (symbol_id, placement) = instance(graph).ok_or_else(|| {
                    anyhow::anyhow!(
                        "RvtLinkInstance {id}: expected InstanceInfo.m_symbolId and \
                         m_Trf with a finite 3x3 m_3x3 and m_or"
                    )
                })?;
                instances.insert(id, (symbol_id, placement));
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
    let mut links = Vec::with_capacity(instances.len());
    for (instance_id, (symbol_id, placement)) in instances {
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
            placement,
        });
    }
    Ok(links)
}
