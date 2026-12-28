//! Named parameters, `IsExternal`, phases created and serial numbers of record-backed elements.

use super::*;

pub(super) fn attach_type_text_parameters(
    parameters: &BTreeMap<u32, BTreeMap<&'static str, String>>,
    elements: &mut [DecodedElement],
) {
    for element in elements.iter_mut() {
        let type_id = element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        });
        let Some(values) = type_id.and_then(|id| parameters.get(&id)) else {
            continue;
        };
        for (name, value) in values {
            element.fields.push((
                format!("{TYPE_PARAMETER_FIELD_PREFIX}{name}"),
                InstanceField::String(value.clone()),
            ));
        }
    }
}

/// Give each door and window of `groups` that its type's family type table
/// gave no Fire Rating (RE-354) the value of its saved parameter captioned
/// [`FIRE_RATING_CAPTION`], its own before its type's, as the field
/// [`attach_type_text_parameters`] would have given it: the export writes it
/// as the `FireRating` of the standard sets that define one, after a parameter
/// named for the property (`named_parameter_properties`). puzzbobb's Revit
/// 2025 window types hold their `0.5h` as a family parameter of that caption,
/// which the type-table scan does not read (#1507, #1730). On the releases in
/// [`SAVED_FIRE_RATING_REVIT_VERSIONS`] only.
pub(super) fn attach_saved_fire_ratings(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 2],
) {
    if !SAVED_FIRE_RATING_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let field = format!("{TYPE_PARAMETER_FIELD_PREFIX}{FIRE_RATING_CAPTION}");
    let ids: BTreeSet<u64> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| !element.fields.iter().any(|(name, _)| *name == field))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    if ids.is_empty() {
        return;
    }
    let is_fire_rating: fn(&str) -> bool = |caption| caption == FIRE_RATING_CAPTION;
    let Ok(saved) = crate::native_element_parameters::read_property_values(
        rf,
        &ids,
        is_fire_rating,
        is_fire_rating,
    ) else {
        return;
    };
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(id) = element.id.map(u64::from).filter(|id| ids.contains(id)) else {
            continue;
        };
        let rating = saved.elements.get(&id).and_then(|parameters| {
            parameters
                .iter()
                .filter(|parameter| parameter.name.as_deref() == Some(FIRE_RATING_CAPTION))
                .find_map(|parameter| parameter.value.as_str().filter(|text| !text.is_empty()))
        });
        if let Some(rating) = rating {
            element
                .fields
                .push((field.clone(), InstanceField::String(rating.to_string())));
        }
    }
}

/// The text saved in a type's built-in Manufacturer parameter (-1010108),
/// by type ElementId, for the types the elements of `groups` name, on the
/// releases in [`SAVED_TYPE_MANUFACTURER_REVIT_VERSIONS`]. Revit's 2024 and
/// later saves keep it in the type's value block, which
/// [`attach_type_text_parameters`] reads from the type-table scan (RE-354);
/// earlier saves keep it in the type's family parameter slot, where no
/// definition captions it (RE-207 §7, RE-647). The slot's string field holds
/// the text on the 2019 and 2022 rac_basic saves, and each value is the
/// Manufacturer Revit's 2024 export of the same sample writes for that type.
pub(super) fn saved_type_manufacturers(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 6],
) -> BTreeMap<u32, BTreeMap<&'static str, String>> {
    let mut manufacturers = BTreeMap::new();
    if !SAVED_TYPE_MANUFACTURER_REVIT_VERSIONS.contains(&revit_version) {
        return manufacturers;
    }
    let type_ids: BTreeSet<u64> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| {
            element.fields.iter().find_map(|(name, value)| match value {
                InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => {
                    Some(u64::from(*id))
                }
                _ => None,
            })
        })
        .collect();
    if type_ids.is_empty() {
        return manufacturers;
    }
    let is_manufacturer: fn(&str) -> bool = |name| name == MANUFACTURER_CAPTION;
    let Ok(saved) = crate::native_element_parameters::read_builtin_property_values(
        rf,
        &type_ids,
        is_manufacturer,
        is_manufacturer,
    ) else {
        return manufacturers;
    };
    for type_id in type_ids {
        let Some(value) = saved.elements.get(&type_id).and_then(|parameters| {
            parameters
                .iter()
                .filter(|parameter| {
                    parameter.parameter_id == MANUFACTURER_PARAMETER_ID
                        && parameter.storage_type == "String"
                        && parameter.level == crate::native_element_parameters::ParameterLevel::Type
                })
                .find_map(|parameter| parameter.value.as_str().filter(|text| !text.is_empty()))
        }) else {
            continue;
        };
        let Ok(type_id) = u32::try_from(type_id) else {
            continue;
        };
        manufacturers
            .entry(type_id)
            .or_default()
            .insert(MANUFACTURER_CAPTION, value.to_string());
    }
    manufacturers
}

/// The caption Revit shows for the built-in Manufacturer parameter, in which
/// a type's value is written to `Pset_ManufacturerTypeInformation`.
pub(super) const MANUFACTURER_CAPTION: &str = "Manufacturer";

