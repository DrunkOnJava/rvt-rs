//! RE-595: a storey has the GlobalId that Revit's export gives it, whatever id its Level stores (#1984).
//!
//! The two files that Revit 2019 saved in `corpus/original-storeys-2019` are one project. In the
//! first no Level stores an id. In the second each does, and the one of `EXP1984_B_Mezz` was set
//! by hand to another. Its IFC file was exported with `Assign2009GUIDToBuildingStoriesOnIFCExport`
//! set, which is how Revit writes the stored ones. Without that it writes those of the first.

use rvt::RevitFile;
use rvt::ifc::{ExportOptions, run_export};
use rvt::research::partition_level_records::recover_partition_levels;
use rvt::research::revit_global_ids::stored_global_ids;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const OVERRIDDEN: &str = "EXP1984_B_Mezz";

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
fn a_storey_has_the_id_of_an_ordinary_export_whatever_its_level_stores() {
    let ordinary = in_ifc("storeys-2019-baseline-ifc4.ifc");
    assert_eq!(ordinary.len(), 6);
    assert_eq!(exported("storeys-2019-baseline.rvt"), ordinary);
    assert_eq!(exported("storeys-2019-override.rvt"), ordinary);
}

#[test]
fn the_id_a_level_stores_is_read() {
    let mut rf = RevitFile::open(folder().join("storeys-2019-override.rvt")).expect("open");
    let levels = recover_partition_levels(&mut rf, 2019).expect("levels");
    let ids = levels.iter().map(|level| level.element_id).collect();
    let stored = stored_global_ids(&mut rf, &ids).levels;
    let by_name: BTreeMap<String, String> = levels
        .iter()
        .map(|level| (level.name.clone(), stored[&level.element_id].clone()))
        .collect();
    let written = in_ifc("storeys-2019-override-ifc4.ifc");
    assert_eq!(by_name, written);
    let ordinary = in_ifc("storeys-2019-baseline-ifc4.ifc");
    let other: Vec<&String> = written
        .iter()
        .filter(|(name, id)| ordinary[*name] != **id)
        .map(|(name, _)| name)
        .collect();
    assert_eq!(other, [OVERRIDDEN]);
}
