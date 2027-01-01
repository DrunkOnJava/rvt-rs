//! Revit's own property sets, as its exporter writes them when "Export Revit
//! property sets" is ticked (#35, RE-210): an element's named saved
//! parameters (RE-207, `research::native_element_parameters`) in one set per
//! parameter group, named for the group, and its type's in sets of the same
//! kind on its type object.
//!
//! Read in revit-ifc's `Release_25.x.x` branch (CLEANROOM.md source 5; read
//! and cited, no code copied):
//!
//! - `ParameterUtil.CacheParametersForElement` takes an element's parameters
//!   by parameter id, groups them by their group type id and leaves out the
//!   IFC group (`GroupTypeId.Ifc`); within a group it keeps one parameter per
//!   name with its spaces removed (`NamingUtil.RemoveSpaces`), the first.
//! - `PropertyUtil.CreateInternalRevitPropertySets` makes the sets of an
//!   element from its own parameters and, separately, those of its type from
//!   the type's, on the type object; a type with no type object gets its sets
//!   on its elements, named with the suffix `(Type)`. Each set is named by
//!   `LabelUtils.GetLabelForGroup`.
//! - A Yes/No is written as a Boolean, an integer of another spec as an
//!   integer (one with no spec, an enumeration, by its display text), a
//!   non-empty text as text, a real by its spec
//!   (`CreateRealPropertyByType`: a length, pipe or duct size as a length
//!   measure, an area, a volume, an angle as a plane angle, a number as a
//!   real, an air flow as a volumetric flow rate, an HVAC or piping
//!   pressure as a pressure, an apparent or electrical power as a power, an
//!   electrical potential as a voltage, a current as a current; each in SI
//!   units), and an ElementId by the display name of what it names: a
//!   material's name, a family type's as `<family> : <type>` (the type's
//!   name alone where the family has the same name).
//!
//! Only named parameters are written: those the file's definitions name, and
//! the built-in parameters RE-515 named from Revit's own export
//! (`builtin_parameter_names`), each in the set its measured group
//! gives, of its measured kind, and only on an element of an IFC class it was
//! measured on (a category can hide a parameter, and Revit writes only those
//! an element shows). Other built-ins have no name and are left out. An
//! enumeration and a real of a spec not listed above are left out and counted.
//!
//! A wall's `Length` isn't a saved parameter: Revit shows how long the wall's location line is, and
//! that's what stands in the wall's `Dimensions` here, a curtain wall's too (RE-621).
//!
//! The group labels are Revit's English labels for the group type ids the
//! measured models use; a group not in [`GROUP_LABELS`] is left out.

use super::IfcModel;
use super::entities::{IfcEntity, Property, PropertySet, PropertyValue};
use crate::RevitFile;
use crate::builtin_parameter_names::Kind;
use crate::research::native_element_parameters::{ElementParameter, ParameterKind, ParameterLevel};
use anyhow::Result;
use std::collections::{BTreeMap, BTreeSet};

/// The label of each parameter group, by its group type id without the
/// `autodesk.parameter.group:` prefix and version. A parameter with no group
/// is in `Other`. The IFC group (`ifc`) is not here: Revit writes no set of
/// it.
pub const GROUP_LABELS: &[(&str, &str)] = &[
    ("", "Other"),
    ("adskModelProperties", "Model Properties"),
    ("analysisResults", "Analysis Results"),
    ("constraints", "Constraints"),
    ("construction", "Construction"),
    ("data", "Data"),
    ("dimensions", "Dimensions"),
    ("electrical", "Electrical"),
    ("electricalEngineering", "Electrical Engineering"),
    ("electricalCircuiting", "Electrical - Circuiting"),
    ("electricalLighting", "Electrical - Lighting"),
    ("electricalLoads", "Electrical - Loads"),
    ("fireProtection", "Fire Protection"),
    ("general", "General"),
    ("graphics", "Graphics"),
    ("identityData", "Identity Data"),
    ("lightPhotometrics", "Photometrics"),
    ("materials", "Materials and Finishes"),
    ("mechanical", "Mechanical"),
    ("mechanicalAirflow", "Mechanical - Flow"),
    ("plumbing", "Plumbing"),
    ("structural", "Structural"),
    ("text", "Text"),
    ("visibility", "Visibility"),
];

/// The specs of reals Revit writes as a length measure, of those the measured
/// models use: length, pipe size and duct size.
const LENGTH_SPECS: &[&str] = &[
    "autodesk.spec.aec:length-",
    "autodesk.spec.aec.piping:pipeSize-",
    "autodesk.spec.aec.hvac:ductSize-",
];

/// The specs of reals Revit writes as a pressure, of those the measured
/// models use: HVAC and piping pressure.
const PRESSURE_SPECS: &[&str] = &[
    "autodesk.spec.aec.hvac:pressure-",
    "autodesk.spec.aec.piping:pressure-",
];

