//! RE-554: a curtain wall embedded in a wall cuts an opening as long as in Revit's export.
//!
//! The sizes are those of the openings in Revit 2024's own export of the BIM4LCA office as built
//! (concrete, CC BY-SA 4.0). Runs against `RVT_NORDIC_LCA_DIR`, a folder holding
//! `ARK_NordicLCA_Office_Concrete_As-Built.rvt`. Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Curtain wall, how long its opening is along the wall and how high, feet.
const OPENINGS: [(&str, f64, f64); 5] = [
    // It lies well inside its wall.
    ("1749362", 7.6931, 8.2021),
    // It starts where its wall does, at a mullion.
    ("1457593", 12.1727, 8.2021),
    // It's cut back at a wall it meets, 0.19 ft before its line ends.
    ("1746122", 11.4870, 8.2021),
    // Another wall stands beside it.
    ("3030507", 18.3727, 13.1234),
    // Glass ends 0.25 ft before its line does, and the opening goes on to the line.
    ("1417025", 7.1373, 9.5144),
];

#[test]
fn nordic_office_curtain_walls_cut_openings_as_long_as_in_revits_export() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    if !path.is_file() {
        eprintln!("skipping {}: absent", path.display());
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let curtain_walls: Vec<&str> = export
        .model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type == "IFCCURTAINWALL" => Some(tag.as_str()),
            _ => None,
        })
        .collect();
    let mut sizes: BTreeMap<&str, Vec<[f64; 2]>> = BTreeMap::new();
    for entity in &export.model.entities {
        let IfcEntity::WallCutOpening {
            tag, outline_feet, ..
        } = entity
        else {
            continue;
        };
        if !curtain_walls.contains(&tag.as_str()) {
            continue;
        }
        let extent = |values: Vec<f64>| {
            let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            high - values.iter().copied().fold(f64::INFINITY, f64::min)
        };
        sizes.entry(tag).or_default().push([
            extent(outline_feet.iter().map(|point| point.0).collect()),
            extent(outline_feet.iter().map(|point| point.1).collect()),
        ]);
    }
    for (tag, along, up) in OPENINGS {
        let found = sizes.get(tag).map_or(&[][..], Vec::as_slice);
        assert!(
            matches!(found, [[a, u]] if (a - along).abs() < 1e-3 && (u - up).abs() < 1e-3),
            "{tag}: {found:?}, Revit's {along} by {up}"
        );
    }
    // Revit's export has 70. One is in a wall that only mirrors the cut, and isn't written. Three
    // more are written that Revit left out here, and has in its export of the permit model.
    assert_eq!(sizes.values().map(Vec::len).sum::<usize>(), 72);
    let left_out = &export.diagnostics.exported.wall_cut_openings_left_out;
    assert_eq!(
        left_out.get("curtain_wall_embedded_in_another_wall"),
        Some(&1),
        "{left_out:?}"
    );
}
