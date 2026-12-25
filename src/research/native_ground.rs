//! The surfaces of the ground, from their own records (RE-643).
//!
//! Until Revit 2024 brought the toposolid (RE-524), the ground of a project was a `SiteSurface`:
//! a mesh over points someone placed or imported. Later releases still open and save one. A
//! project has a record for the ground itself, one for each sub-region of it and one for the
//! ground under each building pad, and the record says which it is.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::{identifier_i64, identifier_u64};
use crate::native_parameters::ObjectGraph;
use std::collections::{BTreeMap, BTreeSet};

/// The built-in parameter that holds a surface's material, a `MaterialElem`'s ElementId, or -1
/// where it takes its category's (`MATERIAL_ID_PARAM`).
const MATERIAL_PARAMETER: i64 = -1_002_107;

/// What a surface of the ground is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundKind {
    /// The ground itself.
    Ground,
    /// A sub-region of the ground (`m_isSiteArea`).
    SubRegion,
    /// The ground under a building pad: `m_constrainingSurfaceId` names the ground that the pad
    /// is set in.
    UnderPad,
}

/// A surface of the ground, as its record says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct GroundSurface {
    pub kind: GroundKind,
    /// Its own material. Without one it takes its category's.
    pub material: Option<u64>,
}

/// What's read of a record. `m_id` is what it's checked by.
fn fields(class: &str) -> Option<&'static [&'static str]> {
    match class {
        "ParamValueSetElementId" => None,
        _ => Some(&["m_id", "m_isSiteArea", "m_constrainingSurfaceId"]),
    }
}

/// The material that `graph`, a surface's own, holds in its parameters.
fn own_material(graph: &ObjectGraph) -> Option<u64> {
    graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ParamValueSetElementId")
        .filter_map(|object| object.fields.get("m_paramSet")?.as_array())
        .flatten()
        .find(|entry| entry.get("m_paramId").and_then(identifier_i64) == Some(MATERIAL_PARAMETER))
        .and_then(|entry| identifier_u64(entry.get("m_value")?))
}

/// What each of `candidates` is that is a surface of the ground, by ElementId. One whose record
/// doesn't say is left out.
pub fn ground_surfaces(
    rf: &mut RevitFile,
    candidates: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, GroundSurface>> {
    let mut surfaces = BTreeMap::new();
    if candidates.is_empty() {
        return Ok(surfaces);
    }
    let options = Options {
        selected_ids: candidates.clone(),
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let root = graph
            .objects
            .iter()
            .filter(|object| object.class_name == "SiteSurface")
            .find_map(|object| {
                let sub_region = object.fields.get("m_isSiteArea").and_then(Fv::as_bool)?;
                Some((sub_region, object.fields.get("m_constrainingSurfaceId")?))
            });
        if let Some((sub_region, set_in)) = root {
            let kind = if sub_region {
                GroundKind::SubRegion
            } else if identifier_u64(set_in).is_some() {
                GroundKind::UnderPad
            } else {
                GroundKind::Ground
            };
            let material = own_material(graph);
            surfaces.insert(record.identity.element_id, GroundSurface { kind, material });
        }
        Ok(())
    })?;
    Ok(surfaces)
}