/// The specs of reals Revit writes as a power, of those the measured models
/// use: apparent power and electrical power.
const POWER_SPECS: &[&str] = &[
    "autodesk.spec.aec.electrical:apparentPower-",
    "autodesk.spec.aec.electrical:power-",
];

const METRES_PER_FOOT: f64 = 0.3048;
const SQUARE_METRES_PER_SQUARE_FOOT: f64 = METRES_PER_FOOT * METRES_PER_FOOT;
const CUBIC_METRES_PER_CUBIC_FOOT: f64 = SQUARE_METRES_PER_SQUARE_FOOT * METRES_PER_FOOT;

/// The suffix of a type's set written on its elements, where the type has no
/// type object (revit-ifc `Properties.Resources.PropertySetTypeSuffix`; not
/// translated: a German Revit 2022 export writes `ID-Daten(Type)`).
pub const TYPE_SUFFIX: &str = "(Type)";

/// What [`attach`] wrote.
#[derive(Debug, Default)]
pub struct Report {
    /// Elements given at least one property.
    pub elements: usize,
    /// Type objects' types given at least one property.
    pub types: usize,
    /// Elements given their type's sets, named with [`TYPE_SUFFIX`], their
    /// type having no type object.
    pub untyped_elements: usize,
    /// Properties written, on elements and types.
    pub properties: usize,
    /// Named parameters left out: no value Revit would write, or a kind
    /// not written yet (see the module doc).
    pub left_out: usize,
}

/// The label of `group_type_id`'s set, `None` for a group not known.
pub fn group_label(group_type_id: Option<&str>) -> Option<&'static str> {
    let key = group_type_id
        .map(|id| {
            let id = id.strip_prefix("autodesk.parameter.group:").unwrap_or(id);
            id.rsplit_once('-').map_or(id, |(name, _)| name)
        })
        .unwrap_or("");
    GROUP_LABELS
        .iter()
        .find(|(id, _)| *id == key)
        .map(|(_, label)| *label)
}

/// `parameter` as the property Revit's exporter writes for it, `None` where
/// it writes none or the kind is not written yet. Public with
/// `unstable-research`, whose `ElementParameter` it takes.
#[cfg(feature = "unstable-research")]
pub fn property(parameter: &ElementParameter) -> Option<Property> {
    revit_property(parameter)
}

/// A named built-in parameter's measured name (RE-515).
fn built_in(parameter: &ElementParameter) -> Option<crate::builtin_parameter_names::BuiltInName> {
    (parameter.kind == ParameterKind::BuiltIn)
        .then(|| crate::builtin_parameter_names::lookup(parameter.parameter_id))
        .flatten()
}

/// The spec a named built-in's measured kind stands for, as far as this
/// writer reads a spec: its prefix.
fn built_in_spec(kind: Kind) -> &'static str {
    match kind {
        Kind::Length => "autodesk.spec.aec:length-",
        Kind::Area => "autodesk.spec.aec:area-",
        Kind::Volume => "autodesk.spec.aec:volume-",
        Kind::Angle => "autodesk.spec.aec:angle-",
        Kind::Number => "autodesk.spec.aec:number-",
        Kind::Integer => "autodesk.spec:spec.int64-",
        Kind::Boolean | Kind::Text | Kind::Element => "",
    }
}

fn revit_property(parameter: &ElementParameter) -> Option<Property> {
    let name = parameter.name.clone()?;
    let spec = match (parameter.spec_type_id.as_deref(), built_in(parameter)) {
        (Some(spec), _) => spec,
        (None, Some(built_in)) => built_in_spec(built_in.kind),
        (None, None) => "",
    };
    let spec_kind = |prefix: &str| spec.starts_with(prefix);
    let value = match parameter.storage_type.as_str() {
        "String" => match parameter.value.as_str() {
            Some(text) if !text.is_empty() => PropertyValue::Text(text.to_string()),
            _ => return None,
        },
        "Integer" => match &parameter.value {
            crate::graph_value::Fv::Bool(b) => PropertyValue::Boolean(*b),
            // No spec: an enumeration, written by its display text.
            _ if spec.is_empty() => return None,
            value => PropertyValue::Integer(value.as_i64()?),
        },
        "Double" => {
            let v = parameter.value.as_f64()?;
            if LENGTH_SPECS.iter().any(|prefix| spec_kind(prefix)) {
                PropertyValue::LengthFeet(v)
            } else if spec_kind("autodesk.spec.aec:area-") {
                PropertyValue::AreaSquareFeet(v)
            } else if spec_kind("autodesk.spec.aec:volume-") {
                PropertyValue::VolumeCubicFeet(v)
            } else if spec_kind("autodesk.spec.aec:angle-") {
                PropertyValue::AngleRadians(v)
            } else if spec_kind("autodesk.spec.aec:number-") {
                PropertyValue::Real(v)
            } else if spec_kind("autodesk.spec.aec.hvac:airFlow-") {
                // Revit's internal units: ft³/s, kg/(ft·s²), kg·ft²/s³ and
                // kg·ft²/(s³·A).
                PropertyValue::VolumetricFlowRate(v * CUBIC_METRES_PER_CUBIC_FOOT)
            } else if PRESSURE_SPECS.iter().any(|prefix| spec_kind(prefix)) {
                PropertyValue::Pressure(v / METRES_PER_FOOT)
            } else if POWER_SPECS.iter().any(|prefix| spec_kind(prefix)) {
                PropertyValue::Power(v * SQUARE_METRES_PER_SQUARE_FOOT)
            } else if spec_kind("autodesk.spec.aec.electrical:potential-") {
                PropertyValue::ElectricVoltage(v * SQUARE_METRES_PER_SQUARE_FOOT)
            } else if spec_kind("autodesk.spec.aec.electrical:current-") {
                // Revit's internal unit of current is the ampere.
                PropertyValue::ElectricCurrent(v)
            } else {
                return None;
            }
        }
        // A material's display name is its name, a family type's
        // `<family> : <type>`, or the type's name alone where the family has
        // the same name (as measured on Snowdon Towers Architectural; Revit
        // writes `Parameter.AsValueString`).
        "ElementId" => {
            let name = match parameter.target_name.clone() {
                Some(name) => name,
                // Revit displays an unset reference, such as a phase
                // demolished parameter saved as -1, as "None".
                None if parameter.value.as_i64() == Some(-1) => "None".to_string(),
                None => return None,
            };
            PropertyValue::Label(match &parameter.target_family {
                Some(family) if *family != name => format!("{family} : {name}"),
                _ => name,
            })
        }
        _ => return None,
    };
    Some(Property { name, value })
}

