//! Legacy sketched stair flights (#2559, slice 3): an `IfcStair` per storey that
//! Revit's export writes with two `IfcStairFlight` children, one per flight run
//! of the stair symbol.
//!
//! A legacy stair's saved drawing is one symbol instance per storey, and the
//! storey-split pass ([`super::saved_meshes`]) turns that into one `IfcStair`
//! per storey. Revit's own export gives every such stair its runs as parts:
//! for the 2019 RAC sample staircase that is two flights per storey stair plus
//! a landing slab, two stringers and the railings. This module adds the two
//! flights from the legacy stair symbol's own run/tread records
//! (`StairsSym.m_stairsRunInfoArr` / `m_stairsTreadInfoArr`), without saved
//! geometry:
//!
//! * each `StairsRunInfo` with `m_runType == 0` is a flight run; the landing run
//!   (`m_runType == 1`) is left to the landing pass;
//! * the run's `m_startLineEnds` give its width and across direction, and its
//!   treads (`StairsTreadInfo`, grouped by `m_runNum`) give the going, the
//!   rise and the plan extent; the run direction is the direction of the
//!   treads' origins, which handles switchback stairs whose second flight runs
//!   the other way;
//! * the symbol's tread and riser geometry is rebuilt as boxes: treads are
//!   `tread depth x stair width x 50 mm` slabs at the tread origins, risers are
//!   6 mm front plates one riser height high. The lowest flight carries a riser
//!   per tread plus the one up to the landing; every later flight one per
//!   tread, which is also the count Revit's export states.
//!
//! Flights are written in the stair's rvt-rs local frame: their raw `StairsSym`
//! vertices are translated by `-location_feet` and turned by
//! `-rotation_radians`, the same convention
//! [`super::saved_meshes::local_mesh`] uses for the stair body. That conversion
//! is taken from the original stair before the storey split, so the original
//! and its storey copies carry the same local geometry at their own placements.
//! They are *not* contained in a storey: they hang off the stair through
//! `IfcRelAggregates`, as Revit's export writes them. Names are the stair's
//! name with `:1`, `:2`, … The properties are the stair's own record set plus
//! `Pset_StairFlightCommon` with `Reference`, `NumberOfRiser`, `NumberOfTreads`,
//! `RiserHeight` and `TreadLength`. No quantities are written: Revit's export
//! writes no `Qto_StairFlightBaseQuantities` for these flights.
//!
//! Not covered here: the landing slab, the stringers and the railings of the
//! stair. An assembled (post-2021) stair is untouched: its flights already come
//! from the native stair passes.

use std::collections::{BTreeMap, BTreeSet};

use super::IfcModel;
use super::StairFlightMeasures;
use super::entities::{BrepTriangle, IfcEntity, Property, PropertySet, PropertyValue, SolidShape};
use super::saved_meshes::local_points;
use crate::RevitFile;
use crate::native_document::{self, NATIVE_RELEASES, Options};

/// What [`attach`] did.
#[derive(Debug, Default)]
pub(super) struct Report {
    /// Stairs that received flights.
    pub stairs: usize,
    /// Flights written.
    pub written: usize,
    /// Stair entities of the model left without flights (no placement, already
    /// carried by parts, a name that is not the stair's, or no readable run).
    pub left_out: usize,
}

/// The flights read from the legacy stair symbols, by the stair's ElementId
/// (its IFC `Tag`; a storey copy shares its original's Tag).
#[derive(Debug)]
pub(super) struct LegacyStairFlights {
    flights: BTreeMap<u64, Vec<Flight>>,
}

/// One legacy stair flight, in the stair's rvt-rs local frame (not raw
/// `StairsSym` coordinates).
#[derive(Debug, Clone)]
struct Flight {
    risers: u32,
    treads: u32,
    riser_height_feet: f64,
    tread_length_feet: f64,
    vertices_feet: Vec<[f64; 3]>,
    triangles: Vec<BrepTriangle>,
}

/// A tread slab's thickness, feet: 50 mm, the sample stair type's tread
/// thickness (`踏板厚度`) and the depth of Revit's first-flight box extrusions.
const TREAD_THICKNESS_FEET: f64 = 50.0 / 304.8;
/// A riser plate's thickness, feet: 6 mm (`踢面厚度`).
const RISER_THICKNESS_FEET: f64 = 6.0 / 304.8;
/// The smallest rise or going accepted for a flight run, feet: a millimetre.
const MIN_FEET: f64 = 1.0 / 304.8;
/// The flight name's property set.
const FLIGHT_COMMON: &str = "Pset_StairFlightCommon";

