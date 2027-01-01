//! The names of the built-in parameters rvt-rs reads, as Revit shows them,
//! measured against Revit's own IFC export (RE-515, #1962).
//!
//! A saved value whose parameter id is negative (a `BuiltInParameter`) has
//! no definition in the file, so the file does not name it (RE-207 §7).
//! Revit's IFC export with "Export Revit property sets" writes an element's
//! visible parameters by name, in one set per parameter group (RE-210 §2).
//! `tools/re/builtin_parameter_labels.py` pairs each built-in value
//! `probe_re515_builtin_parameter_values` reads with the properties of the
//! same element (or type) in that export that hold the same value, and names
//! an id only where one property is the best match, contradicted on at most
//! 5% of the records, and told apart from the runner-up by at least one
//! record. An id that Revit names differently by element class, or whose
//! values equal another id's on every record, is not named.
//!
//! The rows are the script's `--rust` output for puzzbobb's Revit 2025
//! models with their exports with Revit's property sets (Apache-2.0, #356,
//! `research/r2025-models.tsv`) and Autodesk's Snowdon Towers Sample HVAC
//! and Architectural (2025 edition) with Revit 2025's exports (local only,
//! as in RE-210). A row whose `local_only` is true was matched on the
//! Snowdon models alone. The names are Revit's English (ENU) ones. Three
//! ids the pairing names are not listed (the script's `LEFT_OUT`): the saved
//! values of Unconnected Height, Top Offset and Calculate Coefficient of
//! Utilization are not what Revit's export shows on some elements (RE-515
//! §6).
//!
//! A family's built-in slot fills all four of its fields, and the file does
//! not say which holds the value (RE-207 §7); the script pairs each field
//! on its own (`probe_re515_builtin_parameter_values --slots`), and a row
//! whose slot field was matched names it, so the slot can be read.
//!
//! Each row also gives the set Revit writes the parameter in (its group's
//! label), the kind of value that matched, which says how its value is
//! read (a length, area or volume in feet, an angle in radians, a Yes/No),
//! and the IFC classes of the elements it matched on.

/// The kind of value a built-in parameter holds, as its matches showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A Double, in feet.
    Length,
    /// A Double, in square feet.
    Area,
    /// A Double, in cubic feet.
    Volume,
    /// A Double, in radians.
    Angle,
    /// A Double with no unit.
    Number,
    /// An Integer Revit writes as an integer.
    Integer,
    /// An Integer, 0 or 1, Revit writes as a Yes/No.
    Boolean,
    /// A String.
    Text,
    /// An ElementId, written by the name of what it names.
    Element,
}

impl Kind {
    /// The storage type a value of this kind is saved as.
    pub fn storage_type(self) -> &'static str {
        match self {
            Kind::Length | Kind::Area | Kind::Volume | Kind::Angle | Kind::Number => "Double",
            Kind::Integer | Kind::Boolean => "Integer",
            Kind::Text => "String",
            Kind::Element => "ElementId",
        }
    }
}

/// A built-in parameter's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltInName {
    pub parameter_id: i64,
    /// Revit's English name for it.
    pub name: &'static str,
    /// The label of the set Revit's export writes it in: its group's.
    pub group: &'static str,
    pub kind: Kind,
    /// The field of a family's slot (`FamilyParams.m_params`) that holds
    /// it, where a slot's fields were matched: `m_value`, `m_int`, `m_str`
    /// or `m_elemId`. Every field of a built-in's slot is filled, and the
    /// file does not say which one is its value (RE-207 §7, RE-515 §4).
    pub slot_field: Option<&'static str>,
    /// Matched on the Snowdon models alone, which CI does not fetch.
    pub local_only: bool,
    /// The IFC classes of the elements Revit's export showed it on. Revit
    /// writes only the parameters an element shows, and a category can hide
    /// one: a curtain wall shows no Base Extension Distance.
    pub ifc_classes: &'static [&'static str],
}

/// (parameter id, name, group label, kind, the family slot field holding
/// it, matched on Snowdon alone, the IFC classes of the elements Revit's
/// export showed it on).
type Row = (
    i64,
    &'static str,
    &'static str,
    Kind,
    Option<&'static str>,
    bool,
    &'static [&'static str],
);

