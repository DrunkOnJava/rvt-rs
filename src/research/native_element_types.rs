//! The type a pipe, conduit, cable tray, flexible duct, wall sweep, ramp, railing,
//! building pad, sketched stair, model text, Level or wall foundation names in its own
//! native record (RE-240, RE-275, #2318, RE-526, RE-534, RE-535).
//!
//! A pipe's `RbsPipeCurve` record names its type in `m_idType`, a wall
//! sweep's `WallSweep` record in `m_typeId` and a ramp's `Ramp` record in
//! `m_rampAttrId`; the type's record, an `RbsPipeType`, `CorniceAttr` or
//! `RampAttributes`, holds its name in `SymbolInfo.m_name`. On both BIM4LCA
//! office files (Revit 2024) that is Revit's type for all 12 pipes, 9 wall
//! sweeps and 5 ramps, which neither RE-130's stored layout nor RE-69's
//! reference list types. A `Level` record names its type in `m_attrId`, a
//! `LevelAttributes` record (RE-275). A wall foundation's `ContFooting` record
//! names its type in `m_typeId`, a `ContFootingType`, whose name no element data
//! holds: on Autodesk's `rst_basic` saves of 2024 to 2027 all 4 wall
//! foundations name type 85113, `Bearing Footing - 900 x 300`, Revit's type in
//! its 24.3 and 26.5 exports of the 2024 save (#2318).
//!
//! A railing's `BaseRailing` record names its type in `m_stairsRailingAttrId`, a
//! `StairsRailingAttr`, and a building pad's `BuildingPad` in `m_buildingPadTypeId`, a
//! `BuildingPadType` (RE-534). A stair drawn as a sketch (`Stairs`) names a
//! `StairsAttributes` in `m_stairsAttrId`, and model text (`Text3dElem`) a
//! `Text3dAttrSymbol` in `m_attrId` (RE-535).
//!
//! A conduit, a cable tray and a flexible duct name theirs as a pipe does
//! (RE-526): on Autodesk's `rme_advanced` (2015, 2019 and 2024 saves) all 19, 17
//! and 113 name Revit's type. The type's record says which system family it is
//! of: `m_bWithFitting` on a conduit's and a tray's, its one sweep profile on a
//! flexible duct's.
//!
//! A gutter's record is a `SweepHost`, as a fascia's and a slab edge's are, and names a
//! `GutterAttr` in `m_typeId` (RE-622), and a slab edge's an `EdgeSlabAttr` (RE-640).

use crate::native_duct_shapes::DuctShape;
use crate::native_json::{agree, element_id};
use crate::{RevitFile, native_document};
use std::collections::BTreeMap;

/// For each decoded class read here: the element's record class, the member
/// naming its type, and the type's record class.
const KINDS: [(&str, &str, &str, &str); 14] = [
    ("Pipe", "RbsPipeCurve", "m_idType", "RbsPipeType"),
    ("Conduit", "RbsConduitCurve", "m_idType", "RbsConduitType"),
    ("CableTray", "CableTray", "m_idType", "RbsCableTrayType"),
    (
        "FlexDuct",
        "RbsFlexDuctCurve",
        "m_idType",
        "AbsFlexDuctType",
    ),
    ("WallSweep", "WallSweep", "m_typeId", "CorniceAttr"),
    ("Ramp", "Ramp", "m_rampAttrId", "RampAttributes"),
    (
        "Railing",
        "BaseRailing",
        "m_stairsRailingAttrId",
        "StairsRailingAttr",
    ),
    // A stair of components has a `StairsElement` record, so only one drawn as a
    // sketch matches.
    ("Stair", "Stairs", "m_stairsAttrId", "StairsAttributes"),
    ("GenericModel", "Text3dElem", "m_attrId", "Text3dAttrSymbol"),
    ("Level", "Level", "m_attrId", "LevelAttributes"),
    (
        "BuildingPad",
        "BuildingPad",
        "m_buildingPadTypeId",
        "BuildingPadType",
    ),
    // A family instance of the category has a `FamilyInstance` record, so only
    // a wall foundation matches.
    (
        "StructuralFoundation",
        "ContFooting",
        "m_typeId",
        "ContFootingType",
    ),
    ("Gutter", "SweepHost", "m_typeId", "GutterAttr"),
    ("SlabEdge", "SweepHost", "m_typeId", "EdgeSlabAttr"),
];

/// The type an element's own record names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemType {
    pub id: u64,
    pub name: String,
    /// The system family Revit names it by, where the type's record tells one
    /// of several.
    pub family: Option<&'static str>,
}

