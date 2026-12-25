//! RE-646 (#1158): before Revit 2024 a family type's Manufacturer is read from
//! the built-in parameter slot its family saved, not from the 2024 type table.
//!
//! Autodesk's `rac_basic` sample saved by Revit 2019, 2022 and 2023 has 23
//! `Pset_ManufacturerTypeInformation` sets with a Manufacturer whose values
//! are those of the 2024 save's export, which reads the type table (RE-354).
//! Before this change 2019 to 2023 wrote none of them. The values below are
//! the same on the 2016 to 2023 saves of the sample.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding those saves
//! (tools/fetch-autodesk-samples.sh). Skips when a save is absent.

use crate::is_external::{entities, list, split_args};
use rvt::RevitFile;
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export, write_step};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// What the Manufacturer of each `Pset_ManufacturerTypeInformation` is, and how
/// many types have it. The same counts and names as the 2024 export of `rac_basic`.
fn revits_type_manufacturers() -> BTreeMap<String, usize> {
    [
        ("Caroma", 1),
        ("Cooper Industries, Inc.", 6),
        ("Kohler", 2),
        ("Litecontrol", 1),
        ("Miele Australia Pty. Ltd.", 1),
        ("Miele Australia Pty.Ltd.", 7),
        ("SolarWorld", 1),
        ("TOTO", 3),
        ("Tankworks", 1),
    ]
    .map(|(name, count)| (name.to_string(), count))
    .into()
}

/// The Manufacturer of every `Pset_ManufacturerTypeInformation` set of `step`,
/// by value, or an empty map where the export has no such set.
fn type_manufacturers(step: &str) -> BTreeMap<String, usize> {
    let ents = entities(step);
    let unquote = |raw: &str| raw.trim().trim_matches('\'').to_string();
    let mut found = BTreeMap::new();
    for (entity, args) in ents.values() {
        if entity != "IFCPROPERTYSET" {
            continue;
        }
        let fields = split_args(args);
        if fields.get(2).map(|name| unquote(name)).as_deref()
            != Some("Pset_ManufacturerTypeInformation")
        {
            continue;
        }
        let mut has_manufacturer = false;
        for id in list(fields.get(4).map(String::as_str).unwrap_or("")) {
            let Some((entity, args)) = ents.get(&id) else {
                continue;
            };
            if entity != "IFCPROPERTYSINGLEVALUE" {
                continue;
            }
            let property = split_args(args);
            if property.first().map(|name| unquote(name)).as_deref() != Some("Manufacturer") {
                continue;
            }
            let nominal = property.get(2).map(String::as_str).unwrap_or("");
            let Some(value) = nominal
                .strip_prefix("IFCLABEL(")
                .and_then(|v| v.strip_suffix(')'))
            else {
                panic!("Manufacturer is not written as an IFCLABEL: {nominal}");
            };
            *found.entry(unquote(value)).or_insert(0) += 1;
            has_manufacturer = true;
        }
        assert!(
            has_manufacturer,
            "Pset_ManufacturerTypeInformation without a Manufacturer"
        );
    }
    found
}

/// The type Manufacturers of one save in `RVT_SAMPLE_PROJECTS_DIR`, or `None`
/// where the folder or the save is not there.
fn sample_type_manufacturers(file: &str) -> Option<BTreeMap<String, usize>> {
    let dir = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from)?;
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let model = run_export(&mut rf, &options).expect("export").model;
    Some(type_manufacturers(&write_step(&model)))
}

fn check(file: &str) {
    if std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").is_none() {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    }
    let Some(found) = sample_type_manufacturers(file) else {
        return;
    };
    assert_eq!(found, revits_type_manufacturers(), "{file}");
    assert_eq!(found.values().sum::<usize>(), 23, "{file}");
}

#[test]
fn rac_basic_2019_type_manufacturers_are_read() {
    check("2019-rac_basic_sample_project.rvt");
}

#[test]
fn rac_basic_2023_type_manufacturers_are_read() {
    check("2023-racbasicsampleproject.rvt");
}
