//! RE-553: an element whose own record is on no Level is on the storey its bottom gives, as in
//! Revit's exports.
//!
//! The storeys below are those of Revit's own exports: of `rac_basic`'s 2018 save for its two
//! skylights, and of `rme_basic`'s 2024 save for its 81 steel balconies, whose bottom is
//! 0.27 ft below the storey they're on.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::path::PathBuf;

/// The export of the sample `file`, where it's there.
fn export(file: &str) -> Option<IfcModel> {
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
    Some(export.model)
}

/// The storeys of the elements whose name starts with `name`.
fn storeys_of<'a>(model: &'a IfcModel, wanted: &str) -> Vec<Option<&'a str>> {
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                name, storey_index, ..
            } if name.starts_with(wanted) => {
                Some(storey_index.map(|at| model.building_storeys[at].name.as_str()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn rac_basic_2023_skylights_are_on_the_roof_line() {
    if let Some(model) = export("2023-racbasicsampleproject.rvt") {
        assert_eq!(
            storeys_of(&model, "M_Skylight:"),
            [Some("Roof Line"), Some("Roof Line")]
        );
    }
}

#[test]
fn rme_basic_2023_balconies_are_on_the_storey_just_above_their_bottom() {
    if let Some(model) = export("2023-rmebasicsampleproject.rvt") {
        assert_eq!(storeys_of(&model, "Stahlbalkon:"), [Some("Level 2"); 81]);
        // A pipe elbow just over the floor laid in a corridor is in no room (RE-551).
        let elbow = model.entities.iter().position(|entity| {
            matches!(entity, IfcEntity::BuildingElement { type_guid: Some(id), .. } if id == "594380")
        });
        let elbow = elbow.expect("the elbow");
        assert!(!model.entities.iter().any(|entity| {
            matches!(entity, IfcEntity::SpaceContainment { elements, .. } if elements.contains(&elbow))
        }));
    }
}
