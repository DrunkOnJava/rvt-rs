//! RE-525: which parameter gives a family instance the materials its own parameters name.
//!
//! FACT under test: RE-200 takes every `m_elemId` among a family instance's own parameter
//! entries that is a material's ElementId as a material of its geometry. On Autodesk's
//! `rme_advanced` sample that gives 936 duct fittings, 489 pipe fittings and 309 air
//! terminals the material "Wood - Laminated", where Revit's own IFC4 export writes
//! `<Unnamed>`. An entry whose parameter does not hold a material must not count. For the
//! instances of types whose geometry has no material of its own (RE-149) this prints:
//!
//! - `census <n> param=<id> <kind> <storage> <spec> caption=<name> material=<id> <name>`:
//!   the entries whose `m_elemId` is a material's id, by the parameter's definition;
//! - `entry <instance> <json>`: the first two such entries of each parameter, whole;
//! - `definition <id> <json>`: the definition record's own fields, for a positive id.
//!
//! ```text
//! cargo run --profile ci -p rvt-probes --example probe_re525_material_like_parameters -- model.rvt
//! ```

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::partition_schema_mvp::{TYPE_ID_FIELD, recover_partition_schema_mvp};
use rvt::research::partition_type_materials::unset_material_types;
use rvt::walker::{InstanceField, WalkerLimits};

fn id_of(value: Option<&Fv>) -> Option<i64> {
    value.and_then(|v| v.pointer("/m_id/m_id64").and_then(Fv::as_i64))
}

fn main() -> anyhow::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        anyhow::bail!("usage: probe_re525_material_like_parameters MODEL.rvt");
    };
    let mut rf = RevitFile::open_with_limits(&path, rvt::cli::open_limits(None, None, true))?;
    let version = rf.basic_file_info()?.version;
    let decoded = recover_partition_schema_mvp(&mut rf, version, WalkerLimits::default())?;
    let unset = unset_material_types(&mut rf, version);
    let records = rvt::elem_table::parse_records(&mut rf)?;
    let declared = rvt::elem_table::declared_ids(&records);
    let names =
        rvt::research::partition_materials::scan_material_names(&mut rf, version, &declared)?;
    let mut class_of: BTreeMap<u64, String> = BTreeMap::new();
    for element in decoded.columns.iter().chain(&decoded.products) {
        let unset_type = element.fields.iter().any(|(name, value)| {
            matches!(value, InstanceField::ElementId { id, .. }
                if name == TYPE_ID_FIELD && unset.contains(id))
        });
        if let (Some(id), true) = (element.id, unset_type) {
            class_of.insert(u64::from(id), element.class.clone());
        }
    }
    println!("instances of types with no material: {}", class_of.len());
    let options = Options {
        selected_ids: class_of.keys().copied().collect(),
        ..Options::default()
    };
    type Hit = (i64, i64);
    let mut census: BTreeMap<Hit, usize> = BTreeMap::new();
    let mut classes: BTreeMap<Hit, BTreeSet<String>> = BTreeMap::new();
    let mut shown: BTreeMap<i64, Vec<String>> = BTreeMap::new();
    extract_graphs(&mut rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        for object in graph
            .objects
            .iter()
            .filter(|o| o.class_name == "FamilyParams")
        {
            let Some(params) = object.fields.get("m_params").and_then(Fv::as_array) else {
                continue;
            };
            for entry in params {
                let Some(value) = id_of(entry.get("m_elemId")) else {
                    continue;
                };
                if !u32::try_from(value).is_ok_and(|v| names.contains_key(&v)) {
                    continue;
                }
                let param = id_of(entry.get("m_paramId")).unwrap_or(0);
                *census.entry((param, value)).or_default() += 1;
                classes
                    .entry((param, value))
                    .or_default()
                    .insert(class_of.get(&id).cloned().unwrap_or_default());
                let lines = shown.entry(param).or_default();
                if lines.len() < 2 {
                    lines.push(format!("entry {id} {}", entry.to_json()));
                }
            }
        }
        Ok(())
    })?;
    let mut definitions: BTreeMap<i64, String> = BTreeMap::new();
    let wanted: BTreeSet<u64> = census
        .keys()
        .filter_map(|(param, _)| u64::try_from(*param).ok())
        .collect();
    if !wanted.is_empty() {
        let options = Options {
            selected_ids: wanted,
            ..Options::default()
        };
        extract_graphs(&mut rf, &options, |record| {
            if let Some(graph) = record.graph.as_ref() {
                let text: Vec<String> = graph
                    .objects
                    .iter()
                    .take(4)
                    .map(|o| {
                        let mut json = o.fields.to_json().to_string();
                        json.truncate(json.char_indices().nth(700).map_or(json.len(), |(i, _)| i));
                        format!("{}{json}", o.class_name)
                    })
                    .collect();
                definitions.insert(record.identity.element_id as i64, text.join(" | "));
            }
            Ok(())
        })?;
    }
    for ((param, value), n) in &census {
        let material = u32::try_from(*value)
            .ok()
            .and_then(|v| names.get(&v))
            .map_or("?", String::as_str);
        println!(
            "census {n} param={param} material={value} {material:?} classes={:?}",
            classes[&(*param, *value)]
        );
    }
    for lines in shown.values() {
        for line in lines {
            println!("{line}");
        }
    }
    for (id, text) in &definitions {
        println!("definition {id} {text}");
    }
    Ok(())
}
