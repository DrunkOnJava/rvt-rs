//! A family symbol's connectors, from its own native record and its family's
//! (#528).
//!
//! A `FamilySymbol` record lists its connectors in `m_arrConnectorData`, each
//! entry with an `m_index` and a transform; its `Family` record holds a
//! `ConnectorDataCell` per connector with the same `m_index`, its `m_domain`
//! (Revit's `Domain`: 1 HVAC, 2 electrical, 3 piping, 4 cable tray and
//! conduit) and its connector type. Revit's export writes a port for each
//! connector of a family instance's symbol outside the cable tray and conduit
//! domain, joined or not: on RE1 Electrical, Plumbing and Mechanical every
//! family instance's ports are those indices (Measure run 37230166352), the
//! one panel with five conduit connectors among them included.
//!
//! A `FamilyInstance` record holds a `Connector` object per connector, with
//! its index in `m_nIndex` and, in `m_arrRefs`, the elements joined to it,
//! each with its own connector index (`m_nIndex`) and a connection type
//! (`m_connType`). The type-1 references are the joins: on RE1 Mechanical
//! they are Revit's 73 port-to-port connections and on RE1 Plumbing its 126,
//! with nothing else but the two of a tank Revit's export leaves out (RE-171,
//! Measure run 37303312731). A duct or pipe joins a family instance at every
//! end, so the instances' connectors hold every join.
// Tracker: B54.

use crate::native_json::{agree, finite_triple, identifier_i64};
use crate::partition_connector_pairs::ConnectorPair;
use crate::{RevitFile, native_document};
use std::collections::{BTreeMap, BTreeSet};

/// An `Identifier` as an ElementId, read as 8 bytes from Revit 2024 and 4
/// before (RE-371).
fn element_id(value: &crate::graph_value::Fv) -> Option<u64> {
    identifier_i64(value).and_then(|id| u64::try_from(id).ok())
}

/// The domains whose connectors Revit's export writes ports for: HVAC,
/// electrical and piping. Of those in [`CABLE_CARRIER_DOMAIN`] it writes a
/// conduit's or cable tray's own and its fittings', and no equipment's (RE-169,
/// RE-526).
const PORT_DOMAINS: std::ops::RangeInclusive<i64> = 1..=3;

/// Revit's `Domain` of an electrical connector.
const ELECTRICAL_DOMAIN: i64 = 2;
/// Revit's `Domain` of a cable tray or conduit connector.
pub const CABLE_CARRIER_DOMAIN: i64 = 4;
/// The IFC4 `PredefinedType` and `SystemType` Revit's exports give every port of a
/// conduit, a cable tray and their fittings, `SOURCEANDSINK` all: 1,451 of 1,451 on
/// `rme_basic`, `rme_advanced` and Snowdon Towers Electrical (RE-526).
pub const CABLE_CARRIER_PORT: &str = "CABLECARRIER";
pub const CABLE_CARRIER_SYSTEM: &str = "CONVEYING";

/// The connection type of a connector reference that is a join (RE-171);
/// type 4 names the connector's system.
const JOIN: u64 = 1;

/// The IFC4 `PredefinedType` of a port on a connector of Revit's `domain`
/// (#828): HVAC `DUCT`, electrical `CABLE`, piping `PIPE`, as Revit's IFC4
/// export types the ports of the BIM4LCA office, and `NOTDEFINED` for an
/// undefined domain, as Revit's exporter types it (revit-ifc
/// `ConnectorExporter`).
pub fn port_type_of_domain(domain: i64) -> &'static str {
    match domain {
        1 => "DUCT",
        ELECTRICAL_DOMAIN => "CABLE",
        3 => "PIPE",
        CABLE_CARRIER_DOMAIN => CABLE_CARRIER_PORT,
        _ => "NOTDEFINED",
    }
}

/// A connector's Flow Direction in its family (RE-212): the `m_int` of this
/// built-in parameter in the connector's own `FamilyParams`, 1 In, 2 Out and
/// 0 bidirectional. Piping connectors carry the first, HVAC ones the second.
const PIPE_FLOW_DIRECTION: i64 = -1_140_248;
const DUCT_FLOW_DIRECTION: i64 = -1_140_219;
/// An electrical connector's System Type in its family (RE-530), the same way.
const ELECTRICAL_SYSTEM_TYPE: i64 = -1_140_018;