/// [`grouped`]'s sets, and of their properties those written under a
/// built-in name matched on the Snowdon models alone (RE-515's `local_only`),
/// by (set, name).
type Grouped = (
    BTreeMap<&'static str, Vec<Property>>,
    BTreeSet<(&'static str, String)>,
);

/// How many of `properties`, written in set `label`, are local-only names.
fn local_only_count(
    local_only: &BTreeSet<(&'static str, String)>,
    label: &'static str,
    properties: &[Property],
) -> usize {
    properties
        .iter()
        .filter(|property| local_only.contains(&(label, property.name.clone())))
        .count()
}

/// `parameters` grouped into Revit's sets. In each group one parameter is
/// kept per name with its spaces removed, the one of the lowest parameter id,
/// whether or not it is written. Returns the sets, which of their properties
/// are local-only built-ins, and how many parameters were left out.
fn grouped<'a>(parameters: impl Iterator<Item = &'a ElementParameter>) -> (Grouped, usize) {
    let mut parameters: Vec<&ElementParameter> = parameters.collect();
    parameters.sort_by_key(|p| p.parameter_id);
    let mut kept: BTreeSet<(&'static str, String)> = BTreeSet::new();
    let mut sets: BTreeMap<&'static str, Vec<Property>> = BTreeMap::new();
    let mut local_only = BTreeSet::new();
    let mut left_out = 0;
    for parameter in parameters {
        let label = match built_in(parameter) {
            Some(built_in) => Some(built_in.group),
            None => group_label(parameter.group_type_id.as_deref()),
        };
        let Some(label) = label else {
            left_out += 1;
            continue;
        };
        let name = parameter.name.as_deref().unwrap_or("").replace(' ', "");
        if !kept.insert((label, name)) {
            left_out += 1;
            continue;
        }
        match revit_property(parameter) {
            Some(property) => {
                if built_in(parameter).is_some_and(|built_in| built_in.local_only) {
                    local_only.insert((label, property.name.clone()));
                }
                sets.entry(label).or_default().push(property);
            }
            None => left_out += 1,
        }
    }
    ((sets, local_only), left_out)
}

/// Give `model`'s building elements and their type objects Revit's own
/// property sets from the parameters `file` saves; an element whose type has
/// no type object takes its type's sets itself, named with [`TYPE_SUFFIX`]. A
/// set of the same name already written (`Other`, `Identity Data`,
/// `Phasing`) takes the properties it does not hold.
pub fn attach(file: &mut RevitFile, model: &mut IfcModel) -> Result<Report> {
    attach_counting_local_only(file, model).map(|(report, _, _)| report)
}

/// [`attach`], and how many of the properties written are built-ins whose
/// name was matched on the Snowdon models alone (RE-515's `local_only`),
/// which CI does not fetch: the export's diagnostics count them
/// (`revit_property_sets_local_only_values`), together with the derived MEP
/// system property counts ([`SystemPropertySetDiagnostics`]).
pub(crate) fn attach_counting_local_only(
    file: &mut RevitFile,
    model: &mut IfcModel,
) -> Result<(Report, usize, SystemPropertySetDiagnostics)> {
    let mut local_only_values = 0;
    let mut by_id: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if let Ok(id) = tag.parse::<u64>() {
            by_id.entry(id).or_default().push(index);
        }
    }
    let mut report = Report::default();
    let ids: BTreeSet<u64> = by_id.keys().copied().collect();
    let saved = crate::research::native_element_parameters::read(file, &ids)?;
    // A connector or native-system read failure only loses the derived
    // system properties: the native Revit parameter sets are still attached.
    let (derived, mut system_stats) = match system_properties(file, model) {
        Ok(system) => system,
        Err(error) => (
            SystemProperties::default(),
            SystemPropertySetDiagnostics {
                error: Some(format!("{error:#}")),
                ..SystemPropertySetDiagnostics::default()
            },
        ),
    };
    // Where each element's sets already are, by (element, set name).
    let mut held: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for (position, entity) in model.entities.iter().enumerate() {
        if let IfcEntity::ElementPropertySet { element, set } = entity {
            held.entry((*element, set.name.clone())).or_insert(position);
        }
    }
    let mut wall_lengths = super::wall_axes::line_lengths(model);
    wall_lengths.extend(curtain_wall_lengths(model));
    report.elements += wall_lengths.len();
    report.properties += wall_lengths.len();
    for (&index, &length) in &wall_lengths {
        let length = Property {
            name: "Length".to_string(),
            value: PropertyValue::LengthFeet(length),
        };
        merge_element_set(
            &mut model.entities,
            &mut held,
            index,
            "Dimensions",
            &[length],
        );
    }
    let mut typed: BTreeSet<u32> = BTreeSet::new();
    let empty = Vec::new();
    for (id, indices) in &by_id {
        // An element with no saved native parameters still takes the MEP
        // system properties derived from its connectors' systems.
        let parameters = saved.elements.get(id).unwrap_or(&empty);
        // A built-in is written only on the IFC classes Revit's export showed
        // it on (RE-515): a category can hide it.
        let ifc_type = indices
            .first()
            .and_then(|&index| match &model.entities[index] {
                IfcEntity::BuildingElement { ifc_type, .. } => Some(ifc_type.clone()),
                _ => None,
            });
        let shown = |p: &&ElementParameter| {
            built_in(p).is_none_or(|built_in| {
                ifc_type
                    .as_deref()
                    // The model's types are the STEP names, in capitals.
                    .is_some_and(|class| {
                        built_in
                            .ifc_classes
                            .iter()
                            .any(|shown| shown.eq_ignore_ascii_case(class))
                    })
            })
        };
        let named = parameters.iter().filter(|p| p.name.is_some()).filter(shown);
        let ((mut instance, instance_local), left_out) = grouped(
            named
                .clone()
                .filter(|p| p.level == ParameterLevel::Instance),
        );
        // Project-defined additions: `Mark` and `Phase Demolished` are
        // decoded on more element classes than Revit's measured reference
        // export shows them on. Emit the saved values we actually have in
        // the project-defined `RvtElementParameters` set (not the standard
        // group set), never on a class already covered by the measured
        // whitelist, and never guessing a missing value.
        let project_params: Vec<Property> = parameters
            .iter()
            .filter(|p| p.level == ParameterLevel::Instance)
            .filter(|p| {
                built_in(p)
                    .is_some_and(|built_in| matches!(built_in.name, "Mark" | "Phase Demolished"))
            })
            .filter(|p| !shown(p))
            .filter_map(revit_property)
            .collect();
        if !project_params.is_empty() {
            let set = instance.entry("RvtElementParameters").or_default();
            for property in project_params {
                if !set.iter().any(|p| p.name == property.name) {
                    set.push(property);
                }
            }
        }
        let mut derived_added = 0;
        if let Some(sets) = derived.by_element.get(id) {
            for (label, properties) in sets {
                if properties.is_empty() {
                    continue;
                }
                let set = instance.entry(*label).or_default();
                for property in properties {
                    if !set.iter().any(|p| p.name == property.name) {
                        set.push(property.clone());
                        derived_added += 1;
                        *system_stats
                            .properties_by_set
                            .entry((*label).to_string())
                            .or_default() += 1;
                    }
                }
            }
        }
        if derived_added > 0 && !saved.elements.contains_key(id) {
            system_stats.derived_only_elements += 1;
        }
        report.left_out += left_out;
        if !instance.is_empty() && !indices.iter().any(|i| wall_lengths.contains_key(i)) {
            report.elements += 1;
        }
        for &index in indices {
            for (label, properties) in &instance {
                report.properties += properties.len();
                local_only_values += local_only_count(&instance_local, label, properties);
                merge_element_set(&mut model.entities, &mut held, index, label, properties);
            }
        }
        // The type's parameters go on its type object, once per type, or,
        // with no type object, on the element.
        let Some(type_id) = u32::try_from(*id)
            .ok()
            .and_then(|id| model.element_type_ids.get(&id).copied())
        else {
            let ((types, types_local), left_out) =
                grouped(named.filter(|p| p.level == ParameterLevel::Type));
            report.left_out += left_out;
            if types.is_empty() {
                continue;
            }
            report.untyped_elements += 1;
            for &index in indices {
                for (label, properties) in &types {
                    report.properties += properties.len();
                    local_only_values += local_only_count(&types_local, label, properties);
                    let label = format!("{label}{TYPE_SUFFIX}");
                    merge_element_set(&mut model.entities, &mut held, index, &label, properties);
                }
            }
            continue;
        };
        if !typed.insert(type_id) {
            continue;
        }
        let ((types, types_local), left_out) = grouped(named.filter(|p| {
            p.level == ParameterLevel::Type && p.source_element_id == i64::from(type_id)
        }));
        report.left_out += left_out;
        if types.is_empty() {
            continue;
        }
        report.types += 1;
        let sets = model.type_property_sets.entry(type_id).or_default();
        for (label, properties) in types {
            report.properties += properties.len();
            local_only_values += local_only_count(&types_local, label, &properties);
            sets.push(PropertySet {
                name: label.to_string(),
                properties,
            });
        }
    }
    Ok((report, local_only_values, system_stats))
}

/// How long the location line of each curtain wall is, feet, by the wall's index: its base quantity
/// `Length` is that.
fn curtain_wall_lengths(model: &IfcModel) -> impl Iterator<Item = (usize, f64)> + '_ {
    model.entities.iter().filter_map(|entity| {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            return None;
        };
        let length = |property: &Property| match property.value {
            PropertyValue::PositiveLengthFeet(feet) if property.name == "Length" => Some(feet),
            _ => None,
        };
        let of_curtain_wall = set.name == "Qto_CurtainWallQuantities";
        let length = set.properties.iter().find_map(length);
        length
            .filter(|_| of_curtain_wall)
            .map(|feet| (*element, feet))
    })
}