/// `BuiltInParameter.MANUFACTURER`, the id of the saved type parameter
/// [`MANUFACTURER_CAPTION`] names (RE-647).
pub(super) const MANUFACTURER_PARAMETER_ID: i64 = -1010108;

/// Give each door and window of `groups` that has no Fire Rating from the type
/// table the value of its type's saved built-in Fire Rating parameter
/// (-1001206), as its type's family parameter slot holds it on the releases in
/// [`SAVED_TYPE_FIRE_RATING_REVIT_VERSIONS`] (#1158). The read asks for the
/// built-in table's `Fire Rating` row (whose slot field is `m_str`) and for
/// the value to be inherited from the element's type, so an instance record
/// without the slot takes its family symbol's. Only the type-level built-in
/// string is taken; an instance-level value of another caption is the 2024+
/// read's job ([`attach_saved_fire_ratings`]).
///
/// Revit 2020's own IFC export of a locally authored save writes the value on
/// both doors and their type (`Pset_DoorCommon.FireRating`), so on that
/// release the value is attached as the type text field the export already
/// copies to both. Revit 2019's own IFC export of `rac_advanced` writes the
/// value only on the doors (ten instances, no type), so on 2015 to 2019 the
/// value is attached as the element's own named `Pset_DoorCommon.FireRating`
/// property instead; the type text field is not set and no type set is
/// emitted.
pub(super) fn attach_saved_builtin_fire_ratings(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 2],
) {
    if !SAVED_TYPE_FIRE_RATING_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let field = if revit_version <= 2019 {
        format!("{NAMED_PARAMETER_FIELD_PREFIX}Pset_DoorCommon.FireRating")
    } else {
        format!("{TYPE_PARAMETER_FIELD_PREFIX}{FIRE_RATING_CAPTION}")
    };
    let ids: BTreeSet<u64> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| !element.fields.iter().any(|(name, _)| *name == field))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    if ids.is_empty() {
        return;
    }
    let is_fire_rating: fn(&str) -> bool = |caption| caption == FIRE_RATING_CAPTION;
    let Ok(saved) = crate::native_element_parameters::read_builtin_property_values(
        rf,
        &ids,
        is_fire_rating,
        is_fire_rating,
    ) else {
        return;
    };
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(id) = element.id.map(u64::from).filter(|id| ids.contains(id)) else {
            continue;
        };
        let rating = saved.elements.get(&id).and_then(|parameters| {
            parameters
                .iter()
                .filter(|parameter| {
                    parameter.parameter_id == FIRE_RATING_PARAMETER_ID
                        && parameter.storage_type == "String"
                        && parameter.level == crate::native_element_parameters::ParameterLevel::Type
                })
                .find_map(|parameter| parameter.value.as_str().filter(|text| !text.is_empty()))
        });
        if let Some(rating) = rating {
            element
                .fields
                .push((field.clone(), InstanceField::String(rating.to_string())));
        }
    }
}

/// `BuiltInParameter.FIRE_RATING` (`DOOR_FIRE_RATING`), the id of the saved
/// type parameter [`FIRE_RATING_CAPTION`] names (#1158).
pub(super) const FIRE_RATING_PARAMETER_ID: i64 = -1001206;

/// The `IsExternal` Revit's exporter calculates for `element` (RE-193),
/// following revit-ifc's `CategoryUtil.IsElementExternal` (CLEANROOM.md
/// source 5): a parameter named [`IS_EXTERNAL_PARAMETER_NAME`] on the
/// element, then on its type; its type's Function, external unless interior
/// (0); a roof is external; otherwise not external, where `last_step`
/// allows it. `None` for the classes whose value cannot be calculated from
/// what is read, and where the last step is not allowed.
pub(super) fn calculated_is_external(element: &DecodedElement, last_step: bool) -> Option<bool> {
    let flag = |wanted: &str| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Bool(flag) if name == wanted => Some(*flag),
            _ => None,
        })
    };
    if let Some(value) = flag(&format!(
        "{NAMED_PARAMETER_FIELD_PREFIX}{IS_EXTERNAL_PARAMETER_NAME}"
    ))
    .or_else(|| {
        flag(&format!(
            "{TYPE_NAMED_PARAMETER_FIELD_PREFIX}{IS_EXTERNAL_PARAMETER_NAME}"
        ))
    }) {
        return Some(value);
    }
    let function = element.fields.iter().find_map(|(name, value)| match value {
        InstanceField::Integer { value, .. } if name == TYPE_FUNCTION_FIELD => Some(*value),
        _ => None,
    });
    if let Some(function) = function {
        return Some(function != 0);
    }
    if element.class == "Roof" {
        return Some(true);
    }
    let class = element.class.as_str();
    if !last_step
        || IS_EXTERNAL_FUNCTION_CLASSES.contains(&class)
        || IS_EXTERNAL_UNKNOWN_CLASSES.contains(&class)
    {
        return None;
    }
    Some(false)
}