/// The IFC4 `FlowDirection` of a port (RE-212), from its connector's
/// `domain`, its family's Flow Direction (`family`) and the direction its
/// instance's connector calculation holds (`calculated`, its `m_eDirection`,
/// numbered as the family's): what revit-ifc's `ConnectorExporter` writes
/// from the API's `Connector.Direction`. Only HVAC and piping connectors have
/// a direction there, so every other domain is `SOURCEANDSINK`, as on every
/// electrical port of the RE1 models and the BIM4LCA office. An HVAC or
/// piping connector takes its family's direction where the family sets one,
/// and its calculated one where the family leaves it bidirectional:
/// measured on RE1 Plumbing and Mechanical, 224 of 224 family-instance
/// ports, among them an air handler's piping connector whose calculation
/// says Out and whose family and Revit's export say In. `None` where either
/// needed value is not read. An electrical connector whose description sets
/// `Flow=Source` or `Flow=Sink` is exported with that direction by Revit;
/// rvt-rs does not read the description (#834), so such a port is written
/// `SOURCEANDSINK`. A duct connector whose air is `still` (RE-533) is
/// `SOURCEANDSINK` whatever its direction.
pub fn port_flow_direction(
    domain: i64,
    family: Option<i64>,
    calculated: Option<i64>,
    still: bool,
) -> Option<&'static str> {
    if !matches!(domain, 1 | 3) || still {
        return Some("SOURCEANDSINK");
    }
    match family? {
        0 => flow_direction_of(calculated?),
        direction => flow_direction_of(direction),
    }
}

/// The system classification of a connector in an Exhaust Air system, as a
/// connector calculation's `m_eSystemType` numbers it (RE-371).
pub const EXHAUST_AIR: i64 = 3;
/// The classifications of air, Supply, Return and Exhaust.
const AIR: [i64; 3] = [1, 2, EXHAUST_AIR];
/// The bit of a duct system's `RbsHvacSystem.m_systemState` that is set on every
/// one of Snowdon Towers HVAC's 148 systems and on none of `rme_basic`'s or
/// `rme_advanced`'s (RE-533). What Revit's export says of the flagged systems is
/// what working their flow out again on opening would give.
const FLOW_TO_CALCULATE: i64 = 0x20;

/// The IFC4 `SystemType` of a duct's or pipe's port (`IfcDistributionSystemEnum`)
/// whose connector calculation's `m_eSystemType` is `system` (RE-371): the
/// system's classification, numbered as a system type's own
/// `m_basicSystemType`, and named as revit-ifc's `ConnectorExporter` maps a
/// classification (CLEANROOM.md source 5). Only the classifications Revit's
/// own IFC4 export is measured on are named, each on every port of Revit's exports
/// of `rme_basic` and `rme_advanced` that has it (RE-530): Supply and Return Air,
/// Exhaust Air, Supply and Return Hydronic, Sanitary (16), Domestic Hot (19) and
/// Cold (20) Water, Other Pipe (22) and Fire Protection Wet (23), and none (0).
pub fn distribution_system_of(system: i64) -> Option<&'static str> {
    match system {
        0 => Some("NOTDEFINED"),
        1 | 2 => Some("VENTILATION"),
        EXHAUST_AIR => Some("EXHAUST"),
        7 | 8 => Some("HEATING"),
        16 => Some("SEWAGE"),
        19 => Some("DOMESTICHOTWATER"),
        20 => Some("DOMESTICCOLDWATER"),
        22 => Some("USERDEFINED"),
        23 => Some("FIREPROTECTION"),
        _ => None,
    }
}

/// The IFC4 `SystemType` of an electrical connector's port whose family gives it
/// System Type `system` (RE-530): Data (5) on Snowdon Towers Electrical, balanced
/// (30) and unbalanced (31) power there and on `rme_basic` and `rme_advanced`.
pub fn electrical_system_of(system: i64) -> Option<&'static str> {
    match system {
        5 => Some("DATA"),
        30 | 31 => Some("ELECTRICAL"),
        _ => None,
    }
}

/// The IFC4 `PredefinedType` of a duct or pipe system whose type's
/// `m_basicSystemType` is `classification` (RE-538): the class its connectors have
/// ([`distribution_system_of`]), for the classifications a system of Revit's exports of
/// `rme_basic`, `rme_advanced` and Snowdon Towers HVAC and Plumbing has.
fn system_class_of(classification: i64) -> Option<&'static str> {
    matches!(classification, 1..=3 | 7 | 8 | 16 | 19 | 20 | 23)
        .then(|| distribution_system_of(classification))?
}

/// An electrical system's `m_systemType` where it is a power circuit, as all 637 of
/// `rme_advanced` and Snowdon Towers Electrical are.
const POWER_CIRCUIT: i64 = 6;

