//! RE-542: a door's type says which way it opens, as in Revit's own IFC4 export.
//!
//! The counts are those of the `IfcDoorType`s of Revit's exports: BIM4LCA's own of the
//! housing (CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>),
//! and for `rme_basic`'s 2023 save, one of the same project's 2024 save.
//!
//! Runs against `RVT_NORDIC_LCA_DIR` and `RVT_SAMPLE_PROJECTS_DIR`, folders holding the
//! files. Skips where they are absent.

use rvt::RevitFile;
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// How many door types of the export of `file` have each operation, or `None` where the
/// file is not there.
fn door_types(folder: &str, file: &str) -> Option<BTreeMap<String, usize>> {
    let Some(dir) = std::env::var_os(folder).map(PathBuf::from) else {
        eprintln!("skipping: {folder} is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let step = write_step(&run_export(&mut rf, &options).expect("export").model);
    let mut found = BTreeMap::new();
    for line in step.lines().filter(|line| line.contains("=IFCDOORTYPE(")) {
        // `..., PredefinedType, OperationType, ParameterTakesPrecedence, UserDefinedOperationType);`
        let operation = line.rsplit(',').nth(2).expect("an operation");
        *found
            .entry(operation.trim_matches('.').to_string())
            .or_insert(0) += 1;
    }
    Some(found)
}

fn counts(expected: &[(&str, usize)]) -> BTreeMap<String, usize> {
    expected
        .iter()
        .map(|(operation, count)| (operation.to_string(), *count))
        .collect()
}

/// Swings, double doors, a door that swings both ways and sliding ones, whose types say so
/// in words.
#[test]
fn nordic_housing_door_types_open_as_revits() {
    let Some(found) = door_types(
        "RVT_NORDIC_LCA_DIR",
        "ARK_NordicLCA_Housing_Concrete_BuildingPermit.rvt",
    ) else {
        return;
    };
    assert_eq!(
        found,
        counts(&[
            ("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_LEFT", 4),
            ("DOUBLE_DOOR_SINGLE_SWING_OPPOSITE_RIGHT", 2),
            ("DOUBLE_DOOR_SLIDING", 5),
            ("DOUBLE_SWING_RIGHT", 1),
            ("NOTDEFINED", 2),
            ("SINGLE_SWING_LEFT", 6),
            ("SINGLE_SWING_RIGHT", 8),
            ("SLIDING_TO_LEFT", 1),
            ("SLIDING_TO_RIGHT", 2),
        ])
    );
}

/// A save of Revit 2023, whose door types are one for each side too (RE-545). Revit's
/// export leaves its curtain wall doors `NOTDEFINED`.
#[test]
fn rme_basic_2023_door_types_open_as_revits() {
    let Some(found) = door_types("RVT_SAMPLE_PROJECTS_DIR", "2023-rmebasicsampleproject.rvt")
    else {
        return;
    };
    assert_eq!(
        found,
        counts(&[
            ("NOTDEFINED", 8),
            ("SINGLE_SWING_LEFT", 9),
            ("SINGLE_SWING_RIGHT", 9),
        ])
    );
}
