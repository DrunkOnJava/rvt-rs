//! A wall's type Function, from the native records of the wall and its
//! type (RE-185, RE-193).
//!
//! A wall's native record names its type in `m_WallAttributesId`, and the
//! type's record holds its Function as `m_function`, the enum Revit's API
//! calls `WallFunction`: 0 interior, 1 exterior, then foundation, retaining,
//! soffit and core shaft. No wall type holds a `FUNCTION_PARAM` entry in its
//! data object (RE-185), so a wall's Function is read here. It is Revit's
//! `IsExternal` on RE1 Architecture's 8 walls and on the 117 walls of the
//! R2025 models (RE-185), and on the 2 walls of the BIM4LCA office no
//! parameter decides (RE-193).

use crate::native_json::identifier_i64;
use crate::native_parameters::ObjectGraph;
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// The id of the type a wall's record names (`m_WallAttributesId`), in either
/// shape of `Identifier` (RE-283). Read through
/// [`crate::native_walls::wall_facts`] from a graph of which only
/// [`crate::native_walls::WALL_READ_FIELDS`] are built: the field it reads is
/// in that list, and one it comes to read must be added.
pub(crate) fn wall_type_id(graph: &ObjectGraph) -> Option<u64> {
    graph.objects.iter().find_map(|object| {
        let id = identifier_i64(object.fields.get("m_WallAttributesId")?)?;
        u64::try_from(id).ok()
    })
}

/// The Function (`m_function`) a wall type's record holds.
pub(crate) fn type_function(graph: &ObjectGraph) -> Option<i64> {
    graph.objects.iter().find_map(|object| {
        object
            .fields
            .get("m_function")
            .and_then(crate::graph_value::Fv::as_i64)
    })
}

/// What a wall type's own record says of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallType {
    /// `m_function`, the type's Function.
    pub function: Option<i64>,
    /// `SymbolInfo.m_name`, the type's name.
    pub name: Option<String>,
    /// Whether the record is a `NewCurtainWallType` (RE-440).
    pub curtain: bool,
    /// Whether the record is a `BasicWallType` (RE-625).
    pub basic: bool,
}

/// What the record of each of `types` says of it. Nothing is read for no
/// types: with no ids and no classes selected, a read takes every record.
pub(crate) fn wall_types(
    rf: &mut RevitFile,
    types: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, WallType>> {
    let mut found: BTreeMap<u64, WallType> = BTreeMap::new();
    if types.is_empty() {
        return Ok(found);
    }
    let options = native_document::Options {
        selected_ids: types.clone(),
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let name = graph
            .objects
            .iter()
            .find(|object| object.class_name == "SymbolInfo")
            .and_then(|object| object.fields.get("m_name"))
            .and_then(crate::graph_value::Fv::as_str)
            .filter(|name| !name.is_empty())
            .map(str::to_string);
        let read = WallType {
            function: type_function(graph),
            name,
            curtain: record.class_name.as_deref() == Some("NewCurtainWallType"),
            basic: record.class_name.as_deref() == Some("BasicWallType"),
        };
        found.insert(record.identity.element_id, read);
        Ok(())
    })?;
    Ok(found)
}

/// The type Function (`m_function`) of each of `walls`, by the wall's
/// ElementId: the wall's record names its type, and the type's record holds
/// the Function. A wall whose type or Function is not found is left out.
/// Read on Revit 2015 to 2027, the type's id in either shape of `Identifier`
/// (RE-283). Errs where the native record path does not read the file's
/// release.
pub fn wall_type_functions(
    rf: &mut RevitFile,
    walls: &BTreeSet<u64>,
) -> anyhow::Result<BTreeMap<u64, i64>> {
    crate::native_walls::WallReads::default().type_functions(rf, walls)
}