/// An MEP system, from its own native record (RE-538).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MepSystem {
    /// The Revit property-group domain the system's derived properties belong
    /// to, from the native record family and the type's classification
    /// ([`property_set_domain`]): mechanical, plumbing, fire protection,
    /// electrical circuiting, or no evidenced domain (`Unmapped`).
    pub domain: MepSystemDomain,
    /// A duct or pipe system's `m_strName`, or a circuit's `m_number`.
    pub name: Option<String>,
    /// The name of its system type; a circuit has none.
    pub type_name: Option<String>,
    /// Its system type's abbreviation, where that record names one.
    pub abbreviation: Option<String>,
    /// Its system type's `m_basicSystemType` classification number, where
    /// the type record and the system agree on one; a circuit has none.
    pub classification: Option<i64>,
    /// The IFC4 `IfcDistributionSystemEnum` of its type's classification, or of a power
    /// circuit.
    pub predefined_type: Option<&'static str>,
    /// The elements in it, by ElementId: those with a connector that names it, or the
    /// ones a circuit's own connectors refer to.
    pub members: BTreeSet<u64>,
    /// Those connectors, by ElementId and index. Revit's group of a circuit holds none.
    pub ports: BTreeSet<(u64, u32)>,
}

/// The Revit property-group domain of a [`MepSystem`]'s derived properties
/// (RE-538, RE-530, and `probe_system_type_fields` on the MEP model).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MepSystemDomain {
    /// Duct systems of `RbsHvacSystem`, and hydronic supply/return pipe
    /// systems of `RbsPipingSystem` (classifications 7 and 8).
    #[default]
    Mechanical,
    /// Sanitary, vent, domestic hot water and domestic cold water pipe
    /// systems (classifications 16, 17, 19 and 20).
    Plumbing,
    /// Wet, dry, pre-action and other fire protection pipe systems
    /// (classifications 23, 24, 25 and 26).
    FireProtection,
    /// `RbsElectricalSystem`, an electrical circuit.
    ElectricalCircuit,
    /// A pipe system whose classification has no evidenced domain (for
    /// example classification 22 "Other", an unobserved class, or none): its
    /// derived system properties are skipped and counted, never assigned to
    /// another group.
    Unmapped,
}

/// Which native record family a duct or pipe system came from (RE-538).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowRecordFamily {
    /// `RbsHvacSystem`, a duct system.
    Hvac,
    /// `RbsPipingSystem`, a pipe system.
    Piping,
}

/// The property-group domain of a flow system from its native family and
/// the system type's `m_basicSystemType` classification.
///
/// - Duct systems (`RbsHvacSystem`, classifications 1 Supply Air, 2 Return
///   Air, 3 Exhaust Air) are mechanical.
/// - Pipe classifications 7 and 8 are hydronic supply and return (RE-530
///   names them "supply and return hydronic"; the MEP probe names the types
///   `M-空调冷水供水系统` and `M-空调冷水回水系统`), so they are mechanical.
/// - 16 Sanitary, 17 vent, 19 Domestic Hot Water and 20 Domestic Cold Water
///   are plumbing (RE-530; the MEP probe names 17 `P-通气系统`).
/// - 23 Wet Fire Protection (RE-530/RE-538), 24 dry, 25 pre-action and 26
///   other fire protection are fire protection (the MEP probe names 24
///   `干式消防系统`, 25 `预作用消防系统` and 26 `其他消防系统`; RE-530 records
///   revit-ifc naming dry and pre-action sprinklers).
/// - Classification 22 "Other pipe" (RE-530) or an unobserved/missing
///   classification on a pipe system has no evidenced group: `Unmapped`.
fn property_set_domain(family: FlowRecordFamily, classification: Option<i64>) -> MepSystemDomain {
    match family {
        FlowRecordFamily::Hvac => MepSystemDomain::Mechanical,
        FlowRecordFamily::Piping => match classification {
            Some(7 | 8) => MepSystemDomain::Mechanical,
            Some(16 | 17 | 19 | 20) => MepSystemDomain::Plumbing,
            Some(23..=26) => MepSystemDomain::FireProtection,
            _ => MepSystemDomain::Unmapped,
        },
    }
}

/// What a system's record holds of [`MepSystem`].
#[derive(Debug, Clone, PartialEq, Eq)]
enum SystemRecord {
    Flow {
        family: FlowRecordFamily,
        name: Option<String>,
        type_id: Option<u64>,
    },
    Circuit {
        name: Option<String>,
        kind: Option<i64>,
        members: BTreeSet<u64>,
    },
}

