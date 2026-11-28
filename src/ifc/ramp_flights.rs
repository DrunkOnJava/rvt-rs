//! A ramp Revit's export writes as a container (#2007): an `IfcRamp` with no
//! body of its own, whose parts are one `IfcRampFlight` that carries the body
//! and the railings the ramp generated.
//!
//! `revit-ifc` (CLEANROOM.md source 5; read and cited, no code copied) writes a
//! ramp through `StairsExporter.ExportLegacyStairOrRampAsContainer` first: one
//! `IfcRampFlight` per run the native `GetLegacyStairOrRampComponents` gives
//! geometry for, each with the GlobalId of the hash key
//! `<ramp's GlobalId>Sub-element:Flight:0Run:<run>` (`GUIDUtil.CreateGUIDString`).
//! Which ramps are containers is read from their records
//! ([`crate::native_stairs::RailingRecords::container_ramps`]). Revit's Snowdon
//! Towers export gives both of its flights the ramp's Tag, its name with `:1`,
//! `NOTDEFINED`, the ramp's `ObjectType`, the ramp's material (on Snowdon;
//! rvt-rs reads none on the BIM4LCA ramps) and the body; the container
//! keeps its storey and its property sets and has no body.
//!
//! The flight's own property sets (`Pset_RampFlightCommon` and
//! `Pset_EnvironmentalImpactIndicators`, which on Snowdon both hold one
//! property, `Reference`, the type's name) are not written yet.

use super::IfcModel;
use super::entities::IfcEntity;

/// What [`attach`] did.
#[derive(Debug, Default)]
pub(super) struct Report {
    /// Flights written.
    pub written: usize,
    /// Container ramps given none: no body, no Revit GlobalId, or pieces,
    /// a layer usage or opening cuts that would stay with the ramp.
    pub left_out: usize,
}

/// The properties of the ramp's own record set that describe its body, which
/// moves to the flight.
const BODY_PROPERTIES: [&str; 2] = ["BodySource", "ProfileResolved"];

/// The hash key of a ramp's first flight, as `revit-ifc` makes it.
const FLIGHT_KEY: &str = "Sub-element:Flight:0Run:0";

/// Give each of `model.container_ramps` that has a body and a Revit GlobalId
/// one `IfcRampFlight` that takes its body and materials, placed where the ramp
/// is, and make it the ramp's first part.
pub(super) fn attach(model: &mut IfcModel) -> Report {
    let ramps: Vec<usize> = model.container_ramps.iter().copied().collect();
    let mut report = Report::default();
    for ramp in ramps {
        let Some(ramp_global_id) = model.global_ids.elements.get(&ramp).cloned() else {
            report.left_out += 1;
            continue;
        };
        // These are keyed by the ramp's index and would not follow its body to
        // the flight; no ramp measured has any.
        if model.body_pieces.contains_key(&ramp)
            || model.material_layer_usages.contains_key(&ramp)
            || model.opening_cuts.contains_key(&ramp)
        {
            report.left_out += 1;
            continue;
        }
        let Some(IfcEntity::BuildingElement {
            ifc_type,
            name,
            type_guid,
            material_index,
            property_set,
            location_feet,
            rotation_radians,
            extrusion,
            material_layer_set_index,
            material_profile_set_index,
            solid_shape,
            representation_map_index,
            ..
        }) = model.entities.get_mut(ramp)
        else {
            report.left_out += 1;
            continue;
        };
        let has_body =
            extrusion.is_some() || solid_shape.is_some() || representation_map_index.is_some();
        if ifc_type != "IFCRAMP" || !has_body {
            report.left_out += 1;
            continue;
        }
        let flight = IfcEntity::BuildingElement {
            ifc_type: "IFCRAMPFLIGHT".into(),
            name: format!("{name}:1"),
            type_guid: type_guid.clone(),
            predefined_type: Some("NOTDEFINED".into()),
            storey_index: None,
            material_index: material_index.take(),
            property_set: property_set.clone(),
            location_feet: *location_feet,
            rotation_radians: *rotation_radians,
            extrusion: extrusion.take(),
            host_element_index: None,
            material_layer_set_index: material_layer_set_index.take(),
            material_profile_set_index: material_profile_set_index.take(),
            solid_shape: solid_shape.take(),
            representation_map_index: representation_map_index.take(),
        };
        // The flight carries the ramp's own record set (its family and type,
        // which `ObjectType` is written from, as Revit's export gives the flight
        // its ramp's; and where its body came from), and the bodiless ramp no
        // longer says where a body came from.
        if let Some(set) = property_set.as_mut() {
            set.properties
                .retain(|p| !BODY_PROPERTIES.contains(&p.name.as_str()));
        }
        let flight_index = model.entities.len();
        model.entities.push(flight);
        model.global_ids.elements.insert(
            flight_index,
            crate::revit_global_ids::hashed_global_id(&format!("{ramp_global_id}{FLIGHT_KEY}")),
        );
        let aggregate = model.entities.iter_mut().find_map(|entity| match entity {
            IfcEntity::Aggregate { whole, parts } if *whole == ramp => Some(parts),
            _ => None,
        });
        match aggregate {
            Some(parts) => parts.insert(0, flight_index),
            None => model.entities.push(IfcEntity::Aggregate {
                whole: ramp,
                parts: vec![flight_index],
            }),
        }
        report.written += 1;
    }
    report
}
