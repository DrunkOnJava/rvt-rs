//! Reinforcing bars (RE-543).

use super::*;

/// Give each reinforcing bar element its type, name and material from its own record
/// ([`crate::native_rebar`], RE-543), as Revit's export names it: `Rebar Bar:<type>`, its
/// shape where it has one, and its ElementId.
///
/// One whose centre line isn't read is left out and counted: every one in a file from
/// before Revit 2023, which saves none, and a set of bars of several lengths. Its record's
/// box holds the whole set, so it would be drawn as a block.
pub(super) fn attach_bar_sets(
    rf: &mut RevitFile,
    revit_version: u32,
    products: &mut Vec<DecodedElement>,
) {
    let is_bar = |element: &DecodedElement| element.class == "Rebar";
    let elements: BTreeSet<u64> = products
        .iter()
        .filter(|element| is_bar(element))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    if !products.iter().any(is_bar) {
        return;
    }
    let sets = crate::native_rebar::bar_sets(rf, &elements).unwrap_or_default();
    let materials = if sets.values().any(|set| set.material.is_some()) {
        crate::elem_table::parse_records(rf)
            .map(|records| crate::elem_table::declared_ids(&records))
            .ok()
            .and_then(|declared| {
                crate::partition_materials::scan_material_names(rf, revit_version, &declared).ok()
            })
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };
    let mut left_out = Vec::new();
    products.retain_mut(|element| {
        if !is_bar(element) {
            return true;
        }
        let read = element
            .id
            .and_then(|id| Some((id, sets.get(&u64::from(id))?)))
            .and_then(|(id, set)| Some((id, u32::try_from(set.type_id).ok()?, set)))
            .filter(|(_, _, set)| !set.bars.is_empty());
        let Some((id, type_id, set)) = read else {
            let framed =
                element.provenance.record_kind.as_deref() == Some("partition_element_record");
            left_out.push(crate::partition_element_records::LeftOutElement {
                element_id: element.id,
                class: element.class.clone(),
                stream: element.provenance.source_stream.clone().filter(|_| framed),
                offset: element.provenance.source_offset.filter(|_| framed),
                detail: None,
            });
            return false;
        };
        // Revit's export names no shape of a bar in an area reinforcement.
        let shape = set.shape.as_ref().filter(|_| set.system.is_none());
        let named = match shape {
            Some(shape) => format!("{REBAR_FAMILY}:{} : Shape {shape}:{id}", set.type_name),
            None => format!("{REBAR_FAMILY}:{}:{id}", set.type_name),
        };
        let given = [
            TYPE_ID_FIELD,
            TYPE_NAME_FIELD,
            FAMILY_NAME_FIELD,
            ELEMENT_NAME_FIELD,
        ];
        element
            .fields
            .retain(|(name, _)| !given.contains(&name.as_str()));
        element.fields.extend([
            (
                TYPE_ID_FIELD.to_string(),
                InstanceField::ElementId {
                    tag: 0,
                    id: type_id,
                },
            ),
            (
                TYPE_NAME_FIELD.to_string(),
                InstanceField::String(set.type_name.clone()),
            ),
            (
                FAMILY_NAME_FIELD.to_string(),
                InstanceField::String(REBAR_FAMILY.into()),
            ),
            (ELEMENT_NAME_FIELD.to_string(), InstanceField::String(named)),
        ]);
        let material = set
            .material
            .and_then(|id| materials.get(&u32::try_from(id).ok()?));
        if let Some(name) = material {
            element.fields.push((
                TYPE_MATERIAL_FIELD.into(),
                InstanceField::String(name.clone()),
            ));
        }
        true
    });
    if !left_out.is_empty() {
        rf.note_left_out("element_record_rebar_without_centre_line", left_out);
    }
}

/// The system family of every bar type.
const REBAR_FAMILY: &str = "Rebar Bar";