fn text(fields: &crate::graph_value::Fv, name: &str) -> Option<String> {
    fields.get(name)?.as_str().map(str::to_string)
}

/// A duct or pipe system's record.
fn flow_system(
    graph: &crate::native_parameters::ObjectGraph,
    family: FlowRecordFamily,
) -> Option<SystemRecord> {
    let fields = &graph.objects.first()?.fields;
    Some(SystemRecord::Flow {
        family,
        name: text(fields, "m_strName").filter(|name| !name.is_empty()),
        type_id: fields.get("m_typeId").and_then(element_id),
    })
}

/// A circuit's record. One with no number is Revit's `<unnamed>` (RE-162).
fn circuit(graph: &crate::native_parameters::ObjectGraph, id: u64) -> Option<SystemRecord> {
    let fields = &graph.objects.first()?.fields;
    let name = text(fields, "m_number").map(|number| match number.as_str() {
        "" => crate::partition_mep_systems::UNNAMED_CIRCUIT.to_string(),
        _ => number,
    });
    let members = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "Connector")
        .filter_map(|connector| connector.fields.get("m_arrRefs")?.as_array())
        .flatten()
        .filter_map(|reference| reference.get("m_id").and_then(element_id))
        .filter(|&member| member != id)
        .collect();
    Some(SystemRecord::Circuit {
        name,
        kind: fields.get("m_systemType").and_then(|kind| kind.as_i64()),
        members,
    })
}

/// A system type's name, classification and abbreviation.
type SystemType = (Option<String>, Option<i64>, Option<String>);

fn system_type(graph: &crate::native_parameters::ObjectGraph) -> SystemType {
    let name = graph
        .objects
        .iter()
        .find(|object| object.class_name == "SymbolInfo")
        .and_then(|object| text(&object.fields, "m_name"));
    let root = graph.objects.first();
    let classification = root.and_then(|root| root.fields.get("m_basicSystemType")?.as_i64());
    let abbreviation = root.and_then(|root| text(&root.fields, "m_abbreviation"));
    (
        name.filter(|name| !name.is_empty()),
        classification,
        abbreviation.filter(|abbreviation| !abbreviation.is_empty()),
    )
}

/// The IFC4 `FlowDirection` a connector direction numbered as a family's
/// Flow Direction names: 1 In `SINK`, 2 Out `SOURCE`, 0 bidirectional
/// `SOURCEANDSINK` (RE-212).
pub fn flow_direction_of(direction: i64) -> Option<&'static str> {
    match direction {
        0 => Some("SOURCEANDSINK"),
        1 => Some("SINK"),
        2 => Some("SOURCE"),
        _ => None,
    }
}

/// A port Revit's export writes on a family instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstancePort {
    /// The connector's index in its symbol.
    pub index: u32,
    /// Revit's `Domain` of the connector.
    pub domain: i64,
    /// The port's IFC4 `FlowDirection` ([`port_flow_direction`]), `None`
    /// where it is not read.
    pub flow_direction: Option<&'static str>,
    /// The port's IFC4 `SystemType`, where read.
    pub system_type: Option<&'static str>,
    /// Where the connector is in the symbol that draws the instance
    /// (`InstanceInfo.m_symbolId`), `None` where it is not read.
    pub frame: Option<ConnectorFrame>,
}

/// A connector's point and Z axis in the coordinates of the symbol that
/// draws its instance (#869, RE-215): the `m_trf` of that symbol's
/// `m_arrConnectorData` entry, whose `m_or` is the point and the third
/// column of whose `m_3x3` is the axis. Through the instance's transform
/// (RE-87) they give the port's point and Z axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectorFrame {
    /// Feet.
    pub origin: [f64; 3],
    pub z_axis: [f64; 3],
}

/// A `m_trf` value as a [`ConnectorFrame`]; `None` unless its point is
/// finite and its axis a unit vector.
fn connector_frame(trf: &crate::graph_value::Fv) -> Option<ConnectorFrame> {
    let origin = finite_triple(trf.get("m_or")?)?;
    let [r0, r1, r2] = trf.get("m_3x3")?.as_array()? else {
        return None;
    };
    let rows = [finite_triple(r0)?, finite_triple(r1)?, finite_triple(r2)?];
    let z_axis = rows.map(|row| row[2]);
    let length = z_axis.iter().map(|v| v * v).sum::<f64>().sqrt();
    ((length - 1.0).abs() <= 1e-6).then_some(ConnectorFrame { origin, z_axis })
}

