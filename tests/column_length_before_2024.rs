//! #1158: Revit 2020's export gives `Qto_ColumnBaseQuantities.Length` only to
//! columns that are one solid without a hole through it and have the same
//! section all the way up; rvt-rs reads both from the saved mesh. Revit 2024
//! writes it for the hollow HSS columns too.
//!
//! Autodesk's `rac_basic_sample_project` and `rst_basic_sample_project` of
//! 2020 hold 33 columns: two L-angles and one drop-cap in RAC, and a
//! rectangular column, 17 universal columns and 12 hollow HSS columns in RST.
//! Revit 2020's IFC4 export has `Length` on the two L-angles, the rectangular
//! column and the 17 universal columns, and not on the 12 HSS columns or the
//! drop-cap. Run against `RVT_SAMPLE_PROJECTS_DIR`
//! (tools/fetch-autodesk-samples.sh). Absent fixtures skip locally and fail
//! under `RVT_REQUIRE_CORPUS=1`, which CI sets.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The two Revit 2020 sample saves measured against Revit's IFC4 export.
const FIXTURES: [&str; 2] = [
    "2020-rac_basic_sample_project.rvt",
    "2020-rstbasicsampleproject.rvt",
];
/// The tag of every `IFCCOLUMN` and its `Length` in millimetres, or none where
/// the 2020 export has no `Length` (the drop-cap and the 12 hollow HSS columns).
const EXPECTED_LENGTH_MM: [(&str, Option<f64>); 33] = [
    // RAC: the drop-cap and the two solid L-angles of one section.
    ("414482", None),
    ("708715", Some(6000.0)),
    ("709725", Some(3000.0)),
    // RST: the rectangular column.
    ("1173925", Some(3000.0)),
    // RST: the 12 hollow HSS columns.
    ("1417448", None),
    ("1417450", None),
    ("1417452", None),
    ("1417454", None),
    ("1417456", None),
    ("1417459", None),
    ("1417475", None),
    ("1417477", None),
    ("1417479", None),
    ("1417481", None),
    ("1417485", None),
    ("1467946", None),
    // RST: the 17 solid universal columns.
    ("1046264", Some(3100.0)),
    ("1096413", Some(3100.0)),
    ("1436414", Some(3100.0)),
    ("1436521", Some(3100.0)),
    ("1098642", Some(3561.0)),
    ("1436859", Some(3561.0)),
    ("1436901", Some(3561.0)),
    ("1096385", Some(3100.0)),
    ("1096419", Some(3100.0)),
    ("1436418", Some(3100.0)),
    ("1436526", Some(3100.0)),
    ("1114995", Some(7200.0)),
    ("1436688", Some(7200.0)),
    ("1436726", Some(7200.0)),
    ("1432709", Some(3639.0)),
    ("1436866", Some(3639.0)),
    ("1436907", Some(3639.0)),
];
const MILLIMETRES_PER_FOOT: f64 = 304.8;
/// The Revit 2024 RST baseline, when present: unlike 2020, its export writes
/// `Length` for the hollow HSS columns too, so the old-file rule must not
/// apply to it.
const NEWER_RST_BASELINE: &str = "2024-rstbasicsampleproject.rvt";
/// The three RAC column tags, absent from the RST baseline.
const RAC_TAGS: [&str; 3] = ["414482", "708715", "709725"];
/// `Length` of each hollow HSS column on the Revit 2024 RST baseline.
const NEWER_HSS_LENGTH_MM: f64 = 2793.0;

/// Each `IFCCOLUMN`'s tag and its `Qto_ColumnBaseQuantities.Length` in feet
/// (`None` when no set of the column carries `Length`), from the export model.
fn column_lengths(rvt: &Path) -> BTreeMap<String, Option<f64>> {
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
        if !ifc_type.eq_ignore_ascii_case("IFCCOLUMN") {
            continue;
        }
        let mut length = None;
        for other in &model.entities {
            let IfcEntity::ElementPropertySet { element, set } = other else {
                continue;
            };
            if *element != at || set.name != "Qto_ColumnBaseQuantities" {
                continue;
            }
            for property in &set.properties {
                if property.name == "Length" {
                    if let PropertyValue::PositiveLengthFeet(feet) = property.value {
                        length = Some(feet);
                    }
                }
            }
        }
        out.insert(tag.clone(), length);
    }
    out
}

#[test]
fn revit_2020_columns_have_length_only_where_solid_with_one_section() {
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

    let expected: BTreeMap<&str, Option<f64>> = EXPECTED_LENGTH_MM.into_iter().collect();
    let expected_tags: BTreeSet<&str> = expected.keys().copied().collect();
    let mut actual = BTreeMap::new();
    for file in FIXTURES {
        for (tag, length) in column_lengths(&dir.join(file)) {
            assert!(
                actual.insert(tag.clone(), length).is_none(),
                "{file}: column tag {tag} occurs in both fixtures"
            );
        }
    }
    let actual_tags: BTreeSet<&str> = actual.keys().map(String::as_str).collect();
    assert_eq!(actual_tags, expected_tags, "IFCCOLUMN tags");
    assert_eq!(actual.len(), EXPECTED_LENGTH_MM.len(), "IFCCOLUMN count");
    for (tag, expected_mm) in EXPECTED_LENGTH_MM {
        let feet = actual.get(tag).copied().flatten();
        match expected_mm {
            None => assert!(
                feet.is_none(),
                "column {tag}: Length {feet:?} ft, expected none on the Revit 2020 export"
            ),
            Some(expected_mm) => {
                let Some(feet) = feet else {
                    panic!("column {tag}: Qto_ColumnBaseQuantities.Length is missing");
                };
                let millimetres = feet * MILLIMETRES_PER_FOOT;
                assert!(
                    (millimetres - expected_mm).abs() < 1e-6,
                    "column {tag}: Length {millimetres} mm, expected the Revit 2020 value \
                     {expected_mm} mm"
                );
            }
        }
    }

    let baseline = dir.join(NEWER_RST_BASELINE);
    if !baseline.is_file() {
        eprintln!(
            "skipping the {NEWER_RST_BASELINE} boundary check: {}: absent",
            baseline.display()
        );
        return;
    }
    let newer = column_lengths(&baseline);
    let expected_newer: BTreeMap<&str, f64> = EXPECTED_LENGTH_MM
        .iter()
        .filter(|(tag, _)| !RAC_TAGS.contains(tag))
        .map(|(tag, old_mm)| (*tag, old_mm.unwrap_or(NEWER_HSS_LENGTH_MM)))
        .collect();
    let newer_tags: BTreeSet<&str> = newer.keys().map(String::as_str).collect();
    let expected_newer_tags: BTreeSet<&str> = expected_newer.keys().copied().collect();
    assert_eq!(
        newer_tags, expected_newer_tags,
        "{NEWER_RST_BASELINE}: IFCCOLUMN tags"
    );
    for (tag, expected_mm) in expected_newer {
        let Some(feet) = newer.get(tag).copied().flatten() else {
            panic!(
                "{NEWER_RST_BASELINE}: column {tag}: Qto_ColumnBaseQuantities.Length is missing; Revit 2024 writes it for the hollow HSS columns too"
            );
        };
        let millimetres = feet * MILLIMETRES_PER_FOOT;
        assert!(
            (millimetres - expected_mm).abs() < 1e-6,
            "{NEWER_RST_BASELINE}: column {tag}: Length {millimetres} mm, expected the Revit 2024 value {expected_mm} mm"
        );
    }
}
