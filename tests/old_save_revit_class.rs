//! On Revit 2015 to 2023 an element keeps the Revit class its record names:
//! the 32-bit path now attaches it as the 2024 path does, so an element
//! carries `RevitClass` where before this the class was absent on every old
//! save.
//!
//! #2430: those releases leave every element on its storey. A room contains
//! no furniture or proxy there: measured against Revit's own IFC4 export on
//! the 2019 model, both classes put elements in another room, and a wrong
//! room counts for more than a missing one.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`'s public 2023 sample
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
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

#[test]
fn rac_basic_2023_elements_carry_their_revit_class() {
    let Some(step) = step("2023-racbasicsampleproject.rvt") else {
        return;
    };
    // One per element record (456) and its rooms (14).
    let carried = step
        .lines()
        .filter(|line| line.contains("IFCPROPERTYSINGLEVALUE('RevitClass',$"))
        .count();
    assert_eq!(carried, 470, "every record names its Revit class");
    for class in ["FamilyInstance", "SWall", "Floor", "RoomElem"] {
        let property = format!("IFCPROPERTYSINGLEVALUE('RevitClass',$,IFCTEXT('{class}'),$)");
        assert!(step.contains(&property), "no RevitClass {class}");
    }
}

#[test]
fn rac_basic_2023_rooms_contain_no_element() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-racbasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: 2023-racbasicsampleproject.rvt is absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let export = run_export(&mut rf, &ExportOptions::default()).expect("export");
    let mut spaces = 0;
    let mut contained = 0;
    for entity in &export.model.entities {
        if let IfcEntity::SpaceContainment { elements, .. } = entity {
            spaces += 1;
            contained += elements.len();
        }
    }
    assert_eq!(spaces, 0, "a room before 2024 contains nothing");
    assert_eq!(contained, 0, "no element is contained in a room");
}