/// Each connector's Flow Direction in a `Family` record's graph (RE-212), or an
/// electrical one's System Type (RE-530), by connector index. A `ConnectorDataCell` names its own parameters with
/// `m_oRelevantParams`, an object the record holds after every cell; the
/// cells' and those `FamilyParams` objects' orders are the same, so the n-th
/// cell by that reference's offset owns the n-th `FamilyParams` after it.
/// Empty where the counts differ.
fn family_connector_values(graph: &crate::native_parameters::ObjectGraph) -> BTreeMap<i64, i64> {
    let mut cells: Vec<(u64, i64, i64)> = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "ConnectorDataCell")
        .filter_map(|cell| {
            let offset = cell
                .fields
                .get("m_oRelevantParams")?
                .get("offset")?
                .as_u64()?;
            let index = cell.fields.get("m_index")?.as_i64()?;
            let domain = cell.fields.get("m_domain")?.as_i64()?;
            Some((offset, index, domain))
        })
        .collect();
    cells.sort_unstable();
    let Some(&(first, _, _)) = cells.first() else {
        return BTreeMap::new();
    };
    let mut params: Vec<&crate::native_parameters::GraphObject> = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "FamilyParams")
        .filter(|object| u64::try_from(object.start).is_ok_and(|start| start > first))
        .collect();
    params.sort_by_key(|object| object.start);
    if params.len() != cells.len() {
        return BTreeMap::new();
    }
    cells
        .iter()
        .zip(params)
        .filter_map(|(&(_, index, domain), params)| {
            let wanted = match domain {
                3 => PIPE_FLOW_DIRECTION,
                1 => DUCT_FLOW_DIRECTION,
                ELECTRICAL_DOMAIN => ELECTRICAL_SYSTEM_TYPE,
                _ => return None,
            };
            let value = params
                .fields
                .get("m_params")?
                .as_array()?
                .iter()
                .find(|param| param.get("m_paramId").and_then(identifier_i64) == Some(wanted))?
                .get("m_int")?
                .as_i64()?;
            Some((index, value))
        })
        .collect()
}

/// What a connector's calculation holds: its direction (`m_eDirection`,
/// RE-212), its system's classification (`m_eSystemType`, RE-371), the system
/// itself (`m_idSystem`) and whether anything flows through it (`m_dFlow`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Calculation {
    pub direction: Option<i64>,
    pub system_type: Option<i64>,
    pub system: Option<i64>,
    pub flows: Option<bool>,
}

/// Which duct systems carry air, for telling a connector whose air is still
/// (RE-533). The file keeps the direction such a connector had, and Revit's
/// export writes `SOURCEANDSINK`:
///
/// - with no flow in an Exhaust Air system, on all 1,004 such connectors of
///   Snowdon Towers HVAC;
/// - with no flow in a system that has some elsewhere and whose state says it is
///   to be worked out again ([`FLOW_TO_CALCULATE`]), on all 219 there.
///
/// A connector in no system keeps its direction, as the two such Exhaust Air ones
/// of `rme_basic` do.
#[derive(Debug, Default)]
struct Flows {
    /// The systems a connector with some flow is in.
    flowing: BTreeSet<i64>,
    /// The systems whose flow is to be worked out again.
    to_calculate: BTreeSet<i64>,
}

impl Flows {
    fn still(&self, calculation: &Calculation) -> bool {
        let (Some(kind), Some(system), Some(false)) = (
            calculation.system_type,
            calculation.system.filter(|system| *system > 0),
            calculation.flows,
        ) else {
            return false;
        };
        AIR.contains(&kind)
            && (kind == EXHAUST_AIR
                || (self.to_calculate.contains(&system) && self.flowing.contains(&system)))
    }
}

