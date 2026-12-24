//! RE-554: a curtain wall embedded in a wall cuts an opening as long as in Revit's export. And
//! a wall that stands over one, drawn from its saved mesh, keeps its underside in the GLB.
//!
//! The sizes and volumes are those of Revit 2024's own export of the BIM4LCA office as built
//! (concrete, CC BY-SA 4.0). Runs against `RVT_NORDIC_LCA_DIR`, a folder holding
//! `ARK_NordicLCA_Office_Concrete_As-Built.rvt`. Skips when absent.

use rvt::RevitFile;
use rvt::ifc::element_meshes::{ElementBody, GeometrySource, for_each_element_mesh};
use rvt::ifc::entities::IfcEntity;
use rvt::ifc::{ExportOptions, IfcModel, run_export};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// Curtain wall, how long its opening is along the wall and how high, feet: the kinds of end
/// this file has. A mullion past the line is only on the timber office.
const OPENINGS: [(&str, f64, f64); 5] = [
    // It lies well inside its wall.
    ("1749362", 7.6931, 8.2021),
    // It starts where its wall does, at a mullion.
    ("1457593", 12.1727, 8.2021),
    // It's cut back at a wall it meets, 0.19 ft before its line ends.
    ("1746122", 11.4870, 8.2021),
    // Another wall stands beside it.
    ("3030507", 18.3727, 13.1234),
    // Glass ends 0.25 ft before its line does, and the opening goes on to the line.
    ("1417025", 7.1373, 9.5144),
];

/// A wall that stands over a curtain wall embedded in it, and its volume, cubic feet.
const OVER_A_CURTAIN_WALL: [(u32, f64); 4] = [
    (2_098_938, 23.419),
    (2_105_250, 32.084),
    (2_293_116, 61.849),
    (2_294_996, 61.085),
];

/// The office's export, made once for the tests here. `None` where the file is absent.
fn office() -> Option<&'static IfcModel> {
    static MODEL: OnceLock<Option<IfcModel>> = OnceLock::new();
    let model = MODEL.get_or_init(|| {
        let Some(dir) = std::env::var_os("RVT_NORDIC_LCA_DIR").map(PathBuf::from) else {
            eprintln!("skipping: RVT_NORDIC_LCA_DIR is not set");
            return None;
        };
        let path = dir.join("ARK_NordicLCA_Office_Concrete_As-Built.rvt");
        if !path.is_file() {
            eprintln!("skipping {}: absent", path.display());
            return None;
        }
        let mut rf = RevitFile::open(&path).expect("open");
        Some(
            run_export(&mut rf, &ExportOptions::default())
                .expect("export")
                .model,
        )
    });
    model.as_ref()
}

/// The volume the triangles close in, cubic feet. Without one of its faces a body's is off.
fn volume(positions: &[f32], indices: &[u32]) -> f64 {
    let corner = |index: u32| {
        let at = index as usize * 3;
        [0, 1, 2].map(|axis| f64::from(positions[at + axis]))
    };
    // Seen from a corner of the top, so that the underside counts.
    let from = (0..positions.len() as u32 / 3)
        .map(corner)
        .max_by(|a, b| a[2].total_cmp(&b[2]))
        .unwrap_or_default();
    indices
        .chunks_exact(3)
        .map(|triangle| {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(corner)
                .map(|p| [p[0] - from[0], p[1] - from[1], p[2] - from[2]]);
            let across = [
                b[1] * c[2] - b[2] * c[1],
                b[2] * c[0] - b[0] * c[2],
                b[0] * c[1] - b[1] * c[0],
            ];
            (a[0] * across[0] + a[1] * across[1] + a[2] * across[2]) / 6.0
        })
        .sum()
}

#[test]
fn nordic_office_walls_over_a_curtain_wall_are_drawn_with_their_underside() {
    let Some(model) = office() else {
        return;
    };
    let mut drawn: BTreeMap<u32, f64> = BTreeMap::new();
    for_each_element_mesh(model, |mesh| {
        let Some(id) = mesh
            .element_id
            .filter(|id| OVER_A_CURTAIN_WALL.iter().any(|(wall, _)| wall == id))
        else {
            return;
        };
        assert_eq!(mesh.provenance, GeometrySource::SavedMesh, "wall {id}");
        let ElementBody::Mesh { positions, indices } = mesh.body else {
            panic!("wall {id} is drawn as a plain box");
        };
        // A wall of several layers is drawn as a body for each.
        *drawn.entry(id).or_default() += volume(positions, indices).abs();
    });
    for (wall, expected) in OVER_A_CURTAIN_WALL {
        let found = drawn.get(&wall).copied().unwrap_or_default();
        assert!(
            (found - expected).abs() < 0.01,
            "wall {wall} is drawn with {found:.3} cubic feet, and Revit's body has {expected}"
        );
    }
}

#[test]
fn nordic_office_curtain_walls_cut_openings_as_long_as_in_revits_export() {
    let Some(model) = office() else {
        return;
    };
    let curtain_walls: Vec<&str> = model
        .entities
        .iter()
        .filter_map(|entity| match entity {
            IfcEntity::BuildingElement {
                ifc_type,
                type_guid: Some(tag),
                ..
            } if ifc_type == "IFCCURTAINWALL" => Some(tag.as_str()),
            _ => None,
        })
        .collect();
    let mut sizes: BTreeMap<&str, Vec<[f64; 2]>> = BTreeMap::new();
    for entity in &model.entities {
        let IfcEntity::WallCutOpening {
            tag, outline_feet, ..
        } = entity
        else {
            continue;
        };
        if !curtain_walls.contains(&tag.as_str()) {
            continue;
        }
        let extent = |values: Vec<f64>| {
            let high = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            high - values.iter().copied().fold(f64::INFINITY, f64::min)
        };
        sizes.entry(tag).or_default().push([
            extent(outline_feet.iter().map(|point| point.0).collect()),
            extent(outline_feet.iter().map(|point| point.1).collect()),
        ]);
    }
    for (tag, along, up) in OPENINGS {
        let found = sizes.get(tag).map_or(&[][..], Vec::as_slice);
        assert!(
            matches!(found, [[a, u]] if (a - along).abs() < 1e-3 && (u - up).abs() < 1e-3),
            "{tag}: {found:?}, Revit's {along} by {up}"
        );
    }
    // Revit's export has 70. Three more are written that Revit left out here, and has in its
    // export of the permit model.
    assert_eq!(sizes.values().map(Vec::len).sum::<usize>(), 73);
}
