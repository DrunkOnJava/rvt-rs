//! RE-527 (#2395): a record that holds an add-in's data is read on a project saved by
//! Revit 2015 to 2020.
//!
//! An add-in can store data of its own on an element, laid out by a schema the file
//! declares (Extensible Storage). Autodesk's `rst_basic` sample saved by Revit 2019
//! declares two. Their fields have a unit type where Revit 2021 and later save a spec,
//! for which the file's whole list of schemas used to be refused, and with it the
//! records that hold such data: here 6 rebar shapes and the add-in's own storage
//! element. On an MEP project they are most duct and pipe fittings.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding
//! `2019-rst_basic_sample_project.rvt` (tools/fetch-autodesk-samples.sh). Skips when
//! absent.

use rvt::RevitFile;
use rvt::research::native_document::{self, NATIVE_RELEASES, Options};
use rvt::research::native_extensible_storage::InventoryBuilder;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[test]
fn rst_basic_2019_records_with_add_in_data_are_read() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2019-rst_basic_sample_project.rvt");
    if !path.is_file() {
        eprintln!("skipping: public sample 2019-rst_basic_sample_project.rvt is unavailable");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = Options {
        selected_classes: BTreeSet::from(["DataStorage".into(), "RebarShape".into()]),
        releases: NATIVE_RELEASES,
        ..Options::default()
    };
    let mut unread: Vec<String> = Vec::new();
    let mut inventory = InventoryBuilder::default();
    let mut classes: BTreeMap<u64, String> = BTreeMap::new();
    let summary = native_document::extract(&mut rf, &options, |record| {
        let class = record.class_name.clone().unwrap_or_default();
        if record.graph.is_none() {
            unread.push(format!("{class}: {:?}", record.diagnostic));
        }
        classes.insert(record.identity.element_id, class);
        inventory.ingest(&record)
    })
    .expect("the file's native records are read");
    assert_eq!(
        summary.extensible_storage_catalog_diagnostic, None,
        "the file's list of add-in schemas is read"
    );
    let catalog = summary.extensible_storage_catalog.expect("add-in schemas");
    assert_eq!(catalog.schemas.len(), 2);
    assert_eq!(unread, Vec::<String>::new(), "records left unread");

    let inventory = inventory.finish().expect("inventory");
    assert_eq!(inventory.diagnostics, Vec::<String>::new());
    let mut holders: BTreeMap<&str, BTreeSet<u64>> = BTreeMap::new();
    for entity in &inventory.entities {
        assert_eq!(entity.state, "serialized_present");
        let id = entity.owner.element_id;
        holders.entry(&classes[&id]).or_default().insert(id);
        for field in &entity.fields {
            assert_eq!(
                field["unit_status"].as_str(),
                Some("unqualified_saved_unit_type"),
                "the saved unit type is not read, and the value says so"
            );
        }
    }
    let holders: BTreeMap<&str, usize> = holders
        .into_iter()
        .map(|(class, ids)| (class, ids.len()))
        .collect();
    assert_eq!(
        holders,
        BTreeMap::from([("DataStorage", 1), ("RebarShape", 6)]),
        "elements that hold an add-in's data"
    );
}