/// Each connector's calculation in a family instance's or a duct's or pipe's
/// record graph, by connector index: the `m_eDirection` (RE-212), numbered
/// as a family's Flow Direction, and `m_eSystemType` (RE-371) of the
/// `MEPFamilyConnectorCalculation*` or `SegmentConnectorCalculation` object
/// whose `m_pConnector` names the connector's object.
fn calculations(graph: &crate::native_parameters::ObjectGraph) -> BTreeMap<u32, Calculation> {
    let index_of_token: BTreeMap<u64, u32> = graph
        .objects
        .iter()
        .filter(|object| object.class_name == "Connector")
        .filter_map(|connector| {
            let index = connector.fields.get("m_nIndex")?.as_u64()?;
            Some((u64::from(connector.token), u32::try_from(index).ok()?))
        })
        .collect();
    graph
        .objects
        .iter()
        .filter(|object| {
            object
                .class_name
                .starts_with("MEPFamilyConnectorCalculation")
                || object.class_name == "SegmentConnectorCalculation"
        })
        .filter_map(|calculation| {
            let token = calculation
                .fields
                .get("m_pConnector")?
                .get("pointer_token")?
                .as_u64()?;
            let value = |name: &str| calculation.fields.get(name).and_then(|v| v.as_i64());
            Some((
                *index_of_token.get(&token)?,
                Calculation {
                    direction: value("m_eDirection"),
                    system_type: value("m_eSystemType"),
                    system: calculation
                        .fields
                        .get("m_idSystem")
                        .and_then(identifier_i64),
                    flows: calculation
                        .fields
                        .get("m_dFlow")
                        .and_then(|flow| flow.as_f64())
                        .filter(|flow| flow.is_finite())
                        .map(|flow| flow != 0.0),
                },
            ))
        })
        .collect()
}

/// What [`connector_ports`] reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConnectorPorts {
    /// For each family instance whose symbol has connectors, the ports
    /// Revit's export writes for it, in the symbol's order: every connector
    /// outside the cable tray and conduit domain, and in it those of
    /// `carriers`, with its domain and flow direction.
    pub instances: BTreeMap<u64, Vec<InstancePort>>,
    /// Each duct's and pipe's connector's calculation, by ElementId and
    /// connector index: its direction, numbered as a family's Flow
    /// Direction, 1 In, 2 Out, 0 bidirectional (RE-212) or still (RE-533), and its
    /// system's classification (RE-371).
    pub segments: BTreeMap<(u64, u32), Calculation>,
    /// The file's MEP systems, by ElementId (RE-538), with the elements of `instances`
    /// and `segments` in each. One whose copies disagree is left out.
    pub systems: BTreeMap<u64, MepSystem>,
}

