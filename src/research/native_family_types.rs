//! A family file's own types and their parameter values, read from its
//! records (#1189, RE-508).
//!
//! FACT (RE-508 §2): a family document's own family is a `Family` record
//! that no `FamilySurrogate` names (a nested family is named by one) and
//! whose `Family.m_name` is empty. Its graph holds a `FamilyTypeTable` whose
//! `m_pairs` list `{name, params}`: one entry per type, named, whose
//! `params` is a `FamilyParams` with one slot per parameter, as a
//! `FamilyInstance`'s or `FamilySymbol`'s, and one more entry named `" "`,
//! a copy of the type the family was saved with, which `m_idx` indexes.
//! A family with no named type holds the `" "` entry alone: that is its one
//! type, which Revit's `PartAtom` names after the family (RE-508 §2).
//! The family's `FamilySymbol` records are not its types: they are its
//! nested families' types.
//!
//! A slot's value is read from the field its definition's storage type
//! names (`m_value`, `m_int`, `m_str`, `m_elemId`), as
//! [`crate::native_parameter_definitions::Registry::resolve_slot`] reads a
//! family instance's. A built-in slot has no definition in the file, so its
//! value is not read; the slot is counted in
//! [`FamilyType::unresolved_parameter_ids`].
//!
//! Values are as saved, not evaluated: a formula's saved value is read.
//! Measured against each family's `PartAtom` type table, the text Revit wrote
//! at save, on the files RE-508 lists.

use crate::RevitFile;
use crate::graph_value::Fv;
use crate::native_document::{self, Options};
use crate::native_element_parameters::{ElementParameter, ParameterLevel, parameter};
use crate::native_metadata::identifier;
use crate::native_parameter_definitions::Definition;
use anyhow::{Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One type of the family, as its `FamilyTypeTable` holds it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FamilyType {
    /// The type's name (`0610 x 0915mm`); `None` for the one type of a
    /// family that has no named type, which Revit names after the family.
    pub name: Option<String>,
    /// Whether it is the type the family was saved with (`m_idx`).
    pub current: bool,
    /// Its parameter values, in the table's order, named by the family's
    /// definitions; `level` is `type` for a type parameter and `instance`
    /// for an instance parameter, whose value here is the type's default.
    pub parameters: Vec<ElementParameter>,
    /// The ids of its slots no definition in the file resolves (built-ins).
    pub unresolved_parameter_ids: Vec<i64>,
}

/// [`read`]'s result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FamilyTypes {
    /// The element id of the family's own `Family` record.
    pub family_id: i64,
    pub types: Vec<FamilyType>,
}

/// A `Family` record's type table, as read in the extraction.
struct Candidate {
    id: i64,
    name: Option<String>,
    table: Fv,
    definitions: BTreeMap<i64, Definition>,
}

