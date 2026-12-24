//! RE-604: a precast stair whose type ends its runs in a notch, and its run and landing as Revit
//! saved them.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the files
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, Property, PropertyValue};
use rvt::ifc::{ExportOptions, run_export};
use rvt::research::native_stairs::stairs_with_a_notch;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// `rac_basic`'s three stairs. The first two are of its type `Precast Stair`.
const STAIRS: [u64; 3] = [513254, 725045, 665557];

#[test]
fn rac_basic_has_two_stairs_with_a_notch() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    // CI has the 2023 save. In that of 2024 rvt-rs drew the run and the landing itself before.
    for year in [2023, 2024] {
        let file = format!("{year}-racbasicsampleproject.rvt");
        let path = dir.join(&file);
        if !path.is_file() {
            eprintln!("{file} is absent");
            continue;
        }
        let mut rf = RevitFile::open(&path).expect("open");
        let notched = stairs_with_a_notch(&mut rf, &BTreeSet::from(STAIRS)).expect("stairs");
        assert_eq!(notched, BTreeSet::from([513254, 725045]), "{file}");

        let model = run_export(&mut rf, &ExportOptions::default())
            .expect("export")
            .model;
        let mut volumes: BTreeMap<&str, f64> = BTreeMap::new();
        for (index, entity) in model.entities.iter().enumerate() {
            let IfcEntity::BuildingElement {
                type_guid: Some(tag),
                ..
            } = entity
            else {
                continue;
            };
            let net = |properties: &[Property]| {
                properties.iter().find_map(|property| match property.value {
                    PropertyValue::VolumeCubicFeet(volume) if property.name == "NetVolume" => {
                        Some(volume * 0.3048_f64.powi(3))
                    }
                    _ => None,
                })
            };
            let own = model.entities.iter().find_map(|other| match other {
                IfcEntity::ElementPropertySet { element, set } if *element == index => {
                    net(&set.properties)
                }
                _ => None,
            });
            volumes.extend(own.map(|volume| (tag.as_str(), volume)));
        }
        // Revit 2024's `NetVolume` of the two flights and the landing, cubic metres.
        for (tag, wanted) in [
            ("513309", 0.739683),
            ("725046", 1.465481),
            ("725396", 3.489),
        ] {
            let volume = volumes[tag];
            assert!((volume - wanted).abs() < 1e-5, "{file} {tag}: {volume}");
        }
    }
}
