//! #2297: each stair's own type as rvt-rs joins it, and where the join
//! leaves a stair untyped.
//!
//! FACT under test: rvt-rs types a stair by the one `OST_Stairs` type
//! definition its element record's reference list names (RE-28,
//! `partition_schema_mvp::stairs`). On the BIM4LCA housing, Revit's export
//! types the half-turn stairs by type 462868 and rvt-rs gives them no type:
//! either 462868 is not among the stair type definitions the scan finds, or
//! the stair's reference list names none or several of them. The native
//! record's own `m_typeId` is printed beside it.
//!
//! Output:
//!   stair-type-definitions <ids>
//!   stair <id> refs <ids> stair-types <ids> own-type <id|None>
//!   native <id> <class> m_typeId <id|none>
//!
//! Usage:
//!   cargo run --profile ci -p rvt-probes --example probe_2297_stair_types -- MODEL.rvt

use std::collections::BTreeSet;

use rvt::RevitFile;
use rvt::research::graph_value::Fv;
use rvt::research::native_document::{Options, extract_graphs};
use rvt::research::partition_element_records::{
    OST_STAIRS, REFERENCE_LIST_OFFSET, decode_reference_list,
};
use rvt::research::partition_type_records::{
    scan_type_records, type_definition_ids, unique_type_reference,
};
use rvt::walker::{InstanceField, iter_elements};

fn main() -> anyhow::Result<()> {
    let path = std::env::args().nth(1).expect("usage: MODEL.rvt");
    let mut rf = RevitFile::open(&path)?;
    let version = rf.basic_file_info()?.version;
    let declared = rvt::elem_table::declared_ids(&rvt::elem_table::parse_records(&mut rf)?);
    let stair_types =
        type_definition_ids(&scan_type_records(&mut rf, version, OST_STAIRS, &declared)?);
    println!("stair-type-definitions {stair_types:?}");
    let elements: Vec<_> = iter_elements(&mut rf)?
        .filter(|element| element.class == "Stair")
        .collect();
    let mut stairs: BTreeSet<u64> = BTreeSet::new();
    for element in elements {
        let Some(id) = element.id else { continue };
        stairs.insert(u64::from(id));
        let mut stream = None;
        let mut offset = None;
        for (name, value) in &element.fields {
            match (name.as_str(), value) {
                ("m_source_stream", InstanceField::String(v)) => stream = Some(v.clone()),
                ("m_source_offset", InstanceField::Integer { value, .. }) => {
                    offset = usize::try_from(*value).ok();
                }
                _ => {}
            }
        }
        let references = match (stream, offset) {
            (Some(stream), Some(offset)) => rf
                .inflated_partition(&stream)
                .ok()
                .and_then(|inflated| {
                    decode_reference_list(inflated.bytes(), offset + REFERENCE_LIST_OFFSET)
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let named: Vec<u64> = references
            .iter()
            .copied()
            .filter(|slot| u32::try_from(*slot).is_ok_and(|id| stair_types.contains(&id)))
            .collect();
        let own = unique_type_reference(&references, &stair_types);
        println!("stair {id} refs {references:?} stair-types {named:?} own-type {own:?}");
    }
    let options = Options {
        selected_ids: stairs,
        ..Options::default()
    };
    extract_graphs(&mut rf, &options, |record| {
        let class = record.class_name.as_deref().unwrap_or("?");
        let type_id = record
            .graph
            .as_ref()
            .and_then(|graph| graph.objects.first())
            .and_then(|root| root.fields.get("m_typeId"))
            .and_then(|field| field.get("m_id"))
            .and_then(|field| field.get("m_id64"))
            .and_then(Fv::as_i64);
        match type_id {
            Some(type_id) => println!(
                "native {} {class} m_typeId {type_id}",
                record.identity.element_id
            ),
            None => println!(
                "native {} {class} m_typeId none",
                record.identity.element_id
            ),
        }
        Ok(())
    })?;
    Ok(())
}
