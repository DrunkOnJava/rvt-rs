//! RE-532 (#2394): on Revit 2015 to 2023 a family instance whose element record names no
//! type takes it from its own native record, whatever its category.
//!
//! The names below are those the same elements have on the projects' 2024 saves.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// The STEP text of `file`'s export.
fn step(file: &str) -> Option<String> {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    Some(write_step(&export.model))
}

/// Holds `step` to have an element and a type of `name`, the element's with its id.
fn assert_typed(step: &str, name: &str, id: u32) {
    let element = format!("'{name}:{id}'");
    let kind = format!(",'{name}',");
    assert!(step.contains(&element), "no element {element}");
    assert!(
        step.lines()
            .any(|line| line.contains("TYPE(") && line.contains(&kind)),
        "no type {name}"
    );
}

#[test]
fn rac_basic_2023_furniture_and_fixtures_have_their_types() {
    let Some(step) = step("2023-racbasicsampleproject.rvt") else {
        return;
    };
    let lavatory = "Lavatory-TOTO-Luminist_Rectangle_Vessel_LLT151:Standard";
    assert_typed(&step, lavatory, 698859);
    let chair = "Seating - Artemis - Lounge chair:Seating - Artemis - Lounge chair";
    assert_typed(&step, chair, 735739);
    // RE-534: a building pad's, from its own record too.
    for pad in [490319, 523064] {
        assert_typed(&step, "Pad:Pad 2", pad);
    }
    for untyped in ["'PlumbingFixture-", "'Furniture-"] {
        assert!(!step.contains(untyped), "{untyped} has no type");
    }
}

#[test]
fn rme_basic_2023_heat_pumps_have_their_types() {
    let Some(step) = step("2023-rmebasicsampleproject.rvt") else {
        return;
    };
    let pump =
        "M_WSHP - Horizontal - High Efficiency - 7-18 kW - Left Return - Right Discharge:14 kW";
    assert_typed(&step, pump, 386031);
    assert!(!step.contains("'MechanicalEquipment-"));
}

/// RE-545: a type is one object for each symbol that draws its instances, and a beam with a
/// shape of its own has a type of its own. The counts and GlobalIds are those of Revit
/// 2024's own export of the project's 2024 save.
#[test]
fn rst_basic_2019_types_are_split_as_revits() {
    let Some(step) = step("2019-rst_basic_sample_project.rvt") else {
        return;
    };
    let types = |entity: &str| -> Vec<&str> {
        let start = format!("={entity}('");
        step.lines().filter(|line| line.contains(&start)).collect()
    };
    let (beams, columns) = (types("IFCBEAMTYPE"), types("IFCCOLUMNTYPE"));
    assert_eq!((beams.len(), columns.len()), (61, 7));
    let holds = |lines: &[&str], id: &str| lines.iter().any(|line| line.contains(id));
    assert!(holds(&beams, "('3zL2DJMkrEuekgkISjJ_Rg',"), "a beam's own");
    assert!(holds(&beams, "('344k_$XNz9M8KN3OaxZRMk',"), "a symbol's");
    assert!(holds(&columns, "('1O8b8ONRb8Hh$vfXiuLyC9',"), "a symbol's");
}
