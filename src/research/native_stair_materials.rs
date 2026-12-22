//! The materials a stair's runs, landings and supports are drawn in, from their types'
//! native records (RE-548).
//!
//! - A `StairsRunType` has a tread, a riser and a body, each where its own flag says so
//!   (`m_hasTread`, `m_hasRiser`, `m_hasMonolithicSupport`), and a material for each
//!   (`m_treadMaterialId`, `m_riserMaterialId`, `m_runMaterialId`).
//! - A `StairsLandingType` has a tread and a body the same way (`m_landingMaterialId`). Where
//!   `m_useSameTriserAsRun` is set, as on every type measured, the tread is that of the runs
//!   the landing joins (`StairsLanding.m_landingRisersMap`).
//! - A `StairsSupportType` has `m_materialId`.
//!
//! A part whose material is unset is in `<Unnamed>` in Revit's exports.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, extract_graphs};
use crate::native_json::{identifier_i64, identifier_u64};
use std::collections::{BTreeMap, BTreeSet};

/// The materials of one part of a stair, `None` for one that is unset.
pub type PartMaterials = BTreeSet<Option<u32>>;

/// What a landing's type says of its materials.
#[derive(Debug, Clone, Default)]
struct LandingType {
    own: PartMaterials,
    /// Whether it also has the tread of the runs it joins.
    runs_tread: bool,
}

#[derive(Debug, Default)]
struct Types {
    runs: BTreeMap<u64, PartMaterials>,
    /// The tread of each run type that has one.
    treads: BTreeMap<u64, Option<u32>>,
    landings: BTreeMap<u64, LandingType>,
    supports: BTreeMap<u64, PartMaterials>,
}

fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_hasTread",
        "m_hasRiser",
        "m_hasMonolithicSupport",
        "m_useSameTriserAsRun",
        "m_treadMaterialId",
        "m_riserMaterialId",
        "m_runMaterialId",
        "m_landingMaterialId",
        "m_materialId",
        "m_landingRisersMap",
    ])
}

fn options(selected_ids: BTreeSet<u64>) -> Options {
    Options {
        selected_ids,
        graph_fields: Some(fields),
        releases: NATIVE_RELEASES,
        ..Options::default()
    }
}

/// The material `root` names at `name`, `Some(None)` where it is unset.
fn material(root: &Fv, name: &str) -> Option<Option<u32>> {
    Some(u32::try_from(identifier_i64(root.get(name)?)?).ok())
}

impl Types {
    fn read(rf: &mut RevitFile, types: BTreeSet<u64>) -> anyhow::Result<Self> {
        let mut read = Self::default();
        extract_graphs(rf, &options(types), |record| {
            let Some(root) = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first())
                .map(|root| &root.fields)
            else {
                return Ok(());
            };
            let id = record.identity.element_id;
            let has = |name: &str| root.get(name).and_then(Fv::as_bool).unwrap_or(false);
            let parts = |parts: &[(&str, &str)]| -> Option<PartMaterials> {
                parts
                    .iter()
                    .filter(|(flag, _)| has(flag))
                    .map(|(_, name)| material(root, name))
                    .collect()
            };
            match record.class_name.as_deref() {
                Some("StairsRunType") => {
                    let own = parts(&[
                        ("m_hasTread", "m_treadMaterialId"),
                        ("m_hasRiser", "m_riserMaterialId"),
                        ("m_hasMonolithicSupport", "m_runMaterialId"),
                    ]);
                    read.runs.extend(own.map(|own| (id, own)));
                    if has("m_hasTread") {
                        let tread = material(root, "m_treadMaterialId");
                        read.treads.extend(tread.map(|tread| (id, tread)));
                    }
                }
                Some("StairsLandingType") => {
                    let runs_tread = has("m_hasTread") && has("m_useSameTriserAsRun");
                    let own = if runs_tread {
                        parts(&[("m_hasMonolithicSupport", "m_landingMaterialId")])
                    } else {
                        parts(&[
                            ("m_hasTread", "m_treadMaterialId"),
                            ("m_hasMonolithicSupport", "m_landingMaterialId"),
                        ])
                    };
                    read.landings
                        .extend(own.map(|own| (id, LandingType { own, runs_tread })));
                }
                Some("StairsSupportType") => {
                    let own = material(root, "m_materialId").map(|own| BTreeSet::from([own]));
                    read.supports.extend(own.map(|own| (id, own)));
                }
                _ => {}
            }
            Ok(())
        })?;
        Ok(read)
    }
}

/// The materials of each part of `parts`, the ElementIds of runs, landings and supports with
/// their types'. A part whose type isn't read is left out, and so is a landing with the tread
/// of its runs where they have none, or have different ones.
pub fn stair_part_materials(
    rf: &mut RevitFile,
    parts: &BTreeMap<u64, u64>,
) -> anyhow::Result<BTreeMap<u64, PartMaterials>> {
    let mut found: BTreeMap<u64, PartMaterials> = BTreeMap::new();
    if parts.is_empty() {
        return Ok(found);
    }
    let types = Types::read(rf, parts.values().copied().collect())?;
    let mut joined: BTreeMap<u64, PartMaterials> = BTreeMap::new();
    for (part, type_id) in parts {
        if let Some(own) = types.runs.get(type_id).or(types.supports.get(type_id)) {
            found.insert(*part, own.clone());
        } else if let Some(landing) = types.landings.get(type_id) {
            if landing.runs_tread {
                joined.insert(*part, landing.own.clone());
            } else {
                found.insert(*part, landing.own.clone());
            }
        }
    }
    if !joined.is_empty() {
        extract_graphs(rf, &options(joined.keys().copied().collect()), |record| {
            let id = record.identity.element_id;
            let runs = record
                .graph
                .as_ref()
                .and_then(|graph| graph.objects.first())
                .and_then(|root| root.fields.get("m_landingRisersMap")?.as_array());
            let treads: Option<BTreeSet<Option<u32>>> = runs.and_then(|runs| {
                runs.iter()
                    .map(|run| {
                        let run = identifier_u64(run.get("first")?)?;
                        types.treads.get(parts.get(&run)?).copied()
                    })
                    .collect()
            });
            if let (Some(treads), Some(mut own)) = (
                treads.filter(|treads| treads.len() == 1),
                joined.remove(&id),
            ) {
                own.extend(treads);
                found.insert(id, own);
            }
            Ok(())
        })?;
    }
    found.retain(|_, materials| !materials.is_empty());
    Ok(found)
}
