//! RE-523 (#2394): before Revit 2024 a wall has the type its own native record
//! names, with that type's name.
//!
//! Autodesk's `rac_basic` sample saved by Revit 2023 has 56 walls. The type the
//! reader used to pick from each wall's reference list was a material's on three
//! of them and an unrelated element's on four, and the exported file named no type
//! for seven. The names below are those of the same walls in the project's 2024
//! save.
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding
//! `2023-racbasicsampleproject.rvt` (tools/fetch-autodesk-samples.sh). Skips
//! when absent.

use rvt::RevitFile;
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
fn rac_basic_2023_walls_have_their_own_types_names() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-racbasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: public sample 2023-racbasicsampleproject.rvt is unavailable");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let model = run_export(&mut rf, &options).expect("export").model;
    let names: BTreeMap<&str, &str> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                name,
                type_guid: Some(tag),
                ..
            } if matches!(ifc_type.as_str(), "IFCWALL" | "IFCCURTAINWALL") => {
                Some((tag.as_str(), name.as_str()))
            }
            _ => None,
        })
        .collect();
    let mut types: BTreeMap<String, usize> = BTreeMap::new();
    for (tag, name) in &names {
        let family_and_type = name.strip_suffix(&format!(":{tag}")).unwrap_or(name);
        *types.entry(family_and_type.to_string()).or_default() += 1;
    }
    let expected = [
        ("Basic Wall:CL_W1", 6),
        ("Basic Wall:Cavity wall_sliders", 1),
        ("Basic Wall:Foundation - 300mm Concrete", 1),
        ("Basic Wall:Interior - 165 Partition (1-hr)", 3),
        ("Basic Wall:Interior - Partition", 14),
        ("Basic Wall:Retaining - 300mm Concrete", 10),
        ("Basic Wall:SIP 202mm Wall - conc clad", 4),
        ("Basic Wall:Wall - Timber Clad", 8),
        ("Curtain Wall:SH_Curtain wall", 9),
    ];
    assert_eq!(
        types,
        expected.map(|(name, n)| (name.to_string(), n)).into()
    );
    for (tag, type_name) in [
        ("427092", "Basic Wall:Wall - Timber Clad"),
        ("428797", "Curtain Wall:SH_Curtain wall"),
    ] {
        assert_eq!(names.get(tag), Some(&format!("{type_name}:{tag}").as_str()));
    }
}