/// The `Tag`s (ElementIds) of the model's `IFCSTAIR`s.
fn stair_tags(model: &IfcModel) -> BTreeSet<u64> {
    let mut tags = BTreeSet::new();
    for entity in &model.entities {
        if let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        {
            if ifc_type == "IFCSTAIR" {
                if let Ok(id) = tag.parse::<u64>() {
                    tags.insert(id);
                }
            }
        }
    }
    tags
}

/// The placement of the original stair carrying `tag`, in the model before the
/// storey-split pass adds its copies.
fn stair_frame(model: &IfcModel, tag: u64) -> Option<([f64; 3], Option<f64>)> {
    model.entities.iter().find_map(|entity| {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(stair_tag),
            location_feet: Some(location),
            rotation_radians,
            ..
        } = entity
        else {
            return None;
        };
        (ifc_type == "IFCSTAIR" && stair_tag.parse::<u64>().ok() == Some(tag))
            .then_some((*location, *rotation_radians))
    })
}

/// Read the flights of the model's legacy stairs from their `StairsSym`
/// records, while `rf` still holds the partitions' inflated copies (this is
/// called beside the multistory stair read, before the saved-graphics pass).
/// `None` where the model holds no `IFCSTAIR`, the file cannot be read, or no
/// stair has a readable legacy symbol: the stairs then stay as they were.
pub(super) fn read(rf: &mut RevitFile, model: &IfcModel) -> Option<LegacyStairFlights> {
    let wanted = stair_tags(model);
    if wanted.is_empty() {
        return None;
    }
    // The Stairs records name their symbol: m_stairsSymbolId.m_id.m_id.
    let mut symbols: BTreeMap<u64, u64> = BTreeMap::new();
    let read_symbols = native_document::extract(
        rf,
        &Options {
            selected_classes: BTreeSet::from(["Stairs".to_string()]),
            releases: NATIVE_RELEASES,
            ..Default::default()
        },
        |record| {
            let id = record.identity.element_id;
            if wanted.contains(&id) {
                if let Some(graph) = record.graph.as_ref() {
                    for object in &graph.objects {
                        if object.class_name != "Stairs" {
                            continue;
                        }
                        let value = serde_json::to_value(&object.fields)?;
                        if let Some(symbol) = value
                            .pointer("/m_stairsSymbolId/m_id/m_id")
                            .and_then(|v| v.as_u64())
                        {
                            symbols.insert(id, symbol);
                            break;
                        }
                    }
                }
            }
            Ok(())
        },
    );
    if read_symbols.is_err() {
        return None;
    }
    let mut by_symbol: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
    for (&stair, &symbol) in &symbols {
        by_symbol.entry(symbol).or_default().push(stair);
    }
    let mut flights: BTreeMap<u64, Vec<Flight>> = BTreeMap::new();
    for (symbol, stairs) in by_symbol {
        let mut found: Option<Vec<Flight>> = None;
        let read_symbol = native_document::extract(
            rf,
            &Options {
                selected_ids: BTreeSet::from([symbol]),
                releases: NATIVE_RELEASES,
                ..Default::default()
            },
            |record| {
                if found.is_some() {
                    return Ok(());
                }
                if record.identity.element_id != symbol {
                    return Ok(());
                }
                if let Some(graph) = record.graph.as_ref() {
                    found = flights_from_graph(graph);
                }
                Ok(())
            },
        );
        if read_symbol.is_err() {
            continue;
        }
        if let Some(found) = found {
            for stair in stairs {
                // Raw symbol vertices belong at the original stair's placement;
                // convert them once to its rvt-rs local frame. Storey copies are
                // made later from the original element and inherit that frame.
                let Some((origin, rotation)) = stair_frame(model, stair) else {
                    continue;
                };
                let local_flights = found
                    .iter()
                    .map(|flight| Flight {
                        vertices_feet: local_points(&flight.vertices_feet, origin, rotation),
                        ..flight.clone()
                    })
                    .collect();
                flights.insert(stair, local_flights);
            }
        }
    }
    if flights.is_empty() {
        return None;
    }
    Some(LegacyStairFlights { flights })
}

/// A number in a decoded field.
fn number(value: &serde_json::Value, key: &str) -> Option<f64> {
    value.get(key)?.as_f64()
}

/// A point in a decoded field: Revit stores it as a plain three-number array.
fn point(value: &serde_json::Value) -> Option<[f64; 3]> {
    let array = value.as_array()?;
    if array.len() < 3 {
        return None;
    }
    let point = [array[0].as_f64()?, array[1].as_f64()?, array[2].as_f64()?];
    point.iter().all(|x| x.is_finite()).then_some(point)
}