/// Give each element of `groups` the Yes/No parameters named `IsExternal` or
/// `<property set>.IsExternal` that it carries ([`NAMED_PARAMETER_FIELD_PREFIX`];
/// for the plain name also its type's, [`TYPE_NAMED_PARAMETER_FIELD_PREFIX`]),
/// then the value Revit's exporter calculates ([`IS_EXTERNAL_FIELD`]). Revit's
/// exporter reads `Pset_WallCommon.IsExternal` on a wall before anything else,
/// and the BIM4LCA office defines one such parameter for each of twelve
/// property sets (RE-193).
pub(super) fn attach_is_external(
    rf: &mut RevitFile,
    revit_version: u32,
    mut groups: [&mut Vec<DecodedElement>; 8],
) {
    use crate::partition_room_parameters as prp;
    let last_step = IS_EXTERNAL_LAST_STEP_REVIT_VERSIONS.contains(&revit_version);
    let type_of = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::ElementId { id, .. } if name == TYPE_ID_FIELD => Some(*id),
            _ => None,
        })
    };
    let parameters: Vec<(String, u32)> = prp::find_parameter_definitions(rf, revit_version)
        .into_iter()
        .filter(|(name, _)| {
            name == IS_EXTERNAL_PARAMETER_NAME
                || name.ends_with(&format!(".{IS_EXTERNAL_PARAMETER_NAME}"))
        })
        .collect();
    if !parameters.is_empty() {
        let owners: BTreeSet<u32> = groups
            .iter()
            .flat_map(|elements| elements.iter())
            .flat_map(|element| element.id.into_iter().chain(type_of(element)))
            .collect();
        let ids: Vec<i64> = parameters.iter().map(|(_, id)| i64::from(*id)).collect();
        let mut found = prp::scan_integer_parameters(rf, revit_version, &owners, &ids);
        let values: Vec<(String, BTreeMap<u32, u32>)> = parameters
            .into_iter()
            .map(|(name, id)| {
                let values = found.remove(&i64::from(id)).unwrap_or_default();
                (name, values)
            })
            .collect();
        for element in groups.iter_mut().flat_map(|elements| elements.iter_mut()) {
            let type_id = type_of(element);
            for (name, found) in &values {
                if let Some(&value) = element.id.and_then(|id| found.get(&id)) {
                    element.fields.push((
                        format!("{NAMED_PARAMETER_FIELD_PREFIX}{name}"),
                        InstanceField::Bool(value != 0),
                    ));
                }
                if let (true, Some(&value)) = (
                    name == IS_EXTERNAL_PARAMETER_NAME,
                    type_id.and_then(|id| found.get(&id)),
                ) {
                    element.fields.push((
                        format!("{TYPE_NAMED_PARAMETER_FIELD_PREFIX}{name}"),
                        InstanceField::Bool(value != 0),
                    ));
                }
            }
        }
    }
    attach_calculated_is_external(
        groups.into_iter().flat_map(|elements| elements.iter_mut()),
        last_step,
    );
}

/// Whether `value` is a Yes/No parameter's: a boolean, or a 0 or 1.
fn yes_no(value: &crate::graph_value::Fv) -> Option<bool> {
    match value {
        crate::graph_value::Fv::Bool(flag) => Some(*flag),
        other => match other.as_i64() {
            Some(0) => Some(false),
            Some(1) => Some(true),
            _ => None,
        },
    }
}

/// The field a parameter's saved `value` gives a property of IFC4 type
/// `kind`, as [`attach_named_parameters`] reads it from the partition data.
fn named_field(
    kind: crate::ifc::standard_property_sets::StandardPropertyKind,
    value: &crate::graph_value::Fv,
) -> Option<InstanceField> {
    use crate::ifc::standard_property_sets::StandardPropertyKind as Kind;
    match kind {
        Kind::Boolean => yes_no(value).map(InstanceField::Bool),
        Kind::Count | Kind::Integer => {
            let count = value.as_i64().filter(|n| i32::try_from(*n).is_ok())?;
            Some(InstanceField::Integer {
                value: count,
                signed: false,
                size: 4,
            })
        }
        Kind::Identifier | Kind::Label | Kind::Text => {
            let text = value.as_str().filter(|text| !text.is_empty())?;
            Some(InstanceField::String(text.to_string()))
        }
        Kind::Length | Kind::PositiveLength | Kind::ThermalTransmittance => {
            let number = value.as_f64()?;
            if kind == Kind::PositiveLength && number <= 0.0 {
                return None;
            }
            (number == 0.0 || number.is_normal()).then_some(InstanceField::Float {
                value: number,
                size: 8,
            })
        }
    }
}

