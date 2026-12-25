//! #1158: on Revit 2015 to 2023 a beam whose saved mesh is cut back gets its
//! gross and net surface areas and volumes from that mesh, and no
//! `CrossSectionArea` or `OuterSurfaceArea` (RE-618).
//!
//! Comparing the Autodesk sample projects' older saves with their 2024 saves,
//! nine beams of `rst_basic_sample_project` had no base quantities before 2024.
//! Their saved bodies are cut back by a joined column, so the 2024 branch's
//! saved-mesh pass never selected them. The saved mesh is still a closed prism
//! and gives the same `GrossSurfaceArea`, `NetSurfaceArea`, `GrossVolume` and
//! `NetVolume` as the 2024 save.
//!
//! Revit 2020's own export writes `CrossSectionArea` and `OuterSurfaceArea`
//! for five cut beams (1417434 and 1417290, 1417323, 1417422, 1417436)
//! differently from its 2024 export, and nothing in the save tells those five
//! from the other cut beams. On the older saves both names are therefore left
//! out for every cut beam, all 171 that get base quantities here; the 2024
//! save keeps all six. `Length` is not changed: the five beams whose Length
//! differs from 2024 are a question of their own (RE-618).
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the saved samples
//! (`tools/fetch-autodesk-samples.sh`). Skips when absent.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, IfcModel, run_export};

/// The quantities 2024 writes that the four old-save quantities of RE-618 are.
const FOUR: [&str; 4] = [
    "GrossSurfaceArea",
    "NetSurfaceArea",
    "GrossVolume",
    "NetVolume",
];

/// The six base quantities of a beam in 2024.
const SIX: [&str; 6] = [
    "CrossSectionArea",
    "OuterSurfaceArea",
    "GrossSurfaceArea",
    "NetSurfaceArea",
    "GrossVolume",
    "NetVolume",
];

/// The two quantities RE-618 leaves out on the older saves of a cut beam.
const SECTION: [&str; 2] = ["CrossSectionArea", "OuterSurfaceArea"];

/// The five cut beams on which Revit 2020's export writes these two unlike its
/// 2024 export: the four saved-graphics beams that already had them, and
/// 1417434, one of the nine that had none.
const DISAGREEING: [&str; 5] = ["1417290", "1417323", "1417422", "1417436", "1417434"];

/// The beams that had none of the six quantities on the 2019 save.
const BEAMS: [&str; 9] = [
    "1175914", "1175953", "1176088", "1176129", "1196823", "1196827", "1196831", "1196835",
    "1417434",
];

/// The beam quantities of one element, feet-based, by quantity name.
fn quantities(model: &IfcModel, tag: &str) -> BTreeMap<String, f64> {
    let index = model
        .entities
        .iter()
        .position(|entity| {
            matches!(entity, IfcEntity::BuildingElement { type_guid: Some(own), .. } if own == tag)
        })
        .unwrap_or_else(|| panic!("beam {tag} is exported"));
    let mut out = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::ElementPropertySet { element, set } = entity else {
            continue;
        };
        if *element != index || !set.name.starts_with("Qto_") {
            continue;
        }
        for property in &set.properties {
            let value = match property.value {
                PropertyValue::AreaSquareFeet(v)
                | PropertyValue::VolumeCubicFeet(v)
                | PropertyValue::LengthFeet(v)
                | PropertyValue::PositiveLengthFeet(v) => v,
                _ => continue,
            };
            out.insert(property.name.clone(), value);
        }
    }
    out
}

/// The beams of the model that carry every quantity in `names`.
fn with_names(model: &IfcModel, names: &[&str]) -> Vec<String> {
    let mut tags: Vec<String> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type.eq_ignore_ascii_case("IfcBeam") => {
                let quantities = quantities(model, tag);
                names
                    .iter()
                    .all(|name| quantities.contains_key(*name))
                    .then(|| tag.clone())
            }
            _ => None,
        })
        .collect();
    tags.sort();
    tags
}