/// The named ids, by descending id (RE-515 §3).
const NAMES: &[Row] = &[
    (
        -1001203,
        "Mark",
        "Identity Data",
        Kind::Text,
        None,
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcDoor",
            "IfcFlowTerminal",
            "IfcLightFixture",
            "IfcWindow",
        ],
    ),
    (
        -1001206,
        "Fire Rating",
        "Identity Data",
        Kind::Text,
        Some("m_str"),
        true,
        &["IfcDoor", "IfcWall"],
    ),
    (
        -1001210,
        "Frame Material",
        "Materials and Finishes",
        Kind::Text,
        None,
        true,
        &["IfcDoor"],
    ),
    (
        -1001300,
        "Height",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        false,
        &["IfcDoor", "IfcFurniture", "IfcWindow"],
    ),
    (
        -1001301,
        "Width",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        false,
        &["IfcDoor", "IfcWindow"],
    ),
    (
        -1001302,
        "Thickness",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        false,
        &["IfcDoor"],
    ),
    (
        -1001304,
        "Rough Height",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        false,
        &["IfcWindow"],
    ),
    (
        -1001305,
        "Rough Width",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        false,
        &["IfcWindow"],
    ),
    (
        -1001306,
        "Length",
        "Constraints",
        Kind::Length,
        Some("m_value"),
        true,
        &["IfcBuildingElementProxy"],
    ),
    (
        -1001320,
        "Default Elevation",
        "Constraints",
        Kind::Length,
        Some("m_value"),
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcDistributionElement",
            "IfcElectricAppliance",
            "IfcLightFixture",
        ],
    ),
    (
        -1001352,
        "Level",
        "Constraints",
        Kind::Element,
        None,
        false,
        &[
            "IfcDoor",
            "IfcWindow",
            "IfcFurniture",
            "IfcFlowTerminal",
            "IfcLightFixture",
            "IfcFireSuppressionTerminal",
            "IfcPipeFitting",
            "IfcDuctFitting",
            "IfcBuildingElementProxy",
            "IfcElectricAppliance",
            "IfcValve",
            "IfcAirTerminal",
            "IfcSanitaryTerminal",
            "IfcTransportElement",
        ],
    ),
    (
        -1001383,
        "Reference Level",
        "Constraints",
        Kind::Element,
        None,
        false,
        &["IfcBeam", "IfcMember"],
    ),
    (
        -1001405,
        "Type Mark",
        "Identity Data",
        Kind::Text,
        None,
        false,
        &[
            "IfcBuildingElementProxy",
            "IfcCovering",
            "IfcDoor",
            "IfcRoof",
            "IfcSlab",
            "IfcWall",
            "IfcWindow",
        ],
    ),
    (
        -1001701,
        "Base Offset From Level",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcRoof", "IfcSlab"],
    ),
    (
        -1001705,
        "Maximum Ridge Height",
        "Construction",
        Kind::Length,
        None,
        false,
        &["IfcRoof", "IfcSlab"],
    ),
    (
        -1001711,
        "Fascia Depth",
        "Construction",
        Kind::Length,
        None,
        false,
        &["IfcRoof", "IfcSlab"],
    ),
    (
        -1001951,
        "Height Offset From Level",
        "Constraints",
        Kind::Length,
        None,
        true,
        &["IfcSlab"],
    ),
    (
        -1002001,
        "Type Name",
        "Identity Data",
        Kind::Text,
        None,
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcColumn",
            "IfcCovering",
            "IfcDoor",
            "IfcDuctFitting",
            "IfcElectricAppliance",
            "IfcFlowTerminal",
            "IfcFurniture",
            "IfcLightFixture",
            "IfcRoof",
            "IfcSlab",
            "IfcStair",
            "IfcTransportElement",
            "IfcWall",
            "IfcWindow",
        ],
    ),
    (
        -1002063,
        "Base Level",
        "Constraints",
        Kind::Element,
        None,
        false,
        &["IfcColumn"],
    ),
    (
        -1002064,
        "Top Level",
        "Constraints",
        Kind::Element,
        None,
        false,
        &["IfcColumn"],
    ),
    (
        -1002065,
        "Base Offset",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcColumn"],
    ),
    (
        -1002066,
        "Top Offset",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcColumn"],
    ),
    (
        -1002300,
        "Height Offset From Level",
        "Constraints",
        Kind::Length,
        None,
        true,
        &["IfcCovering"],
    ),
    (
        -1002500,
        "Assembly Code",
        "Identity Data",
        Kind::Text,
        Some("m_str"),
        false,
        &[
            "IfcColumn",
            "IfcCovering",
            "IfcDoor",
            "IfcElectricAppliance",
            "IfcFurniture",
            "IfcRoof",
            "IfcSlab",
            "IfcWall",
            "IfcWindow",
        ],
    ),
    (
        -1005193,
        "Height",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        true,
        &["IfcBuildingElementProxy", "IfcFurniture"],
    ),
    (
        -1005195,
        "Render Appearance",
        "Visualization",
        Kind::Text,
        Some("m_str"),
        true,
        &["IfcBuildingElementProxy"],
    ),
    (
        -1005198,
        "Render Appearance Properties",
        "Visualization",
        Kind::Text,
        Some("m_str"),
        true,
        &["IfcBuildingElementProxy"],
    ),
    (
        -1005432,
        "Solar Heat Gain Coefficient",
        "Analytical Properties",
        Kind::Number,
        Some("m_value"),
        true,
        &[],
    ),
    (
        -1005433,
        "Visual Light Transmittance",
        "Analytical Properties",
        Kind::Number,
        Some("m_value"),
        true,
        &[],
    ),
    (
        -1007219,
        "Top Offset",
        "Constraints",
        Kind::Length,
        None,
        true,
        &["IfcRamp", "IfcRampFlight"],
    ),
    (
        -1007272,
        "Up text",
        "Graphics",
        Kind::Text,
        None,
        true,
        &["IfcRamp", "IfcRampFlight"],
    ),
    (
        -1007275,
        "Down text",
        "Graphics",
        Kind::Text,
        None,
        true,
        &["IfcRamp", "IfcRampFlight"],
    ),
    (
        -1008621,
        "Base Offset",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcRailing"],
    ),
    (
        -1010003,
        "Depth",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        true,
        &[],
    ),
    (
        -1010103,
        "Description",
        "Identity Data",
        Kind::Text,
        Some("m_str"),
        true,
        &[
            "IfcBuildingElementProxy",
            "IfcDistributionElement",
            "IfcElectricAppliance",
            "IfcFlowTerminal",
            "IfcFurniture",
        ],
    ),
    (
        -1010105,
        "Type Comments",
        "Identity Data",
        Kind::Text,
        Some("m_str"),
        true,
        &[],
    ),
    (
        -1010500,
        "Wattage Comments",
        "Electrical",
        Kind::Text,
        Some("m_str"),
        true,
        &[],
    ),
    (
        -1010501,
        "Lamp",
        "Electrical",
        Kind::Text,
        Some("m_str"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1010505,
        "Tilt Angle",
        "Photometrics",
        Kind::Angle,
        Some("m_value"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1012100,
        "Phase Created",
        "Phasing",
        Kind::Element,
        None,
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcColumn",
            "IfcCurtainWall",
            "IfcDoor",
            "IfcDuctFitting",
            "IfcElectricAppliance",
            "IfcFlowTerminal",
            "IfcFurniture",
            "IfcLightFixture",
            "IfcMember",
            "IfcPlate",
            "IfcStair",
            "IfcTransportElement",
            "IfcWall",
            "IfcWindow",
        ],
    ),
    (
        -1012101,
        "Phase Demolished",
        "Phasing",
        Kind::Element,
        None,
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcCableCarrierFitting",
            "IfcCableCarrierSegment",
            "IfcColumn",
            "IfcCovering",
            "IfcCurtainWall",
            "IfcDoor",
            "IfcDuctFitting",
            "IfcDuctSegment",
            "IfcElectricAppliance",
            "IfcFireSuppressionTerminal",
            "IfcFlowTerminal",
            "IfcFurniture",
            "IfcLightFixture",
            "IfcMember",
            "IfcPipeFitting",
            "IfcPipeSegment",
            "IfcPlate",
            "IfcRailing",
            "IfcRamp",
            "IfcRampFlight",
            "IfcRoof",
            "IfcSlab",
            "IfcStair",
            "IfcStairFlight",
            "IfcTransportElement",
            "IfcValve",
            "IfcWall",
            "IfcWindow",
        ],
    ),
    (
        -1012825,
        "Horizontal Profile Offset",
        "Constraints",
        Kind::Length,
        None,
        true,
        &["IfcBuildingElementProxy"],
    ),
    (
        -1012827,
        "Vertical Profile Offset",
        "Constraints",
        Kind::Length,
        None,
        true,
        &["IfcBuildingElementProxy"],
    ),
    (
        -1012828,
        "Top Extension Distance",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcPlate", "IfcWall"],
    ),
    (
        -1012829,
        "Base Extension Distance",
        "Constraints",
        Kind::Length,
        None,
        false,
        &["IfcPlate", "IfcWall"],
    ),
    (
        -1114211,
        "Half W0",
        "Other",
        Kind::Length,
        Some("m_value"),
        true,
        &[],
    ),
    (
        -1114212,
        "Half H0",
        "Other",
        Kind::Length,
        Some("m_value"),
        true,
        &[],
    ),
    (
        -1114240,
        "Size",
        "Dimensions",
        Kind::Text,
        None,
        false,
        &["IfcPipeSegment", "IfcPipeFitting"],
    ),
    (
        -1140034,
        "Photometric Web File",
        "Photometrics",
        Kind::Text,
        Some("m_str"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1140128,
        "Service Type",
        "Identity Data",
        Kind::Text,
        None,
        false,
        &["IfcCableCarrierSegment", "IfcCableCarrierFitting"],
    ),
    (
        -1140212,
        "Inside Diameter",
        "Dimensions",
        Kind::Length,
        None,
        false,
        &["IfcPipeSegment"],
    ),
    (
        -1140225,
        "Diameter",
        "Mechanical",
        Kind::Length,
        None,
        false,
        &["IfcPipeSegment"],
    ),
    (
        -1140238,
        "Outside Diameter",
        "Dimensions",
        Kind::Length,
        None,
        false,
        &["IfcPipeSegment"],
    ),
    (
        -1140252,
        "WFU",
        "Mechanical",
        Kind::Number,
        Some("m_value"),
        true,
        &["IfcDistributionElement"],
    ),
    (
        -1140334,
        "System Type",
        "Mechanical",
        Kind::Element,
        None,
        false,
        &[
            "IfcPipeSegment",
            "IfcPipeFitting",
            "IfcDuctSegment",
            "IfcDuctFitting",
            "IfcFlowTerminal",
            "IfcFireSuppressionTerminal",
            "IfcCableCarrierSegment",
            "IfcCableCarrierFitting",
            "IfcValve",
        ],
    ),
    (
        -1150107,
        "Initial Color Temperature",
        "Photometrics",
        Kind::Number,
        Some("m_value"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1150126,
        "Emit from Line Length",
        "Photometrics",
        Kind::Length,
        Some("m_value"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1150130,
        "Light Source Symbol Size",
        "Dimensions",
        Kind::Length,
        Some("m_value"),
        true,
        &["IfcLightFixture"],
    ),
    (
        -1150434,
        "Overall Size",
        "Insulation",
        Kind::Text,
        None,
        false,
        &[
            "IfcPipeSegment",
            "IfcPipeFitting",
            "IfcDuctSegment",
            "IfcDuctFitting",
            "IfcCableCarrierSegment",
            "IfcCableCarrierFitting",
        ],
    ),
    (
        -1154647,
        "Default Elevation",
        "Constraints",
        Kind::Length,
        Some("m_value"),
        false,
        &[
            "IfcAirTerminal",
            "IfcBuildingElementProxy",
            "IfcDistributionElement",
            "IfcDuctFitting",
            "IfcElectricAppliance",
            "IfcFurniture",
            "IfcLightFixture",
            "IfcTransportElement",
        ],
    ),
];

/// The name of built-in parameter `parameter_id`, `None` for an id not
/// named (any id the measured exports did not name, and every non-negative
/// id).
pub fn lookup(parameter_id: i64) -> Option<BuiltInName> {
    let index = NAMES
        .binary_search_by(|row| parameter_id.cmp(&row.0))
        .ok()?;
    let (parameter_id, name, group, kind, slot_field, local_only, ifc_classes) = NAMES[index];
    Some(BuiltInName {
        parameter_id,
        name,
        group,
        kind,
        slot_field,
        local_only,
        ifc_classes,
    })
}

/// Every named built-in parameter, by descending id.
pub fn all() -> impl Iterator<Item = BuiltInName> {
    NAMES.iter().filter_map(|row| lookup(row.0))
}
