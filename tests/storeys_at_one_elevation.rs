//! RE-592: two Levels at one elevation that are both building stories each give a storey (#2500).
//!
//! The two files that Revit 2020 saved in `corpus/original-furniture-2020` have two such Levels
//! at 0.0. All six pieces of furniture of each name the second one. Revit 2024's export of the
//! same files has both storeys, and the six on the second.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::path::Path;

#[test]
fn furniture_is_on_the_level_it_names_of_two_at_one_elevation() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-furniture-2020");
    for file in ["furniture-2020-instance.rvt", "furniture-2020-type.rvt"] {
        let mut rf = RevitFile::open(folder.join(file)).expect("open");
        let model = run_export(&mut rf, &ExportOptions::default())
            .expect("export")
            .model;
        let storeys: Vec<(&str, f64)> = model
            .building_storeys
            .iter()
            .map(|storey| (storey.name.as_str(), storey.elevation_feet))
            .collect();
        assert_eq!(
            storeys,
            [("标高 1", 0.0), ("rvt-rs reference level", 0.0)],
            "{file}"
        );
        let on: Vec<Option<usize>> = model
            .entities
            .iter()
            .filter_map(|entity| match entity {
                IfcEntity::BuildingElement { storey_index, .. } => Some(*storey_index),
                _ => None,
            })
            .collect();
        assert_eq!(on, [Some(1); 6], "{file}");
    }
}
