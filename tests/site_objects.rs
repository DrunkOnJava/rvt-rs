//! RE-524 (#2401): the families of Revit's Site category and the toposolids are
//! exported, as Revit's own exports write them.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Office_Terrain_Concrete_BuildingPermit.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>)
//! holds six toposolids, three of them sub-divisions, which have no type. Revit's IFC4
//! export writes each as an `IfcGeographicElement` `TERRAIN`, with the GlobalIds below.
//! One whose saved graphics do not decode whole is written with no body: the box around
//! its record would bury what stands on it.
//!
//! Autodesk's `rac_basic` sample has three wind generators of the Site category.
//! Revit 2026's IFC4 export of it writes them as `IfcGeographicElement`, with the
//! GlobalIds below, which its 2023 save gives too.
//!
//! Runs against `RVT_NORDIC_LCA_DIR` and `RVT_SAMPLE_PROJECTS_DIR`, folders holding the
//! two files (tools/ci/fetch-bim4lca.py, tools/fetch-autodesk-samples.sh). Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::step_writer::write_step;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::path::PathBuf;

/// ElementId, GlobalId and name.
type Written = (&'static str, &'static str, &'static str);

const TOPOSOLIDS: [Written; 6] = [
    (
        "1353095",
        "1NNi7IObb2JAxBYF06ynoo",
        "Toposolid:Toposolid 1:1353095",
    ),
    (
        "1353277",
        "1NNi7IObb2JAxBYF06yny8",
        "Toposolid:Toposolid 1:1353277",
    ),
    (
        "1353512",
        "1NNi7IObb2JAxBYF06ynuT",
        "Toposolid:Toposolid 1:1353512",
    ),
    ("1362686", "3AUAeYaBL97QlqWqTZm3fV", "Sub-Division:1362686"),
    ("1366580", "3AUAeYaBL97QlqWqTZm2gL", "Sub-Division:1366580"),
    ("1368860", "29BA30HDr2MP901EzYqNzO", "Sub-Division:1368860"),
];

const WIND_GENERATORS: [Written; 3] = [
    (
        "418977",
        "3OLNF2_DL6hfPgh8Bw7f6X",
        "M_Wind Power Generator:9 Meters High:418977",
    ),
    (
        "418985",
        "3OLNF2_DL6hfPgh8Bw7f6f",
        "M_Wind Power Generator:9 Meters High:418985",
    ),
    (
        "554644",
        "1fDVjCQ0z66Oe22CDTFPEb",
        "M_Wind Power Generator:9 Meters High:554644",
    ),
];

fn exported(folder: &str, file: &str) -> Option<IfcModel> {
    let Some(dir) = std::env::var_os(folder).map(PathBuf::from) else {
        eprintln!("skipping: {folder} is unset");
        return None;
    };
    let path = dir.join(file);
    if !path.is_file() {
        eprintln!("skipping: {file} is absent");
        return None;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    Some(
        run_export(&mut rf, &ExportOptions::default())
            .expect("export")
            .model,
    )
}

/// The one element of `model` with this ElementId.
fn element<'m>(model: &'m IfcModel, tag: &str) -> &'m IfcEntity {
    let mut found = model.entities.iter().filter(|entity| {
        matches!(entity, IfcEntity::BuildingElement { type_guid: Some(id), .. } if id == tag)
    });
    let one = found.next().unwrap_or_else(|| panic!("{tag} is exported"));
    assert!(found.next().is_none(), "{tag} is exported once");
    one
}

/// Whether the written file has an object with this GlobalId and name.
fn written(step: &str, guid: &str, name: &str) -> bool {
    step.lines().any(|line| {
        line.contains(&format!("IFCGEOGRAPHICELEMENT('{guid}',"))
            && line.contains(&format!(",'{name}',"))
    })
}

#[test]
fn nordic_office_toposolids_are_revits_and_no_box_stands_in_for_one() {
    let Some(model) = exported(
        "RVT_NORDIC_LCA_DIR",
        "ARK_NordicLCA_Office_Terrain_Concrete_BuildingPermit.rvt",
    ) else {
        return;
    };
    let step = write_step(&model);
    let mut without_body = 0;
    for (tag, guid, called) in TOPOSOLIDS {
        let IfcEntity::BuildingElement {
            ifc_type,
            name,
            predefined_type,
            storey_index,
            extrusion,
            solid_shape,
            property_set: Some(set),
            ..
        } = element(&model, tag)
        else {
            panic!("{tag} has its record's properties");
        };
        assert_eq!(ifc_type, "IFCGEOGRAPHICELEMENT", "{tag}");
        assert_eq!(predefined_type.as_deref(), Some("TERRAIN"), "{tag}");
        assert_eq!(name, called);
        assert!(written(&step, guid, called), "{tag} has Revit's GlobalId");
        assert!(storey_index.is_some(), "{tag} is on a storey");
        let source = set
            .properties
            .iter()
            .find_map(|property| match &property.value {
                PropertyValue::Text(text) if property.name == "BodySource" => Some(text.as_str()),
                _ => None,
            });
        match source {
            Some(rvt::ifc::saved_meshes::TOPOSOLID_NO_BODY_SOURCE) => {
                assert!(extrusion.is_none() && solid_shape.is_none(), "{tag}");
                without_body += 1;
            }
            other => assert_eq!(
                other,
                Some(rvt::ifc::saved_meshes::SAVED_MESH_BODY_SOURCE),
                "{tag}"
            ),
        }
    }
    // Two are drawn today. A reader that draws more lowers this.
    assert!(without_body <= 4, "{without_body} toposolids have no body");
}

#[test]
fn rac_basic_2023_wind_generators_are_geographic_elements() {
    let Some(model) = exported("RVT_SAMPLE_PROJECTS_DIR", "2023-racbasicsampleproject.rvt") else {
        return;
    };
    let step = write_step(&model);
    for (tag, guid, called) in WIND_GENERATORS {
        assert!(
            matches!(element(&model, tag), IfcEntity::BuildingElement { ifc_type, .. }
                if ifc_type == "IFCGEOGRAPHICELEMENT"),
            "{tag}"
        );
        assert!(written(&step, guid, called), "{tag} has Revit's GlobalId");
    }
}
