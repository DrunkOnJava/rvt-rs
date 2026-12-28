//! #1158: Revit 2019 and 2022 saves give a room's `Qto_SpaceBaseQuantities.Height`
//! the height of the room, as the 2024 save does (RE-255).
//!
//! Autodesk's `rac_basic_sample_project` of 2019, 2022 and 2024 holds the same
//! fourteen rooms. The 2024 export writes `Height` on all fourteen (6.5 m for
//! the rooms of the upper floors, 4.0 m for most of the ground floor and 2.7 m
//! for the hall). Run against `RVT_SAMPLE_PROJECTS_DIR`
//! (tools/fetch-autodesk-samples.sh). Absent fixtures skip locally and fail
//! under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The 2019 and 2022 basic-sample projects, saved by the 32-bit releases.
const FIXTURES: [&str; 2] = [
    "2019-rac_basic_sample_project.rvt",
    "2022-racbasicsampleproject.rvt",
];
/// The project whose export is the baseline for the first two.
const BASELINE: &str = "2024-racbasicsampleproject.rvt";
/// Room number and `Qto_SpaceBaseQuantities.Height` (metres) on the 2024 RAC
/// baseline.
const ROOM_HEIGHTS_METRES: [(&str, f64); 14] = [
    ("101", 4.0),
    ("102", 4.0),
    ("103", 4.0),
    ("104", 4.0),
    ("105", 2.7),
    ("106", 4.0),
    ("201", 6.5),
    ("202", 6.5),
    ("203", 6.5),
    ("204", 6.5),
    ("205", 6.5),
    ("206", 6.5),
    ("207", 6.5),
    ("208", 6.5),
];
const METRES_PER_FOOT: f64 = 0.3048;

/// Each `IFCSPACE`'s room number and its `Qto_SpaceBaseQuantities.Height` in
/// feet (`None` when the set does not carry `Height`), from the export model.
fn room_heights(rvt: &Path) -> BTreeMap<String, Option<f64>> {
    let mut file = RevitFile::open(rvt).unwrap_or_else(|e| panic!("open {}: {e}", rvt.display()));
    let model = run_export(&mut file, &ExportOptions::default())
        .unwrap_or_else(|e| panic!("export {}: {e}", rvt.display()))
        .model;
    let mut out = BTreeMap::new();
    for (at, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement { ifc_type, .. } = entity else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IFCSPACE") {
            continue;
        }
        let mut number = None;
        let mut height = None;
        for (index, other) in model.entities.iter().enumerate() {
            let set = match other {
                IfcEntity::BuildingElement {
                    property_set: Some(set),
                    ..
                } if index == at => set,
                IfcEntity::ElementPropertySet { element, set } if *element == at => set,
                _ => continue,
            };
            for property in &set.properties {
                if set.name == "RvtElementRecordGeometry" && property.name == "RoomNumber" {
                    if let PropertyValue::Text(value) = &property.value {
                        number = Some(value.clone());
                    }
                }
                if set.name == "Qto_SpaceBaseQuantities" && property.name == "Height" {
                    if let PropertyValue::PositiveLengthFeet(feet) = &property.value {
                        height = Some(*feet);
                    }
                }
            }
        }
        let number = number.unwrap_or_else(|| {
            panic!(
                "{}: IFCSPACE #{at} has no RoomNumber property",
                rvt.display()
            )
        });
        assert!(
            out.insert(number.clone(), height).is_none(),
            "{}: duplicate room number {number}",
            rvt.display()
        );
    }
    out
}

#[test]
fn basic_sample_rooms_have_their_height_before_2024() {
    let strict =
        std::env::var("RVT_REQUIRE_CORPUS").is_ok_and(|value| value == "1" || value == "true");
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        let message = "RVT_SAMPLE_PROJECTS_DIR is unset";
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    };
    let missing: Vec<&str> = FIXTURES
        .into_iter()
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        let message = format!("{}: absent {missing:?}", dir.display());
        if strict {
            panic!("{message}, and RVT_REQUIRE_CORPUS is set");
        }
        eprintln!("skipping: {message}");
        return;
    }

    let mut earlier = BTreeMap::new();
    for file in FIXTURES {
        let heights = room_heights(&dir.join(file));
        let actual_numbers: Vec<&str> = heights.keys().map(String::as_str).collect();
        let expected_numbers: Vec<&str> = ROOM_HEIGHTS_METRES
            .iter()
            .map(|(number, _)| *number)
            .collect();
        assert_eq!(
            actual_numbers, expected_numbers,
            "{file}: IFCSPACE room numbers"
        );
        assert_eq!(
            heights.len(),
            ROOM_HEIGHTS_METRES.len(),
            "{file}: IFCSPACE count"
        );
        for (number, height_metres) in ROOM_HEIGHTS_METRES {
            let Some(feet) = heights.get(number).copied().flatten() else {
                panic!("{file}: room {number}: Qto_SpaceBaseQuantities.Height is missing");
            };
            let expected = height_metres / METRES_PER_FOOT;
            assert!(
                (feet - expected).abs() < 1e-9,
                "{file}: room {number}: Height {feet} ft, expected the 2024 baseline \
                 {expected} ft ({height_metres} m)"
            );
        }
        earlier.insert(file, heights);
    }

    // Compare the values themselves with the 2024 export when its project is
    // present. The assertion above already pins the same baseline value, so a
    // host without the 2024 file still checks every room of both earlier
    // files.
    let baseline = dir.join(BASELINE);
    if baseline.is_file() {
        let reference = room_heights(&baseline);
        let reference_numbers: Vec<&str> = reference.keys().map(String::as_str).collect();
        let expected_numbers: Vec<&str> = ROOM_HEIGHTS_METRES
            .iter()
            .map(|(number, _)| *number)
            .collect();
        assert_eq!(
            reference_numbers, expected_numbers,
            "{BASELINE}: IFCSPACE room numbers"
        );
        for file in FIXTURES {
            for (number, _) in ROOM_HEIGHTS_METRES {
                let old = earlier.get(file).and_then(|heights| heights.get(number));
                let new = reference.get(number);
                assert_eq!(
                    old, new,
                    "{file} vs {BASELINE}: room {number}: Qto_SpaceBaseQuantities.Height"
                );
            }
        }
    }
}
