//! RE-520: a wall of one layer stands where the mesh Revit saved for it does.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>)
//! has walls that rvt-rs drew past the walls they join, by up to 0.94 ft, and
//! walls whose base Revit cuts away, by up to 6.89 ft. The boxes below are
//! Revit's own, in feet, read from the bodies of its IFC4 export.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::saved_meshes::{BODY_ENDS_SOURCE_PROPERTY, SAVED_MESH_BODY_SOURCE};
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// (ElementId, lowest corner, highest corner) of Revit's bodies.
const REVIT_WALLS: [(&str, [f64; 3], [f64; 3]); 4] = [
    // An end 0.94 ft past the wall it joins.
    (
        "1391674",
        [-79.7417, 46.7882, 170.6037],
        [-79.0856, 60.8302, 180.2165],
    ),
    // An end 0.82 ft past.
    (
        "1550786",
        [-86.7138, 66.9982, 190.3871],
        [-81.3004, 67.6543, 200.5577],
    ),
    // A base 6.89 ft too low.
    (
        "1695217",
        [-86.7138, 60.8302, 187.1063],
        [-81.3004, 61.4864, 190.3871],
    ),
    // An end 0.89 ft past, and a base 0.43 ft too low.
    (
        "1445916",
        [-114.0921, 66.9982, 180.2165],
        [-103.9798, 67.6543, 189.0912],
    ),
];

#[test]
fn nordic_housing_concrete_one_layer_walls_stand_where_revits_do() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt");
    if !path.exists() {
        eprintln!("skipping: model absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    for (id, revit_low, revit_high) in REVIT_WALLS {
        let wall = model
            .entities
            .iter()
            .find(|entity| {
                matches!(entity, IfcEntity::BuildingElement { type_guid: Some(tag), .. } if tag == id)
            })
            .unwrap_or_else(|| panic!("wall {id} is exported"));
        let IfcEntity::BuildingElement {
            location_feet,
            rotation_radians,
            property_set: Some(set),
            ..
        } = wall
        else {
            panic!("wall {id} has its record's properties");
        };
        assert!(
            set.properties.iter().any(|property| {
                [BODY_ENDS_SOURCE_PROPERTY, "BodySource"].contains(&property.name.as_str())
                    && matches!(&property.value, PropertyValue::Text(text)
                        if text == SAVED_MESH_BODY_SOURCE)
            }),
            "wall {id} says that its ends, or its body, are the mesh's"
        );
        let placement = Placement::new(*location_feet, *rotation_radians);
        let mesh = element_body(wall, &model.representation_maps)
            .and_then(body_mesh)
            .unwrap_or_else(|| panic!("wall {id} has a body"));
        for axis in 0..3 {
            let (low, high) = mesh
                .vertices
                .iter()
                .map(|p| placement.apply(*p)[axis])
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                    (low.min(v), high.max(v))
                });
            assert!(
                (low - revit_low[axis]).abs() < 1e-3 && (high - revit_high[axis]).abs() < 1e-3,
                "wall {id}, axis {axis}: {low:.4} to {high:.4}, Revit's {:.4} to {:.4}",
                revit_low[axis],
                revit_high[axis]
            );
        }
    }
}
