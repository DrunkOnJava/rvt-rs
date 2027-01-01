//! Reinforcing bars (RE-543).

use super::*;

/// Leave out every reinforcing bar element where the export asks for none (#1829), before
/// its line, shape and type are read, and count them.
pub(super) fn without_reinforcement(rf: &mut RevitFile, products: &mut Vec<DecodedElement>) {
    if !rf.reinforcement_off() {
        return;
    }
    let bars: Vec<_> = products
        .extract_if(.., |element| element.class == "Rebar")
        .map(|element| left_out_bar(&element))
        .collect();
    if !bars.is_empty() {
        rf.note_left_out("element_record_reinforcement_off", bars);
    }
}

fn left_out_bar(element: &DecodedElement) -> crate::partition_element_records::LeftOutElement {
    let framed = element.provenance.record_kind.as_deref() == Some("partition_element_record");
    crate::partition_element_records::LeftOutElement {
        element_id: element.id,
        class: element.class.clone(),
        stream: element.provenance.source_stream.clone().filter(|_| framed),
        offset: element.provenance.source_offset.filter(|_| framed),
        detail: None,
    }
}

/// Give each reinforcing bar element its type and name from its own record
/// ([`crate::native_rebar`], RE-543), as Revit's export names it: `Rebar Bar:<type>`, its
/// shape where it has one, and its ElementId.
///
/// One whose centre line isn't read is left out and counted: every one in a file from
/// before Revit 2023, which saves none, and a set of bars of several lengths. Its record's
/// box holds the whole set, so it would be drawn as a block.
pub(super) fn attach_bar_sets(rf: &mut RevitFile, products: &mut Vec<DecodedElement>) {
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
    let built_in = Names::of(rf);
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
            left_out.push(left_out_bar(element));
            return false;
        };
        // Revit's export names no shape of a bar in an area reinforcement.
        let shape = set.shape.as_ref().filter(|_| set.system.is_none());
        let family = built_in.name("Rebar Bar");
        let named = match shape {
            Some(shape) => {
                let word = built_in.name("Shape");
                format!("{family}:{} : {word} {shape}:{id}", set.type_name)
            }
            None => format!("{family}:{}:{id}", set.type_name),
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
                InstanceField::String(family.into()),
            ),
            (ELEMENT_NAME_FIELD.to_string(), InstanceField::String(named)),
        ]);
        // Derived fields read from the Rebar/RebarInstance/RebarShape records:
        // not saved Revit parameters, written as the project-defined
        // `RvtRebarParameters` set by the IFC writer.
        for (caption, feet) in &set.shape_parameters {
            element.fields.push((
                crate::native_rebar::rebar_shape_parameter_field(caption),
                InstanceField::Float {
                    value: *feet,
                    size: 8,
                },
            ));
        }
        if let Some(rule) = set.layout_rule {
            element.fields.push((
                crate::native_rebar::REBAR_LAYOUT_RULE_FIELD.to_string(),
                InstanceField::Integer {
                    value: rule,
                    signed: true,
                    size: 8,
                },
            ));
        }
        if let Some(spacing) = set.spacing_feet {
            element.fields.push((
                crate::native_rebar::REBAR_SPACING_FIELD.to_string(),
                InstanceField::Float {
                    value: spacing,
                    size: 8,
                },
            ));
        }
        if let Some(length) = set.bar_length_feet {
            element.fields.push((
                crate::native_rebar::REBAR_BAR_LENGTH_FIELD.to_string(),
                InstanceField::Float {
                    value: length,
                    size: 8,
                },
            ));
        }
        if let Some(mark) = &set.schedule_mark {
            element.fields.push((
                crate::native_rebar::REBAR_SCHEDULE_MARK_FIELD.to_string(),
                InstanceField::String(mark.clone()),
            ));
        }
        if let Ok(number_of_bars) = i64::try_from(set.bars.len()) {
            element.fields.push((
                crate::native_rebar::REBAR_NUMBER_OF_BARS_FIELD.to_string(),
                InstanceField::Integer {
                    value: number_of_bars,
                    signed: true,
                    size: 8,
                },
            ));
        }
        true
    });
    if !left_out.is_empty() {
        rf.note_left_out("element_record_rebar_without_centre_line", left_out);
    }
    rf.keep_bar_sets(sets);
}
