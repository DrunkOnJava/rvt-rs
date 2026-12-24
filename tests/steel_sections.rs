//! RE-519 (#1839): a rolled steel section has the fillets its type stores
//! between web and flanges.
//!
//! Autodesk's `rst_basic` sample saved by Revit 2023 has beams of one rolled
//! type, 200UB25.4. Its type record holds a web fillet of 8.9 mm, and the
//! section with it has the 3,230 mm2 that AS/NZS 3679.1 gives for the size.
//! With square corners it has 3,162 mm2, 2% short, and so had every beam and
//! column of the type before RE-519. Of its 25 beams 14 are sloping braces, which
//! were solid bars before RE-583.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding
//! `2023-rstbasicsampleproject.rvt` (tools/fetch-autodesk-samples.sh). Skips
//! when absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::profile_rings;
use rvt::ifc::entities::{IfcEntity, ProfileDef, SolidShape};
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use std::path::PathBuf;

const FEET_PER_MM: f64 = 1.0 / 304.8;

#[test]
fn rst_basic_2023_rolled_beams_have_their_types_fillets() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-rstbasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: public sample 2023-rstbasicsampleproject.rvt is unavailable");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let model = run_export(&mut rf, &options).expect("export").model;
    let mut sections = 0;
    for entity in &model.entities {
        let IfcEntity::BuildingElement {
            solid_shape: Some(SolidShape::PlacedExtrusion { profile, .. }),
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        let ProfileDef::IShape {
            fillet_radius_feet, ..
        } = profile
        else {
            continue;
        };
        sections += 1;
        let fillet = fillet_radius_feet.unwrap_or_else(|| panic!("beam {tag} has no fillet"));
        assert!(
            (fillet - 8.9 * FEET_PER_MM).abs() < 1e-6,
            "beam {tag}: a fillet of {:.3} mm",
            fillet / FEET_PER_MM
        );
        let (ring, holes) = profile_rings(profile).expect("a section");
        assert!(holes.is_empty());
        let doubled: f64 = ring
            .iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(a, b)| a.0 * b.1 - b.0 * a.1)
            .sum();
        let area = doubled / 2.0 / (FEET_PER_MM * FEET_PER_MM);
        assert!(
            (area - 3230.0).abs() < 8.0,
            "beam {tag}: a section of {area:.0} mm2"
        );
    }
    assert_eq!(sections, 25, "the sample's beams of the rolled type");
}