/// The system family of a railing type, or of a conduit, cable tray or flexible duct
/// type, from its record (RE-526). Named as Revit's own exports name them: 530 conduits of
/// Snowdon Towers Electrical and 19 of `rme_advanced`, of both kinds, the
/// latter's 17 trays with fittings, and 144 round flexible ducts. A tray without
/// fittings and a flexible duct of another shape are in no export measured.
fn family_of_type(
    graph: &crate::native_parameters::ObjectGraph,
    class: &str,
) -> Option<&'static str> {
    let with_fittings = graph
        .objects
        .first()
        .and_then(|root| root.fields.get("m_bWithFitting"))
        .and_then(crate::graph_value::Fv::as_bool);
    match (class, with_fittings) {
        ("RbsConduitType", Some(true)) => Some("Conduit with Fittings"),
        ("RbsConduitType", Some(false)) => Some("Conduit without Fittings"),
        ("RbsCableTrayType", Some(true)) => Some("Cable Tray with Fittings"),
        ("StairsRailingAttr", _) => Some("Railing"),
        ("BuildingPadType", _) => Some("Pad"),
        ("GutterAttr", _) => Some("Gutter"),
        ("EdgeSlabAttr", _) => Some("Slab Edge"),
        ("StairsAttributes", _) => Some("Stair"),
        ("Text3dAttrSymbol", _) => Some("Model Text"),
        ("AbsFlexDuctType", _) => {
            let mut shapes = graph
                .objects
                .iter()
                .filter_map(|object| DuctShape::of_profile(&object.class_name));
            (shapes.next() == Some(DuctShape::Round) && shapes.next().is_none())
                .then_some("Flex Duct Round")
        }
        _ => None,
    }
}

/// Whether [`system_type_names`] reads elements of decoded class `class`.
pub fn reads_class(class: &str) -> bool {
    KINDS.iter().any(|kind| kind.0 == class)
}

/// The type id and name of each of `elements` (ElementId to decoded class)
/// whose record is of its class's record class and names a type whose
/// record is of the matching type class and has a name, read in one pass.
/// An element or type whose copies disagree is left out. A file of a release
/// outside `releases` gives none: a caller asks only for those it has measured
/// its classes on (#2333).
pub fn system_type_names(
    rf: &mut RevitFile,
    elements: &BTreeMap<u64, String>,
    releases: std::ops::RangeInclusive<u32>,
) -> anyhow::Result<BTreeMap<u64, (u64, String)>> {
    Ok(system_types_in(rf, elements, releases)?
        .into_iter()
        .map(|(element, named)| (element, (named.id, named.name)))
        .collect())
}

/// [`system_type_names`] with each type's system family.
pub fn system_types_in(
    rf: &mut RevitFile,
    elements: &BTreeMap<u64, String>,
    releases: std::ops::RangeInclusive<u32>,
) -> anyhow::Result<BTreeMap<u64, SystemType>> {
    if elements.is_empty() {
        return Ok(BTreeMap::new());
    }
    let options = native_document::Options {
        selected_ids: elements.keys().copied().collect(),
        selected_classes: KINDS.iter().map(|kind| kind.3.to_string()).collect(),
        releases,
        ..native_document::Options::default()
    };
    let mut types: BTreeMap<u64, Option<(u64, &'static str)>> = BTreeMap::new();
    type Named = (String, Option<&'static str>, &'static str);
    let mut names: BTreeMap<u64, Option<Named>> = BTreeMap::new();
    native_document::extract_graphs(rf, &options, |record| {
        let (Some(class), Some(graph)) = (record.class_name.as_deref(), record.graph.as_ref())
        else {
            return Ok(());
        };
        let id = record.identity.element_id;
        if let Some(kind) = KINDS.iter().find(|kind| kind.3 == class) {
            let name = graph
                .objects
                .iter()
                .find(|object| object.class_name == "SymbolInfo")
                .and_then(|object| object.fields.get("m_name"))
                .and_then(crate::graph_value::Fv::as_str)
                .filter(|name| !name.is_empty())
                .map(|name| (name.to_string(), family_of_type(graph, class), kind.3));
            agree(&mut names, id, name);
        }
        let Some(kind) = elements.get(&id).and_then(|decoded| {
            KINDS
                .iter()
                .find(|kind| kind.0 == decoded.as_str() && kind.1 == class)
        }) else {
            return Ok(());
        };
        let named = graph
            .objects
            .iter()
            .filter(|object| object.class_name == kind.1)
            .find_map(|object| object.fields.get(kind.2).and_then(element_id))
            .map(|type_id| (type_id, kind.3));
        agree(&mut types, id, named);
        Ok(())
    })?;
    Ok(types
        .into_iter()
        .filter_map(|(element, named)| {
            let (type_id, type_class) = named?;
            let (name, family, class) = names.get(&type_id)?.as_ref()?;
            (*class == type_class).then(|| {
                let named = SystemType {
                    id: type_id,
                    name: name.clone(),
                    family: *family,
                };
                (element, named)
            })
        })
        .collect())
}
