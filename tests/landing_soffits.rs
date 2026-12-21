//! RE-214: a monolithic stair landing's underside follows the soffits of the
//! two straight flights that meet it, as Revit's own does.
//!
//! BIM4LCA / Nordic LCA `ARK_NordicLCA_Office_Concrete_As-Built.rvt`
//! (Revit 2024; CC BY-SA 4.0, <https://cris.vtt.fi/en/publications/bim-files-to-download/>)
//! has 21 monolithic landings. Drawn as flat slabs they held 100.4% to 104.7% of
//! Revit's volume. The volumes below, in cubic feet, and the heights, in feet,
//! are read from the bodies of Revit's own IFC4 export.
//!
//! Runs against `RVT_NORDIC_LCA_DIR`, a folder holding that `.rvt`. Skips when
//! absent.

use rvt::RevitFile;
use rvt::ifc::body_geometry::{Placement, body_mesh, element_body};
use rvt::ifc::entities::{IfcEntity, PropertyValue};
use rvt::ifc::export_content::JOINED_LANDING_BODY_SOURCE;
use rvt::ifc::{ExportOptions, SavedMeshChoice, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// (ElementId, volume, lowest and highest point) of Revit's landings.
const REVIT_LANDINGS: [(&str, f64, [f64; 2]); 21] = [
    ("2859208", 18.037807, [185.10474, 186.16944]),
    ("2859212", 17.897345, [190.71862, 191.78332]),
    ("2861138", 17.896666, [172.30807, 173.31341]),
    ("2861142", 17.756388, [177.38729, 178.39263]),
    ("2862243", 17.949162, [198.67844, 199.70594]),
    ("2862247", 17.808838, [203.95816, 204.98566]),
    ("2863245", 18.080861, [224.90157, 225.98425]),
    ("2863249", 17.940509, [230.67585, 231.75853]),
    ("2867926", 17.900049, [172.30807, 173.31341]),
    ("2867930", 17.756388, [177.38729, 178.39263]),
    ("2869613", 18.041195, [185.10474, 186.16944]),
    ("2869617", 17.897345, [190.71862, 191.78332]),
    ("2870922", 17.952543, [198.67844, 199.70594]),
    ("2870926", 17.808838, [203.95816, 204.98566]),
    ("2871738", 17.952545, [211.63776, 212.66526]),
    ("2871742", 17.808838, [216.91748, 217.94498]),
    ("2872558", 18.084241, [224.90157, 225.98425]),
    ("2872562", 17.940509, [230.67585, 231.75853]),
    ("2897997", 17.949165, [211.63776, 212.66526]),
    ("2898001", 17.808838, [216.91748, 217.94498]),
    ("3202702", 39.160123, [174.91250, 176.18110]),
];

#[test]
fn nordic_office_monolithic_landings_are_revits() {
    let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
        eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
        return;
    };
    let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
    if !path.exists() {
        eprintln!("skipping: model absent");
        return;
    }
    let mut rf = RevitFile::open(&path).expect("open");
    let options = ExportOptions::default().with_saved_meshes(SavedMeshChoice::Off);
    let model = run_export(&mut rf, &options).expect("export").model;
    let mut drawn = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::BuildingElement {
            type_guid: Some(tag),
            property_set: Some(set),
            location_feet,
            rotation_radians,
            ..
        } = entity
        else {
            continue;
        };
        let joined = set.properties.iter().any(|property| {
            property.name == "BodySource"
                && matches!(&property.value, PropertyValue::Text(text)
                    if text == JOINED_LANDING_BODY_SOURCE)
        });
        if !joined {
            continue;
        }
        let placement = Placement::new(*location_feet, *rotation_radians);
        let mesh = element_body(entity, &model.representation_maps)
            .and_then(body_mesh)
            .unwrap_or_else(|| panic!("landing {tag} has a body"));
        let at: Vec<[f64; 3]> = mesh.vertices.iter().map(|p| placement.apply(*p)).collect();
        // From a point of the body, so that the sum keeps its precision. The
        // mesh may draw a brep's faces from both sides: only one side counts.
        let origin = at[0];
        let from = |i: u32| -> [f64; 3] {
            std::array::from_fn(|axis| at[i as usize][axis] - origin[axis])
        };
        let signed: Vec<f64> = mesh
            .triangles
            .iter()
            .map(|&[a, b, c]| {
                let (a, b, c) = (from(a), from(b), from(c));
                (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                    + a[2] * (b[0] * c[1] - b[1] * c[0]))
                    / 6.0
            })
            .collect();
        let whole: f64 = signed.iter().sum();
        let one_side: f64 = signed[..signed.len() / 2].iter().sum();
        let volume = whole.abs().max(one_side.abs());
        let heights = at
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], p| {
                [low.min(p[2]), high.max(p[2])]
            });
        drawn.insert(tag.clone(), (volume, heights));
    }
    assert_eq!(drawn.len(), REVIT_LANDINGS.len(), "{:?}", drawn.keys());
    for (id, volume, heights) in REVIT_LANDINGS {
        let (ours, span) = drawn[id];
        assert!(
            (ours / volume - 1.0).abs() < 1e-5,
            "landing {id}: {ours:.6} ft3, Revit's {volume:.6}"
        );
        for (at, revit) in span.iter().zip(heights) {
            assert!(
                (at - revit).abs() < 1e-4,
                "landing {id}: {span:?}, Revit's {heights:?}"
            );
        }
    }
}