/// The ports of `instances` (a family instance's ElementId and its
/// symbol's), those of `carriers` being conduit and cable tray fittings, and the
/// calculated directions of the connectors of `segments`
/// (ducts and pipes), in one pass over the partitions. Errs where the native
/// record path does not read the file's release.
pub fn connector_ports(
    rf: &mut RevitFile,
    instances: &BTreeMap<u64, u64>,
    carriers: &BTreeSet<u64>,
    segments: &BTreeSet<u64>,
) -> anyhow::Result<ConnectorPorts> {
    let mut connectors: BTreeMap<u64, (u64, Vec<i64>)> = BTreeMap::new();
    let mut frames: BTreeMap<u64, BTreeMap<i64, ConnectorFrame>> = BTreeMap::new();
    let mut drawn_by: BTreeMap<u64, u64> = BTreeMap::new();
    let mut cells: BTreeMap<u64, BTreeMap<i64, i64>> = BTreeMap::new();
    let mut family_values: BTreeMap<u64, BTreeMap<i64, i64>> = BTreeMap::new();
    let mut calculated: BTreeMap<u64, BTreeMap<u32, Calculation>> = BTreeMap::new();
    let mut segment_calculations: BTreeMap<(u64, u32), Calculation> = BTreeMap::new();
    let mut flows = Flows::default();
    let mut system_records: BTreeMap<u64, Option<SystemRecord>> = BTreeMap::new();
    let mut system_states: BTreeMap<u64, Option<i64>> = BTreeMap::new();
    let mut system_types: BTreeMap<u64, Option<SystemType>> = BTreeMap::new();
    // Tracker: B79.
    // One pass reads the instances, their symbols, the segments and every
    // family:
    // which families the symbols name is known only once they are read, and
    // a second pass over the partitions costs more than decoding the
    // families none names.
    let mut selected: BTreeSet<u64> = instances.values().copied().collect();
    selected.extend(instances.keys().copied());
    selected.extend(segments.iter().copied());
    let options = native_document::Options {
        selected_ids: selected,
        selected_classes: [
            "Family",
            "FamilySymbol",
            "RbsHvacSystem",
            "RbsPipingSystem",
            "RbsElectricalSystem",
            "RbsHvacSystemType",
            "RbsPipingSystemType",
        ]
        .map(String::from)
        .into(),
        // Revit 2015 to 2027 (RE-371): measured on Autodesk's MEP samples of
        // 2015 and 2019 against the same projects saved by 2024.
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let id = record.identity.element_id;
        match record.class_name.as_deref() {
            Some("FamilySymbol") => {
                let Some(root) = graph.objects.first() else {
                    return Ok(());
                };
                let entries: Vec<&crate::graph_value::Fv> = root
                    .fields
                    .get("m_arrConnectorData")
                    .and_then(|entries| entries.as_array())
                    .into_iter()
                    .flatten()
                    .collect();
                let indices: Vec<i64> = entries
                    .iter()
                    .filter_map(|entry| entry.get("m_index")?.as_i64())
                    .collect();
                let symbol_frames: BTreeMap<i64, ConnectorFrame> = entries
                    .iter()
                    .filter_map(|entry| {
                        let index = entry.get("m_index")?.as_i64()?;
                        Some((index, connector_frame(entry.get("m_trf")?)?))
                    })
                    .collect();
                if !symbol_frames.is_empty() {
                    frames.insert(id, symbol_frames);
                }
                if let (false, Some(family)) = (
                    indices.is_empty(),
                    root.fields.get("m_familyId").and_then(element_id),
                ) {
                    connectors.insert(id, (family, indices));
                }
            }
            Some("Family") => {
                let domains = cells.entry(id).or_default();
                for object in graph
                    .objects
                    .iter()
                    .filter(|object| object.class_name == "ConnectorDataCell")
                {
                    let value = |name: &str| object.fields.get(name).and_then(|v| v.as_i64());
                    if let (Some(index), Some(domain)) = (value("m_index"), value("m_domain")) {
                        domains.insert(index, domain);
                    }
                }
                family_values.insert(id, family_connector_values(graph));
            }
            Some("RbsPipingSystem") => {
                agree(
                    &mut system_records,
                    id,
                    flow_system(graph, FlowRecordFamily::Piping),
                );
            }
            Some("RbsElectricalSystem") => {
                agree(&mut system_records, id, circuit(graph, id));
            }
            Some("RbsHvacSystemType" | "RbsPipingSystemType") => {
                agree(&mut system_types, id, Some(system_type(graph)));
            }
            Some("RbsHvacSystem") => {
                agree(
                    &mut system_records,
                    id,
                    flow_system(graph, FlowRecordFamily::Hvac),
                );
                let state = graph
                    .objects
                    .first()
                    .and_then(|root| root.fields.get("m_systemState")?.as_i64());
                agree(&mut system_states, id, state);
            }
            Some("FamilyInstance") if instances.contains_key(&id) => {
                calculated.insert(id, calculations(graph));
                // The symbol that draws the instance (RE-215), whose
                // connectors are where the instance's are.
                if let Some(symbol) = graph
                    .objects
                    .iter()
                    .find(|object| object.class_name == "InstanceInfo")
                    .and_then(|object| object.fields.get("m_symbolId"))
                    .and_then(element_id)
                {
                    drawn_by.insert(id, symbol);
                }
            }
            _ if segments.contains(&id) => {
                for (index, calculation) in calculations(graph) {
                    segment_calculations.insert((id, index), calculation);
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    flows.to_calculate = system_states
        .iter()
        .filter(|(_, state)| state.is_some_and(|state| state & FLOW_TO_CALCULATE != 0))
        .filter_map(|(&id, _)| i64::try_from(id).ok())
        .collect();
    flows.flowing = calculated
        .values()
        .flat_map(|by_index| by_index.values())
        .chain(segment_calculations.values())
        .filter(|calculation| calculation.flows == Some(true))
        .filter_map(|calculation| calculation.system)
        .collect();
    for calculation in segment_calculations.values_mut() {
        if flows.still(calculation) {
            calculation.direction = Some(0);
        }
    }
    let instance_ports = instances
        .iter()
        .filter_map(|(&instance, symbol)| {
            let (family, indices) = connectors.get(symbol)?;
            let domains = cells.get(family)?;
            let values = family_values.get(family);
            let calculations = calculated.get(&instance);
            let drawn_frames = drawn_by
                .get(&instance)
                .and_then(|symbol| frames.get(symbol));
            let ports: Vec<InstancePort> = indices
                .iter()
                .filter_map(|&index| {
                    let domain = *domains.get(&index)?;
                    let carrier = domain == CABLE_CARRIER_DOMAIN && carriers.contains(&instance);
                    (PORT_DOMAINS.contains(&domain) || carrier).then_some(())?;
                    let index_u32 = u32::try_from(index).ok()?;
                    let calculation = calculations
                        .and_then(|c| c.get(&index_u32).copied())
                        .unwrap_or_default();
                    let value = values.and_then(|v| v.get(&index).copied());
                    let system_type = match domain {
                        ELECTRICAL_DOMAIN => value.and_then(electrical_system_of),
                        CABLE_CARRIER_DOMAIN => Some(CABLE_CARRIER_SYSTEM),
                        _ => calculation.system_type.and_then(distribution_system_of),
                    };
                    Some(InstancePort {
                        index: index_u32,
                        domain,
                        flow_direction: port_flow_direction(
                            domain,
                            value,
                            calculation.direction,
                            flows.still(&calculation),
                        ),
                        system_type,
                        frame: drawn_frames.and_then(|f| f.get(&index)).copied(),
                    })
                })
                .collect();
            (!ports.is_empty()).then_some((instance, ports))
        })
        .collect();
    let mut systems: BTreeMap<u64, MepSystem> = system_records
        .iter()
        .filter_map(|(&id, record)| {
            let system = match record.as_ref()? {
                SystemRecord::Flow {
                    family,
                    name,
                    type_id,
                } => {
                    let (type_name, classification, abbreviation) = type_id
                        .and_then(|type_id| system_types.get(&type_id).cloned().flatten())
                        .unwrap_or_default();
                    let domain = property_set_domain(*family, classification);
                    MepSystem {
                        domain,
                        name: name.clone(),
                        type_name,
                        abbreviation,
                        classification,
                        predefined_type: classification.and_then(system_class_of),
                        ..MepSystem::default()
                    }
                }
                SystemRecord::Circuit {
                    name,
                    kind,
                    members,
                } => MepSystem {
                    domain: MepSystemDomain::ElectricalCircuit,
                    name: name.clone(),
                    predefined_type: (*kind == Some(POWER_CIRCUIT)).then_some("ELECTRICAL"),
                    members: members.clone(),
                    ..MepSystem::default()
                },
            };
            Some((id, system))
        })
        .collect();
    let of_instances = calculated.iter().flat_map(|(&element, by_index)| {
        by_index
            .iter()
            .map(move |(&index, calculation)| ((element, index), calculation.system))
    });
    let of_segments = segment_calculations
        .iter()
        .map(|(&connector, calculation)| (connector, calculation.system));
    for ((element, index), system) in of_instances.chain(of_segments) {
        let Some(id) = system.and_then(|system| u64::try_from(system).ok()) else {
            continue;
        };
        // A circuit's members are the ones its own record names.
        if let Some(Some(SystemRecord::Flow { .. })) = system_records.get(&id) {
            let system = systems.entry(id).or_default();
            system.members.insert(element);
            system.ports.insert((element, index));
        }
    }
    Ok(ConnectorPorts {
        instances: instance_ports,
        segments: segment_calculations,
        systems,
    })
}

/// Every join the connectors of `instances` (family instances' ElementIds)
/// list (RE-171), one per connector and element joined to it, sorted. Errs
/// where the native record path does not read the file's release (2015 to
/// 2027).
pub fn family_instance_joins(
    rf: &mut RevitFile,
    instances: &BTreeSet<u64>,
) -> anyhow::Result<Vec<ConnectorPair>> {
    let mut joins = BTreeSet::new();
    if instances.is_empty() {
        return Ok(Vec::new());
    }
    let options = native_document::Options {
        selected_ids: instances.clone(),
        // Revit 2015 to 2027 (RE-371), as [`connector_ports`].
        releases: native_document::NATIVE_RELEASES,
        ..native_document::Options::default()
    };
    native_document::extract_graphs(rf, &options, |record| {
        let Some(graph) = record.graph.as_ref() else {
            return Ok(());
        };
        let index_of = |value: Option<&crate::graph_value::Fv>| {
            value
                .and_then(|index| index.as_u64())
                .and_then(|index| u32::try_from(index).ok())
        };
        for connector in graph
            .objects
            .iter()
            .filter(|object| object.class_name == "Connector")
        {
            let Some(index) = index_of(connector.fields.get("m_nIndex")) else {
                continue;
            };
            for reference in connector
                .fields
                .get("m_arrRefs")
                .and_then(|references| references.as_array())
                .into_iter()
                .flatten()
            {
                if reference.get("m_connType").and_then(|kind| kind.as_u64()) != Some(JOIN) {
                    continue;
                }
                if let (Some(other), Some(other_index)) = (
                    reference.get("m_id").and_then(element_id),
                    index_of(reference.get("m_nIndex")),
                ) {
                    joins.insert(ConnectorPair {
                        element: record.identity.element_id,
                        index,
                        other,
                        other_index,
                    });
                }
            }
        }
        Ok(())
    })?;
    Ok(joins.into_iter().collect())
}
