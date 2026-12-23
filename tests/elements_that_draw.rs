//! RE-557: a family instance that draws nothing is left out of the export, and a rendered plant
//! or person, which has no surface in the file's saved graphics either, is not.
//!
//! The plants and people are those Revit 2024's own export of the 2024 save of Autodesk's
//! `rac_basic` has. Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding
//! `2023-racbasicsampleproject.rvt` (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The rendered plants, people and car of `rac_basic`, by ElementId.
const RENDERED: [&str; 21] = [
    "946164", "946385", "946484", "946631", "946708", "946759", "946816", "946835", "946912",
    "946949", "947002", "947057", "947108", "947273", "947330", "947379", "950367", "954641",
    "954779", "954992", "955125",
];

#[test]
fn rac_basic_keeps_its_rendered_plants_and_people() {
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
    let written: BTreeSet<&str> = export
        .model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ..
            } => Some(tag.as_str()),
            _ => None,
        })
        .collect();
    let missing: Vec<&str> = RENDERED
        .into_iter()
        .filter(|tag| !written.contains(tag))
        .collect();
    assert!(missing.is_empty(), "left out: {missing:?}");
    // Nothing of this file draws nothing.
    let left_out = export
        .diagnostics
        .skipped
        .iter()
        .find(|item| item.reason == "element_draws_nothing");
    assert!(left_out.is_none(), "{left_out:?}");
}
