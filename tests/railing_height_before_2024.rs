//! #1158: Revit 2019 and 2022 saves give a railing's `Pset_RailingCommon.Height`
//! the top rail height of its type, as the 2024 save does (RE-231).
//!
//! Autodesk's `rac_basic_sample_project` of 2019, 2022 and 2024 holds the same
//! ten railings of the one type `Railing:SH_1100mm`, whose top rail height is
//! 1.1 m (the 2024 export writes `Height = 1100 mm` on all ten). Run against
//! `RVT_SAMPLE_PROJECTS_DIR` (tools/fetch-autodesk-samples.sh). Absent fixtures
//! skip locally and fail under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The 2019 and 2022 basic-sample projects, saved by the 32-bit releases.
const FIXTURES: [&str; 2] = [
    "2019-rac_basic_sample_project.rvt",
    "2022-racbasicsampleproject.rvt",
];
/// The project whose export is the baseline for the first two.
const BASELINE: &str = "2024-racbasicsampleproject.rvt";
/// The tag of each of the ten railings the basic sample holds.
const TAGS: [&str; 10] = [
    "566588", "567887", "665711", "931377", "931569", "931630", "932401", "932862", "933811",
    "933840",
];
/// `Pset_RailingCommon.Height` on every railing of the 2024 RAC baseline.
const HEIGHT_METRES: f64 = 1.1;
const METRES_PER_FOOT: f64 = 0.3048;

/// Each `IFCRAILING`'s Tag and its `Pset_RailingCommon.Height` in feet
/// (`None` when the set does not carry `Height`), from the export model.
fn railing_heights(rvt: &Path) -> BTreeMap<String, Option<f64>> {
    let mut file = RevitFile::open(rvt).unwrap_or_else(|e| panic!("open {}: {e}", rvt.display()));
    let model = run_export(&mut file, &ExportOptions::default())
        .unwrap_or_else(|e| panic!("export {}: {e}", rvt.display()))
        .model;
    let mut out = BTreeMap::new();
    for (at, entity) in model.entities.iter().enumerate() {
        let IfcEntity::BuildingElement {
            ifc_type,
            type_guid: Some(tag),
            ..
        } = entity
        else {
            continue;
        };
        if !ifc_type.eq_ignore_ascii_case("IFCRAILING") {
            continue;
        }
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
            if set.name != "Pset_RailingCommon" {
                continue;
            }
            for property in &set.properties {
                if property.name == "Height" {
                    if let PropertyValue::PositiveLengthFeet(feet) = property.value {
                        height = Some(feet);
                    }
                }
            }
        }
        out.insert(tag.clone(), height);
    }
    out
}

#[test]
fn basic_sample_railings_have_their_type_height_before_2024() {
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

    let expected_tags: BTreeSet<&str> = TAGS.into_iter().collect();
    let mut earlier = BTreeMap::new();
    for file in FIXTURES {
        let heights = railing_heights(&dir.join(file));
        let actual_tags: BTreeSet<&str> = heights.keys().map(String::as_str).collect();
        assert_eq!(actual_tags, expected_tags, "{file}: IFCRAILING tags");
        assert_eq!(heights.len(), TAGS.len(), "{file}: IFCRAILING count");
        for tag in TAGS {
            let Some(feet) = heights.get(tag).copied().flatten() else {
                panic!("{file}: railing {tag}: Pset_RailingCommon.Height is missing");
            };
            let expected = HEIGHT_METRES / METRES_PER_FOOT;
            assert!(
                (feet - expected).abs() < 1e-9,
                "{file}: railing {tag}: Height {feet} ft, expected the 2024 baseline \
                 {expected} ft ({HEIGHT_METRES} m)"
            );
        }
        earlier.insert(file, heights);
    }

    // Compare the values themselves with the 2024 export when its project is
    // present. The assertion above already pins the same baseline value, so a
    // host without the 2024 file still checks every railing of both earlier
    // files.
    let baseline = dir.join(BASELINE);
    if baseline.is_file() {
        let reference = railing_heights(&baseline);
        let actual_tags: BTreeSet<&str> = reference.keys().map(String::as_str).collect();
        assert_eq!(actual_tags, expected_tags, "{BASELINE}: IFCRAILING tags");
        for file in FIXTURES {
            for tag in TAGS {
                let old = earlier.get(file).and_then(|heights| heights.get(tag));
                let new = reference.get(tag);
                assert_eq!(
                    old, new,
                    "{file} vs {BASELINE}: railing {tag}: Pset_RailingCommon.Height"
                );
            }
        }
    }
}
