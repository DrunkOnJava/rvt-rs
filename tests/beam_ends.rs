//! RE-517 (#1839): a beam ends where the mesh Revit saved for it ends, cut
//! back at its joins as Revit's own export draws it.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>)
//! has a beam, 1913851, whose location line is 7.6 ft longer than the beam: it
//! runs on past the elements it joins at both ends. Revit's own IFC4 export
//! draws it between the two values of X below, in feet, read from its body;
//! before RE-517 rvt-rs drew it along the whole line.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::{IfcEntity, PropertyValue, SolidShape};
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

const BEAM: &str = "1913851";
/// Where Revit's body starts and ends, along X, and its faces across.
const REVIT_X: [f64; 2] = [-114.0921, -95.4579];
const REVIT_Y: [f64; 2] = [66.9982, 67.6543];

#[test]
fn nordic_housing_concrete_beam_ends_are_revits() {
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
    let beam = model
        .entities
        .iter()
        .find(|entity| {
            matches!(entity, IfcEntity::BuildingElement { type_guid: Some(tag), .. } if tag == BEAM)
        })
        .expect("the beam is exported");
    let IfcEntity::BuildingElement {
        location_feet,
        rotation_radians,
        solid_shape,
        property_set: Some(set),
        ..
    } = beam
    else {
        panic!("the beam has its record's properties");
    };
    // It stays a section extruded along its line, and says where its ends are
    // from.
    assert!(matches!(
        solid_shape,
        Some(SolidShape::PlacedExtrusion { .. })
    ));
    assert!(set.properties.iter().any(|property| {
        property.name == rvt::ifc::saved_meshes::BODY_ENDS_SOURCE_PROPERTY
            && matches!(&property.value, PropertyValue::Text(text)
                if text == rvt::ifc::saved_meshes::SAVED_MESH_BODY_SOURCE)
    }));
    let placement = Placement::new(*location_feet, *rotation_radians);
    let mesh = element_body(beam, &model.representation_maps)
        .and_then(body_mesh)
        .expect("a body");
    let corners: Vec<[f64; 3]> = mesh.vertices.iter().map(|p| placement.apply(*p)).collect();
    for (axis, revit) in [(0, REVIT_X), (1, REVIT_Y)] {
        let (low, high) = corners
            .iter()
            .map(|p| p[axis])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), v| {
                (low.min(v), high.max(v))
            });
        assert!(
            (low - revit[0]).abs() < 1e-3 && (high - revit[1]).abs() < 1e-3,
            "axis {axis}: {low:.4} to {high:.4}, Revit's {revit:?}"
        );
    }
}