/// Add `properties` to the set `label` of the element at `index`, after
/// what that set already holds; a set of its own where it has none.
/// Revit's English label for a system type's `m_basicSystemType`, the
/// classification RE-538 measured on the systems of `rme_basic`,
/// `rme_advanced` and Snowdon Towers. A class none of those files has (for
/// example `Other Air`, `Vent`, `Dry Fire Protection`, `Pre-Action Fire
/// Protection` or `Other Fire Protection`) has no measured label and returns
/// `None`: the `System Classification` property is left out and the
/// classification number is counted in
/// [`SystemPropertySetDiagnostics::classifications_unknown`], even where the
/// property set itself is known from the group description.
fn system_classification_label(classification: i64) -> Option<&'static str> {
    match classification {
        1 => Some("Supply Air"),
        2 => Some("Return Air"),
        3 => Some("Exhaust Air"),
        7 => Some("Hydronic Supply"),
        8 => Some("Hydronic Return"),
        16 => Some("Sanitary"),
        19 => Some("Domestic Hot Water"),
        20 => Some("Domestic Cold Water"),
        23 => Some("Wet Fire Protection"),
        _ => None,
    }
}

/// The property set a member of a system described by `domain` takes its
/// Revit system properties in.
///
/// The set names follow Revit's English parameter group labels
/// (`LabelUtils.GetLabelForGroup`, the convention of [`GROUP_LABELS`] and
/// RE-210/RE-515). The native record family alone does not choose the set:
/// `RbsPipingSystem` carries plumbing, mechanical (hydronic) and fire
/// protection systems, and [`crate::native_connectors::MepSystemDomain`] is
/// resolved from the type's classification (RE-538, RE-530, and the MEP
/// `probe_system_type_fields` names):
///
/// - `Mechanical`: duct systems (`RbsHvacSystem`, classifications 1-3) and
///   hydronic supply/return pipe systems (classifications 7, 8);
/// - `Plumbing`: sanitary (16), vent (17), domestic hot water (19) and
///   domestic cold water (20) pipe systems;
/// - `Fire Protection`: wet (23), dry (24), pre-action (25) and other (26)
///   fire protection pipe systems (`GROUP_LABELS`'s `fireProtection` label);
/// - `Electrical - Circuiting`: electrical circuits (`RbsElectricalSystem`).
///
/// A pipe system whose domain is `Unmapped` (classification 22 "Other",
/// missing, or unobserved) takes no derived property set at all. None of
/// these is claimed to be an IFC standard property set; they are Revit's own
/// property-set names as the rest of this module writes them. A circuit's
/// only saved value is its number (`m_number`), written as `System Name` in
/// `Electrical - Circuiting`; an electrical circuit never writes to
/// `Mechanical` or `Plumbing`.
///
/// Each member element receives derived system properties in every mapped
/// non-electrical domain it belongs to, one set per domain; a value is taken
/// from the lowest native system id in that domain that supplies it. An
/// `Electrical - Circuiting` set is written only when the member belongs to
/// no mapped non-electrical domain. A product that is both
/// mechanical/plumbing/fire equipment and on an electrical circuit therefore
/// keeps all of its non-electrical sets and does not also get an
/// `Electrical - Circuiting` set from the circuit.
fn system_property_set(domain: crate::native_connectors::MepSystemDomain) -> Option<&'static str> {
    use crate::native_connectors::MepSystemDomain;
    match domain {
        MepSystemDomain::Mechanical => Some("Mechanical"),
        MepSystemDomain::Plumbing => Some("Plumbing"),
        MepSystemDomain::FireProtection => Some("Fire Protection"),
        MepSystemDomain::ElectricalCircuit => Some("Electrical - Circuiting"),
        MepSystemDomain::Unmapped => None,
    }
}

