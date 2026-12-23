//! #2430: on Revit 2015 to 2023 an element carries the Revit class its record
//! names, as from 2024 on.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR` (tools/fetch-autodesk-samples.sh).
//! Skips when absent.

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
