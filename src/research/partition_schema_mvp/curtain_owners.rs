//! Curtain panels and mullions by the owner `Global/ElemTable` gives them: a roof of sloped
//! glazing or a curtain wall.

use super::*;

/// The system family of a roof of sloped glazing, as an English Revit names it.
const SLOPED_GLAZING_FAMILY: &str = "Sloped Glazing";

/// Give each panel and mullion the roof of sloped glazing or the curtain wall that owns it
/// (RE-571, #2468), as Revit's IFC4 exports do. A door or window set in the grid in place of a
/// panel is a part too.
///
/// The owner comes before what [`attach_curtain_walls`] made of the grids, the reference lists
/// and the record boxes (RE-574): it's Revit's whole for every part of seven projects, where a
/// panel of a roof can also be inside the box of a curtain wall beside it. A curtain wall that's
/// itself a panel of another one isn't in Revit's export, and its mullions are the outer one's,
/// which owns it. A part whose owner is neither keeps the whole it has.
///
/// On Autodesk's `rac_advanced` three such roofs own the 162 panels and mullions that Revit's
/// export has under them, and no other.
///
/// Such a roof has no body of its own, so one that no element record draws is added from its own
/// record.
pub(super) fn attach_curtain_owners(
    rf: &mut RevitFile,
    walls: &[DecodedElement],
    products: &mut Vec<DecodedElement>,
    openings: [&mut Vec<DecodedElement>; 2],
) {
    let has = |element: &DecodedElement, field: &str| {
        element.fields.iter().any(|(name, _)| name == field)
    };
    let curtain_part =
        |element: &DecodedElement| CURTAIN_WALL_PART_CLASSES.contains(&element.class.as_str());
    let [doors, windows] = openings;
    if !products.iter().any(curtain_part) {
        return;
    }
    let Ok(table) = crate::elem_table::parse_records(rf) else {
        return;
    };
    let owners: BTreeMap<u32, u32> = table
        .iter()
        .filter_map(|record| Some((record.current_id(), record.owner_id?)))
        .collect();
    // A part's owner, and for a panel or mullion that one's own.
    let above = |element: &DecodedElement| -> Vec<u32> {
        let owner = element.id.and_then(|id| owners.get(&id).copied());
        let next = owner
            .filter(|_| curtain_part(element))
            .and_then(|id| owners.get(&id).copied());
        owner.into_iter().chain(next).collect()
    };
    let curtain_walls: BTreeSet<u32> = walls
        .iter()
        .filter(|wall| wall.class == CURTAIN_WALL_CLASS)
        .filter_map(|wall| wall.id)
        .collect();
    let candidates: BTreeSet<u64> = products
        .iter()
        .filter(|element| curtain_part(element))
        .chain(doors.iter())
        .chain(windows.iter())
        .flat_map(&above)
        .filter(|owner| !curtain_walls.contains(owner))
        .map(u64::from)
        .collect();
    let roofs = crate::native_glazed_roofs::glazed_roofs(rf, &candidates).unwrap_or_default();
    let mut glazed: BTreeSet<u32> = BTreeSet::new();
    let in_roof = |owner: u32| roofs.contains_key(&u64::from(owner));
    for part in products
        .iter_mut()
        .filter(|element| curtain_part(element))
        .chain(doors.iter_mut())
        .chain(windows.iter_mut())
    {
        let whole = above(part)
            .into_iter()
            .find(|owner| in_roof(*owner) || curtain_walls.contains(owner));
        let Some(whole) = whole else {
            continue;
        };
        part.fields
            .retain(|(name, _)| name != AGGREGATE_WHOLE_FIELD);
        part.fields.push((
            AGGREGATE_WHOLE_FIELD.into(),
            InstanceField::ElementId { tag: 0, id: whole },
        ));
        if in_roof(whole) {
            glazed.insert(whole);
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
            "partition_schema_mvp::curtain_owners",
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