/// Diagnostics of the MEP system properties [`attach`] derives from the
/// native systems (RE-538). Written to `ExportDiagnostics` as
/// `revit_property_sets_systems` when Revit property sets are attached.
///
/// The `properties_by_set` and `derived_only_elements` counts are filled
/// while merging; the system and type counts describe the systems the
/// derivation read.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct SystemPropertySetDiagnostics {
    /// Properties added by the system derivation, by property set name.
    pub properties_by_set: BTreeMap<String, usize>,
    /// Elements that took system properties without a saved native
    /// parameter record (their derived properties are not dropped).
    pub derived_only_elements: usize,
    /// MEP systems read from the file.
    pub systems: usize,
    /// Flow systems mapped to each property set, by set name. Systems with
    /// no evidenced domain are counted in `systems_unmapped`, not here.
    pub systems_by_set: BTreeMap<String, usize>,
    /// Flow systems by the classification number their type record holds
    /// (`m_basicSystemType`); `"none"` counts flow systems whose type record
    /// has no classification. Circuits have no classification and are not
    /// counted here.
    pub systems_by_classification: BTreeMap<String, usize>,
    /// Flow systems whose domain has no evidenced property set
    /// (`MepSystemDomain::Unmapped`); their derived system properties are
    /// skipped.
    pub systems_unmapped: usize,
    /// Those unmapped flow systems, by classification (`"none"` where the
    /// type record has none).
    pub systems_unmapped_by_classification: BTreeMap<String, usize>,
    /// Distinct member products that belong to systems of more than one
    /// mapped property set (for example mechanical equipment on an electrical
    /// circuit, or equipment on both a plumbing and a fire protection
    /// system). All mapped non-electrical sets are written; an electrical
    /// set is suppressed when the product also belongs to a non-electrical
    /// domain and is counted in `suppressed_products_by_set`.
    #[serde(default)]
    pub products_with_multiple_domain_systems: usize,
    /// Distinct member products whose mapped set was suppressed because the
    /// product also belongs to a non-electrical domain, by the suppressed
    /// set name (`Electrical - Circuiting` under the current policy). This
    /// is a product-level upper bound on products that actually lose
    /// attributes: a product counts once per suppressed set even when every
    /// entry of the suppressed systems was empty or collided with an already
    /// written property of the same name.
    #[serde(default)]
    pub suppressed_products_by_set: BTreeMap<String, usize>,
    /// Distinct member products for which the derivation has at least one
    /// non-empty candidate property in each named set, counted before the
    /// merge with saved native parameters. A product whose candidate names
    /// all already exist in the destination set is still counted here; use
    /// `properties_by_set` for the properties actually added. A product can
    /// appear in several non-electrical sets, and never in both
    /// `Electrical - Circuiting` and a non-electrical set.
    pub products_by_set: BTreeMap<String, usize>,
    /// Distinct member products for which a system of a given classification
    /// contributed at least one property to the written set, by set and by
    /// the contributing systems' classification (`"none"` where the type
    /// record has none). A product counts once per contributing
    /// classification, however many systems of that classification supplied
    /// it. Systems that supplied only empty values, or only property names
    /// already supplied by a lower native system id, are not counted. A
    /// product may appear in several non-electrical sets, and within one set
    /// may have contributing systems of several classifications.
    pub products_by_set_classification: BTreeMap<String, BTreeMap<String, usize>>,
    /// Systems whose type classification was unrecognized; their
    /// `System Classification` property is omitted, other properties stay.
    /// Classification 0 is unrecognized and counted here.
    pub classification_unknown_systems: usize,
    /// Unrecognized classification numbers (including `"0"`) and how many
    /// systems held each. Flow systems with no classification at all are
    /// counted under `"none"` in `systems_by_classification`.
    pub classifications_unknown: BTreeMap<String, usize>,
    /// Flow systems with a non-empty system type abbreviation written.
    pub abbreviations_present: usize,
    /// Flow systems whose type record was found (name or classification)
    /// but whose `m_abbreviation` was absent or empty; this is the
    /// parse-failure signal for the abbreviation field. `type_records_missing`
    /// counts the flow systems whose type record was not found at all.
    pub abbreviations_absent: usize,
    /// Flow systems whose type record was not found (no type name,
    /// classification or abbreviation).
    pub type_records_missing: usize,
    /// Set when the MEP system read failed. The derived system properties
    /// are skipped, while the native Revit parameter sets are still
    /// attached; the export note `RevitPropertySetsSystemsSkipped` carries
    /// the same error.
    pub error: Option<String>,
}