/// Give each of `elements` the values of the parameters it holds that are
/// named `IsExternal` or `<property set>.IsExternal` (on the element and, for
/// the plain name, its type) and of those named `<property set>.<property>`,
/// or for the property alone, for a property of a standard set, as the
/// fields [`attach_is_external`] and [`attach_named_parameters`] give them
/// from the partition data on 2024 and later, here read from the saved
/// parameters on the releases in [`NATIVE_NAMED_PARAMETER_REVIT_VERSIONS`]
/// (RE-283). A qualified name is read before a bare one; a bare name
/// fills the property of each standard set that defines it.
///
/// On [`NAMED_EXPORT_PARAMETER_REVIT_VERSIONS`] the same pass gives each element the class and the
/// predefined type that its parameters set ([`NamedExportParameter`], RE-591).
pub(super) fn attach_native_named_parameters<'a>(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: impl IntoIterator<Item = &'a mut DecodedElement>,
) {
    use crate::ifc::standard_property_sets::{self as sps, StandardPropertyKind as Kind};
    use crate::native_element_parameters::{ParameterLevel, read_property_values};
    if !NATIVE_NAMED_PARAMETER_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let mut elements: Vec<&mut DecodedElement> = elements.into_iter().collect();
    let ids: BTreeSet<u64> = elements
        .iter()
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    if ids.is_empty() {
        return;
    }
    let by_name = NAMED_EXPORT_PARAMETER_REVIT_VERSIONS.contains(&revit_version);
    let read = if by_name {
        read_property_values(
            rf,
            &ids,
            |name| names_a_property(name) || NamedExportParameter::of(name).is_some(),
            |name| takes_type_value(name) || NamedExportParameter::of(name).is_some(),
        )
    } else {
        read_property_values(rf, &ids, names_a_property, takes_type_value)
    };
    let Ok(saved) = read else {
        return;
    };
    if by_name {
        // Only now is it known which elements set a type of their own.
        attach_default_type_release(
            revit_version,
            elements.iter_mut().map(|element| &mut **element),
        );
    }
    let is_external_suffix = format!(".{IS_EXTERNAL_PARAMETER_NAME}");
    for element in elements.iter_mut() {
        let Some(parameters) = element.id.and_then(|id| saved.elements.get(&u64::from(id))) else {
            continue;
        };
        let mut qualified: Vec<(String, Kind, &crate::graph_value::Fv)> = Vec::new();
        let mut bare: Vec<(String, Kind, &crate::graph_value::Fv)> = Vec::new();
        let mut flags: Vec<(String, bool)> = Vec::new();
        if by_name {
            attach_named_export_parameters(element, revit_version, parameters);
        }
        for parameter in parameters {
            let Some(name) = parameter.name.as_deref() else {
                continue;
            };
            if name == IS_EXTERNAL_PARAMETER_NAME || name.ends_with(&is_external_suffix) {
                let Some(flag) = yes_no(&parameter.value) else {
                    continue;
                };
                match parameter.level {
                    ParameterLevel::Instance => {
                        flags.push((format!("{NAMED_PARAMETER_FIELD_PREFIX}{name}"), flag));
                    }
                    ParameterLevel::Type if name == IS_EXTERNAL_PARAMETER_NAME => {
                        flags.push((format!("{TYPE_NAMED_PARAMETER_FIELD_PREFIX}{name}"), flag));
                    }
                    ParameterLevel::Type => {}
                }
                continue;
            }
            if parameter.level != ParameterLevel::Instance {
                continue;
            }
            if let Some((set, property)) = name.split_once('.') {
                if let Some(kind) = sps::property_kind(set, property) {
                    qualified.push((name.to_string(), kind, &parameter.value));
                }
                continue;
            }
            for set in sps::STANDARD_PROPERTY_SETS {
                if let Some(kind) = set.property_kind(name) {
                    bare.push((format!("{}.{name}", set.name), kind, &parameter.value));
                }
            }
        }
        for (field_name, flag) in flags {
            if !element.fields.iter().any(|(held, _)| *held == field_name) {
                element.fields.push((field_name, InstanceField::Bool(flag)));
            }
        }
        for (name, kind, value) in qualified.into_iter().chain(bare) {
            if REVIT_OMITTED_PARAMETERS.contains(&name.as_str()) {
                continue;
            }
            let field_name = format!("{NAMED_PARAMETER_FIELD_PREFIX}{name}");
            if element.fields.iter().any(|(held, _)| *held == field_name) {
                continue;
            }
            if let Some(field) = named_field(kind, value) {
                element.fields.push((field_name, field));
            }
        }
    }
}

/// A parameter that sets what an element exports as before Revit 2023 (RE-591). That release has
/// built-in ones for it (RE-45). Until then they're shared parameters that the user adds, and
/// revit-ifc's `ExporterUtil` (CLEANROOM.md source 5) finds them by their names, whatever the case
/// and the spaces, on the element first and then on its type, where the name may end in `[Type]`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NamedExportParameter {
    /// `IfcExportAs`: the class, and after a dot the predefined type.
    Class,
    /// `IfcExportType`: the predefined type.
    Type,
    /// `IfcType`: what `IfcExportType` was called before.
    OldType,
}

impl NamedExportParameter {
    fn of(name: &str) -> Option<Self> {
        let name = name.replace(' ', "").to_ascii_lowercase();
        match name.strip_suffix("[type]").unwrap_or(&name) {
            "ifcexportas" => Some(Self::Class),
            "ifcexporttype" => Some(Self::Type),
            "ifctype" => Some(Self::OldType),
            _ => None,
        }
    }
}