/// The types of the family `file` is, or `None` where no record is the
/// family's own (a project, or a file whose records are not read).
pub fn read(file: &mut RevitFile) -> Result<Option<FamilyTypes>> {
    if !native_document::NATIVE_RELEASES.contains(&file.layout_release()?) {
        return Ok(None);
    }
    let options = Options {
        selected_classes: ["Family", "FamilySurrogate", "FamilySymbol", "MaterialElem"]
            .into_iter()
            .map(String::from)
            .collect(),
        releases: native_document::NATIVE_RELEASES,
        ..Default::default()
    };
    let mut candidates = Vec::new();
    let mut nested = BTreeSet::new();
    // The names an ElementId value can name: materials, then family types.
    let mut targets = BTreeMap::new();
    let mut family_names = BTreeMap::new();
    let mut symbols = BTreeMap::new();
    native_document::extract(file, &options, |record| {
        let (Some(graph), Some(metadata)) = (&record.graph, &record.saved_metadata) else {
            return Ok(());
        };
        let Ok(id) = i64::try_from(record.identity.element_id) else {
            return Ok(());
        };
        let root = &graph.objects[0];
        let object = |class: &str| graph.objects.iter().find(|o| o.class_name == class);
        match root.class_name.as_str() {
            "FamilySurrogate" => {
                if let Some(family) = root.fields.get("m_elemId") {
                    nested.insert(identifier(family)?);
                }
            }
            "MaterialElem" => {
                if let Some(name) = object("Material")
                    .and_then(|material| material.fields.get("m_name"))
                    .and_then(Fv::as_str)
                {
                    targets.insert(id, name.to_string());
                }
            }
            "FamilySymbol" => {
                let family = root.fields.get("m_familyId").map(identifier).transpose()?;
                if let Some(name) = object("SymbolInfo")
                    .and_then(|info| info.fields.get("m_name"))
                    .and_then(Fv::as_str)
                {
                    symbols.insert(id, (family, name.to_string()));
                }
            }
            "Family" => {
                if let Some(name) = root.fields.get("m_name").and_then(Fv::as_str) {
                    family_names.insert(id, name.to_string());
                }
                if let Some(table) = object("FamilyTypeTable") {
                    candidates.push(Candidate {
                        id,
                        name: root
                            .fields
                            .get("m_name")
                            .and_then(Fv::as_str)
                            .map(str::to_string),
                        table: table.fields.clone(),
                        definitions: metadata
                            .parameter_definitions
                            .iter()
                            .map(|definition| (definition.parameter_id, definition.clone()))
                            .collect(),
                    });
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    let mut own = candidates
        .into_iter()
        .filter(|c| !nested.contains(&c.id) && c.name.as_deref().is_some_and(str::is_empty));
    let (Some(family), None) = (own.next(), own.next()) else {
        return Ok(None);
    };
    // An ElementId names a material by its name, and a nested family's type
    // as `Family : Type`, as the `PartAtom` table writes it.
    for (id, (family, name)) in symbols {
        let label = match family.and_then(|family| family_names.get(&family)) {
            Some(family) => format!("{family} : {name}"),
            None => name,
        };
        targets.insert(id, label);
    }
    let types = types(&family, &targets)?;
    Ok(Some(FamilyTypes {
        family_id: family.id,
        types,
    }))
}

fn types(family: &Candidate, targets: &BTreeMap<i64, String>) -> Result<Vec<FamilyType>> {
    let current = family.table["m_idx"].as_i64();
    let pairs = family.table["m_pairs"]
        .as_array()
        .context("family type table pairs absent")?;
    let named = |pair: &Fv| pair["name"].as_str().is_some_and(|n| !n.trim().is_empty());
    // With no named type, the blank entry is the family's one type; with
    // named types, it is a copy of the saved one.
    let only_blank = !pairs.iter().any(named);
    let mut result = Vec::new();
    for (index, pair) in pairs.iter().enumerate() {
        let name = pair["name"].as_str().context("family type name absent")?;
        if !named(pair) && !only_blank {
            continue;
        }
        let slots = pair["params"]["m_params"]
            .as_array()
            .context("family type slots absent")?;
        let mut parameters = Vec::new();
        let mut unresolved = Vec::new();
        for slot in slots {
            let parameter_id = identifier(&slot["m_paramId"])?;
            let definition = family.definitions.get(&parameter_id);
            let Some(storage_type) = definition.and_then(|d| d.storage_type.as_deref()) else {
                unresolved.push(parameter_id);
                continue;
            };
            let raw = match storage_type {
                "Double" => slot["m_value"].clone(),
                "Integer" => slot["m_int"].clone(),
                "String" => slot["m_str"].clone(),
                "ElementId" => Fv::from(identifier(&slot["m_elemId"])?),
                _ => {
                    unresolved.push(parameter_id);
                    continue;
                }
            };
            let mut value = parameter(
                parameter_id,
                storage_type,
                &raw,
                definition,
                family.id,
                "Family",
            );
            let instance = definition
                .and_then(|d| d.owner_fields.get("m_instanceParam"))
                .and_then(Fv::as_bool)
                == Some(true);
            value.level = if instance {
                ParameterLevel::Instance
            } else {
                ParameterLevel::Type
            };
            if storage_type == "ElementId" {
                value.target_name = raw.as_i64().and_then(|id| targets.get(&id)).cloned();
            }
            if value.si_value.is_none() && saved_as_length(definition) {
                value.si_value = raw.as_f64().map(|feet| feet * FOOT);
                value.si_unit = value.si_value.map(|_| "m");
            }
            parameters.push(value);
        }
        result.push(FamilyType {
            name: named(pair).then(|| name.to_string()),
            current: only_blank || current.is_some_and(|c| usize::try_from(c).ok() == Some(index)),
            parameters,
            unresolved_parameter_ids: unresolved,
        });
    }
    Ok(result)
}

const FOOT: f64 = 0.3048;

/// Whether a definition saved before Revit 2021, which holds no spec id,
/// is a length: a `ParamDefValue` whose `m_unitType` is 0. On every family
/// of 2015 to 2020 read in RE-508 §4, each of the 66 parameters PartAtom
/// prints as a Length is saved so, and no other code was seen, so no other
/// is read.
fn saved_as_length(definition: Option<&Definition>) -> bool {
    definition.is_some_and(|d| {
        d.spec_type_id.is_none()
            && d.definition_class == "ParamDefValue"
            && d.definition_fields["m_unitType"].as_i64() == Some(0)
    })
}
