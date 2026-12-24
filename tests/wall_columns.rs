//! RE-522: a wall stops at a column its own record is cut by.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Office_Concrete_BuildingPermit.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>)
//! has walls that rvt-rs drew through the columns joined to them. The boxes and
//! volumes below are Revit's own, in feet, read from the bodies of its IFC4
//! export. None of the four walls has a door or window.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// (ElementId, lowest corner, highest corner, volume) of Revit's bodies.
const REVIT_WALLS: [(&str, [f64; 3], [f64; 3], f64); 4] = [
    // Two walls a column stands in: their boxes were right, their volumes 15 and
    // 8 cubic feet too much.
    (
        "1746099",
        [220.8947, 14.2717, 195.8661],
        [221.3868, 73.3268, 207.3491],
        318.8914,
    ),
    (
        "1445086",
        [259.7726, 33.9567, 182.0866],
        [279.9498, 34.4488, 194.3898],
        114.2209,
    ),
    // Two that end at a column, and ran 1.31 ft into it.
    (
        "1795193",
        [220.8947, 15.5840, 208.8255],
        [221.3868, 73.3268, 220.3084],
        311.4754,
    ),
    (
        "2500585",
        [182.0692, 63.4318, 221.7848],
        [182.4563, 73.3268, 234.4816],
        48.6384,
    ),
];

#[test]
fn nordic_office_concrete_walls_stop_at_the_columns_that_cut_them() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_BuildingPermit.rvt");
    if !path.exists() {
        eprintln!("skipping: model absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    for (id, revit_low, revit_high, revit_volume) in REVIT_WALLS {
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
        let says = |name: &str, value: &str| {
            set.properties.iter().any(|property| {
                property.name == name
                    && matches!(&property.value, PropertyValue::Text(text) if value.is_empty() || text == value)
            })
        };
        assert!(
            says("BodyCutSource", "") || says("BodySource", "saved_graphics_mesh"),
            "wall {id} says that something is cut from it, or is the shape Revit saved for it"
        );
        let placement = Placement::new(*location_feet, *rotation_radians);
        let mesh = element_body(wall, &model.representation_maps)
            .and_then(body_mesh)
            .unwrap_or_else(|| panic!("wall {id} has a body"));
        let points: Vec<[f64; 3]> = mesh.vertices.iter().map(|p| placement.apply(*p)).collect();
        for axis in 0..3 {
            let (low, high) = points
                .iter()
                .map(|p| p[axis])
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
        // A saved shape has each face from both sides, first as it was saved.
        let mut seen = BTreeSet::new();
        let volume = mesh
            .triangles
            .iter()
            .filter(|corners| {
                let mut face = **corners;
                face.sort_unstable();
                seen.insert(face)
            })
            .map(|corners| {
                let [a, b, c] = corners.map(|i| {
                    let p = points[i as usize];
                    [0, 1, 2].map(|axis| p[axis] - points[0][axis])
                });
                (a[0] * (b[1] * c[2] - b[2] * c[1])
                    + a[1] * (b[2] * c[0] - b[0] * c[2])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .sum::<f64>()
            .abs();
        assert!(
            (volume - revit_volume).abs() < 1e-3 * revit_volume,
            "wall {id}: {volume:.4} cubic feet, Revit's {revit_volume:.4}"
        );
    }
}
