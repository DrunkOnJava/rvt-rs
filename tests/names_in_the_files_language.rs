//! RE-622: what Revit calls its built-in families is in the language of the file.
//!
//! A Chinese Revit 2020 saved the project in `corpus/original-rooms-2020`. Its own export of it,
//! beside it, names the six walls after the family `基本墙` and gives the storey the type
//! `标高:标高 1`.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::path::Path;

#[test]
fn a_chinese_project_has_the_names_that_a_chinese_revit_gives_it() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus/original-rooms-2020/rooms-lshape-2020.rvt");
    let mut rf = RevitFile::open(file).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    let mut walls: Vec<&str> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement { ifc_type, name, .. } if ifc_type == "IFCWALL" => {
                Some(name.as_str())
            }
            _ => None,
        })
        .collect();
    walls.sort_unstable();
    assert_eq!(
        walls,
        [
            "基本墙:墙 1:2472",
            "基本墙:墙 1:2473",
            "基本墙:墙 1:2474",
            "基本墙:墙 1:2475",
            "基本墙:墙 1:2476",
            "基本墙:墙 1:2477",
        ]
    );
    let storeys: Vec<Option<&str>> = model
        .storey_properties
        .values()
        .map(|storey| storey.object_type.as_deref())
        .collect();
    assert_eq!(storeys, [Some("标高:标高 1")]);
}
