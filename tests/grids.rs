//! RE-539: each storey has the grid lines that cross it, in Revit's sets, with Revit's
//! GlobalId.
//!
//! The GlobalIds and axes below are those of Revit's own IFC4 export of the project's 2024
//! save.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the file
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// The export of `file`, or `None` where it is not there.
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
fn rme_basic_2023_storeys_have_revits_grids() {
    let Some(step) = step("2023-rmebasicsampleproject.rvt") else {
        return;
    };
    let grids: Vec<&str> = step
        .lines()
        .filter(|line| line.contains("=IFCGRID("))
        .collect();
    assert_eq!(grids.len(), 4);
    for global_id in [
        "3yL2DAG2nBdt3HTuHHWngi",
        "3c40TGNUl_GV3SwQeI4d0N",
        "2IKTOQ4DL_f8oGCwYP00N5",
        "1G5rHo_sIBqI5$9SmlwifR",
    ] {
        let named = format!("('{global_id}',");
        assert!(
            grids.iter().any(|line| line.contains(&named)),
            "{global_id}"
        );
    }
    // 22 lines, each on every storey, in one storey's containment each.
    assert_eq!(step.matches("=IFCGRIDAXIS(").count(), 88);
    for grid in grids {
        let id = grid.split('=').next().expect("a STEP id");
        let contained = step
            .lines()
            .filter(|line| line.contains("=IFCRELCONTAINEDINSPATIALSTRUCTURE("))
            .filter(|line| {
                line.split(|c: char| c != '#' && !c.is_ascii_digit())
                    .any(|word| word == id)
            })
            .count();
        assert_eq!(contained, 1, "{id}");
    }
}

#[test]
fn a_file_without_storeys_has_no_grid() {
    let Some(step) = step("2019-rst_basic_sample_project.rvt") else {
        return;
    };
    assert!(!step.contains("=IFCGRID("));
}
