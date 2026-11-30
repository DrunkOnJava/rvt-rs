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
//! `NOTDEFINED`, the ramp's `ObjectType`, the ramp's material and the body;
//! the container keeps its storey and its property sets and has no body. The
//! material is the one the ramp's type names
//! ([`crate::native_stairs::RAMP_MATERIAL_PARAMETER`], RE-502), or `<Unnamed>`
//! where the type sets none, which the flight takes with the body.
//!
//! The flight gets the `Reference` sets every element of its entity gets
//! ([`super::export_content::reference_set_kinds`]), each holding the ramp
//! type's name, read from the ramp's own `Pset_RampCommon.Reference` (#2186):
//! on Snowdon, `Pset_RampFlightCommon` and `Pset_EnvironmentalImpactIndicators`,
//! as Revit's export gives them. A ramp with no `Reference` gives its flight
//! none. Its `Qto_RampFlightBaseQuantities.Width` is the ramp's width
//! ([`crate::native_stairs::RAMP_WIDTH_PARAMETER`], [`super::IfcModel::ramp_flight_widths`]);
//! its `NetVolume` is its body's volume where that body is a closed mesh, or
//! one whose openings are too small to move its volume ([`body_volume`]).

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
        move_type_material(model, ramp, flight_index);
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
/// closed mesh's volume ([`super::mesh_volume::closed_mesh_volume`]). The 20
/// flights of the 12 BIM4LCA models are all triangulated face sets, so no
/// other body is measured: an extrusion, a compound or a mesh that does not
/// close gets none (#2186, RE-501 §6).
/// Give `flight` the ramp's place in the constituent set its type's material
/// put it in (RE-82). That set is listed by element when the model is built,
/// so it would otherwise stay with the bodiless ramp, which Revit's export
/// gives no material. A set of one material becomes the flight's own
/// `IfcMaterial`, the form Revit's export gives both of Snowdon's flights
/// (RE-502).
fn move_type_material(model: &mut IfcModel, ramp: usize, flight: usize) {
    let Some(set) = model
        .material_constituent_sets
        .iter()
        .position(|set| set.elements.contains(&ramp))
    else {
        return;
    };
    let only = match model.material_constituent_sets[set]
        .material_indices
        .as_slice()
    {
        [only] => Some(*only),
        _ => None,
    };
    let own = match (only, model.entities.get_mut(flight)) {
        (Some(only), Some(IfcEntity::BuildingElement { material_index, .. }))
            if material_index.is_none() =>
        {
            *material_index = Some(only);
            true
        }
        _ => false,
    };
    let elements = &mut model.material_constituent_sets[set].elements;
    elements.retain(|&element| element != ramp);
    if !own {
        elements.push(flight);
    }
    if elements.is_empty() {
        model.material_constituent_sets.remove(set);
    }
}

fn body_volume(entity: &IfcEntity) -> Option<f64> {
    let IfcEntity::BuildingElement {
        solid_shape: Some(shape),
        representation_map_index: None,
        ..
    } = entity
    else {
        return None;
    };
    let volume = match shape {
        super::entities::SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }
        | super::entities::SolidShape::FacetedBrep {
            vertices_feet,
            triangles,
        } => super::mesh_volume::bounded_open_mesh_volume(vertices_feet, triangles)?,
        _ => return None,
    };
    (volume.is_finite() && volume > 0.0).then_some(volume)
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
