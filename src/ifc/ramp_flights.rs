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
//! The flight gets the `Reference` sets every element of its entity gets
//! ([`super::export_content::reference_set_kinds`]), each holding the ramp
//! type's name, read from the ramp's own `Pset_RampCommon.Reference` (#2186):
//! on Snowdon, `Pset_RampFlightCommon` and `Pset_EnvironmentalImpactIndicators`,
//! as Revit's export gives them. A ramp with no `Reference` gives its flight
//! none. Its `Qto_RampFlightBaseQuantities.Width` is the ramp's width
//! ([`crate::native_stairs::RAMP_WIDTH_PARAMETER`], [`super::IfcModel::ramp_flight_widths`]);
//! its `NetVolume` is its body's volume ([`body_volume`]). Snowdon's flight
//! material is not written yet.

use super::IfcModel;
use super::entities::{IfcEntity, PropertyValue};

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
        let type_name = ramp_reference(model, ramp);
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
        if let Some(type_name) = type_name {
            let kinds = super::export_content::reference_set_kinds("IFCRAMPFLIGHT", None);
            for set in super::export_content::reference_property_sets(&kinds, &type_name) {
                model.entities.push(IfcEntity::ElementPropertySet {
                    element: flight_index,
                    set,
                });
            }
        }
        let mut quantities = Vec::new();
        if let Some(width) = model.ramp_flight_widths.get(&ramp).copied() {
            quantities.push(super::entities::Property {
                name: "Width".into(),
                value: PropertyValue::PositiveLengthFeet(width),
            });
        }
        if let Some(volume) = body_volume(&model.entities[flight_index]) {
            quantities.push(super::entities::Property {
                name: "NetVolume".into(),
                value: PropertyValue::VolumeCubicFeet(volume),
            });
        }
        if !quantities.is_empty() {
            model.entities.push(IfcEntity::ElementPropertySet {
                element: flight_index,
                set: super::entities::PropertySet {
                    name: RAMP_FLIGHT_QUANTITIES.into(),
                    properties: quantities,
                },
            });
        }
        report.written += 1;
    }
    report
}

/// The volume, cubic feet, of a flight's body, as revit-ifc takes the flight's
/// `NetVolume` from its solid when no parameter is mapped
/// (`RampExporter.CreateQuantitySetRampFlight`, CLEANROOM.md source 5): a
/// closed mesh's volume ([`super::mesh_volume::closed_mesh_volume`]), a
/// rectangular extrusion's width times depth times height, and a compound's
/// sum. None for any other body, an extrusion of another profile, or a mesh
/// that does not close, so nothing is guessed (#2186).
fn body_volume(entity: &IfcEntity) -> Option<f64> {
    let IfcEntity::BuildingElement {
        extrusion,
        solid_shape,
        representation_map_index,
        ..
    } = entity
    else {
        return None;
    };
    if representation_map_index.is_some() {
        return None;
    }
    let volume = match (solid_shape, extrusion) {
        (Some(shape), _) => shape_volume(shape)?,
        (None, Some(body)) => extrusion_volume(body)?,
        (None, None) => return None,
    };
    (volume.is_finite() && volume > 0.0).then_some(volume)
}

fn shape_volume(shape: &super::entities::SolidShape) -> Option<f64> {
    use super::entities::SolidShape;
    match shape {
        SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }
        | SolidShape::FacetedBrep {
            vertices_feet,
            triangles,
        } => super::mesh_volume::closed_mesh_volume(vertices_feet, triangles),
        SolidShape::ExtrudedArea(body) => extrusion_volume(body),
        SolidShape::Compound(parts) => parts.iter().map(shape_volume).sum(),
        _ => None,
    }
}

fn extrusion_volume(body: &super::entities::Extrusion) -> Option<f64> {
    body.profile_override
        .is_none()
        .then_some(body.width_feet * body.depth_feet * body.height_feet)
}

/// The quantity set Revit's export writes on a ramp flight (#2186).
const RAMP_FLIGHT_QUANTITIES: &str = "Qto_RampFlightBaseQuantities";

/// The type name the ramp's `Pset_RampCommon.Reference` holds.
fn ramp_reference(model: &IfcModel, ramp: usize) -> Option<String> {
    model.entities.iter().find_map(|entity| match entity {
        IfcEntity::ElementPropertySet { element, set }
            if *element == ramp && set.name == "Pset_RampCommon" =>
        {
            set.properties
                .iter()
                .find(|property| property.name == "Reference")
                .and_then(|property| match &property.value {
                    PropertyValue::Identifier(name)
                    | PropertyValue::Label(name)
                    | PropertyValue::Text(name) => Some(name.clone()),
                    _ => None,
                })
        }
        _ => None,
    })
}
