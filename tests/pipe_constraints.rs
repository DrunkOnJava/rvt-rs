//! RE-610 (#96): a pipe has the `Constraints` that Revit's export gives it, from its own record.
//!
//! The values are those of Revit 2025's export of the project's 2024 save (local only): a
//! vertical pipe's, which has no slope, and two sloping ones'. All 491 pipes of the file have
//! Revit's (`tools/re/pipe_constraints_vs_ifc.py`).
//!
//! Runs against `RVT_SAMPLE_PROJECTS_DIR`, a folder holding the file
//! (tools/fetch-autodesk-samples.sh). Skips when absent.

use rvt::RevitFile;
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The names of a `Constraints` set's lengths, in the order of [`Pipe::feet`].
const LENGTHS: [&str; 13] = [
    "Start Middle Elevation",
    "End Middle Elevation",
    "Middle Elevation",
    "Lower End Centerline Elevation",
    "Lower End Bottom Elevation",
    "Lower End Top Elevation",
    "Lower End Invert Elevation",
    "Lower End Obvert Elevation",
    "Upper End Centerline Elevation",
    "Upper End Bottom Elevation",
    "Upper End Top Elevation",
    "Upper End Invert Elevation",
    "Upper End Obvert Elevation",
];

struct Pipe {
    tag: &'static str,
    level: &'static str,
    slope: Option<f64>,
    feet: [f64; 13],
}

const PIPES: [Pipe; 3] = [
    Pipe {
        tag: "513870",
        level: "Roof Level",
        slope: None,
        feet: [
            -2.634239, 8.91156, -2.634239, -2.634239, -2.634239, -2.634239, -2.634239, -2.634239,
            8.91156, 8.91156, 8.91156, 8.91156, 8.91156,
        ],
    },
    Pipe {
        tag: "606567",
        level: "Level 2",
        slope: Some(0.000_244_247_65),
        feet: [
            -1.31526, -1.316356, -1.31526, -1.316356, -1.483022, -1.149689, -1.476362, -1.156349,
            -1.31526, -1.481927, -1.148594, -1.475267, -1.155254,
        ],
    },
    Pipe {
        tag: "728701",
        level: "Roof Level",
        slope: Some(0.009_592_333_7),
        feet: [
            -2.850322, -2.845814, -2.850322, -2.850322, -3.016981, -2.683663, -3.010321, -2.690323,
            -2.845814, -3.012473, -2.679155, -3.005813, -2.685815,
        ],
    },
];

/// The `Constraints` of the element with this Tag, by name.
fn constraints<'a>(model: &'a IfcModel, tag: &str) -> BTreeMap<&'a str, &'a PropertyValue> {
    let element = model.entities.iter().position(|entity| {
        matches!(entity, IfcEntity::BuildingElement { ifc_type, type_guid: Some(id), .. }
            if ifc_type == "IFCPIPESEGMENT" && id == tag)
    });
    model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::ElementPropertySet { element: of, set }
                if Some(*of) == element && set.name == "Constraints" =>
            {
                Some(set)
            }
            _ => None,
        })
        .flat_map(|set| &set.properties)
        .map(|property| (property.name.as_str(), &property.value))
        .collect()
}

#[test]
fn pipes_of_rme_basic_have_revits_constraints() {
    let Some(dir) = std::env::var_os("RVT_SAMPLE_PROJECTS_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_SAMPLE_PROJECTS_DIR is unset");
        return;
    };
    let path = dir.join("2023-rmebasicsampleproject.rvt");
    if !path.is_file() {
        eprintln!("skipping: 2023-rmebasicsampleproject.rvt is absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let model = run_export(&mut rf, &ExportOptions::default())
        .expect("export")
        .model;
    for pipe in PIPES {
        let tag = pipe.tag;
        let found = constraints(&model, tag);
        for (name, wanted) in LENGTHS.iter().zip(pipe.feet) {
            let Some(PropertyValue::LengthFeet(feet)) = found.get(name) else {
                panic!("pipe {tag} has no {name}");
            };
            assert!((feet - wanted).abs() < 2e-6, "pipe {tag} {name}: {feet}");
        }
        match (found.get("Slope"), pipe.slope) {
            (None, None) => {}
            (Some(PropertyValue::Ratio(slope)), Some(wanted)) => {
                assert!((slope - wanted).abs() < 1e-9, "pipe {tag}: slope {slope}");
            }
            (slope, _) => panic!("pipe {tag}: slope {slope:?}"),
        }
        for (name, wanted) in [
            ("Reference Level", pipe.level),
            ("Horizontal Justification", "Center"),
            ("Vertical Justification", "Middle"),
        ] {
            let value = format!("{:?}", found.get(name));
            assert!(
                value.contains(&format!("{wanted:?}")),
                "pipe {tag} {name}: {value}"
            );
        }
    }
}