/// Give `element` the class and the predefined type that its or its type's
/// [`NamedExportParameter`]s among `parameters` set.
///
/// `IfcExportType` counts by itself, as in Revit 2020's export of a contributor's two files (#1695).
/// The exporters 20.3.3 to 22.7 put the category's default in its place, by their source, which the
/// ones for Revit 2023 and later no longer do.
fn attach_named_export_parameters(
    element: &mut DecodedElement,
    revit_version: u32,
    parameters: &[crate::native_element_parameters::ElementParameter],
) {
    use crate::native_element_parameters::ParameterLevel;
    let text_at = |wanted: NamedExportParameter, level: ParameterLevel| {
        parameters
            .iter()
            .filter(|parameter| parameter.level == level)
            .filter(|parameter| {
                let name = parameter.name.as_deref();
                name.and_then(NamedExportParameter::of) == Some(wanted)
            })
            .find_map(|parameter| parameter.value.as_str().filter(|text| !text.is_empty()))
    };
    let text = |wanted| {
        text_at(wanted, ParameterLevel::Instance).or_else(|| text_at(wanted, ParameterLevel::Type))
    };
    let class_at = |level| {
        let text = text_at(NamedExportParameter::Class, level)?;
        Some(text.split('.').next()?.trim().to_string())
    };
    let own = crate::partition_ifc_export_overrides::ExportParameters {
        export_as: class_at(ParameterLevel::Instance),
        ..Default::default()
    };
    let of_type = crate::partition_ifc_export_overrides::ExportParameters {
        type_export_as: class_at(ParameterLevel::Type),
        ..Default::default()
    };
    let after_the_dot = || Some(text(NamedExportParameter::Class)?.split('.').nth(1)?.trim());
    let predefined = text(NamedExportParameter::Type)
        .or_else(|| text(NamedExportParameter::OldType))
        .or_else(after_the_dot);
    push_export_override(
        element,
        revit_version,
        own.effective_export_as(Some(&of_type)),
        predefined.map(str::to_string),
    );
}

/// Whether a parameter named `name` is one whose type's value
/// [`attach_native_named_parameters`] takes: only the plain `IsExternal` is
/// read at the type level.
fn takes_type_value(name: &str) -> bool {
    name == IS_EXTERNAL_PARAMETER_NAME
}

/// Whether a parameter named `name` is one [`attach_native_named_parameters`]
/// reads: `IsExternal`, `<set>.IsExternal`, `<set>.<property>` of a standard
/// set, or a property some standard set defines.
fn names_a_property(name: &str) -> bool {
    use crate::ifc::standard_property_sets as sps;
    if name == IS_EXTERNAL_PARAMETER_NAME
        || name.ends_with(&format!(".{IS_EXTERNAL_PARAMETER_NAME}"))
    {
        return true;
    }
    match name.split_once('.') {
        Some((set, property)) => sps::property_kind(set, property).is_some(),
        None => sps::STANDARD_PROPERTY_SETS
            .iter()
            .any(|set| set.property_kind(name).is_some()),
    }
}

/// Give each of `elements` of a class revit-ifc calls load bearing by its
/// category alone ([`LOAD_BEARING_CLASSES`]) [`LOAD_BEARING_FIELD`] (RE-285).
pub(super) fn attach_load_bearing<'a>(elements: impl IntoIterator<Item = &'a mut DecodedElement>) {
    for element in elements {
        if LOAD_BEARING_CLASSES.contains(&element.class.as_str()) {
            element
                .fields
                .push((LOAD_BEARING_FIELD.into(), InstanceField::Bool(true)));
        }
    }
}

/// Give each of `elements` that holds the Structural check box
/// (`FLOOR_PARAM_IS_STRUCTURAL`,
/// [`crate::partition_room_parameters::FLOOR_STRUCTURAL_PARAMETER`]) the
/// `LoadBearing` revit-ifc's `LoadBearingCalculator` (CLEANROOM.md source 5)
/// takes from it, on Revit 2024 and later (RE-429). Unchecked is false for any
/// element; checked is true for a floor alone, one of the Structural
/// Foundations category included (RE-582), the one class Revit's exports
/// of the BIM4LCA housing and the held-out models hold checked boxes on (the
/// housing's stairs hold only unchecked ones), so a checked stair gets none.
/// An element that already has a [`LOAD_BEARING_FIELD`] keeps it, and a
/// parameter named for the property replaces it in the export as it does every
/// value ([`attach_named_parameters`]).
pub(super) fn attach_structural_load_bearing<'a>(
    rf: &mut RevitFile,
    revit_version: u32,
    elements: impl IntoIterator<Item = &'a mut DecodedElement>,
) {
    use crate::partition_room_parameters as prp;
    let mut elements: Vec<&mut DecodedElement> = elements
        .into_iter()
        .filter(|element| {
            !element
                .fields
                .iter()
                .any(|(name, _)| name == LOAD_BEARING_FIELD)
        })
        .collect();
    let ids: BTreeSet<u32> = elements.iter().filter_map(|element| element.id).collect();
    let boxes =
        prp::scan_integer_parameter(rf, revit_version, &ids, prp::FLOOR_STRUCTURAL_PARAMETER);
    for element in elements.iter_mut() {
        let Some(&checked) = element.id.and_then(|id| boxes.get(&id)) else {
            continue;
        };
        let bearing = match checked {
            0 => false,
            1 if element.class == "Floor" || is_foundation_slab(element) => true,
            _ => continue,
        };
        element
            .fields
            .push((LOAD_BEARING_FIELD.into(), InstanceField::Bool(bearing)));
    }
}