#[test]
fn rst_basic_2019_beams_have_the_four_agreed_quantities_of_the_2024_save() {
    let Some(dir) = env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let old = dir.join("2019-rst_basic_sample_project.rvt");
    let new = dir.join("2024-rstbasicsampleproject.rvt");
    if !old.is_file() || !new.is_file() {
        eprintln!("skipping: the 2019 or 2024 rst_basic_sample_project is absent");
        return;
    }
    let mut old_rf = RevitFile::open(&old).expect("open the 2019 save");
    let old_model = run_export(&mut old_rf, &ExportOptions::default())
        .expect("export the 2019 save")
        .model;
    let mut new_rf = RevitFile::open(&new).expect("open the 2024 save");
    let new_model = run_export(&mut new_rf, &ExportOptions::default())
        .expect("export the 2024 save")
        .model;

    // 2024 keeps all six quantities on the same 171 beams as before.
    let new_with_six = with_names(&new_model, &SIX);
    assert_eq!(
        new_with_six.len(),
        171,
        "the 2024 save has 171 beams with all six"
    );
    assert_eq!(
        with_names(&new_model, &SECTION),
        new_with_six,
        "the 2024 save writes the two section areas for those 171"
    );

    // The older saves write the four agreed quantities for those 171 and for
    // no other beam; the two section areas are written for none of them.
    let old_with_four = with_names(&old_model, &FOUR);
    assert_eq!(
        old_with_four, new_with_six,
        "the 2019 save has the four quantities on the same 171 beams as 2024 has the six"
    );
    assert!(
        with_names(&old_model, &SECTION).is_empty(),
        "the 2019 save writes no CrossSectionArea or OuterSurfaceArea for any beam"
    );

    // The four agreed quantities are those of the 2024 save on all 171, and
    // none of them carries either section area on the older save.
    for tag in &old_with_four {
        let (old_q, new_q) = (quantities(&old_model, tag), quantities(&new_model, tag));
        for name in FOUR {
            let (ours, theirs) = (old_q[name], new_q[name]);
            assert!(
                (ours - theirs).abs() <= 1e-9,
                "{tag} {name}: 2019 {ours}, 2024 {theirs}"
            );
        }
        for name in SECTION {
            assert!(
                !old_q.contains_key(name),
                "2019 beam {tag} has {name}, which RE-618 leaves out"
            );
            assert!(
                new_q.contains_key(name),
                "2024 beam {tag} lost {name}, which RE-618 keeps"
            );
        }
        assert!(
            (old_q["Length"] - new_q["Length"]).abs() <= 1e-9,
            "{tag} Length: 2019 {}, 2024 {}",
            old_q["Length"],
            new_q["Length"]
        );
    }

    // The nine beams that had none on the 2019 save now get the four.
    for tag in BEAMS {
        let (old_q, new_q) = (quantities(&old_model, tag), quantities(&new_model, tag));
        for name in FOUR {
            assert!(
                old_q.contains_key(name),
                "2019 beam {tag} is missing {name}"
            );
        }
        assert!(
            !old_q.contains_key("CrossSectionArea") && !old_q.contains_key("OuterSurfaceArea"),
            "2019 beam {tag} carries a section area RE-618 leaves out"
        );
        assert!(
            (old_q["Length"] - new_q["Length"]).abs() <= 1e-9,
            "{tag} Length: 2019 {}, 2024 {}",
            old_q["Length"],
            new_q["Length"]
        );
    }

    // The five cut beams where Revit 2020's own export disagrees with 2024 on
    // the section areas keep them out on the older save, and 2024 keeps them.
    for tag in DISAGREEING {
        let old_q = quantities(&old_model, tag);
        let new_q = quantities(&new_model, tag);
        for name in SECTION {
            assert!(
                !old_q.contains_key(name),
                "2019 beam {tag} has {name}, which RE-618 leaves out"
            );
            assert!(
                new_q.contains_key(name),
                "2024 beam {tag} lost {name}, which RE-618 keeps"
            );
        }
    }
}
