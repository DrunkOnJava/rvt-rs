//! The surfaces of the ground, from their own records (RE-643).
//!
//! Until Revit 2024 brought the toposolid (RE-524), the ground of a project was a `SiteSurface`:
//! a mesh over points someone placed or imported. Later releases still open and save one. A
//! project has a record for the ground itself, one for each sub-region of it and one for the
//! ground under each building pad, and the record says which it is.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::element_id;
use std::collections::{BTreeMap, BTreeSet};

/// What a surface of the ground is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroundSurface {
    /// The ground itself.
    Ground,
    /// A sub-region of the ground (`m_isSiteArea`).
    SubRegion,
    /// The ground under a building pad: `m_constrainingSurfaceId` names the ground that the pad
    /// is set in.
    UnderPad,
}

/// What's read of a record. `m_id` is what it's checked by.
fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&["m_id", "m_isSiteArea", "m_constrainingSurfaceId"])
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
        let objects = record.graph.iter().flat_map(|graph| &graph.objects);
        let root = objects
            .filter(|object| object.class_name == "SiteSurface")
            .find_map(|object| {
                let sub_region = object.fields.get("m_isSiteArea").and_then(Fv::as_bool)?;
                Some((sub_region, object.fields.get("m_constrainingSurfaceId")?))
            });
        if let Some((sub_region, set_in)) = root {
            let surface = if sub_region {
                GroundSurface::SubRegion
            } else if element_id(set_in).is_some() {
                GroundSurface::UnderPad
            } else {
                GroundSurface::Ground
            };
            surfaces.insert(record.identity.element_id, surface);
        }
        Ok(())
    })?;
    Ok(surfaces)
}