/// Whether `element` is a floor of the Structural Foundations category, as its record's class
/// says.
fn is_foundation_slab(element: &DecodedElement) -> bool {
    element.class == "StructuralFoundation"
        && element.fields.iter().any(|(name, value)| {
            name == REVIT_CLASS_FIELD
                && matches!(value, InstanceField::String(class) if class == "Floor")
        })
}

/// Give each door and floor of `groups` with no [`TYPE_FUNCTION_FIELD`] its type's Function from
/// the type's own native record, and each such floor, one of the Structural Foundations category
/// included, the `LoadBearing` its Structural box gives ([`attach_structural_load_bearing`]) from
/// its own ([`crate::native_hosts::type_functions`], RE-582), on Revit 2015 to 2023. A wall's come
/// with its own record and its type's ([`attach_wall_type_functions`], [`attach_wall_load_bearing`]).
pub(super) fn attach_type_functions_32(rf: &mut RevitFile, groups: [&mut Vec<DecodedElement>; 3]) {
    let without = |element: &DecodedElement| {
        matches!(
            element.class.as_str(),
            "Door" | "Floor" | "StructuralFoundation"
        ) && !element
            .fields
            .iter()
            .any(|(name, _)| name == TYPE_FUNCTION_FIELD)
    };
    let ids: BTreeSet<u64> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter(|element| without(element))
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let Ok(read) = crate::native_hosts::type_functions(rf, &ids) else {
        return;
    };
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(id) = element.id.map(u64::from).filter(|_| without(element)) else {
            continue;
        };
        if let Some(&structural) = read.structural.get(&id) {
            element
                .fields
                .push((LOAD_BEARING_FIELD.into(), InstanceField::Bool(structural)));
        }
        let function = read.functions.get(&id);
        if let Some(value) = function.and_then(|&function| u32::try_from(function).ok()) {
            element.fields.push((
                TYPE_FUNCTION_FIELD.into(),
                InstanceField::Integer {
                    value: value.into(),
                    signed: false,
                    size: 4,
                },
            ));
        }
    }
}

/// Give each of `elements` the `IsExternal` revit-ifc calculates for it
/// ([`calculated_is_external`], [`IS_EXTERNAL_FIELD`]) on the releases that
/// read elements from their element records (RE-283, RE-582): as on 2024 to 2027
/// where the native records are read, from 2015 on. Before that only where a
/// parameter named for it says (RE-193), a wall's type Function says, or, for
/// the classes in [`IS_EXTERNAL_LAST_STEP_RECORD_CLASSES`], the calculation's
/// last step, not external.
pub(super) fn attach_record_is_external<'a>(
    revit_version: u32,
    elements: impl IntoIterator<Item = &'a mut DecodedElement>,
) {
    let native = crate::native_document::NATIVE_RELEASES.contains(&revit_version);
    let suffix = format!(".{IS_EXTERNAL_PARAMETER_NAME}");
    for element in elements {
        let named = element.fields.iter().any(|(name, _)| {
            name.strip_prefix(NAMED_PARAMETER_FIELD_PREFIX)
                .or_else(|| name.strip_prefix(TYPE_NAMED_PARAMETER_FIELD_PREFIX))
                .is_some_and(|rest| rest == IS_EXTERNAL_PARAMETER_NAME || rest.ends_with(&suffix))
        });
        let last_step =
            native || IS_EXTERNAL_LAST_STEP_RECORD_CLASSES.contains(&element.class.as_str());
        let wall = element.class == "Wall" || element.class == CURTAIN_WALL_CLASS;
        if !(named || last_step || wall) {
            continue;
        }
        if let Some(external) = calculated_is_external(element, last_step) {
            element
                .fields
                .push((IS_EXTERNAL_FIELD.into(), InstanceField::Bool(external)));
        }
    }
}

/// Give each of `elements` the value [`calculated_is_external`] finds for it
/// ([`IS_EXTERNAL_FIELD`]).
pub(super) fn attach_calculated_is_external<'a>(
    elements: impl IntoIterator<Item = &'a mut DecodedElement>,
    last_step: bool,
) {
    for element in elements {
        if let Some(external) = calculated_is_external(element, last_step) {
            element
                .fields
                .push((IS_EXTERNAL_FIELD.into(), InstanceField::Bool(external)));
        }
    }
}

