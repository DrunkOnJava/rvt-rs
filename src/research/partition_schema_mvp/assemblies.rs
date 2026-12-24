//! Structural beam systems and trusses, and the beams in them, and assemblies of any elements.

use super::*;

/// The system family of a beam system, as an English Revit names it. The file does not
/// hold the name (`localized_system_family`).
const BEAM_SYSTEM_FAMILY: &str = "Structural Beam System";

/// The system family of an assembly named by `category`, as an English Revit names it:
/// `Structural Columns Assembly` and `Pipes Assembly` are the two measured (RE-600). The file
/// doesn't hold this name either. `None` for a category that's part of another, whose name Revit
/// may write otherwise.
fn assembly_family(category: i64) -> Option<String> {
    crate::partition_element_records::builtin_category_name(category)
        .filter(|name| !name.contains(':'))
        .map(|name| format!("{name} Assembly"))
}

/// The storey of an assembly whose lowest part has its bottom at `base_feet`: the highest of
/// `storeys` at or below it, or the lowest of all. `None` where two share that elevation.
fn assembly_storey(storeys: &BTreeMap<u32, f64>, base_feet: f64) -> Option<u32> {
    let lowest = storeys.values().copied().min_by(f64::total_cmp)?;
    crate::element_record_level_refs::level_at_or_below(storeys, base_feet.max(lowest))
}

/// Write each beam system, truss and assembly that holds one of the elements in `lists` as an
/// element of its own with its parts under it, as Revit's IFC4 exports do (RE-537, RE-600, #1444).
/// The first of `lists` takes them.
///
/// A beam system is on the highest storey Level at or below the lowest end of its beams'
/// lines, which is Revit's storey for all 90 systems of the three projects with storeys,
/// and a truss on the Level it is drawn from (2 of 2). A beam in one keeps the Level its
/// own record gives it: on a contributor's Revit 2019 project 412 truss members are on
/// another Level than their trusses are drawn from (#2414). In the file it is where its
/// assembly is.
///
/// An assembly is on the storey of its lowest part's bottom ([`assembly_storey`]). Any element can
/// be in one, but not one that's already part of another, such as a
/// flight of a stair.
pub(super) fn attach_assemblies(
    rf: &mut RevitFile,
    revit_version: u32,
    lists: &mut [&mut Vec<DecodedElement>],
) {
    use crate::element_record_level_refs as refs;
    use crate::native_assemblies::AssemblyKind;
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
    // The list each element is in, and its index there.
    let mut by_id: BTreeMap<u32, (usize, usize)> = lists
        .iter()
        .enumerate()
        .flat_map(|(list, elements)| {
            elements
                .iter()
                .enumerate()
                .filter_map(move |(index, element)| Some((element.id?, (list, index))))
        })
        .collect();
    let narrow = |id: u64| u32::try_from(id).ok();
    // An assembly can hold a beam system or a truss, so those come first.
    let (last, first): (Vec<_>, Vec<_>) = read
        .into_iter()
        .partition(|(_, assembly)| assembly.kind == AssemblyKind::Assembly);
    for (id, assembly) in first.into_iter().chain(last) {
        let Some(id) = narrow(id).filter(|id| !by_id.contains_key(id)) else {
            continue;
        };
        // An element is part of one whole, and only a beam or brace is in a beam system or truss.
        let members: Vec<(usize, usize)> = assembly
            .members
            .iter()
            .filter_map(|&member| by_id.get(&narrow(member)?).copied())
            .filter(|&(list, index)| {
                let part = &lists[list][index];
                (assembly.kind == AssemblyKind::Assembly
                    || matches!(part.class.as_str(), "StructuralFraming" | "Brace"))
                    && !part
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
            AssemblyKind::Assembly => (
                "AssemblyInstance",
                assembly.category.and_then(assembly_family),
                Some(SYSTEM_FAMILY_SOURCE),
                members
                    .iter()
                    .filter_map(|&(list, index)| record_base_feet(&lists[list][index]))
                    .min_by(f64::total_cmp)
                    .and_then(|base| assembly_storey(&storeys, base))
                    .map(|level| (level, refs::ASSEMBLY_BASE_LEVEL_SOURCE)),
            ),
        };
        let family_source = family_source.filter(|_| family.is_some());
        for (list, index) in members {
            lists[list][index].fields.push((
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
        by_id.insert(id, (0, lists[0].len()));
        lists[0].push(element);
    }
}
