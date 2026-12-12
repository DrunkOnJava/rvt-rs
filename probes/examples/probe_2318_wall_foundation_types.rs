//! #2318: why a wall foundation gets no type. For each element of the
//! Structural Foundations category whose record names the class `ContFooting`,
//! the ElementIds its record's reference list holds, which of them are type
//! records of the category (and which type definitions), the one type
//! definition `unique_type_reference` picks, the names any of them hold in
//! element data, and the ElementId-valued members of its native record.
//!
//! FACT under test: Revit's IFC4 exports of `rst_basic`'s 2024 save, by Revit
//! 24.3 and 26.5, name its 4 wall foundations `Wall Foundation:Bearing Footing
//! - 900 x 300:<id>` and type them by one `IfcFootingType` `STRIP_FOOTING`,
//! where rvt-rs writes `StructuralFoundation-<id>` with no type: which step of
//! the system type-name join (`types::attach_system_type_names`) misses them.
//!
//! Output:
//!   wall-foundation <id> type-id <id|-> type-name <name|-> family <name|->
//!     refs <ids> type-records <ids> definitions <ids> pick <id|->
//!   named <id> <name>             (element-data names of referenced ids)
//!   native <id> class <class> symbol-name <name> <member>=<id> ... (each wall
//!     foundation's and each type definition's native record)
//!   wall-foundations <n>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2318_wall_foundation_types -- MODEL.rvt

use std::collections::{BTreeMap, BTreeSet};

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::partition_schema_mvp as mvp;
use rvt::research::{partition_element_records as per, partition_names, partition_type_records};
use rvt::walker::InstanceField;

/// A wall foundation: its id, its reference list, the type id, type name and
/// family name rvt-rs gives it.
type Found = (u32, Vec<u32>, Option<u32>, Option<String>, Option<String>);

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let recovered =
        mvp::recover_partition_schema_mvp(&mut rf, version, rvt::walker::WalkerLimits::default())?;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let records = partition_type_records::scan_type_records(
        &mut rf,
        version,
        per::OST_STRUCTURAL_FOUNDATION,
        &declared,
    )?;
    let definitions = partition_type_records::type_definition_ids(&records);
    let type_records: BTreeSet<u32> = records.iter().map(|record| record.element_id).collect();
    let text = |element: &rvt::walker::DecodedElement, field: &str| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::String(v) if name == field => Some(v.clone()),
            _ => None,
        })
    };
    let mut wanted: BTreeSet<u32> = BTreeSet::new();
    let mut found: Vec<Found> = Vec::new();
    for element in recovered
        .products
        .iter()
        .chain(recovered.slabs.iter())
        .filter(|e| e.class == "StructuralFoundation")
        .filter(|e| text(e, mvp::REVIT_CLASS_FIELD).as_deref() == Some("ContFooting"))
    {
        let Some(id) = element.id else { continue };
        let mut stream = None;
        let mut offset = None;
        let mut type_id = None;
        for (name, value) in &element.fields {
            match (name.as_str(), value) {
                ("m_source_stream", InstanceField::String(v)) => stream = Some(v.clone()),
                ("m_source_offset", InstanceField::Integer { value, .. }) => {
                    offset = usize::try_from(*value).ok();
                }
                (n, InstanceField::ElementId { id, .. }) if n == mvp::TYPE_ID_FIELD => {
                    type_id = Some(*id);
                }
                _ => {}
            }
        }
        let references = match (stream, offset) {
            (Some(stream), Some(offset)) => rf
                .inflated_partition(&stream)
                .ok()
                .and_then(|inflated| {
                    offset
                        .checked_add(per::REFERENCE_LIST_OFFSET)
                        .and_then(|at| per::decode_reference_list(inflated.bytes(), at))
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let ids: Vec<u32> = references
            .iter()
            .filter_map(|&slot| u32::try_from(slot).ok())
            .collect();
        wanted.extend(ids.iter().copied());
        found.push((
            id,
            ids,
            type_id,
            text(element, mvp::TYPE_NAME_FIELD),
            text(element, mvp::FAMILY_NAME_FIELD),
        ));
    }
    let mut named: BTreeMap<u32, String> = BTreeMap::new();
    if let Some(header) = partition_names::element_data_header(version) {
        for stream in rf.partition_stream_names() {
            let Ok(inflated) = rf.inflated_partition(&stream) else {
                continue;
            };
            for (id, name) in
                partition_names::find_element_data_names(inflated.bytes(), &header, &wanted)
            {
                named.insert(id, format!("{name:?}"));
            }
        }
    }
    let list = |ids: &[u32]| {
        if ids.is_empty() {
            "-".to_string()
        } else {
            ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
        }
    };
    for (id, ids, type_id, type_name, family) in &found {
        let unique: Vec<u32> = ids
            .iter()
            .copied()
            .collect::<BTreeSet<u32>>()
            .into_iter()
            .collect();
        let in_records: Vec<u32> = unique
            .iter()
            .copied()
            .filter(|i| type_records.contains(i))
            .collect();
        let in_definitions: Vec<u32> = unique
            .iter()
            .copied()
            .filter(|i| definitions.contains(i))
            .collect();
        let references: Vec<u64> = ids.iter().map(|&i| u64::from(i)).collect();
        let pick = partition_type_records::unique_type_reference(&references, &definitions);
        println!(
            "wall-foundation {id} type-id {} type-name {} family {} refs {} type-records {} definitions {} pick {}",
            type_id.map_or("-".to_string(), |v| v.to_string()),
            type_name.as_deref().unwrap_or("-"),
            family.as_deref().unwrap_or("-"),
            list(&unique),
            list(&in_records),
            list(&in_definitions),
            pick.map_or("-".to_string(), |v| v.to_string()),
        );
    }
    for (id, name) in &named {
        println!("named {id} {name}");
    }
    let mut ids: BTreeSet<u64> = found.iter().map(|(id, ..)| u64::from(*id)).collect();
    // The picked type definitions too, for their native class and name.
    ids.extend(definitions.iter().map(|&id| u64::from(id)));
    extract_graphs(
        &mut rf,
        &Options {
            selected_ids: ids,
            ..Options::default()
        },
        |record| {
            let Some(root) = record.graph.as_ref().and_then(|g| g.objects.first()) else {
                return Ok(());
            };
            let mut members = Vec::new();
            if let Some(object) = root.fields.as_object() {
                for (name, value) in object.iter() {
                    if let Some(id) = value
                        .get("m_id")
                        .and_then(|v| v.get("m_id64"))
                        .and_then(Fv::as_i64)
                    {
                        members.push(format!("{name}={id}"));
                    }
                }
            }
            let symbol_name = record
                .graph
                .as_ref()
                .and_then(|g| g.objects.iter().find(|o| o.class_name == "SymbolInfo"))
                .and_then(|o| o.fields.get("m_name"))
                .and_then(Fv::as_str)
                .unwrap_or("-")
                .to_string();
            println!(
                "native {} class {} symbol-name {:?} {}",
                record.identity.element_id,
                record.class_name.as_deref().unwrap_or("-"),
                symbol_name,
                members.join(" ")
            );
            Ok(())
        },
    )?;
    println!("wall-foundations {}", found.len());
    Ok(())
}
