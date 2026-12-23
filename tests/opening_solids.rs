//! RE-558: a door's or window's opening is the solid that its family cuts out of its wall.
//!
//! In the BIM4LCA / Nordic LCA office (`ARK_NordicLCA_Office_Concrete_As-Built.rvt`, Revit 2024;
//! CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>) the families of
//! these windows and doors cut no outline but a solid, with a step in its sill or beside its
//! frame. The volumes below are those of the openings in Revit's own IFC4 export of the model.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{BrepTriangle, IfcEntity, SolidShape};
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// The ElementId of a window or door, and the volume of its opening in Revit's export, cubic feet.
const REVIT: [(&str, f64); 7] = [
    ("2505091", 91.1450),
    ("2505960", 83.9242),
    ("2874098", 69.8570),
    ("2873796", 44.2099),
    ("2902871", 52.6481),
    ("1382481", 73.9152),
    ("1722215", 28.9634),
];

/// The volume within the triangles, positive where they face outwards.
fn volume(vertices: &[[f64; 3]], triangles: &[BrepTriangle]) -> f64 {
    let turned = |triangle: &BrepTriangle| {
        let [a, b, c] = [triangle.0, triangle.1, triangle.2].map(|at| vertices[at as usize]);
        a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0])
    };
    triangles.iter().map(turned).sum::<f64>() / 6.0
}

#[test]
fn nordic_office_openings_are_the_solids_their_families_cut() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    if !path.exists() {
        eprintln!("skipping: model absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    for (tag, revit) in REVIT {
        let at = model
            .entities
            .iter()
            .position(|entity| {
                matches!(entity, IfcEntity::BuildingElement { type_guid: Some(of), .. } if of == tag)
            })
            .unwrap_or_else(|| panic!("{tag} is exported"));
        let Some(SolidShape::TriangulatedFaceSet {
            vertices_feet,
            triangles,
        }) = model.opening_solids.get(&at)
        else {
            panic!("{tag} has its family's solid for an opening");
        };
        let ours = volume(vertices_feet, triangles);
        assert!(
            (ours - revit).abs() < 1e-3,
            "{tag}: {ours:.4} cubic feet, Revit's {revit}"
        );
    }
}
