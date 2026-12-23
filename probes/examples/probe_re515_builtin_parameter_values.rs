//! RE-515: the built-in parameter values of a model's elements, for naming
//! them against Revit's own export (#1962).
//!
//! FACT: a saved value whose parameter id is negative (a BuiltInParameter)
//! has no definition in the file (RE-207 §7), so its name has to come from
//! somewhere else. Revit's IFC export with "Export Revit property sets"
//! writes an element's visible parameters under their names, one set per
//! parameter group (RE-210 §2), on the product whose Tag is the element's id
//! and on the type object whose Tag is its type's. Pairing the two by Tag and
//! by value names the built-in ids those exports hold; the pairing is
//! `tools/re/builtin_parameter_labels.py`, and RE-515 gives its result.
//!
//! The probe reads the saved parameters of every element the walker decodes,
//! as `rvt-elements` does (RE-207), and prints one JSON line per built-in
//! value: the element, its class, the parameter id, the name the reader
//! gives it (none where RE-515 names none), its storage type, the
//! value as saved, its level, the record it was read from (the element or
//! its type) and, for an ElementId, the name of the material or family type
//! it names.
//!
//! With `--slots`, it prints instead each family slot of a built-in id that
//! no definition resolves (a window type's Width and Height, RE-207 §7):
//! one line for each of the slot's four fields (`m_value`, `m_int`, `m_str`,
//! `m_elemId`), with the storage type that field would hold, so the pairing
//! says which field Revit's export shows (RE-515 §4).
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_re515_builtin_parameter_values -- MODEL.rvt > MODEL.builtins.jsonl
//!   cargo run --profile ci -p rvt-probes --example probe_re515_builtin_parameter_values -- --slots MODEL.rvt > MODEL.slots.jsonl

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{self, Options};
use rvt::research::native_element_parameters::{ParameterKind, read};
use rvt::walker::iter_elements;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let slots = args.first().is_some_and(|arg| arg == "--slots");
    let path = args
        .last()
        .filter(|_| args.len() == 1 + usize::from(slots))
        .ok_or_else(|| {
            anyhow::anyhow!("usage: probe_re515_builtin_parameter_values [--slots] MODEL.rvt")
        })?;
    let mut file = RevitFile::open(path)?;
    let mut classes: BTreeMap<u64, String> = BTreeMap::new();
    for element in iter_elements(&mut file)? {
        if let Some(id) = element.id {
            classes.insert(u64::from(id), element.class);
        }
    }
    let ids: BTreeSet<u64> = classes.keys().copied().collect();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    if slots {
        return print_slots(&mut file, &ids, &classes, &mut out);
    }
    let read = read(&mut file, &ids)?;
    for (id, parameters) in &read.elements {
        for parameter in parameters {
            if parameter.kind != ParameterKind::BuiltIn {
                continue;
            }
            let line = json!({
                "id": id,
                "class": classes.get(id),
                "parameter_id": parameter.parameter_id,
                "name": parameter.name,
                "storage_type": parameter.storage_type,
                "value": parameter.value,
                "level": parameter.level,
                "source_element_id": parameter.source_element_id,
                "source_class": parameter.source_class,
                "target_name": parameter.target_name,
                "target_family": parameter.target_family,
            });
            writeln!(out, "{line}")?;
        }
    }
    Ok(())
}

/// The built-in family slots no definition resolves, of the selected family
/// instances and of every family type, one line per slot field.
fn print_slots(
    file: &mut RevitFile,
    ids: &BTreeSet<u64>,
    classes: &BTreeMap<u64, String>,
    out: &mut impl Write,
) -> anyhow::Result<()> {
    let options = Options {
        selected_ids: ids.clone(),
        selected_classes: BTreeSet::from(["FamilySymbol".to_string()]),
        releases: native_document::NATIVE_RELEASES,
        ..Default::default()
    };
    let mut lines = Vec::new();
    native_document::extract(file, &options, |record| {
        let (Some(graph), Some(metadata)) = (&record.graph, &record.saved_metadata) else {
            return Ok(());
        };
        let root = &graph.objects[0];
        let (field, level) = match root.class_name.as_str() {
            "FamilySymbol" => ("m_pParams", "type"),
            "FamilyInstance" => ("m_pInstParams", "instance"),
            _ => return Ok(()),
        };
        // The record's own FamilyParams, as the parameter reader takes it.
        let owner = root
            .fields
            .get(field)
            .and_then(|pointer| pointer["offset"].as_u64())
            .and_then(|offset| {
                graph.edges.iter().find(|edge| {
                    edge.source_object_index == 0 && edge.pointer_offset as u64 == offset
                })
            })
            .map(|edge| edge.target_object_index);
        let resolved: BTreeSet<i64> = metadata
            .resolved_family_parameters
            .iter()
            .map(|parameter| parameter.parameter_id)
            .collect();
        let id = record.identity.element_id;
        for slot in &metadata.family_parameter_slots {
            if Some(slot.source_object) != owner
                || slot.parameter_id >= 0
                || resolved.contains(&slot.parameter_id)
            {
                continue;
            }
            for (name, storage_type, value) in [
                ("m_value", "Double", slot.double_slot.clone()),
                ("m_int", "Integer", slot.integer_slot.clone()),
                ("m_str", "String", slot.string_slot.clone()),
                ("m_elemId", "ElementId", Fv::from(slot.element_id_slot)),
            ] {
                lines.push(json!({
                    "id": id,
                    "class": classes.get(&id).cloned().unwrap_or_else(|| root.class_name.clone()),
                    "parameter_id": slot.parameter_id,
                    "slot": name,
                    "storage_type": storage_type,
                    "value": value,
                    "level": level,
                    "source_element_id": id,
                    "source_class": root.class_name,
                    "target_name": null,
                    "target_family": null,
                }));
            }
        }
        Ok(())
    })?;
    for line in lines {
        writeln!(out, "{line}")?;
    }
    Ok(())
}
