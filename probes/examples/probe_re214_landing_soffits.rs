//! Emit stair part placement, ownership and triangles for the public RE-214 replay.

use rvt::{
    RevitFile,
    ifc::{
        ExportKind, ExportOptions, ExportQualityMode, SavedMeshChoice,
        body_geometry::{Placement, body_mesh, element_body},
        entities::{IfcEntity, PropertyValue},
        run_export_with_limits,
    },
    walker::WalkerLimits,
};
use std::collections::BTreeMap;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = std::env::args_os().nth(1).expect("public model path");
    let mut file = RevitFile::open_with_limits(source, rvt::cli::open_limits(None, None, true))?;
    let run = run_export_with_limits(
        &mut file,
        &ExportOptions::default()
            .with_kind(ExportKind::Document)
            .with_mode(ExportQualityMode::Scaffold)
            .with_saved_meshes(SavedMeshChoice::Off),
        WalkerLimits::default(),
    )?;
    assert!(run.unread.is_empty());
    let entities = &run.model.entities;
    let mut parents = BTreeMap::new();
    for entity in entities {
        let IfcEntity::Aggregate { whole, parts } = entity else {
            continue;
        };
        let Some(IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(owner),
            ..
        }) = entities.get(*whole)
        else {
            continue;
        };
        if ifc_type != "IFCSTAIR" {
            continue;
        }
        for part in parts {
            assert!(parents.insert(*part, owner.clone()).is_none());
        }
    }
    for (index, entity) in entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            type_guid: Some(id),
            property_set: Some(set),
            location_feet,
            rotation_radians,
            ifc_type,
            ..
        } = entity
        else {
            continue;
        };
        let Some(source) = set
            .properties
            .iter()
            .find_map(|p| match (&*p.name, &p.value) {
                ("BodySource", PropertyValue::Text(s)) => Some(s),
                _ => None,
            })
        else {
            continue;
        };
        if ifc_type != "IFCSTAIRFLIGHT"
            && !matches!(
                source.as_str(),
                "partition_landing_slab" | "native_landing_soffit_join"
            )
        {
            continue;
        }
        let body = element_body(entity, &run.model.representation_maps).expect("part body");
        let mesh = body_mesh(body).expect("part mesh");
        let placement = Placement::new(*location_feet, *rotation_radians);
        let positions: Vec<_> = mesh
            .vertices
            .into_iter()
            .map(|p| placement.apply(p))
            .collect();
        println!(
            "{}",
            serde_json::json!({"id":id,"kind":ifc_type,"source":source,"parent":parents.get(&index),"globalId":run.model.global_ids.elements.get(&index),
            "positions":positions,"triangles":mesh.triangles})
        );
    }
    Ok(())
}