/// The MEP system properties Revit shows on each member element, from the
/// native system and system type records (`native_connectors::connector_ports`,
/// RE-538): its classification, name, type and abbreviation, written in the
/// property set of the system's domain ([`system_property_set`]). A member
/// receives one set for every mapped non-electrical domain it belongs to and
/// an `Electrical - Circuiting` set only when it has no mapped non-electrical
/// domain; within a domain the lowest native system id supplying each
/// non-empty value wins. A set with no actual derived property is not kept.
fn system_properties(
    file: &mut RevitFile,
    model: &IfcModel,
) -> Result<(SystemProperties, SystemPropertySetDiagnostics)> {
    let mut carriers = BTreeSet::new();
    let mut symbols = BTreeMap::new();
    let mut segments = BTreeSet::new();
    for entity in &model.entities {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if !super::export_content::is_distribution_element(ifc_type)
            && ifc_type != "IFCBUILDINGELEMENTPROXY"
        {
            continue;
        }
        let Ok(id) = tag.parse::<u32>() else {
            continue;
        };
        if matches!(
            ifc_type.as_str(),
            "IFCPIPESEGMENT" | "IFCDUCTSEGMENT" | "IFCCABLECARRIERSEGMENT" | "IFCCABLESEGMENT"
        ) {
            segments.insert(u64::from(id));
            continue;
        }
        if ifc_type == "IFCCABLECARRIERFITTING" {
            carriers.insert(u64::from(id));
        }
        if let Some(&symbol) = model.element_type_ids.get(&id) {
            symbols.insert(u64::from(id), u64::from(symbol));
        }
    }
    if symbols.is_empty() && segments.is_empty() {
        return Ok((
            SystemProperties::default(),
            SystemPropertySetDiagnostics::default(),
        ));
    }
    let read = crate::native_connectors::connector_ports(file, &symbols, &carriers, &segments)?;
    Ok(derive_system_properties(&read.systems))
}

