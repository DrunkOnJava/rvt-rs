//! Roofs of sloped glazing, from their own records (RE-571, #2468).
//!
//! A roof's record (`Roof`, `ProfileRoof`) names its type in `m_roofAttributesId`. Most are a
//! `RoofAttributes`, which has layers. A `CurtainRoofAttributes` is Revit's Sloped Glazing: the
//! roof has a curtain grid, and its panels and mullions are all that's drawn of it.
//! `Global/ElemTable` gives the roof as the owner of each of them.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{NATIVE_RELEASES, Options, Record, extract_graphs};
use crate::native_json::element_id;
use std::collections::{BTreeMap, BTreeSet};

/// A roof whose type is a sloped glazing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlazedRoof {
    /// The ElementId of its type.
    pub type_id: u64,
    pub type_name: Option<String>,
    /// The Level it stands on: a roof by footprint's base Level (`m_baseLevelId`), and else the
    /// one its record is associated with (`m_assocLevelId`).
    pub level: Option<u64>,
    /// The stream its record is in.
    pub stream: String,
}

fn fields(_: &str) -> Option<&'static [&'static str]> {
    Some(&[
        "m_id",
        "m_roofAttributesId",
        "m_baseLevelId",
        "m_assocLevelId",
        "m_name",
    ])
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

/// The field `name` of `record`'s first object of class `class`.
fn field<'a>(record: &'a Record, class: &str, name: &str) -> Option<&'a Fv> {
    let objects = record.graph.iter().flat_map(|graph| &graph.objects);
    objects
        .filter(|object| object.class_name == class)
        .find_map(|object| object.fields.get(name))
}

/// Those of `candidates` that are roofs of sloped glazing, by ElementId.
pub fn glazed_roofs(
    rf: &mut RevitFile,
    candidates: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, GlazedRoof>> {
    let mut roofs: BTreeMap<u64, GlazedRoof> = BTreeMap::new();
    read(rf, candidates.clone(), |class, record| {
        if !matches!(class, "Roof" | "ProfileRoof") {
            return;
        }
        let id = |name| field(record, class, name).and_then(element_id);
        if let Some(type_id) = id("m_roofAttributesId") {
            let roof = GlazedRoof {
                type_id,
                type_name: None,
                level: id("m_baseLevelId").or_else(|| id("m_assocLevelId")),
                stream: record.source.stream.clone(),
            };
            roofs.insert(record.identity.element_id, roof);
        }
    })?;
    let mut glazing: BTreeMap<u64, Option<String>> = BTreeMap::new();
    let types = roofs.values().map(|roof| roof.type_id).collect();
    read(rf, types, |class, record| {
        if class == "CurtainRoofAttributes" {
            let name = field(record, "SymbolInfo", "m_name").and_then(Fv::as_str);
            glazing.insert(record.identity.element_id, name.map(str::to_string));
        }
    })?;
    roofs.retain(|_, roof| glazing.contains_key(&roof.type_id));
    for roof in roofs.values_mut() {
        roof.type_name = glazing.get(&roof.type_id).cloned().flatten();
    }
    Ok(roofs)
}
