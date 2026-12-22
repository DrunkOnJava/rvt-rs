//! RE-544 (#2395, #1980): on Revit 2015 to 2023 a beam's Level is the one its element
//! record's second id list names, as on 2024 (RE-454).
//!
//! The Levels below are those of the project's 2024 save. The first list names another
//! Level for these beams. The last beam lies on a sketch plane that lies on no Level, where
//! the second list can't be told right from wrong, and is given none.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::path::PathBuf;

/// A beam's Tag, the ElementId of its Level and its `Reference Level`.
const BEAMS: [(&str, Option<i64>, Option<&str>); 3] = [
    ("1046278", Some(196629), Some("Top of Parapet")),
    ("1437215", Some(196629), Some("Top of Parapet")),
    ("1417469", None, None),
];

#[test]
fn rst_basic_2019_beams_are_on_the_level_of_the_second_list() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2019-rst_basic_sample_project.rvt");
    if !path.is_file() {
        eprintln!("skipping: 2019-rst_basic_sample_project.rvt is absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    for (tag, level, name) in BEAMS {
        let index = model
            .entities
            .iter()
            .position(|entity| {
                matches!(entity, IfcEntity::BuildingElement { type_guid: Some(own), .. } if own == tag)
            })
            .unwrap_or_else(|| panic!("beam {tag}"));
        let mut values: Vec<(&str, &PropertyValue)> = Vec::new();
        for (at, entity) in model.entities.iter().enumerate() {
            let set = match entity {
                IfcEntity::BuildingElement {
                    property_set: Some(set),
                    ..
                } if at == index => set,
                IfcEntity::ElementPropertySet { element, set } if *element == index => set,
                _ => continue,
            };
            values.extend(
                set.properties
                    .iter()
                    .map(|property| (property.name.as_str(), &property.value)),
            );
        }
        let own_level = values.iter().find_map(|(name, value)| match value {
            PropertyValue::Integer(id) if *name == "LevelElementId" => Some(*id),
            _ => None,
        });
        let reference = values.iter().find_map(|(name, value)| match value {
            PropertyValue::Label(level) if *name == "Reference Level" => Some(level.as_str()),
            _ => None,
        });
        assert_eq!((own_level, reference), (level, name), "{tag}");
    }
}
