//! #2368: with `ExportOptions::nested_parts` a family instance is the whole of the shared
//! families nested in it, and without it nothing says so, as in Revit's own exports.
//!
//! The nesting is the file's own: a pile cap of Autodesk's `rst_basic` holds its piles. Runs
//! against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding `2023-rstbasicsampleproject.rvt`
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::step_writer::{Placement, placements};
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A cap and its nine piles.
const CAP: &str = "1175183";
const PILES: [&str; 9] = [
    "1175185", "1175186", "1175187", "1175188", "1175189", "1175190", "1175191", "1175192",
    "1175193",
];

fn tag(model: &IfcModel, index: usize) -> &str {
    match &model.entities[index] {
        IfcEntity::BuildingElement {
            type_guid: Some(tag),
            ..
        } => tag,
        _ => "",
    }
}

/// The parts of each whole that is no beam system, truss, stair or curtain wall.
fn families(model: &IfcModel) -> BTreeMap<&str, Vec<&str>> {
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::Aggregate { whole, parts } => {
                let is_slab = matches!(
                    &model.entities[*whole],
                    IfcEntity::BuildingElement { ifc_type, .. } if ifc_type == "IFCSLAB"
                );
                is_slab.then(|| {
                    let mut parts: Vec<&str> = parts.iter().map(|&part| tag(model, part)).collect();
                    parts.sort_unstable();
                    (tag(model, *whole), parts)
                })
            }
            _ => None,
        })
        .collect()
}

#[test]
fn rst_basic_pile_caps_hold_their_piles_where_asked() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-rstbasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: 2023-rstbasicsampleproject.rvt is absent");
        return;
    }
    let export = |options: ExportOptions| {
        let mut rf = RevitFile::open(&path).expect("open");
        run_export(&mut rf, &options).expect("export").model
    };
    let plain = export(ExportOptions::default());
    assert!(families(&plain).is_empty(), "{:?}", families(&plain));

    let model = export(ExportOptions::default().with_nested_parts(true));
    let held = families(&model);
    assert_eq!(held.len(), 9, "caps");
    assert_eq!(held.values().map(Vec::len).sum::<usize>(), 17, "piles");
    assert_eq!(held[CAP], PILES);
    // A pile is where its cap is, and nowhere else.
    let placed = placements(&model);
    for (index, place) in placed.iter().enumerate() {
        if PILES.contains(&tag(&model, index)) {
            let Some(Placement::PartOf(whole)) = place else {
                panic!("{}: {place:?}", tag(&model, index));
            };
            assert_eq!(tag(&model, *whole), CAP);
        }
    }
    let elements = |model: &IfcModel| {
        let is_one = |entity: &&IfcEntity| matches!(entity, IfcEntity::BuildingElement { .. });
        model.entities.iter().filter(is_one).count()
    };
    assert_eq!(elements(&model), elements(&plain));
}