/// A run's start or end line: two points.
fn line(value: &serde_json::Value, key: &str) -> Option<[[f64; 3]; 2]> {
    let array = value.get(key)?.as_array()?;
    if array.len() < 2 {
        return None;
    }
    Some([point(&array[0])?, point(&array[1])?])
}

/// The unit horizontal direction from `from` to `to`, if they differ.
fn horizontal(from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let d = [to[0] - from[0], to[1] - from[1], 0.0];
    let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
    if length.is_finite() && length > 1e-6 {
        Some([d[0] / length, d[1] / length, 0.0])
    } else {
        None
    }
}

/// The flights of one legacy symbol's decoded graph.
fn flights_from_graph(graph: &crate::native_parameters::ObjectGraph) -> Option<Vec<Flight>> {
    let mut runs: Vec<serde_json::Value> = Vec::new();
    let mut treads: Vec<serde_json::Value> = Vec::new();
    for object in &graph.objects {
        let Ok(value) = serde_json::to_value(&object.fields) else {
            return None;
        };
        match object.class_name.as_str() {
            "StairsRunInfo" => runs.push(value),
            "StairsTreadInfo" => treads.push(value),
            _ => {}
        }
    }
    if runs.len() < 2 {
        return None;
    }
    // Flight runs, in the symbol's order, with their treads.
    let mut flight_runs: Vec<(usize, Vec<[f64; 3]>, f64)> = Vec::new();
    for (index, run) in runs.iter().enumerate() {
        let kind = number(run, "m_runType").unwrap_or(0.0);
        if kind != 0.0 {
            continue;
        }
        let mut origins = Vec::new();
        let mut depths = Vec::new();
        for tread in &treads {
            if number(tread, "m_runNum") != Some(index as f64) {
                continue;
            }
            let origin = tread.get("m_origin").and_then(point)?;
            let depth = number(tread, "m_actDepth").filter(|d| d.abs() > MIN_FEET)?;
            origins.push(origin);
            depths.push(depth.abs());
        }
        if origins.len() < 2 {
            continue;
        }
        let mean_depth = depths.iter().sum::<f64>() / depths.len() as f64;
        flight_runs.push((index, origins, mean_depth));
    }
    if flight_runs.len() < 2 {
        return None;
    }
    // The lowest flight carries the riser up to the landing as well.
    let lowest = flight_runs
        .iter()
        .enumerate()
        .min_by(|a, b| {
            a.1.1[0][2]
                .partial_cmp(&b.1.1[0][2])
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(index, _)| index)?;
    let mut flights = Vec::with_capacity(flight_runs.len());
    for (slot, (run_index, origins, depth)) in flight_runs.iter().enumerate() {
        let run = &runs[*run_index];
        let start = line(run, "m_startLineEnds")?;
        let across = horizontal(start[0], start[1])?;
        let width = {
            let d = [start[1][0] - start[0][0], start[1][1] - start[0][1]];
            (d[0] * d[0] + d[1] * d[1]).sqrt()
        };
        let along = horizontal(origins[0], origins[1]).or_else(|| {
            let array = run.get("m_runDirProj")?.as_array()?;
            let dx = array.first()?.as_f64()?;
            let dy = array.get(1)?.as_f64()?;
            let length = (dx * dx + dy * dy).sqrt();
            (length > 1e-6).then_some([dx / length, dy / length, 0.0])
        })?;
        // The rise is the typical step between consecutive tread origins.
        let mut steps: Vec<f64> = origins
            .windows(2)
            .map(|pair| pair[1][2] - pair[0][2])
            .filter(|dz| dz.abs() > MIN_FEET)
            .collect();
        if steps.is_empty() {
            return None;
        }
        steps.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let rise = steps[steps.len() / 2].abs();
        let treads = origins.len() as u32;
        let risers = if slot == lowest { treads + 1 } else { treads };
        let mut mesh = Mesh::default();
        let along_offset = |p: [f64; 3]| -> f64 {
            (p[0] - start[0][0]) * along[0] + (p[1] - start[0][1]) * along[1]
        };
        // Treads: from each tread's front edge along the run, its top at the
        // tread origin's height.
        for origin in origins {
            let front = along_offset(*origin);
            mesh.box_between(
                start[0],
                across,
                width,
                along,
                front,
                front + depth,
                origin[2] - TREAD_THICKNESS_FEET,
                origin[2],
            );
        }
        // Risers: a 6 mm plate across the full width at every step edge.
        let first_front = along_offset(origins[0]);
        for k in 0..risers as usize {
            let edge = first_front + k as f64 * depth;
            let top = origins[0][2] + k as f64 * rise;
            let bottom = if k == 0 {
                origins[0][2] - rise
            } else {
                top - rise
            };
            mesh.box_between(
                start[0],
                across,
                width,
                along,
                edge,
                edge + RISER_THICKNESS_FEET,
                bottom,
                top,
            );
        }
        flights.push(Flight {
            risers,
            treads,
            riser_height_feet: rise,
            tread_length_feet: *depth,
            vertices_feet: mesh.vertices,
            triangles: mesh.triangles,
        });
    }
    Some(flights)
}

/// A triangle mesh being built in the stair placement's local frame.
#[derive(Default)]
struct Mesh {
    vertices: Vec<[f64; 3]>,
    triangles: Vec<BrepTriangle>,
}

impl Mesh {
    /// Add the box `base + across * s * width + along * t + z * ez` for
    /// `s in 0..1`, `t in from..to`, `z in z0..z1`.
    #[allow(clippy::too_many_arguments)]
    fn box_between(
        &mut self,
        base: [f64; 3],
        across: [f64; 3],
        width: f64,
        along: [f64; 3],
        from: f64,
        to: f64,
        z0: f64,
        z1: f64,
    ) {
        let start = self.vertices.len() as u32;
        for k in 0..2 {
            for t in 0..2 {
                for s in 0..2 {
                    let at = if t == 0 { from } else { to };
                    let z = if k == 0 { z0 } else { z1 };
                    self.vertices.push([
                        base[0] + across[0] * s as f64 * width + along[0] * at,
                        base[1] + across[1] * s as f64 * width + along[1] * at,
                        z,
                    ]);
                }
            }
        }
        // (s, t, k): index = s + 2 t + 4 k.
        let right_handed = (across[0] * along[1] - across[1] * along[0]) > 0.0;
        let faces: [[u32; 3]; 12] = [
            [0, 2, 3],
            [0, 3, 1],
            [4, 5, 7],
            [4, 7, 6],
            [0, 5, 4],
            [0, 1, 5],
            [2, 6, 7],
            [2, 7, 3],
            [0, 6, 2],
            [0, 4, 6],
            [1, 3, 7],
            [1, 7, 5],
        ];
        for face in faces {
            let (a, b, c) = (face[0] + start, face[1] + start, face[2] + start);
            if right_handed {
                self.triangles.push(BrepTriangle(a, b, c));
            } else {
                self.triangles.push(BrepTriangle(a, c, b));
            }
        }
    }
}

/// The GlobalId key of a flight: distinct from the stair's and stable across
/// runs of the exporter.
fn flight_global_id(stair_global_id: &str, number: usize) -> String {
    crate::revit_global_ids::hashed_global_id(&format!(
        "{stair_global_id}Sub-element:Flight:{}",
        number - 1
    ))
}

/// Give every legacy stair of `model` its flights from `read`, as its
/// `IfcRelAggregates` parts. Called after the storey-split pass, so a stair
/// copied onto another storey (same Tag) gets the same two flights at its own
/// placement, shifted with it. A stair that already owns an aggregate joins
/// it, so the legacy railing split's parts stay in the same decomposition.
pub(super) fn attach(model: &mut IfcModel, read: &LegacyStairFlights) -> Report {
    let mut report = Report::default();
    if read.flights.is_empty() {
        return report;
    }
    // Collect indices first: the loop adds entities.
    let mut todo: Vec<(usize, u64)> = Vec::new();
    for (index, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if ifc_type != "IFCSTAIR" {
            continue;
        }
        let Ok(id) = tag.parse::<u64>() else {
            continue;
        };
        if read.flights.contains_key(&id) {
            todo.push((index, id));
        }
    }
    for (stair, id) in todo {
        let carried_by_other = model.entities.iter().any(|entity| match entity {
            IfcEntity::Aggregate { whole, parts } => *whole != stair && parts.contains(&stair),
            _ => false,
        });
        if carried_by_other {
            report.left_out += 1;
            continue;
        }
        let written = attach_one(model, stair, id, &read.flights[&id]);
        if written > 0 {
            report.stairs += 1;
            report.written += written;
        } else {
            report.left_out += 1;
        }
    }
    report
}

/// Give the stair at `stair` its flights and return how many were written.
fn attach_one(model: &mut IfcModel, stair: usize, tag: u64, flights: &[Flight]) -> usize {
    let Some(stair_global_id) = model.global_ids.elements.get(&stair).cloned() else {
        return 0;
    };
    let Some(stair_entity) = model.entities.get(stair).cloned() else {
        return 0;
    };
    let IfcEntity::BuildingElement {
        ifc_type,
        name,
        type_guid,
        location_feet,
        rotation_radians,
        material_index,
        property_set,
        ..
    } = stair_entity
    else {
        return 0;
    };
    if ifc_type != "IFCSTAIR"
        || type_guid.as_deref().and_then(|t| t.parse::<u64>().ok()) != Some(tag)
    {
        return 0;
    }
    let Some(location) = location_feet else {
        return 0;
    };
    // Revit gives a storey copy the original stair's name; its flights are
    // named after that same stair name with their own ordinal.
    let base_name = name.clone();
    let reference = stair_reference(model, stair);
    let mut added = Vec::new();
    for (slot, flight) in flights.iter().enumerate() {
        let number = slot + 1;
        let flight_name = format!("{base_name}:{number}");
        let global_id = flight_global_id(&stair_global_id, number);
        if model.global_ids.elements.values().any(|g| g == &global_id) {
            return 0;
        }
        let mut sets = Vec::new();
        if let Some(reference) = reference.clone() {
            let mut properties = vec![Property {
                name: "Reference".into(),
                value: reference,
            }];
            properties.push(Property {
                name: "NumberOfRiser".into(),
                value: PropertyValue::Integer(i64::from(flight.risers)),
            });
            properties.push(Property {
                name: "NumberOfTreads".into(),
                value: PropertyValue::Integer(i64::from(flight.treads)),
            });
            properties.push(Property {
                name: "RiserHeight".into(),
                value: PropertyValue::PositiveLengthFeet(flight.riser_height_feet),
            });
            properties.push(Property {
                name: "TreadLength".into(),
                value: PropertyValue::PositiveLengthFeet(flight.tread_length_feet),
            });
            sets.push(PropertySet {
                name: FLIGHT_COMMON.into(),
                properties,
            });
        }
        let index = model.entities.len();
        model.entities.push(IfcEntity::BuildingElement {
            ifc_type: "IFCSTAIRFLIGHT".into(),
            name: flight_name,
            type_guid: type_guid.clone(),
            predefined_type: Some("NOTDEFINED".into()),
            storey_index: None,
            material_index,
            property_set: property_set.clone(),
            location_feet: Some(location),
            rotation_radians,
            extrusion: None,
            host_element_index: None,
            material_layer_set_index: None,
            material_profile_set_index: None,
            solid_shape: Some(SolidShape::TriangulatedFaceSet {
                vertices_feet: flight.vertices_feet.clone(),
                triangles: flight.triangles.clone(),
            }),
            representation_map_index: None,
        });
        model.global_ids.elements.insert(index, global_id);
        model.stair_flight_measures.insert(
            index,
            StairFlightMeasures {
                risers: flight.risers,
                treads: flight.treads,
                riser_height_feet: flight.riser_height_feet,
                tread_length_feet: flight.tread_length_feet,
            },
        );
        for set in sets {
            model.entities.push(IfcEntity::ElementPropertySet {
                element: index,
                set,
            });
        }
        added.push(index);
    }
    if added.is_empty() {
        return 0;
    }
    let written = added.len();
    // A stair may already own an aggregate from an earlier pass: the legacy
    // railing split adds the stair's storey railings before this runs. Join
    // that aggregate instead of adding a second one for the same whole.
    if let Some(parts) = model.entities.iter_mut().find_map(|entity| match entity {
        IfcEntity::Aggregate { whole, parts } if *whole == stair => Some(parts),
        _ => None,
    }) {
        parts.extend(added);
    } else {
        model.entities.push(IfcEntity::Aggregate {
            whole: stair,
            parts: added,
        });
    }
    written
}

/// The `Reference` the stair's `Pset_StairCommon` carries, as the identifier
/// (or label/text) property value it is written with.
fn stair_reference(model: &IfcModel, stair: usize) -> Option<PropertyValue> {
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if *element != stair || set.name != "Pset_StairCommon" {
            continue;
        }
        for property in &set.properties {
            if property.name == "Reference" {
                return match &property.value {
                    PropertyValue::Identifier(_)
                    | PropertyValue::Text(_)
                    | PropertyValue::Label(_) => Some(property.value.clone()),
                    _ => None,
                };
            }
        }
    }
    None
}