/// Give each building element proxy whose `IsExternal` is only the last step of the calculation
/// ([`calculated_is_external`]) its host's, where that is external (RE-573).
///
/// revit-ifc's `CategoryUtil.IsElementExternal` (CLEANROOM.md source 5) asks a family instance's
/// host before it answers no, and that host's host after it. In Revit's exports by exporters 24.3.60
/// and 26.5 all 206 proxies placed on an external element are external, and all 159 on one that isn't
/// are not. They have nothing else to hold the rule to, so it's kept to what's written as a proxy.
///
/// And give each window its host's, whatever that is, where nothing on it or its type says
/// (RE-576): a window type has no Function, so its wall or roof decides, on all 109 windows of those
/// exports.
pub(super) fn attach_hosted_is_external(rf: &mut RevitFile, groups: [&mut Vec<DecodedElement>; 6]) {
    let external = |element: &DecodedElement| {
        element.fields.iter().find_map(|(name, value)| match value {
            InstanceField::Bool(flag) if name == IS_EXTERNAL_FIELD => Some(*flag),
            _ => None,
        })
    };
    let elements = || groups.iter().flat_map(|elements| elements.iter());
    let proxy = |element: &DecodedElement| {
        use crate::ifc::category_map::{lookup, lookup_export_override_for};
        element
            .fields
            .iter()
            .find_map(|(name, value)| match value {
                InstanceField::String(entity) if name == IFC_EXPORT_AS_FIELD => {
                    lookup_export_override_for(entity, &element.class)
                }
                _ => None,
            })
            .or_else(|| lookup(&element.class))
            .is_none_or(|mapping| mapping.ifc_type == "IFCBUILDINGELEMENTPROXY")
    };
    let last_step: BTreeSet<u64> = elements()
        .filter(|element| {
            proxy(element)
                && external(element) == Some(false)
                && calculated_is_external(element, false).is_none()
        })
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let windows: BTreeSet<u64> = elements()
        .filter(|element| element.class == "Window" && external(element).is_none())
        .filter_map(|element| element.id.map(u64::from))
        .collect();
    let values: BTreeMap<u64, bool> = elements()
        .filter_map(|element| Some((u64::from(element.id?), external(element)?)))
        .collect();
    let asked: BTreeSet<u64> = last_step.union(&windows).copied().collect();
    if asked.is_empty() || values.is_empty() {
        return;
    }
    let known = |id: u64| values.contains_key(&id);
    let Ok(hosts) = crate::native_hosts::instance_hosts(rf, &asked, known) else {
        return;
    };
    let hosted = |instance: u64| -> Option<bool> {
        let mut at = instance;
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        while asked.contains(&at) && seen.insert(at) {
            at = *hosts.get(&at)?;
        }
        values.get(&at).copied()
    };
    let found: BTreeMap<u32, bool> = asked
        .iter()
        .filter_map(|&id| Some((u32::try_from(id).ok()?, hosted(id)?)))
        .filter(|(id, external)| *external || windows.contains(&u64::from(*id)))
        .collect();
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(&external) = element.id.and_then(|id| found.get(&id)) else {
            continue;
        };
        element.fields.retain(|(name, _)| name != IS_EXTERNAL_FIELD);
        element
            .fields
            .push((IS_EXTERNAL_FIELD.into(), InstanceField::Bool(external)));
    }
}

pub(super) fn attach_named_parameters(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 8],
) {
    use crate::ifc::standard_property_sets::{self as sps, StandardPropertyKind as Kind};
    use crate::partition_room_parameters::{self as prp, EntryKind, EntryValue};
    let definitions = prp::find_parameter_definitions(rf, revit_version);
    // Qualified names first: an element's bare-named value only fills a
    // property its qualified one leaves empty.
    let mut parameters: Vec<(String, i64, Kind)> = definitions
        .iter()
        .filter_map(|(name, id)| {
            let (set, property) = name.split_once('.')?;
            let kind = sps::property_kind(set, property)
                .filter(|_| property != IS_EXTERNAL_PARAMETER_NAME)?;
            Some((name.clone(), i64::from(*id), kind))
        })
        .collect();
    for (name, id) in &definitions {
        if name.contains('.') || name == IS_EXTERNAL_PARAMETER_NAME {
            continue;
        }
        for set in sps::STANDARD_PROPERTY_SETS {
            if let Some(kind) = set.property_kind(name) {
                parameters.push((format!("{}.{name}", set.name), i64::from(*id), kind));
            }
        }
    }
    parameters.retain(|(name, _, _)| !REVIT_OMITTED_PARAMETERS.contains(&name.as_str()));
    if parameters.is_empty() {
        return;
    }
    let entry_kind = |kind: Kind| match kind {
        Kind::Boolean | Kind::Count | Kind::Integer => EntryKind::Word,
        Kind::Identifier | Kind::Label | Kind::Text => EntryKind::Text,
        Kind::Length | Kind::PositiveLength | Kind::ThermalTransmittance => EntryKind::Real,
    };
    // A bare name several sets hold is one parameter: scan it once.
    let mut scanned = BTreeSet::new();
    let wanted: Vec<(i64, EntryKind)> = parameters
        .iter()
        .filter(|(_, id, _)| scanned.insert(*id))
        .map(|(_, id, kind)| (*id, entry_kind(*kind)))
        .collect();
    let owners: BTreeSet<u32> = groups
        .iter()
        .flat_map(|elements| elements.iter())
        .filter_map(|element| element.id)
        .collect();
    let found = prp::scan_parameter_entries(rf, revit_version, &owners, &wanted);
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        let Some(id) = element.id else {
            continue;
        };
        for (name, parameter, kind) in &parameters {
            let Some(value) = found.get(parameter).and_then(|values| values.get(&id)) else {
                continue;
            };
            let field_name = format!("{NAMED_PARAMETER_FIELD_PREFIX}{name}");
            if element.fields.iter().any(|(held, _)| *held == field_name) {
                continue;
            }
            let field = match (kind, value) {
                (Kind::Boolean, EntryValue::Word(word @ (0 | 1))) => {
                    InstanceField::Bool(*word == 1)
                }
                // How a negative integer is stored is not measured.
                (Kind::Count | Kind::Integer, EntryValue::Word(count))
                    if i32::try_from(*count).is_ok() =>
                {
                    InstanceField::Integer {
                        value: i64::from(*count),
                        signed: false,
                        size: 4,
                    }
                }
                (_, EntryValue::Text(text)) if !text.is_empty() => {
                    InstanceField::String(text.clone())
                }
                (Kind::PositiveLength, EntryValue::Real(length)) if *length <= 0.0 => continue,
                (_, EntryValue::Real(value)) if *value == 0.0 || value.is_normal() => {
                    InstanceField::Float {
                        value: *value,
                        size: 8,
                    }
                }
                _ => continue,
            };
            element.fields.push((field_name, field));
        }
    }
}

