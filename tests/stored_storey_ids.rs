//! RE-595: a storey has the GlobalId its Level stores, and one made from the project's GUID where
//! it stores none (#1984).
//!
//! The two files that Revit 2019 saved in `corpus/original-storeys-2019` are one project. In the
//! first no Level stores an id. In the second each does, and the one of `EXP1984_B_Mezz` was set
//! by hand to another. Revit 2024's export writes the stored ones by default. Revit 2019 does so
//! only with `Assign2009GUIDToBuildingStoriesOnIFCExport` set, as it was for the second IFC file.

use rvt::RevitFile;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/original-storeys-2019")
}

/// The GlobalId of each storey in one of the folder's IFC files, by its name.
fn in_ifc(file: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(folder().join(file)).expect("read");
    text.lines()
        .filter_map(|line| line.split_once("IFCBUILDINGSTOREY(")?.1.split_once("',#"))
        .map(|(id, rest)| {
            let name = rest.split('\'').nth(1).expect("a storey's name");
            (name.to_string(), id.trim_start_matches('\'').to_string())
        })
        .collect()
}

/// The GlobalId of each storey in rvt-rs's export of one of its projects, by its name.
fn exported(file: &str) -> BTreeMap<String, String> {
    let mut rf = RevitFile::open(folder().join(file)).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    let ids = &model.global_ids.storeys;
    let storeys = model.building_storeys.iter().enumerate();
    storeys
        .map(|(index, storey)| (storey.name.clone(), ids[&index].clone()))
        .collect()
}

#[test]
fn a_storey_has_the_id_its_level_stores_or_the_one_revit_makes() {
    let made = in_ifc("storeys-2019-baseline-ifc4.ifc");
    let stored = in_ifc("storeys-2019-override-ifc4.ifc");
    let set_by_hand: Vec<&String> = made
        .iter()
        .filter(|(name, id)| stored[*name] != **id)
        .map(|(name, _)| name)
        .collect();
    assert_eq!((made.len(), set_by_hand), (6, vec!["EXP1984_B_Mezz"]));
    assert_eq!(exported("storeys-2019-baseline.rvt"), made);
    assert_eq!(exported("storeys-2019-override.rvt"), stored);
}