/// Derive the system property sets and their diagnostics from already-read
/// MEP systems. Kept separate from [`system_properties`] so the mapping can
/// be exercised without a Revit file; the caller only adds the connectors
/// read from the file.
fn derive_system_properties(
    systems: &BTreeMap<u64, crate::native_connectors::MepSystem>,
) -> (SystemProperties, SystemPropertySetDiagnostics) {
    let mut out = SystemProperties::default();
    let mut stats = SystemPropertySetDiagnostics {
        systems: systems.len(),
        ..SystemPropertySetDiagnostics::default()
    };
    let mut products_by_set: BTreeMap<&'static str, BTreeSet<u64>> = BTreeMap::new();
    let mut products_by_set_classification: BTreeMap<(&'static str, String), BTreeSet<u64>> =
        BTreeMap::new();
    // Mapped systems, and the member lookup used to choose the written sets
    // per product: a product can be a member of a duct/pipe system and of
    // an electrical circuit at the same time, and every mapped
    // non-electrical domain keeps its own set.
    struct MappedSystem {
        label: &'static str,
        classification_key: String,
        entries: [(&'static str, Option<String>); 4],
    }
    let mut mapped: BTreeMap<u64, MappedSystem> = BTreeMap::new();
    let mut members_by_system: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (&system_id, system) in systems {
        use crate::native_connectors::MepSystemDomain;
        let classification_key = system
            .classification
            .map(|classification| classification.to_string())
            .unwrap_or_else(|| "none".to_string());
        if system.domain != MepSystemDomain::ElectricalCircuit {
            *stats
                .systems_by_classification
                .entry(classification_key.clone())
                .or_default() += 1;
            if system.abbreviation.is_some() {
                stats.abbreviations_present += 1;
            } else if system.type_name.is_some() || system.classification.is_some() {
                stats.abbreviations_absent += 1;
            } else {
                stats.type_records_missing += 1;
            }
            if let Some(classification) = system.classification {
                if system_classification_label(classification).is_none() {
                    stats.classification_unknown_systems += 1;
                    *stats
                        .classifications_unknown
                        .entry(classification.to_string())
                        .or_default() += 1;
                }
            }
        }
        let Some(label) = system_property_set(system.domain) else {
            stats.systems_unmapped += 1;
            *stats
                .systems_unmapped_by_classification
                .entry(classification_key)
                .or_default() += 1;
            continue;
        };
        *stats.systems_by_set.entry(label.to_string()).or_default() += 1;
        let entries = [
            (
                "System Classification",
                system
                    .classification
                    .and_then(system_classification_label)
                    .map(str::to_string),
            ),
            ("System Name", system.name.clone()),
            ("System Type", system.type_name.clone()),
            ("System Abbreviation", system.abbreviation.clone()),
        ];
        mapped.insert(
            system_id,
            MappedSystem {
                label,
                classification_key,
                entries,
            },
        );
        for &member in &system.members {
            members_by_system.entry(member).or_default().push(system_id);
        }
    }
    let electrical = "Electrical - Circuiting";
    for (member, system_ids) in members_by_system {
        let labels: BTreeSet<&'static str> = system_ids
            .iter()
            .map(|system_id| mapped[system_id].label)
            .collect();
        let non_electrical: BTreeSet<&'static str> = labels
            .iter()
            .copied()
            .filter(|label| *label != electrical)
            .collect();
        // Keep every non-electrical domain; electrical circuiting is only
        // written when the product has no mapped non-electrical domain.
        let selected: BTreeSet<&'static str> = if non_electrical.is_empty() {
            labels.clone()
        } else {
            non_electrical
        };
        if labels.len() > 1 {
            stats.products_with_multiple_domain_systems += 1;
        }
        for label in labels.iter().filter(|label| !selected.contains(*label)) {
            *stats
                .suppressed_products_by_set
                .entry((*label).to_string())
                .or_default() += 1;
        }
        for label in selected {
            let mut properties: Vec<Property> = Vec::new();
            let mut contributing_classifications: BTreeSet<String> = BTreeSet::new();
            for system_id in &system_ids {
                let system = &mapped[system_id];
                if system.label != label {
                    continue;
                }
                let mut contributed = false;
                for (name, value) in &system.entries {
                    let Some(value) = value.as_deref().filter(|value| !value.is_empty()) else {
                        continue;
                    };
                    if !properties.iter().any(|property| property.name == *name) {
                        properties.push(Property {
                            name: (*name).to_string(),
                            value: PropertyValue::Text(value.to_string()),
                        });
                        contributed = true;
                    }
                }
                if contributed {
                    contributing_classifications.insert(system.classification_key.clone());
                }
            }
            if properties.is_empty() {
                continue;
            }
            products_by_set.entry(label).or_default().insert(member);
            for classification in contributing_classifications {
                products_by_set_classification
                    .entry((label, classification))
                    .or_default()
                    .insert(member);
            }
            out.by_element
                .entry(member)
                .or_default()
                .insert(label, properties);
        }
    }
    for (label, members) in products_by_set {
        stats
            .products_by_set
            .insert(label.to_string(), members.len());
    }
    for ((label, classification), members) in products_by_set_classification {
        stats
            .products_by_set_classification
            .entry(label.to_string())
            .or_default()
            .insert(classification, members.len());
    }
    (out, stats)
}

/// Derive the system property sets and diagnostics from MEP systems already
/// read, without a Revit file.
///
/// This is a research API for probes and integration tests of the mapping
/// policy. It returns the text of each product's property sets by set name
/// (`BTreeMap<member ElementId, BTreeMap<set name, Vec<(property name, value)>>>`)
/// in the order the derivation writes them, together with the diagnostics.
/// The counts of `properties_by_set` and `derived_only_elements` need the
/// native parameter merge and stay zero here.
#[cfg(feature = "unstable-research")]
#[doc(hidden)]
#[allow(clippy::type_complexity)]
pub fn derive_system_property_sets_for_systems(
    systems: &BTreeMap<u64, crate::research::native_connectors::MepSystem>,
) -> (
    BTreeMap<u64, BTreeMap<String, Vec<(String, String)>>>,
    SystemPropertySetDiagnostics,
) {
    let (out, stats) = derive_system_properties(systems);
    let sets = out
        .by_element
        .into_iter()
        .map(|(member, sets)| {
            let sets = sets
                .into_iter()
                .map(|(label, properties)| {
                    let properties = properties
                        .into_iter()
                        .map(|property| {
                            let value = match property.value {
                                PropertyValue::Text(value) => value,
                                other => panic!("derived system property must be text: {other:?}"),
                            };
                            (property.name, value)
                        })
                        .collect();
                    (label.to_string(), properties)
                })
                .collect();
            (member, sets)
        })
        .collect();
    (sets, stats)
}

/// Derived system properties by member ElementId, and the set each belongs
/// to.
#[derive(Debug, Default)]
struct SystemProperties {
    by_element: BTreeMap<u64, BTreeMap<&'static str, Vec<Property>>>,
}

fn merge_element_set(
    entities: &mut Vec<IfcEntity>,
    held: &mut BTreeMap<(usize, String), usize>,
    index: usize,
    label: &str,
    properties: &[Property],
) {
    if let Some(&position) = held.get(&(index, label.to_string())) {
        if let Some(IfcEntity::ElementPropertySet { set, .. }) = entities.get_mut(position) {
            for property in properties {
                if !set.properties.iter().any(|p| p.name == property.name) {
                    set.properties.push(property.clone());
                }
            }
        }
        return;
    }
    held.insert((index, label.to_string()), entities.len());
    entities.push(IfcEntity::ElementPropertySet {
        element: index,
        set: PropertySet {
            name: label.to_string(),
            properties: properties.to_vec(),
        },
    });
}