/// Give each element the one phase its record's reference list names
/// ([`crate::partition_phases::phase_created`]).
pub(super) fn attach_phases_created(rf: &mut RevitFile, groups: [&mut Vec<DecodedElement>; 6]) {
    let phases = crate::partition_phases::phase_names(rf).unwrap_or_default();
    if phases.is_empty() {
        return;
    }
    for element in groups.into_iter().flat_map(|group| group.iter_mut()) {
        let Some((references, _)) = record_references(rf, element) else {
            continue;
        };
        if let Some((_, name)) = crate::partition_phases::phase_created(&references, &phases) {
            element.fields.push((
                PHASE_CREATED_FIELD.into(),
                InstanceField::String(name.into()),
            ));
        }
    }
}

/// Give each element on Revit 2015 to 2023 the phase its own body names in
/// `m_createdPhaseId`, by that phase's `m_name` (RE-368): the fields the
/// export's phase filter reads (RE-184, RE-281). 2024's reference-list rule
/// ([`attach_phases_created`]) is not used, as its phase-name frame is
/// measured on 2024 only. An element whose field is unset, names no phase of
/// the project, or whose copies name different phases gets none.
pub(super) fn attach_phases_created_32(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 6],
) {
    if !PHASE_CREATED_32BIT_REVIT_VERSIONS.contains(&revit_version) {
        return;
    }
    let filter = rf.memoised_phase_filter();
    let mut created: BTreeMap<u32, Option<&str>> = BTreeMap::new();
    for (id, phase, _) in &filter.phased {
        let (Ok(id), Some(name)) = (
            u32::try_from(*id),
            filter
                .names
                .get(phase)
                .filter(|_| filter.order.contains(phase)),
        ) else {
            continue;
        };
        let slot = created.entry(id).or_insert(Some(name.as_str()));
        if *slot != Some(name.as_str()) {
            *slot = None;
        }
    }
    for element in groups.into_iter().flat_map(|group| group.iter_mut()) {
        if let Some(name) = element
            .id
            .and_then(|id| created.get(&id).copied().flatten())
        {
            element.fields.push((
                PHASE_CREATED_FIELD.into(),
                InstanceField::String((*name).into()),
            ));
        }
    }
}

/// Give each element of `groups` its value of the shared parameter `Serial
/// Number`: the text entry with the parameter's ElementId in the element's
/// own data object (RE-156). A file with no such parameter changes nothing.
pub(super) fn attach_serial_numbers(
    rf: &mut RevitFile,
    revit_version: u32,
    groups: [&mut Vec<DecodedElement>; 6],
) {
    use crate::partition_room_parameters as prp;
    let definitions = prp::find_parameter_definitions(rf, revit_version);
    let Some(&parameter) = definitions.get(SERIAL_NUMBER_PARAMETER_NAME) else {
        return;
    };
    let ids: BTreeSet<u32> = groups
        .iter()
        .flat_map(|elements| elements.iter().filter_map(|element| element.id))
        .collect();
    let values = prp::scan_text_parameter(rf, revit_version, &ids, i64::from(parameter));
    for element in groups.into_iter().flat_map(|elements| elements.iter_mut()) {
        if let Some(value) = element.id.and_then(|id| values.get(&id)) {
            element.fields.push((
                SERIAL_NUMBER_FIELD.into(),
                InstanceField::String(value.clone()),
            ));
        }
    }
}
