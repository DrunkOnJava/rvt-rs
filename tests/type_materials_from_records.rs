//! RE-525: a family type has the materials its own record gives its geometry, and a
//! number elsewhere in its data that equals a material's ElementId is none of them.
//!
//! Autodesk's `rst_basic` sample saved by Revit 2023 has 65 timber beams whose type maps
//! all its geometry to no material. The byte scan read a `1` and a `23` in the type's data
//! as a map to material 23, "Default", and the export gave the beams that. Revit's own
//! export of the project's 2024 save gives them "Softwood, Lumber", which is each beam's
//! own parameter and what its solid is drawn in (RE-550). The joists and 14 of the steel
//! sections have a material of their own too, and the other sections their type's.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding
//! `2023-rstbasicsampleproject.rvt` (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::research::partition_schema_mvp::{
    TYPE_MATERIAL_FIELD, TYPE_NAME_FIELD, recover_partition_schema_mvp,
};
use rvt::walker::{InstanceField, WalkerLimits};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
fn rst_basic_2023_beams_take_no_material_from_a_stray_number() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-rstbasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: public sample 2023-rstbasicsampleproject.rvt is unavailable");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let decoded =
        recover_partition_schema_mvp(&mut rf, 2023, WalkerLimits::default()).expect("recover");
    let mut found: BTreeMap<(String, Vec<String>), usize> = BTreeMap::new();
    for element in decoded
        .products
        .iter()
        .filter(|element| element.class == "StructuralFraming")
    {
        let texts = |field: &str| -> Vec<String> {
            element
                .fields
                .iter()
                .filter_map(|(name, value)| match value {
                    InstanceField::String(text) if name == field => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };
        *found
            .entry((texts(TYPE_NAME_FIELD).concat(), texts(TYPE_MATERIAL_FIELD)))
            .or_default() += 1;
    }
    let count = |of: &str, materials: &[&str]| {
        found
            .iter()
            .filter(|((name, held), _)| name == of && held == materials)
            .map(|(_, n)| n)
            .sum::<usize>()
    };
    for (of, material, beams) in [
        ("Timber_50 x150 _ContentGenerator", "Softwood, Lumber", 65),
        ("SC15012", "Aluminum", 96),
        ("200UB25.4", "Metal - Steel - 250 MPa", 21),
        ("200UB25.4", "Metal - Steel - 345 MPa", 14),
    ] {
        assert_eq!(count(of, &[material]), beams, "{found:?}");
    }
}
