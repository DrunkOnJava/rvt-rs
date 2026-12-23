//! RE-521: where two layered walls make a corner, each layer ends where Revit ends it.
//! RE-556: so does a wall at a join that leaves a wall out, at every height.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Office_Concrete_BuildingPermit.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>).
//! The boxes and volumes below are Revit's own, in feet, read from the bodies of its
//! IFC4 export. None of the walls has a door or window.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// (ElementId, lowest corner, highest corner, volume) of Revit's bodies.
const REVIT_WALLS: [(&str, [f64; 3], [f64; 3], f64); 7] = [
    // Two walls of different layers at one corner: one was drawn 10 cubic feet too
    // small and the other as much too large.
    (
        "1630903",
        [300.2910, 59.8487, 235.9580],
        [301.8166, 76.0335, 249.0814],
        304.1822,
    ),
    (
        "3054557",
        [300.2910, 54.2979, 235.9580],
        [301.8166, 59.8487, 249.0814],
        101.0960,
    ),
    // A partition that stops at another.
    (
        "3123953",
        [319.9760, 42.9621, 221.7848],
        [322.8861, 43.2902, 234.2520],
        11.0165,
    ),
    // One that goes on above its partner, where its end is flat.
    (
        "3128241",
        [299.3067, 42.9621, 221.7848],
        [299.6348, 54.9114, 234.4816],
        48.5821,
    ),
    // Its join leaves a wall out. It's flat as high as that one stands, and layered in the
    // 0.16 ft above it.
    (
        "2500674",
        [208.6801, 63.1299, 221.7848],
        [209.0672, 74.6391, 234.6457],
        55.8081,
    ),
    // Two whose join leaves a wall out too, flat at the near face of the wall across them.
    (
        "2883991",
        [138.3815, 54.9541, 208.8255],
        [138.7096, 57.9068, 220.3084],
        10.8654,
    ),
    (
        "3119279",
        [162.4957, 37.0735, 182.0866],
        [173.3225, 37.4016, 194.3898],
        43.7019,
    ),
];

#[test]
fn nordic_office_concrete_layered_walls_end_as_revits_at_their_corners() {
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
            ..
        } = wall
        else {
            panic!("wall {id} is a building element");
        };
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
        let volume = mesh
            .triangles
            .iter()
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
