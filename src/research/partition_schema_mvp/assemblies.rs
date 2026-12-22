//! Structural beam systems and trusses, and the beams in them.

use super::*;

/// The system family of a beam system, as an English Revit names it. The file does not
/// hold the name (`localized_system_family`).
const BEAM_SYSTEM_FAMILY: &str = "Structural Beam System";

/// Write each beam system and truss that holds one of `products` as an element of its
/// own with its beams under it, as Revit's IFC4 exports do (RE-537, #1444).
///
/// A beam system is on the highest storey Level at or below the lowest end of its beams'
/// lines, which is Revit's storey for all 90 systems of the three projects with storeys,
/// and a truss on the Level it is drawn from (2 of 2). A beam in one keeps the Level its
/// own record gives it: on a contributor's Revit 2019 project 412 truss members are on
/// another Level than their trusses are drawn from (#2414). In the file it is where its
/// assembly is.
pub(super) fn attach_assemblies(
    rf: &mut RevitFile,
    revit_version: u32,
    products: &mut Vec<DecodedElement>,
) {
    use crate::element_record_level_refs as refs;
    use crate::native_assemblies::AssemblyKind;
    if !products
        .iter()
        .any(|element| matches!(element.class.as_str(), "StructuralFraming" | "Brace"))
    {
        return;
    }
    let read = match crate::native_assemblies::assemblies(rf) {
        Ok(read) if !read.is_empty() => read,
        _ => return,
    };
    let storeys: BTreeMap<u32, f64> =
        crate::partition_level_records::recover_partition_levels(rf, revit_version)
            .unwrap_or_default()
            .iter()
            .filter(|level| level.building_story != Some(false))
            .map(|level| (level.element_id, level.elevation_feet))
            .collect();
    let mut by_id: BTreeMap<u32, usize> = products
        .iter()
        .enumerate()
        .filter_map(|(index, element)| Some((element.id?, index)))
        .collect();
    let narrow = |id: u64| u32::try_from(id).ok();
    for (id, assembly) in read {
        let Some(id) = narrow(id).filter(|id| !by_id.contains_key(id)) else {
            continue;
        };
        // A beam is in one assembly, and only a beam or brace is in any.
        let members: Vec<usize> = assembly
            .members
            .iter()
            .filter_map(|&member| by_id.get(&narrow(member)?).copied())
            .filter(|&member| {
                let beam = &products[member];
                matches!(beam.class.as_str(), "StructuralFraming" | "Brace")
                    && !beam
                        .fields
                        .iter()
                        .any(|(name, _)| name == AGGREGATE_WHOLE_FIELD)
            })
            .collect();
        if members.is_empty() {
            continue;
        }
        let (class, family, family_source, level) = match assembly.kind {
            AssemblyKind::BeamSystem => (
                "BeamSystem",
                Some(BEAM_SYSTEM_FAMILY.to_string()),
                Some(SYSTEM_FAMILY_SOURCE),
                assembly
                    .lowest_feet
                    .and_then(|lowest| refs::level_at_or_below(&storeys, lowest))
                    .map(|level| (level, refs::BEAM_SYSTEM_BASE_LEVEL_SOURCE)),
            ),
            AssemblyKind::Truss => (
                "Truss",
                assembly.family_name,
                None,
                assembly
                    .level
                    .and_then(narrow)
                    .filter(|level| storeys.contains_key(level))
                    .map(|level| (level, refs::TRUSS_REFERENCE_LEVEL_SOURCE)),
            ),
        };
        for member in members {
            products[member].fields.push((
                AGGREGATE_WHOLE_FIELD.into(),
                InstanceField::ElementId { tag: 0, id },
            ));
        }
        let mut element = DecodedElement {
            id: Some(id),
            class: class.into(),
            fields: Vec::new(),
            byte_range: 0..0,
            provenance: ElementProvenance::partition(
                &assembly.stream,
                0,
                "native_record",
                "partition_schema_mvp::assemblies",
                0.8,
                None::<String>,
            ),
        };
        element.provenance.source_offset = None;
        if let Some(type_id) = assembly.type_id.and_then(narrow) {
            element.fields.push((
                TYPE_ID_FIELD.into(),
                InstanceField::ElementId {
                    tag: 0,
                    id: type_id,
                },
            ));
        }
        for (field, text) in [
            (TYPE_NAME_FIELD, assembly.type_name),
            (FAMILY_NAME_FIELD, family),
            (FAMILY_NAME_SOURCE_FIELD, family_source.map(str::to_string)),
        ] {
            if let Some(text) = text {
                element
                    .fields
                    .push((field.into(), InstanceField::String(text)));
            }
        }
        if let Some((level, source)) = level {
            bind_record_level(&mut element, level, source);
        }
        by_id.insert(id, products.len());
        products.push(element);
    }
}
