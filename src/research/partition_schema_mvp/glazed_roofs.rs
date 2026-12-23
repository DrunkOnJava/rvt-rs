//! Roofs of sloped glazing, with the panels and mullions in them.

use super::*;

/// The system family of a roof of sloped glazing, as an English Revit names it.
const SLOPED_GLAZING_FAMILY: &str = "Sloped Glazing";

/// Make each roof of sloped glazing the whole of its panels and mullions, as Revit's IFC4
/// exports do (RE-571, #2468): an `IfcRoof` with no body of its own.
///
/// `Global/ElemTable` gives the roof as each part's owner. On Autodesk's `rac_advanced` the
/// three such roofs own the 162 panels and mullions that Revit's export has under them, and no
/// other. A door or window set in one in place of a panel is a part too, as in a curtain wall.
///
/// A roof that no element record draws is added from its own record: it has nothing to draw. The
/// parts are external, Revit's `IsExternal` on all 162.
pub(super) fn attach_glazed_roofs(
    rf: &mut RevitFile,
    products: &mut Vec<DecodedElement>,
    openings: [&mut Vec<DecodedElement>; 2],
) {
    let has = |element: &DecodedElement, field: &str| {
        element.fields.iter().any(|(name, _)| name == field)
    };
    let curtain_part =
        |element: &DecodedElement| CURTAIN_WALL_PART_CLASSES.contains(&element.class.as_str());
    let [doors, windows] = openings;
    let parts: BTreeSet<u32> = products
        .iter()
        .filter(|element| curtain_part(element))
        .chain(doors.iter())
        .chain(windows.iter())
        .filter(|element| !has(element, AGGREGATE_WHOLE_FIELD))
        .filter_map(|element| element.id)
        .collect();
    if !products.iter().any(curtain_part) || parts.is_empty() {
        return;
    }
    let Ok(table) = crate::elem_table::parse_records(rf) else {
        return;
    };
    let owners: BTreeMap<u32, u32> = table
        .iter()
        .filter_map(|record| Some((record.current_id(), record.owner_id?)))
        .filter(|(id, _)| parts.contains(id))
        .collect();
    let candidates: BTreeSet<u64> = owners.values().map(|&owner| u64::from(owner)).collect();
    let roofs = match crate::native_glazed_roofs::glazed_roofs(rf, &candidates) {
        Ok(roofs) if !roofs.is_empty() => roofs,
        _ => return,
    };
    let mut glazed: BTreeSet<u32> = BTreeSet::new();
    for part in products
        .iter_mut()
        .chain(doors.iter_mut())
        .chain(windows.iter_mut())
    {
        let owner = part
            .id
            .filter(|_| !has(part, AGGREGATE_WHOLE_FIELD))
            .and_then(|id| owners.get(&id).copied())
            .filter(|&owner| roofs.contains_key(&u64::from(owner)));
        let Some(roof) = owner else {
            continue;
        };
        glazed.insert(roof);
        part.fields.push((
            AGGREGATE_WHOLE_FIELD.into(),
            InstanceField::ElementId { tag: 0, id: roof },
        ));
        if curtain_part(part) && !has(part, IS_EXTERNAL_FIELD) {
            part.fields
                .push((IS_EXTERNAL_FIELD.into(), InstanceField::Bool(true)));
        }
    }
    let locale = rf.basic_file_info().ok().and_then(|info| info.locale);
    let family = localized_system_family(SLOPED_GLAZING_FAMILY, locale.as_deref());
    for (id, roof) in roofs {
        let Some(id) = u32::try_from(id).ok().filter(|id| glazed.contains(id)) else {
            continue;
        };
        let held = products
            .iter()
            .position(|element| element.class == "Roof" && element.id == Some(id));
        let index = held.unwrap_or_else(|| {
            products.push(unrecorded_roof(id, &roof));
            products.len() - 1
        });
        let element = &mut products[index];
        element
            .fields
            .push((GLAZED_ROOF_FIELD.into(), InstanceField::Bool(true)));
        if has(element, TYPE_NAME_FIELD) {
            continue;
        }
        if let Ok(type_id) = u32::try_from(roof.type_id) {
            element.fields.push((
                TYPE_ID_FIELD.into(),
                InstanceField::ElementId {
                    tag: 0,
                    id: type_id,
                },
            ));
        }
        let Some(type_name) = roof.type_name else {
            continue;
        };
        for (field, text) in [
            (TYPE_NAME_FIELD, type_name.as_str()),
            (FAMILY_NAME_FIELD, family),
            (FAMILY_NAME_SOURCE_FIELD, SYSTEM_FAMILY_SOURCE),
        ] {
            element
                .fields
                .push((field.into(), InstanceField::String(text.into())));
        }
    }
}

/// A roof of sloped glazing that no element record draws, on the Level its own record names.
fn unrecorded_roof(id: u32, roof: &crate::native_glazed_roofs::GlazedRoof) -> DecodedElement {
    let mut element = DecodedElement {
        id: Some(id),
        class: "Roof".into(),
        fields: Vec::new(),
        byte_range: 0..0,
        provenance: ElementProvenance::partition(
            &roof.stream,
            0,
            "native_record",
            "partition_schema_mvp::glazed_roofs",
            0.8,
            None::<String>,
        ),
    };
    element.provenance.source_offset = None;
    if let Some(level) = roof.level.and_then(|level| u32::try_from(level).ok()) {
        bind_record_level(
            &mut element,
            level,
            crate::element_record_level_refs::ASSOCIATED_LEVEL_SOURCE,
        );
    }
    element
}
